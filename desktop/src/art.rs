//! Original drawings: the penguin mascot on its weather sky (ported from mobile's Art.kt, same 100×100 geometry),
//! the six gauge dials and the temperature range bar (mobile's Gauges.kt / Charts.kt).
//! Frame transforms don't scale stroke widths in iced, so the 100-unit art is mapped to pixels by hand (`Map`).

use crate::charts::rgb;
use crate::theme::{Palette, tint};
use crate::weather::{Backdrop, Mascot};
use iced::alignment::Vertical;
use iced::widget::canvas::{
    self, Frame, Geometry, LineCap, LineDash, Path, Stroke, Text,
    gradient::Linear,
    path::{Arc, arc::Elliptical},
};
use iced::widget::text::Alignment;
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, mouse};
use std::f32::consts::PI;

fn argb(hex: u32, a: f32) -> Color {
    Color { a, ..rgb(hex) }
}

// 100-unit art box → pixels.
#[derive(Clone, Copy)]
struct Map {
    x: f32,
    y: f32,
    k: f32,
}

impl Map {
    fn p(self, x: f32, y: f32) -> Point {
        Point::new(self.x + x * self.k, self.y + y * self.k)
    }
    fn u(self, v: f32) -> f32 {
        v * self.k
    }
    fn circle(self, f: &mut Frame, x: f32, y: f32, r: f32, c: Color) {
        f.fill(&Path::circle(self.p(x, y), self.u(r)), c);
    }
    // Ellipse inside the box (l, t, r, b), rotated `deg` clockwise about `pivot`.
    fn oval(self, f: &mut Frame, l: f32, t: f32, r: f32, b: f32, c: Color) {
        f.fill(&self.oval_path(l, t, r, b, 0.0), c);
    }
    fn oval_path(self, l: f32, t: f32, r: f32, b: f32, deg: f32) -> Path {
        Path::new(|p| {
            p.ellipse(Elliptical {
                center: self.p((l + r) / 2.0, (t + b) / 2.0),
                radii: Vector::new(self.u((r - l) / 2.0), self.u((b - t) / 2.0)),
                rotation: Radians(deg.to_radians()),
                start_angle: Radians(0.0),
                end_angle: Radians(2.0 * PI),
            });
            p.close();
        })
    }
    fn rrect(self, f: &mut Frame, l: f32, t: f32, r: f32, b: f32, rad: f32, c: Color) {
        f.fill(
            &Path::rounded_rectangle(
                self.p(l, t),
                Size::new(self.u(r - l), self.u(b - t)),
                self.u(rad).into(),
            ),
            c,
        );
    }
    fn line(self, f: &mut Frame, a: (f32, f32), b: (f32, f32), w: f32, c: Color) {
        f.stroke(
            &Path::line(self.p(a.0, a.1), self.p(b.0, b.1)),
            pen(c, self.u(w)),
        );
    }
}

fn pen(c: Color, w: f32) -> Stroke<'static> {
    Stroke::default()
        .with_color(c)
        .with_width(w)
        .with_line_cap(LineCap::Round)
}

fn lerp(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgb(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
    )
}

const NAVY: u32 = 0x1E293B;
const INK: u32 = 0x0F172A;
const SNOW: u32 = 0xF8FAFC;
const ORANGE: u32 = 0xF97316;

fn sky(b: Backdrop) -> (u32, u32) {
    match b {
        Backdrop::ClearDay => (0x38BDF8, 0xBAE6FD),
        Backdrop::ClearNight => (0x1E1B4B, 0x3730A3),
        Backdrop::Cloudy => (0x64748B, 0x94A3B8),
        Backdrop::Fog => (0x94A3B8, 0xCBD5E1),
        Backdrop::Rain => (0x334155, 0x475569),
        Backdrop::Storm => (0x0F172A, 0x334155),
        Backdrop::Snow => (0x93C5FD, 0xE0F2FE),
    }
}

const STARS: [(f32, f32); 7] = [
    (10.0, 12.0),
    (24.0, 30.0),
    (40.0, 8.0),
    (58.0, 22.0),
    (15.0, 48.0),
    (90.0, 46.0),
    (68.0, 6.0),
];
const DROPS: [(f32, f32); 10] = [
    (8.0, 10.0),
    (20.0, 42.0),
    (33.0, 20.0),
    (12.0, 70.0),
    (86.0, 30.0),
    (92.0, 62.0),
    (78.0, 5.0),
    (60.0, 12.0),
    (6.0, 90.0),
    (95.0, 85.0),
];

