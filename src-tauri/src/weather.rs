//! Current weather and the next hours, from Open-Meteo (no API key). The location is a city name
//! or a literal `lat,lon`; a city is geocoded once per refresh and the same coordinates are used
//! for the weather and the air-quality request. Every request goes through `curl` with a hard
//! timeout, off the sampler thread, and a failed refresh keeps the last good reading instead of
//! blanking the bar.
//!
//! Parsers here are pure functions over trimmed real reply text, so they are tested without the
//! network.

use crate::tools;
use serde::Serialize;
use serde_json::Value;

const GEOCODE: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
/// Air quality (US AQI, PM2.5, PM10) for the same location; a separate request, only when on.
const AIR: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
/// Hours kept for the popover's "next hours" list.
const HOURS: usize = 12;

/// One hour of the forecast.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Hour {
    /// Local ISO time `2026-12-17T20:00`.
    pub time: String,
    /// Temperature in °C; the display unit is applied when it is shown.
    pub temp_c: f64,
    pub code: u8,
    /// A short condition word for the bar/popover.
    pub condition: String,
}

/// A successful reading. `fetched` is the Unix time the reply was parsed, so the caller can show
/// how old a stale reading is.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Reading {
    /// Resolved place, `Berlin, DE` or the literal `lat,lon` when the setting is coordinates.
    pub place: String,
    pub time: String,
    pub temp_c: f64,
    pub apparent_c: f64,
    pub code: u8,
    pub condition: String,
    pub precip_mm: f64,
    /// Today's high and low from the hourly temperatures.
    pub high_c: f64,
    pub low_c: f64,
    pub hourly: Vec<Hour>,
    pub fetched: u64,
}

impl Reading {
    pub fn age_secs(&self, now: u64) -> u64 {
        now.saturating_sub(self.fetched)
    }
}

/// Air quality for the same configured location, from Open-Meteo's air-quality API.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AirQuality {
    /// US AQI, the index the EPA bands below describe.
    pub aqi: u16,
    /// Fine particulate matter, µg/m³.
    pub pm2_5: f64,
    pub pm10: f64,
    /// The EPA band word for `aqi`.
    pub band: &'static str,
    pub time: String,
    pub fetched: u64,
}

impl AirQuality {
    pub fn age_secs(&self, now: u64) -> u64 {
        now.saturating_sub(self.fetched)
    }
}

/// The US EPA AQI band word. The cutoffs are the EPA table (0-50, 51-100, 101-150, 151-200,
/// 201-300, 301+); they are the one place these numbers appear.
pub fn aqi_band(aqi: u16) -> &'static str {
    match aqi {
        0..=50 => "Good",
        51..=100 => "Moderate",
        101..=150 => "Unhealthy for Sensitive Groups",
        151..=200 => "Unhealthy",
        201..=300 => "Very Unhealthy",
        _ => "Hazardous",
    }
}

/// Resolved coordinates for the configured location, shared by weather and air quality.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub lat: f64,
    pub lon: f64,
    pub place: String,
}

/// A short condition word for a WMO weather code.
pub fn condition(code: u8) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snow",
        77 => "Snow grains",
        80..=82 => "Showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm, hail",
        _ => "—",
    }
}

/// Celsius as the configured unit.
pub fn convert(celsius: f64, unit: &str) -> f64 {
    if unit == "F" {
        celsius * 9.0 / 5.0 + 32.0
    } else {
        celsius
    }
}

/// `°C` or `°F`.
pub fn degree(unit: &str) -> &'static str {
    if unit == "F" {
        "°F"
    } else {
        "°C"
    }
}

/// `lat,lon` when the setting is a coordinate pair, else `None` (a city name).
pub fn parse_coords(s: &str) -> Option<(f64, f64)> {
    let (lat, lon) = s.trim().split_once(',')?;
    let lat: f64 = lat.trim().parse().ok()?;
    let lon: f64 = lon.trim().parse().ok()?;
    (lat.is_finite() && lon.is_finite() && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// A settable location: a valid `lat,lon`, or a non-empty city name (letters, spaces, commas,
/// dots and dashes). Rejecting control characters here keeps them out of the command line.
pub fn valid_location(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 64 || s.chars().any(char::is_control) {
        return false;
    }
    parse_coords(s).is_some() || s.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '.' | '-' | '\'' | '’'))
}

