use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, Method, StatusCode, header},
    response::IntoResponse,
    routing::get,
};

mod alerts;
mod push;
use redis::{AsyncCommands, aio::ConnectionManager};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::cors::{AllowOrigin, CorsLayer};

// "https://a.com, https://b.com/" → exact origins (scheme + host [+ port], no path); malformed entries are skipped.
fn cors_origins(raw: &str) -> Vec<HeaderValue> {
    raw.split(',')
        .map(|o| o.trim().trim_end_matches('/'))
        .filter(|o| !o.is_empty())
        .filter_map(|o| {
            let ok = (o.starts_with("https://") || o.starts_with("http://"))
                && !o.split_once("://").unwrap().1.contains('/');
            if !ok {
                tracing::warn!("CORS_ORIGINS: origen inválido ignorado: {o}");
                return None;
            }
            HeaderValue::from_str(o).ok()
        })
        .collect()
}

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    redis: Option<ConnectionManager>,
    mem: Arc<Mutex<MemCache>>,
    owm_key: Option<String>,
    db: Option<sqlx::PgPool>,
    vapid_public: Option<String>,
    fcm: Option<Arc<push::Fcm>>,
}

// In-process cache in front of Redis: hot keys stop costing Redis bandwidth (Upstash free tier: 10 GB/month).
const MEM_CAP: usize = 48 * 1024 * 1024;
// How long a value read back from Redis stays in memory (its real TTL is not fetched).
const MEM_FROM_REDIS: Duration = Duration::from_secs(60);

#[derive(Default)]
struct MemCache {
    map: HashMap<String, (Instant, Arc<[u8]>)>,
    bytes: usize,
}

impl MemCache {
    fn get(&mut self, key: &str) -> Option<Arc<[u8]>> {
        let (until, value) = self.map.get(key)?;
        if *until > Instant::now() {
            return Some(value.clone());
        }
        self.remove(key);
        None
    }