/// The mascot on its sky, filling the largest centered square. `t` is the animation clock in seconds:
/// a slow bob, and every 4 s a short pose (a wave, or a happy blink); rain, snow, stars and z's move on their own.
pub struct Penguin {
    pub m: Mascot,
    pub t: f32,
}

impl<M> canvas::Program<M> for Penguin {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let s = Map {
            x: (bounds.width - side) / 2.0,
            y: (bounds.height - side) / 2.0,
            k: side / 100.0,
        };
        scene(&mut f, s, self.m, self.t);
        vec![f.into_geometry()]
    }
}

fn cloud(f: &mut Frame, s: Map, cx: f32, cy: f32, r: f32, c: Color) {
    s.circle(f, cx - r * 0.9, cy + r * 0.25, r * 0.7, c);
    s.circle(f, cx, cy - r * 0.1, r, c);
    s.circle(f, cx + r * 0.95, cy + r * 0.3, r * 0.62, c);
    s.rrect(
        f,
        cx - r * 1.55,
        cy + r * 0.2,
        cx + r * 1.55,
        cy + r * 0.92,
        r * 0.36,
        c,
    );
}

fn wave01(t: f32, speed: f32, phase: f32) -> f32 {
    0.5 + 0.5 * (t * speed + phase).sin()
}

fn scene(f: &mut Frame, s: Map, m: Mascot, t: f32) {
    let (top, bottom) = sky(m.backdrop);
    let (top, bottom) = (rgb(top), rgb(bottom));
    f.fill(
        &Path::rounded_rectangle(
            s.p(0.0, 0.0),
            Size::new(s.u(100.0), s.u(100.0)),
            s.u(16.0).into(),
        ),
        Linear::new(s.p(0.0, 0.0), s.p(0.0, 100.0))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom),
    );
    let pose = t.rem_euclid(4.0) >= 3.4;
    // No with_clip here: iced layers clipped drawings under the frame's own fills (the sky).
    {
        match m.backdrop {
            Backdrop::ClearDay => {
                s.circle(
                    f,
                    82.0,
                    20.0,
                    20.0 * (1.0 + 0.06 * wave01(t, 1.0, 0.0)),
                    argb(0xFDE68A, 0.33),
                );
                s.circle(f, 82.0, 20.0, 12.0, rgb(0xFBBF24));
            }
            Backdrop::ClearNight => {
                // Crescent: the moon, then a sky-colored disc over it (iced paths have no boolean ops).
                s.circle(f, 80.0, 20.0, 11.0, rgb(0xFDE68A));
                s.circle(f, 85.0, 17.0, 10.0, lerp(top, bottom, 0.17));
                for (i, (x, y)) in STARS.iter().enumerate() {
                    let a = 0.35 + 0.65 * wave01(t, 1.7, i as f32);
                    s.circle(f, *x, *y, 1.2, argb(0xFFFFFF, a));
                }
            }
            Backdrop::Cloudy => {
                cloud(
                    f,
                    s,
                    22.0 + 4.0 * wave01(t, 0.6, 0.0),
                    24.0,
                    10.0,
                    argb(0xF1F5F9, 0.55),
                );
                cloud(f, s, 80.0, 16.0, 8.0, argb(0xF1F5F9, 0.4));
            }
            Backdrop::Fog => {
                for (i, y) in [18.0, 32.0, 46.0].into_iter().enumerate() {
                    let dx = 4.0 * wave01(t, 0.6, i as f32 * 1.3);
                    s.rrect(
                        f,
                        8.0 + dx,
                        y,
                        92.0 + dx,
                        y + 4.5,
                        2.25,
                        argb(0xFFFFFF, 0.35),
                    );
                }
            }
            Backdrop::Rain | Backdrop::Storm => {
                let storm = m.backdrop == Backdrop::Storm;
                let c = if storm {
                    argb(0x475569, 0.6)
                } else {
                    argb(0xE2E8F0, 0.35)
                };
                cloud(f, s, 24.0, 18.0, 9.0, c);
                for (x, y) in DROPS {
                    let yy = (y + t * 45.0).rem_euclid(100.0);
                    s.line(f, (x, yy), (x - 2.0, yy + 6.0), 1.2, argb(0x7DD3FC, 0.7));
                }
                if storm {
                    let bolt = Path::new(|b| {
                        b.move_to(s.p(82.0, 10.0));
                        for (x, y) in [
                            (74.0, 26.0),
                            (80.0, 26.0),
                            (76.0, 40.0),
                            (88.0, 21.0),
                            (82.0, 21.0),
                        ] {
                            b.line_to(s.p(x, y));
                        }
                        b.close();
                    });
                    f.fill(&bolt, argb(0xFACC15, if pose { 1.0 } else { 0.75 }));
                }
            }
            Backdrop::Snow => {
                for (i, (x, y)) in DROPS.iter().enumerate() {
                    let yy = (y + t * 12.0).rem_euclid(100.0);
                    let r = if i % 2 == 0 { 1.6 } else { 1.1 };
                    s.circle(f, *x, yy, r, argb(0xFFFFFF, 0.9));
                }
            }
        }
    }
    // The penguin stands bottom-center at 94 % of the height and bobs up to 2 units.
    let bob = 1.0 - (PI * t / 2.0).cos();
    let k = 0.94;
    penguin(
        f,
        Map {
            x: s.x + s.u(3.0),
            y: s.y + s.u(6.0 - bob),
            k: s.k * k,
        },
        m,
        pose,
        t,
    );
}