/// US states by postal code: the usual way to name an American city is `Austin, TX`.
const US_STATES: &str = "AL Alabama|AK Alaska|AZ Arizona|AR Arkansas|CA California|CO Colorado|CT Connecticut|DE Delaware|DC District of Columbia|FL Florida|GA Georgia|HI Hawaii|ID Idaho|IL Illinois|IN Indiana|IA Iowa|KS Kansas|KY Kentucky|LA Louisiana|ME Maine|MD Maryland|MA Massachusetts|MI Michigan|MN Minnesota|MS Mississippi|MO Missouri|MT Montana|NE Nebraska|NV Nevada|NH New Hampshire|NJ New Jersey|NM New Mexico|NY New York|NC North Carolina|ND North Dakota|OH Ohio|OK Oklahoma|OR Oregon|PA Pennsylvania|RI Rhode Island|SC South Carolina|SD South Dakota|TN Tennessee|TX Texas|UT Utah|VT Vermont|VA Virginia|WA Washington|WV West Virginia|WI Wisconsin|WY Wyoming";

/// Whether a geocoding result lies in `area`: its country (name or code) or its region, any case.
fn lies_in(result: &Value, area: &str) -> bool {
    let is = |key: &str, want: &str| result.get(key).and_then(Value::as_str).is_some_and(|v| v.eq_ignore_ascii_case(want));
    let state = US_STATES.split('|').filter_map(|s| s.split_once(' ')).find(|(code, _)| code.eq_ignore_ascii_case(area));
    ["country_code", "country", "admin1", "admin2"].iter().any(|k| is(k, area))
        || state.is_some_and(|(_, name)| is("country_code", "US") && is("admin1", name))
}

/// `(lat, lon, "City, CC")` from a geocoding reply: the first result that lies in every one of `areas`.
pub fn parse_geocode(text: &str, areas: &[&str]) -> Option<(f64, f64, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let first = v.get("results")?.as_array()?.iter().find(|r| areas.iter().all(|a| lies_in(r, a)))?;
    let lat = first.get("latitude")?.as_f64()?;
    let lon = first.get("longitude")?.as_f64()?;
    let name = first.get("name")?.as_str()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let place = match first.get("country_code").and_then(Value::as_str) {
        Some(cc) if !cc.is_empty() => format!("{name}, {cc}"),
        _ => name,
    };
    Some((lat, lon, place))
}

/// Parse a `forecast` reply. `place` is what the setting resolved to; `now` is Unix seconds.
pub fn parse_forecast(text: &str, place: &str, now: u64) -> Option<Reading> {
    let v: Value = serde_json::from_str(text).ok()?;
    let cur = v.get("current")?;
    let temp_c = cur.get("temperature_2m")?.as_f64()?;
    let code = cur.get("weather_code")?.as_u64()? as u8;
    let apparent_c = cur.get("apparent_temperature").and_then(Value::as_f64).unwrap_or(temp_c);
    let precip_mm = cur.get("precipitation").and_then(Value::as_f64).unwrap_or(0.0);
    let time = cur.get("time").and_then(Value::as_str).unwrap_or_default().to_string();

    let hours = v.get("hourly");
    let times = hours.and_then(|h| h.get("time")).and_then(Value::as_array).cloned().unwrap_or_default();
    let temps = hours.and_then(|h| h.get("temperature_2m")).and_then(Value::as_array).cloned().unwrap_or_default();
    let codes = hours.and_then(|h| h.get("weather_code")).and_then(Value::as_array).cloned().unwrap_or_default();

    let all: Vec<Hour> = times
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let temp_c = temps.get(i)?.as_f64()?;
            let code = codes.get(i)?.as_u64()? as u8;
            Some(Hour { time: t.as_str()?.to_string(), temp_c, code, condition: condition(code).into() })
        })
        .collect();
    // The reply also holds tomorrow's hours (for the list below): high and low are today's. Without
    // an hourly list there is no day range to report; the current temperature is the only one known,
    // so both fall back to it rather than to a made-up number.
    let day = time.get(..10).unwrap_or("");
    let today = || all.iter().filter(|h| h.time.starts_with(day)).map(|h| h.temp_c);
    let (high_c, low_c) = (today().fold(temp_c, f64::max), today().fold(temp_c, f64::min));

    // "Next hours": the current hour on, up to twelve, by local time string comparison (both are
    // the same `YYYY-MM-DDTHH:MM` shape, so lexicographic order is chronological).
    let from = time.get(..13).unwrap_or("");
    let hourly = all.iter().filter(|h| h.time.as_str() >= from).take(HOURS).cloned().collect();

    Some(Reading {
        place: place.to_string(),
        time,
        temp_c,
        apparent_c,
        code,
        condition: condition(code).into(),
        precip_mm,
        high_c,
        low_c,
        hourly,
        fetched: now,
    })
}

