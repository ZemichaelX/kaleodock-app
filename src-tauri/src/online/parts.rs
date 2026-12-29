//! What Windows gives every online service: its HTTP stack, Credential
//! Manager, the clock, the browser and a thread.

use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use kaleo_core::online::account::Clock;
use kaleo_core::widgets::WidgetKind;
use kaleo_core::win::apps::shell;
use tauri::AppHandle;
use tracing::{info, warn};
use windows::Foundation::Uri;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::core::HSTRING;

pub use kaleo_core::online::USER_AGENT;

/// How long a sign-in waits for the UI thread to say which widgets are out.
const UI_WITHIN: Duration = Duration::from_secs(2);

/// Whether a widget of one of `kinds` can still be seen, for a sign-in that
/// waits for the user in the browser, on a thread of its own. Only the UI
/// thread knows the widgets: asked from any other, `widgets::has` says no to
/// everything, and each sign-in ended 5 s after its code was shown (KD-655).
/// A UI thread that is busy for a moment ends none.
pub fn any_out(app: &AppHandle, kinds: &'static [WidgetKind]) -> bool {
    let (tell, told) = mpsc::sync_channel(1);
    let asked = app.run_on_main_thread(move || {
        let _ = tell.send(kinds.iter().any(|&kind| crate::widgets::has(kind)));
    });
    let out = asked.is_ok() && told.recv_timeout(UI_WITHIN).unwrap_or(true);
    if !out {
        info!("online: a sign-in stops, its last widget is gone");
    }
    out
}

pub struct Now;

impl Clock for Now {
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            })
    }

    fn sleep_ms(&self, ms: i64) {
        std::thread::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
    }

    /// Drawn anew at each start: nothing about the PC goes into it, and it
    /// is never sent.
    fn turn(&self) -> i64 {
        static TURN: OnceLock<i64> = OnceLock::new();
        *TURN.get_or_init(|| {
            let drawn = RandomState::new().build_hasher().finish() % 1000;
            i64::try_from(drawn).unwrap_or(0)
        })
    }
}

/// Opens a page in the user's browser. The service has checked the address
/// (`kaleo_core::online::link`); here Windows' own parser has the last word
/// on what it is, so nothing but a web page ever gets to the shell.
pub fn open(url: &str) {
    let url = url.to_owned();
    // On a thread of its own: the shell wants COM in a single-threaded
    // apartment, and a thread of the pool can't be one for good.
    spawn(Box::new(move || {
        // SAFETY: this thread's first COM call, undone below.
        let com =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let opened = page(&url).and_then(|page| shell::open(&page, None, false));
        if let Err(err) = opened {
            warn!(%err, "online: a page didn't open");
        }
        if com.is_ok() {
            // SAFETY: pairs with the call above, which succeeded.
            unsafe { CoUninitialize() };
        }
    }));
}

/// The address as Windows reads it, if it is a web page.
fn page(url: &str) -> windows::core::Result<String> {
    let uri = Uri::CreateUri(&HSTRING::from(url))?;
    let scheme = uri.SchemeName()?.to_string();
    let page = uri.AbsoluteUri()?.to_string();
    let odd = |char: char| char.is_whitespace() || char.is_control() || char == '"';
    if !matches!(scheme.as_str(), "https" | "http") || uri.Host()?.is_empty() || page.contains(odd)
    {
        return Err(E_INVALIDARG.into());
    }
    Ok(page)
}

pub fn spawn(work: Box<dyn FnOnce() + Send>) {
    let spawned = std::thread::Builder::new()
        .name("online".into())
        .spawn(work);
    if let Err(err) = spawned {
        warn!(%err, "online: no thread");
    }
}
