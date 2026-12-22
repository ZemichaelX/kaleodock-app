//! The online widgets' door to the core (`kaleo_core::online::serve`): one
//! command that passes a widget's question on and its answer back, and one
//! event when an account moves on. Asked only while such a widget can be
//! seen; with none out, nothing here runs.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

/// An account changed (connected, waiting for its code, ended); the
/// payload is the service's name. Whoever shows it asks again.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct OnlineChanged(pub String);

/// Answers an online widget. The question and the answer are JSON, in the
/// shapes of `src/widgets/online/core.ts`; text that isn't a known question
/// gets `null`.
#[tauri::command]
#[specta::specta]
pub async fn online(app: tauri::AppHandle, ask: String) -> String {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || dock::online(app).answer(&ask))
            .await
            .unwrap_or_else(|_| "null".into())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, ask);
        "null".into()
    }
}

#[cfg(windows)]
mod dock {
    use std::sync::OnceLock;
    use std::time::Duration;

    use kaleo_core::online::account::Clock;
    use kaleo_core::online::serve::{Host, Online, Parts, Service};
    use kaleo_core::online::windows::{CredentialManager, WindowsNet};
    use kaleo_core::win::apps::shell;
    use tauri::AppHandle;
    use tauri_specta::Event;
    use tracing::warn;

    use super::OnlineChanged;

    const USER_AGENT: &str = concat!(
        "KaleoDock/",
        env!("CARGO_PKG_VERSION"),
        " (+https://kaleodock.com; support@kaleodock.com)"
    );
    /// The app's public ID at GitHub, set when it is built. Not a secret:
    /// signing in with a code needs none. Without it, Connect says so.
    const GITHUB_CLIENT: Option<&str> = option_env!("KALEO_GITHUB_CLIENT_ID");

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static ONLINE: OnceLock<Online> = OnceLock::new();

    pub fn online(app: AppHandle) -> &'static Online {
        let _ = APP.set(app);
        ONLINE.get_or_init(|| {
            Online::new(&Parts {
                net: &WindowsNet,
                vault: &CredentialManager,
                clock: &Now,
                host: &Dock,
                user_agent: USER_AGENT,
                // CI passes an empty value when the owner hasn't set it.
                github_client: GITHUB_CLIENT.filter(|id| !id.is_empty()),
            })
        })
    }

    struct Now;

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
    }

    struct Dock;

    impl Host for Dock {
        fn open(&self, url: &str) {
            if let Err(err) = shell::open(url, None, false) {
                warn!(%err, "online: a page didn't open");
            }
        }

        fn changed(&self, service: Service) {
            let name = match service {
                Service::Github => "github",
            };
            if let Some(app) = APP.get() {
                let _ = OnlineChanged(name.into()).emit(app);
            }
        }

        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            let spawned = std::thread::Builder::new()
                .name("online".into())
                .spawn(work);
            if let Err(err) = spawned {
                warn!(%err, "online: no thread");
            }
        }
    }
}
