//! Statistics: traffic totals, active connections and tunnel logs.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2,
};

use crate::format;
use crate::model::{Action, AppView, StatsRange, StatsTab};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "statistics", |ui| {
        tabs(ui, app, actions);
        ui.add_space(12.0);
        let mut subtitle = match app.status.state {
            crate::model::ConnState::Connected => lang.tr("Подключено", "Connected"),
            crate::model::ConnState::Connecting => lang.tr("Подключение…", "Connecting…"),
            _ => lang.tr("Отключено", "Disconnected"),
        }
        .to_owned();
        if let Some(error) = &app.status.error {
            subtitle = error.clone();
        } else if let Some(summary) = app.status.session_summary(lang) {
            subtitle = format!("{subtitle} · {summary}");
        }
        page_header_actions(
            ui,
            app,
            lang.tr("Статистика", "Statistics"),
            &subtitle,
            |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Сбросить", "Reset")).clicked() {
                    actions.push(Action::ResetTraffic);
                }
            },
        );
        ui.add_space(16.0);
        range_bar(ui, app, actions);
        ui.add_space(18.0);
        match app.stats_tab {
            StatsTab::Traffic => traffic_tab(ui, app, actions),
            StatsTab::Connections => connections_tab(ui, app, actions),
            StatsTab::Logs => logs_tab(ui, app, actions),
        }
        ui.add_space(12.0);
    });
}

fn tabs(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    ui.horizontal(|ui| {
        ui.add_space(0.0);
        for tab in [StatsTab::Traffic, StatsTab::Connections, StatsTab::Logs] {
            let selected = app.stats_tab == tab;
            let fill = if selected {
                theme.palette.control
            } else {
                Color32::TRANSPARENT
            };
            let color = if selected {
                theme.palette.text
            } else {
                theme.palette.text_secondary
            };
            egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    let response = ui
                        .horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                            paint_tab_icon(ui.painter(), rect.center(), tab, color);
                            ui.add_space(6.0);
                            ui.label(RichText::new(tab.label(app.lang)).size(13.0).color(color));
                        })
                        .response;
                    let response = response.interact(egui::Sense::click());
                    if response.clicked() {
                        app.stats_tab = tab;
                        match tab {
                            StatsTab::Traffic | StatsTab::Connections => {
                                actions.push(Action::RefreshStats);
                            }
                            StatsTab::Logs => actions.push(Action::RefreshLogs),
                        }
                    }
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                });
            ui.add_space(4.0);
        }
    });
}

fn range_bar(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    ui.horizontal(|ui| {
        for range in [StatsRange::Session, StatsRange::Month, StatsRange::AllTime] {
            let selected = app.stats_range == range;
            let fill = if selected {
                theme.palette.text
            } else {
                theme.palette.control
            };
            let color = if selected {
                theme.palette.on(fill)
            } else {
                theme.palette.text
            };
            let button = egui::Button::new(
                RichText::new(match range {
                    StatsRange::Session => lang.tr("Текущая сессия", "Current session"),
                    StatsRange::Month => lang.tr("Текущий месяц", "Current month"),
                    StatsRange::AllTime => lang.tr("За всё время", "All time"),
                })
                .size(13.5)
                .color(color),
            )
            .fill(fill)
            .stroke(Stroke::new(
                1.0,
                if selected {
                    Color32::TRANSPARENT
                } else {
                    theme.palette.border
                },
            ))
            .corner_radius(CornerRadius::same(12))
            .min_size(Vec2::new(0.0, 38.0));
            if ui.add(button).clicked() {
                app.stats_range = range;
                actions.push(Action::RefreshStats);
            }
            ui.add_space(6.0);
        }
    });
}

fn range_values(app: &AppView) -> (u64, u64) {
    match app.stats_range {
        StatsRange::Session => (app.stats.session_up, app.stats.session_down),
        StatsRange::Month => (app.stats.month_up, app.stats.month_down),
        StatsRange::AllTime => (app.stats.all_up, app.stats.all_down),
    }
}

