//! What the local widgets (src/widgets/local) need of the core. Each part
//! starts with the first widget that asks for it and does nothing on its
//! own.

pub mod activity;
pub mod bluetooth;
pub mod evening;
pub mod nearby;
pub mod network;
pub mod ring;
pub mod screens;
pub mod uptime;

/// Widget `id` was removed: what it had the core do ends. Its page says so
/// too, but not when it goes with the widget, the last one on the desktop.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn forget(id: u32) {
    ring::forget(id);
    activity::set(id, None);
    evening::set(id, None, |_| {});
}
