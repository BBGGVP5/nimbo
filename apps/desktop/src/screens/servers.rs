//! Servers: search, protocol filter, ping and connect.

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui, Vec2};
use crate::format;
use crate::model::{Action, AppView, ConnState, ProtoFilter};
use crate::screens::{page_header, scroll_page};
use crate::widgets;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "servers", |ui| {
        page_header(
            ui,
            app,
            lang.tr("Серверы", "Servers"),
            &format!(
                "{} {}",
                app.servers.len(),
                lang.tr("доступно", "available")
            ),
        );
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            let width = (ui.available_width() - 150.0).max(160.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.search)
                    .hint_text(lang.tr("Поиск по имени, протоколу, подписке", "Search by name, protocol, subscription"))
                    .desired_width(width)
                    .margin(Vec2::new(12.0, 9.0)),
            );
            if widgets::secondary_button(
                ui,
                &theme,
                lang.tr("Пинг всех", "Ping all"),
            )
            .clicked()
            {
                actions.push(Action::PingAll);
            }
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            for filter in ProtoFilter::ALL {
                let active = app.filter == filter;
                let text = RichText::new(filter.localized_label(lang))
                    .size(12.0)
                    .color(if active {
                        theme.palette.on_accent()
                    } else {
                        theme.palette.text_secondary
                    });
                let button = egui::Button::new(text)
                    .fill(if active {
                        theme.palette.accent
                    } else {
                        theme.palette.control
                    })
                    .stroke(egui::Stroke::new(
                        1.0,
                        if active {
                            theme.palette.accent
                        } else {
                            theme.palette.border
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(10))
                    .min_size(Vec2::new(0.0, 28.0));
                if ui.add(button).clicked() {
                    app.filter = filter;
                }
            }
        });

        let query = app.search.clone();
        let filter = app.filter;
        let filtered: Vec<crate::model::ServerRow> = app
            .servers
            .iter()
            .filter(|row| row.matches(&query) && filter.matches(&row.protocol))
            .cloned()
            .collect();

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            widgets::section_title(
                ui,
                &theme,
                &format!(
                    "{} {}",
                    lang.tr("Показано", "Showing"),
                    filtered.len()
                ),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if app.busy == Some(crate::model::Busy::Ping) {
                    ui.spinner();
                    widgets::muted(ui, &theme, lang.tr("Измеряем…", "Measuring…"));
                }
            });
        });
        ui.add_space(8.0);

        if filtered.is_empty() {
            widgets::card(ui, &theme, |ui| {
                widgets::empty_state(
                    ui,
                    &theme,
                    if app.servers.is_empty() {
                        lang.tr("Список серверов пуст", "The server list is empty")
                    } else {
                        lang.tr("Ничего не найдено", "Nothing matched")
                    },
                    if app.servers.is_empty() {
                        lang.tr(
                            "Добавьте подписку, чтобы получить серверы.",
                            "Add a subscription to get servers.",
                        )
                    } else {
                        lang.tr(
                            "Попробуйте другой запрос или фильтр.",
                            "Try another query or filter.",
                        )
                    },
                );
                if app.servers.is_empty() {
                    ui.vertical_centered(|ui| {
                        if widgets::primary_button(
                            ui,
                            &theme,
                            lang.tr("К подпискам", "Open subscriptions"),
                            true,
                        )
                        .clicked()
                        {
                            actions.push(Action::Navigate(crate::model::Screen::Subscriptions));
                        }
                    });
                }
            });
            return;
        }

        let row_height = 54.0;
        egui::ScrollArea::vertical()
            .id_salt("servers-list")
            .auto_shrink([false, false])
            .show_rows(ui, row_height, filtered.len(), |ui, range| {
                for index in range {
                    let row = &filtered[index];
                    row_ui(ui, app, actions, row, index);
                }
            });
    });
}

fn row_ui(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    row: &crate::model::ServerRow,
    index: usize,
) {
    let theme = &app.theme;
    let active = app.status.state == ConnState::Connected
        && app
            .status
            .server_name
            .as_deref()
            .map(|name| name == row.name)
            .unwrap_or(false);
    let strip = if active {
        Color32::from_rgba_unmultiplied(
            theme.palette.green.r(),
            theme.palette.green.g(),
            theme.palette.green.b(),
            44,
        )
    } else if index.is_multiple_of(2) {
        Color32::TRANSPARENT
    } else {
        theme.palette.control.gamma_multiply(if theme.dark { 0.55 } else { 0.45 })
    };
    ui.push_id(("server", &row.id), |ui| {
        egui::Frame::new()
            .fill(strip)
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::dot(
                        ui,
                        if active {
                            theme.palette.green
                        } else {
                            theme.palette.border
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new((ui.available_width() - 240.0).max(120.0), 36.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&row.name)
                                        .size(13.5)
                                        .color(theme.palette.text),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&row.subscription)
                                        .size(10.5)
                                        .color(theme.palette.text_secondary),
                                )
                                .truncate(),
                            );
                        },
                    );
                    widgets::pill(ui, theme, &row.protocol, theme.palette.accent_ice);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if active {
                            app.lang.tr("Отключиться", "Disconnect")
                        } else {
                            app.lang.tr("Подключить", "Connect")
                        };
                        if widgets::primary_button(
                            ui,
                            theme,
                            label,
                            app.status.state != ConnState::Connecting,
                        )
                        .clicked()
                        {
                            actions.push(if active {
                                Action::ToggleConnection
                            } else {
                                Action::ConnectServer(row.id.clone())
                            });
                        }
                        ui.label(
                            RichText::new(format::ping(row.ping_ms))
                                .size(12.0)
                                .color(ping_color(app, row.ping_ms)),
                        );
                    });
                });
            });
    });
}

fn ping_color(app: &AppView, latency: Option<u64>) -> Color32 {
    match latency {
        Some(value) if value < 120 => app.theme.palette.green,
        Some(value) if value < 300 => app.theme.palette.amber,
        Some(_) => app.theme.palette.red,
        None => app.theme.palette.text_secondary,
    }
}
