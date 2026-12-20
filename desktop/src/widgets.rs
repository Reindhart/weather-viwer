//! Desktop widgets: borderless windows with the current weather on the taskbar, a weather card, the moon
//! phase and the radar. Each one moves by dragging, resizes from its corner and has its own background
//! (normal, transparent or acrylic), theme and opacity, remembered in widgets.json.

use crate::location::config_file;
use crate::map::{BaseMap, MapCanvas};
use crate::theme::{Palette, palette, tint};
use crate::units::Units;
use crate::weather::{moon_phase, sky};
use crate::{
    App, BOLD, L_MINUS, L_PAUSE, L_PLAY, L_PLUS, MEDIUM, Mode, Msg, icon, lucide, pill, short_date,
    start_hour,
};
use iced::widget::{
    button, canvas, column, container, mouse_area, responsive, row, slider, space, stack, text,
    toggler,
};
use iced::window::{self, Position};
use iced::{Alignment, Border, Color, Element, Fill, Point, Size};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Taskbar,
    Weather,
    Moon,
    Radar,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Taskbar, Kind::Weather, Kind::Moon, Kind::Radar];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Taskbar => "w:taskbar",
            Kind::Weather => "w:weather",
            Kind::Moon => "w:moon",
            Kind::Radar => "w:radar",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Taskbar => "Clima en la barra de tareas",
            Kind::Weather => "Widget del clima",
            Kind::Moon => "Widget de la luna",
            Kind::Radar => "Widget del radar",
        }
    }

    fn default_size(self) -> Size {
        match self {
            Kind::Taskbar => Size::new(176.0, 40.0),
            Kind::Weather => Size::new(320.0, 210.0),
            Kind::Moon => Size::new(240.0, 270.0),
            Kind::Radar => Size::new(440.0, 380.0),
        }
    }

    fn min_size(self) -> Size {
        match self {
            Kind::Taskbar => Size::new(110.0, 28.0),
            Kind::Weather => Size::new(200.0, 140.0),
            Kind::Moon => Size::new(150.0, 170.0),
            Kind::Radar => Size::new(260.0, 220.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Bg {
    Normal,
    Transparent,
    Acrylic,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cfg {
    pub open: bool,
    pub pos: Option<(f32, f32)>,
    pub size: Option<(f32, f32)>,
    pub opacity: f32,
    pub bg: Bg,
    pub theme: Mode,
    pub on_top: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            open: false,
            pos: None,
            size: None,
            opacity: 1.0,
            bg: Bg::Acrylic,
            theme: Mode::Auto,
            on_top: true,
        }
    }
}

fn default_cfg(kind: Kind) -> Cfg {
    match kind {
        // A box on the taskbar, in the taskbar's own light/dark.
        Kind::Taskbar => Cfg {
            theme: if win::system_light() {
                Mode::Light
            } else {
                Mode::Dark
            },
            ..Cfg::default()
        },
        _ => Cfg::default(),
    }
}

pub fn load() -> HashMap<Kind, Cfg> {
    let saved: HashMap<Kind, Cfg> = config_file("widgets.json")
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    Kind::ALL
        .iter()
        .map(|k| (*k, saved.get(k).copied().unwrap_or_else(|| default_cfg(*k))))
        .collect()
}

pub fn save(cfg: &HashMap<Kind, Cfg>) {
    let Some(path) = config_file("widgets.json") else {
        return;
    };
    let result = std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&path, serde_json::to_vec_pretty(cfg).unwrap()));
    if let Err(e) = result {
        eprintln!("widgets file: {e}");
    }
}

