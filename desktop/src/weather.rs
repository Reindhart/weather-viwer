//! 1:1 port of the pure helpers in web/src/lib/weather.ts (and mobile Weather.kt). Keep all three in sync.

use crate::model::Hourly;

#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    pub label: &'static str,
    pub icon: String,
}

// WMO code → label + Meteocons icon (day variant). Night swaps "-day" for "-night".
fn wmo(code: i32) -> (&'static str, &'static str) {
    match code {
        0 => ("Despejado", "clear-day"),
        1 => ("Mayormente despejado", "partly-cloudy-day"),
        2 => ("Parcialmente nublado", "overcast-day"),
        3 => ("Nublado", "cloudy"),
        45 => ("Niebla", "fog-day"),
        48 => ("Niebla con escarcha", "fog-day"),
        51 => ("Llovizna ligera", "partly-cloudy-day-drizzle"),
        53 => ("Llovizna", "drizzle"),
        55 => ("Llovizna intensa", "drizzle"),
        56 => ("Llovizna helada", "sleet"),
        57 => ("Llovizna helada intensa", "sleet"),
        61 => ("Lluvia ligera", "partly-cloudy-day-rain"),
        63 => ("Lluvia", "rain"),
        65 => ("Lluvia fuerte", "rain"),
        66 => ("Lluvia helada", "sleet"),
        67 => ("Lluvia helada fuerte", "sleet"),
        71 => ("Nevada ligera", "partly-cloudy-day-snow"),
        73 => ("Nevada", "snow"),
        75 => ("Nevada fuerte", "snow"),
        77 => ("Granizo fino", "hail"),
        80 => ("Chubascos ligeros", "partly-cloudy-day-rain"),
        81 => ("Chubascos", "rain"),
        82 => ("Chubascos violentos", "thunderstorms-rain"),
        85 => ("Chubascos de nieve", "partly-cloudy-day-snow"),
        86 => ("Chubascos de nieve fuertes", "snow"),
        95 => ("Tormenta", "thunderstorms-day"),
        96 => ("Tormenta con granizo", "hail"),
        99 => ("Tormenta con granizo fuerte", "hail"),
        _ => ("—", "not-available"),
    }
}

pub fn sky(code: i32, is_day: bool) -> Sky {
    let (label, icon) = wmo(code);
    Sky {
        label,
        icon: if is_day {
            icon.to_string()
        } else {
            icon.replace("-day", "-night")
        },
    }
}

const DIRS: [&str; 16] = [
    "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSO", "SO", "OSO", "O", "ONO", "NO",
    "NNO",
];
pub fn wind_dir(deg: f64) -> &'static str {
    DIRS[((deg / 22.5).round() as usize) % 16]
}

pub fn uv_label(uv: f64) -> &'static str {
    match uv {
        u if u < 3.0 => "Bajo",
        u if u < 6.0 => "Moderado",
        u if u < 8.0 => "Alto",
        u if u < 11.0 => "Muy alto",
        _ => "Extremo",
    }
}
pub fn uv_icon(uv: f64) -> String {
    if uv < 0.5 {
        "uv-index".into()
    } else {
        format!("uv-index-{}", (uv.round() as i32).min(11))
    }
}

// US AQI scale → label + RGB color.
pub fn aqi_level(aqi: i32) -> (&'static str, u32) {
    match aqi {
        a if a <= 50 => ("Bueno", 0x4ADE80),
        a if a <= 100 => ("Moderado", 0xFACC15),
        a if a <= 150 => ("Dañino para grupos sensibles", 0xFB923C),
        a if a <= 200 => ("Dañino", 0xF87171),
        a if a <= 300 => ("Muy dañino", 0xC084FC),
        _ => ("Peligroso", 0x9F1239),
    }
}

