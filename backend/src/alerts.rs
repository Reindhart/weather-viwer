//! Alert rules for Web Push, on Open-Meteo's JSON as the backend fetches it. Port of web/src/lib/weather.ts
//! (extremeAlerts, healthAlerts, nowcast, rainAlert, nearbyAlert, stormAlert): a fourth copy, with the same
//! thresholds and texts as web, mobile (Weather.kt) and desktop (weather.rs). Change them together.

use serde_json::Value;

/// One notification: `key` dedups it (and is the notification tag, as in the web's notify.ts `send`).
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub key: String,
    pub body: String,
}

fn col(h: &Value, name: &str) -> Vec<f64> {
    h[name].as_array().map_or(vec![], |a| {
        a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()
    })
}

fn times(v: &Value) -> Vec<String> {
    v["time"].as_array().map_or(vec![], |a| {
        a.iter()
            .map(|t| t.as_str().unwrap_or("").to_string())
            .collect()
    })
}

// "2026-12-16T15:00" → "ahora" / "hoy 15:00" / "mañana 15:00", relative to the forecast's current time.
fn when(at: &str, now: &str) -> String {
    let cut = |s: &str, n: usize| s.get(..n).unwrap_or(s).to_string();
    if cut(at, 13) == cut(now, 13) {
        return "ahora".into();
    }
    let day = if cut(at, 10) == cut(now, 10) {
        "hoy"
    } else {
        "mañana"
    };
    format!("{day} {}", at.get(11..16).unwrap_or(""))
}

fn aqi_label(aqi: f64) -> &'static str {
    match aqi {
        a if a <= 50.0 => "bueno",
        a if a <= 100.0 => "moderado",
        a if a <= 150.0 => "dañino para grupos sensibles",
        a if a <= 200.0 => "dañino",
        a if a <= 300.0 => "muy dañino",
        _ => "peligroso",
    }
}

/// A threshold rule: column, hit test, whether the worst value is the lowest, and the detail text.
struct Rule {
    id: &'static str,
    title: &'static str,
    column: &'static str,
    hit: fn(f64) -> bool,
    min: bool,
    detail: fn(f64) -> String,
}

const EXTREME: [Rule; 7] = [
    Rule {
        id: "hail",
        title: "Tormenta con granizo",
        column: "weather_code",
        hit: |c| c == 96.0 || c == 99.0,
        min: false,
        detail: |_| "Posible granizo y actividad eléctrica.".into(),
    },
    Rule {
        id: "storm",
        title: "Tormenta eléctrica",
        column: "weather_code",
        hit: |c| c == 95.0,
        min: false,
        detail: |_| "Rayos y lluvia fuerte posibles.".into(),
    },
    Rule {
        id: "rain",
        title: "Lluvia intensa",
        column: "precipitation",
        hit: |v| v >= 15.0,
        min: false,
        detail: |v| format!("Hasta {} mm en una hora.", v.round()),
    },
    Rule {
        id: "wind",
        title: "Rachas fuertes",
        column: "wind_gusts_10m",
        hit: |v| v >= 70.0,
        min: false,
        detail: |v| format!("Rachas de hasta {} km/h.", v.round()),
    },
    Rule {
        id: "heat",
        title: "Calor extremo",
        column: "apparent_temperature",
        hit: |v| v >= 40.0,
        min: false,
        detail: |v| format!("Sensación térmica de hasta {}°C.", v.round()),
    },
    Rule {
        id: "frost",
        title: "Helada",
        column: "temperature_2m",
        hit: |v| v <= 0.0,
        min: true,
        detail: |v| format!("Temperatura de hasta {}°C.", v.round()),
    },
    Rule {
        id: "uv",
        title: "Radiación UV extrema",
        column: "uv_index",
        hit: |v| v >= 11.0,
        min: false,
        detail: |v| {
            format!(
                "Índice UV de hasta {}. Evita el sol al mediodía.",
                v.round()
            )
        },
    },
];

