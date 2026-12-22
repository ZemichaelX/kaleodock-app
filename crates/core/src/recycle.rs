//! When to recycle WebView2's page process (docs/architecture.md, Memory).
//!
//! Every page (the dock, previews, menus, panels) shares one renderer
//! process. Its committed memory grows on its own over hours, inside
//! WebView2, and no memory target gives it back. So while nobody can see
//! the dock (the session is locked or the display is off) and it has grown
//! [`RECYCLE_ABOVE`] past where it settled, every page leaves for a blank
//! page, the old process exits, and the pages load again in a new one.

use std::time::Duration;

/// How far the page process's committed memory must grow past its settled
/// value before it is recycled.
pub const RECYCLE_ABOVE: u64 = 20 * MB;
/// The page process counts as settled this long after start, or after the
/// last recycle: its committed memory then is what later growth is measured
/// against.
pub const SETTLE_AFTER: Duration = Duration::from_mins(10);
/// The screen must stay hidden this long before a recycle starts: the user
/// may unlock right away.
pub const HIDDEN_FOR: Duration = Duration::from_secs(5);
/// How long the old page process has to exit once every page has left it.
pub const GONE_WITHIN: Duration = Duration::from_secs(5);

const MB: u64 = 1024 * 1024;

/// Whether anyone can see the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Screen {
    /// The session is locked (the lock screen covers the desktop).
    pub locked: bool,
    /// The display is off (dimmed still counts as on).
    pub display_off: bool,
}

impl Screen {
    /// Nobody can see the dock now.
    pub fn hidden(self) -> bool {
        self.locked || self.display_off
    }
}

/// Windows' console display state (`GUID_CONSOLE_DISPLAY_STATE`): 0 off,
/// 1 on, 2 dimmed. Whether it means the display is off.
pub fn display_off(state: u32) -> bool {
    state == 0
}

/// What the dock has open: any of it holds a recycle off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // Independent states, read once.
pub struct Held {
    pub menu: bool,
    pub panel: bool,
    pub previews: bool,
    pub drag: bool,
    /// The dock has the keyboard (its shortcut).
    pub keyboard: bool,
}

impl Held {
    /// Why a recycle must wait, if it must.
    pub fn reason(self) -> Option<&'static str> {
        [
            (self.menu, "a menu is open"),
            (self.panel, "a panel is open"),
            (self.previews, "previews are open"),
            (self.drag, "a drag is on"),
            (self.keyboard, "the dock has the keyboard"),
        ]
        .into_iter()
        .find_map(|(on, reason)| on.then_some(reason))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Recycle,
    /// Not now, and why (for the log).
    Skip(&'static str),
}

/// Whether to recycle now. `settled`: the page process's committed bytes
/// once it settled, if it has; `now`: its committed bytes now. `forced`
/// (the bench build's `recycle-now`) ignores the threshold, never the
/// screen or what is open.
pub fn decide(
    screen: Screen,
    held: Held,
    settled: Option<u64>,
    now: u64,
    forced: bool,
) -> Decision {
    if !screen.hidden() {
        return Decision::Skip("the screen is back");
    }
    if let Some(reason) = held.reason() {
        return Decision::Skip(reason);
    }
    if forced {
        return Decision::Recycle;
    }
    let Some(settled) = settled else {
        return Decision::Skip("not settled yet");
    };
    if now.saturating_sub(settled) < RECYCLE_ABOVE {
        return Decision::Skip("under the threshold");
    }
    Decision::Recycle
}

/// `bytes` in MB with one decimal, for the log.
pub fn mb(bytes: u64) -> String {
    let tenths = (bytes * 10 + MB / 2) / MB;
    format!("{}.{}", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCKED: Screen = Screen {
        locked: true,
        display_off: false,
    };

    #[test]
    fn hidden_when_locked_or_display_off() {
        assert!(!Screen::default().hidden());
        assert!(LOCKED.hidden());
        assert!(
            Screen {
                locked: false,
                display_off: true
            }
            .hidden()
        );
        assert!(display_off(0));
        assert!(!display_off(1));
        assert!(!display_off(2));
    }

    #[test]
    fn recycles_only_past_the_threshold() {
        let held = Held::default();
        let settled = Some(30 * MB);
        assert_eq!(
            decide(LOCKED, held, settled, 49 * MB, false),
            Decision::Skip("under the threshold")
        );
        assert_eq!(
            decide(LOCKED, held, settled, 50 * MB, false),
            Decision::Recycle
        );
        assert_eq!(
            decide(LOCKED, held, None, 90 * MB, false),
            Decision::Skip("not settled yet")
        );
        // Less than it settled at: never wraps into a huge growth.
        assert_eq!(
            decide(LOCKED, held, settled, MB, false),
            Decision::Skip("under the threshold")
        );
    }

    #[test]
    fn never_while_seen_or_held() {
        let settled = Some(30 * MB);
        assert_eq!(
            decide(Screen::default(), Held::default(), settled, 90 * MB, true),
            Decision::Skip("the screen is back")
        );
        let held = Held {
            previews: true,
            drag: true,
            ..Held::default()
        };
        assert_eq!(
            decide(LOCKED, held, settled, 90 * MB, true),
            Decision::Skip("previews are open")
        );
        assert_eq!(
            Held {
                keyboard: true,
                ..Held::default()
            }
            .reason(),
            Some("the dock has the keyboard")
        );
    }

    #[test]
    fn forced_ignores_the_threshold() {
        assert_eq!(
            decide(LOCKED, Held::default(), None, 0, true),
            Decision::Recycle
        );
    }

    #[test]
    fn megabytes_for_the_log() {
        assert_eq!(mb(0), "0.0");
        assert_eq!(mb(33 * MB + MB / 10), "33.1");
        assert_eq!(mb(55 * MB), "55.0");
    }
}
