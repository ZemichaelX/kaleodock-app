//! What the PC is online with, read on a thread of its own ([`Aside`]):
//! Windows' Wi-Fi service may be late at sign-in, come with an adapter
//! plugged in later, or be restarted (KD-219).

use kaleo_core::aside::{Answer, Aside, Work};
use kaleo_core::tray::{Wake, Wifi, network};
use kaleo_core::win::network::{self as networks, NetworkWatch};
use kaleo_core::win::service::ServiceWatch;
use kaleo_core::win::wifi::WifiWatch;
use tracing::info;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    /// Sets Wi-Fi up, anew if it was: at the start, and when Windows'
    /// service has started or stopped.
    Open,
    /// An adapter or the network list changed.
    Read,
}

pub(super) fn aside(
    changed: Wake,
    service: Wake,
    tell: impl Fn(Answer, Wifi) + Send + Sync + 'static,
) -> Aside<Ask> {
    Aside::new("network", move |work| run(&work, &changed, &service, &tell))
}

fn run(work: &Work<Ask>, changed: &Wake, service: &Wake, tell: &impl Fn(Answer, Wifi)) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _service = ServiceWatch::new("WlanSvc", service.clone())
        .inspect_err(|err| info!(%err, "Wi-Fi: its service isn't watched"));
    let _network = NetworkWatch::new(changed.clone());
    let mut wifi = None;
    while let Some((asks, turn)) = work.next() {
        if asks.contains(&Ask::Open) {
            // The old one first: it was the service's before.
            drop(wifi.take());
            wifi = WifiWatch::new(changed.clone());
        }
        let now = network(
            wifi.as_ref().and_then(WifiWatch::wifi),
            networks::wired(),
            networks::internet(),
        );
        tell(turn.answer(wifi.is_some()), now);
    }
}
