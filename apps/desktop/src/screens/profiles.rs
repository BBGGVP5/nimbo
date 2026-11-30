//! Profiles: subscription cards with server previews, search and add flow.

use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2};

use crate::flags;
use crate::format;
use crate::model::{Action, AppView, Busy, Screen, ServerRow};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "profiles", |ui| body(ui, app, actions));
}

fn body(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let total_servers: usize = app.subscriptions.iter().map(|row| row.servers).sum();
    let subtitle = format!(
        "{} · {}",
        lang.count(
            total_servers,
            ["сервер", "сервера", "серверов"],
            "server",
            "servers"
        ),
        lang.count(
            app.subscriptions.len(),
            ["подписка", "подписки", "подписок"],
            "subscription",
            "subscriptions"
        )
    );
    let mut toggle_add = false;
    page_header_actions(
        ui,
        app,
        lang.tr("Профили", "Profiles"),
        &subtitle,
        |ui| {
            if widgets::secondary_button(ui, &theme, "Mihomo").clicked() {
                actions.push(Action::Navigate(Screen::Mihomo));
            }
            ui.add_space(8.0);
            if widgets::icon_button(ui, &theme, Glyph::Plus, lang.tr("Добавить подписку", "Add subscription"))
                .clicked()
            {
                toggle_add = true;
            }
            ui.add_space(8.0);
            if widgets::icon_button(ui, &theme, Glyph::Star, lang.tr("Избранное", "Favourite"))
                .clicked()
            {
                if let Some(first) = app.subscriptions.first() {
                    actions.push(Action::SetSubHome(first.url.clone(), !first.show_on_home));
                }
            }
        },
    );
    if toggle_add {
        app.show_add_sub = !app.show_add_sub;
    }
    ui.add_space(16.0);

    if app.show_add_sub {
        widgets::card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 130.0).max(160.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.sub_url)
                        .hint_text("https://example.com/subscription")
                        .desired_width(width)
                        .margin(Vec2::new(12.0, 9.0)),
                );
                let ready = !app.sub_url.trim().is_empty() && app.busy != Some(Busy::Subscription);
                if widgets::primary_button(
                    ui,
                    &theme,
                    if app.busy == Some(Busy::Subscription) {
                        lang.tr("Добавляем…", "Adding…")
                    } else {
                        lang.tr("Добавить", "Add")
                    },
                    ready,
                )
                .clicked()
                {
                    let url = app.sub_url.trim().to_owned();
                    app.sub_error = None;
                    actions.push(Action::AddSub(url));
                }
            });
            if let Some(error) = &app.sub_error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(12.0).color(theme.palette.red));
            }
        });
        ui.add_space(12.0);
    }

    widgets::search_field(
        ui,
        &theme,
        &mut app.search,
        lang.tr("Поиск серверов…", "Search servers…"),
    );
    ui.add_space(18.0);

    if app.subscriptions.is_empty() {
        widgets::card(ui, &theme, |ui| {
            widgets::empty_state(
                ui,
                &theme,
                lang.tr("Подписок пока нет", "No subscriptions yet"),
                lang.tr(
                    "Добавьте ссылку, чтобы получить список серверов.",
                    "Add a link to get your server list.",
                ),
            );
            ui.vertical_centered(|ui| {
                if widgets::primary_white_button(ui, &theme, lang.tr("Добавить подписку", "Add subscription"))
                    .clicked()
                {
                    app.show_add_sub = true;
                }
                ui.add_space(18.0);
            });
        });
        return;
    }

    let query = app.search.trim().to_lowercase();
    let subs = app.subscriptions.clone();
    for row in subs {
        if !query.is_empty() && !row.name.to_lowercase().contains(&query) {
            // Keep a card if any of its servers match the query.
            let any = app.servers.iter().any(|server| {
                server.subscription == row.name && server.matches(&query)
            });
            if !any {
                continue;
            }
        }
        subscription_card(ui, app, actions, &row, &query);
        ui.add_space(14.0);
    }
}

