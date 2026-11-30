//! Home: connection state, live traffic and a short server list.

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, Vec2};

use crate::format;
use crate::model::{Action, AppView, ConnState, PrefsPatch, ToastKind};
use crate::screens::{page_header, scroll_page};
use crate::theme::display_family;
use crate::widgets;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, _now_millis: u64) {
    let lang = app.lang;
    scroll_page(ui, "home", |ui| {
        page_header(
            ui,
            app,
            lang.tr("Обзор", "Overview"),
            lang.tr(
                "Состояние подключения и трафик в реальном времени",
                "Connection state and live traffic",
            ),
        );
        ui.add_space(14.0);

        if app.new_year_hint {
            hint_banner(app, actions, ui);
            ui.add_space(12.0);
        }

        let width = ui.available_width();
        let gap = 14.0;
        let left = (width * 0.58).max(320.0).min(width - 260.0);
        let right = (width - left - gap).max(220.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left, 0.0),
                Layout::top_down(Align::Min),
                |ui| connection_card(app, actions, ui),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(right, 0.0),
                Layout::top_down(Align::Min),
                |ui| traffic_card(app, ui),
            );
        });

        ui.add_space(18.0);
        servers_preview(app, actions, ui);
        ui.add_space(12.0);
    });
}

fn hint_banner(app: &mut AppView, actions: &mut Vec<Action>, ui: &mut Ui) {
    let theme = app.theme.clone();
    widgets::card_tinted(ui, &theme, theme.palette.accent, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(app
                        .lang
                        .tr("Новогоднее оформление", "New Year theme"))
                    .size(14.5)
                    .strong()
                    .color(theme.palette.text),
                );
                ui.label(
                    RichText::new(app.lang.tr(
                        "До 15 января можно включить снег, гирлянды и зимнюю палитру.",
                        "Until January 15 you can turn on snow, garlands and a winter palette.",
                    ))
                    .size(12.0)
                    .color(theme.palette.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::primary_button(
                    ui,
                    &theme,
                    app.lang.tr("Включить", "Enable"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(true)));
                }
                if widgets::secondary_button(ui, &theme, app.lang.tr("Позже", "Later"))
                    .clicked()
                {
                    actions.push(Action::DismissHint);
                }
            });
        });
    });
}

