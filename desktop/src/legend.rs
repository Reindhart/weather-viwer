//! Map legends, ported from web/src/lib/legend.ts (mobile Legend.kt). Colors are the providers' own
//! palettes (ARGB), so they match the tiles.

pub struct Level {
    pub label: &'static str,
    pub detail: &'static str,
    pub color: u32,
}

pub struct Scale {
    pub id: &'static str,
    pub title: &'static str,
    pub unit: &'static str,
    pub stops: &'static [(i32, u32)],
}

const fn lv(label: &'static str, detail: &'static str, color: u32) -> Level {
    Level {
        label,
        detail,
        color,
    }
}

// RainViewer "Universal Blue" (scheme 2), the only one on the free tier. mm/h from Marshall-Palmer.
pub const RAIN_LEVELS: [Level; 7] = [
    lv("Llovizna", "10 dBZ · 0.1 mm/h", 0xFFCEC087),
    lv("Lluvia ligera", "20 dBZ · 0.5 mm/h", 0xFF00A3E0),
    lv("Lluvia moderada", "30 dBZ · 2.5 mm/h", 0xFF005588),
    lv("Lluvia fuerte", "40 dBZ · 10 mm/h", 0xFFFFAA00),
    lv("Chaparrón", "50 dBZ · 50 mm/h", 0xFFC10000),
    lv("Lluvia extrema", "55 dBZ · 100 mm/h", 0xFFFFAAFF),
    lv(
        "Lluvia extrema (posible granizo)",
        "60+ dBZ · 205 mm/h",
        0xFFFF77FF,
    ),
];

pub const SNOW_LEVELS: [Level; 4] = [
    lv("Nevada ligera", "10 dBZ", 0xFFBFFFFF),
    lv("Nevada moderada", "25 dBZ", 0xFF5F9FFF),
    lv("Nevada intensa", "40 dBZ", 0xFF2F6FFF),
    lv("Nevada muy intensa", "55+ dBZ", 0xFF003FFF),
];

// OpenWeather Weather Maps 1.0 palettes (their layer docs), in the order the chips show them.
pub const OWM_SCALES: [Scale; 4] = [
    Scale {
        id: "clouds_new",
        title: "Nubes (modelo)",
        unit: "%",
        stops: &[(0, 0x00FFFFFF), (50, 0x80FAFAFF), (100, 0xFFF4F4FF)],
    },
    Scale {
        id: "temp_new",
        title: "Temperatura",
        unit: "°C",
        stops: &[
            (-40, 0xFF821692),
            (-30, 0xFF8257DB),
            (-20, 0xFF208CEC),
            (-10, 0xFF20C4E8),
            (0, 0xFF23DDDD),
            (10, 0xFFC2FF28),
            (20, 0xFFFFF028),
            (25, 0xFFFFC228),
            (30, 0xFFFC8014),
        ],
    },
    // OpenWeather defines it in m/s: 1, 5, 15, 25, 50.
    Scale {
        id: "wind_new",
        title: "Viento",
        unit: "km/h",
        stops: &[
            (4, 0x00FFFFFF),
            (18, 0x66EECECE),
            (54, 0xB3B364BC),
            (90, 0xCC3F213B),
            (180, 0xE6744CAC),
        ],
    },
    Scale {
        id: "pressure_new",
        title: "Presión",
        unit: "hPa",
        stops: &[
            (940, 0xFF0073FF),
            (960, 0xFF00AAFF),
            (980, 0xFF4BD0D6),
            (1000, 0xFF8DE7C7),
            (1010, 0xFFB0F720),
            (1020, 0xFFF0B800),
            (1040, 0xFFFB5515),
            (1060, 0xFFF3363B),
            (1080, 0xFFC60000),
        ],
    },
];

/// Radar legend colour (ARGB) for a rain rate in mm/h, on the legend's bands; None when too light to draw.
pub fn rain_color(mm_per_hour: f64) -> Option<u32> {
    const STOPS: [f64; 7] = [0.1, 0.5, 2.5, 10.0, 50.0, 100.0, 205.0];
    STOPS
        .iter()
        .rposition(|s| mm_per_hour >= *s)
        .map(|i| RAIN_LEVELS[i].color)
}

pub fn argb(c: u32) -> iced::Color {
    iced::Color::from_rgba8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        (c >> 24) as f32 / 255.0,
    )
}
