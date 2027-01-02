//! The glass behind a popup's card: what is behind the window, blurred by
//! Windows, clipped to the card's rounded shape.
//!
//! Windows 11 draws the older accent blur (`popup::blur_behind`'s
//! fallback) over the window's whole rectangle and ignores its region, so
//! a rounded card had square patches of blur at its corners. The CI corner
//! probe shows it for every window style and order of calls. Here instead
//! the window gets a composition visual under its web view, painted with
//! the host backdrop brush (Windows' own blurred copy of what is behind
//! the window, as acrylic uses) and clipped by a rounded rectangle, so the
//! glass ends exactly where the card does.
//!
//! Needs `DWMWA_USE_HOSTBACKDROPBRUSH` (Windows 11). Before Windows 11, and
//! where Windows refuses it, [`on`] returns `false` and the caller keeps the
//! accent blur. Main thread only: the visuals belong to the thread that owns
//! the windows.
//!
//! Windows can also hand the brush a black picture and say nothing (KD-343):
//! the caller reads the screen to tell, and asks for a new glass with
//! [`renew`].
//!
//! [`release`] must run before the process ends. Left to the thread's own
//! clean-up, the window targets were released inside `ExitProcess`, after
//! Windows had taken down the messaging they need, and Windows ended the
//! dock with a fail-fast (0xe0464645 in dcomp.dll, seen on CI): a Quit
//! that looked like a crash to the watchdog.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use tracing::{debug, info, warn};
use windows::Foundation::TimeSpan;
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{BOOL, Interface, h};
use windows_numerics::Vector2;

use super::version;
use crate::appbar::Rect;

/// One window's glass.
struct Glass {
    /// Keeps the visual on the window.
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    /// The clip: the card's rounded rectangle, or nothing at all.
    shape: CompositionRoundedRectangleGeometry,
}

/// A card in its window and its corner radius, in physical pixels.
type Card = (Rect, i32);

/// What every window's glass shares on this thread.
struct Shared {
    /// The queue composition commits on, when the thread had none.
    queue: Option<DispatcherQueueController>,
    compositor: Compositor,
}

thread_local! {
    static SHARED: RefCell<Option<Shared>> = const { RefCell::new(None) };
    static GLASS: RefCell<HashMap<isize, Glass>> = RefCell::new(HashMap::new());
    /// The card each window was last given ([`shape`]), also before it has
    /// any glass: glass made later is clipped to it.
    static CARDS: RefCell<HashMap<isize, Card>> = RefCell::new(HashMap::new());
    /// Set by [`release`]: no glass is made after it.
    static RELEASED: Cell<bool> = const { Cell::new(false) };
    /// Said once: this Windows has no such glass.
    static TOLD: Cell<bool> = const { Cell::new(false) };
}

/// Lets go of every window's glass, then the compositor, then its queue,
/// while the thread can still do it cleanly. Call it once the windows will
/// not be shown again, before the process ends; [`on`] makes no more glass
/// after it.
pub fn release() {
    RELEASED.set(true);
    drop(GLASS.take());
    if let Some(shared) = SHARED.take() {
        drop(shared.compositor);
        drop(shared.queue);
    }
}