fn connection_card(app: &mut AppView, actions: &mut Vec<Action>, ui: &mut Ui) {
    let theme = app.theme.clone();
    widgets::card(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            let color = match app.status.state {
                ConnState::Connected => theme.palette.green,
                ConnState::Connecting => theme.palette.amber,
                ConnState::Error => theme.palette.red,
                ConnState::Disconnected => theme.palette.text_secondary,
            };
            widgets::dot(ui, color);
            ui.label(
                RichText::new(app.status.state_label(app.lang))
                    .size(12.5)
                    .color(color),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::pill(
                    ui,
                    &theme,
                    match app.status.mode {
                        nimbo_desktop_core::state::ConnectionMode::SystemProxy => {
                            app.lang.tr("Системный прокси", "System proxy")
                        }
                        nimbo_desktop_core::state::ConnectionMode::Tun => "TUN",
                        nimbo_desktop_core::state::ConnectionMode::Both => {
                            app.lang.tr("Прокси + TUN", "Proxy + TUN")
                        }
                    },
                    theme.palette.text_secondary,
                );
            });
        });
        ui.add_space(10.0);

        let name = app
            .status
            .server_name
            .clone()
            .unwrap_or_else(|| app.lang.tr("Сервер не выбран", "No server selected").into());
        ui.label(
            RichText::new(name)
                .size(27.0)
                .color(theme.palette.text)
                .family(display_family()),
        );
        let mut meta = Vec::new();
        if let Some(sub) = &app.status.subscription_name {
            meta.push(sub.clone());
        }
        if let Some(protocol) = &app.status.protocol {
            meta.push(protocol.clone());
        }
        if meta.is_empty() {
            widgets::muted(
                ui,
                &theme,
                app.lang.tr(
                    "Добавьте подписку, чтобы начать",
                    "Add a subscription to get started",
                ),
            );
        } else {
            widgets::muted(ui, &theme, &meta.join("  ·  "));
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            metric(
                ui,
                &theme,
                app.lang.tr("Задержка", "Latency"),
                &format::ping(app.status.ping_ms),
            );
            ui.add_space(10.0);
            metric(
                ui,
                &theme,
                app.lang.tr("Аптайм", "Uptime"),
                &app.status
                    .uptime_secs
                    .map(format::uptime)
                    .unwrap_or_else(|| "—".into()),
            );
            if app.status.socks_port > 0 {
                ui.add_space(10.0);
                metric(
                    ui,
                    &theme,
                    "SOCKS",
                    &format!(":{}", app.status.socks_port),
                );
            }
        });

        if let Some(error) = &app.status.error {
            ui.add_space(10.0);
            ui.label(RichText::new(error).size(12.0).color(theme.palette.red));
        }

        ui.add_space(16.0);
        let has_server = !app.servers.is_empty();
        let connecting = app.status.state == ConnState::Connecting;
        let connected = app.status.state == ConnState::Connected;
        let has_target = app.status.server_name.is_some() || app.active_server().is_some();
        let label = if connecting {
            app.lang.tr("Подключение…", "Connecting…")
        } else if connected {
            app.lang.tr("Отключиться", "Disconnect")
        } else if has_server {
            app.lang.tr("Подключиться", "Connect")
        } else {
            app.lang.tr("Добавить подписку", "Add subscription")
        };
        let full = Vec2::new(ui.available_width(), 42.0);
        let fill = if connected || has_server {
            if connected {
                theme.palette.green.gamma_multiply(0.85)
            } else {
                theme.palette.accent
            }
        } else {
            theme.palette.control
        };
        let button = egui::Button::new(
            RichText::new(label)
                .size(15.0)
                .strong()
                .color(if connected || has_server {
                    theme.palette.on(fill)
                } else {
                    theme.palette.text
                }),
        )
        .fill(fill)
        .stroke(egui::Stroke::new(
            1.0,
            if has_server {
                Color32::TRANSPARENT
            } else {
                theme.palette.border
            },
        ))
        .corner_radius(egui::CornerRadius::same(12))
        .min_size(full);
        if ui.add_enabled(!connecting, button).clicked() {
            if !has_server {
                actions.push(Action::Navigate(crate::model::Screen::Subscriptions));
            } else if !connected && !has_target {
                actions.push(Action::Navigate(crate::model::Screen::Servers));
            } else {
                actions.push(Action::ToggleConnection);
            }
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if let Some(row) = app.active_server() {
                if widgets::secondary_button(ui, &theme, &row.name).clicked() {
                    actions.push(Action::Navigate(crate::model::Screen::Servers));
                }
            }
            if widgets::secondary_button(
                ui,
                &theme,
                app.lang.tr("Все серверы", "All servers"),
            )
            .clicked()
            {
                actions.push(Action::Navigate(crate::model::Screen::Servers));
            }
        });
    });
}

fn metric(ui: &mut Ui, theme: &crate::theme::Theme, label: &str, value: &str) {
    egui::Frame::new()
        .fill(theme.palette.control)
        .corner_radius(egui::CornerRadius::same(11))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(label.to_uppercase())
                        .size(9.5)
                        .color(theme.palette.text_secondary)
                        .family(display_family()),
                );
                ui.label(
                    RichText::new(value)
                        .size(14.0)
                        .strong()
                        .color(theme.palette.text),
                );
            });
        });
}

