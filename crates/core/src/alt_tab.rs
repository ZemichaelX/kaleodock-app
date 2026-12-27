//! Kaleo's Alt+Tab, opt-in ("Use Kaleo Dock’s Alt+Tab" in the dock's menu, off
//! by default): Alt held and Tab opens a switcher over the open windows,
//! most recent first, with the second one chosen, as Windows does. Pure
//! logic, for the keyboard hook (`win::shortcut_keys`) to hand each key
//! event to [`AltKeys::key`] while the setting is on, and for the switcher
//! to keep its list in [`SwitchList`].
//!
//! Windows must always have Alt+Tab: a switcher that the dock's UI doesn't
//! answer within [`ANSWER_WITHIN`] stops taking keys, so the next Tab goes
//! to Windows' own switcher; turned off, or the hook removed, every key
//! passes. Showing the switcher and giving the keys to Windows are on two
//! threads: [`Answer`] lets one of them win.

use std::cmp::Reverse;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::search::fold;
use crate::shortcuts::Held;
use crate::switcher_rows::Rows;

/// Alt+Tab released sooner than this, before the switcher shows, switches
/// straight to the previous window without showing anything.
pub const QUICK_SWITCH: Duration = Duration::from_millis(150);
/// How long the dock's UI has to show the switcher before the keys go to
/// Windows instead.
pub const ANSWER_WITHIN: Duration = Duration::from_millis(250);

const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_MENU: u32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_SPACE: u32 = 0x20;
const VK_0: u32 = 0x30;
const VK_9: u32 = 0x39;
const VK_A: u32 = 0x41;
const VK_Z: u32 = 0x5A;
const VK_NUMPAD0: u32 = 0x60;
const VK_DIVIDE: u32 = 0x6F;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;
/// To `VK_OEM_3`, and the two that only Brazilian and Japanese keyboards have.
const VK_OEM_1: u32 = 0xBA;
const VK_ABNT_C2: u32 = 0xC2;
const VK_OEM_4: u32 = 0xDB;
const VK_OEM_8: u32 = 0xDF;
const VK_OEM_102: u32 = 0xE2;

/// Which way the selection moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Tab or Right: the next window, round to the first.
    Next,
    /// Shift+Tab or Left: the one before, round to the last.
    Back,
    /// The nearest window in the row above, round to the last row.
    Up,
    /// The nearest window in the row below, round to the first row.
    Down,
}

/// A key that types something, as the switcher's filter has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typed {
    /// What it types on the user's keyboard, Alt aside: "ü", "ж", "7".
    pub letter: char,
    /// What the key is on an English one, if a letter or digit. A window
    /// with a Latin name is found while a Russian keyboard is on, too.
    pub key: Option<char>,
}

/// What a key does to the switcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchKey {
    /// Alt then Tab: the switcher opens. `back`: Shift was held too.
    Open {
        back: bool,
    },
    Move(Step),
    /// A letter typed while Alt is held: the list is filtered.
    Type(Typed),
    /// Backspace: the filter's last character goes.
    Erase,
    /// Esc: nothing changes.
    Cancel,
    /// Enter, or Alt released: the chosen window comes forward.
    Choose,
}

/// What to do with a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AltVerdict {
    /// Not ours: pass it on.
    Pass,
    /// Ours, with nothing to do: the repeat or release of a taken key.
    Swallow,
    /// Act on it and swallow the key.
    Take(SwitchKey),
    /// Alt's release while the switcher is open: act on it, press and
    /// release the mask key (so Windows doesn't open the window's menu
    /// bar for an Alt pressed alone), then pass the release on.
    TakeMaskThenPass(SwitchKey),
    /// Alt's release after the switcher was cancelled: mask, then pass.
    MaskThenPass,
    /// Alt was let go without the hook hearing of it (Kaleo hung, and
    /// Windows went on without it): the switcher closes, choosing nothing,
    /// and this key is Windows'.
    LetGo,
}

/// Alt let go, or Enter, brings the chosen window forward only if Kaleo gets
/// to it within this time. After a hang the user is long somewhere else.
pub const CHOOSE_WITHIN: Duration = Duration::from_secs(1);

/// Who has the Alt+Tab opened last, the dock's switcher or Windows' own:
/// whoever is first, and never both. The UI thread asks before the card is on
/// the screen ([`Self::show`]) and the hook before the keys go to Windows
/// ([`Self::give_up`]). Before, a card that was laid out as the time ran out
/// flashed up over Windows' own switcher (KD-439).
///
/// Each opening has a number, so what the UI thread still does for the one
/// before says nothing about this one.
#[derive(Debug)]
pub struct Answer(AtomicU32);

impl Answer {
    const WAITING: u32 = 0;
    const SHOWN: u32 = 1;
    const GIVEN_UP: u32 = 2;
    const STATE: u32 = 3;

    #[must_use]
    pub const fn new() -> Self {
        Self(AtomicU32::new(Self::GIVEN_UP))
    }

    /// Alt+Tab was pressed: the next opening waits for its switcher. On the
    /// hook's thread only.
    pub fn wait(&self) {
        let next = self.opening().wrapping_add(1) << 2;
        self.0.store(next | Self::WAITING, Ordering::SeqCst);
    }

    /// The number of the opening last.
    #[must_use]
    pub fn opening(&self) -> u32 {
        self.0.load(Ordering::SeqCst) >> 2
    }

    /// Whether its switcher may show, or does already. Once this says yes the
    /// keys stay with the dock until Alt is released.
    #[must_use]
    pub fn show(&self, opening: u32) -> bool {
        self.settle(opening, Self::SHOWN)
    }

    /// The switcher of the opening last may not show any more: it wasn't there
    /// in time, or Alt was let go. `false`: it shows.
    pub fn give_up(&self) -> bool {
        self.settle(self.opening(), Self::GIVEN_UP)
    }