fn traffic_tab(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let (up, down) = range_values(app);
    let range_label = app.stats_range.label(lang);
    let width = ui.available_width();
    let gap = 14.0;
    let column = ((width - gap) / 2.0).max(220.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
            traffic_card(
                ui,
                app,
                Glyph::ArrowUp,
                lang.tr("Отправлено", "Uploaded"),
                format::speed(app.stats.up_bps),
                up,
                range_label,
                theme.palette.accent,
            );
        });
        ui.add_space(gap);
        ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
            traffic_card(
                ui,
                app,
                Glyph::ArrowDown,
                lang.tr("Получено", "Downloaded"),
                format::speed(app.stats.down_bps),
                down,
                range_label,
                theme.palette.green,
            );
        });
    });
    ui.add_space(gap);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
            routes_card(ui, app);
        });
        ui.add_space(gap);
        ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
            connections_summary(ui, app, actions);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn traffic_card(
    ui: &mut Ui,
    app: &AppView,
    glyph: Glyph,
    title: &str,
    speed: String,
    total: u64,
    range_label: &str,
    tint: Color32,
) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(11), theme.palette.control);
            widgets::paint_glyph(ui.painter(), rect.center(), glyph, theme.palette.text);
            ui.add_space(10.0);
            ui.label(
                RichText::new(title)
                    .size(21.0)
                    .color(theme.palette.text)
                    .family(crate::theme::display_family()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(app.lang.tr("Сейчас", "Now"))
                        .size(11.5)
                        .color(theme.palette.text_secondary),
                );
            });
        });
        ui.add_space(26.0);
        ui.label(
            RichText::new(speed)
                .size(30.0)
                .color(theme.palette.text)
                .family(crate::theme::display_family()),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(app.lang.tr("текущая скорость", "current speed"))
                .size(11.5)
                .color(theme.palette.text_secondary),
        );
        ui.add_space(20.0);
        widgets::divider(ui, theme);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            widgets::dot(ui, tint);
            ui.label(
                RichText::new(range_label)
                    .size(12.0)
                    .color(theme.palette.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(if total == 0 {
                        "—".to_owned()
                    } else {
                        format::bytes(total)
                    })
                    .size(13.0)
                    .strong()
                    .color(theme.palette.text),
                );
            });
        });
    });
}

fn routes_card(ui: &mut Ui, app: &AppView) {
    let theme = &app.theme;
    let lang = app.lang;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::heading(ui, theme, lang.tr("Трафик по маршрутам", "Traffic by route"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::muted(ui, theme, app.stats_range.label(lang));
            });
        });
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(132.0, 132.0), egui::Sense::hover());
            let proxy = app.stats.proxy_up + app.stats.proxy_down;
            let direct = app.stats.direct_up + app.stats.direct_down;
            let total = proxy + direct;
            let painter = ui.painter();
            painter.circle_stroke(
                rect.center(),
                54.0,
                Stroke::new(14.0, theme.palette.control),
            );
            let fraction = if total == 0 {
                0.0
            } else {
                proxy as f32 / total as f32
            };
            if fraction > 0.0 {
                let start = -std::f32::consts::FRAC_PI_2;
                let end = start + std::f32::consts::TAU * fraction;
                let steps = 48;
                let mut points = Vec::with_capacity(steps + 1);
                for step in 0..=steps {
                    let angle = start + (end - start) * step as f32 / steps as f32;
                    points.push(rect.center() + Vec2::new(angle.cos(), angle.sin()) * 54.0);
                }
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(14.0, theme.palette.accent),
                ));
            }
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 132.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.add_space(26.0);
                    legend_row(
                        ui,
                        theme,
                        lang.tr("Через прокси", "Through proxy"),
                        theme.palette.accent,
                        proxy,
                    );
                    ui.add_space(14.0);
                    legend_row(
                        ui,
                        theme,
                        lang.tr("Напрямую", "Direct"),
                        theme.palette.green,
                        direct,
                    );
                },
            );
        });
    });
}

fn legend_row(ui: &mut Ui, theme: &crate::theme::Theme, label: &str, color: Color32, value: u64) {
    ui.horizontal(|ui| {
        widgets::dot(ui, color);
        ui.label(
            RichText::new(label)
                .size(12.5)
                .color(theme.palette.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(if value == 0 {
                    "—".to_owned()
                } else {
                    format::bytes(value)
                })
                .size(12.5)
                .strong()
                .color(theme.palette.text),
            );
        });
    });
}

fn connections_summary(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let lang = app.lang;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::heading(ui, theme, lang.tr("Активные соединения", "Active connections"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::muted(ui, theme, lang.tr("Сейчас", "Now"));
            });
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 16.0) / 2.0;
            for (title, value) in [
                ("TCP", app.stats.tcp),
                ("UDP", app.stats.udp),
            ] {
                egui::Frame::new()
                    .fill(theme.palette.control.gamma_multiply(0.6))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(12, 12))
                    .show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        ui.label(
                            RichText::new(title)
                                .size(11.0)
                                .color(theme.palette.text_secondary)
                                .family(crate::theme::display_family()),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(if value == 0 { "—".to_owned() } else { value.to_string() })
                                .size(24.0)
                                .color(theme.palette.text)
                                .family(crate::theme::display_family()),
                        );
                        ui.add_space(4.0);
                        if value == 0 {
                            widgets::muted(ui, theme, lang.tr("Нет данных", "No data"));
                        } else {
                            widgets::muted(ui, theme, lang.tr("соединений", "connections"));
                        }
                    });
                ui.add_space(16.0);
            }
        });
        ui.add_space(10.0);
        if widgets::secondary_button(
            ui,
            theme,
            lang.tr("Показать соединения", "Show connections"),
        )
        .clicked()
        {
            actions.push(Action::Navigate(crate::model::Screen::Statistics));
        }
    });
}

