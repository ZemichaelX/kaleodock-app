//! What Windows gives every online service: its HTTP stack, Credential
//! Manager, the clock, the browser and a thread.

use std::time::Duration;

use kaleo_core::online::account::Clock;
use kaleo_core::win::apps::shell;
use tracing::warn;

pub const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);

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
}

pub fn open(url: &str) {
    if let Err(err) = shell::open(url, None, false) {
        warn!(%err, "online: a page didn't open");
    }
}

pub fn spawn(work: Box<dyn FnOnce() + Send>) {
    let spawned = std::thread::Builder::new()
        .name("online".into())
        .spawn(work);
    if let Err(err) = spawned {
        warn!(%err, "online: no thread");
    }
}
