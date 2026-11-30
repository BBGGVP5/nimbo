//! Native tray icon. Lives on the main thread inside `NimboApp`; the core only
//! asks for a refresh through `Platform::refresh_tray`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Toggle,
    Quit,
}

#[cfg(windows)]
mod imp {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use crate::i18n::Lang;
    use crate::platform::decode_png;
    use crate::theme::Theme;
    use crate::tray::TrayEvent;

    pub struct Tray {
        icon: TrayIcon,
        connected: bool,
        lang: Lang,
    }

    impl Tray {
        pub fn new(theme: &Theme, lang: Lang, connected: bool) -> Option<Self> {
            let menu = build_menu(lang, connected);
            let icon = build_icon(theme)?;
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_icon(icon)
                .with_tooltip("Nimbo")
                .with_menu_on_left_click(false)
                .build()
                .ok()?;
            Some(Self {
                icon: tray,
                connected,
                lang,
            })
        }

        pub fn update(&mut self, lang: Lang, connected: bool) {
            if self.connected == connected && self.lang == lang {
                return;
            }
            self.connected = connected;
            self.lang = lang;
            self.icon
                .set_menu(Some(Box::new(build_menu(lang, connected))));
        }
    }

    fn build_menu(lang: Lang, connected: bool) -> Menu {
        let menu = Menu::new();
        let show = MenuItem::with_id("show", lang.tr("Открыть Nimbo", "Open Nimbo"), true, None);
        let toggle = MenuItem::with_id(
            "toggle",
            if connected {
                lang.tr("Отключиться", "Disconnect")
            } else {
                lang.tr("Подключиться", "Connect")
            },
            true,
            None,
        );
        let quit = MenuItem::with_id("quit", lang.tr("Выход", "Quit"), true, None);
        let _ = menu.append(&show);
        let _ = menu.append(&toggle);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);
        menu
    }

    fn build_icon(theme: &Theme) -> Option<Icon> {
        static PNG: &[u8] = include_bytes!("../../ui/src-tauri/icons/32x32.png");
        let data = decode_png(PNG)?;
        let mut rgba = data.rgba;
        // Tint the monochrome tray glyph with the live accent.
        for pixel in rgba.as_chunks_mut::<4>().0.iter_mut() {
            if pixel[3] > 8 {
                let alpha = pixel[3] as f32 / 255.0;
                pixel[0] = (theme.palette.accent.r() as f32 * alpha) as u8;
                pixel[1] = (theme.palette.accent.g() as f32 * alpha) as u8;
                pixel[2] = (theme.palette.accent.b() as f32 * alpha) as u8;
            }
        }
        Icon::from_rgba(rgba, data.width, data.height).ok()
    }

    pub fn poll_events() -> Vec<TrayEvent> {
        let mut out = Vec::new();
        while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            match event.id.as_ref() {
                "show" => out.push(TrayEvent::Show),
                "toggle" => out.push(TrayEvent::Toggle),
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
    use crate::i18n::Lang;
    use crate::theme::Theme;
    use crate::tray::TrayEvent;

    pub struct Tray;

    impl Tray {
        pub fn new(_theme: &Theme, _lang: Lang, _connected: bool) -> Option<Self> {
            None
        }

        pub fn update(&mut self, _lang: Lang, _connected: bool) {}
    }

    pub fn poll_events() -> Vec<TrayEvent> {
        Vec::new()
    }
}

pub use imp::{poll_events, Tray};
