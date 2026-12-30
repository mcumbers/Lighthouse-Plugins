//! Open-Meteo's answers, turned into the values the cards show.

use anyhow::Context;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

/// How many days and hours the forecast has: as many as the widest card shows.
const AHEAD: usize = 8;

/// A choice from the settings, as Open-Meteo spells it.
fn choice<'a>(settings: &Json, key: &str, allowed: &[&'a str]) -> &'a str {
    let chosen = settings[key].as_str().unwrap_or("");
    allowed.iter().find(|a| **a == chosen).unwrap_or(&allowed[0])
}

#[derive(Debug, Clone, PartialEq)]
pub struct Units {
    temperature: &'static str,
    wind: &'static str,
    twelve_hour: bool,
}

impl Units {
    pub fn from_settings(s: &Json) -> Self {
        Units {
            temperature: choice(s, "temperature", &["celsius", "fahrenheit"]),
            wind: choice(s, "wind", &["kmh", "mph", "ms", "kn"]),
            twelve_hour: choice(s, "clock", &["24h", "12h"]) == "12h",
        }
    }

    fn wind_name(&self) -> &'static str {
        match self.wind {
            "kmh" => "km/h",
            "ms" => "m/s",
            other => other,
        }
    }
}

// ---------- finding the place ----------

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
    admin1: Option<String>,
    country: Option<String>,
}

impl Place {
    /// With its region and country, so it's clear which one was found.
    pub fn full_name(&self) -> String {
        let mut parts = vec![self.name.as_str()];
        for part in [&self.admin1, &self.country].into_iter().flatten() {
            if !part.is_empty() && !parts.contains(&part.as_str()) {
                parts.push(part);
            }
        }
        parts.join(", ")
    }
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    results: Vec<Place>,
}

pub async fn find(client: &reqwest::Client, name: &str) -> anyhow::Result<Option<Place>> {
    let found: Found = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", name), ("count", "1"), ("language", "en"), ("format", "json")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("looking up the place")?;
    Ok(found.results.into_iter().next())
}

// ---------- its weather ----------

#[derive(Deserialize)]
struct Forecast {
    current: Current,
    hourly: Hourly,
    daily: Daily,
}

#[derive(Deserialize)]
struct Current {
    temperature_2m: f64,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<f64>,
    wind_speed_10m: Option<f64>,
    weather_code: u8,
    is_day: u8,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<u8>>,
    is_day: Vec<Option<u8>>,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    weather_code: Vec<Option<u8>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_probability_max: Vec<Option<f64>>,
}

