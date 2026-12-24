//! The taskbar's Windows-key shortcuts, taken over for the dock while it
//! stands in for the taskbar: Win+1 to Win+9 and Win+0 act on the dock's
//! apps, Win+T gives the dock the keyboard, Win+B its tray. Pure logic: a
//! low-level keyboard hook (`win::shortcut_keys`) hands every key event to
//! [`Keys::key`] and does what it answers.
//!
//! Only these keys are ever taken, and only while a Windows key is down;
//! every other key passes straight on. When a combination was taken,
//! Windows would see the Windows key go down and up with nothing between
//! and open Start, so an unassigned key ([`MASK_KEY`]) is pressed and
//! released just before the Windows key's release passes on.

use std::time::{Duration, Instant};

use crate::tracker::ClickInput;

/// An unassigned virtual key, pressed and released before a Windows key's
/// release so that Start does not open.
pub const MASK_KEY: u16 = 0xE8;

const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_SHIFT: u32 = 0x10;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_0: u32 = 0x30;
const VK_9: u32 = 0x39;
const VK_B: u32 = 0x42;
const VK_T: u32 = 0x54;

/// What a Win+number does to the app in that slot, by the other keys held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKeys {
    /// Win+N: start it, bring it forward, minimise it, or step through its
    /// windows, as the taskbar does.
    Open,
    /// Win+Shift+N: start another copy.
    NewCopy,
    /// Win+Ctrl+N: step through its windows.
    Cycle,
    /// Win+Ctrl+Shift+N: start it as administrator (Windows asks first).
    Elevated,
    /// Win+Alt+N: its menu, from the keyboard.
    Menu,
}

impl AppKeys {
    /// The click this press stands for, decided the way a click on the
    /// app's slot is; `None` for the menu, which is not a click.
    /// `seen_running`: the dock shows open windows for the app.
    #[must_use]
    pub fn click(self, seen_running: bool) -> Option<ClickInput> {
        // Ctrl is the click that steps through several windows: with one
        // window it brings it forward or minimises it, like a plain click.
        let (ctrl, shift) = match self {
            Self::Open | Self::Cycle => (true, false),
            Self::NewCopy => (false, true),
            Self::Elevated => (true, true),
            Self::Menu => return None,
        };
        Some(ClickInput {
            ctrl,
            shift,
            middle: false,
            seen_running,
        })
    }
}

/// A shortcut the dock takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Win+1 to Win+9, Win+0: the app in `slot` (1 to 10), counted from
    /// the first app after Start.
    App { slot: u8, how: AppKeys },
    /// Win+T: the keyboard to the dock's apps, the next one each press.
    Apps,
    /// Win+B: the keyboard to the dock's tray.
    Tray,
}

/// The modifier keys Windows has down, read only for a key that may be a
/// shortcut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Independent keys.
pub struct Held {
    pub win: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What to do with a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Not ours: pass it on.
    Pass,
    /// Ours, with nothing to do: the repeat or release of a taken key.
    Swallow,
    /// A shortcut: act on it and swallow the key.
    Take(Shortcut),
    /// The last Windows key's release after a shortcut: press and release
    /// [`MASK_KEY`], then pass it on.
    MaskThenPass,
    /// The last Windows key's release with no other key pressed since it
    /// went down: Windows opens Start. Passed on; a hidden dock comes in,
    /// as the taskbar does.
    PassAlone,
}

/// What else happened while a Windows key was down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Since {
    /// Nothing: its release opens Start.
    #[default]
    Alone,
    /// Another key went down, which isn't ours.
    Other,
    /// A shortcut was taken: the release must be masked.
    Shortcut,
}

/// What the hook has seen of the keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    left_win: bool,
    right_win: bool,
    /// What else happened since a Windows key went down.
    since: Since,
    /// The keys taken and not yet released, one bit per key ([`bit`]).
    taken: u16,
}

