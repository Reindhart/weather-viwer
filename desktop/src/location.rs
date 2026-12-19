//! Where the forecast is for: the OS location (Windows Location API) or a place picked in the search,
//! which is remembered between runs.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

// %APPDATA%\weather-viwer on Windows, $XDG_CONFIG_HOME or ~/.config elsewhere.
pub fn config_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("weather-viwer").join(name))
}

/// The place picked in the search, if any (otherwise the app follows the OS location).
pub fn load_saved() -> Option<Place> {
    let place: Place =
        serde_json::from_slice(&std::fs::read(config_file("location.json")?).ok()?).ok()?;
    ((-90.0..=90.0).contains(&place.lat) && (-180.0..=180.0).contains(&place.lon)).then_some(place)
}

pub fn save(place: Option<&Place>) {
    let Some(path) = config_file("location.json") else {
        return;
    };
    let result = match place {
        Some(p) => std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(&path, serde_json::to_vec(p).unwrap())),
        None => std::fs::remove_file(&path).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        }),
    };
    if let Err(e) = result {
        eprintln!("location file: {e}");
    }
}

/// Current position from the OS. Errors when location is off, denied or unsupported.
pub async fn locate() -> Result<(f64, f64), String> {
    imp::locate().await
}

/// Whether the OS can tell where we are; elsewhere the place comes from the search.
pub const AUTOMATIC: bool = cfg!(windows);

#[cfg(windows)]
mod imp {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};

    pub async fn locate() -> Result<(f64, f64), String> {
        let err = |e: windows::core::Error| e.message().to_string();
        // Unpackaged desktop apps may not get a prompt; a refusal here means location is off for apps.
        if let Ok(op) = Geolocator::RequestAccessAsync() {
            if op.await.map_err(err)? == GeolocationAccessStatus::Denied {
                return Err("ubicación desactivada".into());
            }
        }
        // A fix up to 10 min old is fine for a forecast; give up after 10 s instead of waiting forever.
        let span = |secs: i64| windows::Foundation::TimeSpan {
            duration: secs * 10_000_000,
        };
        let pos = Geolocator::new()
            .map_err(err)?
            .GetGeopositionAsyncWithAgeAndTimeout(span(600), span(10))
            .map_err(err)?
            .await
            .map_err(err)?;
        let p = pos
            .Coordinate()
            .and_then(|c| c.Point())
            .and_then(|p| p.Position())
            .map_err(err)?;
        Ok((p.Latitude, p.Longitude))
    }
}

#[cfg(not(windows))]
mod imp {
    // shortcut: OS location only on Windows; add geoclue (Linux) / CoreLocation (macOS) when those builds matter.
    pub async fn locate() -> Result<(f64, f64), String> {
        Err("ubicación del sistema no disponible en esta plataforma".into())
    }
}
