//! On this day: what happened on today's date. No account; what goes to
//! Wikipedia is `kaleo_core::online::history`.

use kaleo_core::online::history::{Day, Event};
use serde::Serialize;
use specta::Type;

/// A day's events, the shortest first. Not always today's: until Wikipedia
/// is asked for the new day, and while it doesn't answer, the day before's.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDay {
    /// 1 to 12.
    pub month: u32,
    pub day: u32,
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

impl From<Day> for HistoryDay {
    fn from(Day { month, day, events }: Day) -> Self {
        Self {
            month,
            day,
            events: events
                .into_iter()
                .map(|Event { year, text, link }| HistoryEvent { year, text, link })
                .collect(),
        }
    }
}

online_reading!(HistoryReading, HistoryDay);

/// What happened on this day of any year, which began at `midnight`, in
/// milliseconds since 1970. Wikipedia is asked once a day, each PC at a
/// time of its own.
#[tauri::command]
#[specta::specta]
pub async fn history_day(month: u32, day: u32, midnight: f64) -> HistoryReading {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_possible_truncation, reason = "bounded here")]
        let midnight = midnight.clamp(0.0, 9e15) as i64;
        tauri::async_runtime::spawn_blocking(move || {
            WIKIPEDIA
                .on(month, day, midnight)
                .map_or(HistoryReading::none(), |reading| {
                    HistoryReading::of(reading, Into::into)
                })
        })
        .await
        .unwrap_or(HistoryReading::none())
    }
    #[cfg(not(windows))]
    {
        let _ = (month, day, midnight);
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
