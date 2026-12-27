//! The names of the desktop's icons behind the dock's, the widgets'
//! and the Island's texts (KD-462): Windows draws them sharp behind clear glass, so where one
//! lies behind a text it is covered there.
//!
//! `kaleo_core::win::desktop_icons` asks Windows on threads of its own;
//! nothing here waits for it, neither the main thread nor a reveal. Asked
//! when the dock is placed (start, another screen, size, scale or edge), once the
//! taskbar has gone, before each reveal, when Explorer came back, when the
//! glass changed, and by itself when an icon came, went or moved. While
//! nothing shows through the glass it isn't asked, and nothing watches.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kaleo_core::win::desktop_icons::{Icons, Said};
use tauri::AppHandle;
use tracing::{debug, info};

/// How long Explorer has to spread the icons over a new room.
const SPREAD: Duration = Duration::from_secs(1);

static ICONS: Mutex<Option<Icons>> = Mutex::new(None);

/// The dock can lie over the desktop's icons: with Hide on Never Windows
/// keeps them clear of it.
static OVER: AtomicBool = AtomicBool::new(false);
/// That changed, and the dock hasn't settled on it yet.
static TURNED: AtomicBool = AtomicBool::new(false);

/// The dock was placed, or its Hide changed: `over` where it isn't on
/// Never.
pub fn dock_over(app: &AppHandle, over: bool) {
    if OVER.swap(over, Ordering::SeqCst) != over {
        TURNED.store(true, Ordering::SeqCst);
    }
    ask(app);
}

/// Whether an icon can lie behind the dock at all.
pub fn may_be_behind_dock() -> bool {
    OVER.load(Ordering::SeqCst)
}

/// Asks where the icons are now, and settles the glass if that is news.
/// Returns at once.
pub fn ask(app: &AppHandle) {
    let Ok(mut icons) = ICONS.lock() else {
        return;
    };
    if !crate::glass::shows_names() {
        *icons = None;
        return;
    }
    if let Some(icons) = icons.as_ref() {
        icons.ask();
        return;
    }
    let told = app.clone();
    *icons = Icons::start(Box::new(move |said| heard(&told, said)));
    if icons.is_none() {
        // Nobody will answer. Not under the lock: the glass may ask again.
        drop(icons);
        heard(
            app,
            Said {
                icons: None,
                took: std::time::Duration::ZERO,
            },
        );
    }
}

/// The taskbar has gone, or is there again, or a screen has another size or
/// scale (KD-591). Explorer spreads the icons anew over the room there is
/// then, and says so of none of them (KD-518): asked now, and once more when
/// it is done.
pub fn spread_anew(app: &AppHandle) {
    ask(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SPREAD).await;
        ask(&app);
    });
}

/// On the watch's own thread.
fn heard(app: &AppHandle, Said { icons, took }: Said) {
    let ms = took.as_secs_f64() * 1000.0;
    let count = icons.as_ref().map(Vec::len);
    let news = crate::glass::icons_are(icons);
    if !TURNED.swap(false, Ordering::SeqCst) && !news {
        debug!(?count, ms, "desktop icons: where they were");
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::tone::settle_dock(&handle, None);
        crate::widgets::desk_changed();
        crate::island::names_heard();
        // Numbers alone, never what they are called.
        let (dock, widgets) = crate::glass::backed();
        info!(
            ?count,
            ms, dock, widgets, "desktop icons: asked where they are"
        );
    });
}
