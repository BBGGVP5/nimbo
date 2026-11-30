//! Settings: appearance, language, core, network, updates, startup.

use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2};

use nimbo_desktop_core::state::{ConnectionMode, Language, ThemeMode, UpdateChannel};

use crate::model::{Action, AppView, CorePref, PrefsPatch};
use crate::screens::{page_header, scroll_page};
use crate::widgets;

const ACCENTS: [(&str, &str); 6] = [
    ("#75a7ff", "Небо"),
    ("#7cd4fd", "Лёд"),
    ("#8ef0c0", "Мята"),
    ("#ffd479", "Янтарь"),
    ("#ff9db0", "Роза"),
    ("#c3a6ff", "Сирень"),
];

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    scroll_page(ui, "settings", |ui| {
        page_header(
            ui,
            app,
            app.lang.tr("Настройки", "Settings"),
            app.lang.tr(
                "Внешний вид, ядро, сеть и обновления",
                "Appearance, core, network and updates",
            ),
        );
        ui.add_space(14.0);

        let width = ui.available_width();
        ui.horizontal_top(|ui| {
            let column = (width - 14.0) / 2.0;
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    appearance_card(ui, app, actions);
                    ui.add_space(12.0);
                    language_card(ui, app, actions);
                },
            );
            ui.add_space(14.0);
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    network_card(ui, app, actions);
                    ui.add_space(12.0);
                    startup_card(ui, app, actions);
                },
            );
        });

        ui.add_space(12.0);
        core_card(ui, app, actions);
        ui.add_space(12.0);
        updates_card(ui, app, actions);
        ui.add_space(10.0);
        let _ = &theme;
    });
}

fn appearance_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Внешний вид", "Appearance"));
        ui.add_space(8.0);
        ui.label(
            RichText::new(app.lang.tr("Тема", "Theme"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (ThemeMode::System, app.lang.tr("Система", "System")),
            (ThemeMode::Dark, app.lang.tr("Тёмная", "Dark")),
            (ThemeMode::Black, app.lang.tr("Чёрная", "Black")),
            (ThemeMode::Light, app.lang.tr("Светлая", "Light")),
        ];
        if let Some(mode) =
            widgets::segmented(ui, theme, "theme-mode", &options, app.settings.theme_mode)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::ThemeMode(mode)));
        }

        ui.add_space(10.0);
        let mut seasonal = app.settings.seasonal;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Новогоднее оформление", "New Year theme"),
            app.lang.tr(
                "Снег, гирлянды и зимняя палитра",
                "Snow, garlands and a winter palette",
            ),
            &mut seasonal,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(seasonal)));
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new(app.lang.tr("Акцент", "Accent"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (hex, name) in ACCENTS {
                let selected = app.settings.accent_color.eq_ignore_ascii_case(hex);
                let color = crate::theme::parse_hex(hex).unwrap_or(theme.palette.accent);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                let response = response.on_hover_text(name);
                ui.painter().circle_filled(rect.center(), 11.0, color);
                if selected {
                    ui.painter().circle_stroke(
                        rect.center(),
                        13.0,
                        egui::Stroke::new(2.0, theme.palette.text),
                    );
                } else if response.hovered() {
                    ui.painter().circle_stroke(
                        rect.center(),
                        13.0,
                        egui::Stroke::new(1.0, theme.palette.border),
                    );
                }
                if response.clicked() {
                    actions.push(Action::PatchPreferences(PrefsPatch::Accent(
                        (*hex).to_owned(),
                    )));
                }
            }
        });
    });
}

fn language_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Язык", "Language"));
        ui.add_space(8.0);
        let options = [
            (Language::Ru, "Русский"),
            (Language::En, "English"),
            (Language::System, app.lang.tr("Система", "System")),
        ];
        if let Some(language) =
            widgets::segmented(ui, theme, "language", &options, app.settings.language)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::Language(language)));
        }
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Интерфейс переключается сразу, без перезапуска.",
                "The interface switches immediately, without a restart.",
            ),
        );
    });
}

fn network_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Сеть", "Network"));
        ui.add_space(8.0);
        ui.label(
            RichText::new(app.lang.tr("Режим подключения", "Connection mode"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (ConnectionMode::SystemProxy, app.lang.tr("Прокси", "Proxy")),
            (ConnectionMode::Tun, "TUN"),
            (ConnectionMode::Both, app.lang.tr("Оба", "Both")),
        ];
        if let Some(mode) = widgets::segmented(
            ui,
            theme,
            "connection-mode",
            &options,
            app.settings.connection_mode,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::ConnectionMode(mode)));
        }

        ui.add_space(10.0);
        let mut kill_switch = app.settings.kill_switch;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Kill switch", "Kill switch"),
            app.lang.tr(
                "Блокировать трафик при обрыве туннеля",
                "Block traffic when the tunnel drops",
            ),
            &mut kill_switch,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::KillSwitch(kill_switch)));
        }

        ui.add_space(8.0);
        widgets::divider(ui, theme);
        ui.add_space(8.0);
        status_row(
            ui,
            theme,
            app.lang.tr("Системный помощник", "System helper"),
            if app.settings.helper_installed {
                app.lang.tr("Установлен", "Installed")
            } else {
                app.lang.tr("Не установлен", "Not installed")
            },
            app.settings.helper_installed,
        );
        ui.add_space(4.0);
        status_row(
            ui,
            theme,
            "TUN",
            if app.settings.tun_message.is_empty() {
                if app.settings.tun_ready {
                    app.lang.tr("Готов", "Ready")
                } else {
                    app.lang.tr("Не готов", "Not ready")
                }
            } else {
                &app.settings.tun_message
            },
            app.settings.tun_ready,
        );
        if !app.settings.tun_ready {
            ui.add_space(6.0);
            if widgets::secondary_button(
                ui,
                theme,
                app.lang.tr("Установить драйвер TUN", "Install TUN driver"),
            )
            .clicked()
            {
                actions.push(Action::InstallTun);
            }
        }
    });
}

