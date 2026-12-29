//! What the PC is online with, read on a thread of its own ([`Aside`]):
//! Windows' Wi-Fi service may be late at sign-in, come with an adapter
//! plugged in later, or be restarted (KD-219).

use kaleo_core::aside::{Answer, Aside, Work};
use kaleo_core::tray::{Wake, Wifi, network};
use kaleo_core::win::network::{self as networks, NetworkWatch};
use kaleo_core::win::service::{ServiceWatch, worth_waiting_for};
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
    let service = ServiceWatch::new("WlanSvc", service.clone())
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
        tell(
            turn.answer(wifi.is_some() || worth_waiting_for(&service)),
            now,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::*;

    /// A PC without Wi-Fi asked for it seven times in its first two minutes.
    #[test]
    fn a_stopped_service_isnt_tried_again() {
        let service = ServiceWatch::new("WlanSvc", Arc::new(|| {}));
        if !worth_waiting_for(&service) {
            // Straight to stderr: a test's own output isn't shown when it passes.
            let _ = writeln!(
                std::io::stderr(),
                "NOT JUDGED a_stopped_service_isnt_tried_again: Wi-Fi's service runs here"
            );
            return;
        }
        let (tell, news) = channel();
        let tell = Mutex::new(tell);
        let mut wifi = aside(Arc::new(|| {}), Arc::new(|| {}), move |answer, _| {
            if let Ok(tell) = tell.lock() {
                let _ = tell.send(answer);
            }
        });
        let now = Instant::now();
        wifi.begin([Ask::Open], now);
        let answer = news.recv_timeout(Duration::from_secs(30));
        assert!(answer.is_ok_and(|answer| wifi.heard(answer, now)));
        assert_eq!(wifi.next(), None, "it is tried again");
    }
}