pub async fn fetch(client: &reqwest::Client, place: &Place, units: &Units) -> anyhow::Result<Map<String, Json>> {
    let ahead = AHEAD.to_string();
    let forecast: Forecast = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[("latitude", place.latitude), ("longitude", place.longitude)])
        .query(&[
            ("current", "temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day"),
            ("hourly", "temperature_2m,weather_code,is_day"),
            ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"),
            ("timezone", "auto"),
            ("forecast_days", &ahead),
            ("forecast_hours", &ahead),
            ("temperature_unit", units.temperature),
            ("wind_speed_unit", units.wind),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("reading the forecast")?;
    Ok(values(&forecast, place, units))
}

/// Every value the plugin publishes, with nothing in it.
pub fn blank() -> Map<String, Json> {
    let keys = ["temp", "feels", "high", "low", "rain", "humidity", "wind", "conditions", "place", "icon", "days", "hours"];
    let mut values: Map<String, Json> = keys.iter().map(|k| (k.to_string(), Json::Null)).collect();
    values.insert("ready".into(), json!(false));
    values
}

fn values(f: &Forecast, place: &Place, units: &Units) -> Map<String, Json> {
    let now = &f.current;
    let day = &f.daily;
    let days: Vec<Json> = (0..day.time.len().min(AHEAD))
        .map(|i| {
            json!({
                "name": if i == 0 { "Today" } else { weekday(&day.time[i]) },
                "icon": at(&day.weather_code, i).map(|c| describe(c, true).0),
                "main": whole(at(&day.temperature_2m_max, i)),
                "low": whole(at(&day.temperature_2m_min, i)),
            })
        })
        .collect();
    let hour = &f.hourly;
    let (icon, conditions) = describe(now.weather_code, now.is_day != 0);
    let mut hours: Vec<Json> = (0..hour.time.len().min(AHEAD))
        .map(|i| {
            json!({
                "name": clock(&hour.time[i], units.twelve_hour),
                "icon": at(&hour.weather_code, i).map(|c| describe(c, at(&hour.is_day, i) != Some(0)).0),
                "main": whole(at(&hour.temperature_2m, i)),
                "low": null,
            })
        })
        .collect();
    // This hour's is an average, which could disagree with the weather now.
    if let Some(first) = hours.first_mut() {
        *first = json!({ "name": "Now", "icon": icon, "main": whole(Some(now.temperature_2m)), "low": null });
    }
    let Json::Object(values) = json!({
        "temp": whole(Some(now.temperature_2m)),
        "feels": whole(now.apparent_temperature),
        "high": whole(at(&day.temperature_2m_max, 0)),
        "low": whole(at(&day.temperature_2m_min, 0)),
        "rain": whole(at(&day.precipitation_probability_max, 0)),
        "humidity": whole(now.relative_humidity_2m),
        "wind": whole(now.wind_speed_10m).map(|w| format!("{w} {}", units.wind_name())),
        "conditions": conditions,
        "place": place.name,
        "icon": icon,
        "ready": true,
        "message": "",
        "days": days,
        "hours": hours,
    }) else {
        unreachable!("an object")
    };
    values
}

fn at<T: Copy>(list: &[Option<T>], i: usize) -> Option<T> {
    list.get(i).copied().flatten()
}

/// Rounded, as an integer so there's no "-0".
fn whole(n: Option<f64>) -> Option<i64> {
    n.map(|n| n.round() as i64)
}

/// The picture (in `assets/icons`) and words for a WMO weather code.
fn describe(code: u8, day: bool) -> (&'static str, &'static str) {
    let by_day = |sun, moon| if day { sun } else { moon };
    match code {
        0 => (by_day("sun", "moon"), by_day("Sunny", "Clear")),
        1 => (by_day("sun", "moon"), by_day("Mostly sunny", "Mostly clear")),
        2 => (by_day("sun-cloud", "moon-cloud"), "Partly cloudy"),
        3 => ("cloud", "Cloudy"),
        45 | 48 => ("fog", "Fog"),
        51 | 53 | 55 => ("drizzle", "Drizzle"),
        56 | 57 | 66 | 67 => ("sleet", "Freezing rain"),
        61 => ("rain", "Light rain"),
        63 => ("rain", "Rain"),
        65 => ("rain", "Heavy rain"),
        71 => ("snow", "Light snow"),
        73 | 77 => ("snow", "Snow"),
        75 => ("snow", "Heavy snow"),
        80 | 81 => ("rain", "Showers"),
        82 => ("rain", "Heavy showers"),
        85 | 86 => ("snow", "Snow showers"),
        95 => ("storm", "Thunderstorm"),
        96 | 99 => ("storm", "Storm with hail"),
        _ => ("cloud", "Unknown"),
    }
}

/// The day of the week of a date like `2026-12-30`.
fn weekday(date: &str) -> &'static str {
    let mut n = date.split('-').map(|p| p.parse::<usize>().unwrap_or(1));
    let (y, m, d) = (n.next().unwrap_or(1), n.next().unwrap_or(1).clamp(1, 12), n.next().unwrap_or(1));
    // Sakamoto's method.
    let y = if m < 3 { y.saturating_sub(1) } else { y };
    let day = (y + y / 4 - y / 100 + y / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m - 1] + d) % 7;
    ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][day]
}

