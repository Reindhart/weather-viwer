//! Web Push subscriptions: a browser registers its push endpoint, a coarse location cell and the alert kinds
//! it wants; nothing else is stored (no accounts, no exact position). `send_loop` checks the weather of each
//! cell every 15 minutes and pushes the alerts each browser asked for.

use crate::alerts::{self, Alert};
use crate::{ApiError, AppState};
use axum::{Json, extract::State, http::StatusCode};
use base64ct::{Base64UrlUnpadded, Encoding as _};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use web_push_native::jwt_simple::algorithms::{
    ECDSAP256KeyPairLike, ECDSAP256PublicKeyLike, ES256KeyPair, RS256KeyPair, RSAKeyPairLike,
};
use web_push_native::jwt_simple::claims::Claims;
use web_push_native::{Auth, WebPushBuilder, p256::PublicKey};

/// Alerts a browser can ask for: the web's rain start/end, umbrella, rain ring, extreme and cyclone switches plus
/// weather::HEALTH_IDS. "radius" also needs `radius_km`.
pub const KINDS: [&str; 12] = [
    "start_end",
    "umbrella",
    "radius",
    "extreme",
    "storms",
    "uv",
    "wind",
    "visibility",
    "rain",
    "dew",
    "humidity",
    "air",
];

/// The push services browsers hand out. The backend will POST to these URLs, so any other host is
/// refused: a client must not make the server call arbitrary addresses (SSRF).
const PUSH_HOSTS: [&str; 4] = [
    "fcm.googleapis.com",                // Chrome, Edge, Opera, Brave
    "android.googleapis.com",            // older Chrome endpoints
    "updates.push.services.mozilla.com", // Firefox
    "web.push.apple.com",                // Safari
];
const PUSH_HOST_SUFFIX: &str = ".notify.windows.com"; // legacy Edge (WNS)

/// No accounts means anyone can register; this caps the table well inside Neon's free tier.
/// shortcut: no per-IP rate limit and endpoints aren't proven real, so a bot can fill the table with made-up
/// ones; add an IP limit and a confirmation push before a row counts.
const MAX_SUBSCRIPTIONS: i64 = 50_000;

// Burst tracking per endpoint: BURST subscribe calls inside WINDOW_SECS raise the status one level
// (ok -> warning -> bot); a warning is forgiven after a quiet day. The web debounces switch flips, so a
// person rarely gets here and a bot that hammers the endpoint does.
const WINDOW_SECS: f64 = 30.0;
const BURST: i16 = 6;
const WARNING_FORGIVEN_SECS: f64 = 86_400.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Status {
    Ok,
    Warning,
    Bot,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Warning => "warning",
            Status::Bot => "bot",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "warning" => Status::Warning,
            "bot" => Status::Bot,
            _ => Status::Ok,
        }
    }
}

/// An endpoint's counters as stored; ages in seconds, measured by Postgres so clocks agree.
struct Seen {
    status: Status,
    changes: i16,
    window_age: f64,
    status_age: f64,
}

#[derive(Debug, PartialEq)]
struct Next {
    status: Status,
    changes: i16,
    new_window: bool,
    status_changed: bool,
}

// One more subscribe call from an endpoint (None: first time seen).
fn track(prev: Option<&Seen>) -> Next {
    let Some(p) = prev else {
        return Next {
            status: Status::Ok,
            changes: 1,
            new_window: true,
            status_changed: false,
        };
    };
    let new_window = p.window_age > WINDOW_SECS;
    let changes = if new_window {
        1
    } else {
        p.changes.saturating_add(1)
    };
    // Escalate once per burst, at the call that reaches BURST, not on every call after it.
    let status = if changes == BURST {
        if p.status == Status::Ok {
            Status::Warning
        } else {
            Status::Bot
        }
    } else if p.status == Status::Warning && p.status_age > WARNING_FORGIVEN_SECS {
        Status::Ok
    } else {
        p.status
    };
    Next {
        status,
        changes,
        new_window,
        status_changed: status != p.status,
    }
}

#[derive(Deserialize)]
pub struct Keys {
    p256dh: String,
    auth: String,
}

/// `PushSubscription.toJSON()` from the browser plus where and what to notify. The Android app sends
/// `platform: "android"` with its FCM token as `endpoint` and no `keys`.
#[derive(Deserialize)]
pub struct Subscribe {
    endpoint: String,
    keys: Option<Keys>,
    platform: Option<String>,
    lat: f64,
    lon: f64,
    kinds: Vec<String>,
    radius_km: Option<i16>,
}