fn startup_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Запуск", "Startup"));
        ui.add_space(8.0);
        let mut launch = app.settings.launch_at_login;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Запускать при входе", "Launch at login"),
            "",
            &mut launch,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::LaunchAtLogin(launch)));
        }
        let mut auto_connect = app.settings.auto_connect;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Подключаться автоматически", "Connect automatically"),
            "",
            &mut auto_connect,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoConnect(auto_connect)));
        }
        let mut minimized = app.settings.start_minimized;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Стартовать свёрнутым", "Start minimized"),
            "",
            &mut minimized,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::StartMinimized(minimized)));
        }
        let mut tray = app.settings.minimize_to_tray;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Сворачивать в трей", "Minimize to tray"),
            "",
            &mut tray,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::MinimizeToTray(tray)));
        }
        let mut ping = app.settings.ping_on_launch;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Пинговать при запуске", "Ping on launch"),
            "",
            &mut ping,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::PingOnLaunch(ping)));
        }
    });
}

fn core_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Ядро", "Core"));
        ui.add_space(4.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Предпочтение применяется к следующему подключению.",
                "The preference applies to the next connection.",
            ),
        );
        ui.add_space(10.0);
        let width = ui.available_width();
        let card_width = ((width - 36.0) / 4.0).max(140.0);
        ui.horizontal_wrapped(|ui| {
            for core in CorePref::ALL {
                let selected = app.settings.core == core;
                let frame = egui::Frame::new()
                    .fill(if selected {
                        theme.palette.accent.gamma_multiply(if theme.dark { 0.22 } else { 0.14 })
                    } else {
                        theme.palette.control
                    })
                    .stroke(egui::Stroke::new(
                        if selected { 1.5 } else { 1.0 },
                        if selected {
                            theme.palette.accent
                        } else {
                            theme.palette.border
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(12));
                let response = frame
                    .show(ui, |ui| {
                        ui.set_width(card_width - 24.0);
                        ui.label(
                            RichText::new(core.label())
                                .size(14.0)
                                .strong()
                                .color(theme.palette.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(core.description(app.lang))
                                .size(11.0)
                                .color(theme.palette.text_secondary),
                        );
                    })
                    .response;
                let response = response.interact(egui::Sense::click());
                if response.clicked() {
                    actions.push(Action::SetCore(core));
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
    });
}

fn updates_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(ui, theme, app.lang.tr("Обновления", "Updates"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(
                    ui,
                    theme,
                    app.lang.tr("Проверить сейчас", "Check now"),
                )
                .clicked()
                {
                    actions.push(Action::CheckUpdates);
                }
            });
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(app.lang.tr("Канал", "Channel"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (UpdateChannel::Stable, app.lang.tr("Стабильный", "Stable")),
            (UpdateChannel::Beta, "Beta"),
        ];
        if let Some(channel) =
            widgets::segmented(ui, theme, "update-channel", &options, app.settings.channel)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::Channel(channel)));
        }
        ui.add_space(8.0);
        let mut check = app.settings.check_updates;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Проверять при запуске", "Check on launch"),
            "",
            &mut check,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::CheckUpdates(check)));
        }
        let mut auto = app.settings.auto_update;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Автообновление подписок", "Auto-update subscriptions"),
            "",
            &mut auto,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoUpdate(auto)));
        }
        if auto {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(app.lang.tr("Каждые", "Every"))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
                let mut hours = app.settings.update_interval_hours as f64;
                if ui
                    .add(
                        egui::Slider::new(&mut hours, 1.0..=48.0)
                            .integer()
                            .suffix(" ч"),
                    )
                    .changed()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::UpdateInterval(
                        hours.round() as u32,
                    )));
                }
            });
        }
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            &format!(
                "{} {}",
                app.lang.tr("Версия", "Version"),
                app.about.version
            ),
        );
    });
}

fn status_row(ui: &mut Ui, theme: &crate::theme::Theme, title: &str, value: &str, ok: bool) {
    ui.horizontal(|ui| {
        widgets::dot(
            ui,
            if ok {
                theme.palette.green
            } else {
                theme.palette.amber
            },
        );
        ui.label(
            RichText::new(title)
                .size(12.0)
                .color(theme.palette.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(12.0)
                    .color(if ok {
                        theme.palette.text
                    } else {
                        theme.palette.amber
                    }),
            );
        });
    });
}