fn subscription_card(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    row: &crate::model::SubscriptionRow,
    query: &str,
) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let now = now_secs();
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(egui::Stroke::new(1.0, theme.palette.border))
        .corner_radius(egui::CornerRadius::same(20))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(12), theme.palette.control);
                let color = theme.palette.text;
                let center = rect.center();
                ui.painter().add(egui::Shape::closed_line(
                    vec![
                        center + Vec2::new(0.0, -9.0),
                        center + Vec2::new(8.0, -5.0),
                        center + Vec2::new(8.0, 3.0),
                        center + Vec2::new(0.0, 9.0),
                        center + Vec2::new(-8.0, 3.0),
                        center + Vec2::new(-8.0, -5.0),
                    ],
                    egui::Stroke::new(1.5, color),
                ));
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&row.name)
                            .size(20.0)
                            .color(theme.palette.text)
                            .family(crate::theme::display_family()),
                    );
                    ui.label(
                        RichText::new(lang.count(
                            row.servers,
                            ["сервер", "сервера", "серверов"],
                            "server",
                            "servers",
                        ))
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, &theme, Glyph::Trash, lang.tr("Удалить", "Remove")).clicked() {
                        actions.push(Action::AskRemoveSub(row.url.clone()));
                    }
                    ui.add_space(6.0);
                    if widgets::icon_button(ui, &theme, Glyph::Refresh, lang.tr("Обновить", "Refresh")).clicked() {
                        actions.push(Action::RefreshSub(row.url.clone()));
                    }
                    ui.add_space(6.0);
                    if widgets::icon_button(ui, &theme, Glyph::ChevronDown, lang.tr("Показать серверы", "Show servers")).clicked() {
                        actions.push(Action::Navigate(Screen::Servers));
                    }
                });
            });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let expiry = match row.expire {
                    Some(value) if value <= 0 => lang.tr("Срок не указан", "No expiry").to_owned(),
                    Some(value) if value <= now => format!(
                        "{} {}",
                        lang.tr("Истекла", "Expired"),
                        format::epoch_date(value * 1000)
                    ),
                    Some(value) => {
                        let days = ((value - now) / 86_400).max(0);
                        format!(
                            "{} ({} {days} {})",
                            format::epoch_date(value * 1000),
                            lang.tr("через", "in"),
                            lang.tr("дн.", "days")
                        )
                    }
                    None => lang.tr("Срок не указан", "No expiry").to_owned(),
                };
                widgets::muted(ui, &theme, &expiry);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut show = row.show_on_home;
                    if widgets::switch(ui, &theme, &mut show) {
                        actions.push(Action::SetSubHome(row.url.clone(), show));
                    }
                    widgets::muted(ui, &theme, lang.tr("Показывать на главной", "Show on Home"));
                });
            });
            if let (Some(used), Some(total)) = (row.used_bytes, row.total_bytes) {
                if total > 0 {
                    ui.add_space(6.0);
                    let fraction = (used as f32 / total as f32).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(ui.available_width())
                            .desired_height(5.0)
                            .fill(theme.palette.accent)
                            .corner_radius(3),
                    );
                    ui.add_space(4.0);
                    widgets::muted(
                        ui,
                        &theme,
                        &format!(
                            "{} {} {} {}",
                            lang.tr("Использовано", "Used"),
                            format::bytes(used),
                            lang.tr("из", "of"),
                            format::bytes(total)
                        ),
                    );
                }
            }

            ui.add_space(12.0);
            widgets::divider(ui, &theme);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Пинг", "Ping")).clicked() {
                    let ids: Vec<String> = app
                        .servers
                        .iter()
                        .filter(|server| server.subscription == row.name)
                        .map(|server| server.id.clone())
                        .collect();
                    if !ids.is_empty() {
                        actions.push(Action::PingAll);
                    }
                }
                ui.add_space(6.0);
                if widgets::secondary_button(
                    ui,
                    &theme,
                    if app.busy == Some(Busy::Subscription) {
                        lang.tr("Обновляем…", "Refreshing…")
                    } else {
                        lang.tr("Обновить", "Refresh")
                    },
                )
                .clicked()
                {
                    actions.push(Action::RefreshSub(row.url.clone()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::muted(
                        ui,
                        &theme,
                        &format!(
                            "{} {}",
                            lang.tr("Обновлено", "Updated"),
                            format::epoch_date(row.fetched_at_ms)
                        ),
                    );
                });
            });

            ui.add_space(12.0);
            egui::Frame::new()
                .fill(theme.palette.control.gamma_multiply(0.7))
                .stroke(egui::Stroke::new(1.0, theme.palette.border))
                .corner_radius(egui::CornerRadius::same(14))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(10), theme.palette.surface_strong);
                        widgets::paint_glyph(ui.painter(), rect.center(), Glyph::Ping, theme.palette.text);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(lang.tr("Авто — рабочий маршрут", "Auto — working route"))
                                    .size(13.5)
                                    .strong()
                                    .color(theme.palette.text),
                            );
                            ui.label(
                                RichText::new(lang.tr(
                                    "Выберет доступный узел и удержит его, пока он работает",
                                    "Picks a reachable node and keeps it while it works",
                                ))
                                .size(11.5)
                                .color(theme.palette.text_secondary),
                            );
                        });
                    });
                });

            ui.add_space(10.0);
            let servers: Vec<ServerRow> = app
                .servers
                .iter()
                .filter(|server| server.subscription == row.name)
                .filter(|server| query.is_empty() || server.matches(query))
                .take(8)
                .cloned()
                .collect();
            if servers.is_empty() {
                widgets::muted(ui, &theme, lang.tr("Серверы не найдены", "No servers found"));
            } else {
                for server in &servers {
                    server_row(ui, app, actions, server);
                }
                if row.servers > servers.len() {
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{} {}",
                                    lang.tr("Все серверы", "All servers"),
                                    row.servers
                                ))
                                .size(12.0)
                                .color(theme.palette.text_secondary),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE),
                        )
                        .clicked()
                    {
                        actions.push(Action::Navigate(Screen::Servers));
                    }
                }
            }
        });
}

fn server_row(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, server: &ServerRow) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let active = app.status.state == crate::model::ConnState::Connected
        && app.status.server_id.as_deref() == Some(server.id.as_str());
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 48.0),
        egui::Sense::click(),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if active {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(12),
            theme.palette.green.gamma_multiply(0.14),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(12),
            theme.palette.control.gamma_multiply(0.5),
        );
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(12.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    flags::flag(&mut child, &server.name);
    child.add_space(10.0);
    child.label(
        RichText::new(&server.name)
            .size(13.0)
            .color(if active { theme.palette.text } else { theme.palette.text_secondary }),
    );
    child.add_space(8.0);
    widgets::chip(&mut child, &theme, &server.protocol);
    child.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if active {
            widgets::pill(ui, &theme, lang.tr("Подключено", "Connected"), theme.palette.green);
        } else if let Some(ping) = server.ping_ms {
            ui.label(
                RichText::new(format!("{ping} ms"))
                    .size(11.5)
                    .color(if ping < 80 {
                        theme.palette.green
                    } else if ping < 160 {
                        theme.palette.amber
                    } else {
                        theme.palette.red
                    }),
            );
        }
        ui.label(
            RichText::new(lang.tr("Подключить", "Connect"))
                .size(11.5)
                .color(theme.palette.text_secondary),
        );
    });
    if response.clicked() {
        actions.push(Action::ConnectServer(server.id.clone()));
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}
