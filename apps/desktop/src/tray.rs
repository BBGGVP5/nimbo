//! Native tray icon. Lives on the main thread inside `NimboApp`; the core only
//! asks for a refresh through `Platform::refresh_tray`.

use std::collections::HashSet;

use crate::i18n::Lang;
use crate::model::ServerRow;
use crate::screens::profiles::latency_label_for;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Toggle,
    ConnectServer(String),
    PingAll,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayQuickServer {
    pub id: String,
    pub label: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySnapshot {
    pub lang: Lang,
    pub connected: bool,
    pub active_label: Option<String>,
    pub quick_servers: Vec<TrayQuickServer>,
}

/// Подбирает до `limit` серверов для быстрого переключения из трея:
/// активный -> избранные -> недавние -> лучшие по пингу -> остальные.
pub fn select_tray_quick_servers(
    servers: &[ServerRow],
    favorites: &HashSet<String>,
    recent: &[String],
    latency_proto: &str,
    display_fmt: &str,
    limit: usize,
) -> Vec<TrayQuickServer> {
    if limit == 0 || servers.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(u8, usize, u64, &ServerRow)> = servers
        .iter()
        .map(|s| {
            let tier = if s.active {
                0u8
            } else if favorites.contains(&s.id) {
                1u8
            } else if recent.iter().any(|r| r == &s.id) {
                2u8
            } else if s.ping_ms.is_some() {
                3u8
            } else {
                4u8
            };
            let recency = recent
                .iter()
                .position(|r| r == &s.id)
                .unwrap_or(usize::MAX);
            let ping = s.ping_ms.unwrap_or(u64::MAX);
            (tier, recency, ping, s)
        })
        .collect();
    ranked.sort_by_key(|(tier, recency, ping, _)| (*tier, *recency, *ping));
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(limit.min(ranked.len()));
    for (_, _, _, srv) in ranked {
        if !seen.insert(srv.id.clone()) {
            continue;
        }
        let ping_text = latency_label_for(srv.ping_ms, latency_proto, display_fmt);
        let mark = if srv.active { "✓ " } else { "" };
        let label = if srv.ping_ms.is_some() {
            format!("{mark}{} · {ping_text}", srv.name)
        } else {
            format!("{mark}{}", srv.name)
        };
        out.push(TrayQuickServer {
            id: srv.id.clone(),
            label,
            active: srv.active,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(windows)]
mod imp {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use crate::platform::decode_png;
    use crate::theme::Theme;
    use crate::tray::{TrayEvent, TraySnapshot};

    const PREFIX_SERVER: &str = "srv:";

    pub struct Tray {
        icon: TrayIcon,
        snapshot: TraySnapshot,
    }

    impl Tray {
        pub fn new(theme: &Theme, snapshot: TraySnapshot) -> Option<Self> {
            let menu = build_menu(&snapshot);
            let icon = build_icon(theme)?;
            let tooltip = tooltip_text(&snapshot);
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_icon(icon)
                .with_tooltip(tooltip)
                .with_menu_on_left_click(false)
                .build()
                .ok()?;
            Some(Self {
                icon: tray,
                snapshot,
            })
        }

        pub fn update(&mut self, next: TraySnapshot) {
            if self.snapshot == next {
                return;
            }
            let _ = self.icon.set_tooltip(Some(tooltip_text(&next)));
            self.snapshot = next;
            self.icon.set_menu(Some(Box::new(build_menu(&self.snapshot))));
        }
    }

    fn tooltip_text(snapshot: &TraySnapshot) -> String {
        if snapshot.connected {
            if let Some(label) = &snapshot.active_label {
                return format!("Nimbo · {label}");
            }
            return snapshot
                .lang
                .tr("Nimbo · Подключено", "Nimbo · Connected")
                .to_owned();
        }
        "Nimbo".to_owned()
    }

    fn build_menu(snapshot: &TraySnapshot) -> Menu {
        let lang = snapshot.lang;
        let menu = Menu::new();
        let status_label = if snapshot.connected {
            match &snapshot.active_label {
                Some(name) => format!("● {}", name),
                None => lang.tr("● Подключено", "● Connected").to_owned(),
            }
        } else {
            lang.tr("○ Отключено", "○ Disconnected").to_owned()
        };
        let status = MenuItem::with_id("status", status_label, false, None);
        let toggle = MenuItem::with_id(
            "toggle",
            if snapshot.connected {
                lang.tr("Отключиться", "Disconnect")
            } else {
                lang.tr("Подключиться", "Connect")
            },
            true,
            None,
        );
        let _ = menu.append(&status);
        let _ = menu.append(&toggle);

        if !snapshot.quick_servers.is_empty() {
            let submenu = Submenu::new(
                lang.tr("Быстрое подключение", "Quick Connect"),
                true,
            );
            for srv in &snapshot.quick_servers {
                let item = MenuItem::with_id(
                    format!("{PREFIX_SERVER}{}", srv.id),
                    &srv.label,
                    true,
                    None,
                );
                let _ = submenu.append(&item);
            }
            let _ = menu.append(&submenu);
        }

        let ping_all = MenuItem::with_id(
            "ping_all",
            lang.tr("Проверить пинг", "Check ping"),
            true,
            None,
        );
        let _ = menu.append(&ping_all);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let show = MenuItem::with_id("show", lang.tr("Открыть Nimbo", "Open Nimbo"), true, None);
        let quit = MenuItem::with_id("quit", lang.tr("Выход", "Quit"), true, None);
        let _ = menu.append(&show);
        let _ = menu.append(&quit);
        menu
    }

    fn build_icon(_theme: &Theme) -> Option<Icon> {
        static PNG: &[u8] = include_bytes!("../../ui/src-tauri/icons/32x32.png");
        let data = decode_png(PNG)?;
        Icon::from_rgba(data.rgba, data.width, data.height).ok()
    }

    pub fn poll_events() -> Vec<TrayEvent> {
        let mut out = Vec::new();
        while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            let raw = event.id.as_ref();
            if let Some(id) = raw.strip_prefix(PREFIX_SERVER) {
                out.push(TrayEvent::ConnectServer(id.to_owned()));
                continue;
            }
            match raw {
                "show" => out.push(TrayEvent::Show),
                "toggle" => out.push(TrayEvent::Toggle),
                "ping_all" => out.push(TrayEvent::PingAll),
                "quit" => out.push(TrayEvent::Quit),
                _ => {}
            }
        }
        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if let tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = event
            {
                out.push(TrayEvent::Show);
            }
        }
        out
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::theme::Theme;
    use crate::tray::{TrayEvent, TraySnapshot};

    pub struct Tray;

    impl Tray {
        pub fn new(_theme: &Theme, _snapshot: TraySnapshot) -> Option<Self> {
            None
        }

        pub fn update(&mut self, _next: TraySnapshot) {}
    }

    pub fn poll_events() -> Vec<TrayEvent> {
        Vec::new()
    }
}

pub use imp::{poll_events, Tray};
