//! What the local widgets (src/widgets/local) need of the core. Each part
//! starts with the first widget that asks for it and does nothing on its
//! own.

pub mod activity;
pub mod bluetooth;
pub mod capacity;
pub mod claude;
#[cfg(windows)]
pub mod clipboard;
pub mod clips;
pub mod com;
pub mod cover;
pub mod disks;
pub mod docker;
pub mod evening;
pub mod exports;
pub mod files;
pub mod find;
pub mod games;
pub mod git;
pub mod gpu;
pub mod kept;
pub mod launch;
pub mod mixer;
pub mod nearby;
pub mod network;
pub mod oneshot;
#[cfg(windows)]
pub mod page_zone;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod pages;
pub mod played;
pub mod ports;
pub mod quiet_until;
pub mod reference;
pub mod registry;
pub mod ring;
pub mod ruler;
pub mod saved;
pub mod screens;
pub mod seek;
pub mod sleep;
pub mod sound;
pub mod theme;
#[cfg(windows)]
pub mod time_set;
pub mod uptime;
pub mod usage;
pub mod wave;

/// Widget `id` was removed: what it had the core do ends. Its page says so
/// too, but not when it goes with the widget, the last one on the desktop.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn forget(id: u32) {
    ring::forget(id);
    activity::set(id, None);
    evening::set(id, None, |_| {});
}

/// A list a widget keeps in a file on this PC ([`kept`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Pins,
    Usage,
    Games,
    Played,
    Exports,
    Reference,
}

/// Whether another program held the list's file for so long that this run
/// goes without it: the widget says so. Waits for that, over three seconds
/// at most: not on the dock's thread.
pub fn unread(list: List) -> bool {
    match list {
        List::Pins => files::pins::unread(),
        List::Usage => usage::unread(),
        List::Games => games::unread(),
        List::Played => played::unread(),
        List::Exports => exports::unread(),
        List::Reference => reference::unread(),
    }
}