/// The time in `2026-12-30T15:00`, as `15:00` or `3 PM`.
fn clock(time: &str, twelve_hour: bool) -> String {
    let time = time.split_once('T').map_or(time, |(_, t)| t);
    let hour = time.get(..2).and_then(|h| h.parse::<u8>().ok());
    match hour {
        Some(h) if twelve_hour => format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }),
        _ => time.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real answer, shortened.
    const ANSWER: &str = r#"{
        "latitude": 48.85, "longitude": 2.35, "timezone": "Europe/Paris",
        "current": { "time": "2026-12-30T03:15", "temperature_2m": -0.4, "apparent_temperature": -3.6,
            "relative_humidity_2m": 85, "is_day": 0, "weather_code": 2, "wind_speed_10m": 14.5 },
        "hourly": { "time": ["2026-12-30T03:00", "2026-12-30T04:00", "2026-12-30T12:00"],
            "temperature_2m": [10.3, 10.2, null], "weather_code": [61, 0, 0], "is_day": [0, 0, 1] },
        "daily": { "time": ["2026-12-30", "2026-12-31"], "weather_code": [80, 0],
            "temperature_2m_max": [10.3, 8.5], "temperature_2m_min": [8.5, 5.4], "precipitation_probability_max": [100, null] } }"#;

    fn place() -> Place {
        Place { name: "Paris".into(), latitude: 48.85, longitude: 2.35, admin1: Some("Paris".into()), country: Some("France".into()) }
    }

    #[test]
    fn turns_an_answer_into_values() {
        let units = Units::from_settings(&json!({ "wind": "ms", "clock": "12h" }));
        let v = values(&serde_json::from_str(ANSWER).unwrap(), &place(), &units);
        assert_eq!((&v["temp"], &v["feels"], &v["high"], &v["rain"]), (&json!(0), &json!(-4), &json!(10), &json!(100)));
        assert_eq!((&v["icon"], &v["conditions"], &v["wind"]), (&json!("moon-cloud"), &json!("Partly cloudy"), &json!("15 m/s")));
        assert_eq!(v["days"][1], json!({ "name": "Thu", "icon": "sun", "main": 9, "low": 5 }));
        assert_eq!(v["hours"][0], json!({ "name": "Now", "icon": "moon-cloud", "main": 0, "low": null }), "the same as the weather now");
        assert_eq!(v["hours"][1], json!({ "name": "4 AM", "icon": "moon", "main": 10, "low": null }));
        assert_eq!((&v["hours"][2]["name"], &v["hours"][2]["main"]), (&json!("12 PM"), &Json::Null));
        // Everything is cleared when there's no weather, and everything is declared.
        let manifest: Json = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let declared: Vec<&str> = manifest["data"].as_array().unwrap().iter().map(|d| d["key"].as_str().unwrap()).collect();
        for key in v.keys() {
            assert!(blank().contains_key(key) || key == "message", "{key}");
            assert!(declared.contains(&key.as_str()), "{key}");
        }
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn every_icon_exists() {
        for code in 0..=255 {
            for day in [true, false] {
                let icon = describe(code, day).0;
                let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/icons/{icon}.svg"));
                assert!(file.is_file(), "{icon}");
            }
        }
    }

    #[test]
    fn small_things() {
        assert_eq!(place().full_name(), "Paris, France");
        assert_eq!((weekday("2026-12-30"), weekday("2024-02-29"), weekday("2027-01-01")), ("Wed", "Thu", "Fri"));
        assert_eq!((clock("2026-12-30T00:00", true), clock("2026-12-30T15:00", false)), ("12 AM".into(), "15:00".into()));
        let units = Units::from_settings(&json!({ "temperature": "kelvin" }));
        assert_eq!((units.temperature, units.wind, units.twelve_hour), ("celsius", "kmh", false));
        assert!(serde_json::from_str::<Found>(r#"{ "generationtime_ms": 0.1 }"#).unwrap().results.is_empty());
    }
}
