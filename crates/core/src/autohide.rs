//! Dock auto-hide (Figma "Dock - Auto-hide"): when the dock slides away and
//! when it comes back. Pure logic: the dock controller tells it
//! what happened and does what it answers. Every wait is a one-shot timer
//! the controller arms; nothing polls, and nothing runs while the dock is
//! hidden and the pointer is elsewhere.
//!
//! - The pointer rests [`REVEAL_REST`] at the screen edge, on the strip the
//!   hidden dock keeps there: the dock comes back.
//!   The page says that it is there, and so does Windows itself
//!   ([`Event::AtEdge`], `win::edge_pointer`): whoever says it first starts
//!   the wait, and a word of the page's that never comes changes nothing.
//! - The pointer leaves the dock: [`HIDE_AFTER`] later it slides away,
//!   unless the pointer is back on it or something holds it (a menu, the
//!   previews, a drag, or one of them on its way: [`OnTheWay`]). A hold
//!   checks again after the same wait.
//! - At start the dock shows as usual and first hides [`FIRST_HIDE`] after
//!   it has taken the taskbar's place.
//!
//! "When a window is in the way" is the same, but only while a window's box
//! overlaps the dock's ([`Event::Overlap`], from `win::in_the_way`):
//!
//! - One does for [`IN_THE_WAY_FOR`]: the dock hides, unless the pointer is
//!   on it or something holds it. Then it waits as above. A window that is
//!   gone again sooner leaves the dock where it is.
//! - None does any more: [`RETURN_AFTER`] later a hidden dock comes back.
//! - The edge and the shortcut bring it in over the window, and it hides
//!   again as above.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::appbar::{Edge, Rect};
use crate::settings::DockHide;

/// How long the pointer rests at the edge before the dock comes back.
pub const REVEAL_REST: Duration = Duration::from_millis(120);
/// How long after the pointer leaves the dock it hides (KD-414). A held
/// dock looks again after the same wait.
pub const HIDE_AFTER: Duration = Duration::from_millis(300);
/// How long a window is in the way before the dock hides.
pub const IN_THE_WAY_FOR: Duration = Duration::from_millis(120);
/// How long after the last window left the dock's place it comes back.
pub const RETURN_AFTER: Duration = Duration::from_millis(800);
/// The first hide after start: a little longer, so the dock is seen.
pub const FIRST_HIDE: Duration = Duration::from_millis(1500);
/// Depth of the strip the hidden dock keeps at the screen edge, in
/// physical pixels: just enough to catch a pointer pushed against the edge.
pub const STRIP_PX: i32 = 2;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The dock has taken the taskbar's place (start-up is over).
    Arrived,
    PointerEntered,
    PointerLeft,
    /// Windows says that the pointer is on the hidden dock's strip. The
    /// page says so too, or it has missed it (KD-473).
    AtEdge,
    /// The reveal timer `token` fired; `at_edge`: the pointer is still on
    /// the dock's strip. It says nothing about the wait after a window has
    /// moved off, which ends the same with the pointer elsewhere.
    RestCheck {
        token: u64,
        at_edge: bool,
    },
    /// The hide timer `token` fired; `over_dock`: the pointer is on the
    /// dock; `held`: a menu, the previews or the like hold it.
    HideCheck {
        token: u64,
        over_dock: bool,
        held: bool,
    },
    ModeChanged(DockHide),
    /// The dock's keyboard shortcut.
    Shortcut,
    /// Whether any window overlaps the dock's place, when that changes.
    /// Only "when a window is in the way" heeds it.
    Overlap(bool),
}

/// A one-shot timer to arm: when it fires, send the matching check with
/// this token. A newer timer or a pointer move makes older tokens stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    pub token: u64,
    pub after: Duration,
}

/// What the controller does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Arm the reveal timer ([`Event::RestCheck`]).
    ArmReveal(Timer),
    /// Arm the hide timer ([`Event::HideCheck`]).
    ArmHide(Timer),
    /// Slide the dock back in, then arm the hide timer if one is given.
    Reveal(Option<Timer>),
    /// Slide the dock out.
    Hide,
}

/// Something the user opened from the dock that isn't open yet: an app's
/// menu waits for the app's windows and its jump list, together up to
/// 650 ms. The pointer may be off the dock by then, and [`HIDE_AFTER`] is
/// shorter: the dock is held from the click on.
#[derive(Debug, Default)]
pub struct OnTheWay(AtomicU32);

impl OnTheWay {
    #[must_use]
    pub const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    /// It is asked for; it has come, or won't, once the answer is dropped.
    #[must_use]
    pub fn begin(&'static self) -> Coming {
        self.0.fetch_add(1, Ordering::SeqCst);
        Coming(self)
    }