fn flipper(f: &mut Frame, s: Map, px: f32, py: f32, deg: f32) {
    let a = deg.to_radians();
    let (cx, cy) = (px - 12.0 * a.sin(), py + 12.0 * a.cos());
    f.fill(
        &s.oval_path(cx - 5.0, cy - 14.0, cx + 5.0, cy + 14.0, deg),
        rgb(NAVY),
    );
}

fn penguin(f: &mut Frame, s: Map, m: Mascot, pose: bool, t: f32) {
    let wave = pose && !m.umbrella && !m.sleepy;
    s.oval(f, 28.0, 93.0, 72.0, 99.0, argb(0x000000, 0.2));
    s.oval(f, 32.0, 89.0, 47.0, 97.0, rgb(ORANGE));
    s.oval(f, 53.0, 89.0, 68.0, 97.0, rgb(ORANGE));

    if m.umbrella {
        umbrella(f, s);
    }
    flipper(f, s, 31.0, 56.0, 18.0);
    let right = if wave {
        -140.0
    } else if m.umbrella {
        -35.0
    } else {
        -18.0
    };
    flipper(f, s, 69.0, 56.0, right);
    s.oval(f, 26.0, 30.0, 74.0, 94.0, rgb(NAVY));

    s.oval(f, 34.0, 50.0, 66.0, 92.0, rgb(SNOW));
    s.circle(f, 43.0, 46.0, 9.5, rgb(SNOW));
    s.circle(f, 57.0, 46.0, 9.5, rgb(SNOW));
    s.circle(f, 37.5, 53.5, 3.0, argb(0xFB7185, 0.4));
    s.circle(f, 62.5, 53.5, 3.0, argb(0xFB7185, 0.4));

    if m.sunglasses {
        s.rrect(f, 35.5, 41.0, 47.5, 49.0, 3.0, rgb(INK));
        s.rrect(f, 52.5, 41.0, 64.5, 49.0, 3.0, rgb(INK));
        s.line(f, (47.5, 43.5), (52.5, 43.5), 1.5, rgb(INK));
        s.line(f, (38.0, 43.0), (41.0, 42.5), 1.1, argb(0xFFFFFF, 0.6));
        s.line(f, (55.0, 43.0), (58.0, 42.5), 1.1, argb(0xFFFFFF, 0.6));
    } else if m.sleepy || pose {
        // Closed: "u" while asleep, "^" for the happy blink.
        let (from, to) = if m.sleepy { (0.0, PI) } else { (PI, 2.0 * PI) };
        for cx in [44.0, 56.0] {
            let eye = Path::new(|b| {
                b.ellipse(Elliptical {
                    center: s.p(cx, 45.25),
                    radii: Vector::new(s.u(3.5), s.u(2.75)),
                    rotation: Radians(0.0),
                    start_angle: Radians(from),
                    end_angle: Radians(to),
                })
            });
            f.stroke(&eye, pen(rgb(INK), s.u(1.6)));
        }
    } else {
        s.circle(f, 44.0, 45.0, 3.2, rgb(INK));
        s.circle(f, 56.0, 45.0, 3.2, rgb(INK));
        s.circle(f, 45.0, 44.0, 1.1, rgb(SNOW));
        s.circle(f, 57.0, 44.0, 1.1, rgb(SNOW));
    }

    if m.mask {
        s.line(f, (39.5, 50.5), (34.5, 46.0), 1.2, rgb(0xCBD5E1));
        s.line(f, (60.5, 50.5), (65.5, 46.0), 1.2, rgb(0xCBD5E1));
        s.rrect(f, 39.0, 48.5, 61.0, 59.0, 4.0, rgb(0xE0F2FE));
        s.line(f, (42.0, 52.0), (58.0, 52.0), 0.9, rgb(0x93C5FD));
        s.line(f, (42.0, 55.5), (58.0, 55.5), 0.9, rgb(0x93C5FD));
    } else {
        let beak = Path::new(|b| {
            b.move_to(s.p(45.5, 51.0));
            b.line_to(s.p(54.5, 51.0));
            b.line_to(s.p(50.0, 57.0));
            b.close();
        });
        f.fill(&beak, rgb(ORANGE));
    }

    if m.beanie {
        let cap = Path::new(|b| {
            b.ellipse(Elliptical {
                center: s.p(50.0, 36.0),
                radii: Vector::new(s.u(21.0), s.u(15.0)),
                rotation: Radians(0.0),
                start_angle: Radians(PI),
                end_angle: Radians(2.0 * PI),
            });
            b.close();
        });
        f.fill(&cap, rgb(0xEF4444));
        s.rrect(f, 28.0, 33.0, 72.0, 40.0, 3.0, rgb(0xB91C1C));
        s.circle(f, 50.0, 20.5, 4.5, rgb(SNOW));
    }

    if m.sleepy {
        for (i, (x, y, z)) in [(77.0, 46.0, 5.0), (83.0, 36.0, 6.5), (89.0, 24.0, 8.0)]
            .into_iter()
            .enumerate()
        {
            let a = 0.35 + 0.65 * wave01(t, 2.1, -(i as f32) * 0.9);
            let path = Path::new(|b| {
                b.move_to(s.p(x, y));
                b.line_to(s.p(x + z, y));
                b.line_to(s.p(x, y + z));
                b.line_to(s.p(x + z, y + z));
            });
            f.stroke(&path, pen(argb(0xFFFFFF, a), s.u(1.4)));
        }
    }
}

