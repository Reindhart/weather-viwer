//! Display units, same choices and rounding as web/src/lib/units.ts and mobile/.../Settings.kt. Data stays
//! metric (°C, km/h, hPa): only what the screen shows is converted; alerts, glossary bands and map legends
//! keep metric units. Saved in units.json next to notify.json.

use crate::location::config_file;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Temp {
    #[default]
    C,
    F,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Wind {
    #[default]
    Kmh,
    Ms,
    Mph,
    Kn,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Pressure {
    #[default]
    Hpa,
    Mbar,
    InHg,
    MmHg,
}

pub const TEMPS: [(Temp, &str); 2] = [(Temp::C, "°C"), (Temp::F, "°F")];
pub const WINDS: [(Wind, &str); 4] = [
    (Wind::Kmh, "km/h"),
    (Wind::Ms, "m/s"),
    (Wind::Mph, "mph"),
    (Wind::Kn, "nudos"),
];
pub const PRESSURES: [(Pressure, &str); 4] = [
    (Pressure::Hpa, "hPa"),
    (Pressure::Mbar, "mbar"),
    (Pressure::InHg, "inHg"),
    (Pressure::MmHg, "mmHg"),
];

fn label<T: PartialEq + Copy>(table: &[(T, &'static str)], v: T) -> &'static str {
    table.iter().find(|(k, _)| *k == v).map_or("", |(_, l)| l)
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Units {
    pub temp: Temp,
    pub wind: Wind,
    pub pressure: Pressure,
}

impl Units {
    /// Degrees in the chosen scale, unrounded (for charts: the shape is the same, the labels change).
    pub fn tf(&self, c: f64) -> f64 {
        if self.temp == Temp::F {
            c * 9.0 / 5.0 + 32.0
        } else {
            c
        }
    }
    /// Whole degrees, "24".
    pub fn t(&self, c: f64) -> String {
        format!("{}", self.tf(c).round() as i64)
    }
    /// "24°", the unit implied by the header and the big reading.
    pub fn deg(&self, c: f64) -> String {
        format!("{}°", self.t(c))
    }
    pub fn temp_label(&self) -> &'static str {
        label(&TEMPS, self.temp)
    }
    pub fn wind_value(&self, kmh: f64) -> String {
        let k = match self.wind {
            Wind::Kmh => 1.0,
            Wind::Ms => 3.6,
            Wind::Mph => 1.609344,
            Wind::Kn => 1.852,
        };
        format!("{}", (kmh / k * 10.0).round() / 10.0)
    }
    /// "12 km/h", with a no-break space so the unit never wraps alone.
    pub fn wind(&self, kmh: f64) -> String {
        format!("{}\u{a0}{}", self.wind_value(kmh), label(&WINDS, self.wind))
    }
    pub fn pressure_value(&self, hpa: f64) -> String {
        match self.pressure {
            Pressure::InHg => format!("{}", (hpa * 0.02953 * 100.0).round() / 100.0),
            Pressure::MmHg => format!("{}", (hpa * 0.750062).round()),
            Pressure::Hpa | Pressure::Mbar => format!("{}", hpa.round()),
        }
    }
    pub fn pressure_label(&self) -> &'static str {
        label(&PRESSURES, self.pressure)
    }
    pub fn pressure(&self, hpa: f64) -> String {
        format!(
            "{}\u{a0}{}",
            self.pressure_value(hpa),
            self.pressure_label()
        )
    }
}

pub fn load() -> Units {
    config_file("units.json")
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(u: Units) {
    let Some(path) = config_file("units.json") else {
        return;
    };
    let result = std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&path, serde_json::to_vec(&u).unwrap()));
    if let Err(e) = result {
        eprintln!("units file: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert_like_the_web() {
        let m = Units::default();
        let us = Units {
            temp: Temp::F,
            wind: Wind::Kn,
            pressure: Pressure::InHg,
        };
        assert_eq!(m.t(21.6), "22");
        assert_eq!(us.t(20.0), "68");
        assert_eq!(m.wind(12.04), "12\u{a0}km/h");
        assert_eq!(us.wind(18.52), "10\u{a0}nudos");
        assert_eq!(us.pressure(1013.25), "29.92\u{a0}inHg");
        let mm = Units {
            pressure: Pressure::MmHg,
            ..us
        };
        assert_eq!(mm.pressure(1013.25), "760\u{a0}mmHg");
        // An unknown value resets to the defaults; a missing field takes its own default.
        let u: Units = serde_json::from_str(r#"{"temp":"F","wind":"Nope"}"#).unwrap_or_default();
        assert_eq!(u, Units::default());
        let u: Units = serde_json::from_str(r#"{"temp":"F"}"#).unwrap();
        assert_eq!(u.temp, Temp::F);
    }
}
