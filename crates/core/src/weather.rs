//! The Weather widget's data (Figma 62:897): cities to choose from, and
//! MET Norway's forecast (api.met.no, Locationforecast 2.0 "complete")
//! read into hours and six-hour blocks. Pure: the fetching is in the dock.

use serde::Deserialize;

/// Cities of 15,000 people or more, biggest first (from `GeoNames`, CC BY 4.0).
const CITIES: &str = include_str!("../data/cities.tsv");
const COUNTRIES: &str = include_str!("../data/countries.tsv");

/// A city to show the weather for.
#[derive(Debug, Clone, PartialEq)]
pub struct City {
    pub name: String,
    /// The country's name, to tell cities of the same name apart.
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// Folds text for search: lower case, and the commonest accented Latin
/// letters without their accents. The list's own folded names cover the
/// rest.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|ch| match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'ç' | 'č' | 'ć' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
            'ý' | 'ÿ' => 'y',
            'š' | 'ś' | 'ş' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ł' => 'l',
            'ř' => 'r',
            other => other,
        })
        .collect()
}

fn country(code: &str) -> String {
    COUNTRIES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| line.split_once('\t').filter(|(known, _)| *known == code))
        .map_or_else(|| code.to_owned(), |(_, name)| name.to_owned())
}

/// Up to `most` cities whose name starts with `query` (any case, accents
/// optional), biggest first; then those with a word that starts with it.
#[must_use]
pub fn search(query: &str, most: usize) -> Vec<City> {
    let wanted = fold(query.trim());
    if wanted.is_empty() || most == 0 {
        return Vec::new();
    }
    let mut starts = Vec::new();
    let mut words = Vec::new();
    for line in CITIES.lines().filter(|line| !line.starts_with('#')) {
        let mut fields = line.split('\t');
        let (Some(name), Some(folded), Some(code), Some(lat), Some(lon)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        let key = if folded.is_empty() {
            name.to_lowercase()
        } else {
            folded.to_owned()
        };
        let found = if key.starts_with(&wanted) {
            &mut starts
        } else if key
            .split([' ', '-'])
            .skip(1)
            .any(|word| word.starts_with(&wanted))
        {
            &mut words
        } else {
            continue;
        };
        if found.len() < most {
            found.push((name, code, lat, lon));
        }
        if starts.len() >= most {
            break;
        }
    }
    starts
        .into_iter()
        .chain(words)
        .take(most)
        .filter_map(|(name, code, lat, lon)| {
            Some(City {
                name: name.to_owned(),
                country: country(code),
                latitude: lat.parse().ok()?,
                longitude: lon.parse().ok()?,
            })
        })
        .collect()
}

/// One hour of the forecast.
#[derive(Debug, Clone, PartialEq)]
pub struct Hour {
    /// Start of the hour, ms since 1970.
    pub time_ms: i64,
    /// °C.
    pub temperature: f64,
    /// °C, from temperature, humidity and wind.
    pub feels: f64,
    /// MET's symbol code for the hour, like `partlycloudy_night`.
    pub symbol: String,
    pub rain_mm: f64,
    /// Chance of rain, 0 to 100, when MET gives one.
    pub chance: Option<f64>,
    /// m/s, the hour's mean.
    pub wind: Option<f64>,
    /// m/s. MET gives gusts for the Nordic countries, seldom elsewhere.
    pub gust: Option<f64>,
    /// Where the wind comes from: degrees clockwise from north.
    pub wind_from: Option<f64>,
    /// The UV index under a clear sky, for the first days ahead.
    pub uv: Option<f64>,
}

/// Six hours of the forecast, further out.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub time_ms: i64,
    pub min: f64,
    pub max: f64,
    pub symbol: String,
    pub chance: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Forecast {
    pub hours: Vec<Hour>,
    pub blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Met {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    timeseries: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    time: String,
    data: StepData,
}

#[derive(Deserialize)]
struct StepData {
    instant: Instant,
    next_1_hours: Option<Period>,
    next_6_hours: Option<Period>,
}

#[derive(Deserialize)]
struct Instant {
    details: InstantDetails,
}

#[derive(Deserialize)]
struct InstantDetails {
    air_temperature: Option<f64>,
    relative_humidity: Option<f64>,
    wind_speed: Option<f64>,
    wind_speed_of_gust: Option<f64>,
    wind_from_direction: Option<f64>,
    ultraviolet_index_clear_sky: Option<f64>,
}

#[derive(Deserialize)]
struct Period {
    summary: Option<Summary>,
    details: Option<PeriodDetails>,
}

#[derive(Deserialize)]
struct Summary {
    symbol_code: String,
}

#[derive(Deserialize, Default)]
struct PeriodDetails {
    air_temperature_max: Option<f64>,
    air_temperature_min: Option<f64>,
    precipitation_amount: Option<f64>,
    probability_of_precipitation: Option<f64>,
}

/// Reads MET's Locationforecast JSON: the hourly steps first, then the
/// six-hour steps after them.
///
/// # Errors
/// When the JSON isn't MET's.
pub fn parse(json: &str) -> Result<Forecast, serde_json::Error> {
    let met: Met = serde_json::from_str(json)?;
    let mut forecast = Forecast::default();
    for step in met.properties.timeseries {
        let Some(time_ms) = http_or_iso_ms(&step.time) else {
            continue;
        };
        let instant = &step.data.instant.details;
        let Some(temperature) = instant.air_temperature else {
            continue;
        };
        if let Some(hour) = step.data.next_1_hours {
            let Some(symbol) = hour.summary.map(|summary| summary.symbol_code) else {
                continue;
            };
            let details = hour.details.unwrap_or_default();
            forecast.hours.push(Hour {
                time_ms,
                temperature,
                feels: feels(temperature, instant.relative_humidity, instant.wind_speed),
                symbol,
                rain_mm: details.precipitation_amount.unwrap_or(0.0),
                chance: details.probability_of_precipitation,
                wind: instant.wind_speed,
                gust: instant.wind_speed_of_gust,
                wind_from: instant.wind_from_direction,
                uv: instant.ultraviolet_index_clear_sky,
            });
        } else if let Some(block) = step.data.next_6_hours {
            let Some(symbol) = block.summary.map(|summary| summary.symbol_code) else {
                continue;
            };
            let details = block.details.unwrap_or_default();
            forecast.blocks.push(Block {
                time_ms,
                min: details.air_temperature_min.unwrap_or(temperature),
                max: details.air_temperature_max.unwrap_or(temperature),
                symbol,
                chance: details.probability_of_precipitation,
            });
        }
    }
    Ok(forecast)
}

/// Feels-like temperature, °C: the Australian apparent temperature
/// (Steadman), from the air, the humidity (%) and the wind (m/s).
#[must_use]
pub fn feels(temperature: f64, humidity: Option<f64>, wind: Option<f64>) -> f64 {
    let humidity = humidity.unwrap_or(50.0);
    let wind = wind.unwrap_or(0.0);
    let vapour = humidity / 100.0 * 6.105 * (17.27 * temperature / (237.7 + temperature)).exp();
    temperature + 0.33 * vapour - 0.70 * wind - 4.00
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Days from 1970-01-01 to a date (proleptic Gregorian).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_cycle - 719_468
}

pub(crate) fn to_ms(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    ((days_from_civil(year, month, day) * 24 + hour) * 60 + minute) * 60_000 + second * 1000
}

/// ms since 1970 from MET's "2026-12-21T23:00:00Z" or an HTTP date like
/// "Mon, 21 Dec 2026 23:00:00 GMT".
#[must_use]
pub fn http_or_iso_ms(text: &str) -> Option<i64> {
    let text = text.trim();
    let number = |part: &str| part.parse::<i64>().ok();
    if let Some(iso) = text.strip_suffix('Z') {
        let (date, time) = iso.split_once('T')?;
        let mut date = date.split('-');
        let mut time = time.split(':');
        return Some(to_ms(
            number(date.next()?)?,
            number(date.next()?)?,
            number(date.next()?)?,
            number(time.next()?)?,
            number(time.next()?)?,
            number(time.next()?.split('.').next()?)?,
        ));
    }
    let mut parts = text.split_whitespace().skip(1);
    let day = number(parts.next()?)?;
    let month = MONTHS
        .iter()
        .position(|name| Some(*name) == parts.clone().next())?;
    parts.next();
    let year = number(parts.next()?)?;
    let mut time = parts.next()?.split(':');
    Some(to_ms(
        year,
        i64::try_from(month).ok()? + 1,
        day,
        number(time.next()?)?,
        number(time.next()?)?,
        number(time.next()?)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cities_by_the_start_of_their_name_biggest_first() {
        let found = search("nairo", 4);
        assert_eq!(
            found
                .first()
                .map(|city| (city.name.as_str(), city.country.as_str())),
            Some(("Nairobi", "Kenya"))
        );
        let york = search("new york", 3);
        assert_eq!(
            york.first().map(|city| city.name.as_str()),
            Some("New York City")
        );
        assert_eq!(search("  ", 4), Vec::new());
        assert_eq!(search("zzqx", 4), Vec::new());
    }

    #[test]
    fn finds_cities_without_their_accents() {
        assert_eq!(
            search("zurich", 1).first().map(|city| city.name.as_str()),
            Some("Zürich")
        );
        assert_eq!(
            search("São", 1).first().map(|city| city.name.as_str()),
            Some("São Paulo")
        );
        assert!(
            search("paulo", 4)
                .iter()
                .any(|city| city.name == "São Paulo")
        );
    }

    #[test]
    fn reads_dates() {
        assert_eq!(http_or_iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            http_or_iso_ms("2026-12-21T23:00:00Z"),
            Some(1_797_894_000_000)
        );
        assert_eq!(
            http_or_iso_ms("Mon, 21 Dec 2026 23:00:00 GMT"),
            Some(1_797_894_000_000)
        );
        assert_eq!(http_or_iso_ms("soon"), None);
    }

    #[test]
    fn feels_colder_in_wind_and_warmer_when_humid() {
        let still = feels(20.0, Some(50.0), Some(0.0));
        assert!(feels(20.0, Some(50.0), Some(8.0)) < still);
        assert!(feels(20.0, Some(90.0), Some(0.0)) > still);
        assert!((still - 19.85).abs() < 0.05, "{still}");
    }

    #[test]
    fn reads_met_hours_then_blocks() {
        let json = r#"{"type":"Feature","properties":{"meta":{},"timeseries":[
          {"time":"2026-12-21T22:00:00Z","data":{"instant":{"details":{"air_temperature":17.8,"relative_humidity":70.0,"wind_speed":2.0,"wind_from_direction":315.0,"ultraviolet_index_clear_sky":0.3}},
            "next_1_hours":{"summary":{"symbol_code":"partlycloudy_night"},"details":{"precipitation_amount":0.0,"probability_of_precipitation":3.0}},
            "next_6_hours":{"summary":{"symbol_code":"lightrain"},"details":{}}}},
          {"time":"2026-12-24T00:00:00Z","data":{"instant":{"details":{"air_temperature":11.0}},
            "next_6_hours":{"summary":{"symbol_code":"cloudy"},"details":{"air_temperature_max":14.0,"air_temperature_min":10.5,"probability_of_precipitation":40.0}}}},
          {"time":"2026-12-30T00:00:00Z","data":{"instant":{"details":{"air_temperature":9.0}}}}
        ]}}"#;
        let forecast = parse(json).unwrap_or_default();
        assert_eq!(forecast.hours.len(), 1);
        assert_eq!(
            forecast.hours.first().map(|hour| hour.symbol.as_str()),
            Some("partlycloudy_night")
        );
        assert_eq!(
            forecast.hours.first().and_then(|hour| hour.chance),
            Some(3.0)
        );
        let hour = forecast.hours.first();
        assert_eq!(hour.and_then(|hour| hour.wind), Some(2.0));
        assert_eq!(hour.and_then(|hour| hour.wind_from), Some(315.0));
        assert_eq!(hour.and_then(|hour| hour.uv), Some(0.3));
        assert_eq!(
            hour.and_then(|hour| hour.gust),
            None,
            "not outside the Nordics"
        );
        assert_eq!(
            forecast.blocks,
            vec![Block {
                time_ms: 1_798_070_400_000,
                min: 10.5,
                max: 14.0,
                symbol: "cloudy".into(),
                chance: Some(40.0)
            }]
        );
        assert!(parse("{}").is_err());
    }
}