#[derive(Debug, PartialEq)]
struct Valid {
    platform: &'static str,
    endpoint: String,
    p256dh: Option<String>,
    auth: Option<String>,
    cell_lat: f32,
    cell_lon: f32,
    kinds: Vec<String>,
    radius_km: Option<i16>,
}

// ~25 km cells: enough for the weather, too coarse to locate a home.
fn cell(x: f64) -> f32 {
    ((x * 4.0).round() / 4.0) as f32
}

fn push_url_ok(endpoint: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(endpoint) else {
        return false;
    };
    let host = url.host_str().unwrap_or("");
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && (PUSH_HOSTS.contains(&host) || host.ends_with(PUSH_HOST_SUFFIX))
}

// Web Push keys are unpadded base64url.
fn key_ok(k: &str, max: usize) -> bool {
    !k.is_empty()
        && k.len() <= max
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'=')
}

// An FCM registration token: letters, digits, `-`, `_` and `:`. It only ever goes inside the body of a call to
// FCM's fixed URL, so unlike a Web Push endpoint it can't make the server reach an arbitrary host.
fn fcm_token_ok(t: &str) -> bool {
    (20..=1024).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}

fn validate(s: Subscribe) -> Result<Valid, &'static str> {
    let (platform, p256dh, auth) = match (s.platform.as_deref(), s.keys) {
        (None | Some("web"), Some(k)) => {
            if s.endpoint.len() > 1024 || !push_url_ok(&s.endpoint) {
                return Err("endpoint de notificaciones no válido");
            }
            if !key_ok(&k.p256dh, 256) || !key_ok(&k.auth, 64) {
                return Err("llaves de notificaciones no válidas");
            }
            ("web", Some(k.p256dh), Some(k.auth))
        }
        (Some("android"), None) => {
            if !fcm_token_ok(&s.endpoint) {
                return Err("token de notificaciones no válido");
            }
            ("android", None, None)
        }
        _ => return Err("plataforma de notificaciones no válida"),
    };
    if !(s.lat.is_finite() && s.lon.is_finite())
        || !(-90.0..=90.0).contains(&s.lat)
        || !(-180.0..=180.0).contains(&s.lon)
    {
        return Err("coordenadas fuera de rango");
    }
    let mut kinds = s.kinds;
    kinds.sort();
    kinds.dedup();
    if kinds.is_empty() || kinds.iter().any(|k| !KINDS.contains(&k.as_str())) {
        return Err("tipos de aviso no válidos");
    }
    let radius_km = if kinds.iter().any(|k| k == "radius") {
        match s.radius_km {
            Some(km @ (10 | 25 | 50)) => Some(km),
            _ => return Err("radio no válido"),
        }
    } else {
        None
    };
    Ok(Valid {
        platform,
        endpoint: s.endpoint,
        p256dh,
        auth,
        cell_lat: cell(s.lat),
        cell_lon: cell(s.lon),
        kinds,
        radius_km,
    })
}

fn unavailable() -> ApiError {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "Avisos push no disponibles".into(),
    )
}

fn db_error(e: sqlx::Error) -> ApiError {
    tracing::error!("postgres: {e}");
    unavailable()
}

/// GET /api/push/key: the VAPID public key the browser needs to subscribe.
pub async fn key(State(s): State<AppState>) -> Result<String, ApiError> {
    s.vapid_public.clone().ok_or_else(unavailable)
}

fn too_many() -> ApiError {
    (
        StatusCode::TOO_MANY_REQUESTS,
        "Demasiados cambios; intenta más tarde".into(),
    )
}