// Yellow umbrella held in the right flipper; the handle stays clear of the head.
fn umbrella(f: &mut Frame, s: Map) {
    s.line(f, (80.0, 70.0), (68.0, 14.0), 1.8, rgb(0x334155));
    let canopy = Path::new(|b| {
        b.ellipse(Elliptical {
            center: s.p(68.0, 14.0),
            radii: Vector::new(s.u(28.0), s.u(13.0)),
            rotation: Radians(0.0),
            start_angle: Radians(PI),
            end_angle: Radians(2.0 * PI),
        });
        let mut x = 96.0;
        for _ in 0..4 {
            b.quadratic_curve_to(s.p(x - 7.0, 9.5), s.p(x - 14.0, 14.0));
            x -= 14.0;
        }
        b.close();
    });
    f.fill(&canopy, rgb(0xFACC15));
    for x in [54.0, 68.0, 82.0] {
        s.line(f, (68.0, 1.5), (x, 13.5), 0.8, rgb(0xCA8A04));
    }
    s.circle(f, 68.0, 1.2, 1.2, rgb(0x334155));
}

/// What a gauge tile draws above its value.
#[derive(Debug, Clone, Copy)]
pub enum Dial {
    Uv(f64),
    Humidity(i32),
    Feels(f64),       // °C
    Wind(f64),        // direction the wind comes from, degrees
    Sun(Option<f32>), // fraction of the day elapsed, None at night
    Pressure(f64),    // hPa
}

pub struct Gauge {
    pub dial: Dial,
    pub palette: Palette,
}

const START: f32 = 150.0; // 240° gauges open at the bottom
const SWEEP: f32 = 240.0;
const STROKE: f32 = 7.0;

