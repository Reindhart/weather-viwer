use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Coords {
    lat: f64,
    lon: f64,
}

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";

const CURRENT: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,cloud_cover,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,visibility,dew_point_2m,uv_index";
const HOURLY: &str = "temperature_2m,apparent_temperature,precipitation_probability,precipitation,weather_code,visibility,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,dew_point_2m,is_day";
const DAILY: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,sunrise,sunset,daylight_duration,uv_index_max,wind_speed_10m_max,wind_gusts_10m_max,wind_direction_10m_dominant";
const MINUTELY: &str = "precipitation,weather_code";
const AIR_CURRENT: &str = "us_aqi,pm2_5,pm10,ozone,nitrogen_dioxide,carbon_monoxide,sulphur_dioxide";

async fn fetch(client: &reqwest::Client, url: &str, query: &[(&str, String)]) -> Result<Value, reqwest::Error> {
    client.get(url).query(query).send().await?.error_for_status()?.json().await
}

// shortcut: passes Open-Meteo JSON through as-is, no Redis cache yet; add own DTOs + cache before the native clients consume it.
async fn weather(
    State(client): State<reqwest::Client>,
    Query(Coords { lat, lon }): Query<Coords>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err((StatusCode::BAD_REQUEST, "lat/lon fuera de rango".into()));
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

    let (forecast, air) = tokio::join!(fetch(&client, FORECAST_URL, &forecast_q), fetch(&client, AIR_URL, &air_q));
    let forecast = forecast.map_err(|e| {
        tracing::error!("open-meteo forecast: {e}");
        (StatusCode::BAD_GATEWAY, "proveedor de pronóstico no disponible".into())
    })?;
    // Air quality is optional: the page still works without it.
    let air = air.inspect_err(|e| tracing::warn!("open-meteo air: {e}")).ok();
    Ok(Json(json!({ "forecast": forecast, "air_quality": air })))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let app = Router::new()
        .route("/api/weather", get(weather))
        .with_state(reqwest::Client::new());

    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap();
    tracing::info!("backend escuchando en :{port}");
    axum::serve(listener, app).await.unwrap();
}