/// POST /api/push/subscribe: insert or refresh one browser (same endpoint = same row), counting bursts.
pub async fn subscribe(
    State(s): State<AppState>,
    Json(body): Json<Subscribe>,
) -> Result<StatusCode, ApiError> {
    let db = s.db.as_ref().ok_or_else(unavailable)?;
    let v = validate(body).map_err(|m| (StatusCode::BAD_REQUEST, m.to_string()))?;
    if v.platform == "android" && s.fcm.is_none() {
        return Err(unavailable());
    }
    let mut tx = db.begin().await.map_err(db_error)?;
    // Lock the row so two concurrent calls from the same endpoint can't both read the old count.
    let seen = sqlx::query_as::<_, (String, i16, f64, f64)>(
        "SELECT status, changes,
                EXTRACT(EPOCH FROM now() - window_start)::float8,
                EXTRACT(EPOCH FROM now() - status_at)::float8
         FROM push_subscriptions WHERE endpoint = $1 FOR UPDATE",
    )
    .bind(&v.endpoint)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_error)?
    .map(|(status, changes, window_age, status_age)| Seen {
        status: Status::parse(&status),
        changes,
        window_age,
        status_age,
    });
    if seen.as_ref().is_some_and(|p| p.status == Status::Bot) {
        return Err(too_many()); // dropping tx rolls back: bots can't change their row any more
    }
    let next = track(seen.as_ref());
    // New rows only while under the cap; an existing endpoint can always update itself.
    let done = sqlx::query(
        "INSERT INTO push_subscriptions
            (platform, endpoint, p256dh, auth, cell_lat, cell_lon, kinds, radius_km, status, changes)
         SELECT $13::text, $1, $2, $3, $4, $5, $6, $7, $8, $9
         WHERE (SELECT count(*) FROM push_subscriptions) < $10
            OR EXISTS (SELECT 1 FROM push_subscriptions WHERE endpoint = $1)
         ON CONFLICT (endpoint) DO UPDATE SET
            p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth, cell_lat = EXCLUDED.cell_lat,
            cell_lon = EXCLUDED.cell_lon, kinds = EXCLUDED.kinds, radius_km = EXCLUDED.radius_km,
            last_seen = now(), status = EXCLUDED.status, changes = EXCLUDED.changes,
            window_start = CASE WHEN $11 THEN now() ELSE push_subscriptions.window_start END,
            status_at = CASE WHEN $12 THEN now() ELSE push_subscriptions.status_at END",
    )
    .bind(&v.endpoint)
    .bind(&v.p256dh)
    .bind(&v.auth)
    .bind(v.cell_lat)
    .bind(v.cell_lon)
    .bind(&v.kinds)
    .bind(v.radius_km)
    .bind(next.status.as_str())
    .bind(next.changes)
    .bind(MAX_SUBSCRIPTIONS)
    .bind(next.new_window)
    .bind(next.status_changed)
    .bind(v.platform)
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    if done.rows_affected() == 0 {
        tracing::warn!("push_subscriptions llena ({MAX_SUBSCRIPTIONS}): alta rechazada");
        return Err(unavailable());
    }
    tx.commit().await.map_err(db_error)?;
    match next.status {
        Status::Bot => {
            tracing::warn!("push: endpoint marcado como bot");
            Err(too_many())
        }
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

#[derive(Deserialize)]
pub struct Unsubscribe {
    endpoint: String,
}

/// DELETE /api/push/subscribe: forget a browser (all switches off, or it unsubscribed). A bot's row stays,
/// so deleting and re-adding doesn't wipe its record; it never gets pushes anyway.
pub async fn unsubscribe(
    State(s): State<AppState>,
    Json(body): Json<Unsubscribe>,
) -> Result<StatusCode, ApiError> {
    let db = s.db.as_ref().ok_or_else(unavailable)?;
    sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = $1 AND status <> 'bot'")
        .bind(&body.endpoint)
        .execute(db)
        .await
        .map_err(db_error)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes rows nobody refreshed in 60 days, once at startup and then daily. The privacy notice promises
/// it (web PrivacyNotice.svelte): a browser that revoked consent, or stopped visiting, is forgotten.
pub async fn purge_stale(db: sqlx::PgPool) {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(86_400));
    loop {
        every.tick().await;
        match sqlx::query(
            "DELETE FROM push_subscriptions WHERE last_seen < now() - interval '60 days'",
        )
        .execute(&db)
        .await
        {
            Ok(r) if r.rows_affected() > 0 => {
                tracing::info!(
                    "push: {} suscripciones inactivas borradas",
                    r.rows_affected()
                )
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("push: no se pudo purgar: {e}"),
        }
    }
}

/// The private VAPID key as stored in VAPID_PRIVATE_KEY (the raw P-256 scalar, base64url).
pub fn vapid_key(raw: &str) -> Result<ES256KeyPair, String> {
    let bytes = b64(raw)?;
    ES256KeyPair::from_bytes(&bytes).map_err(|e| e.to_string())
}

fn b64(s: &str) -> Result<Vec<u8>, String> {
    Base64UrlUnpadded::decode_vec(s.trim().trim_end_matches('=')).map_err(|e| e.to_string())
}

const ROUND: Duration = Duration::from_secs(15 * 60);
// Rain soon/now and the ring change by the minute: once an hour. Forecast alerts: once per 12 h, as on the web.
const RAIN_TTL: i64 = 3_600;
const FORECAST_TTL: i64 = 12 * 3_600;
const UMBRELLA_TTL: i64 = 24 * 3_600; // keyed per rain day: one a day at most
// A push nobody can deliver within an hour is stale weather: the push service drops it.
const PUSH_TTL: Duration = Duration::from_secs(3_600);
const HOURLY: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,precipitation_probability,precipitation,weather_code,visibility,wind_speed_10m,wind_gusts_10m,uv_index,dew_point_2m";

struct Target {
    id: i64,
    platform: String,
    endpoint: String,
    p256dh: Option<String>,
    auth: Option<String>,
    kinds: Vec<String>,
    radius_km: Option<i16>,
    sent: HashMap<String, i64>,
}

impl Target {
    fn wants(&self, kind: &str) -> bool {
        self.kinds.iter().any(|k| k == kind)
    }
}

enum Outcome {
    Sent,
    Gone,
    Failed,
}

/// Every 15 minutes, one round over all subscriptions. `contact` is the VAPID subject push services may
/// use to reach the sender.
/// shortcut: every instance runs its own loop, so two instances would push twice; with more than one,
/// take a Postgres advisory lock per round.
pub async fn send_loop(state: AppState, db: sqlx::PgPool, vapid: ES256KeyPair, contact: String) {
    let mut every = tokio::time::interval(ROUND);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        if let Err(e) = send_round(&state, &db, &vapid, &contact).await {
            tracing::warn!("push: ronda fallida: {e}");
        }
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

async fn load_targets(db: &sqlx::PgPool) -> Result<BTreeMap<(i32, i32), Vec<Target>>, sqlx::Error> {
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            Option<String>,
            Option<String>,
            f32,
            f32,
            Vec<String>,
            Option<i16>,
            String,
        ),
    >(
        "SELECT id, platform, endpoint, p256dh, auth, cell_lat, cell_lon, kinds, radius_km, sent::text
         FROM push_subscriptions WHERE status <> 'bot'",
    )
    .fetch_all(db)
    .await?;
    let mut cells: BTreeMap<(i32, i32), Vec<Target>> = BTreeMap::new();
    for (id, platform, endpoint, p256dh, auth, lat, lon, kinds, radius_km, sent) in rows {
        // Cells are multiples of 0.25°: count in quarters so the map key isn't a float.
        let key = ((lat * 4.0).round() as i32, (lon * 4.0).round() as i32);
        cells.entry(key).or_default().push(Target {
            id,
            platform,
            endpoint,
            p256dh,
            auth,
            kinds,
            radius_km,
            sent: serde_json::from_str(&sent).unwrap_or_default(),
        });
    }
    Ok(cells)
}

// One round: each cell's forecast is fetched once and shared by everyone in it.
// shortcut: alerts are worked out at the cell's centre (up to ~18 km from the user) and Open-Meteo's free
// tier (10 000 calls/day) covers ~100 cells at this pace; batch cells per request or self-host past that.
async fn send_round(
    state: &AppState,
    db: &sqlx::PgPool,
    vapid: &ES256KeyPair,
    contact: &str,
) -> Result<(), sqlx::Error> {
    let cells = load_targets(db).await?;
    let any = |kind: &str| cells.values().flatten().any(|t| t.wants(kind));
    let storm_list = if any("storms") {
        crate::storm_list(state).await.ok()
    } else {
        None
    };
    let now = unix_now();
    let mut pushed = 0;
    for ((la4, lo4), targets) in cells {
        let (lat, lon) = (la4 as f64 / 4.0, lo4 as f64 / 4.0);
        let base = [
            ("latitude", lat.to_string()),
            ("longitude", lon.to_string()),
            ("timezone", "auto".to_string()),
        ];
        let mut q = base.to_vec();
        q.extend([
            ("current", "precipitation".to_string()),
            ("hourly", HOURLY.to_string()),
            ("minutely_15", "precipitation".to_string()),
            ("forecast_days", "2".to_string()),
            ("forecast_minutely_15", "12".to_string()),
        ]);
        let forecast = match crate::fetch_json(&state.http, crate::FORECAST_URL, &q).await {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("push: pronóstico de la celda {lat},{lon}: {e}");
                continue;
            }
        };
        let aqi = if targets.iter().any(|t| t.wants("air")) {
            let mut q = base.to_vec();
            q.push(("current", "us_aqi".to_string()));
            crate::fetch_json(&state.http, crate::AIR_URL, &q)
                .await
                .inspect_err(|e| tracing::warn!("push: calidad del aire {lat},{lon}: {e}"))
                .ok()
                .and_then(|v| v["current"]["us_aqi"].as_f64())
        } else {
            None
        };
        let extreme = alerts::extreme(&forecast);
        let rain = alerts::rain(&forecast);
        let umbrella = alerts::umbrella(&forecast);
        let storms = storm_list
            .as_ref()
            .map_or(vec![], |l| alerts::storms(&crate::near_storms(l, lat, lon)));
        let mut rings: HashMap<i16, Option<Alert>> = HashMap::new();

        for mut t in targets {
            let mut due: Vec<(Alert, i64)> = vec![];
            if t.wants("start_end") {
                due.extend(rain.clone().map(|a| (a, RAIN_TTL)));
            }
            if t.wants("umbrella") {
                due.extend(umbrella.clone().map(|a| (a, UMBRELLA_TTL)));
            }
            if let (true, Some(km)) = (t.wants("radius"), t.radius_km) {
                let a = match rings.get(&km) {
                    Some(a) => a.clone(),
                    None => {
                        let a = ring(state, lat, lon, km).await;
                        rings.insert(km, a.clone());
                        a
                    }
                };
                due.extend(a.map(|a| (a, RAIN_TTL)));
            }
            if t.wants("extreme") {
                due.extend(extreme.iter().map(|a| (a.clone(), FORECAST_TTL)));
            }
            if t.wants("storms") {
                due.extend(storms.iter().map(|a| (a.clone(), FORECAST_TTL)));
            }
            due.extend(
                alerts::health(&forecast, aqi, &t.kinds)
                    .into_iter()
                    .map(|a| (a, FORECAST_TTL)),
            );

            let mut changed = false;
            for (a, ttl) in due {
                if now - t.sent.get(&a.key).copied().unwrap_or(0) < ttl {
                    continue;
                }
                match deliver(&state.http, vapid, state.fcm.as_deref(), contact, &t, &a).await {
                    // A gone endpoint (the browser unsubscribed) counts as sent so it isn't retried every
                    // round. shortcut: the row stays until the 60-day purge, as the privacy notice says;
                    // delete it here instead if that notice changes.
                    Outcome::Sent | Outcome::Gone => {
                        pushed += 1;
                        t.sent.insert(a.key, now);
                        changed = true;
                    }
                    Outcome::Failed => {}
                }
            }
            if changed {
                t.sent.retain(|_, at| now - *at < 86_400);
                sqlx::query("UPDATE push_subscriptions SET sent = $1::jsonb WHERE id = $2")
                    .bind(serde_json::to_string(&t.sent).unwrap_or_else(|_| "{}".into()))
                    .bind(t.id)
                    .execute(db)
                    .await?;
            }
        }
    }
    if pushed > 0 {
        tracing::info!("push: {pushed} avisos enviados");
    }
    Ok(())
}

// Rain on the ring `km` around the cell, through the same cached call as /api/nearby.
async fn ring(state: &AppState, lat: f64, lon: f64, km: i16) -> Option<Alert> {
    let body = crate::nearby_json(state, lat, lon, km as u32)
        .await
        .inspect_err(|e| tracing::warn!("push: anillo {lat},{lon}: {}", e.1))
        .ok()?;
    let v: Value = serde_json::from_slice(&body).ok()?;
    let points: Vec<(f64, f64)> = v["points"]
        .as_array()?
        .iter()
        .filter_map(|p| Some((p["bearing"].as_f64()?, p["mm"].as_f64()?)))
        .collect();
    alerts::nearby(&points, km)
}

/// Firebase Cloud Messaging for the Android app: a Google service account (FCM_SERVICE_ACCOUNT, the JSON
/// Firebase gives out) signs a short-lived token that authorizes each send.
pub struct Fcm {
    project: String,
    email: String,
    key: RS256KeyPair,
    token: tokio::sync::Mutex<Option<(String, i64)>>, // access token and when it expires (epoch s)
}

impl Fcm {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let field = |k: &str| {
            v[k].as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("falta {k}"))
        };
        Ok(Self {
            project: field("project_id")?,
            email: field("client_email")?,
            key: RS256KeyPair::from_pem(&field("private_key")?).map_err(|e| e.to_string())?,
            token: Default::default(),
        })
    }

    async fn access_token(&self, http: &reqwest::Client) -> Result<String, String> {
        let mut cached = self.token.lock().await;
        if let Some((t, exp)) = &*cached
            && *exp - unix_now() > 60
        {
            return Ok(t.clone());
        }
        #[derive(serde::Serialize, Deserialize)]
        struct Scope {
            scope: String,
        }
        let mut claims = Claims::with_custom_claims(
            Scope {
                scope: "https://www.googleapis.com/auth/firebase.messaging".into(),
            },
            Duration::from_secs(3_600).into(),
        )
        .with_issuer(&self.email)
        .with_audience("https://oauth2.googleapis.com/token");
        // Same clock skew trade-off as the VAPID token: back-date iat, and drop nbf (Google needs neither).
        claims.issued_at = claims.issued_at.map(|t| {
            t - web_push_native::jwt_simple::reexports::coarsetime::Duration::from_secs(60)
        });
        claims.invalid_before = None;
        let jwt = self.key.sign(claims).map_err(|e| e.to_string())?;
        let r = http
            .post("https://oauth2.googleapis.com/token")
            .header(
                axum::http::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            // A JWT is base64url and dots, so it needs no escaping (and reqwest's `form` feature stays off).
            .body(format!(
                "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={jwt}"
            ))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("OAuth {}", r.status()));
        }
        let body: Value = r.json().await.map_err(|e| e.to_string())?;
        let token = body["access_token"]
            .as_str()
            .ok_or("OAuth sin access_token")?
            .to_string();
        let ttl = body["expires_in"].as_i64().unwrap_or(3_000);
        *cached = Some((token.clone(), unix_now() + ttl));
        Ok(token)
    }
}