    /// Whether the dock's switcher shows, for the opening last.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.0.load(Ordering::SeqCst) & Self::STATE == Self::SHOWN
    }

    /// `opening` ends up as `to`, unless it was settled the other way or
    /// another one came since.
    fn settle(&self, opening: u32, to: u32) -> bool {
        let opening = opening << 2;
        let done = self.0.compare_exchange(
            opening | Self::WAITING,
            opening | to,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
        done.is_ok() || done == Err(opening | to)
    }
}

impl Default for Answer {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the switcher is, while Alt is held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Shut,
    /// Opened at `at`; `answered` once the dock's UI shows it.
    Open { at: Instant, answered: bool },
    /// The UI didn't answer in time: Windows has Alt+Tab until Alt goes up.
    HandedOn,
}

/// What the hook has seen of Alt and the switcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AltKeys {
    left: bool,
    right: bool,
    phase: Phase,
    /// Keys were swallowed since Alt went down and Windows saw none of
    /// them: Alt's release must be masked.
    used: bool,
    /// The keys taken and not yet released ([`bit`]).
    taken: u8,
}

impl AltKeys {
    /// One key event at `now`: virtual key `vk`, `up` for a release.
    /// `held` reads the keys Windows has down, asked only for a Tab, an Alt
    /// that repeats, and while the switcher is open; `letter` what the key
    /// types on the user's keyboard, asked only while the switcher is open.
    pub fn key(
        &mut self,
        vk: u32,
        up: bool,
        now: Instant,
        held: impl FnOnce() -> Held,
        letter: impl FnOnce() -> Option<char>,
    ) -> AltVerdict {
        if matches!(vk, VK_MENU | VK_LMENU | VK_RMENU) {
            return self.alt_key(vk != VK_RMENU, up, held);
        }
        if self.is_overdue(now) {
            // The UI never showed the switcher: Windows has the keys, and
            // this Tab opens its own.
            self.phase = Phase::HandedOn;
            self.used = false;
            self.taken = 0;
        }
        let bit = bit(vk);
        if up {
            let was_taken = bit.is_some_and(|bit| self.taken & bit != 0);
            if let Some(bit) = bit {
                self.taken &= !bit;
            }
            return if was_taken {
                AltVerdict::Swallow
            } else {
                AltVerdict::Pass
            };
        }
        if !self.alt_down() {
            return AltVerdict::Pass;
        }
        if !self.is_open() {
            return self.closed_key(vk, now, held);
        }
        let held = held();
        if !held.alt {
            *self = Self::default();
            return AltVerdict::LetGo;
        }
        let Some(bit) = bit else {
            return AltVerdict::Pass;
        };
        self.taken |= bit;
        let Some(key) = open_key(vk, held.shift, letter) else {
            // An accent that waits for its letter: the filter does without,
            // and the app behind never sees it.
            return AltVerdict::Swallow;
        };
        if key == SwitchKey::Cancel {
            self.phase = Phase::Shut;
        }
        AltVerdict::Take(key)
    }

    /// Whether the switcher opened [`ANSWER_WITHIN`] ago and nobody said yet
    /// that it shows: the next key goes to Windows ([`Self::key`]).
    #[must_use]
    pub fn is_overdue(self, now: Instant) -> bool {
        matches!(self.phase, Phase::Open { at, answered: false }
            if now.saturating_duration_since(at) >= ANSWER_WITHIN)
    }

    /// The dock's UI is showing the switcher: from now on it has the keys
    /// until Alt is released.
    pub fn answered(&mut self) {
        if let Phase::Open { at, .. } = self.phase {
            self.phase = Phase::Open { at, answered: true };
        }
    }

    /// The dock's UI didn't show the switcher in time: from now until Alt
    /// is released Windows has Alt+Tab. Whether it was waiting, so the
    /// caller hands the Tab to Windows and closes the switcher.
    pub fn hand_on(&mut self) -> bool {
        if !matches!(
            self.phase,
            Phase::Open {
                answered: false,
                ..
            }
        ) {
            return false;
        }
        self.phase = Phase::HandedOn;
        self.used = false;
        self.taken = 0;
        true
    }

    /// A window in the switcher was pressed with the mouse: it closed while
    /// Alt may still be down. As after Esc, Alt's release is masked, or it
    /// would open the menu of the window that came forward, and a Tab opens
    /// the switcher again.
    pub fn pressed(&mut self) {
        if self.is_open() {
            self.phase = Phase::Shut;
        }
    }

    /// Whether the switcher is open.
    #[must_use]
    pub fn is_open(self) -> bool {
        matches!(self.phase, Phase::Open { .. })
    }

    /// Whether keys were swallowed since Alt went down, so its release
    /// must be masked. For the hook's own removal while Alt is still down.
    #[must_use]
    pub fn needs_mask(self) -> bool {
        self.used && self.alt_down()
    }

    fn alt_down(self) -> bool {
        self.left || self.right
    }

    /// A key while Alt is down and the switcher is shut: only Tab opens it.
    fn closed_key(&mut self, vk: u32, now: Instant, held: impl FnOnce() -> Held) -> AltVerdict {
        if vk != VK_TAB || self.phase == Phase::HandedOn {
            // Windows sees a key between Alt's press and release.
            self.used = false;
            return AltVerdict::Pass;
        }
        let held = held();
        if !held.alt || held.ctrl || held.win {
            if !held.alt {
                // Alt's release went to a window the hook can't see.
                *self = Self::default();
            }
            return AltVerdict::Pass;
        }
        if self.taken & TAB != 0 {
            // A Tab held after Esc: the switcher stays shut.
            return AltVerdict::Swallow;
        }
        self.phase = Phase::Open {
            at: now,
            answered: false,
        };
        self.used = true;
        self.taken |= TAB;
        AltVerdict::Take(SwitchKey::Open { back: held.shift })
    }