// Same order as HEALTH_IDS in the other ports; "air" is handled apart (current value only).
const HEALTH: [Rule; 6] = [
    Rule {
        id: "uv",
        title: "Índice UV muy alto",
        column: "uv_index",
        hit: |v| v >= 8.0,
        min: false,
        detail: |v| {
            format!(
                "Hasta {}. Usa protector solar y evita el sol de 11 a 16 h.",
                v.round()
            )
        },
    },
    Rule {
        id: "wind",
        title: "Viento muy fuerte",
        column: "wind_speed_10m",
        hit: |v| v >= 50.0,
        min: false,
        detail: |v| format!("Viento sostenido de hasta {} km/h.", v.round()),
    },
    Rule {
        id: "visibility",
        title: "Baja visibilidad",
        column: "visibility",
        hit: |v| v < 1000.0,
        min: true,
        detail: |v| {
            format!(
                "Niebla: se ve a menos de {} m. Maneja con precaución.",
                ((v / 50.0).round() * 50.0).max(50.0)
            )
        },
    },
    Rule {
        id: "rain",
        title: "Precipitación fuerte",
        column: "precipitation",
        hit: |v| v >= 10.0,
        min: false,
        detail: |v| {
            format!(
                "Hasta {} mm en una hora; posibles encharcamientos.",
                v.round()
            )
        },
    },
    Rule {
        id: "dew",
        title: "Bochorno opresivo",
        column: "dew_point_2m",
        hit: |v| v >= 24.0,
        min: false,
        detail: |v| {
            format!(
                "Punto de rocío de hasta {}°C: hidrátate y evita esfuerzos.",
                v.round()
            )
        },
    },
    Rule {
        id: "humidity",
        title: "Humedad muy alta",
        column: "relative_humidity_2m",
        hit: |v| v > 80.0,
        min: false,
        detail: |v| {
            format!(
                "Hasta {} %. Puede sentirse bochorno y formarse niebla.",
                v.round()
            )
        },
    },
];

/// The next 24 hourly slots from the current hour, as the web picks them.
struct Window<'a> {
    hourly: &'a Value,
    time: Vec<String>,
    idx: Vec<usize>,
    now: String,
}