fn curl(url: &str, secs: u64) -> Option<String> {
    let m = secs.to_string();
    tools::run_timeout(tools::CURL, &["-q", "-fsS", "-m", &m, "-H", "User-Agent: TopFrame", url], secs + 1).filter(|b| !b.trim().is_empty())
}

/// Resolve the configured location (a city name or `lat,lon`) to coordinates. No coordinates and
/// no place name means no request is made at all beyond the one geocode lookup.
pub fn resolve(location: &str) -> Result<Spot, String> {
    let location = location.trim();
    if location.is_empty() {
        return Err("no location".into());
    }
    match parse_coords(location) {
        Some((lat, lon)) => Ok(Spot { lat, lon, place: format!("{lat:.2},{lon:.2}") }),
        None => {
            let ask = |name: &str, count: u8| {
                curl(&format!("{GEOCODE}?name={}&count={count}&language=en&format=json", urlencode(name)), 5)
                    .ok_or("weather: could not reach the geocoding service")
            };
            let mut found = parse_geocode(&ask(location, 1)?, &[]);
            // The service only knows place names, so `Berlin, DE` or `Austin, TX` finds nothing: look the
            // name up alone and pick the match that lies in the rest.
            if let (None, Some((name, rest))) = (&found, location.split_once(',')) {
                let areas: Vec<&str> = rest.split(',').map(str::trim).filter(|a| !a.is_empty()).collect();
                if !name.trim().is_empty() {
                    found = parse_geocode(&ask(name.trim(), 20)?, &areas);
                }
            }
            let (lat, lon, place) = found.ok_or_else(|| format!("weather: no place named \u{201c}{location}\u{201d}"))?;
            Ok(Spot { lat, lon, place })
        }
    }
}

/// The forecast for a resolved spot. Two days, or the next twelve hours would end at midnight.
pub fn forecast(spot: &Spot, now: u64) -> Result<Reading, String> {
    let url = format!(
        "{FORECAST}?latitude={:.4}&longitude={:.4}&current=temperature_2m,weather_code,apparent_temperature,precipitation&hourly=temperature_2m,weather_code&timezone=auto&forecast_days=2",
        spot.lat, spot.lon
    );
    let body = curl(&url, 5).ok_or("weather: could not reach the forecast service")?;
    parse_forecast(&body, &spot.place, now).ok_or_else(|| "weather: the reply was not understandable".into())
}

/// Air quality for a resolved spot. Its own request, only made when the setting is on.
pub fn air_quality(spot: &Spot, now: u64) -> Result<AirQuality, String> {
    let url = format!("{AIR}?latitude={:.4}&longitude={:.4}&current=us_aqi,pm2_5,pm10&timezone=auto", spot.lat, spot.lon);
    let body = curl(&url, 5).ok_or("air quality: could not reach the service")?;
    parse_air_quality(&body, now).ok_or_else(|| "air quality: the reply was not understandable".into())
}

/// A reading older than this many seconds is stale: three refresh intervals, never under half an
/// hour, so a single missed refresh is not called stale.
pub fn stale_after(refresh_min: u32) -> u64 {
    (u64::from(refresh_min) * 60 * 3).max(1800)
}

/// Air quality from a `air-quality` reply.
pub fn parse_air_quality(text: &str, now: u64) -> Option<AirQuality> {
    let v: Value = serde_json::from_str(text).ok()?;
    let cur = v.get("current")?;
    let aqi = cur.get("us_aqi")?.as_u64()?;
    let aqi = u16::try_from(aqi).ok()?;
    Some(AirQuality {
        aqi,
        pm2_5: cur.get("pm2_5").and_then(Value::as_f64).unwrap_or(0.0),
        pm10: cur.get("pm10").and_then(Value::as_f64).unwrap_or(0.0),
        band: aqi_band(aqi),
        time: cur.get("time").and_then(Value::as_str).unwrap_or_default().to_string(),
        fetched: now,
    })
}

