//! Weather Viwer for desktop (Iced). Same layout, palette and icons as the web (web/src/routes/+page.svelte)
//! and the mobile app; data from the backend (api.rs), radar map on a canvas (map.rs).
// Release builds are a GUI app on Windows: no console window behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod art;
mod charts;
mod glossary;
mod legend;
mod location;
mod map;
mod model;
mod mvt;
mod notify;
mod theme;
mod tray;
mod units;
mod weather;
mod widgets;

use api::{Coords, RadarFrame, RainGrid};
use charts::{AqiRing, Lines, SunMoon, rgb};
use iced::widget::{
    button, canvas, center, column, container, image, mouse_area, opaque, row, rule, scrollable,
    slider, space, stack, svg, text, text_input,
};
use iced::window;
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Padding, Point, Radians,
    Subscription, Task, font,
};
use location::Place;
use map::{BaseMap, Fetch, MapCanvas, MapMsg, Raster, TileId, Tiles, View};
use model::{Astro, Forecast};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{DANGER, Palette, WARN, palette, tint};
use weather::*;
use widgets::{Bg, Kind};

// shortcut: icons load from the source tree; embed them (include_bytes!) before packaging a release.
const ICONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/");
const BOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
const MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..Font::DEFAULT
};
const REFRESH: Duration = Duration::from_secs(10 * 60);
const RADAR_REFRESH: Duration = Duration::from_secs(5 * 60);
const SEARCH_ID: &str = "place-search";
const RADAR_BUDGET: usize = 80; // of RainViewer's 100/min, leaving room for the frame list and retries
const SATELLITE_TILES: &str = "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/GOES-East_ABI_GeoColor/default/default/GoogleMapsCompatible_Level7/{z}/{y}/{x}.png";

