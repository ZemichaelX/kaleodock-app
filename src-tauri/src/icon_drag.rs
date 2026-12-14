//! Dragging other apps' icons between the dock and Hidden icons (Figma
//! 834:40816), which are two windows with a web view each.
//!
//! The window where the drag began keeps the pointer (Windows captures it
//! while the button is down) and tells the core where it is. The core
//! knows where both windows are on the screen: when the pointer is over
//! the other window, it tells that one (`IconDragged`), which draws the
//! icon and a place for it, and says which place (`slot`). On release the
//! icon lands in the place shown under the pointer; anywhere else nothing
//! moves. Hidden icons opened in the drag then takes the keyboard.
//!
//! Everything here runs on the main thread (IPC commands), where the dock
//! and the panels live.

use std::sync::{Mutex, OnceLock};

use kaleo_core::appbar::Rect;
use kaleo_core::tray_places::List;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};

use crate::ipc::{IconDragOver, IconDragged, IconSlot, IconWindow};

static APP: OnceLock<AppHandle> = OnceLock::new();
static DRAG: Mutex<Option<Drag>> = Mutex::new(None);

struct Drag {
    id: u32,
    from: IconWindow,
    /// The window under the pointer, if either.
    over: Option<IconWindow>,
    /// Where the other window shows the icon would land.
    slot: Option<IconSlot>,
}

/// From now on drags reach the other window.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// The window on the screen, in physical pixels: the dock's window, or the
/// open Hidden icons. Its top-left is its page's origin.
fn rect_of(window: IconWindow) -> Option<Rect> {
    match window {
        IconWindow::Dock => crate::dock::geometry().map(|dock| dock.window),
        IconWindow::Hidden => crate::panel::hidden_rect(),
    }
}

/// The part of the window that takes the pointer now: for the dock, its
/// room for magnified icons only while the pointer is on it.
fn reach_of(window: IconWindow) -> Option<Rect> {
    match window {
        IconWindow::Dock => crate::dock::geometry().map(|dock| dock.reach),
        IconWindow::Hidden => crate::panel::hidden_rect(),
    }
}

fn contains(rect: Rect, (x, y): (i32, i32)) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

/// The window under a point on the screen. Hidden icons first: it sits
/// above the dock and may overlap its window.
fn under(point: (i32, i32)) -> Option<IconWindow> {
    [IconWindow::Hidden, IconWindow::Dock]
        .into_iter()
        .find(|window| reach_of(*window).is_some_and(|rect| contains(rect, point)))
}

/// `x`, `y` in `from` as a point on the screen.
fn on_screen(from: IconWindow, x: i32, y: i32) -> Option<(i32, i32)> {
    rect_of(from).map(|rect| (rect.left.saturating_add(x), rect.top.saturating_add(y)))
}

fn tell(over: Option<IconDragOver>) {
    if let Some(app) = APP.get()
        && let Err(err) = IconDragged(over).emit(app)
    {
        warn!(%err, "icon drag: the other window was not told");
    }
}

/// The pointer moved in a drag of icon `id` from `from`. Returns the
/// window it is over.
pub fn moved(id: u32, from: IconWindow, x: i32, y: i32) -> Option<IconWindow> {
    let point = on_screen(from, x, y)?;
    let over = under(point);
    let Ok(mut drag) = DRAG.lock() else {
        return over;
    };
    let current = match drag.as_mut() {
        Some(current) if current.id == id && current.from == from => current,
        _ => {
            debug!(?from, "icon drag: began");
            drag.insert(Drag {
                id,
                from,
                over: None,
                slot: None,
            })
        }
    };
    let other = over.filter(|window| *window != from);
    let was_other = current.over.filter(|window| *window != from);
    if let Some(window) = other
        && let Some(rect) = rect_of(window)
    {
        if was_other != Some(window) {
            current.slot = None;
        }
        tell(Some(IconDragOver {
            id,
            window,
            x: point.0 - rect.left,
            y: point.1 - rect.top,
        }));
    } else if was_other.is_some() {
        current.slot = None;
        tell(None);
    }
    current.over = over;
    over
}

/// The other window shows the icon would land at `slot`.
pub fn slot(slot: Option<IconSlot>) {
    if let Ok(mut drag) = DRAG.lock()
        && let Some(drag) = drag.as_mut()
    {
        drag.slot = slot;
    }
}

/// The drag of icon `id` from `from` ended at `x`, `y` in it; `own` is
/// where it lands if that is over `from`.
pub fn ended(id: u32, from: IconWindow, x: i32, y: i32, own: Option<IconSlot>) {
    let drag = DRAG.lock().ok().and_then(|mut drag| drag.take());
    let over = on_screen(from, x, y).and_then(under);
    if drag
        .as_ref()
        .is_some_and(|drag| drag.over.is_some_and(|window| window != from))
    {
        tell(None);
    }
    let shown_by_other = drag
        .filter(|drag| drag.id == id && drag.over == over)
        .and_then(|drag| drag.slot);
    let landing = match over {
        Some(window) if window == from => own,
        // Over the other window before it said where: its last place.
        Some(window) => shown_by_other.or(Some(IconSlot {
            hidden: window == IconWindow::Hidden,
            index: u32::MAX,
        })),
        None => None,
    };
    if let Some(slot) = landing {
        info!(?from, ?over, hidden = slot.hidden, "icon drag: dropped");
        place(id, slot);
    } else {
        info!(?from, "icon drag: dropped outside, nothing moved");
    }
    crate::panel::focus_hidden();
}

/// Icon `id` to `slot`, saved.
pub fn place(id: u32, slot: IconSlot) {
    let list = if slot.hidden {
        List::Hidden
    } else {
        List::Shown
    };
    crate::tray_icons::place(id, list, usize::try_from(slot.index).unwrap_or(usize::MAX));
}
