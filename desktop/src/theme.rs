//! Same palette as the web and mobile (Tailwind sky / slate / amber / indigo; mobile Theme.kt).

use crate::charts::rgb;
use iced::Color;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub gradient: [Color; 3],
    pub fg: Color,
    pub muted: Color,
    pub faint: Color,
    pub card: Color,
    pub accent: Color,
    pub max: Color,
    pub min: Color,
    pub sun: Color,
    pub moon: Color,
}

const fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn palette(dark: bool) -> Palette {
    let fg = if dark { Color::WHITE } else { rgb(0x0F172A) };
    let base = Palette {
        gradient: [rgb(0x7DD3FC), rgb(0xE0F2FE), rgb(0xF8FAFC)],
        fg,
        muted: alpha(fg, 0.62),
        faint: alpha(fg, 0.1),
        card: alpha(Color::WHITE, 0.55),
        accent: rgb(0x0369A1),
        max: rgb(0xD97706),
        min: rgb(0x4F46E5),
        sun: rgb(0xFBBF24),
        moon: rgb(0x60A5FA),
    };
    if !dark {
        return base;
    }
    Palette {
        gradient: [rgb(0x0B1D45), rgb(0x06122E), rgb(0x020617)],
        card: alpha(Color::WHITE, 0.1),
        accent: rgb(0x7DD3FC),
        max: rgb(0xFBBF24),
        min: rgb(0xA5B4FC),
        ..base
    }
}

pub const DANGER: Color = Color {
    r: 0.937,
    g: 0.267,
    b: 0.267,
    a: 1.0,
}; // #EF4444
pub const WARN: Color = Color {
    r: 0.961,
    g: 0.620,
    b: 0.043,
    a: 1.0,
}; // #F59E0B

pub fn tint(c: Color, a: f32) -> Color {
    alpha(c, a)
}