// A daemon rather than an application: several windows (main + widgets), and it keeps running in the
// tray with every window closed.
fn main() -> iced::Result {
    iced::daemon(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .style(|_, theme| iced::theme::Style {
            background_color: Color::TRANSPARENT, // widgets are see-through; the main window paints its own
            text_color: theme.palette().text,
        })
        .subscription(App::subscription)
        .run()
}

fn main_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(1320.0, 860.0),
        min_size: Some(iced::Size::new(1080.0, 700.0)),
        icon: window::icon::from_file_data(include_bytes!("../assets/icon.png"), None).ok(),
        exit_on_close_request: false,
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tab {
    Now,
    Hours,
    Days,
    SunMoon,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Layer {
    Rain,
    Satellite,
    Owm(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Search {
    Idle,
    Busy,
    Failed,
}

#[derive(Debug, Clone)]
enum Msg {
    Tab(Tab),
    Theme,
    Hour(usize),
    Day(usize),
    Refresh,
    Weather(Coords, Result<Forecast, String>),
    Astro(Coords, Result<Astro, String>),
    Storms(Coords, Result<Vec<Storm>, String>),
    // Location
    Located(Result<(f64, f64), String>),
    SearchToggle,
    Query(String),
    Places(u64, Result<Vec<(Place, String)>, String>),
    Pick(Place),
    MyLocation,
    // Radar map
    Map(MapMsg),
    ZoomBy(f64),
    Recenter,
    Layer(Layer),
    Legend,
    Info(Option<(&'static str, Option<f64>)>), // glossary sheet: topic and current reading; None closes it
    Play,
    Tick,
    Anim, // redraw for the mascot's animation
    Frame(usize),
    Live,
    RadarRefresh,
    Pump,
    TileJson(Result<String, String>),
    Vector(TileId, Result<Arc<mvt::Tile>, String>),
    Raster(String, Result<Vec<u8>, String>),
    Frames(Result<Vec<RadarFrame>, String>),
    Grid(Coords, Result<RainGrid, String>),
    Prediction,
    Owm(bool),
    // Windows, tray and widgets
    Shell(tray::Shell),
    CloseRequested(window::Id),
    Moved(window::Id, Point),
    Resized(window::Id, iced::Size),
    WidgetOpened(Kind, u64),
    WidgetToggle(Kind),
    WidgetDrag(Kind),
    WidgetResize(Kind),
    WidgetBg(Kind, Bg),
    WidgetTheme(Kind, Mode),
    WidgetOpacity(Kind, f32),
    WidgetOnTop(Kind, bool),
    WidgetMap(MapMsg),
    WidgetZoom(f64),
    WidgetSettings,
    SaveWidgets,
    Panel,
    // Notifications
    NotifyStartEnd(bool),
    NotifyUmbrella(bool),
    Units(units::Units),
    NotifyRadius(bool),
    NotifyKm(u32),
    NotifyExtreme(bool),
    NotifyStorms(bool),
    NotifyHealth(usize, bool), // index into HEALTH_IDS
    NotifyTest,
    Nearby(Coords, Result<Vec<(f64, f64)>, String>),
}

struct App {
    f: Option<Forecast>,
    astro: Option<Astro>,
    storms: Vec<Storm>,
    loading: bool,
    failed: bool,
    tab: Tab,
    mode: Mode,
    open_hours: Vec<bool>,
    open_days: Vec<bool>,
    // Location: a place picked in the search wins over the OS location.
    coords: Coords,
    manual: Option<Place>,
    located: Option<bool>, // None while asking the OS
    search_open: bool,
    query: String,
    results: Vec<(Place, String)>,
    search: Search,
    search_seq: u64,
    // Radar
    view: View,
    tiles: Tiles,
    frames: Vec<RadarFrame>,
    grid: Option<RainGrid>, // the model's forecast, which the timeline plays after the newest frame
    frame: usize,
    playing: bool,
    rain: bool,
    satellite: bool,
    owm: Vec<&'static str>,
    owm_ok: bool,
    legend: bool,
    info: Option<(&'static str, Option<f64>)>,
    prefetch: bool, // all frames, once the user plays or scrubs the timeline
    rv_sent: VecDeque<Instant>, // RainViewer requests in the last minute
    backlog: bool,  // radar tiles left for when the budget frees up
    // Windows: the main one (None while only in the tray) and the open widgets
    main: Option<window::Id>,
    windows: HashMap<window::Id, Kind>,
    hwnds: HashMap<Kind, u64>,
    widgets: HashMap<Kind, widgets::Cfg>,
    widgets_dirty: bool,
    wview: View, // the radar widget pans and zooms on its own
    panel: bool, // notification and widget settings in place of the tab content
    notify: notify::Settings,
    units: units::Units,
    born: Instant, // the mascot's animation clock
}

impl App {
    fn new() -> (Self, Task<Msg>) {
        let manual = location::load_saved();
        let coords = manual.as_ref().map_or(api::DEFAULT_COORDS, |p| Coords {
            lat: p.lat,
            lon: p.lon,
        });
        let app = App {
            f: None,
            astro: None,
            storms: vec![],
            loading: true,
            failed: false,
            open_hours: vec![],
            open_days: vec![],
            tab: Tab::Now,
            mode: Mode::Auto,
            coords,
            located: manual.as_ref().map(|_| true),
            manual,
            search_open: false,
            query: String::new(),
            results: vec![],
            search: Search::Idle,
            search_seq: 0,
            view: View::new(coords.lat, coords.lon),
            tiles: Tiles::default(),
            frames: vec![],
            grid: None,
            frame: 0,
            playing: false,
            rain: true,
            satellite: false,
            owm: vec![],
            owm_ok: false,
            legend: false,
            info: None,
            prefetch: false,
            rv_sent: VecDeque::new(),
            backlog: false,
            main: None,
            windows: HashMap::new(),
            hwnds: HashMap::new(),
            widgets: widgets::load(),
            widgets_dirty: false,
            wview: View::new(coords.lat, coords.lon),
            panel: false,
            notify: notify::load(),
            units: units::load(),
            born: Instant::now(),
        };
        let mut app = app;
        let open: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| app.widgets[k].open)
            .collect();
        tray::create(&open);
        let mut windows = vec![app.open_main()];
        windows.extend(open.into_iter().map(|k| app.open_widget(k)));
        let first = if app.manual.is_some() {
            app.load()
        } else {
            Task::perform(location::locate(), Msg::Located)
        };
        let tilejson = async {
            let v: serde_json::Value =
                serde_json::from_slice(&api::get_bytes(map::TILEJSON.into()).await?)
                    .map_err(|e| e.to_string())?;
            v["tiles"][0]
                .as_str()
                .map(str::to_string)
                .ok_or("tilejson sin tiles".to_string())
        };
        let boot = Task::batch(
            [
                first,
                Task::perform(tilejson, Msg::TileJson),
                Task::perform(api::fetch_radar_frames(), Msg::Frames),
                Task::perform(api::owm_available(), Msg::Owm),
            ]
            .into_iter()
            .chain(windows),
        );
        (app, boot)
    }

    fn open_main(&mut self) -> Task<Msg> {
        if let Some(id) = self.main {
            return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
        }
        let (id, open) = window::open(main_settings());
        self.main = Some(id);
        open.discard()
    }

    fn open_widget(&mut self, kind: Kind) -> Task<Msg> {
        if self.windows.values().any(|k| *k == kind) {
            return Task::none();
        }
        if kind == Kind::Radar {
            self.wview = View {
                zoom: 7.0,
                ..View::new(self.coords.lat, self.coords.lon)
            };
        }
        let (id, open) = window::open(widgets::settings(kind, &self.widgets[&kind]));
        self.windows.insert(id, kind);
        open.then(window::raw_id::<Msg>)
            .map(move |h| Msg::WidgetOpened(kind, h))
    }

    fn set_widget(&mut self, kind: Kind, open: bool) -> Task<Msg> {
        self.widgets.get_mut(&kind).unwrap().open = open;
        widgets::save(&self.widgets);
        tray::set_checked(kind, open);
        if open {
            return self.open_widget(kind);
        }
        self.hwnds.remove(&kind);
        match self.widget_id(kind) {
            Some(id) => {
                self.windows.remove(&id);
                window::close(id)
            }
            None => Task::none(),
        }
    }

    fn widget_id(&self, kind: Kind) -> Option<window::Id> {
        self.windows
            .iter()
            .find(|(_, k)| **k == kind)
            .map(|(id, _)| *id)
    }

    // Re-applies backdrop, dark mode and opacity after a setting (or the automatic theme) changes.
    fn restyle(&self, kind: Kind) {
        if let Some(h) = self.hwnds.get(&kind) {
            widgets::restyle(
                *h,
                &self.widgets[&kind],
                self.dark_for(self.widgets[&kind].theme),
            );
        }
    }

    fn place_name(&self) -> &str {
        match (&self.manual, &self.f, self.located) {
            (Some(m), _, _) => m.name.as_str(),
            (None, Some(f), _) => f.place.as_str(),
            (None, None, None) => "Buscando tu ubicación…",
            (None, None, Some(_)) => api::DEFAULT_PLACE,
        }
    }

    // Same rules as the web's checkAlerts: rain soon, rain nearby, extreme forecast, health, cyclones.
    fn check_alerts(&self) -> Task<Msg> {
        let (Some(f), n) = (&self.f, self.notify) else {
            return Task::none();
        };
        if n.start_end {
            let nc = nowcast(&f.minutely.time, &f.minutely.precipitation, &f.current.time);
            if let Some(m) = rain_alert(nc.as_ref()) {
                notify::send(&m, &m, notify::HOUR_MS);
            }
        }
        if n.umbrella
            && let Some((key, text)) = umbrella_alert(&f.hourly, start_hour(f), &f.current.time)
        {
            notify::send(&text, &key, 24 * notify::HOUR_MS);
        }
        // Each alert notifies once per 12 h (per rule and day; per name for cyclones).
        let ttl = 12 * notify::HOUR_MS;
        if n.extreme {
            for a in extreme_alerts(&f.hourly, start_hour(f), 24) {
                let body = format!(
                    "{}, {}. {}",
                    a.title,
                    when_label(&a.at, &f.current.time),
                    a.detail
                );
                notify::send(&body, &format!("{}:{}", a.kind, &a.at[..10]), ttl);
            }
        }
        for a in health_alerts(
            &f.hourly,
            start_hour(f),
            f.air.as_ref().map(|a| a.us_aqi),
            24,
        ) {
            let on = HEALTH_IDS
                .iter()
                .position(|&id| id == a.kind)
                .is_some_and(|i| n.health[i]);
            if on {
                let body = format!(
                    "{}, {}. {}",
                    a.title,
                    when_label(&a.at, &f.current.time),
                    a.detail
                );
                notify::send(&body, &format!("health:{}:{}", a.kind, &a.at[..10]), ttl);
            }
        }
        if n.storms {
            for s in &self.storms {
                let key = format!("storm:{}", s.name.as_deref().unwrap_or(""));
                notify::send(&storm_alert(s), &key, ttl);
            }
        }
        if n.radius {
            let c = self.coords;
            return Task::perform(api::fetch_nearby(c, n.km), move |r| Msg::Nearby(c, r));
        }
        Task::none()
    }

    // Forecast and storms in parallel; astro follows the forecast because it needs its timezone.
    // Replies carry the coordinates they were asked for, so a late answer for an old place is dropped.
    fn load(&self) -> Task<Msg> {
        let c = self.coords;
        Task::batch([
            Task::perform(api::fetch_weather(c), move |r| Msg::Weather(c, r)),
            Task::perform(api::fetch_storms(c), move |r| Msg::Storms(c, r)),
            Task::perform(api::fetch_rain_grid(c), move |r| Msg::Grid(c, r)),
        ])
    }

    fn set_coords(&mut self, c: Coords) -> Task<Msg> {
        self.coords = c;
        (self.view.lat, self.view.lon) = (c.lat, c.lon);
        self.f = None;
        self.astro = None;
        self.storms.clear();
        self.loading = true;
        self.failed = false;
        Task::batch([self.load(), self.fetch_tiles()])
    }

    // Timeline past the newest radar frame: grid slots still ahead of it (web: `future` in RadarMap.svelte).
    fn future(&self) -> Vec<usize> {
        let newest = self.frames.last().map_or(0, |f| f.time);
        self.grid.as_ref().map_or(vec![], |g| {
            (0..g.times.len())
                .filter(|&i| g.times[i] > newest)
                .collect()
        })
    }

    // Last timeline index: radar frames first, then the forecast slots.
    fn end(&self) -> usize {
        (self.frames.len() + self.future().len()).saturating_sub(1)
    }

    // The grid slot on screen, when the timeline is past the radar.
    fn slot(&self) -> Option<usize> {
        self.frame
            .checked_sub(self.frames.len())
            .and_then(|k| self.future().get(k).copied())
    }

    // The forecast squares for the slot on screen, coloured like the radar legend.
    fn cells(&self) -> Vec<(f64, f64, f64, f64, iced::Color)> {
        let (Some(g), Some(t), true) = (&self.grid, self.slot(), self.rain) else {
            return vec![];
        };
        g.mm[t]
            .iter()
            .enumerate()
            .filter_map(|(i, mm)| {
                let c = legend::rain_color(mm * 4.0)?; // mm per 15 min → mm/h
                let la = g.lat0 + (i / g.n) as f64 * g.dlat;
                let lo = g.lon0 + (i % g.n) as f64 * g.dlon;
                Some((
                    la - g.dlat / 2.0,
                    la + g.dlat / 2.0,
                    lo - g.dlon / 2.0,
                    lo + g.dlon / 2.0,
                    legend::argb(c),
                ))
            })
            .collect()
    }

    // What the map draws on top of the base map: satellite, OpenWeather layers, then the radar frame.
    // With `all_frames`, the other radar frames follow (newest first) so playback doesn't wait for tiles.
    fn rasters(&self, all_frames: bool) -> Vec<Raster> {
        let mut out = vec![];
        if self.satellite {
            out.push(Raster {
                template: SATELLITE_TILES.into(),
                max_z: 7,
                opacity: 0.55,
                limited: false,
            });
        }
        if self.owm_ok {
            for s in legend::OWM_SCALES
                .iter()
                .filter(|s| self.owm.contains(&s.id))
            {
                out.push(Raster {
                    template: format!("{}/api/tiles/{}/{{z}}/{{x}}/{{y}}.png", api::API_BASE, s.id),
                    max_z: 12,
                    opacity: 0.7,
                    limited: false,
                });
            }
        }
        if self.rain {
            let mut frames: Vec<&RadarFrame> = self.frames.get(self.frame).into_iter().collect();
            if all_frames {
                frames.extend(
                    self.frames
                        .iter()
                        .rev()
                        .filter(|f| Some(*f) != self.frames.get(self.frame)),
                );
            }
            out.extend(frames.into_iter().map(|f| Raster {
                template: f.url.clone(),
                max_z: 7,
                opacity: 0.8,
                limited: true,
            }));
        }
        out
    }

    // RainViewer allows 100 requests per IP per minute; radar tiles over the budget wait (see Msg::Pump).
    fn fetch_tiles(&mut self) -> Task<Msg> {
        let now = Instant::now();
        while self
            .rv_sent
            .front()
            .is_some_and(|t| now - *t > Duration::from_secs(60))
        {
            self.rv_sent.pop_front();
        }
        let rasters = self.rasters(self.prefetch);
        let mut views = vec![self.view];
        if self.widget_id(Kind::Radar).is_some() {
            views.push(self.wview);
        }
        let (fetches, backlog) = self.tiles.missing(
            &views,
            &rasters,
            RADAR_BUDGET.saturating_sub(self.rv_sent.len()),
        );
        self.backlog = backlog;
        Task::batch(fetches.into_iter().map(|f| match f {
            Fetch::Vector(id, url) => Task::perform(
                async move { mvt::decode(&api::get_bytes(url).await?).map(Arc::new) },
                move |r| Msg::Vector(id, r),
            ),
            Fetch::Raster(url, limited) => {
                if limited {
                    self.rv_sent.push_back(now);
                }
                let key = url.clone();
                Task::perform(api::get_bytes(url), move |r| Msg::Raster(key, r))
            }
        }))
    }

    fn dark(&self) -> bool {
        self.dark_for(self.mode)
    }

    fn dark_for(&self, mode: Mode) -> bool {
        match mode {
            // Open-Meteo's current.time is local time at the location; light until the first forecast.
            Mode::Auto => self
                .f
                .as_ref()
                .is_some_and(|f| theme_at(minutes(&f.current.time)) == weather::Theme::Dark),
            Mode::Light => false,
            Mode::Dark => true,
        }
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Refresh => {
                self.loading = true;
                return self.load();
            }
            Msg::Weather(c, _) | Msg::Astro(c, _) | Msg::Storms(c, _) if c != self.coords => {}
            Msg::Weather(c, Ok(f)) => {
                // Keep which rows are open across refreshes; reset only when the shape changes.
                if self.open_hours.len() != f.hourly.time.len() {
                    self.open_hours = vec![false; f.hourly.time.len()];
                }
                if self.open_days.len() != f.daily.time.len() {
                    self.open_days = vec![false; f.daily.time.len()];
                    self.open_days[0] = true;
                }
                let tz = f.timezone.clone();
                tray::set_tooltip(&format!(
                    "Weather Viwer · {} · {}° {}",
                    self.place_name_for(&f),
                    self.units.t(f.current.temperature),
                    sky(f.current.weather_code, f.current.is_day).label
                ));
                self.f = Some(f);
                self.loading = false;
                self.failed = false;
                // The automatic theme may have flipped with the hour: widgets follow it.
                for kind in Kind::ALL {
                    self.restyle(kind);
                }
                return Task::batch([
                    Task::perform(api::fetch_astro(c, tz), move |r| Msg::Astro(c, r)),
                    self.check_alerts(),
                ]);
            }
            Msg::Weather(_, Err(e)) => {
                // A failed refresh keeps the last forecast on screen; the error card shows only without data.
                eprintln!("weather: {e}");
                self.loading = false;
                self.failed = true;
            }
            Msg::Astro(_, Ok(a)) => self.astro = Some(a),
            Msg::Astro(_, Err(e)) => eprintln!("astro: {e}"),
            Msg::Storms(_, Ok(s)) => {
                self.storms = s;
                return self.check_alerts();
            }
            Msg::Storms(_, Err(e)) => eprintln!("storms: {e}"),
            Msg::Tab(t) => {
                self.tab = t;
                self.panel = false;
            }
            Msg::Theme => {
                self.mode = match self.mode {
                    Mode::Auto => Mode::Light,
                    Mode::Light => Mode::Dark,
                    Mode::Dark => Mode::Auto,
                }
            }
            Msg::Hour(i) => self.open_hours[i] = !self.open_hours[i],
            Msg::Day(i) => self.open_days[i] = !self.open_days[i],

            Msg::Located(r) => {
                if self.manual.is_some() {
                    return Task::none(); // a place was picked while the OS was answering
                }
                self.located = Some(r.is_ok());
                let c = match r {
                    Ok((lat, lon)) => Coords { lat, lon },
                    Err(e) => {
                        eprintln!("location: {e}");
                        api::DEFAULT_COORDS
                    }
                };
                // Without OS location (Linux, macOS) the search opens by itself so the user picks the place.
                if !location::AUTOMATIC && !self.search_open {
                    self.search_open = true;
                    return Task::batch([
                        self.set_coords(c),
                        iced::widget::operation::focus(SEARCH_ID),
                    ]);
                }
                return self.set_coords(c);
            }
            Msg::SearchToggle => {
                self.search_open = !self.search_open;
                if self.search_open {
                    return iced::widget::operation::focus(SEARCH_ID);
                }
            }
            Msg::Query(q) => {
                self.query = q;
                self.search_seq += 1;
                if self.query.trim().chars().count() < 2 {
                    self.results.clear();
                    self.search = Search::Idle;
                    return Task::none();
                }
                self.search = Search::Busy;
                let seq = self.search_seq;
                return Task::perform(api::fetch_places(self.query.clone()), move |r| {
                    Msg::Places(seq, r)
                });
            }
            Msg::Places(seq, _) if seq != self.search_seq => {}
            Msg::Places(_, Ok(list)) => {
                self.results = list;
                self.search = Search::Idle;
            }
            Msg::Places(_, Err(e)) => {
                eprintln!("places: {e}");
                self.search = Search::Failed;
            }
            Msg::Pick(p) => {
                location::save(Some(&p));
                let c = Coords {
                    lat: p.lat,
                    lon: p.lon,
                };
                self.manual = Some(p);
                self.located = Some(true);
                self.close_search();
                return self.set_coords(c);
            }
            Msg::MyLocation => {
                location::save(None);
                self.manual = None;
                self.located = None;
                self.close_search();
                return Task::perform(location::locate(), Msg::Located);
            }

            Msg::Map(m) => {
                match m {
                    MapMsg::Size(s) => self.view.size = s,
                    MapMsg::Pan(dx, dy) => self.view.pan(dx, dy),
                    MapMsg::Zoom(d, at) => self.view.zoom_at(d, at),
                }
                return self.fetch_tiles();
            }
            Msg::ZoomBy(d) => {
                let center = Point::new(self.view.size.width / 2.0, self.view.size.height / 2.0);
                self.view.zoom_at(d, center);
                return self.fetch_tiles();
            }
            Msg::Recenter => {
                (self.view.lat, self.view.lon) = (self.coords.lat, self.coords.lon);
                self.view.zoom = map::HOME_ZOOM;
                return self.fetch_tiles();
            }

            Msg::Shell(tray::Shell::Open) => return self.open_main(),
            Msg::Shell(tray::Shell::Toggle(kind)) => {
                let open = !self.widgets[&kind].open;
                return self.set_widget(kind, open);
            }
            Msg::Shell(tray::Shell::Quit) => {
                widgets::save(&self.widgets);
                return iced::exit();
            }
            Msg::CloseRequested(id) if Some(id) == self.main => {
                if !tray::AVAILABLE {
                    return iced::exit();
                }
                self.main = None;
                notify::send(
                    "Weather Viwer sigue en la bandeja del sistema para avisarte. Para cerrarla, usa Salir en su menú.",
                    "tray-hint",
                    24 * notify::HOUR_MS,
                );
                return window::close(id);
            }
            Msg::CloseRequested(id) => {
                if let Some(kind) = self.windows.get(&id).copied() {
                    return self.set_widget(kind, false);
                }
            }
            Msg::Moved(id, p) => {
                if let Some(kind) = self.windows.get(&id) {
                    self.widgets.get_mut(kind).unwrap().pos = Some((p.x, p.y));
                    self.widgets_dirty = true;
                }
            }
            Msg::Resized(id, s) => {
                if let Some(kind) = self.windows.get(&id) {
                    self.widgets.get_mut(kind).unwrap().size = Some((s.width, s.height));
                    self.widgets_dirty = true;
                }
            }
            Msg::SaveWidgets => {
                widgets::save(&self.widgets);
                self.widgets_dirty = false;
            }
            Msg::WidgetOpened(kind, h) => {
                self.hwnds.insert(kind, h);
                widgets::started(
                    h,
                    kind,
                    &self.widgets[&kind],
                    self.dark_for(self.widgets[&kind].theme),
                );
                if kind == Kind::Radar {
                    return self.fetch_tiles();
                }
            }
            Msg::WidgetToggle(kind) => {
                let open = !self.widgets[&kind].open;
                return self.set_widget(kind, open);
            }
            Msg::WidgetDrag(kind) => {
                if let Some(id) = self.widget_id(kind) {
                    return window::drag(id);
                }
            }
            Msg::WidgetResize(kind) => {
                if let Some(id) = self.widget_id(kind) {
                    return window::drag_resize(id, window::Direction::SouthEast);
                }
            }
            Msg::WidgetBg(kind, bg) => {
                self.widgets.get_mut(&kind).unwrap().bg = bg;
                self.restyle(kind);
                self.widgets_dirty = true;
            }
            Msg::WidgetTheme(kind, mode) => {
                self.widgets.get_mut(&kind).unwrap().theme = mode;
                self.restyle(kind);
                self.widgets_dirty = true;
            }
            Msg::WidgetOpacity(kind, v) => {
                self.widgets.get_mut(&kind).unwrap().opacity = v;
                self.restyle(kind);
                self.widgets_dirty = true;
            }
            Msg::WidgetOnTop(kind, on) => {
                self.widgets.get_mut(&kind).unwrap().on_top = on;
                self.widgets_dirty = true;
                if let Some(id) = self.widget_id(kind) {
                    let level = if on {
                        window::Level::AlwaysOnTop
                    } else {
                        window::Level::Normal
                    };
                    return window::set_level(id, level);
                }
            }
            Msg::WidgetMap(m) => {
                match m {
                    MapMsg::Size(s) => self.wview.size = s,
                    MapMsg::Pan(dx, dy) => self.wview.pan(dx, dy),
                    MapMsg::Zoom(d, at) => self.wview.zoom_at(d, at),
                }
                return self.fetch_tiles();
            }
            Msg::WidgetZoom(d) => {
                let center = Point::new(self.wview.size.width / 2.0, self.wview.size.height / 2.0);
                self.wview.zoom_at(d, center);
                return self.fetch_tiles();
            }
            Msg::WidgetSettings => {
                self.panel = true;
                return self.open_main();
            }
            Msg::Panel => self.panel = !self.panel,
            Msg::NotifyStartEnd(v) => self.set_notify(|n| n.start_end = v),
            Msg::NotifyUmbrella(v) => self.set_notify(|n| n.umbrella = v),
            Msg::Units(u) => {
                self.units = u;
                units::save(u);
            }
            Msg::NotifyRadius(v) => self.set_notify(|n| n.radius = v),
            Msg::NotifyKm(km) => self.set_notify(|n| n.km = km),
            Msg::NotifyExtreme(v) => self.set_notify(|n| n.extreme = v),
            Msg::NotifyStorms(v) => self.set_notify(|n| n.storms = v),
            Msg::NotifyHealth(i, v) => self.set_notify(|n| n.health[i] = v),
            Msg::NotifyTest => notify::send("Así se verán los avisos del clima.", "test", 0),
            Msg::Nearby(c, Ok(points)) if c == self.coords => {
                if let Some(m) = nearby_alert(&points, self.notify.km) {
                    notify::send(&m, &m, notify::HOUR_MS);
                }
            }
            Msg::Nearby(_, Ok(_)) => {}
            Msg::Nearby(_, Err(e)) => eprintln!("nearby: {e}"),
            Msg::Layer(l) => {
                match l {
                    Layer::Rain => self.rain = !self.rain,
                    Layer::Satellite => self.satellite = !self.satellite,
                    Layer::Owm(id) => {
                        if let Some(i) = self.owm.iter().position(|o| *o == id) {
                            self.owm.remove(i);
                        } else {
                            self.owm.push(id);
                        }
                    }
                }
                return self.fetch_tiles();
            }
            Msg::Legend => self.legend = !self.legend,
            Msg::Info(i) => self.info = i,
            Msg::Play => {
                self.playing = !self.playing && self.end() > 0;
                self.prefetch = true;
                return self.fetch_tiles();
            }
            Msg::Pump => return self.fetch_tiles(),
            Msg::Tick => self.frame = (self.frame + 1) % (self.end() + 1),
            Msg::Anim => {}
            Msg::Frame(i) => {
                self.frame = i.min(self.end());
                self.playing = false;
                self.prefetch = true;
                return self.fetch_tiles();
            }
            Msg::Live => {
                self.frame = self.frames.len().saturating_sub(1);
                self.playing = false;
                return self.fetch_tiles();
            }
            Msg::RadarRefresh => {
                self.tiles.forget_failed();
                return Task::batch([
                    Task::perform(api::fetch_radar_frames(), Msg::Frames),
                    self.fetch_tiles(),
                ]);
            }
            Msg::TileJson(Ok(t)) => {
                self.tiles.template = Some(t);
                return self.fetch_tiles();
            }
            Msg::TileJson(Err(e)) => eprintln!("tilejson: {e}"),
            Msg::Vector(id, Ok(t)) => {
                self.tiles.vector.insert(id, Some(t));
                self.tiles.revision += 1;
            }
            Msg::Vector(_, Err(e)) => eprintln!("vector tile: {e}"),
            Msg::Raster(url, Ok(bytes)) => {
                self.tiles
                    .raster
                    .insert(url, Some(image::Handle::from_bytes(bytes)));
            }
            Msg::Raster(url, Err(e)) => {
                eprintln!("raster {url}: {e}");
                // Radar tiles go back in the queue (the budget paces the retry); other providers wait for RadarRefresh.
                if url.contains("rainviewer.com") {
                    self.tiles.raster.remove(&url);
                    self.backlog = true;
                }
            }
            Msg::Frames(Ok(frames)) => {
                // Stay on "live" across refreshes, and a forecast moment at its distance from it;
                // otherwise keep the index if it still exists.
                let old = self.frames.len();
                let live = !self.playing && self.frame + 1 == old;
                let ahead = self.frame.checked_sub(old);
                self.frames = frames;
                let last = self.frames.len().saturating_sub(1);
                self.frame = match ahead {
                    _ if live || old == 0 => last,
                    Some(k) => (self.frames.len() + k).min(self.end()),
                    None => self.frame.min(last),
                };
                return self.fetch_tiles();
            }
            Msg::Grid(c, Ok(g)) if c == self.coords => {
                self.grid = Some(g);
                self.frame = self.frame.min(self.end());
            }
            Msg::Grid(_, Err(e)) => eprintln!("rain grid: {e}"),
            Msg::Grid(..) => {} // optional: without it the timeline ends at the newest radar frame
            Msg::Prediction => {
                self.playing = false;
                let last = self.frames.len().saturating_sub(1);
                self.frame = if self.frame > last {
                    last
                } else {
                    (last + 1).min(self.end())
                };
                return self.fetch_tiles();
            }
            Msg::Frames(Err(e)) => eprintln!("radar frames: {e}"),
            Msg::Owm(ok) => self.owm_ok = ok,
        }
        Task::none()
    }

    fn set_notify(&mut self, f: impl FnOnce(&mut notify::Settings)) {
        f(&mut self.notify);
        notify::save(self.notify);
    }

    fn place_name_for<'a>(&'a self, f: &'a Forecast) -> &'a str {
        self.manual
            .as_ref()
            .map_or(f.place.as_str(), |m| m.name.as_str())
    }

    fn close_search(&mut self) {
        self.search_open = false;
        self.query.clear();
        self.results.clear();
        self.search = Search::Idle;
    }

    fn subscription(&self) -> Subscription<Msg> {
        let mut subs = vec![
            iced::time::every(REFRESH).map(|_| Msg::Refresh),
            iced::time::every(RADAR_REFRESH).map(|_| Msg::RadarRefresh),
        ];
        if self.playing {
            subs.push(iced::time::every(Duration::from_millis(700)).map(|_| Msg::Tick));
        }
        // The mascot moves only while it can be seen: main window open on "Ahora".
        if self.main.is_some() && self.tab == Tab::Now && !self.panel && self.f.is_some() {
            subs.push(iced::time::every(Duration::from_millis(66)).map(|_| Msg::Anim));
        }
        if self.backlog {
            subs.push(iced::time::every(Duration::from_secs(4)).map(|_| Msg::Pump));
        }
        if self.widgets_dirty {
            // Widget moves and resizes arrive per pixel; write them out at most every 2 s.
            subs.push(iced::time::every(Duration::from_secs(2)).map(|_| Msg::SaveWidgets));
        }
        subs.push(tray::events().map(Msg::Shell));
        subs.push(window::close_requests().map(Msg::CloseRequested));
        subs.push(iced::event::listen_with(|event, _, id| match event {
            iced::Event::Window(window::Event::Moved(p)) => Some(Msg::Moved(id, p)),
            iced::Event::Window(window::Event::Resized(s)) => Some(Msg::Resized(id, s)),
            _ => None,
        }));
        Subscription::batch(subs)
    }

    fn title(&self, id: window::Id) -> String {
        match self.windows.get(&id) {
            Some(kind) => format!("Weather Viwer · {}", kind.title()),
            None => "Weather Viwer".into(),
        }
    }

    fn theme(&self, id: window::Id) -> iced::Theme {
        let dark = match self.windows.get(&id) {
            Some(kind) => self.dark_for(self.widgets[kind].theme),
            None => self.dark(),
        };
        let p = palette(dark);
        iced::Theme::custom(
            "Weather Viwer".to_string(),
            iced::theme::Palette {
                background: p.gradient[1],
                text: p.fg,
                primary: p.accent,
                success: rgb(0x4ADE80),
                warning: WARN,
                danger: DANGER,
            },
        )
    }

    fn view(&self, id: window::Id) -> Element<'_, Msg> {
        if let Some(kind) = self.windows.get(&id) {
            return self.widget_view(*kind);
        }
        let p = palette(self.dark());
        let content = match (&self.f, self.tab) {
            _ if self.panel => card(p, None, None, self.widgets_panel(p)),
            (None, _) => self.load_state(p),
            (Some(f), Tab::Now) => self.now_tab(p, f),
            (Some(f), Tab::Hours) => self.hours_tab(p, f),
            (Some(f), Tab::Days) => self.days_tab(p, f),
            (Some(_), Tab::SunMoon) => match &self.astro {
                Some(a) => self.sun_moon_tab(p, a),
                None => card(
                    p,
                    Some("Sol y luna"),
                    None,
                    text("Los datos de sol y luna no están disponibles por ahora.").color(p.muted),
                ),
            },
        };
        let mut left = column![].spacing(14).width(580);
        if self.search_open {
            left = left.push(self.search_panel(p));
        }
        let left = left.push(self.tabs(p)).push(
            scrollable(container(content).padding(Padding {
                right: 14.0,
                ..Padding::ZERO
            }))
            .height(Fill)
            .style(quiet_scroll(p)),
        );
        // Open-Meteo's CC BY 4.0 asks for visible credit; the map credits its own sources on the canvas.
        let left = left.push(
            text("Datos: Open-Meteo (CC BY 4.0) · Íconos: Meteocons, Lucide")
                .size(11)
                .color(p.muted),
        );
        let body = row![left, self.radar(p)].spacing(20).height(Fill);
        let bg = iced::gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, p.gradient[0])
            .add_stop(0.45, p.gradient[1])
            .add_stop(1.0, p.gradient[2]);
        let page = container(column![self.header(p), body].spacing(16).padding(Padding {
            top: 16.0,
            right: 24.0,
            bottom: 24.0,
            left: 24.0,
        }))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(iced::Gradient::Linear(bg).into()),
            text_color: Some(p.fg),
            ..Default::default()
        });
        // Always a two-layer stack, so opening the sheet doesn't rebuild the tree (and reset the scroll).
        let sheet: Element<'_, Msg> = match self.info {
            None => space().into(),
            Some((topic, reading)) => {
                // Modal: the dimmed backdrop swallows input and closes on click; the sheet itself is opaque to it.
                let backdrop =
                    center(opaque(info_sheet(p, topic, reading))).style(|_| container::Style {
                        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.5).into()),
                        ..Default::default()
                    });
                opaque(mouse_area(backdrop).on_press(Msg::Info(None)))
            }
        };
        stack![page, sheet].into()
    }

    // Loading / error state for the tabs before the first forecast arrives.
    fn load_state(&self, p: Palette) -> Element<'_, Msg> {
        if self.located.is_none() {
            card(p, None, None, text("Buscando tu ubicación…").color(p.muted))
        } else if self.failed && !self.loading {
            card(
                p,
                None,
                Some(DANGER),
                column![
                    text("No se pudo cargar el clima.").font(BOLD),
                    text("Revisa tu conexión e inténtalo de nuevo.")
                        .size(14)
                        .color(p.muted),
                    button(text("Reintentar").size(14))
                        .padding([6, 14])
                        .style(pill(p, true))
                        .on_press(Msg::Refresh),
                ]
                .spacing(8),
            )
        } else {
            card(p, None, None, text("Cargando pronóstico…").color(p.muted))
        }
    }

    fn search_panel(&self, p: Palette) -> Element<'_, Msg> {
        let input = text_input("Busca una ciudad o colonia…", &self.query)
            .id(SEARCH_ID)
            .on_input(Msg::Query)
            .padding([10, 14])
            .size(15)
            .style(move |_, status| text_input::Style {
                background: tint(p.fg, 0.06).into(),
                border: Border {
                    color: if matches!(status, text_input::Status::Focused { .. }) {
                        p.accent
                    } else {
                        p.faint
                    },
                    width: 1.0,
                    radius: 12.0.into(),
                },
                icon: p.muted,
                placeholder: p.muted,
                value: p.fg,
                selection: tint(p.accent, 0.35),
            });
        let mine = button(
            row![
                lucide(L_NAV, 16.0, p.fg),
                text("Usar mi ubicación").size(14)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .style(pill(p, false))
        .on_press(Msg::MyLocation);
        let mut col = column![row![input, mine].spacing(10).align_y(Alignment::Center)].spacing(6);
        for (place, detail) in &self.results {
            col = col.push(
                button(column![
                    text(&place.name).font(MEDIUM),
                    text(detail).size(12).color(p.muted)
                ])
                .width(Fill)
                .padding([8, 12])
                .style(move |_, status| button::Style {
                    background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                        .then(|| tint(p.fg, 0.08).into()),
                    text_color: p.fg,
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .on_press(Msg::Pick(place.clone())),
            );
        }
        let status = match self.search {
            Search::Busy => Some("Buscando…"),
            Search::Failed => Some("No se pudo buscar. Inténtalo de nuevo."),
            Search::Idle if self.results.is_empty() && self.query.trim().chars().count() >= 2 => {
                Some("Sin resultados")
            }
            Search::Idle => None,
        };
        if let Some(s) = status {
            col = col.push(container(text(s).size(13).color(p.muted)).padding([4, 12]));
        }
        card(p, None, None, col)
    }

    fn header(&self, p: Palette) -> Element<'_, Msg> {
        let place = self.place_name();
        let sub = if self.located == Some(false) && self.manual.is_none() {
            if location::AUTOMATIC {
                "Ubicación aproximada: activa la ubicación de Windows o busca un lugar".to_string()
            } else {
                "Ubicación aproximada: busca tu ciudad para ver su pronóstico".to_string()
            }
        } else {
            let tz = self
                .f
                .as_ref()
                .map_or(String::new(), |f| format!(" · {}", f.timezone));
            format!("{:.4}, {:.4}{tz}", self.coords.lat, self.coords.lon)
        };
        let now: Element<_> = match &self.f {
            Some(f) => {
                let s = sky(f.current.weather_code, f.current.is_day);
                row![
                    icon(&s.icon, 44.0),
                    text(format!(
                        "{}{}",
                        self.units.t(f.current.temperature),
                        self.units.temp_label()
                    ))
                    .size(20)
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            }
            None => space().into(),
        };
        let (mode_icon, mode_label) = match self.mode {
            Mode::Auto => (L_SUN_MOON, "Automático"),
            Mode::Light => (L_SUN, "Claro"),
            Mode::Dark => (L_MOON, "Oscuro"),
        };
        let place_button = button(
            column![
                row![
                    lucide(L_PIN, 18.0, DANGER),
                    text(place).size(20).font(BOLD),
                    lucide(
                        if self.search_open {
                            L_CHEVRON_UP
                        } else {
                            L_CHEVRON
                        },
                        16.0,
                        p.muted
                    )
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(sub).size(13).color(p.muted),
            ]
            .spacing(2),
        )
        .padding([4, 8])
        .style(move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| tint(p.fg, 0.06).into()),
            text_color: p.fg,
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(Msg::SearchToggle);
        row![
            place_button,
            space::horizontal(),
            now,
            button(
                row![
                    lucide(mode_icon, 16.0, p.fg),
                    text(format!("Tema: {mode_label}")).size(14)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            )
            .padding([8, 14])
            .style(pill(p, false))
            .on_press(Msg::Theme),
            button(
                row![
                    lucide(
                        L_SLIDERS,
                        16.0,
                        if self.panel { on_accent(p) } else { p.fg }
                    ),
                    text("Avisos y widgets").size(14)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            )
            .padding([8, 14])
            .style(pill(p, self.panel))
            .on_press(Msg::Panel),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }

    fn tabs(&self, p: Palette) -> Element<'_, Msg> {
        let tabs = [
            (Tab::Now, "Ahora"),
            (Tab::Hours, "Por horas"),
            (Tab::Days, "Por días"),
            (Tab::SunMoon, "Sol y luna"),
        ];
        row(tabs.map(|(t, label)| {
            button(text(label).size(14).font(MEDIUM))
                .padding([8, 16])
                .style(pill(p, self.tab == t && !self.panel))
                .on_press(Msg::Tab(t))
                .into()
        }))
        .spacing(8)
        .into()
    }

    fn now_tab<'a>(&'a self, p: Palette, f: &'a Forecast) -> Element<'a, Msg> {
        let (cur, h, d) = (&f.current, &f.hourly, &f.daily);
        let start = start_hour(f);
        let alerts = extreme_alerts(h, start, 24);
        let rain = nowcast(&f.minutely.time, &f.minutely.precipitation, &cur.time);
        let mut col = column![].spacing(14);

        if !alerts.is_empty() || !self.storms.is_empty() {
            let storms = self.storms.iter().map(|s| -> Element<'a, Msg> {
                row![
                    icon(alert_icon("cyclone"), 40.0),
                    text(storm_alert(s)).font(MEDIUM)
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            });
            let rows = storms.chain(alerts.iter().map(|a| {
                row![
                    icon(alert_icon(a.kind), 40.0),
                    column![
                        text(format!("{} · {}", a.title, when_label(&a.at, &cur.time)))
                            .font(MEDIUM),
                        text(a.detail.clone()).size(13).color(p.muted)
                    ]
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            }));
            col = col.push(card(
                p,
                Some("Clima extremo"),
                Some(DANGER),
                column(rows)
                    .push(
                        text("Estimado con el pronóstico, no es un aviso oficial.")
                            .size(12)
                            .color(p.muted),
                    )
                    .spacing(8),
            ));
        }

        let (title, detail) = match &rain {
            Some(r) if r.in_minutes == 0 => (format!("Lluvia {} ahora", r.intensity), r),
            Some(r) => (
                format!("Lluvia {} en ~{} min", r.intensity, r.in_minutes),
                r,
            ),
            None => (
                String::new(),
                &Nowcast {
                    in_minutes: 0,
                    duration_minutes: 0,
                    peak_mm_h: 0.0,
                    intensity: "",
                },
            ),
        };
        let nowcast_body: Element<_> = if rain.is_some() {
            column![
                text(title).font(BOLD),
                text(format!(
                    "Duración estimada ~{} min · máx. {} mm/h",
                    detail.duration_minutes,
                    f1(detail.peak_mm_h)
                ))
                .size(13)
                .color(p.muted)
            ]
            .into()
        } else {
            column![
                text("Sin lluvia prevista en las próximas 3 horas").font(BOLD),
                text("Alerta de precipitación cada 15 min")
                    .size(13)
                    .color(p.muted)
            ]
            .into()
        };
        col = col.push(card(
            p,
            None,
            rain.as_ref().map(|_| WARN),
            row![
                icon(
                    if rain.is_some() {
                        "raindrops"
                    } else {
                        "umbrella"
                    },
                    48.0
                ),
                nowcast_body
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ));

        let s = sky(cur.weather_code, cur.is_day);
        col = col.push(card(
            p,
            None,
            None,
            column![
                row![
                    text("Tiempo actual").size(13).color(p.muted),
                    space::horizontal(),
                    text(&cur.time[11..]).size(13).color(p.muted)
                ],
                row![
                    column![
                        canvas(art::Penguin {
                            m: mascot(
                                cur.weather_code,
                                cur.is_day,
                                cur.temperature,
                                f.air.as_ref().map(|a| a.us_aqi)
                            ),
                            t: self.born.elapsed().as_secs_f32(),
                        })
                        .width(130)
                        .height(130),
                        text(s.label).size(18)
                    ]
                    .spacing(6)
                    .align_x(Alignment::Center)
                    .width(Fill),
                    column![
                        row![
                            text(self.units.t(cur.temperature)).size(72).font(Font {
                                weight: font::Weight::Light,
                                ..Font::DEFAULT
                            }),
                            text(self.units.temp_label()).size(26)
                        ],
                        row![
                            text(format!("↑ {}", self.units.deg(d.max[0])))
                                .size(18)
                                .color(p.max),
                            text(format!("↓ {}", self.units.deg(d.min[0])))
                                .size(18)
                                .color(p.min)
                        ]
                        .spacing(12),
                    ]
                    .push(f.air.as_ref().map(|aq| {
                        let (label, color) = aqi_level(aq.us_aqi);
                        container(
                            row![
                                container(space()).width(8).height(8).style(move |_| {
                                    container::Style {
                                        background: Some(rgb(color).into()),
                                        border: Border {
                                            radius: 4.0.into(),
                                            ..Default::default()
                                        },
                                        ..Default::default()
                                    }
                                }),
                                text(format!("ICA {} · {label}", aq.us_aqi)).size(13)
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([4, 12])
                        .style(move |_| container::Style {
                            background: Some(tint(p.fg, 0.1).into()),
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                    }))
                    .spacing(6)
                    .align_x(Alignment::Center)
                    .width(Fill),
                ]
                .align_y(Alignment::Center),
                container(
                    text(format!(
                        "Sensación térmica {}",
                        self.units.deg(cur.apparent_temperature)
                    ))
                    .size(14)
                    .color(p.muted)
                )
                .center_x(Fill),
            ]
            .spacing(8),
        ));

        col = col.push(card(
            p,
            Some("Próximas 24 horas"),
            None,
            self.hourly_strip(p, f, start),
        ));
        col = col.push(card(
            p,
            Some("Pronóstico de 5 días"),
            None,
            self.day_ranges(p, f),
        ));
        col = col.push(self.gauges(p, f, start));

        // (icon, label, value, glossary topic, reading in the topic's unit)
        let conditions = [
            (
                "cloudy",
                "Nubosidad",
                format!("{}%", cur.cloud_cover),
                "clouds",
                cur.cloud_cover as f64,
            ),
            (
                "eye",
                "Visibilidad",
                format!("{} km", f0(cur.visibility / 1000.0)),
                "visibility",
                cur.visibility / 1000.0,
            ),
            (
                "raindrop",
                "Precipitación (últimos 15 min)",
                format!("{} mm", cur.precipitation),
                "precipitation",
                cur.precipitation,
            ),
            (
                "thermometer-colder",
                "Punto de rocío",
                self.units.deg(cur.dew_point),
                "dew",
                cur.dew_point,
            ),
        ];
        let grid = column(conditions.chunks(2).map(|pair| {
            row(pair
                .iter()
                .map(|(i, l, v, topic, r)| condition(p, i, l, v.clone(), topic, *r)))
            .spacing(12)
            .into()
        }))
        .spacing(14);
        col = col.push(card(p, Some("Más condiciones"), None, grid));

        if let Some(aq) = &f.air {
            let (label, color) = aqi_level(aq.us_aqi);
            let pollutants = [
                ("PM2.5", aq.pm25),
                ("PM10", aq.pm10),
                ("Ozono", aq.ozone),
                ("NO₂", aq.no2),
            ];
            // Own title row (not card's), so the "i" sits next to it.
            let title = row![
                text("Calidad del aire").size(15).font(BOLD).width(Fill),
                info_button(p, "aqi", Some(aq.us_aqi as f64))
            ]
            .align_y(Alignment::Center);
            col = col.push(card(
                p,
                None,
                None,
                column![
                    title,
                    row![
                        canvas(AqiRing {
                            aqi: aq.us_aqi,
                            color: rgb(color),
                            palette: p
                        })
                        .width(130)
                        .height(130),
                        column![
                            row![
                                icon("smoke-particles", 28.0),
                                text(label).color(rgb(color)).font(BOLD)
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center)
                        ]
                        .extend(
                            pollutants
                                .map(|(k, v)| text(format!("{k} {} µg/m³", f1(v))).size(14).into())
                        )
                        .spacing(4),
                    ]
                    .spacing(24)
                    .align_y(Alignment::Center)
                ]
                .spacing(10),
            ));
        }
        col.into()
    }

    // Next five days as range bars on one shared scale; today marks the current temperature.
    fn day_ranges<'a>(&'a self, p: Palette, f: &'a Forecast) -> Element<'a, Msg> {
        let d = &f.daily;
        let n = d.time.len().min(5);
        let lo = d.min[..n].iter().copied().fold(f64::INFINITY, f64::min);
        let hi = d.max[..n].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let rows = (0..n).map(|i| -> Element<'a, Msg> {
            let pr = d.precipitation_probability[i];
            row![
                text(day_name(i, &d.time[i])).font(MEDIUM).width(56),
                icon(&sky(d.weather_code[i], true).icon, 36.0),
                text(if pr >= 10 {
                    format!("{pr}%")
                } else {
                    String::new()
                })
                .size(13)
                .color(p.accent)
                .width(44),
                text(self.units.deg(d.min[i]))
                    .color(p.muted)
                    .width(36)
                    .align_x(Alignment::End),
                canvas(art::RangeBar {
                    lo,
                    hi,
                    min: d.min[i],
                    max: d.max[i],
                    now: (i == 0).then_some(f.current.temperature),
                    palette: p,
                })
                .width(Fill)
                .height(16),
                text(self.units.deg(d.max[i])).font(MEDIUM).width(36),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        });
        column(rows)
            .push(
                container(
                    button(
                        text(format!("Ver los {} días", d.time.len()))
                            .size(13)
                            .font(MEDIUM),
                    )
                    .padding([6, 14])
                    .style(pill(p, false))
                    .on_press(Msg::Tab(Tab::Days)),
                )
                .align_right(Fill),
            )
            .spacing(10)
            .into()
    }

    // Six gauge tiles, three per row: UV, humidity, feels-like, wind, sun, pressure (mobile's Gauges.kt).
    fn gauges<'a>(&'a self, p: Palette, f: &'a Forecast, start: usize) -> Element<'a, Msg> {
        use art::Dial;
        let (cur, d) = (&f.current, &f.daily);
        let rise = minutes(&d.sunrise[0]) as f32;
        let set = minutes(&d.sunset[0]) as f32;
        let now = minutes(&cur.time) as f32;
        let daytime = (rise..set).contains(&now);
        let trend = pressure_trend(cur.pressure, f.hourly.pressure.get(start + 3).copied());
        let note = feels_note(cur.apparent_temperature, cur.temperature);
        let (sun_title, sun_time) = if daytime {
            ("Atardecer", &d.sunset[0][11..])
        } else {
            ("Amanecer", &d.sunrise[0][11..])
        };
        // (title, value, caption, dial, glossary topic, reading)
        type Tile = (String, String, String, Dial, &'static str, Option<f64>);
        let tiles: Vec<Tile> = vec![
            (
                "Índice UV".into(),
                f0(cur.uv_index),
                uv_label(cur.uv_index).into(),
                Dial::Uv(cur.uv_index),
                "uv",
                Some(cur.uv_index),
            ),
            (
                "Humedad".into(),
                format!("{} %", cur.humidity),
                format!("Punto de rocío {}", self.units.deg(cur.dew_point)),
                Dial::Humidity(cur.humidity),
                "humidity",
                Some(cur.humidity as f64),
            ),
            (
                "Sensación real".into(),
                self.units.deg(cur.apparent_temperature),
                note.into(),
                Dial::Feels(cur.apparent_temperature),
                "feels",
                Some(cur.apparent_temperature),
            ),
            (
                wind_name(cur.wind_direction).into(),
                self.units.wind(cur.wind_speed),
                format!("Rachas {}", self.units.wind(cur.wind_gusts)),
                Dial::Wind(cur.wind_direction),
                "wind",
                Some(cur.wind_speed),
            ),
            (
                sun_title.into(),
                sun_time.into(),
                format!("{} – {}", &d.sunrise[0][11..], &d.sunset[0][11..]),
                Dial::Sun(daytime.then(|| (now - rise) / (set - rise))),
                "sun",
                None,
            ),
            (
                "Presión".into(),
                self.units.pressure_value(cur.pressure),
                trend.map_or(self.units.pressure_label().into(), |t| {
                    format!("{t} · {}", self.units.pressure_label())
                }),
                Dial::Pressure(cur.pressure),
                "pressure",
                Some(cur.pressure),
            ),
        ];
        let tile = |(title, value, caption, dial, topic, reading): Tile| -> Element<'a, Msg> {
            card(
                p,
                None,
                None,
                column![
                    row![
                        text(title).size(13).color(p.muted).width(Fill),
                        info_button(p, topic, reading)
                    ]
                    .align_y(Alignment::Center)
                    .height(20),
                    canvas(art::Gauge { dial, palette: p })
                        .width(Fill)
                        .height(72),
                    text(value).size(24).font(MEDIUM),
                    text(caption).size(12).color(p.muted),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
        };
        let mut tiles = tiles.into_iter();
        column((0..2).map(|_| row(tiles.by_ref().take(3).map(tile)).spacing(14).into()))
            .spacing(14)
            .into()
    }

    // 24 columns of 64 px: hour + icon, the temperature line, then rain chance + wind.
    fn hourly_strip<'a>(&'a self, p: Palette, f: &'a Forecast, start: usize) -> Element<'a, Msg> {
        let h = &f.hourly;
        let idx: Vec<usize> = (start..(start + 24).min(h.time.len())).collect();
        let slot = 64.0;
        let tops = row(idx.iter().map(|&i| {
            let hour = if i == start {
                "Ahora".to_string()
            } else {
                h.time[i][11..].to_string()
            };
            column![
                text(hour).size(13).color(p.muted),
                icon(&sky(h.weather_code[i], h.is_day[i]).icon, 38.0)
            ]
            .align_x(Alignment::Center)
            .spacing(2)
            .width(slot)
            .into()
        }));
        let line = canvas(Lines {
            series: vec![(
                idx.iter()
                    .map(|&i| self.units.tf(h.temperature[i]))
                    .collect(),
                p.max,
            )],
            text: p.fg,
        })
        .width(slot * idx.len() as f32)
        .height(96);
        let bottoms = row(idx.iter().map(|&i| {
            column![
                prob(p, h.precipitation_probability[i]),
                text(format!(
                    "{} {}",
                    wind_dir(h.wind_direction[i]),
                    f0(h.wind_speed[i])
                ))
                .size(11)
                .color(p.muted)
            ]
            .align_x(Alignment::Center)
            .width(slot)
            .into()
        }));
        scrollable(column![tops, line, bottoms].spacing(2).padding(Padding {
            bottom: 12.0,
            ..Padding::ZERO
        }))
        .horizontal()
        .style(quiet_scroll(p))
        .into()
    }

    fn daily_chart<'a>(&'a self, p: Palette, f: &'a Forecast) -> Element<'a, Msg> {
        let d = &f.daily;
        let n = d.time.len();
        let tops = row((0..n).map(|i| {
            column![
                text(day_name(i, &d.time[i])).size(13).font(MEDIUM),
                text(format!("{}/{}", &d.time[i][8..10], &d.time[i][5..7]))
                    .size(11)
                    .color(p.muted),
                icon(&sky(d.weather_code[i], true).icon, 40.0)
            ]
            .align_x(Alignment::Center)
            .width(Fill)
            .into()
        }));
        let line = canvas(Lines {
            series: vec![
                (d.max.iter().map(|&c| self.units.tf(c)).collect(), p.max),
                (d.min.iter().map(|&c| self.units.tf(c)).collect(), p.min),
            ],
            text: p.fg,
        })
        .width(Fill)
        .height(150);
        let bottoms = row((0..n).map(|i| {
            column![
                icon(&sky(d.weather_code[i], false).icon, 32.0),
                prob(p, d.precipitation_probability[i])
            ]
            .align_x(Alignment::Center)
            .width(Fill)
            .into()
        }));
        column![tops, line, bottoms].spacing(2).into()
    }

    fn hours_tab<'a>(&'a self, p: Palette, f: &'a Forecast) -> Element<'a, Msg> {
        let h = &f.hourly;
        let start = start_hour(f);
        column((start..(start + 24).min(h.time.len())).map(|i| {
            let s = sky(h.weather_code[i], h.is_day[i]);
            let summary = row![
                text(if i == start {
                    "Ahora".to_string()
                } else {
                    h.time[i][11..].to_string()
                })
                .size(14)
                .width(56),
                text(self.units.deg(h.temperature[i])).size(18).width(48),
                icon(&s.icon, 36.0),
                text(s.label).size(14).width(Fill),
                prob(p, h.precipitation_probability[i]),
            ];
            let stats = vec![
                (
                    "thermometer".to_string(),
                    "Sensación",
                    self.units.deg(h.apparent_temperature[i]),
                ),
                (
                    "eye".into(),
                    "Visibilidad",
                    format!("{} km", f0(h.visibility[i] / 1000.0)),
                ),
                (
                    "barometer".into(),
                    "Presión",
                    self.units.pressure(h.pressure[i]),
                ),
                (
                    "wind".into(),
                    "Viento",
                    format!(
                        "{} {}",
                        wind_dir(h.wind_direction[i]),
                        self.units.wind(h.wind_speed[i])
                    ),
                ),
                (
                    "windsock".into(),
                    "Ráfagas",
                    self.units.wind(h.wind_gusts[i]),
                ),
                (
                    uv_icon(h.uv_index[i]),
                    "Índice UV",
                    format!("{} {}", f0(h.uv_index[i]), uv_label(h.uv_index[i])),
                ),
                ("humidity".into(), "Humedad", format!("{}%", h.humidity[i])),
                (
                    "thermometer-colder".into(),
                    "Punto de rocío",
                    self.units.deg(h.dew_point[i]),
                ),
                (
                    "raindrop".into(),
                    "Precipitación",
                    format!("{} mm", h.precipitation[i]),
                ),
            ];
            expandable(p, self.open_hours[i], Msg::Hour(i), summary, stats)
        }))
        .spacing(10)
        .into()
    }

    fn days_tab<'a>(&'a self, p: Palette, f: &'a Forecast) -> Element<'a, Msg> {
        let d = &f.daily;
        let chart = card(p, Some("Máximas y mínimas"), None, self.daily_chart(p, f));
        column(std::iter::once(chart).chain((0..d.time.len()).map(|i| {
            let s = sky(d.weather_code[i], true);
            let summary = row![
                column![
                    text(day_name(i, &d.time[i])).size(14),
                    text(format!("{}/{}", &d.time[i][8..10], &d.time[i][5..7]))
                        .size(12)
                        .color(p.muted)
                ]
                .width(56),
                icon(&s.icon, 40.0),
                text(s.label).size(14).width(Fill),
                text(format!(
                    "{}/{}",
                    self.units.deg(d.max[i]),
                    self.units.deg(d.min[i])
                ))
                .font(MEDIUM),
                prob(p, d.precipitation_probability[i]),
            ];
            let stats = vec![
                (
                    "humidity".to_string(),
                    "Humedad",
                    format!("{}%", d.humidity_mean[i]),
                ),
                (
                    "raindrop".into(),
                    "Precipitación",
                    format!("{} mm", d.precipitation_sum[i]),
                ),
                (
                    "wind".into(),
                    "Viento",
                    format!(
                        "{} {}",
                        wind_dir(d.wind_direction[i]),
                        self.units.wind(d.wind_speed_max[i])
                    ),
                ),
                (
                    "windsock".into(),
                    "Ráfagas",
                    self.units.wind(d.wind_gusts_max[i]),
                ),
                (
                    uv_icon(d.uv_index_max[i]),
                    "Índice UV",
                    format!("{} {}", f0(d.uv_index_max[i]), uv_label(d.uv_index_max[i])),
                ),
                (
                    "sunrise".into(),
                    "Amanecer / atardecer",
                    format!("{} / {}", &d.sunrise[i][11..], &d.sunset[i][11..]),
                ),
            ];
            expandable(p, self.open_days[i], Msg::Day(i), summary, stats)
        })))
        .spacing(10)
        .into()
    }

    fn sun_moon_tab<'a>(&'a self, p: Palette, a: &'a Astro) -> Element<'a, Msg> {
        let (phase, phase_icon) = moon_phase(&a.phase);
        let next = [
            ("moon-full", "Próxima luna llena", &a.next_full),
            ("moon-new", "Próxima luna nueva", &a.next_new),
        ];
        column![
            card(
                p,
                Some("Amanecer y atardecer"),
                None,
                column![
                    canvas(SunMoon {
                        astro: a,
                        palette: p
                    })
                    .width(Fill)
                    .height(210),
                    row![
                        sun_time(p, "sunrise", "Amanecer", a.sunrise.as_deref(), false),
                        space::horizontal(),
                        sun_time(p, "sunset", "Atardecer", a.sunset.as_deref(), true)
                    ],
                    row![
                        sun_time(
                            p,
                            "moonrise",
                            "Salida de la luna",
                            a.moonrise.as_deref(),
                            false
                        ),
                        space::horizontal(),
                        sun_time(
                            p,
                            "moonset",
                            "Puesta de la luna",
                            a.moonset.as_deref(),
                            true
                        )
                    ],
                    text(format!(
                        "Altitud actual: sol {}° · luna {}°",
                        f1(a.sun_altitude),
                        f1(a.moon_altitude)
                    ))
                    .size(13)
                    .color(p.muted),
                ]
                .spacing(10),
            ),
            card(
                p,
                Some("Fase de la luna"),
                None,
                column![
                    column![
                        icon(phase_icon, 110.0),
                        text(phase).size(22),
                        text(format!("Iluminación {}%", (a.illumination * 100.0).round()))
                            .size(14)
                            .color(p.muted)
                    ]
                    .align_x(Alignment::Center)
                    .width(Fill),
                    rule::horizontal(1).style(move |_| rule::Style {
                        color: p.faint,
                        ..rule::default(&iced::Theme::Light)
                    }),
                    row(next.map(|(i, label, date)| {
                        column![
                            icon(i, 40.0),
                            text(label).size(14),
                            text(short_date(date)).size(13).color(p.muted)
                        ]
                        .align_x(Alignment::Center)
                        .width(Fill)
                        .into()
                    })),
                ]
                .spacing(14),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn radar(&self, p: Palette) -> Element<'_, Msg> {
        let map = stack![
            BaseMap {
                tiles: &self.tiles,
                view: self.view,
                dark: self.dark(),
            },
            canvas(MapCanvas {
                tiles: &self.tiles,
                view: self.view,
                rasters: self.rasters(false),
                dark: self.dark(),
                me: (self.coords.lat, self.coords.lon),
                cells: self.cells(),
                on: Msg::Map,
            })
            .width(Fill)
            .height(Fill)
        ];

        let owm = |id| self.owm_ok.then_some(Msg::Layer(Layer::Owm(id)));
        let mut chips = row![
            chip(p, "Lluvia", self.rain, Some(Msg::Layer(Layer::Rain))),
            chip(
                p,
                "Nubes (satélite)",
                self.satellite,
                Some(Msg::Layer(Layer::Satellite))
            ),
        ]
        .spacing(8);
        // OpenWeather layers come through the backend; without it (or its key) the chips are disabled.
        for s in &legend::OWM_SCALES {
            chips = chips.push(chip(
                p,
                s.title,
                self.owm_ok && self.owm.contains(&s.id),
                owm(s.id),
            ));
        }
        let controls = column![
            map_button(p, lucide(L_PLUS, 18.0, p.fg), Msg::ZoomBy(1.0)),
            map_button(p, lucide(L_MINUS, 18.0, p.fg), Msg::ZoomBy(-1.0)),
            map_button(p, lucide(L_LOCATE, 18.0, p.fg), Msg::Recenter),
        ]
        .spacing(6);
        let overlay = column![
            row![chips.wrap(), controls].spacing(10),
            space::vertical(),
            self.legend_view(p)
        ]
        .padding(14)
        .height(Fill);

        card(
            p,
            Some("Radar de precipitación"),
            None,
            column![
                container(stack![map, overlay]).height(Fill).clip(true),
                self.timeline(p)
            ]
            .spacing(12)
            .height(Fill),
        )
    }

    fn timeline(&self, p: Palette) -> Element<'_, Msg> {
        let Some(last) = self.frames.len().checked_sub(1) else {
            return text("El radar no está disponible por ahora.")
                .size(13)
                .color(p.muted)
                .into();
        };
        let end = self.end();
        let ahead = self.slot().zip(self.grid.as_ref()).map(|(t, g)| g.times[t]);
        let f = &self.frames[self.frame.min(last)];
        let time = ahead.unwrap_or(f.time);
        // Frame times in the place's local time (the forecast's UTC offset; UTC until it arrives).
        let local = (time + self.f.as_ref().map_or(0, |f| f.utc_offset)).rem_euclid(86_400);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(f.time, |d| d.as_secs() as i64);
        let ago = match ahead {
            Some(t) => {
                text(format!("en {} min (predicción)", ((t - now) / 60).max(0))).color(p.accent)
            }
            None => text(format!("hace {} min", ((now - f.time) / 60).max(0))).color(p.muted),
        }
        .size(13);
        let status: Element<_> = if self.frame == last && !self.playing {
            row![text("EN VIVO").size(12).font(BOLD).color(DANGER), ago]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        } else {
            row![
                ago,
                button(text("Ir a en vivo").size(13))
                    .padding([4, 10])
                    .style(pill(p, false))
                    .on_press(Msg::Live)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };
        let controls = row![
            button(lucide(
                if self.playing { L_PAUSE } else { L_PLAY },
                18.0,
                p.fg
            ))
            .padding(8)
            .style(pill(p, false))
            .on_press(Msg::Play),
            text(format!("{:02}:{:02}", local / 3600, local % 3600 / 60))
                .size(15)
                .font(MEDIUM)
                .width(48),
            status,
            slider(0.0..=end as f32, self.frame.min(end) as f32, |v| {
                Msg::Frame(v as usize)
            })
            .step(1.0_f32)
            .width(Fill),
            button(text("Predicción").size(13))
                .padding([4, 10])
                .style(pill(p, ahead.is_some()))
                .on_press_maybe((end > last).then_some(Msg::Prediction)),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if end == last {
            return controls.into();
        }
        let dry = self.future().iter().all(|&t| {
            self.grid.as_ref().is_some_and(|g| {
                g.mm[t]
                    .iter()
                    .all(|mm| legend::rain_color(mm * 4.0).is_none())
            })
        });
        column![
            controls,
            text(if dry {
                "Sin lluvia prevista en la zona las próximas horas."
            } else {
                "Tras el último radar, lluvia prevista por el modelo Open-Meteo, no por el radar: cuadros de ~15 km cada 15 min."
            })
            .size(12)
            .color(p.muted),
        ]
        .spacing(6)
        .into()
    }

    // Compact scales for the active layers; a click opens the detailed levels (rain and snow).
    fn legend_view(&self, p: Palette) -> Element<'_, Msg> {
        let bar = |title: &'static str,
                   colors: Vec<Color>,
                   from: String,
                   to: String|
         -> Element<'_, Msg> {
            let w = 200.0 / colors.len() as f32;
            column![
                text(title).size(12).font(MEDIUM),
                row(colors.into_iter().map(|c| {
                    container(space())
                        .width(w)
                        .height(8)
                        .style(move |_| container::background(c))
                        .into()
                })),
                row![
                    text(from).size(11).color(p.muted),
                    space::horizontal(),
                    text(to).size(11).color(p.muted)
                ]
                .width(200),
            ]
            .spacing(3)
            .into()
        };
        let mut col = column![].spacing(10);
        if self.rain {
            let colors = legend::RAIN_LEVELS
                .iter()
                .map(|l| legend::argb(l.color))
                .collect();
            col = col.push(bar("Lluvia", colors, "Llovizna".into(), "Extrema".into()));
        }
        for s in legend::OWM_SCALES
            .iter()
            .filter(|s| self.owm_ok && self.owm.contains(&s.id))
        {
            let (first, last) = (s.stops[0].0, s.stops[s.stops.len() - 1].0);
            let colors = s.stops.iter().map(|(_, c)| legend::argb(*c)).collect();
            col = col.push(bar(
                s.title,
                colors,
                format!("{first} {}", s.unit),
                format!("{last} {}", s.unit),
            ));
        }
        if !self.rain && !(self.owm_ok && !self.owm.is_empty()) {
            return space().into();
        }
        if self.legend && self.rain {
            // Rain and snow side by side, so the detail fits over the map.
            let mut detail = row![].spacing(16);
            for (title, levels) in [
                ("Lluvia", &legend::RAIN_LEVELS[..]),
                ("Nieve", &legend::SNOW_LEVELS[..]),
            ] {
                let rows = levels.iter().map(|l| {
                    row![
                        container(space())
                            .width(14)
                            .height(14)
                            .style(move |_| container::Style {
                                background: Some(legend::argb(l.color).into()),
                                border: Border {
                                    radius: 3.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        column![
                            text(l.label).size(12),
                            text(l.detail).size(11).color(p.muted)
                        ],
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
                });
                detail = detail.push(
                    column![text(title).size(12).font(BOLD)]
                        .extend(rows)
                        .spacing(6)
                        .width(190),
                );
            }
            col = col.push(detail);
        }
        let hint = if self.legend {
            "Ocultar detalle"
        } else {
            "Ver detalle"
        };
        let body = column![col, text(hint).size(11).color(p.accent)].spacing(8);
        button(body)
            .padding([10, 12])
            .style(move |_, _| button::Style {
                background: Some(tint(p.gradient[1], 0.94).into()),
                text_color: p.fg,
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(Msg::Legend)
            .into()
    }
}

// ——— Small building blocks ———

fn icon<'a>(name: &str, size: f32) -> Element<'a, Msg> {
    svg(svg::Handle::from_path(format!("{ICONS}{name}.svg")))
        .width(size)
        .height(size)
        .into()
}

// Lucide (ISC) path data, same set as mobile Icons.kt; drawn black and tinted.
const L_SLIDERS: &str = r#"<line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/>"#;
const L_PIN: &str = r#"<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"/><circle cx="12" cy="10" r="3"/>"#;
const L_SUN: &str = r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#;
const L_MOON: &str = r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>"#;
const L_SUN_MOON: &str = r#"<path d="M12 2v2"/><path d="M14.837 16.385a6 6 0 1 1-7.223-7.222c.624-.147.97.66.715 1.248a4 4 0 0 0 5.26 5.259c.589-.255 1.396.09 1.248.715"/><path d="M16 12a4 4 0 0 0-4-4"/><path d="m19 5-1.256 1.256"/><path d="M20 12h2"/>"#;
const L_PLAY: &str = r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#;
const L_PAUSE: &str = r#"<path d="M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/><path d="M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/>"#;
const L_EYE: &str = r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#;
const L_CHEVRON: &str = r#"<path d="m6 9 6 6 6-6"/>"#;
const L_CHEVRON_UP: &str = r#"<path d="m18 15-6-6-6 6"/>"#;
const L_NAV: &str = r#"<path d="M5.43 20.9a1 1 0 0 1-1.36-1.28l7-17a1 1 0 0 1 1.85 0l7 17a1 1 0 0 1-1.35 1.28l-5.28-2.5a3 3 0 0 0-2.58 0z"/>"#;
const L_LOCATE: &str = r#"<path d="M2 12h3"/><path d="M19 12h3"/><path d="M12 2v3"/><path d="M12 19v3"/><circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="3"/>"#;
const L_INFO: &str =
    r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#;
const L_X: &str = r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#;
const L_PLUS: &str = r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#;
const L_MINUS: &str = r#"<path d="M5 12h14"/>"#;

fn lucide<'a>(paths: &str, size: f32, color: Color) -> Element<'a, Msg> {
    let doc = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{paths}</svg>"#
    );
    svg(svg::Handle::from_memory(doc.into_bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

// Rounded translucent panel, the native counterpart of the web's .card.
fn card<'a>(
    p: Palette,
    title: Option<&'a str>,
    accent: Option<Color>,
    content: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let inner: Element<_> = match title {
        Some(t) => column![text(t).size(15).font(BOLD), content.into()]
            .spacing(10)
            .into(),
        None => content.into(),
    };
    container(inner)
        .padding(16)
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(accent.map_or(p.card, |c| tint(c, 0.15)).into()),
            border: Border {
                color: accent.map_or(p.faint, |c| tint(c, 0.5)),
                width: 1.0,
                radius: 20.0.into(),
            },
            ..Default::default()
        })
        .into()
}

// Scrollbars in the foreground color at low alpha instead of the theme's primary blue.
fn quiet_scroll(p: Palette) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut s = scrollable::default(theme, status);
        for rail in [&mut s.vertical_rail, &mut s.horizontal_rail] {
            rail.background = Some(tint(p.fg, 0.05).into());
            rail.scroller.background = tint(p.fg, 0.28).into();
        }
        s
    }
}

fn on_accent(p: Palette) -> Color {
    if p.fg == Color::WHITE {
        rgb(0x0F172A)
    } else {
        Color::WHITE
    }
}

fn pill(p: Palette, active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            p.accent
        } else {
            tint(p.card, p.card.a + if hover { 0.2 } else { 0.0 })
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { on_accent(p) } else { p.fg },
            border: Border {
                color: if active { p.accent } else { p.faint },
                width: 1.0,
                radius: 999.0_f32.into(),
            },
            ..Default::default()
        }
    }
}

// Map layer toggle; without a message it shows as unavailable.
fn chip<'a>(p: Palette, label: &'a str, on: bool, msg: Option<Msg>) -> Element<'a, Msg> {
    let solid = Palette {
        card: tint(p.gradient[1], 0.92),
        fg: if msg.is_some() { p.fg } else { p.muted },
        ..p
    };
    button(text(label).size(13).font(MEDIUM))
        .padding([6, 14])
        .style(pill(solid, on))
        .on_press_maybe(msg)
        .into()
}

// Square button over the map (zoom, recenter).
fn map_button<'a>(p: Palette, glyph: Element<'a, Msg>, msg: Msg) -> Element<'a, Msg> {
    let solid = Palette {
        card: tint(p.gradient[1], 0.92),
        ..p
    };
    button(container(glyph).center(20))
        .padding(7)
        .style(move |t, s| button::Style {
            border: Border {
                color: p.faint,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..pill(solid, false)(t, s)
        })
        .on_press(msg)
        .into()
}

// Small "i" next to a measurement; opens its glossary sheet (web: InfoButton.svelte).
fn info_button<'a>(p: Palette, topic: &'static str, reading: Option<f64>) -> Element<'a, Msg> {
    button(lucide(L_INFO, 15.0, p.muted))
        .padding(4)
        .style(move |_, s| button::Style {
            background: matches!(s, button::Status::Hovered | button::Status::Pressed)
                .then(|| tint(p.fg, 0.1).into()),
            text_color: p.fg,
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(Msg::Info(Some((topic, reading))))
        .into()
}

// What a measurement means, how it's measured and what each range indicates; the current range is marked.
fn info_sheet<'a>(p: Palette, topic: &'static str, reading: Option<f64>) -> Element<'a, Msg> {
    let t = glossary::topic(topic);
    let now = t.band_index(reading);
    let heading = |s: &'a str| text(s).size(13).font(BOLD).color(p.accent);
    let close = button(lucide(L_X, 18.0, p.fg))
        .padding(4)
        .style(move |_, s| button::Style {
            background: matches!(s, button::Status::Hovered | button::Status::Pressed)
                .then(|| tint(p.fg, 0.1).into()),
            text_color: p.fg,
            border: Border {
                radius: 14.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(Msg::Info(None));
    let mut col = column![
        row![text(t.title).size(20).font(BOLD).width(Fill), close].align_y(Alignment::Center),
        text(t.what).size(14),
        column![heading("Cómo se mide"), text(t.how).size(13).color(p.muted)].spacing(4),
    ]
    .spacing(16);
    if !t.bands.is_empty() {
        let rows = t.bands.iter().enumerate().map(|(i, b)| {
            let here = now == Some(i);
            let mut label = row![text(b.label).size(14).font(MEDIUM)]
                .spacing(8)
                .align_y(Alignment::Center);
            if here {
                label = label.push(
                    container(text("Ahora").size(10).font(BOLD).color(rgb(0x0F172A)))
                        .padding([1, 6])
                        .style(|_| container::Style {
                            background: Some(rgb(0xFBBF24).into()),
                            border: Border {
                                radius: 8.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                );
            }
            let mut line = row![].spacing(12);
            if let Some(c) = b.color {
                line = line.push(container(space()).width(12).height(12).style(move |_| {
                    container::Style {
                        background: Some(rgb(c).into()),
                        border: Border {
                            radius: 6.0.into(),
                            color: p.faint,
                            width: 1.0,
                        },
                        ..Default::default()
                    }
                }));
            }
            line = line.push(
                column![
                    row![label.width(Fill), text(b.range).size(12).color(p.muted)]
                        .align_y(Alignment::Center),
                    text(b.detail).size(12).color(p.muted),
                ]
                .spacing(2),
            );
            container(line)
                .padding([8, 12])
                .width(Fill)
                .style(move |_| container::Style {
                    background: here.then(|| tint(p.fg, 0.06).into()),
                    border: Border {
                        radius: 12.0.into(),
                        color: if here {
                            tint(p.fg, 0.15)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 1.0,
                    },
                    ..Default::default()
                })
                .into()
        });
        col = col.push(column![heading("Qué indica")].extend(rows).spacing(4));
    }
    if let Some(note) = t.note {
        col = col
            .push(rule::horizontal(1))
            .push(text(note).size(12).color(p.muted));
    }
    container(scrollable(container(col).padding(22)).style(quiet_scroll(p)))
        .width(460)
        .max_height(640)
        .style(move |_| container::Style {
            background: Some(p.gradient[1].into()),
            text_color: Some(p.fg),
            border: Border {
                radius: 18.0.into(),
                color: p.faint,
                width: 1.0,
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                offset: iced::Vector::new(0.0, 12.0),
                blur_radius: 32.0,
            },
            ..Default::default()
        })
        .into()
}

fn prob<'a>(p: Palette, prob: i32) -> Element<'a, Msg> {
    let color = if prob > 0 { p.accent } else { tint(p.fg, 0.4) };
    row![
        icon("raindrop", 20.0),
        text(format!("{prob}%")).size(13).color(color)
    ]
    .align_y(Alignment::Center)
    .into()
}

fn condition<'a>(
    p: Palette,
    icon_name: &str,
    label: &'a str,
    value: String,
    topic: &'static str,
    reading: f64,
) -> Element<'a, Msg> {
    let glyph = if icon_name == "eye" {
        lucide(L_EYE, 22.0, rgb(0x0EA5E9))
    } else {
        icon(icon_name, 36.0)
    };
    row![
        container(glyph)
            .center(44)
            .style(move |_| container::Style {
                background: Some(tint(p.fg, 0.05).into()),
                border: Border {
                    radius: 22.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        column![
            text(label).size(12).color(p.muted),
            text(value).font(MEDIUM)
        ],
        info_button(p, topic, Some(reading)),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

fn sun_time<'a>(
    p: Palette,
    icon_name: &str,
    label: &'a str,
    time: Option<&str>,
    end: bool,
) -> Element<'a, Msg> {
    let align = if end {
        Alignment::End
    } else {
        Alignment::Start
    };
    let texts = column![
        text(label).size(13).color(p.muted),
        text(time.unwrap_or("—").to_string()).size(22)
    ]
    .align_x(align);
    let glyph = icon(icon_name, 44.0);
    let r = if end {
        row![texts, glyph]
    } else {
        row![glyph, texts]
    };
    r.spacing(6).align_y(Alignment::Center).into()
}

// Card with a clickable summary line and, when open, a 3-column grid of stats (Por horas / Por días).
fn expandable<'a>(
    p: Palette,
    open: bool,
    msg: Msg,
    summary: iced::widget::Row<'a, Msg>,
    stats: Vec<(String, &'a str, String)>,
) -> Element<'a, Msg> {
    let header = button(
        summary
            .push(lucide(
                if open { L_CHEVRON_UP } else { L_CHEVRON },
                18.0,
                p.muted,
            ))
            .spacing(12)
            .align_y(Alignment::Center),
    )
    .padding(0)
    .width(Fill)
    .style(move |_, _| button::Style {
        text_color: p.fg,
        ..Default::default()
    })
    .on_press(msg);
    let mut col = column![header];
    if open {
        let grid = column(stats.chunks(3).map(|chunk| {
            let mut r = row(chunk.iter().map(|(i, label, value)| {
                let glyph = if i == "eye" {
                    lucide(L_EYE, 28.0, rgb(0x0EA5E9))
                } else {
                    icon(i, 40.0)
                };
                container(
                    column![
                        glyph,
                        text(*label).size(12).color(p.muted),
                        text(value.clone()).size(14).font(MEDIUM)
                    ]
                    .align_x(Alignment::Center)
                    .spacing(4),
                )
                .padding([12, 4])
                .center_x(Fill)
                .style(move |_| container::Style {
                    background: Some(tint(p.fg, 0.05).into()),
                    border: Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            }))
            .spacing(6);
            for _ in chunk.len()..3 {
                r = r.push(space().width(Fill));
            }
            r.into()
        }))
        .spacing(6);
        col = col.push(grid);
    }
    card(p, None, None, col.spacing(14))
}

// ——— Formatting ———

fn f0(v: f64) -> String {
    format!("{}", v.round() as i64)
}
fn f1(v: f64) -> String {
    format!("{v:.1}")
}
// "2026-12-16T14:00" → minutes since midnight.
fn minutes(iso: &str) -> u32 {
    iso[11..13].parse::<u32>().unwrap_or(0) * 60 + iso[14..16].parse::<u32>().unwrap_or(0)
}
// Index of the current hour in the hourly block (0 if the backend's hours start later).
fn start_hour(f: &Forecast) -> usize {
    let now = &f.current.time[..13];
    f.hourly
        .time
        .iter()
        .position(|t| &t[..13] == now)
        .unwrap_or(0)
}
// "2026-12-16T18:00" → "ahora" / "hoy 18:00" / "mañana 18:00", relative to the forecast's current time.
fn when_label(at: &str, now: &str) -> String {
    if at[..13] == now[..13] {
        "ahora".into()
    } else if at[..10] == now[..10] {
        format!("hoy {}", &at[11..])
    } else {
        format!("mañana {}", &at[11..])
    }
}
fn day_name(i: usize, iso: &str) -> String {
    if i == 0 {
        return "Hoy".into();
    }
    let d = weekday_short(iso);
    d[..1].to_uppercase() + &d[1..]
}
// "2026-12-23" → "23 dic".
fn short_date(iso: &str) -> String {
    const M: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let month: usize = iso[5..7].parse().unwrap_or(1);
    format!("{} {}", iso[8..10].trim_start_matches('0'), M[month - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(when_label("2026-12-16T14:00", "2026-12-16T14:00"), "ahora");
        assert_eq!(
            when_label("2026-12-16T18:00", "2026-12-16T14:00"),
            "hoy 18:00"
        );
        assert_eq!(
            when_label("2026-12-17T03:00", "2026-12-16T14:00"),
            "mañana 03:00"
        );
        assert_eq!(short_date("2027-01-07"), "7 ene");
        assert_eq!(day_name(1, "2026-12-17"), "Jue");
        assert_eq!(minutes("2026-12-16T14:35"), 875);
    }

    #[test]
    fn mock_shows_the_evening_storm() {
        let f = model::mock_forecast();
        let alerts = extreme_alerts(&f.hourly, start_hour(&f), 24);
        let kinds: Vec<&str> = alerts.iter().map(|a| a.kind).collect();
        assert_eq!(kinds, ["storm", "rain"]);
        assert!(nowcast(&f.minutely.time, &f.minutely.precipitation, &f.current.time).is_some());
    }
}