fn key(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

/// Shows the glass behind `hwnd` (ours, transparent), making it the first
/// time. It shows only inside the last [`shape`] given, also one given
/// before the glass was there; none yet means none of it shows. Returns `false` where Windows doesn't offer it.
pub fn on(hwnd: HWND) -> bool {
    let shown = GLASS.with_borrow(|all| {
        all.get(&key(hwnd))
            .map(|glass| glass.visual.SetIsVisible(true).is_ok())
    });
    if let Some(shown) = shown {
        return shown;
    }
    if RELEASED.get() {
        return false;
    }
    if !version::has_host_backdrop() {
        if !TOLD.replace(true) {
            info!("backdrop: before Windows 11, so Windows' older blur");
        }
        return false;
    }
    match make(hwnd) {
        Ok(glass) => {
            let shown = glass.visual.SetIsVisible(true).is_ok();
            clip(&glass, card(hwnd));
            GLASS.with_borrow_mut(|all| all.insert(key(hwnd), glass));
            info!("backdrop: rounded glass behind the popups");
            shown
        }
        Err(err) => {
            warn!(%err, "backdrop: no rounded glass, so Windows' older blur");
            false
        }
    }
}

/// As [`on`], for a window whose glass is there already: the blur comes in
/// over `ms`, or at once with 0. One that shows stays as it is. Returns
/// whether it came just now.
pub fn on_softly(hwnd: HWND, ms: u32) -> bool {
    let shows = GLASS.with_borrow(|all| {
        all.get(&key(hwnd))
            .is_some_and(|glass| glass.visual.IsVisible().unwrap_or(false))
    });
    if shows {
        return false;
    }
    if !on(hwnd) {
        return false;
    }
    GLASS.with_borrow(|all| {
        if let Some(glass) = all.get(&key(hwnd))
            && let Err(err) = come_in(&glass.visual, ms)
        {
            debug!(%err, "backdrop: it comes at once");
            let _ = glass.visual.SetOpacity(1.0);
        }
    });
    true
}

fn come_in(visual: &SpriteVisual, ms: u32) -> windows::core::Result<()> {
    if ms == 0 {
        return visual.SetOpacity(1.0);
    }
    let fade = visual.Compositor()?.CreateScalarKeyFrameAnimation()?;
    fade.InsertKeyFrame(0.0, 0.0)?;
    fade.InsertKeyFrame(1.0, 1.0)?;
    // In steps of 100 ns.
    fade.SetDuration(TimeSpan {
        Duration: i64::from(ms) * 10_000,
    })?;
    visual.StartAnimation(h!("Opacity"), &fade)
}

/// Hides the glass behind `hwnd`, if it has any.
pub fn off(hwnd: HWND) {
    GLASS.with_borrow(|all| {
        if let Some(glass) = all.get(&key(hwnd)) {
            let _ = glass.visual.SetIsVisible(false);
        }
    });
}

/// Lets go of every window's glass and of what it was made with. The next
/// [`on`] makes each anew with a compositor of its own: for a blur that was
/// real here and went black (KD-690). Call it while none of them shows.
pub fn start_over() {
    for window in GLASS.take().into_keys() {
        if let Err(err) = allow(HWND(window as *mut _), false) {
            debug!(%err, "backdrop: Windows kept the old one allowed");
        }
    }
    SHARED.with_borrow_mut(|shared| {
        // The queue serves the thread, and stays.
        if let Some(shared) = shared {
            match Compositor::new() {
                Ok(compositor) => shared.compositor = compositor,
                Err(err) => warn!(%err, "backdrop: the old compositor stays"),
            }
        }
    });
}

/// Lets go of the glass behind `hwnd`, asks Windows for the backdrop from
/// the start, and makes it a new one with the same shape. Returns `false`
/// where it had none, or Windows refused.
pub fn renew(hwnd: HWND) -> bool {
    let Some(old) = GLASS.with_borrow_mut(|all| all.remove(&key(hwnd))) else {
        return false;
    };
    drop(old);
    if let Err(err) = allow(hwnd, false) {
        warn!(%err, "backdrop: Windows kept the old one allowed");
    }
    on(hwnd)
}

/// The card `hwnd` shows now, if it is clipped to one.
pub fn card(hwnd: HWND) -> Option<Card> {
    CARDS.with_borrow(|all| all.get(&key(hwnd)).copied())
}

/// Whether `hwnd` has this glass, which follows [`shape`] alone. The older
/// accent blur follows the window's region.
pub fn has(hwnd: HWND) -> bool {
    GLASS.with_borrow(|all| all.contains_key(&key(hwnd)))
}

/// Clips the glass behind `hwnd`, now or once it has any, to a rounded
/// rectangle in the window, in physical pixels, or to nothing (`None`).
pub fn shape(hwnd: HWND, card: Option<Card>) {
    CARDS.with_borrow_mut(|all| match card {
        Some(card) => all.insert(key(hwnd), card),
        None => all.remove(&key(hwnd)),
    });
    GLASS.with_borrow(|all| {
        if let Some(glass) = all.get(&key(hwnd)) {
            clip(glass, card);
        }
    });
}

fn clip(glass: &Glass, card: Option<Card>) {
    let (size, at, corner) = card.map_or_else(Default::default, |(card, radius)| {
        (
            vector(card.width(), card.height()),
            vector(card.left, card.top),
            vector(radius, radius),
        )
    });
    if glass.shape.SetSize(size).is_err()
        || glass.shape.SetOffset(at).is_err()
        || glass.shape.SetCornerRadius(corner).is_err()
    {
        warn!("backdrop: Windows refused the card's shape");
    }
}

#[allow(clippy::cast_precision_loss)] // Window sizes are far below 2^24.
fn vector(x: i32, y: i32) -> Vector2 {
    Vector2 {
        X: x.max(0) as f32,
        Y: y.max(0) as f32,
    }
}

/// Whether Windows lets `hwnd` (ours) use what is behind it.
fn allow(hwnd: HWND, yes: bool) -> windows::core::Result<()> {
    let yes = BOOL::from(yes);
    // SAFETY: our own window; `yes` outlives the call and is the BOOL this
    // attribute takes.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            std::ptr::from_ref(&yes).cast(),
            4,
        )
    }
}

fn make(hwnd: HWND) -> windows::core::Result<Glass> {
    allow(hwnd, true)?;
    let compositor = compositor()?;
    let interop: ICompositorDesktopInterop = compositor.cast()?;
    // SAFETY: our own window, owned by this thread, which has a dispatcher
    // queue (`compositor`). Not topmost: the web view draws over it.
    let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false) }?;
    let visual = compositor.CreateSpriteVisual()?;
    visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    visual.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
    let shape = compositor.CreateRoundedRectangleGeometry()?;
    shape.SetSize(Vector2::default())?;
    visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
    visual.SetIsVisible(false)?;
    target.SetRoot(&visual)?;
    Ok(Glass {
        _target: target,
        visual,
        shape,
    })
}

/// This thread's compositor, made the first time with a dispatcher queue
/// for it to commit on if the thread has none.
fn compositor() -> windows::core::Result<Compositor> {
    if let Some(compositor) =
        SHARED.with_borrow(|shared| shared.as_ref().map(|shared| shared.compositor.clone()))
    {
        return Ok(compositor);
    }
    let queue = if DispatcherQueue::GetForCurrentThread().is_ok() {
        None
    } else {
        let options = DispatcherQueueOptions {
            dwSize: u32::try_from(std::mem::size_of::<DispatcherQueueOptions>()).unwrap_or(12),
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        // SAFETY: plain values; the queue serves this thread's message
        // loop and lives as long as the thread (`SHARED`).
        Some(unsafe { CreateDispatcherQueueController(options) }?)
    };
    let compositor = Compositor::new()?;
    SHARED.with_borrow_mut(|shared| {
        *shared = Some(Shared {
            queue,
            compositor: compositor.clone(),
        });
    });
    Ok(compositor)
}