/// Minimal query escaping for a place name (letters, digits, spaces and a few safe marks pass
/// through; everything else becomes `%XX`).
fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real trimmed replies captured on this Mac (2026-12-17).
    const GEOCODE_REPLY: &str = r#"{"results":[{"id":2950159,"name":"Berlin","latitude":52.52437,"longitude":13.41053,"elevation":74.0,"feature_code":"PPLC","country_code":"DE","population":3426354,"country":"Germany"}],"generationtime_ms":0.26}"#;
    const FORECAST_REPLY: &str = r#"{"latitude":52.51,"longitude":13.41,"timezone":"Europe/Berlin","current_units":{"temperature_2m":"°C"},"current":{"time":"2026-12-17T20:15","interval":900,"temperature_2m":7.9,"weather_code":3,"apparent_temperature":5.6,"precipitation":0.0},"hourly":{"time":["2026-12-17T18:00","2026-12-17T19:00","2026-12-17T20:00","2026-12-17T21:00","2026-12-17T22:00"],"temperature_2m":[8.3,8.4,8.0,7.9,7.5],"weather_code":[3,3,3,3,2]}}"#;

    #[test]
    fn geocode_reads_the_first_result() {
        assert_eq!(parse_geocode(GEOCODE_REPLY, &[]), Some((52.52437, 13.41053, "Berlin, DE".into())));
        assert_eq!(parse_geocode(r#"{"results":[]}"#, &[]), None, "no results");
        assert_eq!(parse_geocode("not json", &[]), None);
    }

    #[test]
    fn a_country_or_state_picks_the_right_city_of_that_name() {
        let reply = r#"{"results":[
            {"name":"Paris","latitude":48.85,"longitude":2.35,"country_code":"FR","country":"France","admin1":"Île-de-France"},
            {"name":"Paris","latitude":33.66,"longitude":-95.55,"country_code":"US","country":"United States","admin1":"Texas"},
            {"name":"Paris","latitude":36.3,"longitude":-88.32,"country_code":"US","country":"United States","admin1":"Tennessee"}]}"#;
        let lat = |areas: &[&str]| parse_geocode(reply, areas).map(|(lat, ..)| lat);
        assert_eq!(lat(&[]), Some(48.85));
        // The form the app shows a place in, a country name, a state, its postal code, and both.
        assert_eq!(lat(&["fr"]), Some(48.85));
        assert_eq!(lat(&["United States"]), Some(33.66));
        assert_eq!(lat(&["Tennessee"]), Some(36.3));
        assert_eq!(lat(&["TX"]), Some(33.66));
        assert_eq!(lat(&["tn", "US"]), Some(36.3));
        assert_eq!(lat(&["OH"]), None, "a wrong state finds nothing rather than another Paris");
    }

    #[test]
    fn the_next_hours_run_past_midnight_and_the_day_range_does_not() {
        let hours: Vec<String> = (0..48).map(|h| format!("\"2026-12-{}T{:02}:00\"", 17 + h / 24, h % 24)).collect();
        // Today is 0..23 degrees, tomorrow a cold -10.
        let temps: Vec<String> = (0..48).map(|h| if h < 24 { h.to_string() } else { "-10".into() }).collect();
        let reply = format!(
            r#"{{"current":{{"time":"2026-12-17T22:15","temperature_2m":21.5,"weather_code":0}},"hourly":{{"time":[{}],"temperature_2m":[{}],"weather_code":[{}]}}}}"#,
            hours.join(","),
            temps.join(","),
            ["0"; 48].join(",")
        );
        let r = parse_forecast(&reply, "x", 0).unwrap();
        assert_eq!(r.hourly.len(), HOURS);
        assert_eq!((r.hourly[0].time.as_str(), r.hourly[11].time.as_str()), ("2026-12-17T22:00", "2026-12-18T09:00"));
        assert_eq!((r.high_c, r.low_c), (23.0, 0.0), "today's range only");
    }

    #[test]
    fn forecast_reads_current_high_low_and_next_hours() {
        let r = parse_forecast(FORECAST_REPLY, "Berlin, DE", 1_765_000_000).unwrap();
        assert_eq!(r.temp_c, 7.9);
        assert_eq!(r.apparent_c, 5.6);
        assert_eq!(r.code, 3);
        assert_eq!(r.condition, "Overcast");
        assert_eq!(r.high_c, 8.4);
        assert_eq!(r.low_c, 7.5);
        assert_eq!(r.fetched, 1_765_000_000);
        // 18:00 and 19:00 are before the current hour (20:00).
        let times: Vec<&str> = r.hourly.iter().map(|h| h.time.as_str()).collect();
        assert_eq!(times, ["2026-12-17T20:00", "2026-12-17T21:00", "2026-12-17T22:00"]);
    }

    #[test]
    fn degraded_replies_do_not_invent_data() {
        assert_eq!(parse_forecast("", "x", 0), None);
        assert_eq!(parse_forecast("{}", "x", 0), None, "no current block");
        // A current block with no hourly array still gives a reading, high == low == current.
        let bare = r#"{"current":{"time":"2026-12-17T20:00","temperature_2m":3.0,"weather_code":0}}"#;
        let r = parse_forecast(bare, "x", 0).unwrap();
        assert_eq!((r.high_c, r.low_c, r.hourly.len()), (3.0, 3.0, 0));
    }

    #[test]
    fn units_and_conditions() {
        assert_eq!(convert(0.0, "C"), 0.0);
        assert_eq!(convert(0.0, "F"), 32.0);
        assert_eq!(convert(100.0, "F"), 212.0);
        assert_eq!(degree("F"), "°F");
        assert_eq!(degree("C"), "°C");
        assert_eq!(condition(0), "Clear");
        assert_eq!(condition(61), "Rain");
        assert_eq!(condition(95), "Thunderstorm");
        assert_eq!(condition(200), "—");
    }

    #[test]
    fn location_validation_and_coords() {
        assert_eq!(parse_coords("52.52, 13.41"), Some((52.52, 13.41)));
        assert_eq!(parse_coords("Berlin"), None);
        assert_eq!(parse_coords("200,0"), None, "latitude out of range");
        assert!(valid_location("Berlin"));
        assert!(valid_location("52.52,13.41"));
        assert!(!valid_location(""));
        assert!(!valid_location("bad\nname"), "control characters are refused");
    }

    #[test]
    fn empty_location_makes_no_request() {
        // `resolve` fails before any curl call when the setting is blank.
        assert_eq!(resolve(""), Err("no location".into()));
        assert_eq!(resolve("   "), Err("no location".into()));
        assert!(valid_location("Berlin"));
    }

    // Real trimmed air-quality reply captured on this Mac (2026-12-17).
    const AIR_REPLY: &str = r#"{"latitude":52.5,"longitude":13.400002,"timezone":"Europe/Berlin","current_units":{"us_aqi":"USAQI","pm2_5":"μg/m³","pm10":"μg/m³"},"current":{"time":"2026-12-17T20:00","interval":3600,"us_aqi":56,"pm2_5":16.6,"pm10":21.1}}"#;

    #[test]
    fn air_quality_parses_the_real_reply() {
        let a = parse_air_quality(AIR_REPLY, 1_765_000_000).unwrap();
        assert_eq!(a.aqi, 56);
        assert_eq!(a.pm2_5, 16.6);
        assert_eq!(a.pm10, 21.1);
        assert_eq!(a.band, "Moderate");
        assert_eq!(a.fetched, 1_765_000_000);
    }

    #[test]
    fn aqi_bands_follow_the_epa_table_at_boundaries() {
        for (aqi, band) in [
            (0, "Good"),
            (50, "Good"),
            (51, "Moderate"),
            (100, "Moderate"),
            (101, "Unhealthy for Sensitive Groups"),
            (150, "Unhealthy for Sensitive Groups"),
            (151, "Unhealthy"),
            (200, "Unhealthy"),
            (201, "Very Unhealthy"),
            (300, "Very Unhealthy"),
            (301, "Hazardous"),
            (1000, "Hazardous"),
        ] {
            assert_eq!(aqi_band(aqi), band, "AQI {aqi}");
        }
    }

    #[test]
    fn air_quality_degrades_instead_of_guessing() {
        assert_eq!(parse_air_quality("", 0), None);
        assert_eq!(parse_air_quality("{}", 0), None, "no current block");
        assert_eq!(parse_air_quality(r#"{"current":{"pm2_5":1.0}}"#, 0), None, "no AQI value");
    }
}