// Moon phase ids from the backend (/api/astro, Solunatus) → label + Meteocons icon.
pub fn moon_phase(id: &str) -> (&'static str, &'static str) {
    match id {
        "new_moon" => ("Luna nueva", "moon-new"),
        "waxing_crescent" => ("Luna creciente", "moon-waxing-crescent"),
        "first_quarter" => ("Cuarto creciente", "moon-first-quarter"),
        "waxing_gibbous" => ("Gibosa creciente", "moon-waxing-gibbous"),
        "full_moon" => ("Luna llena", "moon-full"),
        "waning_gibbous" => ("Gibosa menguante", "moon-waning-gibbous"),
        "last_quarter" => ("Cuarto menguante", "moon-last-quarter"),
        "waning_crescent" => ("Luna menguante", "moon-waning-crescent"),
        _ => ("—", "not-available"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

// Light from 07:00 to 18:29 local time (same rule as themeAt() on the web).
pub fn theme_at(minutes_of_day: u32) -> Theme {
    if (7 * 60..18 * 60 + 30).contains(&minutes_of_day) {
        Theme::Light
    } else {
        Theme::Dark
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Nowcast {
    pub in_minutes: u32,
    pub duration_minutes: u32,
    pub peak_mm_h: f64,
    pub intensity: &'static str,
}

// Next rain episode in 15-minute slots (mm per slot).
pub fn nowcast(times: &[String], mm: &[f64], now: &str) -> Option<Nowcast> {
    let now16 = &now[..now.len().min(16)];
    let start = times.iter().position(|t| t.as_str() >= now16).unwrap_or(0);
    let slots = &mm[start.min(mm.len())..];
    let first = slots.iter().position(|v| *v >= 0.1)?;
    let end = first + slots[first..].iter().take_while(|v| **v >= 0.1).count();
    let peak = slots[first..end].iter().cloned().fold(0.0, f64::max) * 4.0;
    let intensity = if peak < 2.5 {
        "ligera"
    } else if peak < 7.6 {
        "moderada"
    } else {
        "fuerte"
    };
    Some(Nowcast {
        in_minutes: first as u32 * 15,
        duration_minutes: (end - first) as u32 * 15,
        peak_mm_h: peak,
        intensity,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtremeAlert {
    pub kind: &'static str,
    pub title: &'static str,
    pub detail: String,
    pub at: String,
}

pub fn alert_icon(kind: &str) -> &'static str {
    match kind {
        "hail" => "hail",
        "storm" => "thunderstorms",
        "rain" => "rain",
        "wind" => "wind",
        "heat" => "thermometer-warmer",
        "frost" => "thermometer-colder",
        "uv" => "uv-index-11",
        "cyclone" => "hurricane",
        _ => "not-available",
    }
}

// Extreme-weather thresholds over the next `hours` from index `start`: first hour hit and worst value.
// Derived from the model, not an official warning.
// Threshold rules over the next `hours` from `start`: each reports its first hour and its worst value
// (web: rulesOver).
struct Rules<'a> {
    time: &'a [String],
    idx: Vec<usize>,
}

impl<'a> Rules<'a> {
    fn new(h: &'a Hourly, start: usize, hours: usize) -> Self {
        Rules {
            time: &h.time,
            idx: (start..(start + hours).min(h.time.len())).collect(),
        }
    }

    fn rule(
        &self,
        kind: &'static str,
        title: &'static str,
        hit: &dyn Fn(usize) -> bool,
        value: &dyn Fn(usize) -> f64,
        min: bool,
        detail: &dyn Fn(f64) -> String,
    ) -> Option<ExtremeAlert> {
        let hits: Vec<usize> = self.idx.iter().copied().filter(|&i| hit(i)).collect();
        let first = *hits.first()?;
        let vals = hits.iter().map(|&i| value(i));
        let worst = if min {
            vals.fold(f64::INFINITY, f64::min)
        } else {
            vals.fold(f64::NEG_INFINITY, f64::max)
        };
        Some(ExtremeAlert {
            kind,
            title,
            detail: detail(worst),
            at: self.time[first].clone(),
        })
    }
}

pub fn extreme_alerts(h: &Hourly, start: usize, hours: usize) -> Vec<ExtremeAlert> {
    let r = Rules::new(h, start, hours);
    let code = |i: usize| h.weather_code[i];
    let hail = r.rule(
        "hail",
        "Tormenta con granizo",
        &|i| code(i) == 96 || code(i) == 99,
        &|i| code(i) as f64,
        false,
        &|_| "Posible granizo y actividad eléctrica.".into(),
    );
    let storm = if hail.is_some() {
        None
    } else {
        r.rule(
            "storm",
            "Tormenta eléctrica",
            &|i| code(i) == 95,
            &|i| code(i) as f64,
            false,
            &|_| "Rayos y lluvia fuerte posibles.".into(),
        )
    };
    [
        hail,
        storm,
        r.rule(
            "rain",
            "Lluvia intensa",
            &|i| h.precipitation[i] >= 15.0,
            &|i| h.precipitation[i],
            false,
            &|v| format!("Hasta {} mm en una hora.", v.round()),
        ),
        r.rule(
            "wind",
            "Rachas fuertes",
            &|i| h.wind_gusts[i] >= 70.0,
            &|i| h.wind_gusts[i],
            false,
            &|v| format!("Rachas de hasta {} km/h.", v.round()),
        ),
        r.rule(
            "heat",
            "Calor extremo",
            &|i| h.apparent_temperature[i] >= 40.0,
            &|i| h.apparent_temperature[i],
            false,
            &|v| format!("Sensación térmica de hasta {}°C.", v.round()),
        ),
        r.rule(
            "frost",
            "Helada",
            &|i| h.temperature[i] <= 0.0,
            &|i| h.temperature[i],
            true,
            &|v| format!("Temperatura de hasta {}°C.", v.round()),
        ),
        r.rule(
            "uv",
            "Radiación UV extrema",
            &|i| h.uv_index[i] >= 11.0,
            &|i| h.uv_index[i],
            false,
            &|v| {
                format!(
                    "Índice UV de hasta {}. Evita el sol al mediodía.",
                    v.round()
                )
            },
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Health indicators the user can be warned about, one switch each (same ids and order in every port).
pub const HEALTH_IDS: [&str; 7] = ["uv", "wind", "visibility", "rain", "dew", "humidity", "air"];

/// Settings switch for each: title and when it fires.
pub const HEALTH_LABELS: [(&str, &str); 7] = [
    (
        "Índice UV muy alto",
        "UV de 8 o más: la piel sin protección se quema en minutos.",
    ),
    ("Viento muy fuerte", "Viento sostenido de 50 km/h o más."),
    (
        "Baja visibilidad",
        "Niebla con menos de 1 km de visibilidad.",
    ),
    ("Precipitación fuerte", "10 mm o más de lluvia en una hora."),
    ("Bochorno opresivo", "Punto de rocío de 24 °C o más."),
    ("Humedad muy alta", "Más de 80 % de humedad relativa."),
    (
        "Mala calidad del aire",
        "Índice de calidad del aire mayor a 100.",
    ),
];

/// Unhealthy ranges over the next `hours`, on the glossary's bands (web: healthAlerts). Air uses the
/// current value only: the backend has no air forecast. Order follows HEALTH_IDS.
pub fn health_alerts(
    h: &Hourly,
    start: usize,
    aqi: Option<i32>,
    hours: usize,
) -> Vec<ExtremeAlert> {
    let r = Rules::new(h, start, hours);
    let air = aqi
        .filter(|&a| a > 100 && start < h.time.len())
        .map(|a| ExtremeAlert {
            kind: "air",
            title: "Mala calidad del aire",
            detail: format!(
                "ICA {a}, {}. Reduce la actividad al aire libre, sobre todo si eres sensible.",
                aqi_level(a).0.to_lowercase()
            ),
            at: h.time[start].clone(),
        });
    [
        r.rule(
            "uv",
            "Índice UV muy alto",
            &|i| h.uv_index[i] >= 8.0,
            &|i| h.uv_index[i],
            false,
            &|v| {
                format!(
                    "Hasta {}. Usa protector solar y evita el sol de 11 a 16 h.",
                    v.round()
                )
            },
        ),
        r.rule(
            "wind",
            "Viento muy fuerte",
            &|i| h.wind_speed[i] >= 50.0,
            &|i| h.wind_speed[i],
            false,
            &|v| format!("Viento sostenido de hasta {} km/h.", v.round()),
        ),
        r.rule(
            "visibility",
            "Baja visibilidad",
            &|i| h.visibility[i] < 1000.0,
            &|i| h.visibility[i],
            true,
            &|v| {
                format!(
                    "Niebla: se ve a menos de {} m. Maneja con precaución.",
                    ((v / 50.0).round() * 50.0).max(50.0)
                )
            },
        ),
        r.rule(
            "rain",
            "Precipitación fuerte",
            &|i| h.precipitation[i] >= 10.0,
            &|i| h.precipitation[i],
            false,
            &|v| {
                format!(
                    "Hasta {} mm en una hora; posibles encharcamientos.",
                    v.round()
                )
            },
        ),
        r.rule(
            "dew",
            "Bochorno opresivo",
            &|i| h.dew_point[i] >= 24.0,
            &|i| h.dew_point[i],
            false,
            &|v| {
                format!(
                    "Punto de rocío de hasta {}°C: hidrátate y evita esfuerzos.",
                    v.round()
                )
            },
        ),
        r.rule(
            "humidity",
            "Humedad muy alta",
            &|i| h.humidity[i] > 80,
            &|i| h.humidity[i] as f64,
            false,
            &|v| {
                format!(
                    "Hasta {} %. Puede sentirse bochorno y formarse niebla.",
                    v.round()
                )
            },
        ),
        air,
    ]
    .into_iter()
    .flatten()
    .collect()
}
// Saffir-Simpson class from maximum sustained wind (km/h).
pub fn cyclone_class(wind_kmh: f64) -> String {
    if wind_kmh < 63.0 {
        "Depresión tropical".into()
    } else if wind_kmh < 119.0 {
        "Tormenta tropical".into()
    } else {
        format!(
            "Huracán categoría {}",
            [154.0, 178.0, 209.0, 252.0]
                .iter()
                .filter(|t| wind_kmh >= **t)
                .count()
                + 1
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Storm {
    pub name: Option<String>,
    pub alert: String,
    pub wind_kmh: Option<f64>,
    pub km: i32,
}

pub fn storm_alert(s: &Storm) -> String {
    let class = s
        .wind_kmh
        .filter(|w| *w > 0.0)
        .map_or("Ciclón tropical".to_string(), cyclone_class);
    let line = format!(
        "{class} {} a {} km de tu ubicación.",
        s.name.as_deref().unwrap_or(""),
        s.km
    );
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Notification text for rain start/end at the location, only within the next hour (web: rainAlert).
pub fn rain_alert(nc: Option<&Nowcast>) -> Option<String> {
    let nc = nc?;
    if nc.in_minutes == 0 {
        Some(format!(
            "Está lloviendo ({}). Debería terminar en ~{} min.",
            nc.intensity, nc.duration_minutes
        ))
    } else if nc.in_minutes <= 60 {
        Some(format!(
            "Lluvia {} en ~{} min, durante ~{} min.",
            nc.intensity, nc.in_minutes, nc.duration_minutes
        ))
    } else {
        None
    }
}

/// "Take an umbrella": first of the next 12 hours (from `start`) with a ≥ 50 % chance of ≥ 0.2 mm, as
/// (key, text) keyed per rain day so it goes out once (web: umbrellaAlert).
pub fn umbrella_alert(h: &Hourly, start: usize, now: &str) -> Option<(String, String)> {
    let i = (start..(start + 12).min(h.time.len()))
        .find(|&i| h.precipitation_probability[i] >= 50 && h.precipitation[i] >= 0.2)?;
    let at = &h.time[i];
    let chance = h.precipitation_probability[i];
    let cut = |s: &str, n: usize| s.get(..n).unwrap_or(s).to_string();
    let text = if cut(at, 13) == cut(now, 13) {
        format!("Lleva paraguas: es probable que llueva en tu zona en esta hora ({chance} %).")
    } else {
        let day = if cut(at, 10) == cut(now, 10) {
            "hoy"
        } else {
            "mañana"
        };
        format!(
            "Lleva paraguas: es probable que llueva en tu zona {day} hacia las {} ({chance} %).",
            at.get(11..16).unwrap_or("")
        )
    };
    Some((format!("umbrella@{}", cut(at, 10)), text))
}

// Notification text for rain on the ring of points around the location (web: nearbyAlert).
pub fn nearby_alert(points: &[(f64, f64)], km: u32) -> Option<String> {
    let wet: Vec<_> = points
        .iter()
        .filter(|(_, mm)| *mm >= 0.1)
        .map(|(bearing, _)| wind_dir(*bearing))
        .collect();
    (!wet.is_empty()).then(|| format!("Lluvia a {km} km al {} de tu ubicación.", wet.join(", ")))
}

// "2026-12-16" → "mié" (Sakamoto's day of week).
pub fn weekday_short(iso: &str) -> &'static str {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let p: Vec<i32> = iso[..10]
        .split('-')
        .map(|s| s.parse().unwrap_or(1))
        .collect();
    let (m, d) = (p[1], p[2]);
    let y = if m < 3 { p[0] - 1 } else { p[0] };
    let dow = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7);
    ["dom", "lun", "mar", "mié", "jue", "vie", "sáb"][dow as usize]
}

// Eight-point compass name for titles ("Oeste"), where the 16-point code (wind_dir) is too terse.
const DIR_NAMES: [&str; 8] = [
    "Norte", "Noreste", "Este", "Sureste", "Sur", "Suroeste", "Oeste", "Noroeste",
];
pub fn wind_name(deg: f64) -> &'static str {
    DIR_NAMES[((deg / 45.0).round() as i64).rem_euclid(8) as usize]
}

/// "Se siente más fresco/cálido" when feels-like differs from the air temperature by 2 °C or more.
pub fn feels_note(feels: f64, temp: f64) -> &'static str {
    match feels - temp {
        d if d <= -2.0 => "Se siente más fresco",
        d if d >= 2.0 => "Se siente más cálido",
        _ => "Igual que la real",
    }
}

/// Pressure trend from the value three hours ahead (hPa).
pub fn pressure_trend(now: f64, later: Option<f64>) -> Option<&'static str> {
    let d = later? - now;
    Some(if d > 1.0 {
        "Subiendo"
    } else if d < -1.0 {
        "Bajando"
    } else {
        "Estable"
    })
}

/// The sky behind the mascot. Same rules as web (weather.ts) and mobile (Settings.kt).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Backdrop {
    ClearDay,
    ClearNight,
    Cloudy,
    Fog,
    Rain,
    Storm,
    Snow,
}

/// What the penguin wears for the current weather.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mascot {
    pub backdrop: Backdrop,
    pub mask: bool,       // unhealthy air
    pub umbrella: bool,   // rain, drizzle, showers, storms
    pub sunglasses: bool, // clear daytime sky
    pub beanie: bool,     // cold or snow
    pub sleepy: bool,     // night without rain
}

pub fn backdrop(code: i32, is_day: bool) -> Backdrop {
    match code {
        0 | 1 if is_day => Backdrop::ClearDay,
        0 | 1 => Backdrop::ClearNight,
        45 | 48 => Backdrop::Fog,
        51..=67 | 80..=82 => Backdrop::Rain,
        71..=77 | 85 | 86 => Backdrop::Snow,
        95..=99 => Backdrop::Storm,
        _ => Backdrop::Cloudy,
    }
}

pub fn mascot(code: i32, is_day: bool, temp: f64, aqi: Option<i32>) -> Mascot {
    let b = backdrop(code, is_day);
    let wet = matches!(b, Backdrop::Rain | Backdrop::Storm);
    Mascot {
        backdrop: b,
        mask: aqi.unwrap_or(0) > 150,
        umbrella: wet,
        sunglasses: b == Backdrop::ClearDay,
        beanie: b == Backdrop::Snow || temp < 12.0,
        sleepy: !is_day && !wet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mascot_dresses_for_the_weather() {
        assert_eq!(backdrop(1, false), Backdrop::ClearNight);
        assert_eq!(backdrop(48, true), Backdrop::Fog);
        assert_eq!(backdrop(81, true), Backdrop::Rain);
        assert_eq!(backdrop(86, true), Backdrop::Snow);
        assert_eq!(backdrop(96, false), Backdrop::Storm);
        let sunny = mascot(0, true, 25.0, Some(40));
        assert!(sunny.sunglasses && !sunny.umbrella && !sunny.beanie && !sunny.mask);
        let wet = mascot(63, false, 10.0, Some(181));
        assert!(wet.umbrella && wet.beanie && wet.mask && !wet.sleepy);
        assert!(mascot(3, false, 18.0, None).sleepy);
    }

    #[test]
    fn gauge_captions() {
        assert_eq!(wind_name(270.0), "Oeste");
        assert_eq!(wind_name(350.0), "Norte");
        assert_eq!(wind_name(-45.0), "Noroeste");
        assert_eq!(feels_note(30.0, 26.0), "Se siente más cálido");
        assert_eq!(feels_note(17.0, 18.0), "Igual que la real");
        assert_eq!(pressure_trend(1012.0, Some(1010.0)), Some("Bajando"));
        assert_eq!(pressure_trend(1012.0, None), None);
    }

    #[test]
    fn rain_and_nearby_alerts_match_the_web() {
        let nc = |in_minutes, duration_minutes| Nowcast {
            in_minutes,
            duration_minutes,
            peak_mm_h: 3.0,
            intensity: "moderada",
        };
        assert_eq!(
            rain_alert(Some(&nc(0, 45))).as_deref(),
            Some("Está lloviendo (moderada). Debería terminar en ~45 min.")
        );
        assert_eq!(
            rain_alert(Some(&nc(30, 15))).as_deref(),
            Some("Lluvia moderada en ~30 min, durante ~15 min.")
        );
        assert_eq!(rain_alert(Some(&nc(75, 15))), None);
        assert_eq!(rain_alert(None), None);
        assert_eq!(
            nearby_alert(&[(0.0, 0.0), (90.0, 0.4), (180.0, 1.2)], 25).as_deref(),
            Some("Lluvia a 25 km al E, S de tu ubicación.")
        );
        assert_eq!(nearby_alert(&[(0.0, 0.05)], 25), None);
    }

    #[test]
    fn umbrella_matches_the_web() {
        // Same case as web/src/lib/weather.test.ts.
        let mut h = crate::model::mock_forecast().hourly;
        let n = h.time.len().min(48);
        h.time = (0..n)
            .map(|i| format!("2026-12-{}T{:02}:00", 16 + i / 24, i % 24))
            .collect();
        h.precipitation_probability = vec![10; n];
        h.precipitation = vec![0.0; n];
        for (i, p, mm) in [(14, 40, 1.0), (15, 60, 0.1), (17, 70, 0.6)] {
            h.precipitation_probability[i] = p;
            h.precipitation[i] = mm;
        }
        assert_eq!(
            umbrella_alert(&h, 10, "2026-12-16T10:15"),
            Some((
                "umbrella@2026-12-16".to_string(),
                "Lleva paraguas: es probable que llueva en tu zona hoy hacia las 17:00 (70 %)."
                    .to_string()
            ))
        );
        assert_eq!(umbrella_alert(&h, 0, "2026-12-16T00:00"), None);
    }

    #[test]
    fn nowcast_finds_next_rain_episode() {
        let t: Vec<String> = ["22:00", "22:15", "22:30", "22:45", "23:00"]
            .iter()
            .map(|h| format!("2026-12-15T{h}"))
            .collect();
        assert_eq!(nowcast(&t, &[0.0; 5], &t[0]), None);
        assert_eq!(
            nowcast(&t, &[0.0, 0.0, 0.5, 1.0, 0.0], "2026-12-15T22:10"),
            Some(Nowcast {
                in_minutes: 15,
                duration_minutes: 30,
                peak_mm_h: 4.0,
                intensity: "moderada"
            })
        );
    }

    #[test]
    fn night_icons_swap_day_for_night() {
        assert_eq!(sky(0, false).icon, "clear-night");
        assert_eq!(sky(61, false).icon, "partly-cloudy-night-rain");
        assert_eq!(sky(3, false).icon, "cloudy");
    }

    #[test]
    fn theme_switches_at_0700_and_1830() {
        assert_eq!(theme_at(6 * 60 + 59), Theme::Dark);
        assert_eq!(theme_at(7 * 60), Theme::Light);
        assert_eq!(theme_at(18 * 60 + 29), Theme::Light);
        assert_eq!(theme_at(18 * 60 + 30), Theme::Dark);
    }

    #[test]
    fn wind_dir_wraps() {
        assert_eq!(wind_dir(0.0), "N");
        assert_eq!(wind_dir(359.0), "N");
        assert_eq!(wind_dir(202.0), "SSO");
    }

    #[test]
    fn extreme_alerts_report_first_hour_and_worst_value() {
        let n = 4;
        let h = Hourly {
            time: ["12", "13", "14", "15"]
                .iter()
                .map(|x| format!("2026-12-16T{x}:00"))
                .collect(),
            temperature: vec![5.0, 2.0, -1.0, -3.0],
            apparent_temperature: vec![38.0, 41.0, 43.0, 30.0],
            precipitation: vec![0.0, 20.0, 30.0, 0.0],
            weather_code: vec![95, 96, 3, 0],
            wind_gusts: vec![20.0; n],
            uv_index: vec![2.0; n],
            ..Hourly::default()
        };
        let a = extreme_alerts(&h, 0, 24);
        let got: Vec<(&str, &str)> = a.iter().map(|x| (x.title, x.at.as_str())).collect();
        assert_eq!(
            got,
            [
                ("Tormenta con granizo", "2026-12-16T13:00"),
                ("Lluvia intensa", "2026-12-16T13:00"),
                ("Calor extremo", "2026-12-16T13:00"),
                ("Helada", "2026-12-16T14:00")
            ]
        );
        assert_eq!(a[1].detail, "Hasta 30 mm en una hora.");
        assert_eq!(a[3].detail, "Temperatura de hasta -3°C.");
        assert_eq!(
            extreme_alerts(&h, 3, 24)
                .iter()
                .map(|x| x.title)
                .collect::<Vec<_>>(),
            ["Helada"]
        );
    }

    #[test]
    fn health_alerts_match_the_web() {
        let n = 4;
        let h = Hourly {
            time: ["10", "11", "12", "13"]
                .iter()
                .map(|x| format!("2026-07-01T{x}:00"))
                .collect(),
            temperature: vec![25.0; n],
            apparent_temperature: vec![25.0; n],
            precipitation: vec![0.0, 12.0, 3.0, 0.0],
            weather_code: vec![0; n],
            wind_gusts: vec![10.0; n],
            uv_index: vec![5.0, 9.0, 10.4, 7.0],
            wind_speed: vec![10.0, 10.0, 10.0, 55.0],
            visibility: vec![20000.0, 800.0, 420.0, 20000.0],
            dew_point: vec![18.0; n],
            humidity: vec![70; n],
            ..Hourly::default()
        };
        let a = health_alerts(&h, 0, Some(160), 24);
        let got: Vec<(&str, &str)> = a.iter().map(|x| (x.kind, x.at.as_str())).collect();
        assert_eq!(
            got,
            [
                ("uv", "2026-07-01T11:00"),
                ("wind", "2026-07-01T13:00"),
                ("visibility", "2026-07-01T11:00"),
                ("rain", "2026-07-01T11:00"),
                ("air", "2026-07-01T10:00")
            ]
        );
        assert!(a[0].detail.contains("Hasta 10."));
        assert!(a[2].detail.contains("menos de 400 m"));
        assert!(a[4].detail.starts_with("ICA 160, dañino."));
        assert!(
            !health_alerts(&h, 0, Some(90), 24)
                .iter()
                .any(|x| x.kind == "air")
        );
    }

    #[test]
    fn cyclone_classes() {
        assert_eq!(cyclone_class(50.0), "Depresión tropical");
        assert_eq!(cyclone_class(100.0), "Tormenta tropical");
        assert_eq!(cyclone_class(130.0), "Huracán categoría 1");
        assert_eq!(cyclone_class(260.0), "Huracán categoría 5");
        let s = Storm {
            name: None,
            alert: "Green".into(),
            wind_kmh: None,
            km: 300,
        };
        assert_eq!(storm_alert(&s), "Ciclón tropical a 300 km de tu ubicación.");
        assert_eq!(
            storm_alert(&Storm {
                name: Some("Erick".into()),
                wind_kmh: Some(130.0),
                ..s
            }),
            "Huracán categoría 1 Erick a 300 km de tu ubicación."
        );
    }

    #[test]
    fn weekday_short_matches_calendar() {
        assert_eq!(weekday_short("2026-12-16"), "mié");
        assert_eq!(weekday_short("2027-01-01"), "vie");
        assert_eq!(weekday_short("2024-03-03"), "dom");
    }
}
