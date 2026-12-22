//! End task in an app's menu (Windows 11: Settings, System, For
//! developers, End task): which processes may be ended. Pure logic; the
//! ending itself is in `win::apps::end_task`.
//!
//! A process is ended only if it owns one of the app's windows and is not
//! the dock, a process the dock started, or a part of the Windows shell.

/// Programs End task never ends: the shell, and the host of every Store
/// app's frame (the app itself is the process inside the frame).
const SHELL: [&str; 6] = [
    "explorer.exe",
    "ApplicationFrameHost.exe",
    "ShellExperienceHost.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
    "TextInputHost.exe",
];
/// How far up a process's parents are followed.
const MAX_DEPTH: usize = 64;

/// Why a process is not ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The dock, or a process it started.
    Ours,
    /// A part of the Windows shell.
    Shell,
    /// Gone, or its program can't be told.
    Unknown,
}

/// Whether End task may end process `pid`, whose program is `exe` (its
/// file name), with `parent` giving each process's parent.
pub fn may_end(
    pid: u32,
    own_pid: u32,
    exe: Option<&str>,
    parent: impl Fn(u32) -> Option<u32>,
) -> Result<(), Keep> {
    if pid == 0 {
        return Err(Keep::Unknown);
    }
    let mut at = pid;
    let mut seen = Vec::new();
    for _ in 0..MAX_DEPTH {
        if at == own_pid {
            return Err(Keep::Ours);
        }
        // A parent's id can be reused by a later process, so the chain can
        // loop; it stops there.
        if at == 0 || seen.contains(&at) {
            break;
        }
        seen.push(at);
        match parent(at) {
            Some(up) => at = up,
            None => break,
        }
    }
    let exe = exe.ok_or(Keep::Unknown)?;
    if SHELL.iter().any(|shell| shell.eq_ignore_ascii_case(exe)) {
        return Err(Keep::Shell);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(pid: u32) -> Option<u32> {
        // 4 (system) > 100 (explorer) > 200 (the dock) > 300 (its web view)
        // > 310 (a renderer); 100 > 400 (an app) > 410 (its child).
        match pid {
            100 => Some(4),
            200 | 400 => Some(100),
            300 => Some(200),
            310 => Some(300),
            410 => Some(400),
            // A loop: an old parent id reused.
            500 => Some(501),
            501 => Some(500),
            _ => None,
        }
    }

    #[test]
    fn ends_an_app_but_never_the_dock_or_the_shell() {
        assert_eq!(may_end(400, 200, Some("probe.exe"), tree), Ok(()));
        assert_eq!(may_end(410, 200, Some("probe.exe"), tree), Ok(()));
        assert_eq!(
            may_end(200, 200, Some("kaleo-dock.exe"), tree),
            Err(Keep::Ours)
        );
        assert_eq!(
            may_end(310, 200, Some("msedgewebview2.exe"), tree),
            Err(Keep::Ours)
        );
        assert_eq!(
            may_end(100, 200, Some("EXPLORER.EXE"), tree),
            Err(Keep::Shell)
        );
        assert_eq!(
            may_end(400, 200, Some("ApplicationFrameHost.exe"), tree),
            Err(Keep::Shell)
        );
        assert_eq!(may_end(400, 200, None, tree), Err(Keep::Unknown));
        assert_eq!(may_end(0, 200, Some("probe.exe"), tree), Err(Keep::Unknown));
        // A loop in the parents ends the walk.
        assert_eq!(may_end(500, 200, Some("probe.exe"), tree), Ok(()));
    }
}