    fn alt_key(&mut self, left: bool, up: bool, held: impl FnOnce() -> Held) -> AltVerdict {
        if !up {
            // Down already, or so it seems: a held Alt repeats, and Windows
            // has it down. If not, its release was never heard.
            let unheard = self.alt_down() && !held().alt;
            let was_open = unheard && self.is_open();
            if unheard || !self.alt_down() {
                *self = Self::default();
            }
            if left {
                self.left = true;
            } else {
                self.right = true;
            }
            return if was_open {
                AltVerdict::LetGo
            } else {
                AltVerdict::Pass
            };
        }
        if left {
            self.left = false;
        } else {
            self.right = false;
        }
        if self.alt_down() {
            return AltVerdict::Pass;
        }
        let open = self.is_open();
        let used = self.used;
        *self = Self::default();
        match (open, used) {
            (true, _) => AltVerdict::TakeMaskThenPass(SwitchKey::Choose),
            (false, true) => AltVerdict::MaskThenPass,
            (false, false) => AltVerdict::Pass,
        }
    }
}

const TAB: u8 = 1;

/// The bit of a key the switcher may take: Tab, Esc, Enter, Backspace, the
/// arrows, then all that type together (one press each, never held).
fn bit(vk: u32) -> Option<u8> {
    match vk {
        VK_TAB => Some(TAB),
        VK_ESCAPE => Some(1 << 1),
        VK_RETURN => Some(1 << 2),
        VK_BACK => Some(1 << 3),
        VK_LEFT..=VK_DOWN => Some(1 << 4),
        _ if types(vk) => Some(1 << 5),
        _ => None,
    }
}

/// Whether the key types something on some keyboard: the letters, digits,
/// Space and the number pad, and the keys that are ö, ş or ж on one and a
/// bracket on another. Never Shift or another key that is held.
const fn types(vk: u32) -> bool {
    matches!(
        vk,
        VK_SPACE | VK_0..=VK_9 | VK_A..=VK_Z | VK_NUMPAD0..=VK_DIVIDE | VK_OEM_1..=VK_ABNT_C2
            | VK_OEM_4..=VK_OEM_8 | VK_OEM_102
    )
}

/// What `vk` does while the switcher is open.
fn open_key(vk: u32, shift: bool, letter: impl FnOnce() -> Option<char>) -> Option<SwitchKey> {
    let key = match vk {
        VK_TAB => SwitchKey::Move(if shift { Step::Back } else { Step::Next }),
        VK_RIGHT => SwitchKey::Move(Step::Next),
        VK_LEFT => SwitchKey::Move(Step::Back),
        VK_UP => SwitchKey::Move(Step::Up),
        VK_DOWN => SwitchKey::Move(Step::Down),
        VK_ESCAPE => SwitchKey::Cancel,
        VK_RETURN => SwitchKey::Choose,
        VK_BACK => SwitchKey::Erase,
        _ => {
            let key = matches!(vk, VK_0..=VK_9 | VK_A..=VK_Z)
                .then(|| char::from_u32(vk))
                .flatten()
                .map(|key| key.to_ascii_lowercase());
            let letter = letter().filter(|letter| !letter.is_control()).or(key)?;
            SwitchKey::Type(Typed { letter, key })
        }
    };
    Some(key)
}

/// Whether Alt's release `released` after the switcher opened at `opened`
/// switches straight to the previous window: quick, and nothing shown.
#[must_use]
pub fn is_quick(opened: Instant, released: Instant, shown: bool) -> bool {
    !shown && released.saturating_duration_since(opened) < QUICK_SWITCH
}

/// Whether a window that another one owns stands in the switcher on its own.
/// `owners_shown`: for its owner, that one's owner and so on, whether it is
/// shown. A dialog is reached with its app's window. With none of them shown
/// there is nothing to reach it with (KD-458): "System Properties" belongs to
/// a hidden window, has no button on the taskbar, and Windows' own Alt+Tab
/// lists it.
pub fn stands_alone(owners_shown: impl IntoIterator<Item = bool>) -> bool {
    let mut owned = false;
    for shown in owners_shown {
        if shown {
            return false;
        }
        owned = true;
    }
    owned
}

/// Where a window goes in the switcher, first to last: by last use, as in
/// Windows' own. To sort the windows by it, front first, so those with the
/// same place keep Windows' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// In front at some time since the dock started: by when, the last one 0.
    /// Not by what lies on what: an always-on-top window is over the one in
    /// use, so the second from the top was the one in use itself, or another
    /// always-on-top one, at every Alt+Tab (KD-407). Nor by whether it is
    /// minimised: the one minimised a moment ago stood last of all (KD-440).
    Used(usize),
    /// Open and not in front since then: what lies higher was used later.
    Unused,
    /// The same, and always on top, which says nothing about its last use.
    UnusedOnTop,
    /// Minimised, and not in front since then either. Windows puts a window
    /// that is minimised under all others, so the lowest one was in use last.
    UnusedMinimized(Reverse<usize>),
}

impl Place {
    /// `used`: how many windows were in front since this one was, if it was.
    /// `over`: how many windows lie over it.
    #[must_use]
    pub fn of(minimized: bool, used: Option<usize>, on_top: bool, over: usize) -> Self {
        match used {
            Some(since) => Self::Used(since),
            None if minimized => Self::UnusedMinimized(Reverse(over)),
            None if on_top => Self::UnusedOnTop,
            None => Self::Unused,
        }
    }
}

/// A window in the switcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchWindow {
    pub id: String,
    pub title: String,
    pub app: String,
}

/// The switcher's windows, its filter and its selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchList {
    all: Vec<SwitchWindow>,
    filter: String,
    /// The same keys on an English keyboard.
    keys: String,
    /// Into [`Self::shown`].
    selected: usize,
    /// The window it was opened from: typing chooses it only if nothing else
    /// matches.
    from: Option<String>,
    /// The window it opened on: chosen again once the filter is empty.
    opened: Option<String>,
}