/// Data-only message with high priority: the app builds the notification itself (same look as its local ones).
async fn deliver_fcm(http: &reqwest::Client, fcm: Option<&Fcm>, t: &Target, a: &Alert) -> Outcome {
    let Some(fcm) = fcm else {
        return Outcome::Failed;
    };
    let token = match fcm.access_token(http).await {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("push: sin token de FCM: {e}");
            return Outcome::Failed;
        }
    };
    let body = json!({ "message": {
        "token": t.endpoint,
        "data": { "body": a.body, "tag": a.key },
        "android": { "priority": "HIGH", "ttl": format!("{}s", PUSH_TTL.as_secs()) },
    }});
    let url = format!(
        "https://fcm.googleapis.com/v1/projects/{}/messages:send",
        fcm.project
    );
    match http.post(url).bearer_auth(token).json(&body).send().await {
        Ok(r) if r.status().is_success() => Outcome::Sent,
        // 404 UNREGISTERED: the app was uninstalled or its token rotated. 400 INVALID_ARGUMENT: a made-up token.
        Ok(r) if matches!(r.status().as_u16(), 400 | 404) => Outcome::Gone,
        Ok(r) => {
            let status = r.status();
            let why: String = r
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect();
            tracing::warn!("push: FCM respondió {status} (suscripción {}): {why}", t.id);
            Outcome::Failed
        }
        Err(e) => {
            tracing::warn!("push: envío a FCM fallido (suscripción {}): {e}", t.id);
            Outcome::Failed
        }
    }
}