struct Ring {
    c: Point,
    r: f32,
}

impl Ring {
    fn at(&self, f: f32, r: f32) -> Point {
        let a = (START + SWEEP * f.clamp(0.0, 1.0)).to_radians();
        Point::new(self.c.x + r * a.cos(), self.c.y + r * a.sin())
    }
    fn arc(&self, frame: &mut Frame, from: f32, to: f32, c: Color) {
        let path = Path::new(|b| {
            b.arc(Arc {
                center: self.c,
                radius: self.r,
                start_angle: Radians((START + SWEEP * from).to_radians()),
                end_angle: Radians((START + SWEEP * to).to_radians()),
            })
        });
        frame.stroke(&path, Stroke::default().with_color(c).with_width(STROKE));
    }
    // Consecutive colored segments ending at the given fractions, with a hairline gap between them.
    fn bands(&self, frame: &mut Frame, ends: &[(f32, u32)]) {
        let mut from = 0.0;
        for (i, (to, c)) in ends.iter().enumerate() {
            let gap = if i + 1 < ends.len() { 2.0 / SWEEP } else { 0.0 };
            self.arc(frame, from, (to - gap).max(from + 0.002), rgb(*c));
            from = *to;
        }
    }
    fn marker(&self, frame: &mut Frame, f: f32, c: Color) {
        let at = self.at(f, self.r);
        frame.fill(&Path::circle(at, STROKE * 0.85), Color::WHITE);
        frame.fill(&Path::circle(at, STROKE * 0.55), c);
    }
}

fn letter(content: &str, at: Point, color: Color) -> Text {
    Text {
        content: content.into(),
        position: at,
        color,
        size: 10.0.into(),
        align_x: Alignment::Center,
        align_y: Vertical::Center,
        font: iced::Font {
            weight: iced::font::Weight::Semibold,
            ..iced::Font::DEFAULT
        },
        ..Text::default()
    }
}