    fn put(&mut self, key: &str, value: Arc<[u8]>, ttl: Duration) {
        if value.len() > MEM_CAP / 8 {
            return;
        }
        self.remove(key);
        self.bytes += value.len();
        self.map
            .insert(key.to_string(), (Instant::now() + ttl, value));
        if self.bytes > MEM_CAP {
            // Drop the entries closest to expiring until back under 3/4 of the cap.
            let mut by_expiry: Vec<(Instant, String)> =
                self.map.iter().map(|(k, (t, _))| (*t, k.clone())).collect();
            by_expiry.sort();
            for (_, k) in by_expiry {
                if self.bytes <= MEM_CAP * 3 / 4 {
                    break;
                }
                self.remove(&k);
            }
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some((_, v)) = self.map.remove(key) {
            self.bytes -= v.len();
        }
    }
}

#[derive(Deserialize)]
struct Coords {
    lat: f64,
    lon: f64,
}

type ApiError = (StatusCode, String);

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
const GEOCODE_URL: &str = "https://nominatim.openstreetmap.org/reverse";
const PLACES_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const PLACES_TTL: u64 = 86_400;

const CURRENT: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,cloud_cover,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,visibility,dew_point_2m,uv_index";
const HOURLY: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,precipitation_probability,precipitation,weather_code,visibility,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,dew_point_2m,is_day";
const DAILY: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,sunrise,sunset,daylight_duration,uv_index_max,wind_speed_10m_max,wind_gusts_10m_max,wind_direction_10m_dominant,relative_humidity_2m_mean";
const MINUTELY: &str = "precipitation,weather_code";
const AIR_CURRENT: &str =
    "us_aqi,pm2_5,pm10,ozone,nitrogen_dioxide,carbon_monoxide,sulphur_dioxide";

// OpenWeather free "Weather Maps 1.0" layers. Rain comes from RainViewer (real radar), so precipitation_new is not offered.
const OWM_LAYERS: [&str; 4] = ["clouds_new", "temp_new", "wind_new", "pressure_new"];
const WEATHER_TTL: u64 = 600;
const TILE_TTL: u64 = 900;

async fn cache_get(state: &AppState, key: &str) -> Option<Vec<u8>> {
    if let Some(hit) = state.mem.lock().unwrap().get(key) {
        return Some(hit.to_vec());
    }
    let mut con = state.redis.clone()?;
    let hit: Vec<u8> = con
        .get(key)
        .await
        .inspect_err(|e| tracing::warn!("redis get: {e}"))
        .ok()
        .flatten()?;
    state
        .mem
        .lock()
        .unwrap()
        .put(key, hit.as_slice().into(), MEM_FROM_REDIS);
    Some(hit)
}

// `shared: false` keeps the value in this process only (big, short-lived things like map tiles).
async fn cache_set(state: &AppState, key: &str, value: &[u8], ttl: u64) {
    cache_put(state, key, value, ttl, true).await
}

async fn cache_put(state: &AppState, key: &str, value: &[u8], ttl: u64, shared: bool) {
    state
        .mem
        .lock()
        .unwrap()
        .put(key, value.into(), Duration::from_secs(ttl));
    if !shared {
        return;
    }
    if let Some(mut con) = state.redis.clone() {
        let _: Result<(), _> = con
            .set_ex(key, value, ttl)
            .await
            .inspect_err(|e| tracing::warn!("redis set: {e}"));
    }
}

async fn fetch_json(
    http: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
) -> Result<Value, reqwest::Error> {
    http.get(url)
        .query(query)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
}

// "Colonia, Ciudad" from an OSM address, e.g. "Los Belenes, Zapopan".
fn place_name(geo: &Value) -> Option<String> {
    let a = &geo["address"];
    let pick = |keys: &[&str]| keys.iter().find_map(|k| a[*k].as_str());
    let local = pick(&["neighbourhood", "suburb", "quarter", "village", "town"]);
    let city = pick(&["city", "town", "municipality", "state"]);
    match (local, city) {
        (Some(l), Some(c)) if l != c => Some(format!("{l}, {c}")),
        (l, c) => l.or(c).map(str::to_string),
    }
}

// shortcut: passes Open-Meteo JSON through as-is; define own DTOs before the native clients consume it.
async fn weather(
    State(state): State<AppState>,
    Query(Coords { lat, lon }): Query<Coords>,
) -> Result<impl IntoResponse, ApiError> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err((StatusCode::BAD_REQUEST, "lat/lon fuera de rango".into()));
    }
    // ~1 km grid: nearby users share the cache entry.
    let (lat, lon) = ((lat * 100.0).round() / 100.0, (lon * 100.0).round() / 100.0);
    let key = format!("weather:{lat}:{lon}");
    if let Some(hit) = cache_get(&state, &key).await {
        return Ok(([(header::CONTENT_TYPE, "application/json")], hit));
    }

    let base = [
        ("latitude", lat.to_string()),
        ("longitude", lon.to_string()),
        ("timezone", "auto".to_string()),
    ];
    let mut forecast_q = base.to_vec();
    forecast_q.extend([
        ("current", CURRENT.to_string()),
        ("hourly", HOURLY.to_string()),
        ("daily", DAILY.to_string()),
        ("minutely_15", MINUTELY.to_string()),
        ("forecast_days", "10".to_string()),
        ("forecast_minutely_15", "12".to_string()),
    ]);
    let mut air_q = base.to_vec();
    air_q.push(("current", AIR_CURRENT.to_string()));
    let geo_q = [
        ("lat", lat.to_string()),
        ("lon", lon.to_string()),
        ("format", "jsonv2".to_string()),
        ("zoom", "16".to_string()),
        ("accept-language", "es".to_string()),
    ];

    let (forecast, air, geo) = tokio::join!(
        fetch_json(&state.http, FORECAST_URL, &forecast_q),
        fetch_json(&state.http, AIR_URL, &air_q),
        fetch_json(&state.http, GEOCODE_URL, &geo_q),
    );
    let forecast = forecast.map_err(|e| {
        tracing::error!("open-meteo forecast: {e}");
        (
            StatusCode::BAD_GATEWAY,
            "proveedor de pronóstico no disponible".to_string(),
        )
    })?;
    // Air quality and place name are optional: the page still works without them.
    let air = air
        .inspect_err(|e| tracing::warn!("open-meteo air: {e}"))
        .ok();
    let place = geo
        .inspect_err(|e| tracing::warn!("nominatim: {e}"))
        .ok()
        .as_ref()
        .and_then(place_name);

    let body =
        serde_json::to_vec(&json!({ "forecast": forecast, "air_quality": air, "place": place }))
            .unwrap();
    cache_set(&state, &key, &body, WEATHER_TTL).await;
    Ok(([(header::CONTENT_TYPE, "application/json")], body))
}

// Proxies OpenWeather tiles so the API key never reaches the browser, and caches them to stay inside the free quota.
async fn owm_tile(
    State(state): State<AppState>,
    Path((layer, z, x, y)): Path<(String, u32, u32, String)>,
) -> Result<impl IntoResponse, ApiError> {
    let y: u32 = y
        .trim_end_matches(".png")
        .parse()
        .map_err(|_| (StatusCode::BAD_REQUEST, "y inválido".to_string()))?;
    if !OWM_LAYERS.contains(&layer.as_str()) || z > 12 || x >= 1 << z || y >= 1 << z {
        return Err((StatusCode::BAD_REQUEST, "tile inválido".into()));
    }
    let key = format!("owm:{layer}:{z}:{x}:{y}");
    let png = match cache_get(&state, &key).await {
        Some(hit) => hit,
        None => {
            let appid = state.owm_key.as_deref().ok_or((
                StatusCode::SERVICE_UNAVAILABLE,
                "OPENWEATHER_API_KEY no configurada".to_string(),
            ))?;
            let url = format!("https://tile.openweathermap.org/map/{layer}/{z}/{x}/{y}.png");
            let res = state
                .http
                .get(url)
                .query(&[("appid", appid)])
                .send()
                .await
                .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;
            if !res.status().is_success() {
                tracing::warn!("openweather tile {}: {}", res.status(), key);
                return Err((
                    StatusCode::BAD_GATEWAY,
                    format!("openweather {}", res.status()),
                ));
            }
            let bytes = res
                .bytes()
                .await
                .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?
                .to_vec();
            // Tiles are ~45 KB each and a pan loads dozens: keeping them out of Redis saves most of its bandwidth.
            // shortcut: per-process only, so each instance refetches from OpenWeather; share via Redis if scaled out.
            cache_put(&state, &key, &bytes, TILE_TTL, false).await;
            bytes
        }
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=900"),
        ],
        png,
    ))
}