impl SwitchList {
    /// The windows by their [`Place`] with `foreground` moved to the top,
    /// and the selection on the second one, as Windows has it; on the last
    /// one when `back` (Alt+Shift+Tab).
    #[must_use]
    pub fn new(mut windows: Vec<SwitchWindow>, foreground: Option<&str>, back: bool) -> Self {
        if let Some(at) = foreground.and_then(|id| windows.iter().position(|w| w.id == id)) {
            let front = windows.remove(at);
            windows.insert(0, front);
        }
        let selected = if back {
            windows.len().saturating_sub(1)
        } else {
            usize::from(windows.len() > 1)
        };
        let id = |at: usize| windows.get(at).map(|window| window.id.clone());
        let (from, opened) = (id(0), id(selected));
        Self {
            all: windows,
            filter: String::new(),
            keys: String::new(),
            selected,
            from,
            opened,
        }
    }

    /// The windows the filter lets through, in order.
    #[must_use]
    pub fn shown(&self) -> Vec<&SwitchWindow> {
        let mut filters = vec![fold(&self.filter)];
        // Typed in another script.
        if filters.iter().any(|filter| !filter.is_ascii()) {
            filters.push(fold(&self.keys));
        }
        let fits = |name: &str| {
            let name = fold(name);
            filters
                .iter()
                .any(|filter| name.contains(filter.trim_start()))
        };
        self.all
            .iter()
            .filter(|w| self.filter.is_empty() || fits(&w.title) || fits(&w.app))
            .collect()
    }

    /// The chosen window, if any is shown.
    #[must_use]
    pub fn selected(&self) -> Option<&SwitchWindow> {
        self.shown().get(self.selected).copied()
    }

    /// Where the selection is in [`Self::shown`].
    #[must_use]
    pub fn selected_at(&self) -> usize {
        self.selected
    }

    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Moves the selection, round the ends; `rows` is how the windows of
    /// [`Self::shown`] are laid out.
    pub fn step(&mut self, step: Step, rows: &Rows) {
        let count = self.shown().len();
        if count == 0 {
            return;
        }
        self.selected = match step {
            Step::Next => (self.selected + 1) % count,
            Step::Back => (self.selected + count - 1) % count,
            Step::Up | Step::Down => rows.beside(self.selected, step == Step::Up).min(count - 1),
        };
    }

    /// The pointer is on window `id`: it is chosen. `false`: it is not shown
    /// (any more).
    pub fn point(&mut self, id: &str) -> bool {
        let Some(at) = self.shown().iter().position(|window| window.id == id) else {
            return false;
        };
        self.selected = at;
        true
    }

    /// Window `id` closed: it goes, and the selection stays on its window,
    /// or on the next one if it was that window's. `false`: there is none.
    pub fn close(&mut self, id: &str) -> bool {
        let before = self.shown().iter().position(|window| window.id == id);
        let count = self.all.len();
        self.all.retain(|window| window.id != id);
        if before.is_some_and(|at| at < self.selected) {
            self.selected -= 1;
        }
        let shown = self.shown().len();
        self.selected = self.selected.min(shown.saturating_sub(1));
        self.all.len() < count
    }

    /// A character typed: the filter narrows and the selection goes to
    /// the first match.
    pub fn type_char(&mut self, typed: Typed) {
        self.filter.push(typed.letter);
        self.keys.push(typed.key.unwrap_or(typed.letter));
        self.choose_match();
    }

    /// After the filter changed: the first window it lets through that isn't
    /// the one the switcher was opened from, or that one if it is the only
    /// one. With no filter, the window the switcher opened on.
    fn choose_match(&mut self) {
        let shown = self.shown();
        self.selected = if self.filter.is_empty() {
            let opened = shown
                .iter()
                .position(|w| Some(&w.id) == self.opened.as_ref());
            opened.unwrap_or(usize::from(shown.len() > 1))
        } else {
            let other = shown.iter().position(|w| Some(&w.id) != self.from.as_ref());
            other.unwrap_or(0)
        };
    }

    /// Backspace: the filter widens and the selection goes to the first.
    pub fn erase(&mut self) {
        self.keys.pop();
        if self.filter.pop().is_some() {
            self.choose_match();
        }
    }

    /// Acts on a key the hook took, other than opening, cancelling or
    /// choosing.
    pub fn apply(&mut self, key: SwitchKey, rows: &Rows) {
        match key {
            SwitchKey::Move(step) => self.step(step, rows),
            SwitchKey::Type(typed) => self.type_char(typed),
            SwitchKey::Erase => self.erase(),
            SwitchKey::Open { .. } | SwitchKey::Cancel | SwitchKey::Choose => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::switcher_rows::Room;

    const ALT: Held = Held {
        win: false,
        shift: false,
        ctrl: false,
        alt: true,
    };

    #[test]
    fn a_dialog_stands_alone_when_no_window_on_the_screen_owns_it() {
        // System Properties: its owner is hidden.
        assert!(stands_alone([false]));
        assert!(stands_alone([false, false]));
        // An app's own dialog, and a dialog of such a dialog.
        assert!(!stands_alone([true]));
        assert!(!stands_alone([false, true]));
        // Nobody's: the taskbar's rule has it.
        assert!(!stands_alone([]));
    }
    const SHIFT_ALT: Held = Held {
        win: false,
        shift: true,
        ctrl: false,
        alt: true,
    };

    fn down(keys: &mut AltKeys, vk: u32) -> AltVerdict {
        keys.key(vk, false, Instant::now(), || ALT, || None)
    }

    fn up(keys: &mut AltKeys, vk: u32) -> AltVerdict {
        keys.key(vk, true, Instant::now(), || ALT, || None)
    }

    /// A letter that is the same on an English keyboard.
    fn typed(letter: char) -> SwitchKey {
        SwitchKey::Type(Typed {
            letter,
            key: Some(letter),
        })
    }

    fn opened(keys: &mut AltKeys) {
        assert_eq!(down(keys, VK_LMENU), AltVerdict::Pass);
        assert_eq!(
            down(keys, VK_TAB),
            AltVerdict::Take(SwitchKey::Open { back: false })
        );
        keys.answered();
    }

    #[test]
    fn alt_tab_opens_tab_moves_and_release_chooses() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        assert_eq!(up(&mut keys, VK_TAB), AltVerdict::Swallow);
        assert_eq!(
            down(&mut keys, VK_TAB),
            AltVerdict::Take(SwitchKey::Move(Step::Next))
        );
        assert_eq!(
            keys.key(VK_TAB, false, Instant::now(), || SHIFT_ALT, || None),
            AltVerdict::Take(SwitchKey::Move(Step::Back))
        );
        assert_eq!(up(&mut keys, VK_TAB), AltVerdict::Swallow);
        assert_eq!(
            up(&mut keys, VK_LMENU),
            AltVerdict::TakeMaskThenPass(SwitchKey::Choose)
        );
        assert_eq!(keys, AltKeys::default());
    }

    #[test]
    fn alt_shift_tab_opens_backwards() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        assert_eq!(
            keys.key(VK_TAB, false, Instant::now(), || SHIFT_ALT, || None),
            AltVerdict::Take(SwitchKey::Open { back: true })
        );
    }