impl<M> canvas::Program<M> for Gauge {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let p = self.palette;
        let mut f = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let r = ((h - STROKE) / 1.5).min(w / 2.0 - STROKE);
        let ring = Ring {
            c: Point::new(w / 2.0, STROKE / 2.0 + r),
            r,
        };
        let track = tint(p.fg, 0.12);
        match self.dial {
            Dial::Uv(uv) => {
                ring.bands(
                    &mut f,
                    &[
                        (3.0 / 12.0, 0x4ADE80),
                        (6.0 / 12.0, 0xFACC15),
                        (8.0 / 12.0, 0xFB923C),
                        (11.0 / 12.0, 0xF87171),
                        (1.0, 0xC084FC),
                    ],
                );
                ring.marker(&mut f, uv as f32 / 12.0, p.fg);
            }
            Dial::Humidity(hum) => {
                ring.arc(&mut f, 0.0, 1.0, track);
                if hum > 0 {
                    ring.arc(&mut f, 0.0, hum as f32 / 100.0, rgb(0x38BDF8));
                }
            }
            Dial::Feels(c) => {
                // -10 °C to 45 °C: cold blue below 10 °C, comfortable green, hot red above 30 °C.
                ring.bands(
                    &mut f,
                    &[
                        (20.0 / 55.0, 0x60A5FA),
                        (40.0 / 55.0, 0x4ADE80),
                        (1.0, 0xF87171),
                    ],
                );
                let tip = ring.at((c as f32 + 10.0) / 55.0, r - STROKE * 1.4);
                f.stroke(&Path::line(ring.c, tip), pen(p.fg, 2.5));
                f.fill(&Path::circle(ring.c, 4.0), p.fg);
            }
            Dial::Wind(deg) => {
                let r = h / 2.0 - 2.0;
                let c = Point::new(w / 2.0, h / 2.0);
                let on = |a: f32, rr: f32| Point::new(c.x + rr * a.sin(), c.y - rr * a.cos());
                f.stroke(
                    &Path::circle(c, r),
                    Stroke::default().with_color(track).with_width(1.5),
                );
                for k in (0..24).filter(|k| k % 6 != 0) {
                    let a = (k as f32 * 15.0).to_radians();
                    f.stroke(
                        &Path::line(on(a, r - 3.0), on(a, r)),
                        Stroke::default()
                            .with_color(tint(p.muted, 0.6))
                            .with_width(1.0),
                    );
                }
                for (k, l) in ["N", "E", "S", "O"].iter().enumerate() {
                    let a = (k as f32 * 90.0).to_radians();
                    f.fill_text(letter(l, on(a, r), if k == 0 { p.fg } else { p.muted }));
                }
                // Open-Meteo gives where the wind comes from; the arrow points where it blows.
                let a = (deg as f32 + 180.0).to_radians();
                let len = r - 9.0;
                f.stroke(
                    &Path::line(on(a + PI, len * 0.7), on(a, len - 8.0)),
                    pen(p.max, 2.5),
                );
                let side = |d: f32| {
                    let base = on(a, len - 10.0);
                    Point::new(base.x + d * a.cos(), base.y + d * a.sin())
                };
                let head = Path::new(|b| {
                    b.move_to(on(a, len));
                    b.line_to(side(-5.0));
                    b.line_to(side(5.0));
                    b.close();
                });
                f.fill(&head, p.max);
            }
            Dial::Sun(frac) => {
                let r = (w / 2.0 - 10.0).min(h - 8.0);
                let c = Point::new(w / 2.0, h - 4.0);
                f.stroke(
                    &Path::line(
                        Point::new(c.x - r - 8.0, c.y),
                        Point::new(c.x + r + 8.0, c.y),
                    ),
                    Stroke::default()
                        .with_color(tint(p.fg, 0.25))
                        .with_width(1.0),
                );
                let half = |to: f32| {
                    Path::new(|b| {
                        b.arc(Arc {
                            center: c,
                            radius: r,
                            start_angle: Radians(PI),
                            end_angle: Radians(PI + PI * to),
                        })
                    })
                };
                f.stroke(
                    &half(1.0),
                    Stroke {
                        line_dash: LineDash {
                            segments: &[5.0, 4.0],
                            offset: 0,
                        },
                        ..Stroke::default()
                            .with_color(tint(p.fg, 0.3))
                            .with_width(2.0)
                    },
                );
                if let Some(k) = frac.map(|k| k.clamp(0.0, 1.0)) {
                    f.stroke(&half(k), pen(p.sun, 2.5));
                    let a = PI + PI * k;
                    let at = Point::new(c.x + r * a.cos(), c.y + r * a.sin());
                    f.fill(&Path::circle(at, 9.0), tint(p.sun, 0.3));
                    f.fill(&Path::circle(at, 6.0), p.sun);
                }
            }
            Dial::Pressure(hpa) => {
                ring.arc(&mut f, 0.0, 1.0, track);
                ring.marker(&mut f, (hpa as f32 - 970.0) / 80.0, rgb(0x818CF8));
            }
        }
        vec![f.into_geometry()]
    }
}

/// One day's min–max as a bar on the scale `lo..hi` shared by all rows; `now` marks today's current temperature.
pub struct RangeBar {
    pub lo: f64,
    pub hi: f64,
    pub min: f64,
    pub max: f64,
    pub now: Option<f64>,
    pub palette: Palette,
}

impl<M> canvas::Program<M> for RangeBar {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let (bar, y) = (6.0, h / 2.0);
        let x = |t: f64| 7.0 + ((t - self.lo) / (self.hi - self.lo).max(1.0)) as f32 * (w - 14.0);
        let pill = |a: f32, b: f32| {
            Path::rounded_rectangle(
                Point::new(a, y - bar / 2.0),
                Size::new((b - a).max(bar), bar),
                (bar / 2.0).into(),
            )
        };
        f.fill(&pill(7.0, w - 7.0), tint(self.palette.fg, 0.1));
        let (a, b) = (x(self.min), x(self.max));
        f.fill(
            &pill(a, b),
            Linear::new(Point::new(a, y), Point::new(b.max(a + 1.0), y))
                .add_stop(0.0, rgb(0x818CF8))
                .add_stop(1.0, rgb(0xFBBF24)),
        );
        if let Some(now) = self.now {
            let at = Point::new(x(now.clamp(self.min, self.max)), y);
            f.fill(&Path::circle(at, 7.0), Color::WHITE);
            f.fill(&Path::circle(at, 5.0), rgb(0xF59E0B));
        }
        vec![f.into_geometry()]
    }
}