#[derive(Deserialize)]
struct NearbyQuery {
    lat: f64,
    lon: f64,
    km: u32,
}

// Point at `km` from (lat, lon) along `bearing` degrees (spherical Earth).
fn destination(lat: f64, lon: f64, bearing: f64, km: f64) -> (f64, f64) {
    let (lat1, lon1, brg, d) = (
        lat.to_radians(),
        lon.to_radians(),
        bearing.to_radians(),
        km / 6371.0,
    );
    let lat2 = (lat1.sin() * d.cos() + lat1.cos() * d.sin() * brg.cos()).asin();
    let lon2 = lon1 + (brg.sin() * d.sin() * lat1.cos()).atan2(d.cos() - lat1.sin() * lat2.sin());
    (
        (lat2.to_degrees() * 100.0).round() / 100.0,
        (lon2.to_degrees() * 100.0).round() / 100.0,
    )
}

#[derive(Deserialize)]
struct PlacesQuery {
    q: String,
}

// Open-Meteo geocoding (GeoNames) → [{ name, detail, lat, lon }], e.g. "Zapopan" / "Estado de Jalisco, México".
fn places_list(raw: &Value) -> Vec<Value> {
    raw["results"].as_array().map_or(vec![], |list| {
        list.iter()
            .filter_map(|r| {
                let detail: Vec<&str> = ["admin1", "country"]
                    .iter()
                    .filter_map(|k| r[*k].as_str())
                    .collect();
                Some(json!({
                    "name": r["name"].as_str()?,
                    "detail": detail.join(", "),
                    "lat": r["latitude"].as_f64()?,
                    "lon": r["longitude"].as_f64()?,
                }))
            })
            .collect()
    })
}

// Place search for clients without geolocation (desktop).
async fn places(
    State(state): State<AppState>,
    Query(PlacesQuery { q }): Query<PlacesQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let q = q.trim().to_lowercase();
    if !(2..=80).contains(&q.chars().count()) {
        return Err((
            StatusCode::BAD_REQUEST,
            "la búsqueda debe tener entre 2 y 80 caracteres".into(),
        ));
    }
    let key = format!("places:{q}");
    if let Some(hit) = cache_get(&state, &key).await {
        return Ok(([(header::CONTENT_TYPE, "application/json")], hit));
    }
    let query = [
        ("name", q.clone()),
        ("count", "6".to_string()),
        ("language", "es".to_string()),
        ("format", "json".to_string()),
    ];
    let raw = fetch_json(&state.http, PLACES_URL, &query)
        .await
        .map_err(|e| {
            tracing::error!("open-meteo geocoding: {e}");
            (
                StatusCode::BAD_GATEWAY,
                "buscador de lugares no disponible".to_string(),
            )
        })?;
    let body = serde_json::to_vec(&json!({ "places": places_list(&raw) })).unwrap();
    cache_set(&state, &key, &body, PLACES_TTL).await;
    Ok(([(header::CONTENT_TYPE, "application/json")], body))
}

// Current precipitation on a ring of 8 points around the user, for "rain within radius" alerts.
async fn nearby(
    State(state): State<AppState>,
    Query(NearbyQuery { lat, lon, km }): Query<NearbyQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lon)
        || ![10, 25, 50].contains(&km)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "parámetros inválidos (km: 10, 25 o 50)".into(),
        ));
    }
    let body = nearby_json(&state, lat, lon, km).await?;
    Ok(([(header::CONTENT_TYPE, "application/json")], body))
}

// The ring's JSON for (lat, lon) and `km`, from cache when fresh (also used by the push sender).
async fn nearby_json(state: &AppState, lat: f64, lon: f64, km: u32) -> Result<Vec<u8>, ApiError> {
    let (lat, lon) = ((lat * 100.0).round() / 100.0, (lon * 100.0).round() / 100.0);
    let key = format!("nearby:{lat}:{lon}:{km}");
    if let Some(hit) = cache_get(state, &key).await {
        return Ok(hit);
    }
    let bearings: Vec<f64> = (0..8).map(|i| i as f64 * 45.0).collect();
    let points: Vec<(f64, f64)> = bearings
        .iter()
        .map(|b| destination(lat, lon, *b, km as f64))
        .collect();
    let join = |f: fn(&(f64, f64)) -> f64| {
        points
            .iter()
            .map(|p| f(p).to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let q = [
        ("latitude", join(|p| p.0)),
        ("longitude", join(|p| p.1)),
        ("current", "precipitation".to_string()),
    ];
    let res = fetch_json(&state.http, FORECAST_URL, &q)
        .await
        .map_err(|e| {
            tracing::error!("open-meteo nearby: {e}");
            (
                StatusCode::BAD_GATEWAY,
                "proveedor no disponible".to_string(),
            )
        })?;
    // Multi-location requests return an array, one entry per point, in order.
    let mm: Vec<f64> = res
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| r["current"]["precipitation"].as_f64().unwrap_or(0.0))
                .collect()
        })
        .unwrap_or_default();
    let body = serde_json::to_vec(&json!({
        "km": km,
        "points": bearings.iter().zip(mm).map(|(b, mm)| json!({ "bearing": b, "mm": mm })).collect::<Vec<_>>()
    }))
    .unwrap();
    cache_set(state, &key, &body, WEATHER_TTL).await;
    Ok(body)
}

