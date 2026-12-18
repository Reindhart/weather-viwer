//! Subset of the backend's /api/weather and /api/astro responses that the screens use (Open-Meteo fields),
//! plus sample data for tests (mirrors mobile/shared/.../Mock.kt). Filled from the backend in api.rs.

#[cfg(test)]
use std::f64::consts::PI;

#[derive(Debug, Clone, Default)]
pub struct Current {
    pub time: String,
    pub temperature: f64,
    pub apparent_temperature: f64,
    pub humidity: i32,
    pub is_day: bool,
    pub precipitation: f64,
    pub weather_code: i32,
    pub cloud_cover: i32,
    pub pressure: f64,
    pub wind_speed: f64,
    pub wind_direction: f64,
    pub wind_gusts: f64,
    pub visibility: f64,
    pub dew_point: f64,
    pub uv_index: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Hourly {
    pub time: Vec<String>,
    pub temperature: Vec<f64>,
    pub apparent_temperature: Vec<f64>,
    pub humidity: Vec<i32>,
    pub precipitation_probability: Vec<i32>,
    pub precipitation: Vec<f64>,
    pub weather_code: Vec<i32>,
    pub visibility: Vec<f64>,
    pub pressure: Vec<f64>,
    pub wind_speed: Vec<f64>,
    pub wind_direction: Vec<f64>,
    pub wind_gusts: Vec<f64>,
    pub uv_index: Vec<f64>,
    pub dew_point: Vec<f64>,
    pub is_day: Vec<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct Daily {
    pub time: Vec<String>,
    pub weather_code: Vec<i32>,
    pub max: Vec<f64>,
    pub min: Vec<f64>,
    pub precipitation_probability: Vec<i32>,
    pub precipitation_sum: Vec<f64>,
    pub sunrise: Vec<String>,
    pub sunset: Vec<String>,
    pub uv_index_max: Vec<f64>,
    pub wind_speed_max: Vec<f64>,
    pub wind_gusts_max: Vec<f64>,
    pub wind_direction: Vec<f64>,
    pub humidity_mean: Vec<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct Minutely {
    pub time: Vec<String>,
    pub precipitation: Vec<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Air {
    pub us_aqi: i32,
    pub pm25: f64,
    pub pm10: f64,
    pub ozone: f64,
    pub no2: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Forecast {
    pub place: String,
    pub timezone: String,
    pub utc_offset: i64, // seconds, for showing radar frame times in the place's local time
    pub current: Current,
    pub hourly: Hourly,
    pub daily: Daily,
    pub minutely: Minutely,
    pub air: Option<Air>,
}

// Times "HH:MM" (None when the event doesn't happen that day), altitudes in degrees.
#[derive(Debug, Clone, Default)]
pub struct Astro {
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
    pub moonrise: Option<String>,
    pub moonset: Option<String>,
    pub now_min: u32,
    pub sun_altitude: f64,
    pub moon_altitude: f64,
    pub phase: String,
    pub illumination: f64,
    pub next_full: String,
    pub next_new: String,
    pub curve: Vec<(u32, f64, f64)>, // (minute of day, sun alt, moon alt)
}

#[cfg(test)]
const DAYS: [&str; 10] = [
    "2026-12-16",
    "2026-12-17",
    "2026-12-18",
    "2026-12-19",
    "2026-12-20",
    "2026-12-21",
    "2026-12-22",
    "2026-12-23",
    "2026-12-24",
    "2026-12-25",
];

// Two days of hours for Zapopan in December: mild nights, warm afternoons, a storm cell this evening.
#[cfg(test)]
fn mock_hourly() -> Hourly {
    let n = 48;
    let hod: Vec<f64> = (0..n).map(|i| (i % 24) as f64).collect();
    let time = (0..n)
        .map(|i| format!("{}T{:02}:00", DAYS[i / 24], i % 24))
        .collect();
    let temp: Vec<f64> = hod
        .iter()
        .map(|h| ((17.5 - 8.5 * ((h - 3.0) * PI / 12.0).cos()) * 10.0).round() / 10.0)
        .collect();
    let code: Vec<i32> = (0..n)
        .map(|i| match i {
            17..=18 => 95,
            19 => 63,
            15 | 16 | 20 => 3,
            10..=14 => 1,
            _ if (7.0..=17.0).contains(&hod[i]) => 2,
            _ => 0,
        })
        .collect();
    let precip: Vec<f64> = (0..n)
        .map(|i| match i {
            17 => 6.0,
            18 => 16.0,
            19 => 3.5,
            20 => 0.4,
            _ => 0.0,
        })
        .collect();
    let prob = (0..n)
        .map(|i| {
            ((precip[i] * 6.0).round() as i32 + if (15..=21).contains(&i) { 35 } else { 2 }).min(95)
        })
        .collect();
    let gusts: Vec<f64> = hod
        .iter()
        .map(|h| 12.0 + 14.0 * ((h - 9.0).max(0.0) * PI / 12.0).sin())
        .collect();
    Hourly {
        time,
        apparent_temperature: temp.iter().map(|t| t - 0.6).collect(),
        humidity: temp
            .iter()
            .map(|t| (95.0 - t * 2.2).round() as i32)
            .collect(),
        precipitation_probability: prob,
        visibility: code
            .iter()
            .map(|c| if *c >= 61 { 8000.0 } else { 24000.0 })
            .collect(),
        pressure: hod
            .iter()
            .map(|h| 1017.0 - 2.0 * (h * PI / 12.0).sin())
            .collect(),
        wind_speed: gusts.iter().map(|g| g * 0.55).collect(),
        wind_direction: hod.iter().map(|h| 200.0 + h * 4.0).collect(),
        wind_gusts: gusts
            .iter()
            .enumerate()
            .map(|(i, g)| if i == 17 { 52.0 } else { *g })
            .collect(),
        uv_index: hod
            .iter()
            .map(|h| (7.5 * ((h - 7.0) * PI / 11.0).sin()).max(0.0))
            .collect(),
        dew_point: temp.iter().map(|t| t - 9.0).collect(),
        is_day: hod.iter().map(|h| (7.0..=18.0).contains(h)).collect(),
        temperature: temp,
        precipitation: precip,
        weather_code: code,
    }
}

#[cfg(test)]
pub fn mock_forecast() -> Forecast {
    let days = || DAYS.iter().map(|d| d.to_string());
    Forecast {
        place: "Praderas del Centinela, Zapopan".into(),
        timezone: "America/Mexico_City".into(),
        utc_offset: -6 * 3600,
        current: Current {
            time: "2026-12-16T14:00".into(),
            temperature: 25.4,
            apparent_temperature: 24.6,
            humidity: 39,
            is_day: true,
            precipitation: 0.0,
            weather_code: 1,
            cloud_cover: 22,
            pressure: 1015.0,
            wind_speed: 11.0,
            wind_direction: 250.0,
            wind_gusts: 24.0,
            visibility: 24000.0,
            dew_point: 10.2,
            uv_index: 5.8,
        },
        hourly: mock_hourly(),
        daily: Daily {
            time: days().collect(),
            weather_code: vec![95, 2, 1, 61, 80, 3, 2, 0, 0, 1],
            max: vec![26.0, 25.0, 26.0, 22.0, 21.0, 23.0, 24.0, 25.0, 25.0, 26.0],
            min: vec![9.0, 10.0, 10.0, 12.0, 11.0, 9.0, 8.0, 8.0, 9.0, 9.0],
            precipitation_probability: vec![85, 10, 5, 62, 70, 24, 8, 0, 0, 3],
            precipitation_sum: vec![25.9, 0.0, 0.0, 4.2, 6.8, 0.3, 0.0, 0.0, 0.0, 0.0],
            sunrise: days().map(|d| format!("{d}T07:22")).collect(),
            sunset: days().map(|d| format!("{d}T18:15")).collect(),
            uv_index_max: vec![7.5, 7.8, 7.9, 5.1, 4.6, 6.9, 7.6, 7.9, 8.0, 7.9],
            wind_speed_max: vec![15.0, 13.0, 12.0, 18.0, 20.0, 14.0, 11.0, 10.0, 11.0, 12.0],
            wind_gusts_max: vec![52.0, 28.0, 26.0, 38.0, 41.0, 30.0, 24.0, 22.0, 23.0, 25.0],
            wind_direction: vec![
                250.0, 240.0, 230.0, 200.0, 190.0, 260.0, 270.0, 260.0, 250.0, 240.0,
            ],
            humidity_mean: vec![58, 49, 45, 66, 71, 55, 47, 44, 45, 46],
        },
        minutely: Minutely {
            time: (0..12)
                .map(|i| format!("2026-12-16T{:02}:{:02}", 14 + i / 4, i % 4 * 15))
                .collect(),
            precipitation: vec![0.0, 0.0, 0.0, 0.2, 0.4, 0.3, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0],
        },
        air: Some(Air {
            us_aqi: 64,
            pm25: 18.4,
            pm10: 31.0,
            ozone: 74.0,
            no2: 21.5,
        }),
    }
}