fn traffic_card(app: &AppView, ui: &mut Ui) {
    let theme = app.theme.clone();
    widgets::card(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(
                ui,
                &theme,
                app.lang.tr("Трафик", "Traffic"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !app.traffic.available {
                    widgets::pill(ui, &theme, "—", theme.palette.text_secondary);
                }
            });
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(format::speed(app.traffic.down_bps))
                .size(22.0)
                .color(theme.palette.text)
                .family(display_family()),
        );
        ui.label(
            RichText::new(app.lang.tr("входящий", "download"))
                .size(11.0)
                .color(theme.palette.text_secondary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(format::speed(app.traffic.up_bps))
                .size(16.0)
                .color(theme.palette.accent_ice),
        );
        ui.label(
            RichText::new(app.lang.tr("исходящий", "upload"))
                .size(11.0)
                .color(theme.palette.text_secondary),
        );
        ui.add_space(12.0);
        widgets::divider(ui, &theme);
        ui.add_space(10.0);
        total_row(
            ui,
            &theme,
            app.lang.tr("Сессия", "Session"),
            format::bytes(app.traffic.session_down + app.traffic.session_up),
        );
        total_row(
            ui,
            &theme,
            app.lang.tr("За месяц", "This month"),
            format::bytes(app.traffic.monthly_down + app.traffic.monthly_up),
        );
        total_row(
            ui,
            &theme,
            app.lang.tr("Всего", "All time"),
            format::bytes(app.traffic.all_time_down + app.traffic.all_time_up),
        );
    });
}

fn total_row(ui: &mut Ui, theme: &crate::theme::Theme, label: &str, value: String) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(12.0)
                .color(theme.palette.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(12.5)
                    .strong()
                    .color(theme.palette.text),
            );
        });
    });
}

fn servers_preview(app: &mut AppView, actions: &mut Vec<Action>, ui: &mut Ui) {
    let theme = app.theme.clone();
    let connected = app.status.state == ConnState::Connected;
    ui.horizontal(|ui| {
        widgets::heading(ui, &theme, app.lang.tr("Быстрый выбор", "Quick pick"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::secondary_button(
                ui,
                &theme,
                app.lang.tr("Открыть серверы", "Open servers"),
            )
            .clicked()
            {
                actions.push(Action::Navigate(crate::model::Screen::Servers));
            }
        });
    });
    ui.add_space(8.0);
    if app.servers.is_empty() {
        widgets::card(ui, &theme, |ui| {
            widgets::empty_state(
                ui,
                &theme,
                app.lang.tr("Пока нет серверов", "No servers yet"),
                app.lang.tr(
                    "Импортируйте подписку — серверы появятся здесь.",
                    "Import a subscription and servers will show up here.",
                ),
            );
            ui.vertical_centered(|ui| {
                if widgets::primary_button(
                    ui,
                    &theme,
                    app.lang.tr("Перейти к подпискам", "Go to subscriptions"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::Navigate(crate::model::Screen::Subscriptions));
                }
            });
        });
        return;
    }
    widgets::card(ui, &theme, |ui| {
        for (index, row) in app.servers.iter().take(4).enumerate() {
            if index > 0 {
                widgets::divider(ui, &theme);
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let active = app
                    .status
                    .server_name
                    .as_deref()
                    .map(|name| name == row.name)
                    .unwrap_or(false)
                    || (connected && app.status.server_name.is_none() && index == 0);
                widgets::dot(
                    ui,
                    if active {
                        theme.palette.green
                    } else {
                        theme.palette.border
                    },
                );
                ui.label(
                    RichText::new(&row.name)
                        .size(13.5)
                        .color(theme.palette.text),
                );
                widgets::pill(ui, &theme, &row.protocol, theme.palette.accent_ice);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if active {
                        app.lang.tr("Отключиться", "Disconnect")
                    } else {
                        app.lang.tr("Подключить", "Connect")
                    };
                    if widgets::secondary_button(ui, &theme, label).clicked() {
                        actions.push(if active {
                            Action::ToggleConnection
                        } else {
                            Action::ConnectServer(row.id.clone())
                        });
                    }
                    ui.label(
                        RichText::new(format::ping(row.ping_ms))
                            .size(12.0)
                            .color(theme.palette.text_secondary),
                    );
                });
            });
            ui.add_space(2.0);
        }
    });
    let _ = ToastKind::Info;
}