const GRID_N: usize = 7;
const GRID_STEP: f64 = 0.15; // degrees of latitude between points, ~16 km
const GRID_TTL: u64 = 900;

/// The rain grid's layout around the ~25 km cell of (lat, lon): south-west centre, steps and points
/// row by row from the south-west (longitude step widened by latitude so cells stay roughly square).
fn grid_points(lat: f64, lon: f64) -> (f64, f64, f64, f64, Vec<(f64, f64)>) {
    let (clat, clon) = ((lat * 4.0).round() / 4.0, (lon * 4.0).round() / 4.0);
    let dlat = GRID_STEP;
    let dlon = GRID_STEP / clat.to_radians().cos().max(0.3);
    let half = (GRID_N / 2) as f64;
    let (lat0, lon0) = (clat - half * dlat, clon - half * dlon);
    let round = |x: f64| (x * 1000.0).round() / 1000.0;
    let points = (0..GRID_N * GRID_N)
        .map(|i| {
            let (r, c) = ((i / GRID_N) as f64, (i % GRID_N) as f64);
            let lon = (lon0 + c * dlon + 540.0).rem_euclid(360.0) - 180.0;
            (round((lat0 + r * dlat).clamp(-89.9, 89.9)), round(lon))
        })
        .collect();
    (lat0, lon0, dlat, dlon, points)
}

// Open-Meteo's multi-location answer → times (unix s) and mm per 15 min, `mm[time][point]`.
fn grid_mm(res: &Value) -> (Vec<i64>, Vec<Vec<f64>>) {
    let list = res.as_array().map_or(&[][..], |a| a.as_slice());
    let times: Vec<i64> = list
        .first()
        .and_then(|r| r["minutely_15"]["time"].as_array())
        .map_or(vec![], |a| a.iter().filter_map(Value::as_i64).collect());
    let mm = (0..times.len())
        .map(|t| {
            list.iter()
                .map(|r| {
                    let v = r["minutely_15"]["precipitation"][t].as_f64().unwrap_or(0.0);
                    (v * 100.0).round() / 100.0
                })
                .collect()
        })
        .collect();
    (times, mm)
}

// Model precipitation (Open-Meteo, 15-min slots) on a grid around the user for the next 3 h: the radar's
// "prediction", since RainViewer's future frames are paid. Cached per ~25 km cell, so neighbours share it.
// shortcut: each refresh costs GRID_N² (49) Open-Meteo calls per cell, so many users spread over many cells
// would eat the free 10 000 calls/day; coarsen the grid or self-host Open-Meteo past that.
async fn rain_grid(
    State(state): State<AppState>,
    Query(Coords { lat, lon }): Query<Coords>,
) -> Result<impl IntoResponse, ApiError> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err((StatusCode::BAD_REQUEST, "lat/lon fuera de rango".into()));
    }
    let (lat0, lon0, dlat, dlon, points) = grid_points(lat, lon);
    let key = format!("grid:{lat0:.3}:{lon0:.3}");
    if let Some(hit) = cache_get(&state, &key).await {
        return Ok(([(header::CONTENT_TYPE, "application/json")], hit));
    }
    let join = |f: fn(&(f64, f64)) -> f64| {
        points
            .iter()
            .map(|p| f(p).to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let q = [
        ("latitude", join(|p| p.0)),
        ("longitude", join(|p| p.1)),
        ("minutely_15", "precipitation".to_string()),
        ("forecast_minutely_15", "13".to_string()),
        ("timeformat", "unixtime".to_string()),
    ];
    let res = fetch_json(&state.http, FORECAST_URL, &q)
        .await
        .map_err(|e| {
            tracing::warn!("open-meteo rain grid: {e}");
            (
                StatusCode::BAD_GATEWAY,
                "predicción no disponible".to_string(),
            )
        })?;
    let (times, mm) = grid_mm(&res);
    let body = serde_json::to_vec(&json!({
        "n": GRID_N, "lat0": lat0, "lon0": lon0, "dlat": dlat, "dlon": dlon, "times": times, "mm": mm
    }))
    .unwrap();
    cache_set(&state, &key, &body, GRID_TTL).await;
    Ok(([(header::CONTENT_TYPE, "application/json")], body))
}

// Great-circle distance in km (spherical Earth).
fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let (dp, dl) = ((lat2 - lat1).to_radians(), (lon2 - lon1).to_radians());
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0 * a.sqrt().asin()
}

const GDACS_TC_URL: &str =
    "https://www.gdacs.org/gdacsapi/api/events/geteventlist/SEARCH?eventlist=TC";
const STORMS_TTL: u64 = 1800;
const STORMS_DOWN_TTL: u64 = 300;
const STORM_RADIUS_KM: f64 = 1000.0;

