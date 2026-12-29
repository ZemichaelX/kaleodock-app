//! Windows' own text size (Settings, Accessibility, Text size): 100% to
//! 225%, on top of every monitor's scale. Windows says when it changes, so
//! nothing here polls.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::UISettings;
use windows::core::IInspectable;

/// The size as last read (an `f64`'s bits); 0 before the first read.
static NOW: AtomicU64 = AtomicU64::new(0);

/// One for the life of the process: Windows' event ends with it.
fn settings() -> Option<&'static UISettings> {
    static SETTINGS: OnceLock<Option<UISettings>> = OnceLock::new();
    SETTINGS
        .get_or_init(|| match UISettings::new() {
            Ok(settings) => Some(settings),
            Err(err) => {
                tracing::warn!(%err, "text size: Windows doesn't say; taken as 100%");
                None
            }
        })
        .as_ref()
}

/// The text size, 1.0 for 100%.
#[must_use]
pub fn now() -> f64 {
    let bits = NOW.load(Ordering::SeqCst);
    if bits != 0 {
        return f64::from_bits(bits);
    }
    changed();
    f64::from_bits(NOW.load(Ordering::SeqCst))
}

/// Reads it again. Whether it differs from the last read.
pub fn changed() -> bool {
    let size = settings()
        .and_then(|settings| settings.TextScaleFactor().ok())
        .map_or(1.0, |size| size.clamp(1.0, 2.25));
    NOW.swap(size.to_bits(), Ordering::SeqCst) != size.to_bits()
}

/// Calls `heard` each time the user changes it, on a thread of Windows'.
/// Compare with [`changed`]: Windows may say it more than once.
pub fn watch(heard: impl Fn() + Send + 'static) {
    let Some(settings) = settings() else {
        return;
    };
    let handler = TypedEventHandler::<UISettings, IInspectable>::new(move |_, _| {
        heard();
        Ok(())
    });
    if let Err(err) = settings.TextScaleFactorChanged(&handler) {
        tracing::warn!(%err, "text size: a change is only seen with Windows' next one");
    }
}