async fn deliver(
    http: &reqwest::Client,
    vapid: &ES256KeyPair,
    fcm: Option<&Fcm>,
    contact: &str,
    t: &Target,
    a: &Alert,
) -> Outcome {
    if t.platform == "android" {
        deliver_fcm(http, fcm, t, a).await
    } else {
        deliver_web(http, vapid, contact, t, a).await
    }
}

/// Encrypts `a` for the browser (RFC 8291), signs with VAPID and POSTs it to its push service.
async fn deliver_web(
    http: &reqwest::Client,
    vapid: &ES256KeyPair,
    contact: &str,
    t: &Target,
    a: &Alert,
) -> Outcome {
    let payload = json!({ "body": a.body, "tag": a.key }).to_string();
    let request = (|| -> Result<reqwest::Request, String> {
        let endpoint = t
            .endpoint
            .parse::<axum::http::Uri>()
            .map_err(|e| e.to_string())?;
        let keys = t.p256dh.as_deref().zip(t.auth.as_deref());
        let (p256dh, auth) = keys.ok_or("sin llaves")?;
        let ua_public = PublicKey::from_sec1_bytes(&b64(p256dh)?).map_err(|e| e.to_string())?;
        let auth = Auth::try_from(b64(auth)?.as_slice()).map_err(|e| e.to_string())?;
        let audience = format!(
            "{}://{}",
            endpoint.scheme_str().unwrap_or("https"),
            endpoint.host().unwrap_or("")
        );
        let mut built = WebPushBuilder::new(endpoint, ua_public, auth)
            .with_valid_duration(PUSH_TTL)
            .build(payload)
            .map_err(|e| e.to_string())?;
        // VAPID signed here instead of with `with_vapid`: that one stamps iat/nbf with this machine's "now",
        // and a clock a fraction of a second ahead of the push service's gets "invalid JWT" about half the
        // time. RFC 8292 only needs aud, exp and sub.
        let mut claims = Claims::create(PUSH_TTL.into())
            .with_audience(audience)
            .with_subject(contact);
        claims.issued_at = None;
        claims.invalid_before = None;
        let token = vapid.sign(claims).map_err(|e| e.to_string())?;
        let k = Base64UrlUnpadded::encode_string(
            &vapid.public_key().public_key().to_bytes_uncompressed(),
        );
        let header = format!("vapid t={token}, k={k}")
            .parse()
            .map_err(|e: axum::http::header::InvalidHeaderValue| e.to_string())?;
        built
            .headers_mut()
            .insert(axum::http::header::AUTHORIZATION, header);
        reqwest::Request::try_from(built).map_err(|e| e.to_string())
    })();
    let request = match request {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("push: suscripción {} ilegible: {e}", t.id);
            return Outcome::Gone;
        }
    };
    match http.execute(request).await {
        Ok(r) if r.status().is_success() => Outcome::Sent,
        Ok(r) if matches!(r.status().as_u16(), 404 | 410) => Outcome::Gone,
        Ok(r) => {
            let status = r.status();
            let why: String = r
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect();
            tracing::warn!(
                "push: servicio respondió {status} (suscripción {}): {why}",
                t.id
            );
            Outcome::Failed
        }
        Err(e) => {
            tracing::warn!("push: envío fallido (suscripción {}): {e}", t.id);
            Outcome::Failed
        }
    }
}