fn connections_tab(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    widgets::card(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            widgets::heading(
                ui,
                &theme,
                &format!(
                    "{} · {}",
                    lang.tr("Активные соединения", "Active connections"),
                    app.stats.connections.len()
                ),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Обновить", "Refresh")).clicked() {
                    actions.push(Action::RefreshStats);
                }
            });
        });
        ui.add_space(10.0);
        if app.stats.connections.is_empty() {
            widgets::empty_state(
                ui,
                &theme,
                lang.tr("Нет активных соединений", "No active connections"),
                lang.tr(
                    "Соединения появятся, когда через туннель пойдёт трафик.",
                    "Connections appear once traffic flows through the tunnel.",
                ),
            );
            return;
        }
        widgets::divider(ui, &theme);
        for row in &app.stats.connections {
            ui.add_space(9.0);
            ui.horizontal(|ui| {
                widgets::chip(ui, &theme, &row.protocol);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format::shorten(&row.source, 26))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
                ui.label(RichText::new("→").size(12.0).color(theme.palette.text_secondary));
                ui.label(
                    RichText::new(format::shorten(&row.destination, 34))
                        .size(12.0)
                        .color(theme.palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let color = match row.route.as_str() {
                        "proxy" => theme.palette.accent,
                        "direct" => theme.palette.green,
                        "block" => theme.palette.red,
                        _ => theme.palette.text_secondary,
                    };
                    widgets::pill(ui, &theme, &row.route, color);
                    if !row.process.is_empty() {
                        ui.label(
                            RichText::new(format::shorten(&row.process, 24))
                                .size(11.5)
                                .color(theme.palette.text_secondary),
                        );
                    }
                });
            });
            ui.add_space(9.0);
            widgets::divider(ui, &theme);
        }
    });
}

fn logs_tab(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    widgets::card(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            widgets::heading(ui, &theme, lang.tr("Журнал туннеля", "Tunnel log"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Обновить", "Refresh")).clicked() {
                    actions.push(Action::RefreshLogs);
                }
            });
        });
        ui.add_space(10.0);
        if app.stats.logs.is_empty() {
            widgets::empty_state(
                ui,
                &theme,
                lang.tr("Журнал пуст", "The log is empty"),
                lang.tr(
                    "Здесь появятся сообщения ядра и соединений.",
                    "Core and connection messages will appear here.",
                ),
            );
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("log-list")
            .max_height(430.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for row in &app.stats.logs {
                    ui.add_space(7.0);
                    ui.horizontal_top(|ui| {
                        let color = if row.level.eq_ignore_ascii_case("error") {
                            theme.palette.red
                        } else if row.level.eq_ignore_ascii_case("warn") {
                            theme.palette.amber
                        } else {
                            theme.palette.text_secondary
                        };
                        ui.label(RichText::new(&row.time).size(10.5).color(color));
                        widgets::chip(ui, &theme, &row.source);
                        ui.label(
                            RichText::new(&row.message)
                                .size(12.0)
                                .color(theme.palette.text),
                        );
                    });
                }
            });
    });
}

fn paint_tab_icon(painter: &egui::Painter, center: egui::Pos2, tab: StatsTab, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    match tab {
        StatsTab::Traffic => {
            painter.line_segment(
                [
                    egui::pos2(center.x - 6.0, center.y + 5.0),
                    egui::pos2(center.x + 6.0, center.y + 5.0),
                ],
                stroke,
            );
            for (offset, height) in [(-4.0_f32, 5.0_f32), (0.0, 9.0), (4.0, 7.0)] {
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(center.x + offset - 1.2, center.y + 5.0 - height),
                        egui::pos2(center.x + offset + 1.2, center.y + 5.0),
                    ),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        StatsTab::Connections => {
            painter.line_segment(
                [
                    egui::pos2(center.x - 6.0, center.y - 3.5),
                    egui::pos2(center.x + 1.0, center.y - 3.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x - 1.0, center.y + 3.5),
                    egui::pos2(center.x + 6.0, center.y + 3.5),
                ],
                stroke,
            );
            painter.circle_filled(egui::pos2(center.x + 2.0, center.y - 2.5), 1.8, color);
            painter.circle_filled(egui::pos2(center.x - 2.0, center.y + 4.5), 1.8, color);
        }
        StatsTab::Logs => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, Vec2::new(11.0, 14.0)),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            for offset in [-3.5_f32, 0.0, 3.5] {
                painter.line_segment(
                    [
                        egui::pos2(center.x - 3.5, center.y + offset),
                        egui::pos2(center.x + 3.5, center.y + offset),
                    ],
                    stroke,
                );
            }
        }
    }
}
