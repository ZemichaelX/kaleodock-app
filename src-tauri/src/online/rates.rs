//! The European Central Bank's exchange rates: one reading for every
//! currency widget. No account; what goes to www.ecb.europa.eu is
//! `kaleo_core::online::rates`.

use kaleo_core::online::rates::{Currency, Rates};
use serde::Serialize;
use specta::Type;

/// The rates of the last 31 days.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyRates {
    /// "2026-12-21", oldest first: the ECB's working days.
    pub days: Vec<String>,
    /// Every currency but the euro.
    pub currencies: Vec<CurrencyRate>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyRate {
    /// "USD".
    pub code: String,
    /// How many of it a euro buys, for each of `days`.
    pub per_euro: Vec<Option<f64>>,
}

impl From<Rates> for CurrencyRates {
    fn from(rates: Rates) -> Self {
        Self {
            days: rates.days,
            currencies: rates
                .currencies
                .into_iter()
                .map(|Currency { code, per_euro }| CurrencyRate { code, per_euro })
                .collect(),
        }
    }
}

online_reading!(CurrencyReading, CurrencyRates);

/// The rates; the ECB is asked once a working day, when new ones are due.
#[tauri::command]
#[specta::specta]
pub async fn currency_rates() -> CurrencyReading {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| CurrencyReading::of(ECB.rates(), Into::into))
            .await
            .unwrap_or(CurrencyReading::none())
    }
    #[cfg(not(windows))]
    {
        std::future::ready(CurrencyReading::none()).await
    }
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub fn currency_back_online() {
    #[cfg(windows)]
    ECB.back_online();
}

#[cfg(windows)]
static ECB: kaleo_core::online::rates::Ecb = kaleo_core::online::rates::Ecb::new(
    &kaleo_core::online::windows::WindowsNet,
    &super::parts::Now,
    super::parts::USER_AGENT,
);

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kaleo_core::online::desk::Reading;
    use kaleo_core::online::poll::Health;
    use kaleo_core::online::rates::read;

    use super::*;

    /// The core's own test file as the command sends it, kept where the
    /// widgets' tests draw it. `KALEO_WRITE=1 cargo test` writes it.
    #[test]
    fn the_widgets_fixture_is_what_the_command_sends() -> std::io::Result<()> {
        let value = read(include_str!(
            "../../../crates/core/src/online/fixtures/ecb-90d.xml"
        ));
        assert!(value.is_some());
        let fresh = serde_json::to_value(CurrencyReading::of(
            Reading {
                value,
                // Friday 18 December 2026, 21:00 in New York.
                updated_ms: 1_797_645_600_000,
                health: Health::Good,
                next_ms: 1_797_866_100_000,
            },
            Into::into,
        ))?;
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/widgets/online/fixtures/rates.json");
        if std::env::var_os("KALEO_WRITE").is_some() {
            return std::fs::write(path, format!("{fresh}\n"));
        }
        let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        assert!(
            kept == fresh,
            "rates.json is out of date: KALEO_WRITE=1 cargo test -p kaleo-dock online"
        );
        Ok(())
    }
}