// Active tropical cyclones (GDACS: UN/EU, global, no key) within STORM_RADIUS_KM, nearest first.
async fn storms(
    State(state): State<AppState>,
    Query(Coords { lat, lon }): Query<Coords>,
) -> Result<Json<Value>, ApiError> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err((StatusCode::BAD_REQUEST, "lat/lon fuera de rango".into()));
    }
    let list = storm_list(&state).await?;
    Ok(Json(
        json!({ "radius_km": STORM_RADIUS_KM, "storms": near_storms(&list, lat, lon) }),
    ))
}

// GDACS's current cyclone list: one global list shared by every user, cached (also used by the push sender).
async fn storm_list(state: &AppState) -> Result<Value, ApiError> {
    let key = "storms:gdacs";
    let list: Value = match cache_get(state, key)
        .await
        .and_then(|b| serde_json::from_slice(&b).ok())
    {
        Some(hit) => hit,
        None => {
            let down = || {
                (
                    StatusCode::BAD_GATEWAY,
                    "proveedor de ciclones no disponible".to_string(),
                )
            };
            // GDACS hangs or drops connections now and then: after a failure it rests a few minutes,
            // or every request would wait out the client timeout and log the same warning again.
            if cache_get(state, "storms:down").await.is_some() {
                return Err(down());
            }
            let res = match fetch_json(&state.http, GDACS_TC_URL, &[]).await {
                Ok(v) => v,
                Err(e) => {
                    let cause =
                        std::error::Error::source(&e).map_or(String::new(), |s| format!(" ({s})"));
                    tracing::warn!(
                        "gdacs: {e}{cause}; se reintenta en {} min",
                        STORMS_DOWN_TTL / 60
                    );
                    cache_put(state, "storms:down", b"1", STORMS_DOWN_TTL, false).await;
                    return Err(down());
                }
            };
            cache_set(state, key, &serde_json::to_vec(&res).unwrap(), STORMS_TTL).await;
            res
        }
    };
    Ok(list)
}

// Current GDACS cyclones within STORM_RADIUS_KM of (lat, lon), nearest first.
fn near_storms(list: &Value, lat: f64, lon: f64) -> Vec<Value> {
    let mut near: Vec<Value> = list["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["properties"]["iscurrent"] == "true")
        .filter_map(|f| {
            let c = f["geometry"]["coordinates"].as_array()?;
            let km = distance_km(lat, lon, c.get(1)?.as_f64()?, c.first()?.as_f64()?);
            let p = &f["properties"];
            // "BERTRAND-27" -> "BERTRAND" (GDACS appends the year).
            let name = p["eventname"].as_str().map(|n| n.rsplit_once('-').map_or(n, |(a, _)| a));
            (km <= STORM_RADIUS_KM).then(|| {
                json!({ "name": name, "alert": p["alertlevel"], "wind_kmh": p["severitydata"]["severity"].as_f64().map(f64::round), "km": km.round() })
            })
        })
        .collect();
    near.sort_by(|a, b| a["km"].as_f64().partial_cmp(&b["km"].as_f64()).unwrap());
    near
}

#[derive(Deserialize)]
struct AstroQuery {
    lat: f64,
    lon: f64,
    tz: String,
    date: Option<String>,
}

// "Waxing Crescent" -> "waxing_crescent": stable ids the clients map to their own labels and icons.
fn phase_id(phase_angle: f64) -> String {
    solunatus::phase_name(phase_angle)
        .to_lowercase()
        .replace(' ', "_")
}

// Sun and moon for one local day (Solunatus: NOAA solar + Meeus lunar algorithms, ±1-2 min vs USNO).
async fn astro(Query(q): Query<AstroQuery>) -> Result<Json<Value>, ApiError> {
    use chrono::{Duration, NaiveDate, TimeZone, Utc};
    use solunatus::{LunarEvent, LunarPhaseType, SolarEvent};

    let bad = |msg: &str| (StatusCode::BAD_REQUEST, msg.to_string());
    let loc = solunatus::Location::new(q.lat, q.lon).map_err(|e| bad(&e))?;
    let tz: chrono_tz::Tz = q.tz.parse().map_err(|_| bad("zona horaria inválida"))?;
    let now = Utc::now().with_timezone(&tz);
    let date = match &q.date {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d")
            .map_err(|_| bad("fecha inválida (YYYY-MM-DD)"))?,
        None => now.date_naive(),
    };
    if (date - now.date_naive()).num_days().abs() > 400 {
        return Err(bad("fecha fuera de rango (±400 días)"));
    }
    // Noon is never skipped or repeated by DST changes, so it always exists in the local day.
    let noon = tz
        .from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap())
        .single()
        .ok_or_else(|| bad("fecha inválida"))?;
    let midnight = tz
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).unwrap())
        .earliest()
        .unwrap_or(noon - Duration::hours(12));
    let hhmm =
        |d: Option<chrono::DateTime<chrono_tz::Tz>>| d.map(|d| d.format("%H:%M").to_string());

    let curve: Vec<Value> = (0..=96)
        .map(|i| {
            let t = midnight + Duration::minutes(i * 15);
            json!({ "min": i * 15, "sun": solunatus::solar_position(&loc, &t).altitude, "moon": solunatus::lunar_position(&loc, &t).altitude })
        })
        .collect();
    let moon = solunatus::lunar_position(&loc, &noon);
    let next = |kind: LunarPhaseType| {
        solunatus::astro::moon::lunar_phases_near(&noon)
            .into_iter()
            .find(|p| p.phase_type == kind && p.datetime > noon.with_timezone(&Utc))
            .map(|p| p.datetime.with_timezone(&tz).date_naive().to_string())
    };

    Ok(Json(json!({
        "date": date.to_string(),
        "sunrise": hhmm(solunatus::solar_event_time(&loc, &noon, SolarEvent::Sunrise)),
        "sunset": hhmm(solunatus::solar_event_time(&loc, &noon, SolarEvent::Sunset)),
        "moonrise": hhmm(solunatus::lunar_event_time(&loc, &noon, LunarEvent::Moonrise)),
        "moonset": hhmm(solunatus::lunar_event_time(&loc, &noon, LunarEvent::Moonset)),
        // Current altitudes; now_min places the marker on today's curve (null for other days).
        "now": {
            "min": (date == now.date_naive()).then(|| (now - midnight).num_minutes()),
            "sun_altitude": solunatus::solar_position(&loc, &now).altitude,
            "moon_altitude": solunatus::lunar_position(&loc, &now).altitude,
        },
        "moon": { "phase": phase_id(moon.phase_angle), "illumination": moon.illumination, "phase_angle": moon.phase_angle },
        "next_full": next(LunarPhaseType::FullMoon),
        "next_new": next(LunarPhaseType::NewMoon),
        "curve": curve,
    })))
}

