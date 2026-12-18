//! Notification-area icon (Windows): keeps the app reachable while its window is closed, and toggles the
//! widgets. Tray clicks, menu picks and toast clicks all arrive in `events()` as `Shell` messages.

use crate::widgets::Kind;
use iced::Subscription;
use iced::futures::{SinkExt, StreamExt, channel::mpsc};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy)]
pub enum Shell {
    Open,
    Toggle(Kind),
    Quit,
}

static TX: Mutex<Option<mpsc::UnboundedSender<Shell>>> = Mutex::new(None);

/// Sends a shell event to the app (from tray/menu/toast callbacks, which run outside Iced).
pub fn emit(e: Shell) {
    if let Some(tx) = TX.lock().unwrap().as_ref() {
        let _ = tx.unbounded_send(e);
    }
}

pub fn events() -> Subscription<Shell> {
    Subscription::run(|| {
        iced::stream::channel(8, async |mut out: mpsc::Sender<Shell>| {
            let (tx, mut rx) = mpsc::unbounded();
            *TX.lock().unwrap() = Some(tx);
            while let Some(e) = rx.next().await {
                let _ = out.send(e).await;
            }
        })
    })
}

#[cfg(windows)]
mod imp {
    use super::{Shell, emit};
    use crate::widgets::Kind;
    use std::cell::RefCell;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    // The tray icon and its check items live on the UI thread (they are not Send).
    thread_local! {
        static TRAY: RefCell<Option<(TrayIcon, Vec<(Kind, CheckMenuItem)>)>> = const { RefCell::new(None) };
    }

    pub fn create(open: &[Kind]) {
        let menu = Menu::new();
        let show = MenuItem::with_id("open", "Abrir Weather Viwer", true, None);
        let checks: Vec<_> = Kind::ALL
            .iter()
            .map(|k| {
                let item =
                    CheckMenuItem::with_id(k.id(), k.title(), true, open.contains(k), None);
                (*k, item)
            })
            .collect();
        let quit = MenuItem::with_id("quit", "Salir", true, None);
        let _ = menu.append(&show);
        let _ = menu.append(&PredefinedMenuItem::separator());
        for (_, c) in &checks {
            let _ = menu.append(c);
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);

        MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| {
            let id = e.id().0.as_str();
            match id {
                "open" => emit(Shell::Open),
                "quit" => emit(Shell::Quit),
                _ => {
                    if let Some(k) = Kind::ALL.iter().find(|k| k.id() == id) {
                        emit(Shell::Toggle(*k));
                    }
                }
            }
        })));
        TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                emit(Shell::Open);
            }
        }));

        // 32×32 RGBA made from assets/icon.png (no PNG decoder needed at runtime).
        let icon = Icon::from_rgba(include_bytes!("../assets/tray-32.rgba").to_vec(), 32, 32).ok();
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Weather Viwer");
        if let Some(icon) = icon {
            builder = builder.with_icon(icon);
        }
        match builder.build() {
            Ok(tray) => TRAY.with(|t| *t.borrow_mut() = Some((tray, checks))),
            Err(e) => eprintln!("tray: {e}"),
        }
    }

    pub fn set_checked(kind: Kind, on: bool) {
        TRAY.with(|t| {
            if let Some((_, checks)) = t.borrow().as_ref() {
                for (k, c) in checks {
                    if *k == kind {
                        c.set_checked(on);
                    }
                }
            }
        });
    }

    pub fn set_tooltip(text: &str) {
        TRAY.with(|t| {
            if let Some((tray, _)) = t.borrow().as_ref() {
                let _ = tray.set_tooltip(Some(text));
            }
        });
    }
}

// shortcut: no tray outside Windows (needs GTK/AppIndicator on Linux); closing the window there quits the app.
#[cfg(not(windows))]
mod imp {
    use crate::widgets::Kind;
    pub fn create(_: &[Kind]) {}
    pub fn set_checked(_: Kind, _: bool) {}
    pub fn set_tooltip(_: &str) {}
}

pub use imp::{create, set_checked, set_tooltip};

/// Whether closing the main window keeps the app running (only where there is a tray to come back from).
pub const AVAILABLE: bool = cfg!(windows);
