//! Weather: the forecast for the cities the weather widgets show. No
//! account; what goes to MET Norway is `kaleo_core::online::met`.

use serde::Serialize;
use specta::Type;

/// One hour of MET Norway's forecast. Temperatures in °C.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WeatherHour {
    /// Start of the hour, ms since 1970.
    pub time_ms: f64,
    pub temperature: f64,
    /// When MET gives the wind and the humidity it takes.
    pub feels: Option<f64>,
    /// MET's symbol code, like `partlycloudy_night`.
    pub symbol: String,
    /// How much falls in the hour, when MET says.
    pub rain_mm: Option<f64>,
    /// Chance of rain, 0 to 100, when MET gives one.
    pub chance: Option<f64>,
    /// m/s, the hour's mean.
    pub wind: Option<f64>,
    /// m/s. MET seldom gives gusts outside the Nordic countries.
    pub gust: Option<f64>,
    /// Where the wind comes from: degrees clockwise from north.
    pub wind_from: Option<f64>,
    /// The UV index under a clear sky.
    pub uv: Option<f64>,
}

/// Six hours of the forecast, further out.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WeatherBlock {
    pub time_ms: f64,
    pub min: f64,
    pub max: f64,
    pub symbol: String,
    pub chance: Option<f64>,
}

/// A place's forecast, and how to show it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WeatherView {
    /// The user's region measures in US units.
    pub fahrenheit: bool,
    pub hours: Vec<WeatherHour>,
    pub blocks: Vec<WeatherBlock>,
    /// Wind in miles an hour (the US and the UK), or else in km/h.
    pub mph: bool,
}

#[cfg(windows)]
impl WeatherView {
    fn of(forecast: &kaleo_core::weather::Forecast) -> Self {
        use super::ms;
        let fahrenheit = kaleo_core::win::desktop_layer::fahrenheit();
        Self {
            fahrenheit,
            mph: fahrenheit || kaleo_core::win::clock::format().locale.ends_with("-GB"),
            hours: forecast
                .hours
                .iter()
                .map(|hour| WeatherHour {
                    time_ms: ms(hour.time_ms),
                    temperature: hour.temperature,
                    feels: hour.feels,
                    symbol: hour.symbol.clone(),
                    rain_mm: hour.rain_mm,
                    chance: hour.chance,
                    wind: hour.wind,
                    gust: hour.gust,
                    wind_from: hour.wind_from,
                    uv: hour.uv,
                })
                .collect(),
            blocks: forecast
                .blocks
                .iter()
                .map(|block| WeatherBlock {
                    time_ms: ms(block.time_ms),
                    min: block.min,
                    max: block.max,
                    symbol: block.symbol.clone(),
                    chance: block.chance,
                })
                .collect(),
        }
    }
}

online_reading!(WeatherReading, WeatherView);

/// The forecast for a place, from MET Norway. Goes online only for a
/// weather widget, and no more often than MET's answers allow.
#[tauri::command]
#[specta::specta]
pub async fn read_weather(latitude: f64, longitude: f64) -> WeatherReading {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            WeatherReading::of(MET.forecast(latitude, longitude), |forecast| {
                WeatherView::of(&forecast)
            })
        })
        .await
        .unwrap_or(WeatherReading::none())
    }
    #[cfg(not(windows))]
    {
        let _ = (latitude, longitude);
        std::future::ready(WeatherReading::none()).await
    }
}

/// Windows is back on the network: the next question is asked at once.
#[tauri::command]
#[specta::specta]
pub fn weather_back_online() {
    #[cfg(windows)]
    MET.back_online();
}

#[cfg(windows)]
static MET: kaleo_core::online::met::Met = kaleo_core::online::met::Met::new(
    &kaleo_core::online::windows::WindowsNet,
    &super::parts::Now,
    super::parts::USER_AGENT,
);