impl Keys {
    /// One key event: virtual key `vk`, `up` for a release. `held` reads
    /// the keys Windows has down; it is asked only for a press that may be
    /// a shortcut, or a Windows key that repeats.
    pub fn key(&mut self, vk: u32, up: bool, held: impl FnOnce() -> Held) -> Verdict {
        if vk == VK_LWIN || vk == VK_RWIN {
            return self.win_key(vk == VK_LWIN, up, held);
        }
        if !up && self.win_down() && self.since == Since::Alone {
            // Win+E, Win+Shift+S and the rest: Windows opens no Start.
            self.since = Since::Other;
        }
        let Some(bit) = bit(vk) else {
            return Verdict::Pass;
        };
        let was_taken = self.taken & bit != 0;
        if up {
            self.taken &= !bit;
            return if was_taken {
                Verdict::Swallow
            } else {
                Verdict::Pass
            };
        }
        if !self.win_down() {
            return Verdict::Pass;
        }
        let held = held();
        if !held.win {
            // A Windows key's release went to a window the hook can't see
            // (an administrator's): it is up.
            *self = Self::default();
            return Verdict::Pass;
        }
        if was_taken {
            // Held down: Windows repeats it. One press, one action.
            return Verdict::Swallow;
        }
        let Some(shortcut) = shortcut(vk, held) else {
            return Verdict::Pass;
        };
        self.taken |= bit;
        self.since = Since::Shortcut;
        Verdict::Take(shortcut)
    }

    /// Whether a shortcut was taken since the Windows key went down, so
    /// its release must be masked. For the hook's own removal while the
    /// key is still down.
    #[must_use]
    pub fn needs_mask(self) -> bool {
        self.since == Since::Shortcut && self.win_down()
    }

    fn win_down(self) -> bool {
        self.left_win || self.right_win
    }

    fn win_key(&mut self, left: bool, up: bool, held: impl FnOnce() -> Held) -> Verdict {
        if up {
            if left {
                self.left_win = false;
            } else {
                self.right_win = false;
            }
            if self.win_down() {
                return Verdict::Pass;
            }
            self.taken = 0;
            return match std::mem::take(&mut self.since) {
                Since::Shortcut => Verdict::MaskThenPass,
                Since::Alone => Verdict::PassAlone,
                Since::Other => Verdict::Pass,
            };
        }
        if !self.win_down() {
            self.since = Since::Alone;
            self.taken = 0;
        } else if !held().win {
            // Seen down, but Windows has it up: its release went to a
            // window the hook can't see. A fresh press.
            *self = Self::default();
        }
        if left {
            self.left_win = true;
        } else {
            self.right_win = true;
        }
        Verdict::Pass
    }
}

/// The bit of a key that may be a shortcut: 0 to 9, then T and B.
fn bit(vk: u32) -> Option<u16> {
    let at = match vk {
        VK_0..=VK_9 => vk - VK_0,
        VK_T => 10,
        VK_B => 11,
        _ => return None,
    };
    Some(1 << at)
}

/// The shortcut for `vk` with the Windows key and `held`, if the dock
/// takes it.
fn shortcut(vk: u32, held: Held) -> Option<Shortcut> {
    let Held {
        shift, ctrl, alt, ..
    } = held;
    match vk {
        VK_0..=VK_9 => {
            let how = match (shift, ctrl, alt) {
                (false, false, false) => AppKeys::Open,
                (true, false, false) => AppKeys::NewCopy,
                (false, true, false) => AppKeys::Cycle,
                (true, true, false) => AppKeys::Elevated,
                (false, false, true) => AppKeys::Menu,
                _ => return None,
            };
            let digit = u8::try_from(vk - VK_0).ok()?;
            let slot = if digit == 0 { 10 } else { digit };
            Some(Shortcut::App { slot, how })
        }
        VK_T if !shift && !ctrl && !alt => Some(Shortcut::Apps),
        VK_B if !shift && !ctrl && !alt => Some(Shortcut::Tray),
        _ => None,
    }
}

const fn is_shift(vk: u32) -> bool {
    matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT)
}

/// The longest the hook ever holds back the user's keys while the Windows
/// key's release it swapped for its own (the mask, then the release) is on
/// its way.
pub const HANDOVER_LIMIT: Duration = Duration::from_millis(50);

/// The Windows key's release the hook swapped for its own, still on its way
/// through Windows' input queue. Keys already queued behind the real
/// release (a macro key, a typing tool) would otherwise reach Windows while
/// it still counts the Windows key as down and become Windows shortcuts, so
/// until the swapped release comes back through the hook they are sent
/// again behind it, in order. Never for longer than [`HANDOVER_LIMIT`]:
/// after that every key passes as it came.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Handover {
    since: Option<Instant>,
    /// Shift was sent again, pressed or let go, and hasn't come back yet:
    /// when, and whether it is down once it has.
    shift: Option<(Instant, bool)>,
}

/// What to do with a key while a release is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// Nothing is on its way, or it took too long: pass the key on.
    Pass,
    /// Send the key again so that it lands behind the release.
    SendAgain,
}

impl Handover {
    /// The swapped release was sent at `now`.
    pub fn sent(&mut self, now: Instant) {
        self.since = Some(now);
    }