/// `cargo run -- push-test`: one test notification to every subscription in DEV, to check the whole chain.
pub async fn send_test(
    http: &reqwest::Client,
    db: &sqlx::PgPool,
    vapid: &ES256KeyPair,
    fcm: Option<&Fcm>,
    contact: &str,
) {
    let cells = load_targets(db)
        .await
        .unwrap_or_else(|e| panic!("postgres: {e}"));
    let a = Alert {
        key: "test".into(),
        body: "Prueba de avisos en tiempo real.".into(),
    };
    for t in cells.values().flatten() {
        let r = match deliver(http, vapid, fcm, contact, t, &a).await {
            Outcome::Sent => "enviado",
            Outcome::Gone => "ya no existe",
            Outcome::Failed => "falló",
        };
        tracing::info!("push-test: suscripción {}: {r}", t.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(endpoint: &str, lat: f64, kinds: &[&str]) -> Subscribe {
        Subscribe {
            endpoint: endpoint.into(),
            platform: None,
            keys: Some(Keys {
                p256dh: "BNcRdreALRFXTkOOUHK1EtK2wtaz5Ry4YfYCA_0QTpQtUbVlUls0VJXg7A8u-Ts1XbjhazAkj7I99e8QcYP7DkM".into(),
                auth: "tBHItJI5svbpez7KI4CCXg".into(),
            }),
            lat,
            lon: -103.39,
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
            radius_km: None,
        }
    }

    const FCM: &str = "https://fcm.googleapis.com/fcm/send/abc:123";

    #[test]
    fn accepts_a_browser_subscription_and_rounds_the_cell() {
        let v = validate(sub(FCM, 20.7618, &["air", "uv", "air"])).unwrap();
        assert_eq!((v.cell_lat, v.cell_lon), (20.75, -103.5));
        assert_eq!(v.kinds, ["air", "uv"]);
        assert!(
            validate(sub(
                "https://wns2-by3p.notify.windows.com/w/?token=x",
                0.0,
                &["storms"]
            ))
            .is_ok()
        );
    }

    #[test]
    fn refuses_hosts_that_are_not_push_services() {
        for bad in [
            "http://fcm.googleapis.com/fcm/send/x",      // not https
            "https://fcm.googleapis.com:8443/x",         // odd port
            "https://evil.example/fcm.googleapis.com",   // host is what counts
            "https://fcm.googleapis.com.evil.example/x", // suffix trick
            "https://user@fcm.googleapis.com/x",         // credentials
            "https://127.0.0.1/x",
            "not a url",
        ] {
            assert!(validate(sub(bad, 0.0, &["air"])).is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_bad_coordinates_keys_and_kinds() {
        assert!(validate(sub(FCM, 91.0, &["air"])).is_err());
        assert!(validate(sub(FCM, f64::NAN, &["air"])).is_err());
        assert!(validate(sub(FCM, 0.0, &[])).is_err());
        assert!(validate(sub(FCM, 0.0, &["air", "rain-start"])).is_err());
        let mut s = sub(FCM, 0.0, &["air"]);
        s.keys.as_mut().unwrap().auth = "no/slash+".into();
        assert!(validate(s).is_err());
    }

    #[test]
    fn android_registers_with_a_token_and_no_keys() {
        let android = |endpoint: &str, keys: bool| {
            let mut s = sub(endpoint, 20.7, &["uv"]);
            s.platform = Some("android".into());
            if !keys {
                s.keys = None;
            }
            validate(s)
        };
        let token = "dQw4w9WgXcQ:APA91bHun4MxP5egoKMwt2KZFBaFUH-1RYqx";
        let v = android(token, false).unwrap();
        assert_eq!((v.platform, v.p256dh), ("android", None));
        assert!(android(token, true).is_err()); // a token with web keys is neither
        assert!(android("https://fcm.googleapis.com/fcm/send/abc", false).is_err());
        assert!(android("short", false).is_err());
        let mut web = sub(FCM, 0.0, &["air"]);
        web.keys = None;
        assert!(validate(web).is_err()); // a browser must send its keys
    }

    #[test]
    fn radius_needs_a_known_distance() {
        assert!(validate(sub(FCM, 0.0, &["radius"])).is_err());
        let mut s = sub(FCM, 0.0, &["radius", "start_end"]);
        s.radius_km = Some(25);
        assert_eq!(validate(s).unwrap().radius_km, Some(25));
        let mut s = sub(FCM, 0.0, &["radius"]);
        s.radius_km = Some(7);
        assert!(validate(s).is_err());
        // Without the ring, a stray radius is dropped instead of stored.
        let mut s = sub(FCM, 0.0, &["air"]);
        s.radius_km = Some(25);
        assert_eq!(validate(s).unwrap().radius_km, None);
    }

    fn seen(status: Status, changes: i16, window_age: f64, status_age: f64) -> Seen {
        Seen {
            status,
            changes,
            window_age,
            status_age,
        }
    }

    #[test]
    fn bursts_raise_the_status_once_each() {
        assert_eq!(track(None).status, Status::Ok);
        // Fifth change inside the window stays ok; the sixth flags a warning.
        assert_eq!(
            track(Some(&seen(Status::Ok, 4, 10.0, 0.0))).status,
            Status::Ok
        );
        let n = track(Some(&seen(Status::Ok, 5, 10.0, 0.0)));
        assert_eq!(
            (n.status, n.changes, n.status_changed),
            (Status::Warning, 6, true)
        );
        // More calls in the same burst don't escalate again…
        assert_eq!(
            track(Some(&seen(Status::Warning, 6, 12.0, 2.0))).status,
            Status::Warning
        );
        // …a later burst from a warned endpoint does.
        assert_eq!(
            track(Some(&seen(Status::Warning, 5, 5.0, 600.0))).status,
            Status::Bot
        );
    }

    #[test]
    fn quiet_time_resets_the_window_and_forgives_warnings() {
        let n = track(Some(&seen(Status::Ok, 5, 31.0, 0.0)));
        assert_eq!((n.changes, n.new_window, n.status), (1, true, Status::Ok));
        let n = track(Some(&seen(Status::Warning, 1, 3_600.0, 90_000.0)));
        assert_eq!((n.status, n.status_changed), (Status::Ok, true));
        assert_eq!(
            track(Some(&seen(Status::Bot, 1, 99_999.0, 999_999.0))).status,
            Status::Bot
        );
    }
}
