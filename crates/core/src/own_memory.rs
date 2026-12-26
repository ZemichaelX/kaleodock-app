//! What Kaleo's own processes hold, for the log (KD-406): which processes
//! are Kaleo's, and one line of numbers by role. The words are those of
//! `scripts/memory.ps1`, so a line of the log can be laid beside its table.
//! Roles and numbers only: no program, window or title is ever in it.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::end_task::still_parent;
use crate::recycle::mb;

const WEB_VIEW: &str = "msedgewebview2.exe";
const WATCHDOG: &str = "kaleo-watchdog.exe";

/// What a process of Kaleo's is there for, in the order the log names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Dock,
    /// The pages: the dock's, the widgets' and the popups' share one.
    Renderer,
    Browser,
    Gpu,
    /// `WebView2`'s helpers, such as the one that stores.
    Utility,
    Watchdog,
    /// What `WebView2` doesn't list: its crash handler.
    Other,
}

impl Role {
    const fn name(self) -> &'static str {
        match self {
            Self::Dock => "kaleo-dock",
            Self::Renderer => "renderer",
            Self::Browser => "browser",
            Self::Gpu => "gpu-process",
            Self::Utility => "utility",
            Self::Watchdog => "kaleo-watchdog",
            Self::Other => "other",
        }
    }
}

/// What one process holds, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holds {
    /// Task Manager's Memory: the private working set.
    pub memory: u64,
    /// What it has reserved, in RAM or not.
    pub reserved: u64,
}

/// Kaleo's processes among `listed` (parent and program file name, by id):
/// this one, the `WebView2` processes under it, and the watchdog, which is
/// started apart. An app opened from the dock is under it too and isn't
/// Kaleo's, nor is a web view of that app's own: so the way down goes only
/// from one `WebView2` process to the next. A web view's process has no role
/// yet: `WebView2` says which is which.
#[must_use]
pub fn ours<S: std::hash::BuildHasher>(
    own: u32,
    listed: &HashMap<u32, (u32, String), S>,
    started: impl Fn(u32) -> Option<u64>,
) -> Vec<(u32, Option<Role>)> {
    let is = |exe: &str, program: &str| exe.eq_ignore_ascii_case(program);
    let mut found = vec![(own, Some(Role::Dock))];
    let mut next = 0;
    while let Some(&(parent, _)) = found.get(next) {
        next += 1;
        for (&pid, (up, exe)) in listed {
            if *up == parent
                && is(exe, WEB_VIEW)
                && !found.iter().any(|&(its, _)| its == pid)
                && still_parent(started(pid), started(parent))
            {
                found.push((pid, None));
            }
        }
    }
    found.extend(
        listed
            .iter()
            .filter(|(_, (_, exe))| is(exe, WATCHDOG))
            .map(|(&pid, _)| (pid, Some(Role::Watchdog))),
    );
    found
}

/// The memory of every process added up, in bytes.
#[must_use]
pub fn memory(read: &[(Role, Holds)]) -> u64 {
    read.iter().map(|(_, holds)| holds.memory).sum()
}

/// "7 processes, 71.3 MB of 158.0 reserved: kaleo-dock 17.1/29.6, …". A
/// role with several processes says how many.
#[must_use]
pub fn say(read: &[(Role, Holds)]) -> String {
    let reserved: u64 = read.iter().map(|(_, holds)| holds.reserved).sum();
    let mut line = format!(
        "{} processes, {} MB of {} reserved:",
        read.len(),
        mb(memory(read)),
        mb(reserved)
    );
    let mut roles: Vec<Role> = read.iter().map(|&(role, _)| role).collect();
    roles.sort_unstable();
    roles.dedup();
    for (index, role) in roles.into_iter().enumerate() {
        let of_role = || read.iter().filter(|(its, _)| *its == role);
        let count = of_role().count();
        let _ = write!(
            line,
            "{} {} {}/{}",
            if index == 0 { "" } else { "," },
            role.name(),
            mb(of_role().map(|(_, holds)| holds.memory).sum()),
            mb(of_role().map(|(_, holds)| holds.reserved).sum()),
        );
        if count > 1 {
            let _ = write!(line, " (x{count})");
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    fn listed(rows: &[(u32, u32, &str)]) -> HashMap<u32, (u32, String)> {
        rows.iter()
            .map(|&(pid, parent, exe)| (pid, (parent, exe.to_owned())))
            .collect()
    }

    fn sorted(found: Vec<(u32, Option<Role>)>) -> Vec<u32> {
        let mut pids: Vec<u32> = found.into_iter().map(|(pid, _)| pid).collect();
        pids.sort_unstable();
        pids
    }

    #[test]
    fn the_dock_its_web_views_and_the_watchdog_are_ours() {
        let all = listed(&[
            (10, 1, "kaleo-dock.exe"),
            (11, 10, "msedgewebview2.exe"),
            (12, 11, "msedgewebview2.exe"),
            (13, 11, "MSEdgeWebView2.exe"),
            (20, 1, "kaleo-watchdog.exe"),
            (30, 1, "explorer.exe"),
        ]);
        let found = ours(10, &all, |_| None);
        assert!(found.contains(&(10, Some(Role::Dock))));
        assert!(found.contains(&(11, None)));
        assert!(found.contains(&(20, Some(Role::Watchdog))));
        assert_eq!(sorted(found), [10, 11, 12, 13, 20]);
    }

    #[test]
    fn an_app_opened_from_the_dock_is_not_ours_nor_are_its_web_views() {
        let all = listed(&[
            (10, 1, "kaleo-dock.exe"),
            (11, 10, "msedgewebview2.exe"),
            (40, 10, "mail.exe"),
            (41, 40, "msedgewebview2.exe"),
        ]);
        assert_eq!(sorted(ours(10, &all, |_| None)), [10, 11]);
    }

    #[test]
    fn a_web_view_older_than_the_dock_had_another_parent() {
        let all = listed(&[
            (10, 1, "kaleo-dock.exe"),
            (11, 10, "msedgewebview2.exe"),
            (12, 10, "msedgewebview2.exe"),
        ]);
        let started = |pid| Some(if pid == 12 { 5 } else { 100 });
        assert_eq!(sorted(ours(10, &all, started)), [10, 11]);
    }

    #[test]
    fn the_line_adds_up_by_role_in_one_order() {
        let holds = |memory, reserved| Holds {
            memory: memory * MB,
            reserved: reserved * MB,
        };
        let read = [
            (Role::Watchdog, holds(1, 2)),
            (Role::Renderer, holds(20, 40)),
            (Role::Dock, holds(17, 30)),
            (Role::Renderer, holds(3, 5)),
        ];
        assert_eq!(memory(&read), 41 * MB);
        assert_eq!(
            say(&read),
            "4 processes, 41.0 MB of 77.0 reserved: kaleo-dock 17.0/30.0, \
             renderer 23.0/45.0 (x2), kaleo-watchdog 1.0/2.0"
        );
    }
}
