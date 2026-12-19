//! Backend client (/api/weather, /api/astro, /api/storms, /api/places) plus the radar frame list from
//! RainViewer, which clients ask directly. Port of mobile/shared/.../Api.kt and Radar.kt.

use crate::location::Place;
use crate::model::{Air, Astro, Current, Daily, Forecast, Hourly, Minutely};
use crate::weather::Storm;
use serde_json::Value;
use std::sync::LazyLock;

// `cargo run` talks to the backend on this PC, `cargo build --release` to the deployed one.
// WEATHER_API_BASE at build time overrides both (e.g. a staging server).
pub const API_BASE: &str = match option_env!("WEATHER_API_BASE") {
    Some(url) => url,
    None if cfg!(debug_assertions) => "http://localhost:8000",
    None => "https://limited-clarine-penguinapple-6c2982b8.cloud.mistral.run",
};
const RAINVIEWER_URL: &str = "https://api.rainviewer.com/public/weather-maps.json";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coords {
    pub lat: f64,
    pub lon: f64,
}

// Until the OS location answers (or when it's off and no place was picked).
pub const DEFAULT_COORDS: Coords = Coords {
    lat: 20.7517,
    lon: -103.39,
};
pub const DEFAULT_PLACE: &str = "Guadalajara";

// One client for everything: map tiles come by the hundred and reuse its connections.
pub static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(concat!("weather-viwer-desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
});

