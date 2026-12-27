//! Kaleo Dock core: the system services. The UI is a thin view on top.
//!
//! Each service owns one domain, has its own error type, and keeps its
//! Windows calls behind a small seam so the logic is unit-tested on any OS.
//! Step 1 ships the services the dock needs to exist safely:
//!
//! - [`taskbar`]: hides the Windows taskbar and always restores it.
//! - [`appbar`]: reserves the dock's band on the screen edge.
//! - [`settings`]: versioned, migrated, crash-safe settings.
//! - [`diagnostics`]: the text behind "Copy diagnostics".

pub mod adapters;
pub mod alt_tab;
pub mod appbar;
pub mod apps;
pub mod aside;
pub mod attempt;
pub mod autohide;
pub mod background;
pub mod battery;
pub mod beat;
pub mod calc;
pub mod control;
pub mod cover;
pub mod cpu;
pub mod diagnostics;
pub mod drag_hold;
pub mod edit;
pub mod end_task;
pub mod fault;
pub mod feedback;
pub mod first_install;
pub mod flyout;
pub mod found;
pub mod glass;
pub mod hang;
pub mod hours;
pub mod ical;
pub mod in_the_way;
pub mod island;
pub mod jumplist;
pub mod keep_awake;
pub mod kept;
pub mod keys_route;
pub mod language;
pub mod license;
pub mod looks;
pub mod media;
pub mod menu;
pub mod moments;
pub mod notes;
pub mod notifications;
pub mod on_desktop;
pub mod on_top;
pub mod one_read;
pub mod online;
pub mod outside;
pub mod page_crash;
pub mod page_scale;
pub mod patient;
pub mod peek;
pub mod preview;
pub mod privacy;
pub mod ram;
pub mod recycle;
pub mod recycle_bin;
pub mod scenes;
pub mod search;
pub mod settings;
pub mod shadow;
pub mod shelf;
pub mod shortcuts;
pub mod starting;
pub mod switcher_rows;
pub mod taskband;
pub mod taskbar;
pub mod taskbar_hold;
pub mod tokens;
pub mod tone;
pub mod tone_kept;
pub mod tracker;
pub mod tray;
pub mod tray_pictures;
pub mod tray_places;
pub mod update;
pub mod wall;
pub mod wallpapers;
pub mod weather;
pub mod widgets;
#[cfg(windows)]
pub mod win;

pub use taskbar_guard::{HideMode, paths};
