//! Slippy map on an Iced canvas: OpenFreeMap vector tiles for the base map (decoded in mvt.rs), raster
//! overlays (RainViewer radar, NASA GIBS satellite, OpenWeather via the backend), drag to pan, wheel to zoom.

use crate::mvt::{Kind, Tile};
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Layout, Widget, layout, renderer, renderer::Renderer as _};
use iced::mouse::{self, ScrollDelta};
use iced::widget::canvas::{
    self, Action, Cache, Event, Frame, Geometry, LineDash, Path, Stroke, Text,
};
use iced::widget::image;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::Arc;

pub const TILEJSON: &str = "https://tiles.openfreemap.org/planet";
const TILE: f64 = 256.0;
const MIN_ZOOM: f64 = 3.0;
const MAX_ZOOM: f64 = 14.0;
const VECTOR_MAX_Z: u8 = 14;

// Web Mercator: lat/lon → world pixels at (fractional) zoom z, and back.
pub fn world(lat: f64, lon: f64, z: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(z);
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    (
        (lon + 180.0) / 360.0 * size,
        (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * size,
    )
}

pub fn unworld(x: f64, y: f64, z: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(z);
    let lon = x / size * 360.0 - 180.0;
    let lat = (PI * (1.0 - 2.0 * y / size)).sinh().atan().to_degrees();
    (lat, (lon + 180.0).rem_euclid(360.0) - 180.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileId {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl TileId {
    pub fn url(&self, template: &str) -> String {
        template
            .replace("{z}", &self.z.to_string())
            .replace("{x}", &self.x.to_string())
            .replace("{y}", &self.y.to_string())
    }
    fn parent(&self) -> Option<TileId> {
        (self.z > 0).then(|| TileId {
            z: self.z - 1,
            x: self.x / 2,
            y: self.y / 2,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub lat: f64,
    pub lon: f64,
    pub zoom: f64,
    pub size: Size,
}

/// Zoom the radar opens at and the recenter button flies back to: close enough for streets (radar tiles
/// overzoom past 7). Same value in every port.
pub const HOME_ZOOM: f64 = 9.0;

impl View {
    pub fn new(lat: f64, lon: f64) -> Self {
        // Until the canvas reports its size; generous so the first tiles cover a large window.
        View {
            lat,
            lon,
            zoom: HOME_ZOOM,
            size: Size::new(1100.0, 900.0),
        }
    }

    fn center(&self) -> (f64, f64) {
        world(self.lat, self.lon, self.zoom)
    }

    /// Screen position of a lat/lon.
    pub fn project(&self, lat: f64, lon: f64) -> Point {
        let (cx, cy) = self.center();
        let (x, y) = world(lat, lon, self.zoom);
        Point::new(
            (x - cx) as f32 + self.size.width / 2.0,
            (y - cy) as f32 + self.size.height / 2.0,
        )
    }

    /// Tiles at zoom `z` covering the view, each with its screen rectangle (x unwrapped across the antimeridian).
    pub fn tiles(&self, z: u8) -> Vec<(TileId, Rectangle)> {
        let n = 1i64 << z;
        let scale = 2f64.powf(self.zoom - z as f64);
        let (cx, cy) = self.center();
        let (cx, cy) = (cx / scale, cy / scale);
        let (hw, hh) = (
            self.size.width as f64 / 2.0 / scale,
            self.size.height as f64 / 2.0 / scale,
        );
        let (x0, x1) = (
            ((cx - hw) / TILE).floor() as i64,
            ((cx + hw) / TILE).floor() as i64,
        );
        let (y0, y1) = (
            (((cy - hh) / TILE).floor() as i64).max(0),
            (((cy + hh) / TILE).floor() as i64).min(n - 1),
        );
        let side = (TILE * scale) as f32;
        let mut out = vec![];
        for y in y0..=y1 {
            for x in x0..=x1 {
                let left = ((x as f64 * TILE - cx) * scale) as f32 + self.size.width / 2.0;
                let top = ((y as f64 * TILE - cy) * scale) as f32 + self.size.height / 2.0;
                let id = TileId {
                    z,
                    x: x.rem_euclid(n) as u32,
                    y: y as u32,
                };
                out.push((
                    id,
                    Rectangle::new(Point::new(left, top), Size::new(side, side)),
                ));
            }
        }
        out
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (cx, cy) = self.center();
        let (lat, lon) = unworld(cx - dx as f64, cy - dy as f64, self.zoom);
        self.lat = lat.clamp(-80.0, 80.0);
        self.lon = lon;
    }

    /// Zooms by `delta` levels keeping the point under `at` (screen position) in place.
    pub fn zoom_at(&mut self, delta: f64, at: Point) {
        let z2 = (self.zoom + delta).clamp(MIN_ZOOM, MAX_ZOOM);
        let k = 2f64.powf(z2 - self.zoom);
        let (cx, cy) = self.center();
        let (ox, oy) = (
            (at.x - self.size.width / 2.0) as f64,
            (at.y - self.size.height / 2.0) as f64,
        );
        let (px, py) = ((cx + ox) * k - ox, (cy + oy) * k - oy);
        let (lat, lon) = unworld(px, py, z2);
        self.zoom = z2;
        self.lat = lat.clamp(-80.0, 80.0);
        self.lon = lon;
    }

    pub fn vector_z(&self) -> u8 {
        (self.zoom.floor() as u8).min(VECTOR_MAX_Z)
    }
}

/// A raster overlay: URL template with {z}/{x}/{y}, the zoom its provider stops at, and opacity.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    pub template: String,
    pub max_z: u8,
    pub opacity: f32,
    /// Counts against the caller's request budget (RainViewer: 100 requests/IP/minute).
    pub limited: bool,
}

/// Tile caches. `None` = requested (in flight, or failed until the next `forget_failed`).
#[derive(Default)]
pub struct Tiles {
    pub template: Option<String>,
    pub vector: HashMap<TileId, Option<Arc<Tile>>>,
    pub raster: HashMap<String, Option<image::Handle>>,
    pub revision: u64,
}

pub enum Fetch {
    Vector(TileId, String),
    Raster(String, bool), // url, limited
}

impl Tiles {
    /// Marks what `view` needs from vector tiles and `rasters` as requested and returns it to fetch,
    /// in order. Limited rasters stop at `budget`; the bool says some were left for later.
    pub fn missing(
        &mut self,
        views: &[View],
        rasters: &[Raster],
        mut budget: usize,
    ) -> (Vec<Fetch>, bool) {
        let mut backlog = false;
        let mut out = vec![];
        let mut needed_vector = HashSet::new();
        if let Some(template) = &self.template {
            for (id, _) in views.iter().flat_map(|v| v.tiles(v.vector_z())) {
                needed_vector.insert(id);
                if !self.vector.contains_key(&id) {
                    self.vector.insert(id, None);
                    out.push(Fetch::Vector(id, id.url(template)));
                }
            }
        }
        let mut needed_raster = HashSet::new();
        for r in rasters {
            for (id, _) in views
                .iter()
                .flat_map(|v| v.tiles(v.vector_z().min(r.max_z)))
            {
                let url = id.url(&r.template);
                if !self.raster.contains_key(&url) {
                    if r.limited && budget == 0 {
                        backlog = true;
                    } else {
                        budget -= usize::from(r.limited);
                        self.raster.insert(url.clone(), None);
                        out.push(Fetch::Raster(url.clone(), r.limited));
                    }
                }
                needed_raster.insert(url);
            }
        }
        // shortcut: drop everything off-screen once the caches grow; an LRU would keep recent neighbours warm.
        if self.vector.len() > 400 {
            self.vector.retain(|id, _| {
                needed_vector.contains(id)
                    || views
                        .iter()
                        .any(|v| id.z + 3 >= v.vector_z() && id.z <= v.vector_z())
            });
        }
        if self.raster.len() > 900 {
            self.raster.retain(|url, _| needed_raster.contains(url));
        }
        (out, backlog)
    }

    /// Lets failed tiles be asked again (called on the periodic radar refresh).
    pub fn forget_failed(&mut self) {
        self.vector.retain(|_, t| t.is_some());
        self.raster.retain(|_, t| t.is_some());
    }

    fn vector_for(&self, id: TileId) -> Option<(TileId, &Arc<Tile>)> {
        // Fall back to a loaded ancestor while zooming in, so the map never flashes empty.
        let mut cur = Some(id);
        for _ in 0..4 {
            let c = cur?;
            if let Some(Some(t)) = self.vector.get(&c) {
                return Some((c, t));
            }
            cur = c.parent();
        }
        None
    }

    /// Loaded vector tiles covering the view, each once, coarse ancestors first so exact tiles paint over them.
    fn visible(&self, view: &View) -> Vec<(TileId, Rectangle, &Arc<Tile>)> {
        let mut seen = HashSet::new();
        let mut out: Vec<_> = view
            .tiles(view.vector_z())
            .into_iter()
            .filter_map(|(id, rect)| {
                let (got, t) = self.vector_for(id)?;
                let rect = ancestor_rect(id, got, rect);
                seen.insert((got, rect.x.to_bits(), rect.y.to_bits()))
                    .then_some((got, rect, t))
            })
            .collect();
        out.sort_by_key(|(id, ..)| id.z);
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MapMsg {
    Size(Size),
    Pan(f32, f32),
    Zoom(f64, Point),
}

// Base-map colors: light follows OpenFreeMap Liberty, dark matches the app's navy theme.
struct Style {
    land: Color,
    wood: Color,
    park: Color,
    water: Color,
    road_major: Color,
    road: Color,
    border: Color,
    label: Color,
    halo: Color,
}

fn hex(c: u32) -> Color {
    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn style(dark: bool) -> Style {
    if dark {
        Style {
            land: hex(0x1B2740),
            wood: hex(0x1D3040),
            park: hex(0x1E3342),
            water: hex(0x0E1A30),
            road_major: hex(0x51627F),
            road: hex(0x34435E),
            border: hex(0x7A89A8),
            label: hex(0xD5DEEE),
            halo: hex(0x1B2740),
        }
    } else {
        Style {
            land: hex(0xF5F1EA),
            wood: hex(0xD6E8C8),
            park: hex(0xCFE7C1),
            water: hex(0xA9CCEB),
            road_major: hex(0xF4C57A),
            road: hex(0xFFFFFF),
            border: hex(0x9C8FA6),
            label: hex(0x3B3F48),
            halo: hex(0xF5F1EA),
        }
    }
}

pub struct MapCanvas<'a, M> {
    pub tiles: &'a Tiles,
    pub view: View,
    pub rasters: Vec<Raster>,
    pub dark: bool,
    pub me: (f64, f64),
    /// Forecast squares over the radar: south, north, west, east and colour (the model's rain grid).
    pub cells: Vec<(f64, f64, f64, f64, Color)>,
    pub on: fn(MapMsg) -> M,
}

#[derive(Default)]
pub struct MapState {
    drag: Option<Point>,
}

/// The vector base map. Each tile is tessellated once per zoom level and theme and then only moved, so
/// panning costs no tessellation (re-tessellating everything on every mouse move made dragging stutter).
pub struct BaseMap<'a> {
    pub tiles: &'a Tiles,
    pub view: View,
    pub dark: bool,
}

#[derive(Default)]
struct BaseState {
    key: Cell<Option<(u64, bool)>>,
    caches: RefCell<HashMap<TileId, Cache>>,
}

impl<M> Widget<M, Theme, Renderer> for BaseMap<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BaseState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(BaseState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let st = tree.state.downcast_ref::<BaseState>();
        let key = (self.view.zoom.to_bits(), self.dark);
        let mut caches = st.caches.borrow_mut();
        // shortcut: drops every tile's geometry on zoom/theme change (or past 300), fine for one map; keep an LRU if it ever shows
        if st.key.get() != Some(key) || caches.len() > 300 {
            caches.clear();
            st.key.set(Some(key));
        }
        let s = style(self.dark);
        renderer.with_layer(b, |r| {
            r.fill_quad(
                renderer::Quad {
                    bounds: b,
                    ..Default::default()
                },
                s.land,
            );
            for (id, rect, t) in self.tiles.visible(&self.view) {
                let local = Rectangle::new(Point::ORIGIN, rect.size());
                let g = caches.entry(id).or_default().draw(r, rect.size(), |f| {
                    draw_base(f, t, local, &s, self.view.zoom)
                });
                r.with_translation(Vector::new(b.x + rect.x, b.y + rect.y), |r| {
                    r.draw_geometry(g)
                });
            }
        });
    }
}

impl<'a, M: 'a> From<BaseMap<'a>> for Element<'a, M> {
    fn from(b: BaseMap<'a>) -> Self {
        Element::new(b)
    }
}

impl<M> canvas::Program<M> for MapCanvas<'_, M> {
    type State = MapState;

    fn update(
        &self,
        state: &mut MapState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<M>> {
        if bounds.size() != self.view.size {
            return Some(Action::publish((self.on)(MapMsg::Size(bounds.size()))));
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.drag = Some(cursor.position_in(bounds)?);
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let from = state.drag?;
                let to = cursor.position()? - Vector::new(bounds.x, bounds.y);
                state.drag = Some(to);
                Some(
                    Action::publish((self.on)(MapMsg::Pan(to.x - from.x, to.y - from.y)))
                        .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag.take().map(|_| Action::capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let at = cursor.position_in(bounds)?;
                let steps = match delta {
                    ScrollDelta::Lines { y, .. } => *y as f64 * 0.5,
                    ScrollDelta::Pixels { y, .. } => *y as f64 / 120.0,
                };
                Some(Action::publish((self.on)(MapMsg::Zoom(steps, at))).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _: &MapState,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let s = style(self.dark);
        let mut overlay = Frame::new(renderer, bounds.size());
        for r in &self.rasters {
            for (id, rect) in self.view.tiles(self.view.vector_z().min(r.max_z)) {
                if let Some(Some(handle)) = self.tiles.raster.get(&id.url(&r.template)) {
                    overlay.draw_image(rect, canvas::Image::new(handle.clone()).opacity(r.opacity));
                }
            }
        }
        for &(s, n, w, e, c) in &self.cells {
            let (nw, se) = (self.view.project(n, w), self.view.project(s, e));
            overlay.fill_rectangle(
                nw,
                Size::new(se.x - nw.x, se.y - nw.y),
                Color { a: 0.55, ..c },
            );
        }
        let tiles: Vec<_> = self
            .tiles
            .visible(&self.view)
            .into_iter()
            .map(|(_, r, t)| (r, t))
            .collect();
        draw_labels(&mut overlay, &tiles, &s, self.view.zoom);
        let me = self.view.project(self.me.0, self.me.1);
        overlay.fill(&Path::circle(me, 9.0), Color::WHITE);
        overlay.fill(&Path::circle(me, 6.0), hex(0x0EA5E9));
        overlay.fill_text(Text {
            content: "© OpenFreeMap © OpenMapTiles © colaboradores de OpenStreetMap · RainViewer · NASA GIBS · OpenWeather"
                .into(),
            position: Point::new(bounds.width - 8.0, bounds.height - 6.0),
            color: Color { a: 0.75, ..s.label },
            size: 10.0.into(),
            align_x: iced::widget::text::Alignment::Right,
            align_y: iced::alignment::Vertical::Bottom,
            ..Text::default()
        });
        vec![overlay.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &MapState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match (state.drag, cursor.is_over(bounds)) {
            (Some(_), _) => mouse::Interaction::Grabbing,
            (None, true) => mouse::Interaction::Grab,
            _ => mouse::Interaction::default(),
        }
    }
}

// Where ancestor `got` is drawn when it stands in for `want` (whose square is `rect`).
fn ancestor_rect(want: TileId, got: TileId, rect: Rectangle) -> Rectangle {
    let k = 1u32 << (want.z - got.z);
    let side = rect.width * k as f32;
    let (dx, dy) = (
        (want.x % k) as f32 * rect.width,
        (want.y % k) as f32 * rect.height,
    );
    Rectangle::new(Point::new(rect.x - dx, rect.y - dy), Size::new(side, side))
}

fn path(parts: &[Vec<(f32, f32)>], r: Rectangle, close: bool) -> Path {
    Path::new(|b| {
        for part in parts {
            let mut pts = part
                .iter()
                .map(|(u, v)| Point::new(r.x + u * r.width, r.y + v * r.height));
            if let Some(p) = pts.next() {
                b.move_to(p);
                pts.for_each(|p| b.line_to(p));
                if close {
                    b.close();
                }
            }
        }
    })
}

fn draw_base(frame: &mut Frame, t: &Tile, r: Rectangle, s: &Style, zoom: f64) {
    let polys = |layer: &str, pick: &dyn Fn(&str) -> bool| {
        let parts: Vec<Vec<(f32, f32)>> = t
            .layer(layer)
            .filter(|f| f.kind == Kind::Polygon && pick(&f.class))
            .flat_map(|f| f.parts.iter().cloned())
            .collect();
        path(&parts, r, true)
    };
    frame.fill(
        &polys("landcover", &|c| matches!(c, "wood" | "forest")),
        s.wood,
    );
    frame.fill(&polys("park", &|_| true), s.park);
    frame.fill(&polys("water", &|_| true), s.water);

    if zoom >= 8.0 {
        let rivers: Vec<_> = t
            .layer("waterway")
            .filter(|f| f.class == "river")
            .flat_map(|f| f.parts.iter().cloned())
            .collect();
        frame.stroke(
            &path(&rivers, r, false),
            Stroke::default().with_color(s.water).with_width(1.2),
        );
    }

    for (levels, width, dash) in [(2..=2, 1.4, false), (3..=4, 1.0, true)] {
        let lines: Vec<_> = t
            .layer("boundary")
            .filter(|f| levels.contains(&f.admin_level) && !f.maritime)
            .flat_map(|f| f.parts.iter().cloned())
            .collect();
        let mut stroke = Stroke::default().with_color(s.border).with_width(width);
        if !dash {
            frame.stroke(&path(&lines, r, false), stroke);
            continue;
        }
        stroke.line_dash = LineDash {
            segments: &[4.0, 3.0],
            offset: 0,
        };
        // One stroke per line: iced dashes a path as one long walk, so a dash still "on" at the end of a
        // subpath is joined to the next one with a straight line across the tile (the stray borders).
        for line in &lines {
            frame.stroke(&path(std::slice::from_ref(line), r, false), stroke);
        }
    }

    // Road classes by importance; minor streets only once zoomed in.
    let roads: [(&[&str], f64, f32, bool); 4] = [
        (&["minor", "service"], 12.0, 0.8, false),
        (&["tertiary"], 10.0, 1.0, false),
        (&["secondary", "primary"], 8.0, 1.5, false),
        (&["motorway", "trunk"], 5.0, 2.2, true),
    ];
    for (classes, min_zoom, width, major) in roads {
        if zoom < min_zoom {
            continue;
        }
        let lines: Vec<_> = t
            .layer("transportation")
            .filter(|f| f.kind == Kind::Line && classes.contains(&f.class.as_str()))
            .flat_map(|f| f.parts.iter().cloned())
            .collect();
        let color = if major { s.road_major } else { s.road };
        frame.stroke(
            &path(&lines, r, false),
            Stroke::default().with_color(color).with_width(width),
        );
    }
}

// Place names, most important first, skipping any that would overlap one already placed.
fn draw_labels(frame: &mut Frame, tiles: &[(Rectangle, &Arc<Tile>)], s: &Style, zoom: f64) {
    let visible = |class: &str| match class {
        "country" => zoom < 6.0,
        "state" => (4.0..8.0).contains(&zoom),
        "city" => zoom >= 4.0,
        "town" => zoom >= 7.0,
        "village" | "suburb" => zoom >= 10.0,
        "neighbourhood" | "quarter" => zoom >= 12.0,
        _ => false,
    };
    let order = |class: &str| {
        [
            "country",
            "state",
            "city",
            "town",
            "suburb",
            "village",
            "quarter",
            "neighbourhood",
        ]
        .iter()
        .position(|c| *c == class)
        .unwrap_or(9)
    };
    let mut labels: Vec<(usize, i64, Point, &str, &str)> = vec![];
    for (r, t) in tiles {
        for f in t
            .layer("place")
            .filter(|f| f.kind == Kind::Point && visible(&f.class))
        {
            let (Some(name), Some(&(u, v))) =
                (f.name.as_deref(), f.parts.first().and_then(|p| p.first()))
            else {
                continue;
            };
            labels.push((
                order(&f.class),
                f.rank,
                Point::new(r.x + u * r.width, r.y + v * r.height),
                name,
                &f.class,
            ));
        }
    }
    labels.sort_by_key(|l| (l.0, l.1));
    let mut placed: Vec<Rectangle> = vec![];
    let mut seen = HashSet::new();
    for (_, _, at, name, class) in labels {
        let size = match class {
            "country" | "city" => 14.0,
            "state" | "town" => 12.5,
            _ => 11.5,
        };
        let w = name.chars().count() as f32 * size * 0.55;
        let rect = Rectangle::new(
            Point::new(at.x - w / 2.0 - 4.0, at.y - size / 2.0 - 3.0),
            Size::new(w + 8.0, size + 6.0),
        );
        if !seen.insert(name) || placed.iter().any(|p| p.intersects(&rect)) {
            continue;
        }
        placed.push(rect);
        let text = |p: Point, color: Color| Text {
            content: name.to_string(),
            position: p,
            color,
            size: size.into(),
            align_x: iced::widget::text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        };
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            frame.fill_text(text(Point::new(at.x + dx, at.y + dy), s.halo));
        }
        frame.fill_text(text(at, s.label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_round_trips_and_tiles_cover_the_view() {
        let (x, y) = world(20.7, -103.4, 7.0);
        let (lat, lon) = unworld(x, y, 7.0);
        assert!((lat - 20.7).abs() < 1e-9 && (lon + 103.4).abs() < 1e-9);
        // Guadalajara at z7 is tile (27, 56).
        assert_eq!(((x / TILE) as u32, (y / TILE) as u32), (27, 56));

        let v = View {
            lat: 20.7,
            lon: -103.4,
            zoom: 7.5,
            size: Size::new(800.0, 600.0),
        };
        let tiles = v.tiles(7);
        let union = tiles.iter().fold(tiles[0].1, |a, (_, r)| a.union(r));
        assert!(
            union.x <= 0.0
                && union.y <= 0.0
                && union.x + union.width >= 800.0
                && union.y + union.height >= 600.0
        );
        assert!(
            tiles
                .iter()
                .any(|(id, _)| *id == TileId { z: 7, x: 27, y: 56 })
        );
    }

    #[test]
    fn zooming_keeps_the_point_under_the_cursor() {
        let mut v = View {
            lat: 20.0,
            lon: -100.0,
            zoom: 6.0,
            size: Size::new(800.0, 600.0),
        };
        let at = Point::new(600.0, 150.0);
        let before = {
            let (cx, cy) = world(v.lat, v.lon, v.zoom);
            unworld(cx + 200.0, cy - 150.0, v.zoom)
        };
        v.zoom_at(1.0, at);
        let p = v.project(before.0, before.1);
        assert!((p.x - at.x).abs() < 0.01 && (p.y - at.y).abs() < 0.01);
        v.zoom_at(50.0, at);
        assert_eq!(v.zoom, MAX_ZOOM);
    }

    #[test]
    fn missing_requests_each_tile_once_and_wraps_x() {
        let mut t = Tiles {
            template: Some("v/{z}/{x}/{y}".into()),
            ..Tiles::default()
        };
        let v = View {
            lat: 0.0,
            lon: 179.9,
            zoom: 3.0,
            size: Size::new(512.0, 256.0),
        };
        let radar = Raster {
            template: "r/{z}/{x}/{y}".into(),
            max_z: 7,
            opacity: 1.0,
            limited: true,
        };
        let (first, backlog) = t.missing(&[v], &[radar.clone()], 1);
        let rasters = first
            .iter()
            .filter(|f| matches!(f, Fetch::Raster(..)))
            .count();
        assert!(rasters == 1 && backlog, "the budget caps limited rasters");
        let (_, backlog) = t.missing(&[v], &[radar.clone()], 100);
        assert!(!backlog);
        assert!(t.missing(&[v], &[radar], 100).0.is_empty());
        assert!(t.vector.keys().all(|id| id.x < 8));
    }
}
