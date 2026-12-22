//! Windows implementations. Every `unsafe` block is small, says why it is
//! sound, and sits behind a safe function; every handle has an owner that
//! frees it.

pub mod appbar;
pub mod apps;
pub mod audio;
pub mod backdrop;
pub mod brightness;
pub mod clipboard;
pub mod clock;
pub mod cpu;
pub mod desktop_layer;
pub mod frameless;
pub mod hang;
pub mod hotkey;
pub mod http;
pub mod instance;
pub mod machine;
pub mod media;
pub mod monitor;
pub mod network;
pub mod peek;
mod peek_scene;
pub mod policy_config;
pub mod popup;
pub mod power;
pub mod power_request;
pub mod radios;
pub mod ram;
pub mod recycle_bin;
pub mod rehide;
pub mod screen;
pub mod shadow;
pub mod shell_calls;
pub mod shell_window;
pub mod shortcut_keys;
pub mod start;
pub mod startup;
pub mod theme;
pub mod thumbnail;
pub mod tray_icons;
pub mod wallpaper;
pub mod watch;
pub mod watchdog;
pub mod wheel;
pub mod wifi;
pub mod zones;
