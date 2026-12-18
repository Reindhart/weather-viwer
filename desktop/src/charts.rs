//! Canvas drawings: temperature lines (hourly/daily), sun & moon curves, AQI ring and the radar mock.

use crate::model::Astro;
use crate::theme::Palette;
use iced::alignment::Vertical;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text, path::Arc};
use iced::widget::text::Alignment;
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, mouse};
use std::f32::consts::PI;

pub fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn label(content: String, at: Point, color: Color, size: f32, align_y: Vertical) -> Text {
    Text {
        content,
        position: at,
        color,
        size: size.into(),
        align_x: Alignment::Center,
        align_y,
        ..Text::default()
    }
}

/// One or two temperature polylines over `n` equal slots, labelled with rounded values.
/// The first series is labelled above its points, the second below (max / min in the daily chart).
pub struct Lines {
    pub series: Vec<(Vec<f64>, Color)>,
    pub text: Color,
}

impl<M> canvas::Program<M> for Lines {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let all = self.series.iter().flat_map(|(v, _)| v.iter().copied());
        let (lo, hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        let span = (hi - lo).max(1.0);
        let (top, bottom) = (22.0, bounds.height - 22.0);
        for (k, (values, color)) in self.series.iter().enumerate() {
            let slot = bounds.width / values.len() as f32;
            let pts: Vec<Point> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    Point::new(
                        (i as f32 + 0.5) * slot,
                        bottom - ((v - lo) / span) as f32 * (bottom - top),
                    )
                })
                .collect();
            let line = Path::new(|b| {
                b.move_to(pts[0]);
                pts[1..].iter().for_each(|p| b.line_to(*p));
            });
            frame.stroke(&line, Stroke::default().with_color(*color).with_width(2.0));
            for (p, v) in pts.iter().zip(values) {
                frame.fill(&Path::circle(*p, 3.5), *color);
                let (dy, align) = if k == 0 {
                    (-8.0, Vertical::Bottom)
                } else {
                    (8.0, Vertical::Top)
                };
                frame.fill_text(label(
                    format!("{}°", v.round()),
                    Point::new(p.x, p.y + dy),
                    self.text,
                    14.0,
                    align,
                ));
            }
        }
        vec![frame.into_geometry()]
    }
}

/// Sun and moon altitude over the day, horizon line and a marker at the current minute.
pub struct SunMoon<'a> {
    pub astro: &'a Astro,
    pub palette: Palette,
}

impl<M> canvas::Program<M> for SunMoon<'_> {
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
        let mut frame = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height - 20.0);
        let horizon = h * 0.62;
        let x = |m: u32| m as f32 / 1440.0 * w;
        let y = |alt: f64| horizon - alt as f32 / 90.0 * (horizon - 8.0);
        frame.stroke(
            &Path::line(Point::new(0.0, horizon), Point::new(w, horizon)),
            Stroke::default().with_color(p.faint).with_width(1.0),
        );
        for (pick, color) in [(0usize, p.sun), (1, p.moon)] {
            let alt = |c: &(u32, f64, f64)| if pick == 0 { c.1 } else { c.2 };
            let curve = Path::new(|b| {
                let c = &self.astro.curve;
                b.move_to(Point::new(x(c[0].0), y(alt(&c[0]))));
                c[1..]
                    .iter()
                    .for_each(|c| b.line_to(Point::new(x(c.0), y(alt(c)))));
            });
            // Below the horizon the curve is dashed and faded; above, solid.
            frame.with_clip(Rectangle::new(Point::ORIGIN, Size::new(w, h)), |f| {
                f.stroke(
                    &curve,
                    Stroke {
                        line_dash: LineDash {
                            segments: &[4.0, 4.0],
                            offset: 0,
                        },
                        ..Stroke::default()
                    }
                    .with_color(Color { a: 0.45, ..color })
                    .with_width(1.5),
                )
            });
            frame.with_clip(Rectangle::new(Point::ORIGIN, Size::new(w, horizon)), |f| {
                f.stroke(&curve, Stroke::default().with_color(color).with_width(2.5));
            });
        }
        let now = x(self.astro.now_min);
        frame.stroke(
            &Path::line(Point::new(now, 0.0), Point::new(now, h)),
            Stroke::default().with_color(p.muted).with_width(1.0),
        );
        frame.fill(
            &Path::circle(Point::new(now, y(self.astro.sun_altitude)), 7.0),
            p.sun,
        );
        frame.fill(
            &Path::circle(Point::new(now, y(self.astro.moon_altitude)), 6.0),
            p.moon,
        );
        for hour in [0, 6, 12, 18, 24] {
            let at = Point::new(x(hour * 60).clamp(20.0, w - 20.0), h + 4.0);
            frame.fill_text(label(
                format!("{hour:02}:00"),
                at,
                p.muted,
                12.0,
                Vertical::Top,
            ));
        }
        vec![frame.into_geometry()]
    }
}

/// US AQI as a ring: the arc fills up to 300.
pub struct AqiRing {
    pub aqi: i32,
    pub color: Color,
    pub palette: Palette,
}

impl<M> canvas::Program<M> for AqiRing {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let c = frame.center();
        let r = bounds.width.min(bounds.height) / 2.0 - 8.0;
        let stroke = |color| {
            Stroke::default()
                .with_color(color)
                .with_width(10.0)
                .with_line_cap(canvas::LineCap::Round)
        };
        frame.stroke(&Path::circle(c, r), stroke(self.palette.faint));
        let end = -PI / 2.0 + 2.0 * PI * (self.aqi as f32 / 300.0).min(1.0);
        frame.stroke(
            &Path::new(|b| {
                b.arc(Arc {
                    center: c,
                    radius: r,
                    start_angle: Radians(-PI / 2.0),
                    end_angle: Radians(end),
                })
            }),
            stroke(self.color),
        );
        frame.fill_text(label(
            self.aqi.to_string(),
            Point::new(c.x, c.y - 2.0),
            self.palette.fg,
            30.0,
            Vertical::Bottom,
        ));
        frame.fill_text(label(
            "AQI (EE. UU.)".into(),
            Point::new(c.x, c.y + 2.0),
            self.palette.muted,
            11.0,
            Vertical::Top,
        ));
        vec![frame.into_geometry()]
    }
}