    /// Whether anything is on its way now.
    #[must_use]
    pub fn any(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

/// See [`OnTheWay::begin`].
#[derive(Debug)]
pub struct Coming(&'static OnTheWay);

impl Drop for Coming {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The auto-hide state of one dock.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Independent facts.
pub struct AutoHide {
    mode: DockHide,
    /// The dock has taken over; before that it never hides.
    arrived: bool,
    hidden: bool,
    /// The page says the pointer is on the dock.
    pointer_on: bool,
    /// The last token handed out.
    tokens: u64,
    reveal_armed: Option<u64>,
    hide_armed: Option<u64>,
    /// Coming back once no window is in the way.
    return_armed: Option<u64>,
    /// A window is in the way, in the mode that asks.
    overlapped: bool,
}

impl AutoHide {
    #[must_use]
    pub fn new(mode: DockHide) -> Self {
        Self {
            mode,
            arrived: false,
            hidden: false,
            pointer_on: false,
            tokens: 0,
            reveal_armed: None,
            hide_armed: None,
            return_armed: None,
            overlapped: false,
        }
    }

    /// Whether the dock is hidden, or sliding away.
    #[must_use]
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the hide check `token` is the one waited for: a stale one
    /// needs no look at what holds the dock.
    #[must_use]
    pub fn hide_pending(&self, token: u64) -> bool {
        self.hide_armed == Some(token)
    }

    /// Takes in `event` and answers what to do.
    pub fn step(&mut self, event: Event) -> Action {
        match event {
            Event::Arrived => {
                self.arrived = true;
                self.arm_hide(FIRST_HIDE)
            }
            Event::PointerEntered => {
                self.pointer_on = true;
                // Back on the dock: a pending hide is off.
                self.hide_armed = None;
                self.arm_reveal()
            }
            Event::AtEdge => self.arm_reveal(),
            Event::PointerLeft => {
                self.pointer_on = false;
                self.reveal_armed = None;
                self.arm_hide(HIDE_AFTER)
            }
            Event::RestCheck { token, at_edge } => {
                let clear = self.return_armed == Some(token);
                if !clear && self.reveal_armed != Some(token) {
                    return Action::None;
                }
                if clear {
                    self.return_armed = None;
                } else {
                    self.reveal_armed = None;
                }
                if self.hidden && (clear || at_edge) {
                    self.shown();
                    // The page hasn't said that the pointer is there, so it
                    // may never say that it has gone: the hide check looks
                    // for itself until it does.
                    if !clear && !self.pointer_on {
                        let timer = self.timer(HIDE_AFTER);
                        self.hide_armed = Some(timer.token);
                        return Action::Reveal(Some(timer));
                    }
                    Action::Reveal(None)
                } else {
                    Action::None
                }
            }
            Event::HideCheck {
                token,
                over_dock,
                held,
            } => {
                if self.hide_armed != Some(token) {
                    return Action::None;
                }
                self.hide_armed = None;
                if !self.hiding() || self.hidden {
                    Action::None
                } else if over_dock || held {
                    self.arm_hide(HIDE_AFTER)
                } else {
                    self.hidden = true;
                    Action::Hide
                }
            }
            Event::ModeChanged(mode) => self.mode_changed(mode),
            Event::Shortcut => {
                if !self.hidden {
                    return Action::None;
                }
                self.shown();
                // Opened from the keyboard, so the pointer may never come:
                // the hide check runs anyway.
                let timer = self.timer(FIRST_HIDE);
                self.hide_armed = Some(timer.token);
                Action::Reveal(Some(timer))
            }
            Event::Overlap(over) => self.overlap(over),
        }
    }

    /// Arms the wait at the edge, unless it runs already.
    fn arm_reveal(&mut self) -> Action {
        if !self.hidden || self.reveal_armed.is_some() {
            return Action::None;
        }
        let timer = self.timer(REVEAL_REST);
        self.reveal_armed = Some(timer.token);
        Action::ArmReveal(timer)
    }

    fn overlap(&mut self, over: bool) -> Action {
        if self.mode != DockHide::InTheWay || over == self.overlapped {
            return Action::None;
        }
        self.overlapped = over;
        if over {
            self.return_armed = None;
            self.arm_hide(IN_THE_WAY_FOR)
        } else {
            self.hide_armed = None;
            self.arm_return()
        }
    }

    /// The dock is back on screen: nothing waits to bring it back.
    fn shown(&mut self) {
        self.hidden = false;
        self.reveal_armed = None;
        self.return_armed = None;
    }

    fn mode_changed(&mut self, mode: DockHide) -> Action {
        if mode == self.mode {
            return Action::None;
        }
        self.mode = mode;
        // Heard again from the start, by whoever watches the windows.
        self.overlapped = false;
        self.hide_armed = None;
        self.return_armed = None;
        match mode {
            DockHide::Never => {
                self.reveal_armed = None;
                if self.hidden {
                    self.shown();
                    Action::Reveal(None)
                } else {
                    Action::None
                }
            }
            DockHide::Always => self.arm_hide(HIDE_AFTER),
            // Hidden, it stays so for as long as it takes to hear of a
            // window in the way.
            DockHide::InTheWay => self.arm_return(),
        }
    }

    /// The dock may hide now, and start-up is over.
    fn hiding(&self) -> bool {
        self.arrived
            && match self.mode {
                DockHide::Never => false,
                DockHide::Always => true,
                DockHide::InTheWay => self.overlapped,
            }
    }

    /// Arms the wait before a hidden dock comes back by itself.
    fn arm_return(&mut self) -> Action {
        if !self.hidden {
            return Action::None;
        }
        let timer = self.timer(RETURN_AFTER);
        self.return_armed = Some(timer.token);
        Action::ArmReveal(timer)
    }

    /// Arms the hide check, if the dock is shown, may hide and the pointer
    /// is off it.
    fn arm_hide(&mut self, after: Duration) -> Action {
        if !self.hiding() || self.hidden || self.pointer_on {
            return Action::None;
        }
        let timer = self.timer(after);
        self.hide_armed = Some(timer.token);
        Action::ArmHide(timer)
    }

    fn timer(&mut self, after: Duration) -> Timer {
        self.tokens += 1;
        Timer {
            token: self.tokens,
            after,
        }
    }
}

/// The strip `depth` px deep along the `edge` side of a `width` x `height`
/// window, in the window's own pixels: what the hidden dock keeps on
/// screen (clear) to catch the pointer at the screen edge.
#[must_use]
pub fn edge_strip(width: i32, height: i32, edge: Edge, depth: i32) -> Rect {
    let depth = depth.clamp(0, if edge.is_horizontal() { height } else { width });
    match edge {
        Edge::Bottom => Rect {
            left: 0,
            top: height - depth,
            right: width,
            bottom: height,
        },
        Edge::Top => Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: depth,
        },
        Edge::Left => Rect {
            left: 0,
            top: 0,
            right: depth,
            bottom: height,
        },
        Edge::Right => Rect {
            left: width - depth,
            top: 0,
            right: width,
            bottom: height,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), String>;

    fn armed_hide(action: Action) -> Result<Timer, String> {
        match action {
            Action::ArmHide(timer) => Ok(timer),
            other => Err(format!("expected the hide armed, got {other:?}")),
        }
    }

    fn armed_reveal(action: Action) -> Result<Timer, String> {
        match action {
            Action::ArmReveal(timer) => Ok(timer),
            other => Err(format!("expected the reveal armed, got {other:?}")),
        }
    }

    /// A dock set to Always that has taken over, its first hide check
    /// pending.
    fn arrived() -> Result<(AutoHide, Timer), String> {
        let mut dock = AutoHide::new(DockHide::Always);
        let timer = armed_hide(dock.step(Event::Arrived))?;
        Ok((dock, timer))
    }

    /// KD-285: a file dragged to a hidden dock brought nothing out, since
    /// only the page said that the pointer had come and the page hears no
    /// pointer while another program drags. The drag is now told as the
    /// pointer is: arriving at the edge, and leaving. What the rules make
    /// of that is what the drag relies on.
    #[test]
    fn a_drag_told_as_the_pointer_brings_a_hidden_dock_out_and_keeps_it() -> TestResult {
        let (mut dock, first) = arrived()?;
        assert_eq!(
            dock.step(Event::HideCheck {
                token: first.token,
                over_dock: false,
                held: false,
            }),
            Action::Hide
        );
        // The file reaches the strip at the edge: after the short rest
        // there, the dock comes out.
        let rest = armed_reveal(dock.step(Event::PointerEntered))?;
        assert_eq!(rest.after, REVEAL_REST);
        assert_eq!(
            dock.step(Event::RestCheck {
                token: rest.token,
                at_edge: true,
            }),
            Action::Reveal(None)
        );
        // The drag crosses to the previews, or is dropped: told as the
        // pointer leaving. With the file still over the dock it stays,
        // check after check.
        let mut check = armed_hide(dock.step(Event::PointerLeft))?;
        for _ in 0..3 {
            check = armed_hide(dock.step(Event::HideCheck {
                token: check.token,
                over_dock: true,
                held: false,
            }))?;
        }
        // Gone from the dock: it hides as after the pointer.
        assert_eq!(
            dock.step(Event::HideCheck {
                token: check.token,
                over_dock: false,
                held: false,
            }),
            Action::Hide
        );
        Ok(())
    }

    /// A dock that has just gone past the edge.
    fn away() -> Result<AutoHide, String> {
        let (mut dock, first) = arrived()?;
        let gone = dock.step(Event::HideCheck {
            token: first.token,
            over_dock: false,
            held: false,
        });
        if gone == Action::Hide {
            Ok(dock)
        } else {
            Err(format!("expected the dock to hide, got {gone:?}"))
        }
    }

    /// KD-473: a pointer thrown to the edge that then lies still, and a page
    /// that never says so. The dock comes out on Windows' word, stays while
    /// the pointer is on it, and hides again after it.
    #[test]
    fn the_dock_comes_out_where_the_page_misses_the_pointer() -> TestResult {
        let mut dock = away()?;
        let rest = armed_reveal(dock.step(Event::AtEdge))?;
        assert_eq!(rest.after, REVEAL_REST);
        // It moves along the edge meanwhile: the wait isn't begun again.
        assert_eq!(dock.step(Event::AtEdge), Action::None);
        let shown = dock.step(Event::RestCheck {
            token: rest.token,
            at_edge: true,
        });
        let Action::Reveal(Some(mut check)) = shown else {
            return Err(format!("expected the dock out, got {shown:?}"));
        };
        assert_eq!(check.after, HIDE_AFTER);
        for _ in 0..3 {
            check = armed_hide(dock.step(Event::HideCheck {
                token: check.token,
                over_dock: true,
                held: false,
            }))?;
        }
        assert_eq!(
            dock.step(Event::HideCheck {
                token: check.token,
                over_dock: false,
                held: false,
            }),
            Action::Hide
        );
        Ok(())
    }

    /// Both say it, in either order: one wait, and once the page has, the
    /// dock asks nothing more until the page says that the pointer has left.
    #[test]
    fn the_page_and_windows_start_one_wait() -> TestResult {
        for (first, second) in [
            (Event::AtEdge, Event::PointerEntered),
            (Event::PointerEntered, Event::AtEdge),
        ] {
            let mut dock = away()?;
            let rest = armed_reveal(dock.step(first))?;
            assert_eq!(dock.step(second), Action::None);
            assert_eq!(
                dock.step(Event::RestCheck {
                    token: rest.token,
                    at_edge: true,
                }),
                Action::Reveal(None)
            );
            armed_hide(dock.step(Event::PointerLeft))?;
        }
        // The page is late: the checks end with its word.
        let mut dock = away()?;
        let rest = armed_reveal(dock.step(Event::AtEdge))?;
        let shown = dock.step(Event::RestCheck {
            token: rest.token,
            at_edge: true,
        });
        let Action::Reveal(Some(check)) = shown else {
            return Err(format!("expected the dock out, got {shown:?}"));
        };
        assert_eq!(dock.step(Event::PointerEntered), Action::None);
        assert!(!dock.hide_pending(check.token));
        Ok(())
    }

    /// Windows' word on a dock that is out, or on a pointer that only
    /// passes the edge, brings nothing.
    #[test]
    fn windows_word_alone_moves_nothing() -> TestResult {
        let (mut dock, _) = arrived()?;
        assert_eq!(dock.step(Event::AtEdge), Action::None);
        let mut dock = away()?;
        let rest = armed_reveal(dock.step(Event::AtEdge))?;
        assert_eq!(
            dock.step(Event::RestCheck {
                token: rest.token,
                at_edge: false,
            }),
            Action::None
        );
        // Back at the edge, it waits anew.
        armed_reveal(dock.step(Event::AtEdge))?;
        Ok(())
    }

    /// A file that only passes the edge brings nothing out.
    #[test]
    fn a_drag_that_only_passes_the_edge_leaves_the_dock_hidden() -> TestResult {
        let (mut dock, first) = arrived()?;
        dock.step(Event::HideCheck {
            token: first.token,
            over_dock: false,
            held: false,
        });
        let rest = armed_reveal(dock.step(Event::PointerEntered))?;
        dock.step(Event::PointerLeft);
        assert_eq!(
            dock.step(Event::RestCheck {
                token: rest.token,
                at_edge: false,
            }),
            Action::None
        );
        Ok(())
    }

    /// KD-066: "When a window is in the way" was offered in Settings and
    /// connected to nothing. Every choice but Never must hide the dock by
    /// its own trigger, the pointer leaving or a window in the way, and
    /// Never by none. A choice the rules don't act on fails here.
    #[test]
    fn every_hide_choice_but_never_is_connected() {
        for (i, choice) in DockHide::ALL.into_iter().enumerate() {
            assert_eq!(
                choice.index(),
                i,
                "{choice:?} is out of place in DockHide::ALL"
            );
            let mut hid = false;
            let triggers: [&[Event]; 2] = [
                &[Event::PointerEntered, Event::PointerLeft],
                &[Event::Overlap(true)],
            ];
            for trigger in triggers {
                let mut dock = AutoHide::new(choice);
                dock.step(Event::Arrived);
                for event in trigger {
                    if let Action::ArmHide(timer) = dock.step(*event)
                        && dock.step(hide_check(timer.token)) == Action::Hide
                    {
                        hid = true;
                    }
                }
            }
            assert_eq!(
                hid,
                choice != DockHide::Never,
                "{choice:?}: hides {hid}, which no trigger should change for Never and one must for the rest"
            );
        }
    }

    fn hide_check(token: u64) -> Event {
        Event::HideCheck {
            token,
            over_dock: false,
            held: false,
        }
    }

    /// A dock that has hidden.
    fn hidden() -> Result<AutoHide, String> {
        let (mut dock, timer) = arrived()?;
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        assert!(dock.hidden());
        Ok(dock)
    }

    #[test]
    fn the_first_hide_waits_for_arrival_and_takes_longer() -> TestResult {
        let mut dock = AutoHide::new(DockHide::Always);
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        let (_, timer) = arrived()?;
        assert_eq!(timer.after, FIRST_HIDE);
        Ok(())
    }

    #[test]
    fn never_does_nothing() {
        let mut dock = AutoHide::new(DockHide::Never);
        assert_eq!(dock.step(Event::Arrived), Action::None);
        assert_eq!(dock.step(Event::PointerEntered), Action::None);
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        assert_eq!(dock.step(Event::Shortcut), Action::None);
        assert!(!dock.hidden());
    }

    #[test]
    fn leaving_the_dock_arms_the_hide() -> TestResult {
        let (mut dock, _) = arrived()?;
        assert_eq!(dock.step(Event::PointerEntered), Action::None);
        let timer = armed_hide(dock.step(Event::PointerLeft))?;
        assert_eq!(timer.after, HIDE_AFTER);
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        assert!(dock.hidden());
        Ok(())
    }

    /// KD-414: gone sooner, back as calmly as before.
    #[test]
    fn it_hides_300_ms_after_the_pointer_left_and_comes_back_after_800() {
        assert_eq!(HIDE_AFTER, Duration::from_millis(300));
        assert_eq!(RETURN_AFTER, Duration::from_millis(800));
    }

    /// The pointer leaves right after a right-click on an app whose menu
    /// takes 650 ms: the dock waits for it.
    #[test]
    fn a_menu_on_its_way_holds_the_dock() -> TestResult {
        static MENU: OnTheWay = OnTheWay::new();
        let (mut dock, _) = arrived()?;
        dock.step(Event::PointerEntered);
        let clicked = MENU.begin();
        let again = MENU.begin();
        let mut timer = armed_hide(dock.step(Event::PointerLeft))?;
        for _ in 0..2 {
            timer = armed_hide(dock.step(Event::HideCheck {
                token: timer.token,
                over_dock: false,
                held: MENU.any(),
            }))?;
        }
        drop(clicked);
        assert!(MENU.any(), "the second click's menu is still to come");
        drop(again);
        assert!(!MENU.any());
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        Ok(())
    }

    #[test]
    fn coming_back_cancels_a_pending_hide() -> TestResult {
        let (mut dock, first) = arrived()?;
        dock.step(Event::PointerEntered);
        assert_eq!(dock.step(hide_check(first.token)), Action::None);
        assert!(!dock.hidden());
        Ok(())
    }

    #[test]
    fn a_stale_hide_check_does_nothing() -> TestResult {
        let (mut dock, first) = arrived()?;
        assert!(dock.hide_pending(first.token));
        dock.step(Event::PointerEntered);
        assert!(!dock.hide_pending(first.token));
        let second = armed_hide(dock.step(Event::PointerLeft))?;
        assert!(dock.hide_pending(second.token));
        assert_eq!(dock.step(hide_check(first.token)), Action::None);
        assert_eq!(dock.step(hide_check(second.token)), Action::Hide);
        Ok(())
    }

    #[test]
    fn a_hold_or_the_pointer_on_the_dock_checks_again_later() -> TestResult {
        for (over_dock, held) in [(true, false), (false, true), (true, true)] {
            let (mut dock, timer) = arrived()?;
            let next = armed_hide(dock.step(Event::HideCheck {
                token: timer.token,
                over_dock,
                held,
            }))?;
            assert_eq!(next.after, HIDE_AFTER);
            assert_ne!(next.token, timer.token);
            assert!(!dock.hidden());
            // Once nothing holds it, it hides.
            assert_eq!(dock.step(hide_check(next.token)), Action::Hide);
        }
        Ok(())
    }

    #[test]
    fn resting_at_the_edge_reveals() -> TestResult {
        let mut dock = hidden()?;
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        assert_eq!(timer.after, REVEAL_REST);
        let rest = Event::RestCheck {
            token: timer.token,
            at_edge: true,
        };
        assert_eq!(dock.step(rest), Action::Reveal(None));
        assert!(!dock.hidden());
        // A second fire of the same timer does nothing.
        assert_eq!(dock.step(rest), Action::None);
        Ok(())
    }

    #[test]
    fn passing_the_edge_does_not_reveal() -> TestResult {
        let mut dock = hidden()?;
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        let rest = Event::RestCheck {
            token: timer.token,
            at_edge: false,
        };
        assert_eq!(dock.step(rest), Action::None);
        assert!(dock.hidden());
        Ok(())
    }

    #[test]
    fn leaving_the_edge_cancels_the_reveal() -> TestResult {
        let mut dock = hidden()?;
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        let rest = Event::RestCheck {
            token: timer.token,
            at_edge: true,
        };
        assert_eq!(dock.step(rest), Action::None);
        assert!(dock.hidden());
        Ok(())
    }

    #[test]
    fn revealed_by_the_edge_it_hides_after_the_pointer_leaves() -> TestResult {
        let mut dock = hidden()?;
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        dock.step(Event::RestCheck {
            token: timer.token,
            at_edge: true,
        });
        let next = armed_hide(dock.step(Event::PointerLeft))?;
        assert_eq!(dock.step(hide_check(next.token)), Action::Hide);
        Ok(())
    }

    #[test]
    fn the_shortcut_reveals_and_arms_the_hide() -> TestResult {
        let mut dock = hidden()?;
        let action = dock.step(Event::Shortcut);
        let Action::Reveal(Some(timer)) = action else {
            return Err(format!(
                "expected a reveal with a hide check, got {action:?}"
            ));
        };
        assert!(!dock.hidden());
        assert_eq!(timer.after, FIRST_HIDE);
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        // Shown, the shortcut changes nothing.
        let (mut shown, _) = arrived()?;
        assert_eq!(shown.step(Event::Shortcut), Action::None);
        Ok(())
    }

    #[test]
    fn turning_hiding_off_while_hidden_reveals_at_once() -> TestResult {
        let mut dock = hidden()?;
        dock.step(Event::PointerEntered);
        assert_eq!(
            dock.step(Event::ModeChanged(DockHide::Never)),
            Action::Reveal(None)
        );
        assert!(!dock.hidden());
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        Ok(())
    }

    #[test]
    fn turning_hiding_off_cancels_a_pending_hide() -> TestResult {
        let (mut dock, timer) = arrived()?;
        assert_eq!(dock.step(Event::ModeChanged(DockHide::Never)), Action::None);
        assert_eq!(dock.step(hide_check(timer.token)), Action::None);
        assert!(!dock.hidden());
        Ok(())
    }

    #[test]
    fn turning_hiding_on_arms_the_hide() -> TestResult {
        let mut dock = AutoHide::new(DockHide::Never);
        dock.step(Event::Arrived);
        let timer = armed_hide(dock.step(Event::ModeChanged(DockHide::Always)))?;
        assert_eq!(timer.after, HIDE_AFTER);
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        // The same mode again changes nothing.
        assert_eq!(
            dock.step(Event::ModeChanged(DockHide::Always)),
            Action::None
        );
        Ok(())
    }

    #[test]
    fn turning_hiding_on_with_the_pointer_on_waits_for_it_to_leave() -> TestResult {
        let mut dock = AutoHide::new(DockHide::Never);
        dock.step(Event::Arrived);
        dock.step(Event::PointerEntered);
        assert_eq!(
            dock.step(Event::ModeChanged(DockHide::Always)),
            Action::None
        );
        armed_hide(dock.step(Event::PointerLeft))?;
        Ok(())
    }

    /// A dock in the way of nothing, set to hide when a window is.
    fn clear() -> AutoHide {
        let mut dock = AutoHide::new(DockHide::InTheWay);
        assert_eq!(dock.step(Event::Arrived), Action::None);
        dock
    }

    /// The same once a window reached it and it has gone.
    fn covered() -> Result<AutoHide, String> {
        let mut dock = clear();
        let timer = armed_hide(dock.step(Event::Overlap(true)))?;
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        Ok(dock)
    }

    /// The pointer is elsewhere on the screen when `timer` fires.
    fn elsewhere(timer: Timer) -> Event {
        Event::RestCheck {
            token: timer.token,
            at_edge: false,
        }
    }

    /// Not sooner: a window there for 40 ms must not take the dock away.
    #[test]
    fn in_the_way_it_hides_once_a_window_overlaps_for_120_ms() -> TestResult {
        let mut dock = clear();
        dock.step(Event::PointerEntered);
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        let timer = armed_hide(dock.step(Event::Overlap(true)))?;
        assert_eq!(timer.after, Duration::from_millis(120));
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        // Told again, nothing starts anew.
        assert_eq!(dock.step(Event::Overlap(true)), Action::None);
        Ok(())
    }

    /// Figma: "Comes back 800 ms after nothing overlaps."
    #[test]
    fn in_the_way_it_comes_back_once_nothing_overlaps() -> TestResult {
        let mut dock = covered()?;
        let timer = armed_reveal(dock.step(Event::Overlap(false)))?;
        assert_eq!(timer.after, Duration::from_millis(800));
        assert_eq!(dock.step(elsewhere(timer)), Action::Reveal(None));
        assert!(!dock.hidden());
        assert_eq!(dock.step(elsewhere(timer)), Action::None);
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        Ok(())
    }

    #[test]
    fn in_the_way_a_newer_overlap_makes_the_return_stale() -> TestResult {
        let mut dock = covered()?;
        let first = armed_reveal(dock.step(Event::Overlap(false)))?;
        assert_eq!(dock.step(Event::Overlap(true)), Action::None);
        assert_eq!(dock.step(elsewhere(first)), Action::None);
        let second = armed_reveal(dock.step(Event::Overlap(false)))?;
        assert_eq!(dock.step(elsewhere(first)), Action::None);
        assert_eq!(dock.step(elsewhere(second)), Action::Reveal(None));
        Ok(())
    }

    /// Gone before the 120 ms are over; the next one has its own 120 ms.
    #[test]
    fn in_the_way_a_window_that_only_passes_leaves_the_dock() -> TestResult {
        let mut dock = clear();
        let timer = armed_hide(dock.step(Event::Overlap(true)))?;
        assert_eq!(dock.step(Event::Overlap(false)), Action::None);
        assert!(!dock.hide_pending(timer.token));
        let next = armed_hide(dock.step(Event::Overlap(true)))?;
        assert_eq!(next.after, IN_THE_WAY_FOR);
        assert_eq!(dock.step(hide_check(timer.token)), Action::None);
        assert!(!dock.hidden());
        assert_eq!(dock.step(hide_check(next.token)), Action::Hide);
        Ok(())
    }

    /// Figma, "Reveal": 120 ms at the edge or the Windows key, "in over the
    /// window". "Hide" after the pointer leaves: 800 ms there, 300 ms since
    /// KD-414, the owner's choice.
    #[test]
    fn in_the_way_the_edge_brings_it_in_over_the_window() -> TestResult {
        let mut dock = covered()?;
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        assert_eq!(timer.after, REVEAL_REST);
        assert_eq!(dock.step(elsewhere(timer)), Action::None);
        dock.step(Event::PointerLeft);
        let timer = armed_reveal(dock.step(Event::PointerEntered))?;
        let rest = Event::RestCheck {
            token: timer.token,
            at_edge: true,
        };
        assert_eq!(dock.step(rest), Action::Reveal(None));
        let timer = armed_hide(dock.step(Event::PointerLeft))?;
        assert_eq!(timer.after, HIDE_AFTER);
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        Ok(())
    }

    #[test]
    fn in_the_way_the_shortcut_brings_it_in_over_the_window() -> TestResult {
        let mut dock = covered()?;
        let Action::Reveal(Some(timer)) = dock.step(Event::Shortcut) else {
            return Err("expected a reveal with a hide check".into());
        };
        assert_eq!(timer.after, FIRST_HIDE);
        // The window moved off meanwhile: the dock stays.
        let mut stays = dock.clone();
        assert_eq!(stays.step(Event::Overlap(false)), Action::None);
        assert_eq!(stays.step(hide_check(timer.token)), Action::None);
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        Ok(())
    }

    /// Brought in by the edge while it waits to come back: it stays.
    #[test]
    fn in_the_way_the_edge_works_during_the_wait_to_come_back() -> TestResult {
        let mut dock = covered()?;
        let back = armed_reveal(dock.step(Event::Overlap(false)))?;
        let edge = armed_reveal(dock.step(Event::PointerEntered))?;
        let rest = Event::RestCheck {
            token: edge.token,
            at_edge: true,
        };
        assert_eq!(dock.step(rest), Action::Reveal(None));
        assert_eq!(dock.step(elsewhere(back)), Action::None);
        assert_eq!(dock.step(Event::PointerLeft), Action::None);
        assert!(!dock.hidden());
        Ok(())
    }

    /// Figma, "Hide": "Held while a menu, preview, tooltip, drag or Control
    /// Center is open."
    #[test]
    fn in_the_way_a_held_dock_goes_when_the_hold_ends() -> TestResult {
        let mut dock = clear();
        let timer = armed_hide(dock.step(Event::Overlap(true)))?;
        let next = armed_hide(dock.step(Event::HideCheck {
            token: timer.token,
            over_dock: false,
            held: true,
        }))?;
        assert_eq!(next.after, HIDE_AFTER);
        assert_eq!(dock.step(hide_check(next.token)), Action::Hide);
        // With the pointer on the dock, it goes once that has left.
        let mut dock = clear();
        dock.step(Event::PointerEntered);
        assert_eq!(dock.step(Event::Overlap(true)), Action::None);
        let timer = armed_hide(dock.step(Event::PointerLeft))?;
        assert_eq!(dock.step(hide_check(timer.token)), Action::Hide);
        Ok(())
    }

    #[test]
    fn an_overlap_means_nothing_in_the_other_modes() -> TestResult {
        for mode in [DockHide::Never, DockHide::Always] {
            let mut dock = AutoHide::new(mode);
            dock.step(Event::Arrived);
            assert_eq!(dock.step(Event::Overlap(true)), Action::None);
            assert_eq!(dock.step(Event::Overlap(false)), Action::None);
        }
        let mut dock = hidden()?;
        assert_eq!(dock.step(Event::Overlap(false)), Action::None);
        assert!(dock.hidden());
        Ok(())
    }

    /// A window over the dock's place at start: the dock is seen first.
    #[test]
    fn in_the_way_at_start_it_is_seen_first() -> TestResult {
        let mut dock = AutoHide::new(DockHide::InTheWay);
        assert_eq!(dock.step(Event::Overlap(true)), Action::None);
        assert_eq!(armed_hide(dock.step(Event::Arrived))?.after, FIRST_HIDE);
        Ok(())
    }

    #[test]
    fn changing_to_in_the_way_waits_to_hear_of_a_window() -> TestResult {
        let to = Event::ModeChanged(DockHide::InTheWay);
        // From Always, hidden: back unless a window is in the way.
        let mut dock = hidden()?;
        let timer = armed_reveal(dock.step(to))?;
        let mut over = dock.clone();
        assert_eq!(dock.step(elsewhere(timer)), Action::Reveal(None));
        assert_eq!(over.step(Event::Overlap(true)), Action::None);
        assert_eq!(over.step(elsewhere(timer)), Action::None);
        assert!(over.hidden());
        // Shown, its pending hide is off.
        let (mut dock, timer) = arrived()?;
        assert_eq!(dock.step(to), Action::None);
        assert_eq!(dock.step(hide_check(timer.token)), Action::None);
        Ok(())
    }

    #[test]
    fn changing_from_in_the_way() -> TestResult {
        let mut dock = covered()?;
        let mut never = dock.clone();
        assert_eq!(
            never.step(Event::ModeChanged(DockHide::Never)),
            Action::Reveal(None)
        );
        assert_eq!(
            dock.step(Event::ModeChanged(DockHide::Always)),
            Action::None
        );
        assert!(dock.hidden());
        let mut dock = clear();
        armed_hide(dock.step(Event::ModeChanged(DockHide::Always)))?;
        Ok(())
    }

    #[test]
    fn the_strip_lies_along_the_screen_edge() {
        let (width, height) = (960, 86);
        assert_eq!(
            edge_strip(width, height, Edge::Bottom, STRIP_PX),
            Rect {
                left: 0,
                top: 84,
                right: 960,
                bottom: 86
            }
        );
        assert_eq!(
            edge_strip(width, height, Edge::Top, STRIP_PX),
            Rect {
                left: 0,
                top: 0,
                right: 960,
                bottom: 2
            }
        );
        let (width, height) = (86, 960);
        assert_eq!(
            edge_strip(width, height, Edge::Left, STRIP_PX),
            Rect {
                left: 0,
                top: 0,
                right: 2,
                bottom: 960
            }
        );
        assert_eq!(
            edge_strip(width, height, Edge::Right, STRIP_PX),
            Rect {
                left: 84,
                top: 0,
                right: 86,
                bottom: 960
            }
        );
    }

    #[test]
    fn the_strip_never_leaves_the_window() {
        let strip = edge_strip(100, 1, Edge::Bottom, STRIP_PX);
        assert_eq!(strip.top, 0);
        assert_eq!(strip.height(), 1);
    }
}