    /// Kaleo hung while the switcher was open and Windows let Alt's release
    /// by: what is typed afterwards belongs to the window in front.
    #[test]
    fn an_alt_let_go_unheard_closes_the_switcher() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        keys.answered();
        let without = Held { alt: false, ..ALT };
        let verdict = keys.key(0x43, false, Instant::now(), || without, || None);
        assert_eq!(verdict, AltVerdict::LetGo);
        assert_eq!(keys, AltKeys::default());
        assert_eq!(down(&mut keys, 0x44), AltVerdict::Pass);
    }

    /// As above, and Alt+Tab is the next thing pressed: it opens the
    /// switcher anew. An Alt that is held only repeats.
    #[test]
    fn alt_tab_opens_again_after_an_alt_let_go_unheard() {
        for alt in [VK_LMENU, VK_RMENU] {
            let mut keys = AltKeys::default();
            opened(&mut keys);
            keys.answered();
            up(&mut keys, VK_TAB);
            assert_eq!(down(&mut keys, alt), AltVerdict::Pass, "a repeat");
            assert!(keys.is_open());
            let without = Held { alt: false, ..ALT };
            let verdict = keys.key(alt, false, Instant::now(), || without, || None);
            assert_eq!(verdict, AltVerdict::LetGo);
            let again = AltVerdict::Take(SwitchKey::Open { back: false });
            assert_eq!(down(&mut keys, VK_TAB), again);
            let chosen = AltVerdict::TakeMaskThenPass(SwitchKey::Choose);
            assert_eq!(up(&mut keys, alt), chosen);
        }
    }

    #[test]
    fn arrows_letters_and_backspace_while_open() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        let cases = [
            (VK_RIGHT, SwitchKey::Move(Step::Next)),
            (VK_DOWN, SwitchKey::Move(Step::Down)),
            (VK_LEFT, SwitchKey::Move(Step::Back)),
            (VK_UP, SwitchKey::Move(Step::Up)),
            (0x43, typed('c')),
            (0x37, typed('7')),
            (VK_BACK, SwitchKey::Erase),
            (VK_RETURN, SwitchKey::Choose),
        ];
        for (vk, want) in cases {
            assert_eq!(down(&mut keys, vk), AltVerdict::Take(want), "{vk:#x}");
            assert_eq!(up(&mut keys, vk), AltVerdict::Swallow, "{vk:#x}");
        }
        // Not the switcher's: F4 passes.
        assert_eq!(down(&mut keys, 0x73), AltVerdict::Pass);
    }

    /// KD-165: the ö key and its neighbours went to the app behind.
    #[test]
    fn letters_of_every_keyboard_are_typed() {
        const O_UMLAUT: u32 = 0xC0;
        let mut keys = AltKeys::default();
        opened(&mut keys);
        for (vk, letter, key) in [
            (O_UMLAUT, 'ö', None),
            (0x43, 'с', Some('c')),
            (0x32, 'é', Some('2')),
            (VK_SPACE, ' ', None),
            (0x67, '7', None),
        ] {
            let verdict = keys.key(vk, false, Instant::now(), || ALT, || Some(letter));
            let want = SwitchKey::Type(Typed { letter, key });
            assert_eq!(verdict, AltVerdict::Take(want), "{letter}");
            assert_eq!(up(&mut keys, vk), AltVerdict::Swallow, "{letter}");
        }
        // An accent before its letter types nothing yet, and stays here.
        assert_eq!(down(&mut keys, 0xDD), AltVerdict::Swallow);
        assert_eq!(up(&mut keys, 0xDD), AltVerdict::Swallow);
        // Shift is never taken, down or up, whatever else is held.
        assert!(matches!(down(&mut keys, 0x41), AltVerdict::Take(_)));
        for shift in [0x10, 0xA0, 0xA1] {
            assert_eq!(down(&mut keys, shift), AltVerdict::Pass);
            assert_eq!(up(&mut keys, shift), AltVerdict::Pass);
        }
        assert_eq!(up(&mut keys, 0x41), AltVerdict::Swallow);
    }

    #[test]
    fn esc_cancels_and_the_release_is_masked() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        assert_eq!(
            down(&mut keys, VK_ESCAPE),
            AltVerdict::Take(SwitchKey::Cancel)
        );
        assert!(!keys.is_open());
        assert_eq!(up(&mut keys, VK_ESCAPE), AltVerdict::Swallow);
        // A held Tab's repeat doesn't open it again.
        assert_eq!(down(&mut keys, VK_TAB), AltVerdict::Swallow);
        assert_eq!(up(&mut keys, VK_TAB), AltVerdict::Swallow);
        assert!(keys.needs_mask());
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::MaskThenPass);
    }

    #[test]
    fn a_press_closes_it_and_the_release_is_masked() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        keys.pressed();
        assert!(!keys.is_open());
        assert!(keys.needs_mask());
        // The Tab that opened it was let go of or not: never Windows' own.
        assert_eq!(up(&mut keys, VK_TAB), AltVerdict::Swallow);
        // Again while Alt is still held.
        assert_eq!(
            down(&mut keys, VK_TAB),
            AltVerdict::Take(SwitchKey::Open { back: false })
        );
        keys.pressed();
        up(&mut keys, VK_TAB);
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::MaskThenPass);
        // Nothing open: a press says nothing.
        keys.pressed();
        assert_eq!(keys, AltKeys::default());
    }

    #[test]
    fn without_alt_every_key_passes() {
        let mut keys = AltKeys::default();
        for vk in [VK_TAB, VK_ESCAPE, VK_LEFT, 0x41, VK_RETURN] {
            assert_eq!(down(&mut keys, vk), AltVerdict::Pass);
            assert_eq!(up(&mut keys, vk), AltVerdict::Pass);
        }
        assert_eq!(down(&mut keys, VK_LMENU), AltVerdict::Pass);
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::Pass);
    }

    #[test]
    fn other_alt_shortcuts_pass_and_are_not_masked() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        // Alt+F4, Alt+Esc, Alt+letter: Windows' and the app's own.
        for vk in [0x73, VK_ESCAPE, 0x46] {
            assert_eq!(down(&mut keys, vk), AltVerdict::Pass);
            assert_eq!(up(&mut keys, vk), AltVerdict::Pass);
        }
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::Pass);
    }

    #[test]
    fn ctrl_alt_tab_and_win_alt_tab_stay_windows() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        let ctrl = Held { ctrl: true, ..ALT };
        assert_eq!(
            keys.key(VK_TAB, false, Instant::now(), || ctrl, || None),
            AltVerdict::Pass
        );
        let win = Held { win: true, ..ALT };
        assert_eq!(
            keys.key(VK_TAB, false, Instant::now(), || win, || None),
            AltVerdict::Pass
        );
    }

    #[test]
    fn an_unanswered_switcher_gives_the_next_tab_to_windows() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        let start = Instant::now();
        assert!(matches!(
            keys.key(VK_TAB, false, start, || ALT, || None),
            AltVerdict::Take(_)
        ));
        keys.key(VK_TAB, true, start, || ALT, || None);
        let late = start + ANSWER_WITHIN;
        assert_eq!(
            keys.key(VK_TAB, false, late, || ALT, || None),
            AltVerdict::Pass
        );
        assert!(!keys.is_open());
        assert_eq!(
            keys.key(VK_TAB, true, late, || ALT, || None),
            AltVerdict::Pass
        );
        // Windows' switcher is up: Alt's release goes to it as it is.
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::Pass);
    }

    /// KD-439: the card was laid out as the time ran out, and flashed up over
    /// Windows' own switcher.
    #[test]
    fn a_switcher_that_windows_was_faster_than_never_shows() {
        let answer = Answer::new();
        answer.wait();
        assert!(answer.give_up());
        assert!(!answer.show(answer.opening()));
        assert!(!answer.is_shown());
        // The other way round Windows isn't given the keys, however late.
        answer.wait();
        assert!(answer.show(answer.opening()));
        assert!(!answer.give_up());
        assert!(answer.is_shown());
        assert!(answer.show(answer.opening()), "drawn again while it shows");
    }

    #[test]
    fn what_is_left_of_one_alt_tab_shows_nothing_of_the_next() {
        let answer = Answer::new();
        assert!(!answer.show(answer.opening()), "nothing was pressed yet");
        answer.wait();
        let first = answer.opening();
        assert!(answer.give_up());
        answer.wait();
        assert!(!answer.show(first));
        assert!(!answer.is_shown());
        assert!(answer.show(answer.opening()));
    }

    #[test]
    fn showing_and_giving_up_at_once_has_one_winner() {
        let answer = Answer::new();
        for _ in 0..2_000 {
            answer.wait();
            let opening = answer.opening();
            let start = std::sync::Barrier::new(2);
            let (shown, given) = std::thread::scope(|scope| {
                let show = scope.spawn(|| {
                    start.wait();
                    answer.show(opening)
                });
                start.wait();
                let given = answer.give_up();
                (show.join().ok(), given)
            });
            assert_eq!(shown, Some(!given));
            assert_eq!(answer.is_shown(), !given);
        }
    }

    #[test]
    fn a_switcher_is_overdue_once_its_time_ran_out_and_nobody_answered() {
        let mut keys = AltKeys::default();
        let start = Instant::now();
        assert!(!keys.is_overdue(start));
        down(&mut keys, VK_LMENU);
        keys.key(VK_TAB, false, start, || ALT, || None);
        assert!(!keys.is_overdue(start));
        assert!(keys.is_overdue(start + ANSWER_WITHIN));
        keys.answered();
        assert!(!keys.is_overdue(start + ANSWER_WITHIN));
    }

    #[test]
    fn handing_on_gives_windows_the_rest() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        assert!(matches!(down(&mut keys, VK_TAB), AltVerdict::Take(_)));
        assert!(keys.hand_on());
        assert!(!keys.hand_on());
        assert_eq!(up(&mut keys, VK_TAB), AltVerdict::Pass);
        assert_eq!(down(&mut keys, VK_TAB), AltVerdict::Pass);
        assert_eq!(up(&mut keys, VK_LMENU), AltVerdict::Pass);
        let mut shown = AltKeys::default();
        opened(&mut shown);
        assert!(!shown.hand_on());
        assert!(shown.is_open());
    }

    #[test]
    fn an_answered_switcher_keeps_the_keys() {
        let mut keys = AltKeys::default();
        opened(&mut keys);
        let late = Instant::now() + ANSWER_WITHIN * 4;
        assert_eq!(
            keys.key(VK_TAB, false, late, || ALT, || None),
            AltVerdict::Take(SwitchKey::Move(Step::Next))
        );
    }

    #[test]
    fn a_missed_alt_release_never_takes_a_plain_tab() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_LMENU);
        assert_eq!(
            keys.key(VK_TAB, false, Instant::now(), Held::default, || None),
            AltVerdict::Pass
        );
        assert_eq!(keys, AltKeys::default());
    }

    #[test]
    fn right_alt_works_and_both_release_once() {
        let mut keys = AltKeys::default();
        down(&mut keys, VK_RMENU);
        down(&mut keys, VK_LMENU);
        assert!(matches!(down(&mut keys, VK_TAB), AltVerdict::Take(_)));
        assert_eq!(up(&mut keys, VK_RMENU), AltVerdict::Pass);
        assert_eq!(
            up(&mut keys, VK_LMENU),
            AltVerdict::TakeMaskThenPass(SwitchKey::Choose)
        );
    }

    #[test]
    fn a_quick_alt_tab_switches_without_showing() {
        let start = Instant::now();
        assert!(is_quick(start, start + Duration::from_millis(90), false));
        assert!(!is_quick(start, start + QUICK_SWITCH, false));
        assert!(!is_quick(start, start + Duration::from_millis(90), true));
    }

    fn window(id: &str, title: &str, app: &str) -> SwitchWindow {
        SwitchWindow {
            id: id.into(),
            title: title.into(),
            app: app.into(),
        }
    }

    fn three() -> Vec<SwitchWindow> {
        vec![
            window("1", "Inbox", "Mail"),
            window("2", "Notes.txt", "Notepad"),
            window("3", "Budget", "Excel"),
        ]
    }

    /// In one row.
    fn rows() -> Rows {
        Rows::default()
    }

    fn ids(list: &SwitchList) -> Vec<&str> {
        list.shown().iter().map(|w| w.id.as_str()).collect()
    }

    #[test]
    fn the_foreground_window_is_first_and_the_second_is_chosen() {
        let list = SwitchList::new(three(), Some("2"), false);
        assert_eq!(ids(&list), ["2", "1", "3"]);
        assert_eq!(list.selected().map(|w| w.id.as_str()), Some("1"));
        let back = SwitchList::new(three(), Some("2"), true);
        assert_eq!(back.selected().map(|w| w.id.as_str()), Some("3"));
        let alone = SwitchList::new(vec![window("9", "Only", "App")], None, false);
        assert_eq!(alone.selected_at(), 0);
        assert_eq!(SwitchList::new(Vec::new(), None, false).selected(), None);
    }

    /// The windows as (id, minimised, always on top), front first, in the
    /// switcher's order. `used`: the ids by last use.
    fn placed(windows: &[(&'static str, bool, bool)], used: &[&'static str]) -> Vec<&'static str> {
        let mut windows: Vec<_> = windows.iter().enumerate().collect();
        windows.sort_by_key(|&(over, &(id, minimized, on_top))| {
            let used = used.iter().position(|w| *w == id);
            Place::of(minimized, used, on_top, over)
        });
        windows.into_iter().map(|(_, &(id, ..))| id).collect()
    }

    #[test]
    fn an_always_on_top_window_is_where_it_was_used_last() {
        let windows = [
            ("top", false, true),
            ("b", false, false),
            ("a", false, false),
            ("c", false, false),
        ];
        // b in front, a before it, the always-on-top one long ago.
        let order = placed(&windows, &["b", "a", "c", "top"]);
        assert_eq!(order, ["b", "a", "c", "top"]);
        // Used just now, it is the one before.
        assert_eq!(placed(&windows, &["b", "top", "a", "c"])[1], "top");
        // Right after the dock's start only the one in front is known.
        assert_eq!(placed(&windows, &["b"]), ["b", "a", "c", "top"]);
        assert_eq!(placed(&windows, &[]), ["b", "a", "c", "top"]);
    }

    /// KD-440: ten of the owner's thirteen windows were minimised, and the
    /// browser they had just put away was the last card.
    #[test]
    fn a_minimised_window_is_where_it_was_used_last() {
        let windows = [
            ("a", false, false),
            ("b", false, false),
            ("m1", true, false),
            ("m2", true, false),
            ("browser", true, false),
        ];
        let order = placed(&windows, &["a", "browser", "m1", "b", "m2"]);
        assert_eq!(order, ["a", "browser", "m1", "b", "m2"]);
        // Every one of them minimised, too.
        let away = windows.map(|(id, ..)| (id, true, false));
        assert_eq!(placed(&away, &["b", "a", "browser", "m2", "m1"])[1], "a");
    }

    #[test]
    fn minimised_windows_nobody_used_are_last_the_lowest_first() {
        let windows = [
            ("top", true, true),
            ("a", false, false),
            ("new", false, false),
            ("m1", true, false),
            ("m2", true, false),
        ];
        let order = placed(&windows, &["m1", "a"]);
        assert_eq!(order, ["m1", "a", "new", "m2", "top"]);
    }

    #[test]
    fn steps_go_round_the_ends() {
        let mut list = SwitchList::new(three(), None, false);
        list.step(Step::Next, &rows());
        assert_eq!(list.selected_at(), 2);
        list.step(Step::Next, &rows());
        assert_eq!(list.selected_at(), 0);
        list.step(Step::Back, &rows());
        assert_eq!(list.selected_at(), 2);
    }

    #[test]
    fn typing_filters_by_title_or_app() {
        let mut list = SwitchList::new(three(), None, false);
        list.apply(typed('n'), &rows());
        list.apply(typed('o'), &rows());
        assert_eq!(list.filter(), "no");
        assert_eq!(ids(&list), ["2"]);
        assert_eq!(list.selected_at(), 0);
        list.apply(SwitchKey::Erase, &rows());
        assert_eq!(ids(&list), ["1", "2"]);
        list.apply(SwitchKey::Erase, &rows());
        list.apply(typed('x'), &rows());
        list.apply(typed('c'), &rows());
        assert_eq!(ids(&list), ["3"]);
    }

    /// KD-165: names in the user's own language, and Latin ones while a
    /// Russian keyboard is on.
    #[test]
    fn typing_finds_names_in_every_language() {
        let windows = vec![
            window("1", "Übersicht - Müller", "Tabellen"),
            window("2", "Без имени", "Блокнот"),
            window("3", "New Tab", "Google Chrome"),
            window("4", "İstanbul Kart", "Ödeme"),
        ];
        let find = |keys: &[(char, Option<char>)]| {
            let mut list = SwitchList::new(windows.clone(), None, false);
            for &(letter, key) in keys {
                list.apply(SwitchKey::Type(Typed { letter, key }), &rows());
            }
            ids(&list).join(" ")
        };
        let plain = |text: &str| -> Vec<(char, Option<char>)> {
            text.chars().map(|one| (one, Some(one))).collect()
        };
        assert_eq!(find(&plain("mull")), "1");
        assert_eq!(find(&plain("istanb")), "4");
        assert_eq!(find(&plain("new t")), "3");
        assert_eq!(find(&[('ü', None), ('b', Some('b'))]), "1");
        assert_eq!(find(&[('ö', None), ('d', Some('d'))]), "4");
        let bloknot = [('б', None), ('л', Some('k')), ('о', Some('j'))];
        assert_eq!(find(&bloknot), "2");
        let chrome = [('с', Some('c')), ('р', Some('h')), ('к', Some('r'))];
        assert_eq!(find(&chrome), "3");
        assert_eq!(find(&[('ж', None), ('ж', None)]), "");
    }

    /// The card as the page draws it, with the field over its rows.
    #[test]
    fn up_and_down_go_between_the_rows() {
        let mut list = SwitchList::new(three(), None, false);
        // Two over one.
        let room = Room {
            width: 720.0,
            height: 900.0,
        };
        let rows = room.rows(&[Some((1600.0, 1000.0)); 3], 168.0, false, 0.0);
        assert_eq!(rows.rows.len(), 2);
        for (step, at) in [
            (Step::Down, 2),
            (Step::Up, 0),
            (Step::Up, 2),
            (Step::Back, 1),
            (Step::Down, 2),
        ] {
            list.step(step, &rows);
            assert_eq!(list.selected_at(), at, "{step:?}");
        }
        // In one row they stay.
        list.step(Step::Up, &Rows::default());
        assert_eq!(list.selected_at(), 2);
    }

    #[test]
    fn the_pointer_chooses_what_is_shown() {
        let mut list = SwitchList::new(three(), None, false);
        let first = ids(&list)[0].to_owned();
        assert!(list.point(&first));
        assert_eq!(list.selected_at(), 0);
        assert!(!list.point("gone"));
        assert_eq!(list.selected_at(), 0);
    }

    #[test]
    fn a_closed_window_goes_and_the_selection_stays() {
        let open = SwitchList::new(three(), None, false);
        let id = |at: usize| ids(&open)[at].to_owned();
        // Before the chosen one, the chosen one, and the last.
        let mut list = open.clone();
        assert!(list.close(&id(0)));
        assert_eq!(list.selected().map(|w| w.id.clone()), Some(id(1)));
        let mut list = open.clone();
        assert!(list.close(&id(1)));
        assert_eq!(list.selected().map(|w| w.id.clone()), Some(id(2)));
        assert!(list.close(&id(2)));
        assert_eq!(list.selected().map(|w| w.id.clone()), Some(id(0)));
        assert!(!list.close(&id(2)));
        assert!(list.close(&id(0)));
        assert_eq!(list.selected(), None);
    }

    /// The window you come from is the last one you look for.
    #[test]
    fn typing_chooses_another_window_than_the_one_you_come_from() {
        let mut list = SwitchList::new(three(), None, false);
        let chosen = |list: &SwitchList| list.selected().map(|w| w.id.clone());
        // "n" is in Inbox, where you are, and in Notes.txt.
        list.apply(typed('n'), &rows());
        assert_eq!(ids(&list), ["1", "2"]);
        assert_eq!(chosen(&list).as_deref(), Some("2"));
        // Only Inbox has "nb".
        list.apply(typed('b'), &rows());
        assert_eq!(chosen(&list).as_deref(), Some("1"));
        list.apply(SwitchKey::Erase, &rows());
        assert_eq!(chosen(&list).as_deref(), Some("2"));
        // Without a filter, the window it opened on.
        for back in [false, true] {
            let mut list = SwitchList::new(three(), None, back);
            let opened = chosen(&list);
            list.apply(typed('n'), &rows());
            list.apply(SwitchKey::Erase, &rows());
            assert_eq!(chosen(&list), opened, "{back}");
        }
        // Once that one is closed, as if opened now.
        let mut list = SwitchList::new(three(), None, false);
        list.close("2");
        list.apply(typed('n'), &rows());
        list.apply(SwitchKey::Erase, &rows());
        assert_eq!(chosen(&list).as_deref(), Some("3"));
    }

    #[test]
    fn no_match_chooses_nothing() {
        let mut list = SwitchList::new(three(), None, false);
        list.apply(typed('q'), &rows());
        assert!(list.shown().is_empty());
        list.step(Step::Next, &rows());
        assert_eq!(list.selected(), None);
        list.erase();
        assert_eq!(list.shown().len(), 3);
        list.erase();
        assert_eq!(list.filter(), "");
    }
}
