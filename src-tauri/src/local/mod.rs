//! What the local widgets (src/widgets/local) need of the core. Each part
//! starts with the first widget that asks for it and does nothing on its
//! own.

#[allow(
    dead_code,
    reason = "nothing calls it until ipc.rs has read_use and set_nudge"
)]
pub mod activity;
#[allow(
    dead_code,
    reason = "nothing calls it until ipc.rs has set_evening and read_warm"
)]
pub mod evening;
#[allow(
    dead_code,
    reason = "nothing calls it until ipc.rs has read_use and set_nudge"
)]
pub mod ring;
#[allow(
    dead_code,
    unused_imports,
    reason = "nothing calls it until ipc.rs has read_screens and set_screen"
)]
pub mod screens;
#[allow(dead_code, reason = "nothing calls it until ipc.rs has read_uptime")]
pub mod uptime;