impl<'a> Window<'a> {
    fn new(forecast: &'a Value) -> Self {
        let hourly = &forecast["hourly"];
        let time = times(hourly);
        let now = forecast["current"]["time"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let start = time
            .iter()
            .position(|t| t.get(..13) == now.get(..13))
            .unwrap_or(0);
        let idx = (start..(start + 24).min(time.len())).collect();
        Window {
            hourly,
            time,
            idx,
            now,
        }
    }

    // First hour the rule hits and its worst value → "Title, hoy 15:00. Detail", keyed `{prefix}{id}@{day}`.
    fn check(&self, r: &Rule, prefix: &str) -> Option<Alert> {
        let v = col(self.hourly, r.column);
        let hits: Vec<usize> = self
            .idx
            .iter()
            .copied()
            .filter(|&i| v.get(i).is_some_and(|x| (r.hit)(*x)))
            .collect();
        let at = &self.time[*hits.first()?];
        let vals = hits.iter().map(|&i| v[i]);
        let worst = if r.min {
            vals.fold(f64::INFINITY, f64::min)
        } else {
            vals.fold(f64::NEG_INFINITY, f64::max)
        };
        Some(Alert {
            key: format!("{prefix}{}@{}", r.id, at.get(..10).unwrap_or("")),
            body: format!(
                "{}, {}. {}",
                r.title,
                when(at, &self.now),
                (r.detail)(worst)
            ),
        })
    }
}

/// Extreme-weather alerts (the "extreme" switch). Hail hides the plain thunderstorm.
pub fn extreme(forecast: &Value) -> Vec<Alert> {
    let w = Window::new(forecast);
    let mut out: Vec<Alert> = EXTREME.iter().filter_map(|r| w.check(r, "")).collect();
    if out.iter().any(|a| a.key.starts_with("hail@")) {
        out.retain(|a| !a.key.starts_with("storm@"));
    }
    out
}

/// Health alerts for the switched-on `ids` (HEALTH_IDS); air uses the current AQI only.
pub fn health(forecast: &Value, aqi: Option<f64>, ids: &[String]) -> Vec<Alert> {
    let w = Window::new(forecast);
    let on = |id: &str| ids.iter().any(|k| k == id);
    let mut out: Vec<Alert> = HEALTH
        .iter()
        .filter(|r| on(r.id))
        .filter_map(|r| w.check(r, "health:"))
        .collect();
    if let (true, Some(a), Some(&i)) = (on("air"), aqi.filter(|a| *a > 100.0), w.idx.first()) {
        let at = &w.time[i];
        out.push(Alert {
            key: format!("health:air@{}", at.get(..10).unwrap_or("")),
            body: format!(
                "Mala calidad del aire, {}. ICA {}, {}. Reduce la actividad al aire libre, sobre todo si eres sensible.",
                when(at, &w.now),
                a.round(),
                aqi_label(a)
            ),
        });
    }
    out
}

/// "Take an umbrella": first of the next 12 hours with a ≥ 50 % chance of ≥ 0.2 mm, keyed per rain day so it
/// goes out once (web: umbrellaAlert).
pub fn umbrella(forecast: &Value) -> Option<Alert> {
    let w = Window::new(forecast);
    let p = col(w.hourly, "precipitation_probability");
    let mm = col(w.hourly, "precipitation");
    let i =
        w.idx.iter().take(12).copied().find(|&i| {
            p.get(i).is_some_and(|v| *v >= 50.0) && mm.get(i).is_some_and(|v| *v >= 0.2)
        })?;
    let at = &w.time[i];
    let chance = p[i].round();
    let body = if at.get(..13) == w.now.get(..13) {
        format!("Lleva paraguas: es probable que llueva en tu zona en esta hora ({chance} %).")
    } else {
        let day = if at.get(..10) == w.now.get(..10) {
            "hoy"
        } else {
            "mañana"
        };
        format!(
            "Lleva paraguas: es probable que llueva en tu zona {day} hacia las {} ({chance} %).",
            at.get(11..16).unwrap_or("")
        )
    };
    Some(Alert {
        key: format!("umbrella@{}", at.get(..10).unwrap_or("")),
        body,
    })
}

/// Rain starting or ending at the cell within the next hour (minutely_15 nowcast; web: rainAlert).
pub fn rain(forecast: &Value) -> Option<Alert> {
    let m = &forecast["minutely_15"];
    let (time, mm) = (times(m), col(m, "precipitation"));
    let now = forecast["current"]["time"].as_str().unwrap_or("");
    let now16 = now.get(..16).unwrap_or(now);
    let start = time.iter().position(|t| t.as_str() >= now16).unwrap_or(0);
    let slots = &mm[start.min(mm.len())..];
    let first = slots.iter().position(|v| *v >= 0.1)?;
    let end = first + slots[first..].iter().take_while(|v| **v >= 0.1).count();
    let peak = slots[first..end].iter().copied().fold(0.0, f64::max) * 4.0;
    let intensity = if peak < 2.5 {
        "ligera"
    } else if peak < 7.6 {
        "moderada"
    } else {
        "fuerte"
    };
    let (inn, dur) = (first * 15, (end - first) * 15);
    let (key, body) = if inn == 0 {
        (
            "rain:now",
            format!("Está lloviendo ({intensity}). Debería terminar en ~{dur} min."),
        )
    } else if inn <= 60 {
        (
            "rain:soon",
            format!("Lluvia {intensity} en ~{inn} min, durante ~{dur} min."),
        )
    } else {
        return None;
    };
    Some(Alert {
        key: key.into(),
        body,
    })
}

const DIRS: [&str; 16] = [
    "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSO", "SO", "OSO", "O", "ONO", "NO",
    "NNO",
];

/// Rain on the ring of (bearing, mm) points `km` around the cell (web: nearbyAlert).
pub fn nearby(points: &[(f64, f64)], km: i16) -> Option<Alert> {
    let wet: Vec<&str> = points
        .iter()
        .filter(|(_, mm)| *mm >= 0.1)
        .map(|(b, _)| DIRS[((b / 22.5).round() as usize) % 16])
        .collect();
    (!wet.is_empty()).then(|| Alert {
        key: "nearby".into(),
        body: format!("Lluvia a {km} km al {} de tu ubicación.", wet.join(", ")),
    })
}

// Saffir-Simpson class from maximum sustained wind (km/h).
fn cyclone_class(wind: f64) -> String {
    if wind < 63.0 {
        "Depresión tropical".into()
    } else if wind < 119.0 {
        "Tormenta tropical".into()
    } else {
        let cat = [154.0, 178.0, 209.0, 252.0]
            .iter()
            .filter(|t| wind >= **t)
            .count()
            + 1;
        format!("Huracán categoría {cat}")
    }
}

/// One alert per cyclone from `near_storms` ({ name, wind_kmh, km }) (web: stormAlert).
pub fn storms(near: &[Value]) -> Vec<Alert> {
    near.iter()
        .map(|s| {
            let name = s["name"].as_str().unwrap_or("");
            let class = s["wind_kmh"]
                .as_f64()
                .filter(|w| *w > 0.0)
                .map_or("Ciclón tropical".to_string(), cyclone_class);
            let line = format!(
                "{class} {name} a {} km de tu ubicación.",
                s["km"].as_f64().unwrap_or(0.0)
            );
            Alert {
                key: format!("storm:{name}"),
                body: line.split_whitespace().collect::<Vec<_>>().join(" "),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn forecast(n: usize) -> Value {
        let time: Vec<String> = (0..n)
            .map(|i| format!("2026-12-{:02}T{:02}:00", 16 + i / 24, i % 24))
            .collect();
        json!({
            "current": { "time": "2026-12-16T10:15" },
            "hourly": {
                "time": time,
                "weather_code": vec![3; n],
                "precipitation": vec![0.0; n],
                "wind_gusts_10m": vec![20.0; n],
                "apparent_temperature": vec![20.0; n],
                "temperature_2m": vec![20.0; n],
                "uv_index": vec![2.0; n],
                "wind_speed_10m": vec![10.0; n],
                "visibility": vec![20000.0; n],
                "dew_point_2m": vec![10.0; n],
                "relative_humidity_2m": vec![50; n],
            }
        })
    }

    #[test]
    fn calm_weather_raises_nothing() {
        let f = forecast(48);
        assert!(extreme(&f).is_empty());
        let all: Vec<String> = ["uv", "wind", "visibility", "rain", "dew", "humidity", "air"]
            .map(String::from)
            .into();
        assert!(health(&f, Some(40.0), &all).is_empty());
    }

    #[test]
    fn rules_match_the_web_texts_and_keys() {
        let mut f = forecast(48);
        f["hourly"]["weather_code"][12] = json!(99);
        f["hourly"]["weather_code"][13] = json!(95);
        f["hourly"]["uv_index"][13] = json!(11.4);
        f["hourly"]["uv_index"][14] = json!(9.0);
        f["hourly"]["visibility"][30] = json!(420.0);
        // Before the current hour (10:00): ignored.
        f["hourly"]["temperature_2m"][3] = json!(-2.0);
        let e = extreme(&f);
        assert_eq!(
            e,
            [
                Alert {
                    key: "hail@2026-12-16".into(),
                    body: "Tormenta con granizo, hoy 12:00. Posible granizo y actividad eléctrica."
                        .into()
                },
                Alert {
                    key: "uv@2026-12-16".into(),
                    body: "Radiación UV extrema, hoy 13:00. Índice UV de hasta 11. Evita el sol al mediodía.".into()
                },
            ]
        );
        let ids = ["uv", "visibility", "air"].map(String::from);
        let h = health(&f, Some(156.0), &ids);
        assert_eq!(h[0].key, "health:uv@2026-12-16");
        assert_eq!(
            h[1].body,
            "Baja visibilidad, mañana 06:00. Niebla: se ve a menos de 400 m. Maneja con precaución."
        );
        assert_eq!(
            h[2].body,
            "Mala calidad del aire, ahora. ICA 156, dañino. Reduce la actividad al aire libre, sobre todo si eres sensible."
        );
        // Switched-off kinds stay quiet.
        assert!(health(&f, Some(156.0), &["dew".into()]).is_empty());
    }

    #[test]
    fn umbrella_names_the_first_likely_hour() {
        let mut f = forecast(48);
        f["hourly"]["precipitation_probability"] = json!(vec![10; 48]);
        assert_eq!(umbrella(&f), None);
        // 40 % with rain, then 60 % with a trace, then 70 % with rain: the last one counts.
        f["hourly"]["precipitation_probability"][14] = json!(40);
        f["hourly"]["precipitation"][14] = json!(1.0);
        f["hourly"]["precipitation_probability"][15] = json!(60);
        f["hourly"]["precipitation"][15] = json!(0.1);
        f["hourly"]["precipitation_probability"][17] = json!(70);
        f["hourly"]["precipitation"][17] = json!(0.6);
        assert_eq!(
            umbrella(&f).unwrap(),
            Alert {
                key: "umbrella@2026-12-16".into(),
                body:
                    "Lleva paraguas: es probable que llueva en tu zona hoy hacia las 17:00 (70 %)."
                        .into()
            }
        );
        // Beyond the next 12 hours: not yet.
        let mut g = forecast(48);
        g["hourly"]["precipitation_probability"] = json!(vec![10; 48]);
        g["hourly"]["precipitation_probability"][23] = json!(90);
        g["hourly"]["precipitation"][23] = json!(3.0);
        assert_eq!(umbrella(&g), None);
        g["hourly"]["precipitation_probability"][10] = json!(55);
        g["hourly"]["precipitation"][10] = json!(0.4);
        assert_eq!(
            umbrella(&g).unwrap().body,
            "Lleva paraguas: es probable que llueva en tu zona en esta hora (55 %)."
        );
    }

    #[test]
    fn rain_nowcast_within_the_hour() {
        let time: Vec<String> = (0..12)
            .map(|i| format!("2026-12-16T{:02}:{:02}", 10 + i / 4, i % 4 * 15))
            .collect();
        let mut mm = vec![0.0; 12];
        mm[2] = 0.3;
        mm[3] = 1.0;
        let f = json!({ "current": { "time": "2026-12-16T10:00" }, "minutely_15": { "time": time, "precipitation": mm } });
        assert_eq!(
            rain(&f).unwrap(),
            Alert {
                key: "rain:soon".into(),
                body: "Lluvia moderada en ~30 min, durante ~30 min.".into()
            }
        );
        let dry = json!({ "current": { "time": "2026-12-16T10:00" }, "minutely_15": { "time": time, "precipitation": vec![0.0; 12] } });
        assert_eq!(rain(&dry), None);
    }

    #[test]
    fn ring_and_cyclones() {
        let a = nearby(&[(0.0, 0.0), (90.0, 0.4), (180.0, 1.0)], 25).unwrap();
        assert_eq!(a.body, "Lluvia a 25 km al E, S de tu ubicación.");
        assert_eq!(nearby(&[(0.0, 0.0)], 25), None);
        let s = storms(&[json!({ "name": "BERTRAND", "wind_kmh": 160.0, "km": 420.0 })]);
        assert_eq!(s[0].key, "storm:BERTRAND");
        assert_eq!(
            s[0].body,
            "Huracán categoría 2 BERTRAND a 420 km de tu ubicación."
        );
    }
}