pub async fn get_bytes(url: String) -> Result<Vec<u8>, String> {
    let res = HTTP.get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    Ok(res.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

async fn get_json(path: &str) -> Result<Value, String> {
    let bytes = get_bytes(format!("{API_BASE}{path}")).await?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

// Percent-encoding for a query value (RFC 3986 unreserved characters stay as they are).
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// Open-Meteo arrays may hold nulls (missing hours); they read as 0 so the screens never crash on a gap.
fn num(o: &Value, k: &str) -> f64 {
    o[k].as_f64().unwrap_or(0.0)
}
fn text(o: &Value, k: &str) -> Option<String> {
    o[k].as_str().map(str::to_string)
}
// Padded/truncated to `n` (the length of the block's `time`), so the views can index any hour or day safely.
fn nums(o: &Value, k: &str, n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = o[k].as_array().map_or(vec![], |a| {
        a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect()
    });
    v.resize(n, 0.0);
    v
}
fn ints(o: &Value, k: &str, n: usize) -> Vec<i32> {
    nums(o, k, n)
        .into_iter()
        .map(|v| v.round() as i32)
        .collect()
}
fn strs(o: &Value, k: &str, n: usize) -> Vec<String> {
    let mut v: Vec<String> = o[k].as_array().map_or(vec![], |a| {
        a.iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .collect()
    });
    v.resize(n, String::new());
    v
}
// The block's ISO times; None unless every entry is at least `min` chars, because the views slice them.
fn times(o: &Value, min: usize) -> Option<Vec<String>> {
    let t = strs(o, "time", o["time"].as_array().map_or(0, Vec::len));
    (!t.is_empty() && t.iter().all(|s| s.len() >= min)).then_some(t)
}

// /api/weather → { forecast, air_quality, place } (Open-Meteo JSON passed through by the backend).
pub fn parse_weather(root: &Value) -> Result<Forecast, String> {
    let f = &root["forecast"];
    let (cur, h, d, m) = (&f["current"], &f["hourly"], &f["daily"], &f["minutely_15"]);
    let now = text(cur, "time").unwrap_or_default();
    let (Some(ht), Some(dt)) = (times(h, 16), times(d, 10)) else {
        return Err("respuesta incompleta".into());
    };
    if now.len() < 16 {
        return Err("respuesta incompleta".into());
    }
    let mt = times(m, 16).unwrap_or_default(); // the nowcast is optional
    let (hn, dn, mn) = (ht.len(), dt.len(), mt.len());
    let aq = &root["air_quality"]["current"];
    Ok(Forecast {
        place: text(root, "place").unwrap_or_else(|| DEFAULT_PLACE.into()),
        timezone: text(f, "timezone").unwrap_or_default(),
        utc_offset: num(f, "utc_offset_seconds") as i64,
        current: Current {
            time: now,
            temperature: num(cur, "temperature_2m"),
            apparent_temperature: num(cur, "apparent_temperature"),
            humidity: num(cur, "relative_humidity_2m").round() as i32,
            is_day: num(cur, "is_day") == 1.0,
            precipitation: num(cur, "precipitation"),
            weather_code: num(cur, "weather_code") as i32,
            cloud_cover: num(cur, "cloud_cover").round() as i32,
            pressure: num(cur, "pressure_msl"),
            wind_speed: num(cur, "wind_speed_10m"),
            wind_direction: num(cur, "wind_direction_10m"),
            wind_gusts: num(cur, "wind_gusts_10m"),
            visibility: num(cur, "visibility"),
            dew_point: num(cur, "dew_point_2m"),
            uv_index: num(cur, "uv_index"),
        },
        hourly: Hourly {
            time: ht,
            temperature: nums(h, "temperature_2m", hn),
            apparent_temperature: nums(h, "apparent_temperature", hn),
            humidity: ints(h, "relative_humidity_2m", hn),
            precipitation_probability: ints(h, "precipitation_probability", hn),
            precipitation: nums(h, "precipitation", hn),
            weather_code: ints(h, "weather_code", hn),
            visibility: nums(h, "visibility", hn),
            pressure: nums(h, "pressure_msl", hn),
            wind_speed: nums(h, "wind_speed_10m", hn),
            wind_direction: nums(h, "wind_direction_10m", hn),
            wind_gusts: nums(h, "wind_gusts_10m", hn),
            uv_index: nums(h, "uv_index", hn),
            dew_point: nums(h, "dew_point_2m", hn),
            is_day: ints(h, "is_day", hn).into_iter().map(|v| v == 1).collect(),
        },
        daily: Daily {
            time: dt,
            weather_code: ints(d, "weather_code", dn),
            max: nums(d, "temperature_2m_max", dn),
            min: nums(d, "temperature_2m_min", dn),
            precipitation_probability: ints(d, "precipitation_probability_max", dn),
            precipitation_sum: nums(d, "precipitation_sum", dn),
            sunrise: strs(d, "sunrise", dn),
            sunset: strs(d, "sunset", dn),
            uv_index_max: nums(d, "uv_index_max", dn),
            wind_speed_max: nums(d, "wind_speed_10m_max", dn),
            wind_gusts_max: nums(d, "wind_gusts_10m_max", dn),
            wind_direction: nums(d, "wind_direction_10m_dominant", dn),
            humidity_mean: ints(d, "relative_humidity_2m_mean", dn),
        },
        minutely: Minutely {
            time: mt,
            precipitation: nums(m, "precipitation", mn),
        },
        air: aq.is_object().then(|| Air {
            us_aqi: num(aq, "us_aqi").round() as i32,
            pm25: num(aq, "pm2_5"),
            pm10: num(aq, "pm10"),
            ozone: num(aq, "ozone"),
            no2: num(aq, "nitrogen_dioxide"),
        }),
    })
}

// /api/astro (Solunatus on the backend).
pub fn parse_astro(a: &Value) -> Astro {
    let (now, moon) = (&a["now"], &a["moon"]);
    Astro {
        sunrise: text(a, "sunrise"),
        sunset: text(a, "sunset"),
        moonrise: text(a, "moonrise"),
        moonset: text(a, "moonset"),
        now_min: num(now, "min") as u32,
        sun_altitude: num(now, "sun_altitude"),
        moon_altitude: num(now, "moon_altitude"),
        phase: text(moon, "phase").unwrap_or_default(),
        illumination: num(moon, "illumination"),
        next_full: text(a, "next_full").unwrap_or_default(),
        next_new: text(a, "next_new").unwrap_or_default(),
        curve: a["curve"].as_array().map_or(vec![], |c| {
            c.iter()
                .map(|p| (num(p, "min") as u32, num(p, "sun"), num(p, "moon")))
                .collect()
        }),
    }
}

// /api/storms (GDACS): active tropical cyclones near the user.
pub fn parse_storms(s: &Value) -> Vec<Storm> {
    s["storms"].as_array().map_or(vec![], |list| {
        list.iter()
            .map(|o| Storm {
                name: text(o, "name"),
                alert: text(o, "alert").unwrap_or_default(),
                wind_kmh: o["wind_kmh"].as_f64(),
                km: num(o, "km").round() as i32,
            })
            .collect()
    })
}

pub async fn fetch_weather(c: Coords) -> Result<Forecast, String> {
    parse_weather(&get_json(&format!("/api/weather?lat={}&lon={}", c.lat, c.lon)).await?)
}

pub async fn fetch_astro(c: Coords, tz: String) -> Result<Astro, String> {
    Ok(parse_astro(
        &get_json(&format!("/api/astro?lat={}&lon={}&tz={tz}", c.lat, c.lon)).await?,
    ))
}

pub async fn fetch_storms(c: Coords) -> Result<Vec<Storm>, String> {
    Ok(parse_storms(
        &get_json(&format!("/api/storms?lat={}&lon={}", c.lat, c.lon)).await?,
    ))
}

// /api/nearby → { km, points: [{ bearing, mm }] }: rain on a ring of 8 points around the location.
pub async fn fetch_nearby(c: Coords, km: u32) -> Result<Vec<(f64, f64)>, String> {
    let v = get_json(&format!("/api/nearby?lat={}&lon={}&km={km}", c.lat, c.lon)).await?;
    Ok(v["points"].as_array().map_or(vec![], |list| {
        list.iter()
            .filter_map(|p| Some((p["bearing"].as_f64()?, p["mm"].as_f64()?)))
            .collect()
    }))
}

// /api/places → [{ name, detail, lat, lon }]; the label keeps the region so namesakes are told apart.
pub fn parse_places(v: &Value) -> Vec<(Place, String)> {
    v["places"].as_array().map_or(vec![], |list| {
        list.iter()
            .filter_map(|p| {
                let place = Place {
                    name: text(p, "name")?,
                    lat: p["lat"].as_f64()?,
                    lon: p["lon"].as_f64()?,
                };
                Some((place, text(p, "detail").unwrap_or_default()))
            })
            .collect()
    })
}

pub async fn fetch_places(q: String) -> Result<Vec<(Place, String)>, String> {
    Ok(parse_places(
        &get_json(&format!("/api/places?q={}", encode(q.trim()))).await?,
    ))
}

// One tile tells whether the backend's OpenWeather key works, instead of a map full of failed tiles.
pub async fn owm_available() -> bool {
    get_bytes(format!("{API_BASE}/api/tiles/clouds_new/0/0/0.png"))
        .await
        .is_ok()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RadarFrame {
    pub time: i64, // unix seconds
    pub url: String,
}

// Free tier: radar.past only (~2 h, 10-minute frames), color scheme 2 (Universal Blue), tiles up to zoom 7.
pub fn parse_rainviewer(v: &Value) -> Vec<RadarFrame> {
    let host = v["host"]
        .as_str()
        .unwrap_or("https://tilecache.rainviewer.com");
    v["radar"]["past"].as_array().map_or(vec![], |past| {
        past.iter()
            .filter_map(|f| {
                Some(RadarFrame {
                    time: f["time"].as_i64()?,
                    url: format!(
                        "{host}{}/256/{{z}}/{{x}}/{{y}}/2/1_1.png",
                        f["path"].as_str()?
                    ),
                })
            })
            .collect()
    })
}

/// /api/rain-grid: the model's precipitation (mm per 15 min) on an n×n grid around the user, `mm[slot][point]`,
/// points row by row from the south-west centre (lat0, lon0). The radar's "prediction": RainViewer's is paid.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RainGrid {
    pub n: usize,
    pub lat0: f64,
    pub lon0: f64,
    pub dlat: f64,
    pub dlon: f64,
    pub times: Vec<i64>,
    pub mm: Vec<Vec<f64>>,
}

pub fn parse_rain_grid(v: &Value) -> Option<RainGrid> {
    let num = |k: &str| v[k].as_f64();
    Some(RainGrid {
        n: v["n"].as_u64()? as usize,
        lat0: num("lat0")?,
        lon0: num("lon0")?,
        dlat: num("dlat")?,
        dlon: num("dlon")?,
        times: v["times"]
            .as_array()?
            .iter()
            .filter_map(Value::as_i64)
            .collect(),
        mm: v["mm"]
            .as_array()?
            .iter()
            .map(|row| {
                row.as_array().map_or(vec![], |r| {
                    r.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()
                })
            })
            .collect(),
    })
}

pub async fn fetch_rain_grid(c: Coords) -> Result<RainGrid, String> {
    let v = get_json(&format!("/api/rain-grid?lat={}&lon={}", c.lat, c.lon)).await?;
    parse_rain_grid(&v).ok_or_else(|| "rain grid: unexpected shape".into())
}

pub async fn fetch_radar_frames() -> Result<Vec<RadarFrame>, String> {
    let bytes = get_bytes(RAINVIEWER_URL.into()).await?;
    Ok(parse_rainviewer(
        &serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_the_rain_grid_and_colours_it_like_the_legend() {
        let g = parse_rain_grid(
            &json!({"n":2,"lat0":20.3,"lon0":-103.97,"dlat":0.15,"dlon":0.16,
            "times":[1797715800,1797716700],"mm":[[0.0,0.2,0.0,0.0],[0.7,null,0.0,3.0]]}),
        )
        .unwrap();
        assert_eq!(g.times, [1797715800, 1797716700]);
        assert_eq!(g.mm[1], [0.7, 0.0, 0.0, 3.0]);
        assert_eq!(crate::legend::rain_color(0.05), None);
        assert_eq!(crate::legend::rain_color(0.4), Some(0xFFCEC087)); // drizzle
        assert_eq!(crate::legend::rain_color(2.8), Some(0xFF005588)); // moderate
        assert_eq!(crate::legend::rain_color(300.0), Some(0xFFFF77FF));
        assert!(parse_rain_grid(&json!({"n":2})).is_none());
    }

    #[test]
    fn places_frames_and_query_encoding() {
        let p = parse_places(&json!({ "places": [
            { "name": "Zapopan", "detail": "Estado de Jalisco, México", "lat": 20.72, "lon": -103.39 },
            { "name": "Sin coordenadas" }
        ]}));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0.name, "Zapopan");
        assert_eq!(p[0].1, "Estado de Jalisco, México");
        let f = parse_rainviewer(&json!({
            "host": "https://tilecache.rainviewer.com",
            "radar": { "past": [{ "time": 1797465600, "path": "/v2/radar/abc" }], "nowcast": [] }
        }));
        assert_eq!(
            f,
            [RadarFrame {
                time: 1797465600,
                url: "https://tilecache.rainviewer.com/v2/radar/abc/256/{z}/{x}/{y}/2/1_1.png"
                    .into()
            }]
        );
        assert!(parse_rainviewer(&json!({})).is_empty());
        assert_eq!(encode("San José & Río"), "San%20Jos%C3%A9%20%26%20R%C3%ADo");
    }

    #[test]
    fn weather_reads_nulls_as_zero_and_air_as_optional() {
        let root = json!({
            "place": null,
            "air_quality": null,
            "forecast": {
                "timezone": "America/Mexico_City",
                "current": { "time": "2026-12-16T18:30", "temperature_2m": 21.4, "is_day": 1, "weather_code": 3 },
                "hourly": { "time": ["2026-12-16T18:00", "2026-12-16T19:00"], "temperature_2m": [21.0, null], "is_day": [1, 0] },
                "daily": { "time": ["2026-12-16"], "temperature_2m_max": [26.0] }
            }
        });
        let f = parse_weather(&root).unwrap();
        assert_eq!(f.place, DEFAULT_PLACE);
        assert!(f.current.is_day);
        assert_eq!(f.current.weather_code, 3);
        assert_eq!(f.hourly.temperature, [21.0, 0.0]);
        assert_eq!(f.hourly.is_day, [true, false]);
        assert!(f.air.is_none());
        assert!(f.minutely.time.is_empty());
        assert!(parse_weather(&json!({ "forecast": {} })).is_err());
    }

    #[test]
    fn astro_and_storms() {
        let a = parse_astro(&json!({
            "sunrise": "07:22", "sunset": null, "now": { "min": 1110, "sun_altitude": -3.0 },
            "moon": { "phase": "first_quarter", "illumination": 0.45 }, "curve": [{ "min": 0, "sun": -78.3, "moon": -0.7 }]
        }));
        assert_eq!(a.sunrise.as_deref(), Some("07:22"));
        assert_eq!(a.sunset, None);
        assert_eq!(a.now_min, 1110);
        assert_eq!(a.curve, [(0, -78.3, -0.7)]);
        let s = parse_storms(
            &json!({ "storms": [{ "name": "Erick", "alert": "Orange", "wind_kmh": 130.0, "km": 412.4 }] }),
        );
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].km, 412);
        assert_eq!(s[0].name.as_deref(), Some("Erick"));
    }
}