    /// The swapped release came back through the hook.
    pub fn arrived(&mut self) {
        self.since = None;
    }

    /// Whether a key of the user's, seen at `now`, waits for the release.
    pub fn key(&mut self, now: Instant) -> Hold {
        match self.since {
            Some(at) if now.saturating_duration_since(at) < HANDOVER_LIMIT => Hold::SendAgain,
            Some(_) => {
                self.since = None;
                Hold::Pass
            }
            None => Hold::Pass,
        }
    }

    /// Key `vk` was sent again at `now`.
    pub fn sent_again(&mut self, vk: u32, up: bool, now: Instant) {
        if is_shift(vk) {
            self.shift = Some((now, !up));
        }
    }

    /// Key `vk` went on to Windows.
    pub fn passed(&mut self, vk: u32) {
        if is_shift(vk) {
            self.shift = None;
        }
    }

    /// Whether the user has Shift down at `now`, which `windows` answers
    /// but for a Shift that is still on its way: a key the user pressed
    /// after it can get here first.
    #[must_use]
    pub fn shift(self, now: Instant, windows: bool) -> bool {
        match self.shift {
            Some((at, down)) if now.saturating_duration_since(at) < HANDOVER_LIMIT => down,
            _ => windows,
        }
    }

    /// Sending a key again failed: stop holding, so nothing is ever lost.
    pub fn give_up(&mut self) {
        self.since = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{HANDOVER_LIMIT, Handover, Hold};

    #[test]
    fn keys_wait_behind_a_swapped_release_only_until_it_arrives() {
        let start = Instant::now();
        let mut handover = Handover::default();
        assert_eq!(handover.key(start), Hold::Pass);
        handover.sent(start);
        assert_eq!(
            handover.key(start + Duration::from_millis(1)),
            Hold::SendAgain
        );
        handover.arrived();
        assert_eq!(handover.key(start + Duration::from_millis(2)), Hold::Pass);
    }

    #[test]
    fn keys_are_never_held_past_the_limit() {
        let start = Instant::now();
        let mut handover = Handover::default();
        handover.sent(start);
        assert_eq!(handover.key(start + HANDOVER_LIMIT), Hold::Pass);
        // And it stays let go, even if the release never arrives.
        assert_eq!(handover.key(start + HANDOVER_LIMIT / 2), Hold::Pass);
    }

    #[test]
    fn a_shift_sent_again_counts_from_when_the_user_pressed_it() {
        const F6: u32 = 0x75;
        let start = Instant::now();
        let ms = |ms| start + Duration::from_millis(ms);
        let mut handover = Handover::default();
        handover.sent(start);
        assert_eq!(handover.key(ms(1)), Hold::SendAgain);
        handover.sent_again(0xA0, false, ms(1));
        // The release came back, then F6, and Shift is still behind it.
        handover.arrived();
        assert_eq!(handover.key(ms(2)), Hold::Pass);
        assert!(handover.shift(ms(2), false));
        handover.passed(F6);
        assert!(handover.shift(ms(3), false));
        // It came back: from now on Windows knows.
        handover.passed(0xA0);
        assert!(!handover.shift(ms(4), false));
        assert!(handover.shift(ms(4), true));
        // Let go, and that is on its way.
        handover.sent_again(0xA0, true, ms(5));
        assert!(!handover.shift(ms(6), true));
        // Lost: Windows' word again.
        assert!(handover.shift(ms(5) + HANDOVER_LIMIT, true));
    }

    #[test]
    fn a_failed_send_stops_the_hold() {
        let start = Instant::now();
        let mut handover = Handover::default();
        handover.sent(start);
        handover.give_up();
        assert_eq!(handover.key(start), Hold::Pass);
    }

    use super::*;

    const WIN: Held = Held {
        win: true,
        shift: false,
        ctrl: false,
        alt: false,
    };
    const VK_1: u32 = 0x31;
    const VK_2: u32 = 0x32;

    fn down(keys: &mut Keys, vk: u32, held: Held) -> Verdict {
        keys.key(vk, false, || held)
    }

    fn up(keys: &mut Keys, vk: u32) -> Verdict {
        keys.key(vk, true, Held::default)
    }

    fn app(slot: u8, how: AppKeys) -> Verdict {
        Verdict::Take(Shortcut::App { slot, how })
    }

    /// The Windows key alone opens Start; with anything else in between
    /// it opens nothing, and a hidden dock stays hidden.
    #[test]
    fn the_windows_key_alone_is_told() {
        let win = WIN;
        let mut keys = Keys::default();
        assert_eq!(down(&mut keys, VK_LWIN, win), Verdict::Pass);
        // Held down, it repeats: still alone.
        assert_eq!(down(&mut keys, VK_LWIN, win), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::PassAlone);

        // Win+E: Windows opens Explorer, not Start.
        assert_eq!(down(&mut keys, VK_RWIN, win), Verdict::Pass);
        assert_eq!(down(&mut keys, 0x45, win), Verdict::Pass);
        assert_eq!(up(&mut keys, 0x45), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_RWIN), Verdict::Pass);

        // A shortcut of ours: masked, as before.
        assert_eq!(down(&mut keys, VK_LWIN, win), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_T, win), Verdict::Take(Shortcut::Apps));
        assert_eq!(up(&mut keys, VK_T), Verdict::Swallow);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::MaskThenPass);

        // Both Windows keys: told once, when the last comes up.
        assert_eq!(down(&mut keys, VK_LWIN, win), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_RWIN, win), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_RWIN), Verdict::PassAlone);

        // A key pressed before the Windows key doesn't count.
        assert_eq!(down(&mut keys, 0x45, Held::default()), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_LWIN, win), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::PassAlone);
    }
    #[test]
    fn win_and_a_number_is_taken_and_start_is_masked() {
        let mut keys = Keys::default();
        assert_eq!(down(&mut keys, VK_LWIN, WIN), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_2, WIN), app(2, AppKeys::Open));
        assert_eq!(up(&mut keys, VK_2), Verdict::Swallow);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::MaskThenPass);
        assert_eq!(keys, Keys::default());
    }

    #[test]
    fn a_plain_windows_key_press_still_opens_start() {
        let mut keys = Keys::default();
        // Passed on, and told: Start opens.
        assert_eq!(down(&mut keys, VK_LWIN, WIN), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::PassAlone);
        assert_eq!(down(&mut keys, VK_RWIN, WIN), Verdict::Pass);
        assert_eq!(up(&mut keys, VK_RWIN), Verdict::PassAlone);
    }

    #[test]
    fn numbers_without_the_windows_key_pass() {
        let mut keys = Keys::default();
        let never = || -> Held { Held::default() };
        for vk in [VK_0, VK_1, VK_9, VK_T, VK_B] {
            assert_eq!(keys.key(vk, false, never), Verdict::Pass);
            assert_eq!(keys.key(vk, true, never), Verdict::Pass);
        }
    }

    #[test]
    fn other_keys_with_the_windows_key_pass() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        // Win+D, Win+E, Win+L, Win+Tab, Win+Space: Windows' own.
        for vk in [0x44, 0x45, 0x4C, 0x09, 0x20] {
            assert_eq!(down(&mut keys, vk, WIN), Verdict::Pass);
            assert_eq!(up(&mut keys, vk), Verdict::Pass);
        }
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::Pass);
    }

    #[test]
    fn every_slot_from_one_to_ten() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        for digit in 1..=9u8 {
            let vk = VK_0 + u32::from(digit);
            assert_eq!(down(&mut keys, vk, WIN), app(digit, AppKeys::Open));
            assert_eq!(up(&mut keys, vk), Verdict::Swallow);
        }
        assert_eq!(down(&mut keys, VK_0, WIN), app(10, AppKeys::Open));
    }

    #[test]
    fn modifiers_choose_what_the_number_does() {
        let cases = [
            ((true, false, false), Some(AppKeys::NewCopy)),
            ((false, true, false), Some(AppKeys::Cycle)),
            ((true, true, false), Some(AppKeys::Elevated)),
            ((false, false, true), Some(AppKeys::Menu)),
            ((true, false, true), None),
            ((false, true, true), None),
            ((true, true, true), None),
        ];
        for ((shift, ctrl, alt), how) in cases {
            let mut keys = Keys::default();
            let held = Held {
                win: true,
                shift,
                ctrl,
                alt,
            };
            down(&mut keys, VK_LWIN, held);
            let want = how.map_or(Verdict::Pass, |how| app(3, how));
            assert_eq!(down(&mut keys, 0x33, held), want, "{held:?}");
        }
    }

    #[test]
    fn t_and_b_only_alone_with_the_windows_key() {
        let mut keys = Keys::default();
        down(&mut keys, VK_RWIN, WIN);
        assert_eq!(down(&mut keys, VK_T, WIN), Verdict::Take(Shortcut::Apps));
        assert_eq!(down(&mut keys, VK_B, WIN), Verdict::Take(Shortcut::Tray));
        let shifted = Held { shift: true, ..WIN };
        let mut other = Keys::default();
        down(&mut other, VK_LWIN, shifted);
        assert_eq!(down(&mut other, VK_T, shifted), Verdict::Pass);
        assert_eq!(
            down(&mut other, VK_B, Held { alt: true, ..WIN }),
            Verdict::Pass
        );
        assert_eq!(
            down(&mut other, VK_B, Held { ctrl: true, ..WIN }),
            Verdict::Pass
        );
    }

    #[test]
    fn a_held_number_acts_once() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        assert_eq!(down(&mut keys, VK_1, WIN), app(1, AppKeys::Open));
        assert_eq!(down(&mut keys, VK_1, WIN), Verdict::Swallow);
        assert_eq!(down(&mut keys, VK_1, WIN), Verdict::Swallow);
        assert_eq!(up(&mut keys, VK_1), Verdict::Swallow);
        // Pressed again: a second action.
        assert_eq!(down(&mut keys, VK_1, WIN), app(1, AppKeys::Open));
    }

    #[test]
    fn the_windows_key_released_first_lets_the_number_release_pass() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        down(&mut keys, VK_1, WIN);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::MaskThenPass);
        assert_eq!(up(&mut keys, VK_1), Verdict::Pass);
        // A plain 1 types a 1.
        assert_eq!(down(&mut keys, VK_1, Held::default()), Verdict::Pass);
    }

    #[test]
    fn both_windows_keys_mask_once_at_the_last_release() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        down(&mut keys, VK_RWIN, WIN);
        down(&mut keys, VK_B, WIN);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::Pass);
        assert!(keys.needs_mask());
        assert_eq!(up(&mut keys, VK_RWIN), Verdict::MaskThenPass);
        assert!(!keys.needs_mask());
    }

    #[test]
    fn a_repeating_windows_key_keeps_the_shortcut_state() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        down(&mut keys, VK_2, WIN);
        assert_eq!(down(&mut keys, VK_LWIN, WIN), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_LWIN, WIN), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_2, WIN), Verdict::Swallow);
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::MaskThenPass);
    }

    #[test]
    fn a_missed_windows_key_release_never_takes_plain_numbers() {
        // The release went to an administrator's window: the hook saw the
        // press only.
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        down(&mut keys, VK_2, WIN);
        assert_eq!(down(&mut keys, VK_2, Held::default()), Verdict::Pass);
        assert_eq!(keys, Keys::default());
        assert_eq!(up(&mut keys, VK_2), Verdict::Pass);
        assert_eq!(down(&mut keys, VK_1, Held::default()), Verdict::Pass);
        assert!(!keys.needs_mask());
    }

    #[test]
    fn a_missed_release_then_a_fresh_windows_key_press_starts_clean() {
        let mut keys = Keys::default();
        down(&mut keys, VK_LWIN, WIN);
        down(&mut keys, VK_2, WIN);
        // Windows says it is up when it goes down again: a new press.
        assert_eq!(down(&mut keys, VK_LWIN, Held::default()), Verdict::Pass);
        // Nothing since, so Start opens as usual.
        assert_eq!(up(&mut keys, VK_LWIN), Verdict::PassAlone);
    }

    #[test]
    fn modifiers_are_read_only_when_they_matter() {
        let mut keys = Keys::default();
        let asked = std::cell::Cell::new(0);
        let held = || {
            asked.set(asked.get() + 1);
            WIN
        };
        keys.key(0x41, false, held);
        keys.key(VK_1, false, held);
        keys.key(VK_LWIN, false, held);
        assert_eq!(asked.get(), 0, "a key typed without the Windows key");
        keys.key(0x41, false, held);
        assert_eq!(asked.get(), 0, "Win+A is not ours");
        keys.key(VK_1, false, held);
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn number_presses_stand_for_clicks() {
        let open = AppKeys::Open.click(true);
        assert_eq!(
            open,
            Some(ClickInput {
                ctrl: true,
                shift: false,
                middle: false,
                seen_running: true,
            })
        );
        assert_eq!(AppKeys::Cycle.click(false), AppKeys::Open.click(false));
        let copy = AppKeys::NewCopy.click(true);
        assert!(copy.is_some_and(|click| click.shift && !click.ctrl));
        let admin = AppKeys::Elevated.click(false);
        assert!(admin.is_some_and(|click| click.shift && click.ctrl && !click.seen_running));
        assert_eq!(AppKeys::Menu.click(true), None);
    }
}