pub fn settings(kind: Kind, cfg: &Cfg) -> window::Settings {
    let mut size = cfg
        .size
        .map_or(kind.default_size(), |(w, h)| Size::new(w, h));
    let position = match (cfg.pos, kind) {
        (Some((x, y)), _) => Position::Specific(Point::new(x, y)),
        // First time: on a horizontal taskbar just left of the notification area (the left end is where
        // Windows 11 puts its own weather), each card in its own spot along the right edge of the screen.
        (None, Kind::Taskbar) => match win::taskbar() {
            Some((x, y, w, h, tray_left)) if w > h => {
                size.height = (h - 8.0).max(28.0);
                let right = tray_left.unwrap_or(x + w - 260.0);
                Position::Specific(Point::new(right - size.width - 12.0, y + 4.0))
            }
            _ => Position::Centered,
        },
        (None, Kind::Weather) => {
            Position::SpecificWith(|w, m| Point::new(m.width - w.width - 24.0, 24.0))
        }
        (None, Kind::Moon) => {
            Position::SpecificWith(|w, m| Point::new(m.width - w.width - 24.0, 24.0 + 210.0 + 16.0))
        }
        (None, Kind::Radar) => {
            Position::SpecificWith(|w, m| Point::new(m.width - w.width - 24.0 - 320.0 - 16.0, 24.0))
        }
    };
    window::Settings {
        size,
        position,
        min_size: Some(kind.min_size()),
        decorations: false,
        transparent: true,
        resizable: true,
        level: if cfg.on_top || kind == Kind::Taskbar {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        },
        #[cfg(windows)]
        platform_specific: window::settings::PlatformSpecific {
            skip_taskbar: true,
            corner_preference: window::settings::platform::CornerPreference::Round,
            ..Default::default()
        },
        exit_on_close_request: false,
        ..Default::default()
    }
}

/// Native look the window needs once it exists: backdrop (acrylic), whole-window opacity, no system menu.
pub fn started(hwnd: u64, kind: Kind, cfg: &Cfg, dark: bool) {
    restyle(hwnd, cfg, dark);
    if kind == Kind::Taskbar {
        win::keep_on_top(hwnd);
    }
}

pub fn restyle(hwnd: u64, cfg: &Cfg, dark: bool) {
    win::apply(hwnd, cfg.bg, dark, cfg.opacity);
}

#[cfg(windows)]
mod win {
    use super::Bg;
    use windows::Win32::Foundation::{COLORREF, HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::Win32::UI::Controls::MARGINS;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::Shell::{
        ABM_GETTASKBARPOS, APPBARDATA, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN, SHAppBarMessage, SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowRect,
        HWND_TOPMOST, IsWindow, LWA_ALPHA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
        WS_EX_LAYERED, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    };
    use windows::core::w;

    // Iced's raw window id is winit's, which on Windows is the HWND.
    fn hwnd(h: u64) -> HWND {
        HWND(h as usize as *mut _)
    }

    pub fn apply(h: u64, bg: Bg, dark: bool, opacity: f32) {
        let hwnd = hwnd(h);
        let layered = opacity < 0.995;
        // SAFETY: plain Win32/DWM calls on a window this process owns; failures leave the default look.
        unsafe {
            // Without the system menu DWM doesn't paint caption buttons over an extended (acrylic) frame.
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                style & !((WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0) as isize),
            );
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let ex = if layered {
                ex | WS_EX_LAYERED.0 as isize
            } else {
                ex & !(WS_EX_LAYERED.0 as isize)
            };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
            if layered {
                let alpha = (opacity.clamp(0.2, 1.0) * 255.0) as u8;
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            }
            let dark = i32::from(dark);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const i32 as _,
                4,
            );
            let backdrop = if bg == Bg::Acrylic {
                DWMSBT_TRANSIENTWINDOW
            } else {
                DWMSBT_NONE
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop as *const _ as _,
                4,
            );
            // Windows 11 outlines every window; in transparent mode only text and icons should show.
            let border: u32 = if bg == Bg::Transparent {
                0xFFFF_FFFE
            } else {
                0xFFFF_FFFF
            }; // COLOR_NONE / DEFAULT
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const u32 as _, 4);
            let m = if bg == Bg::Acrylic { -1 } else { 0 };
            let _ = DwmExtendFrameIntoClientArea(
                hwnd,
                &MARGINS {
                    cxLeftWidth: m,
                    cxRightWidth: m,
                    cyTopHeight: m,
                    cyBottomHeight: m,
                },
            );
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    /// The taskbar's rectangle in logical pixels (x, y, width, height) and the left edge of its
    /// notification area, when Windows exposes it.
    pub fn taskbar() -> Option<(f32, f32, f32, f32, Option<f32>)> {
        let mut d = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        // SAFETY: `d` is a properly sized APPBARDATA.
        if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut d) } == 0 {
            return None;
        }
        let s = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let r = d.rc;
        // SAFETY: window lookups by class name; a missing window just yields None.
        let tray_left = unsafe {
            FindWindowW(w!("Shell_TrayWnd"), None)
                .and_then(|bar| FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), None))
                .ok()
                .and_then(|n| {
                    let mut rc = RECT::default();
                    GetWindowRect(n, &mut rc).ok().map(|_| rc.left as f32 / s)
                })
        };
        Some((
            r.left as f32 / s,
            r.top as f32 / s,
            (r.right - r.left) as f32 / s,
            (r.bottom - r.top) as f32 / s,
            tray_left,
        ))
    }

    /// Clicking the taskbar raises it over every topmost window; put the taskbar widget back on top
    /// every 1.5 s, except while a full-screen app or presentation runs.
    pub fn keep_on_top(h: u64) {
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let hwnd = hwnd(h);
                // SAFETY: IsWindow guards against a closed widget; the other calls only read state or reorder.
                unsafe {
                    if !IsWindow(Some(hwnd)).as_bool() {
                        break;
                    }
                    if SHQueryUserNotificationState().is_ok_and(|s| {
                        [
                            QUNS_BUSY,
                            QUNS_RUNNING_D3D_FULL_SCREEN,
                            QUNS_PRESENTATION_MODE,
                        ]
                        .contains(&s)
                    }) {
                        continue;
                    }
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        });
    }

    pub fn system_light() -> bool {
        let mut value = 0u32;
        let mut len = 4u32;
        // SAFETY: a DWORD read into a 4-byte buffer.
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut value as *mut u32 as _),
                Some(&mut len),
            )
            .is_ok()
                && value == 1
        }
    }
}