// Redis is optional: a wrong or unreachable URL costs at most a few seconds at startup, then the backend
// runs without cache. Without timeouts the client waits forever on a server that never answers.
async fn connect_redis(url: &str) -> Option<ConnectionManager> {
    let client = redis::Client::open(url)
        .inspect_err(|e| tracing::warn!("redis url inválida: {e}"))
        .ok()?;
    let host = client.get_connection_info().addr().to_string();
    tracing::info!("conectando a redis en {host}…");
    if url.starts_with("redis://") && host.contains("upstash.io") {
        tracing::warn!("Upstash solo acepta TLS: la URL debe empezar con rediss://");
    }
    let config = redis::aio::ConnectionManagerConfig::new()
        .set_connection_timeout(Some(Duration::from_secs(3)))
        .set_response_timeout(Some(Duration::from_secs(2)))
        .set_number_of_retries(1);
    let con = tokio::time::timeout(
        Duration::from_secs(5),
        client.get_connection_manager_with_config(config),
    )
    .await
    .map_err(|_| "sin respuesta en 5 s".to_string())
    .and_then(|r| r.map_err(|e| e.to_string()))
    .inspect_err(|e| tracing::warn!("redis sin conexión, se sigue sin caché: {e}"))
    .ok()?;
    tracing::info!("redis conectado");
    Some(con)
}

