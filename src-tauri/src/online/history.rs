//! On this day: what happened on today's date. No account; what goes to
//! Wikipedia is `kaleo_core::online::history`.

use kaleo_core::online::history::Event;
use serde::Serialize;
use specta::Type;

/// The day's events, the shortest first.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDay {
    pub events: Vec<HistoryEvent>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEvent {
    /// Negative before the year 1.
    pub year: i32,
    pub text: String,
    /// The article it is about.
    pub link: String,
}

impl From<Vec<Event>> for HistoryDay {
    fn from(events: Vec<Event>) -> Self {
        Self {
            events: events
                .into_iter()
                .map(|Event { year, text, link }| HistoryEvent { year, text, link })
                .collect(),
        }
    }
}

online_reading!(HistoryReading, HistoryDay);

/// What happened on this day of any year; Wikipedia is asked once a day.
#[tauri::command]
#[specta::specta]
pub async fn history_day(month: u32, day: u32) -> HistoryReading {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            WIKIPEDIA
                .on(month, day)
                .map_or(HistoryReading::none(), |reading| {
                    HistoryReading::of(reading, Into::into)
                })
        })
        .await
        .unwrap_or(HistoryReading::none())
    }
    #[cfg(not(windows))]
    {
        let _ = (month, day);
        std::future::ready(HistoryReading::none()).await
    }
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub fn history_back_online() {
    #[cfg(windows)]
    WIKIPEDIA.back_online();
}

#[cfg(windows)]
static WIKIPEDIA: kaleo_core::online::history::Wikipedia =
    kaleo_core::online::history::Wikipedia::new(
        &kaleo_core::online::windows::WindowsNet,
        &super::parts::Now,
        super::parts::USER_AGENT,
    );