// shortcut: outside Windows widgets are plain borderless windows (no acrylic, no window-wide opacity,
// no taskbar slot); add per-platform code if Linux/macOS widgets are wanted.
#[cfg(not(windows))]
mod win {
    use super::Bg;
    pub fn apply(_: u64, _: Bg, _: bool, _: f32) {}
    pub fn taskbar() -> Option<(f32, f32, f32, f32, Option<f32>)> {
        None
    }
    pub fn keep_on_top(_: u64) {}
    pub fn system_light() -> bool {
        false
    }
}

const L_RESIZE: &str = r#"<path d="M19 13v6h-6"/><path d="M5 11V5h6"/><path d="m5 5 14 14"/>"#;

impl App {
    pub fn widget_palette(&self, kind: Kind) -> (Palette, bool) {
        let dark = self.dark_for(self.widgets[&kind].theme);
        (palette(dark), dark)
    }

    pub fn widget_view(&self, kind: Kind) -> Element<'_, Msg> {
        let cfg = self.widgets[&kind];
        let (p, _) = self.widget_palette(kind);
        let content: Element<_> = match (kind, &self.f) {
            (Kind::Radar, _) => self.radar_widget(p),
            (Kind::Moon, _) => self.moon_widget(p),
            (_, None) => container(text("Cargando…").size(13).color(p.muted))
                .center(Fill)
                .into(),
            (Kind::Taskbar, Some(_)) => self.taskbar_widget(p),
            (Kind::Weather, Some(_)) => self.weather_widget(p),
        };
        let pad = if kind == Kind::Taskbar { 0 } else { 14 };
        let body = container(content)
            .padding(pad)
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: match cfg.bg {
                    Bg::Normal => Some(
                        iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                            .add_stop(0.0, p.gradient[0])
                            .add_stop(1.0, p.gradient[2])
                            .into(),
                    ),
                    Bg::Transparent => None,
                    // A light veil over the system acrylic so text keeps its contrast on any wallpaper.
                    Bg::Acrylic => Some(tint(p.gradient[2], 0.35).into()),
                },
                border: Border {
                    color: match cfg.bg {
                        Bg::Transparent => Color::TRANSPARENT,
                        Bg::Acrylic => tint(Color::WHITE, 0.18),
                        Bg::Normal => p.faint,
                    },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                text_color: Some(p.fg),
                ..Default::default()
            });
        // Drag anywhere that isn't a control (the map captures its own drags); double click opens the app,
        // right click its widget settings.
        let body = mouse_area(body)
            .on_press(Msg::WidgetDrag(kind))
            .on_double_click(Msg::Shell(crate::tray::Shell::Open))
            .on_right_press(Msg::WidgetSettings);
        if kind == Kind::Taskbar {
            return body.into();
        }
        let grip = mouse_area(container(lucide(L_RESIZE, 12.0, tint(p.fg, 0.35))).padding(4))
            .on_press(Msg::WidgetResize(kind))
            .interaction(iced::mouse::Interaction::ResizingDiagonallyDown);
        stack![
            body,
            container(grip)
                .align_right(Fill)
                .align_bottom(Fill)
                .padding(2)
        ]
        .into()
    }

    fn taskbar_widget(&self, p: Palette) -> Element<'_, Msg> {
        let f = self.f.as_ref().unwrap();
        let s = sky(f.current.weather_code, f.current.is_day);
        let temp = self.units.t(f.current.temperature);
        let feels = self.units.t(f.current.apparent_temperature);
        responsive(move |size| {
            let h = size.height;
            row![
                icon(&s.icon, h * 0.9),
                column![
                    text(format!("{temp}° {}", s.label))
                        .size((h * 0.36).clamp(11.0, 20.0))
                        .font(MEDIUM)
                        .wrapping(text::Wrapping::None),
                    text(format!("Sensación {feels}°"))
                        .size((h * 0.28).clamp(9.0, 15.0))
                        .color(p.muted)
                        .wrapping(text::Wrapping::None),
                ]
            ]
            .spacing(4)
            .padding([0, 6])
            .height(Fill)
            .align_y(Alignment::Center)
            .into()
        })
        .into()
    }

    fn weather_widget(&self, p: Palette) -> Element<'_, Msg> {
        let f = self.f.as_ref().unwrap();
        let place = self.place_name().to_string();
        let u = self.units;
        responsive(move |size| {
            let k = (size.width / 300.0)
                .min(size.height / 190.0)
                .clamp(0.6, 2.4);
            let c = &f.current;
            let s = sky(c.weather_code, c.is_day);
            let d = &f.daily;
            let mut col = column![
                row![
                    text(place.clone())
                        .size(13.0 * k)
                        .font(MEDIUM)
                        .wrapping(text::Wrapping::None),
                    space::horizontal(),
                    text(c.time.get(11..16).unwrap_or("").to_string())
                        .size(12.0 * k)
                        .color(p.muted)
                ],
                row![
                    icon(&s.icon, 84.0 * k),
                    column![
                        text(u.deg(c.temperature)).size(52.0 * k).font(iced::Font {
                            weight: iced::font::Weight::Light,
                            ..iced::Font::DEFAULT
                        }),
                        text(s.label).size(15.0 * k),
                    ]
                ]
                .spacing(10.0 * k)
                .align_y(Alignment::Center),
                row![
                    text(format!("Sensación {}", u.deg(c.apparent_temperature)))
                        .size(13.0 * k)
                        .color(p.muted),
                    space::horizontal(),
                    text(format!(
                        "↑{}°  ↓{}°",
                        d.max.first().map_or("—".into(), |v| u.t(*v)),
                        d.min.first().map_or("—".into(), |v| u.t(*v))
                    ))
                    .size(13.0 * k)
                    .color(p.muted),
                ],
            ]
            .spacing(6.0 * k);
            // Taller windows also get the next hours.
            if size.height / k > 280.0 {
                let h = &f.hourly;
                let start = start_hour(f);
                col = col.push(row((start + 1..(start + 6).min(h.time.len())).map(|i| {
                    column![
                        text(h.time[i].get(11..16).unwrap_or("").to_string())
                            .size(12.0 * k)
                            .color(p.muted),
                        icon(&sky(h.weather_code[i], h.is_day[i]).icon, 36.0 * k),
                        text(u.deg(h.temperature[i])).size(14.0 * k),
                    ]
                    .align_x(Alignment::Center)
                    .width(Fill)
                    .into()
                })));
            }
            col.into()
        })
        .into()
    }

    fn moon_widget(&self, p: Palette) -> Element<'_, Msg> {
        let Some(a) = &self.astro else {
            return container(text("Cargando…").size(13).color(p.muted))
                .center(Fill)
                .into();
        };
        responsive(move |size| {
            let k = (size.width / 220.0)
                .min(size.height / 240.0)
                .clamp(0.6, 2.4);
            let (phase, phase_icon) = moon_phase(&a.phase);
            let mut col = column![
                icon(phase_icon, 110.0 * k),
                text(phase).size(18.0 * k).font(BOLD),
                text(format!("Iluminación {}%", (a.illumination * 100.0).round()))
                    .size(13.0 * k)
                    .color(p.muted),
            ]
            .spacing(4.0 * k)
            .align_x(Alignment::Center)
            .width(Fill);
            let times = |label: &'static str, t: &Option<String>| {
                column![
                    text(label).size(11.0 * k).color(p.muted),
                    text(t.clone().unwrap_or("—".into())).size(14.0 * k)
                ]
                .align_x(Alignment::Center)
                .width(Fill)
            };
            if size.height / k > 230.0 {
                col = col.push(row![
                    times("Salida", &a.moonrise),
                    times("Puesta", &a.moonset)
                ]);
            }
            if size.height / k > 300.0 {
                col = col.push(row![
                    times("Llena", &Some(short_date(&a.next_full))),
                    times("Nueva", &Some(short_date(&a.next_new)))
                ]);
            }
            container(col).center(Fill).into()
        })
        .into()
    }

    fn radar_widget(&self, p: Palette) -> Element<'_, Msg> {
        let dark = p.fg == Color::WHITE;
        let map = stack![
            BaseMap {
                tiles: &self.tiles,
                view: self.wview,
                dark,
            },
            canvas(MapCanvas {
                tiles: &self.tiles,
                view: self.wview,
                rasters: self.rasters(false),
                dark,
                me: (self.coords.lat, self.coords.lon),
                cells: vec![],
                on: Msg::WidgetMap,
            })
            .width(Fill)
            .height(Fill)
        ];
        let solid = Palette {
            card: tint(p.gradient[1], 0.9),
            ..p
        };
        let small = |glyph, msg| {
            button(container(lucide(glyph, 14.0, p.fg)).center(16))
                .padding(5)
                .style(pill(solid, false))
                .on_press(msg)
        };
        let time = self.frames.get(self.frame).map_or(String::new(), |f| {
            let local = (f.time + self.f.as_ref().map_or(0, |f| f.utc_offset)).rem_euclid(86_400);
            format!("{:02}:{:02}", local / 3600, local % 3600 / 60)
        });
        let bar = row![
            small(if self.playing { L_PAUSE } else { L_PLAY }, Msg::Play),
            container(text(time).size(12).font(MEDIUM))
                .padding([3, 8])
                .style(move |_| container::Style {
                    background: Some(solid.card.into()),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            space::horizontal(),
            small(L_MINUS, Msg::WidgetZoom(-1.0)),
            small(L_PLUS, Msg::WidgetZoom(1.0)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        // The strip above the map is where the window is dragged from.
        column![
            row![
                text(self.place_name().to_string())
                    .size(13)
                    .font(MEDIUM)
                    .wrapping(text::Wrapping::None),
                space::horizontal(),
                text("Radar").size(12).color(p.muted)
            ],
            container(stack![map, container(bar).align_bottom(Fill).padding(8)])
                .width(Fill)
                .height(Fill)
                .clip(true)
                .style(|_| container::Style {
                    border: Border {
                        radius: 6.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        ]
        .spacing(8)
        .into()
    }

    /// Settings for notifications and widgets, shown in the main window above the tabs.
    pub fn widgets_panel(&self, p: Palette) -> Element<'_, Msg> {
        let n = self.notify;
        let switch = |label: &'static str, on: bool, f: fn(bool) -> Msg| {
            toggler(on)
                .label(label)
                .text_size(14)
                .size(18)
                .spacing(10)
                .on_toggle(f)
        };
        let chips = |items: Vec<(&'static str, bool, Msg)>| {
            row(items.into_iter().map(|(label, on, msg)| {
                button(text(label).size(12).font(MEDIUM))
                    .padding([4, 12])
                    .style(pill(p, on))
                    .on_press(msg)
                    .into()
            }))
            .spacing(6)
        };
        let section = |title: &'static str| text(title).size(15).font(BOLD);
        let u = self.units;
        // One labeled row of unit chips; picking one saves the whole set (mobile: SettingsSheet "Unidades").
        let unit_row = |label: &'static str, items: Vec<(&'static str, bool, Msg)>| {
            column![text(label).size(13).color(p.muted), chips(items)].spacing(4)
        };
        let mut col = column![
            section("Unidades"),
            unit_row(
                "Temperatura",
                crate::units::TEMPS
                    .iter()
                    .map(|&(v, l)| (l, u.temp == v, Msg::Units(Units { temp: v, ..u })))
                    .collect()
            ),
            unit_row(
                "Viento",
                crate::units::WINDS
                    .iter()
                    .map(|&(v, l)| (l, u.wind == v, Msg::Units(Units { wind: v, ..u })))
                    .collect()
            ),
            unit_row(
                "Presión",
                crate::units::PRESSURES
                    .iter()
                    .map(|&(v, l)| (l, u.pressure == v, Msg::Units(Units { pressure: v, ..u })))
                    .collect()
            ),
            text("Los avisos, las leyendas del mapa y los rangos de los botones «i» siguen en °C, km/h y hPa.")
                .size(12)
                .color(p.muted),
            space().height(6),
            section("Notificaciones"),
            switch(
                "Lluvia que empieza o termina en la próxima hora",
                n.start_end,
                |v| { Msg::NotifyStartEnd(v) }
            ),
            switch(
                "Paraguas: lluvia probable en las próximas 12 h",
                n.umbrella,
                Msg::NotifyUmbrella
            ),
            switch("Lluvia cerca de tu ubicación", n.radius, Msg::NotifyRadius),
        ]
        .spacing(10);
        if n.radius {
            col = col.push(chips(
                [10, 25, 50]
                    .map(|km| {
                        (
                            match km {
                                10 => "10 km",
                                25 => "25 km",
                                _ => "50 km",
                            },
                            n.km == km,
                            Msg::NotifyKm(km),
                        )
                    })
                    .to_vec(),
            ));
        }
        col = col
            .push(switch(
                "Clima extremo (pronóstico)",
                n.extreme,
                Msg::NotifyExtreme,
            ))
            .push(switch(
                "Ciclones tropicales cercanos",
                n.storms,
                Msg::NotifyStorms,
            ))
            .push(text("Salud").size(13).font(MEDIUM).color(p.muted));
        for (i, (title, desc)) in crate::weather::HEALTH_LABELS.iter().enumerate() {
            col = col.push(
                column![
                    toggler(n.health[i])
                        .label(*title)
                        .text_size(14)
                        .size(18)
                        .spacing(10)
                        .on_toggle(move |v| Msg::NotifyHealth(i, v)),
                    text(*desc).size(12).color(p.muted),
                ]
                .spacing(2),
            );
        }
        // Test button only in `cargo run` builds (the ones that talk to the local backend).
        if cfg!(debug_assertions) {
            col = col.push(
                button(text("Probar notificación").size(12).font(MEDIUM))
                    .padding([4, 12])
                    .style(pill(p, false))
                    .on_press(Msg::NotifyTest),
            );
        }
        col = col
            .push(
                text(if crate::tray::AVAILABLE {
                    "Al cerrar la ventana la app sigue en la bandeja del sistema y avisa aunque esté cerrada."
                } else {
                    "Los avisos llegan mientras la app está abierta."
                })
                .size(12)
                .color(p.muted),
            )
            .push(space().height(4))
            .push(section("Widgets"));
        for kind in Kind::ALL {
            let c = self.widgets[&kind];
            let mut w = column![
                toggler(c.open)
                    .label(kind.title())
                    .text_size(14)
                    .size(18)
                    .spacing(10)
                    .on_toggle(move |_| Msg::WidgetToggle(kind))
            ]
            .spacing(8);
            if c.open {
                w = w
                    .push(chips(vec![
                        (
                            "Normal",
                            c.bg == Bg::Normal,
                            Msg::WidgetBg(kind, Bg::Normal),
                        ),
                        (
                            "Transparente",
                            c.bg == Bg::Transparent,
                            Msg::WidgetBg(kind, Bg::Transparent),
                        ),
                        (
                            "Acrílico",
                            c.bg == Bg::Acrylic,
                            Msg::WidgetBg(kind, Bg::Acrylic),
                        ),
                    ]))
                    .push(chips(vec![
                        (
                            "Automático",
                            c.theme == Mode::Auto,
                            Msg::WidgetTheme(kind, Mode::Auto),
                        ),
                        (
                            "Claro",
                            c.theme == Mode::Light,
                            Msg::WidgetTheme(kind, Mode::Light),
                        ),
                        (
                            "Oscuro",
                            c.theme == Mode::Dark,
                            Msg::WidgetTheme(kind, Mode::Dark),
                        ),
                    ]))
                    .push(
                        row![
                            text("Opacidad").size(13).color(p.muted).width(72),
                            slider(0.2..=1.0, c.opacity, move |v| Msg::WidgetOpacity(kind, v))
                                .step(0.05_f32),
                            text(format!("{}%", (c.opacity * 100.0).round()))
                                .size(13)
                                .width(40),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                if kind != Kind::Taskbar {
                    w = w.push(
                        toggler(c.on_top)
                            .label("Encima de otras ventanas")
                            .text_size(13)
                            .size(16)
                            .spacing(10)
                            .on_toggle(move |v| Msg::WidgetOnTop(kind, v)),
                    );
                }
            }
            col = col.push(w);
        }
        col.push(
            text("Arrastra un widget para moverlo y usa su esquina inferior derecha para cambiar el tamaño. Doble clic abre la app; clic derecho, estos ajustes.")
                .size(12)
                .color(p.muted),
        )
        .into()
    }
}