/// `cargo run -- migrate`: applies `migrations/` to `{prefix}_POSTGRES_URL` and exits (sqlx records what ran,
/// so it's safe to repeat). Production also needs `--yes`, so a stray APP_ENV can't migrate it by accident.
async fn migrate(prefix: &str) {
    if prefix == "PROD" && std::env::args().nth(2).as_deref() != Some("--yes") {
        panic!("APP_ENV=production: para migrar producción usa `cargo run -- migrate --yes`");
    }
    let var = format!("{prefix}_POSTGRES_URL");
    let url = std::env::var(&var).unwrap_or_else(|_| panic!("{var} no definida"));
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(url.trim())
        .await
        .unwrap_or_else(|e| panic!("no se pudo conectar a {var}: {e}"));
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"));
    let migrator = sqlx::migrate::Migrator::new(dir)
        .await
        .unwrap_or_else(|e| panic!("no se pudieron leer las migraciones: {e}"));
    migrator
        .run(&pool)
        .await
        .unwrap_or_else(|e| panic!("migración fallida: {e}"));
    tracing::info!("migraciones al día en {var}");
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let prefix = if std::env::var("APP_ENV").as_deref() == Ok("production") {
        "PROD"
    } else {
        "DEV"
    };
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        return migrate(prefix).await;
    }
    let http = reqwest::Client::builder()
        // Nominatim's usage policy requires an identifying User-Agent.
        .user_agent("weather-viewer/0.1")
        // A hung provider (GDACS can take >100 s) must not hold a request open forever.
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();
    let vapid = std::env::var("VAPID_PRIVATE_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .and_then(|k| {
            push::vapid_key(&k)
                .inspect_err(|e| tracing::error!("VAPID_PRIVATE_KEY inválida: {e}"))
                .ok()
        });
    // Subject of the VAPID token: how a push service reaches whoever sends. Safari requires a mailto: or https URL.
    let contact = std::env::var("VAPID_SUBJECT")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            cors_origins(&std::env::var("CORS_ORIGINS").unwrap_or_default())
                .first()
                .and_then(|o| o.to_str().ok().map(str::to_string))
        })
        .unwrap_or_else(|| "https://localhost".into());
    // The service-account JSON Firebase gives out, on one line; without it Android devices get no push.
    let fcm = std::env::var("FCM_SERVICE_ACCOUNT")
        .ok()
        .filter(|j| !j.trim().is_empty())
        .and_then(|j| {
            // Raw JSON, or the same JSON in base64: panels and .env files tend to mangle the quotes.
            let j = match j.trim().starts_with('{') {
                true => j,
                false => <base64ct::Base64 as base64ct::Encoding>::decode_vec(j.trim())
                    .ok()
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or(j),
            };
            push::Fcm::from_json(&j)
                .inspect_err(|e| tracing::error!("FCM_SERVICE_ACCOUNT inválida: {e}"))
                .ok()
        })
        .map(Arc::new);
    if std::env::args().nth(1).as_deref() == Some("push-test") {
        if prefix == "PROD" {
            panic!("push-test solo corre en desarrollo");
        }
        let url = std::env::var("DEV_POSTGRES_URL").expect("DEV_POSTGRES_URL no definida");
        let db = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(url.trim())
            .await
            .unwrap_or_else(|e| panic!("no se pudo conectar a DEV_POSTGRES_URL: {e}"));
        let vapid = vapid.expect("VAPID_PRIVATE_KEY no definida");
        return push::send_test(&http, &db, &vapid, fcm.as_deref(), &contact).await;
    }
    // Bind first: the platform's health check sees the port open while Redis is still connecting.
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap_or_else(|e| panic!("no se pudo abrir el puerto {port}: {e}"));
    tracing::info!("puerto {port} abierto (APP_ENV={prefix})");

    let redis = match std::env::var(format!("{prefix}_REDIS_URL")) {
        Ok(url) if !url.trim().is_empty() => connect_redis(url.trim()).await,
        _ => {
            tracing::warn!(
                "{prefix}_REDIS_URL no definida: el backend funciona sin caché compartida"
            );
            None
        }
    };
    let owm_key = std::env::var("OPENWEATHER_API_KEY")
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    if owm_key.is_none() {
        tracing::warn!(
            "OPENWEATHER_API_KEY vacía: las capas de OpenWeather no estarán disponibles"
        );
    }

    // Lazy: Neon suspends idle branches, and the first push request may wake it; startup never waits on it.
    let db = match std::env::var(format!("{prefix}_POSTGRES_URL")) {
        Ok(url) if !url.trim().is_empty() => sqlx::postgres::PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(url.trim())
            .inspect_err(|e| tracing::error!("{prefix}_POSTGRES_URL inválida: {e}"))
            .ok(),
        _ => None,
    };
    let vapid_public = std::env::var("VAPID_PUBLIC_KEY")
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    if db.is_none() || vapid_public.is_none() {
        tracing::warn!(
            "{prefix}_POSTGRES_URL o VAPID_PUBLIC_KEY vacías: los avisos push no estarán disponibles"
        );
    }

    if let Some(db) = db.clone() {
        tokio::spawn(push::purge_stale(db));
    }

    let state = AppState {
        http,
        redis,
        mem: Arc::default(),
        owm_key,
        db,
        vapid_public,
        fcm,
    };
    match (state.db.clone(), vapid, state.vapid_public.is_some()) {
        (Some(db), Some(vapid), true) => {
            tokio::spawn(push::send_loop(state.clone(), db, vapid, contact));
        }
        _ => tracing::warn!("avisos push sin enviar: falta la base o las llaves VAPID"),
    }
    let app = Router::new()
        // Health checks (Koyeb's HTTP check defaults to `/`): a 404 here gets the instance restarted.
        .route("/", get(|| async { "ok" }))
        .route("/health", get(|| async { "ok" }))
        .route("/api/weather", get(weather))
        .route("/api/tiles/{layer}/{z}/{x}/{y}", get(owm_tile))
        .route("/api/nearby", get(nearby))
        .route("/api/rain-grid", get(rain_grid))
        .route("/api/astro", get(astro))
        .route("/api/storms", get(storms))
        .route("/api/places", get(places))
        .route("/api/push/key", get(push::key))
        .route(
            "/api/push/subscribe",
            axum::routing::post(push::subscribe).delete(push::unsubscribe),
        )
        .with_state(state);
    // Only the web client needs CORS (native apps don't send Origin checks); in dev it goes through Vite's proxy.
    let origins = cors_origins(&std::env::var("CORS_ORIGINS").unwrap_or_default());
    let app = if origins.is_empty() {
        tracing::info!("CORS_ORIGINS vacía: solo peticiones del mismo origen o de apps nativas");
        app
    } else {
        tracing::info!("CORS permitido para: {origins:?}");
        app.layer(
            CorsLayer::new()
                .allow_origin(AllowOrigin::list(origins))
                .allow_methods([Method::GET, Method::POST, Method::DELETE])
                .allow_headers([header::CONTENT_TYPE])
                .max_age(Duration::from_secs(86_400)),
        )
    };

    tracing::info!("backend escuchando en :{port}");
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_name_prefers_neighbourhood_and_city() {
        let geo = json!({ "address": { "suburb": "Los Belenes", "city": "Zapopan", "state": "Jalisco" } });
        assert_eq!(place_name(&geo).as_deref(), Some("Los Belenes, Zapopan"));
        assert_eq!(
            place_name(&json!({ "address": { "state": "Jalisco" } })).as_deref(),
            Some("Jalisco")
        );
        assert_eq!(place_name(&json!({})), None);
    }

    #[test]
    fn places_list_keeps_named_results_with_coordinates() {
        let raw = json!({ "results": [
            { "name": "Zapopan", "admin1": "Estado de Jalisco", "country": "México", "latitude": 20.72, "longitude": -103.39 },
            { "name": "Sin coordenadas" },
            { "name": "Mónaco", "latitude": 43.73, "longitude": 7.42 }
        ]});
        assert_eq!(
            places_list(&raw),
            [
                json!({ "name": "Zapopan", "detail": "Estado de Jalisco, México", "lat": 20.72, "lon": -103.39 }),
                json!({ "name": "Mónaco", "detail": "", "lat": 43.73, "lon": 7.42 }),
            ]
        );
        assert!(places_list(&json!({})).is_empty());
    }

    #[test]
    fn destination_moves_along_bearing() {
        // 1 degree of latitude ≈ 111.2 km.
        assert_eq!(destination(20.0, -103.0, 0.0, 111.2), (21.0, -103.0));
        let (lat, lon) = destination(20.0, -103.0, 90.0, 50.0);
        assert!((lat - 20.0).abs() < 0.01 && lon > -103.0);
    }

    #[test]
    fn rain_grid_is_centred_on_the_cell_and_parses_by_point() {
        let (lat0, lon0, dlat, _, pts) = grid_points(20.76, -103.39);
        assert_eq!(pts.len(), GRID_N * GRID_N);
        // Centre point is the user's 0.25° cell; first point is the south-west corner.
        assert_eq!(pts[GRID_N * GRID_N / 2], (20.75, -103.5));
        assert_eq!(pts[0].0, ((lat0 * 1000.0).round() / 1000.0));
        assert!((pts[GRID_N].0 - pts[0].0 - dlat).abs() < 1e-9);
        assert!(lon0 < -103.5);
        let res = json!([
            { "minutely_15": { "time": [100, 1000], "precipitation": [0.0, 0.25] } },
            { "minutely_15": { "time": [100, 1000], "precipitation": [1.234, null] } }
        ]);
        assert_eq!(
            grid_mm(&res),
            (vec![100, 1000], vec![vec![0.0, 1.23], vec![0.25, 0.0]])
        );
    }

    #[test]
    fn distance_matches_known_values() {
        assert!((distance_km(20.0, -103.0, 21.0, -103.0) - 111.2).abs() < 0.5);
        // Guadalajara -> Mexico City ≈ 460 km.
        assert!((distance_km(20.67, -103.35, 19.43, -99.13) - 460.0).abs() < 15.0);
    }

    #[test]
    fn near_storms_filters_current_and_close() {
        let f = |name: &str, current: &str, lon: f64, lat: f64| {
            json!({ "geometry": { "coordinates": [lon, lat] }, "properties": {
                "eventname": name, "iscurrent": current, "alertlevel": "Orange",
                "severitydata": { "severity": 150.4 } } })
        };
        let list = json!({ "features": [
            f("FAR-26", "true", -60.0, 15.0),
            f("OLD-26", "false", -104.0, 19.0),
            f("ERICK-26", "true", -105.0, 18.0),
            f("LUIS-26", "true", -103.5, 20.0),
        ] });
        let near = near_storms(&list, 20.67, -103.35);
        let names: Vec<_> = near.iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["LUIS", "ERICK"]);
        assert_eq!(near[0]["wind_kmh"], 150.0);
    }

    #[test]
    fn cors_origins_parses_and_skips_bad_entries() {
        assert_eq!(
            cors_origins(
                " https://clima.example.com/ ,http://localhost:5173, ftp://x, https://a.com/path,"
            ),
            [
                HeaderValue::from_static("https://clima.example.com"),
                HeaderValue::from_static("http://localhost:5173")
            ]
        );
        assert!(cors_origins("").is_empty());
    }

    #[test]
    fn mem_cache_expires_and_stays_under_cap() {
        let mut m = MemCache::default();
        m.put("a", vec![1u8; 10].into(), Duration::from_secs(60));
        assert_eq!(m.get("a").as_deref(), Some(&[1u8; 10][..]));
        m.put("old", vec![0u8; 4].into(), Duration::ZERO);
        assert!(m.get("old").is_none());
        assert_eq!(m.bytes, 10);
        // Fill past the cap: the soonest-expiring entries go first, "keep" survives.
        let chunk = MEM_CAP / 10;
        m.put("keep", vec![0u8; chunk].into(), Duration::from_secs(3600));
        for i in 0..12 {
            m.put(
                &format!("k{i}"),
                vec![0u8; chunk].into(),
                Duration::from_secs(60 + i),
            );
        }
        assert!(m.bytes <= MEM_CAP);
        assert!(m.get("keep").is_some());
        assert!(m.get("k0").is_none());
    }

    #[test]
    fn phase_ids_are_snake_case() {
        assert_eq!(phase_id(0.0), "new_moon");
        assert_eq!(phase_id(45.0), "waxing_crescent");
        assert_eq!(phase_id(180.0), "full_moon");
    }
}
