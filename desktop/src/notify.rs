//! System notifications with the web's rules (web/src/lib/notify.ts): each key shows at most once per ttl,
//! remembered on disk so a restart doesn't repeat them. Windows toasts, notify-send on Linux, osascript on macOS.

use crate::location::config_file;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 24 * HOUR_MS;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub start_end: bool,
    pub umbrella: bool,
    pub radius: bool,
    pub km: u32, // 10, 25 or 50 (what /api/nearby accepts)
    pub extreme: bool,
    pub storms: bool,
    pub health: [bool; 7], // one per weather::HEALTH_IDS
}

// Unlike the web (all off until the browser grants permission), a desktop app may notify from the start.
impl Default for Settings {
    fn default() -> Self {
        Settings {
            start_end: true,
            umbrella: true, // once a day at most
            radius: false,
            km: 25,
            extreme: true,
            storms: true,
            health: [false; 7], // opt-in: some (humidity) fire almost daily in humid places
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    settings: Settings,
    sent: HashMap<String, u64>, // key → last shown, ms since epoch
}

fn read() -> Stored {
    config_file("notify.json")
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write(s: &Stored) {
    let Some(path) = config_file("notify.json") else {
        return;
    };
    let result = std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&path, serde_json::to_vec(s).unwrap()));
    if let Err(e) = result {
        eprintln!("notify file: {e}");
    }
}

pub fn load() -> Settings {
    read().settings
}

pub fn save(settings: Settings) {
    let mut s = read();
    s.settings = settings;
    write(&s);
}

// Whether `key` may show now; records it if so and forgets entries older than a day (web: send()).
fn due(sent: &mut HashMap<String, u64>, key: &str, now: u64, ttl: u64) -> bool {
    if sent.get(key).is_some_and(|t| now.saturating_sub(*t) < ttl) {
        return false;
    }
    sent.retain(|_, t| now.saturating_sub(*t) <= DAY_MS);
    sent.insert(key.to_string(), now);
    true
}

/// Shows `body` unless the same `key` was shown less than `ttl` ms ago.
pub fn send(body: &str, key: &str, ttl: u64) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut s = read();
    if !due(&mut s.sent, key, now, ttl) {
        return;
    }
    write(&s);
    if let Err(e) = show("Clima", body) {
        eprintln!("notification: {e}");
    }
}

#[cfg(windows)]
const AUMID: &str = "WeatherViwer.Desktop";

#[cfg(windows)]
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<windows::UI::Notifications::ToastNotification>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(windows)]
fn show(title: &str, body: &str) -> Result<(), String> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;

    register();
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let xml = format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        esc(title),
        esc(body)
    );
    let run = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        // Works while the app runs (it always does, in the tray): clicking the toast opens the window.
        toast.Activated(&TypedEventHandler::new(|_, _| {
            crate::tray::emit(crate::tray::Shell::Open);
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)?;
        // The click handler only fires while the toast object is alive: keep the last few.
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            s.push(toast);
            if s.len() > 5 {
                s.remove(0);
            }
        });
        Ok(())
    };
    run().map_err(|e| e.to_string())
}

// An unpackaged app's toasts need its AppUserModelID registered (name and icon shown on the toast).
#[cfg(windows)]
fn register() {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::{HSTRING, PCWSTR};

    let icon = config_file("icon.png").filter(|p| {
        p.exists()
            || std::fs::create_dir_all(p.parent().unwrap())
                .and_then(|_| std::fs::write(p, include_bytes!("../assets/icon.png")))
                .is_ok()
    });
    let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{AUMID}"));
    let mut values = vec![("DisplayName", "Weather Viwer".to_string())];
    if let Some(icon) = icon {
        values.push(("IconUri", icon.display().to_string()));
    }
    for (name, value) in values {
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: valid null-terminated UTF-16 buffers that outlive the call.
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                PCWSTR(HSTRING::from(name).as_ptr()),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            );
        }
    }
}

// The system's own notifier, through the tool every desktop ships: no D-Bus or Cocoa bindings to carry.
// shortcut: clicking the notification doesn't open the window here (Windows does); switch to notify-rust if that's wanted.
#[cfg(target_os = "linux")]
fn show(title: &str, body: &str) -> Result<(), String> {
    // freedesktop notifications (GNOME, KDE, XFCE…), via libnotify's notify-send.
    run(std::process::Command::new("notify-send").args([
        "--app-name=Weather Viwer",
        "--icon=weather-few-clouds",
        title,
        body,
    ]))
}

#[cfg(target_os = "macos")]
fn show(title: &str, body: &str) -> Result<(), String> {
    // AppleScript string literal: escape backslashes and quotes.
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let script = format!("display notification {} with title {}", q(body), q(title));
    run(std::process::Command::new("osascript").args(["-e", &script]))
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn show(title: &str, body: &str) -> Result<(), String> {
    eprintln!("{title}: {body}");
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn run(cmd: &mut std::process::Command) -> Result<(), String> {
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{:?} terminó con {s}", cmd.get_program())),
        Err(e) => Err(format!("{:?}: {e}", cmd.get_program())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_shows_once_per_ttl_and_old_entries_are_dropped() {
        let mut sent = HashMap::new();
        assert!(due(&mut sent, "a", 1_000, HOUR_MS));
        assert!(!due(&mut sent, "a", 1_000 + HOUR_MS - 1, HOUR_MS));
        assert!(due(&mut sent, "a", 1_000 + HOUR_MS, HOUR_MS));
        sent.insert("old".into(), 0);
        assert!(due(&mut sent, "b", 2 * DAY_MS, HOUR_MS));
        assert!(!sent.contains_key("old"));
    }
}
