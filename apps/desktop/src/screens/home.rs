//! Home: world map, selected server, connection state and subscriptions.

use std::sync::OnceLock;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, RichText, Sense, Stroke, Ui, Vec2,
};

use crate::flags;
use crate::format;
use crate::model::{Action, AppView, ConnState, PrefsPatch, Screen, ServerRow, SubscriptionRow};
use crate::screens::{page_header, scroll_page};
use crate::theme::display_family;
use crate::widgets::{self, Glyph};

const MAP_JSON: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/ui/src/assets/geo/nimbo-world-map.json"));

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, _now_millis: u64) {
    let lang = app.lang;
    scroll_page(ui, "home", |ui| {
        let servers: usize = app.servers.len();
        let subtitle = format!(
            "{} · {}",
            lang.count(
                servers,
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
        page_header(ui, app, lang.tr("Главная", "Home"), &subtitle);
        ui.add_space(24.0);

        if app.new_year_hint {
            hint_banner(app, actions, ui);
            ui.add_space(12.0);
        }

        map_card(ui, app, actions);
        ui.add_space(18.0);

        let width = ui.available_width();
        let gap = 16.0;
        let left = (width * 0.54).max(300.0).min(width - 280.0);
        let right = (width - left - gap).max(240.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    section_label(ui, app, lang.tr("Соединение", "Connection"), None);
                    ui.add_space(8.0);
                    connection_card(ui, app, actions);
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(right, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    section_label(
                        ui,
                        app,
                        lang.tr("Мои подписки", "My subscriptions"),
                        Some((lang.tr("Профили", "Profiles"), Screen::Profiles)),
                    );
                    ui.add_space(8.0);
                    subscriptions_card(ui, app, actions);
                },
            );
        });
        ui.add_space(12.0);
    });
}

fn section_label(ui: &mut Ui, app: &AppView, text: &str, link: Option<(&str, Screen)>) {
    let theme = &app.theme;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(text)
                .size(15.0)
                .color(theme.palette.text)
                .family(display_family()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some((label, _)) = link {
                ui.label(
                    RichText::new(format!("{label} ↗"))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
            } else {
                let host = if app.about.hostname.is_empty() {
                    "NIMBO"
                } else {
                    &app.about.hostname
                };
                ui.label(
                    RichText::new(host.to_uppercase())
                        .size(10.5)
                        .color(theme.palette.text_secondary)
                        .family(display_family()),
                );
            }
        });
    });
}

fn hint_banner(app: &mut AppView, actions: &mut Vec<Action>, ui: &mut Ui) {
    let theme = app.theme.clone();
    widgets::card_tinted(ui, &theme, theme.palette.accent, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(app.lang.tr("Новогоднее оформление", "New Year theme"))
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
                if widgets::primary_button(ui, &theme, app.lang.tr("Включить", "Enable"), true)
                    .clicked()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(true)));
                }
                if widgets::secondary_button(ui, &theme, app.lang.tr("Позже", "Later")).clicked() {
                    actions.push(Action::DismissHint);
                }
            });
        });
    });
}

fn map_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let height = 380.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(20), theme.palette.surface_strong);
    painter.rect_stroke(
        rect,
        CornerRadius::same(20),
        Stroke::new(1.0, theme.palette.border),
        egui::StrokeKind::Inside,
    );
    let map = rect.shrink2(Vec2::new(6.0, 6.0));
    painter.rect_filled(
        map,
        CornerRadius::same(16),
        theme.palette.control.gamma_multiply(if theme.dark { 0.35 } else { 0.55 }),
    );

    let dot = theme.palette.text.gamma_multiply(if theme.dark { 0.20 } else { 0.16 });
    for (x, y) in map_points() {
        let position = egui::pos2(
            map.left() + map.width() * x,
            map.top() + map.height() * y,
        );
        painter.circle_filled(position, 0.95, dot);
    }

    markers(ui, app, map);

    let panel_width = (map.width() * 0.38).clamp(300.0, 340.0);
    let panel = egui::Rect::from_min_size(
        egui::pos2(map.left() + 18.0, map.bottom() - 16.0 - 150.0),
        Vec2::new(panel_width, 150.0),
    );
    ui.painter()
        .rect_filled(panel, CornerRadius::same(18), theme.palette.surface_strong);
    ui.painter().rect_stroke(
        panel,
        CornerRadius::same(18),
        Stroke::new(1.0, theme.palette.border),
        egui::StrokeKind::Inside,
    );
    // `new_child` keeps the page cursor below the card; `scope_builder` would
    // rewind it to the panel bottom and overlap the next section.
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(panel.shrink(16.0))
            .layout(Layout::top_down(Align::Min)),
    );
    {
        let ui = &mut panel_ui;
        {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(icon.center(), 19.0, theme.palette.control);
                paint_globe(ui.painter(), icon.center(), theme.palette.text_secondary);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(app.lang.tr("Выбранный сервер", "Selected server"))
                            .size(10.5)
                            .color(theme.palette.text_secondary),
                    );
                    let name = app
                        .status
                        .server_name
                        .clone()
                        .or_else(|| app.active_server().map(|row| row.name.clone()))
                        .unwrap_or_else(|| {
                            app.lang
                                .tr("Сервер не выбран", "No server selected")
                                .to_owned()
                        });
                    ui.label(
                        RichText::new(&name)
                            .size(16.0)
                            .color(theme.palette.text)
                            .family(display_family()),
                    );
                });
            });
            ui.add_space(8.0);
            let color = state_color(&theme, app.status.state);
            ui.horizontal(|ui| {
                widgets::dot(ui, color);
                ui.label(
                    RichText::new(app.status.state_label(app.lang))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
            });
            ui.add_space(10.0);
            connect_button(ui, app, actions, 42.0);
        }
    }
}

fn markers(ui: &mut Ui, app: &AppView, map: egui::Rect) {
    let theme = &app.theme;
    let center = egui::pos2(
        map.left() + map.width() * 0.535,
        map.top() + map.height() * 0.34,
    );
    let offsets: [(f32, f32); 6] = [
        (-24.0, -16.0),
        (-4.0, -34.0),
        (18.0, -20.0),
        (-32.0, 10.0),
        (4.0, 8.0),
        (26.0, 4.0),
    ];
    let rows: Vec<&ServerRow> = app.servers.iter().take(6).collect();
    for (index, (dx, dy)) in offsets.iter().enumerate() {
        let at = center + Vec2::new(*dx, *dy);
        ui.painter()
            .circle_filled(at, 13.0, Color32::from_rgb(238, 240, 246));
        ui.painter().circle_stroke(
            at,
            13.0,
            Stroke::new(1.0, Color32::from_black_alpha(40)),
        );
        let rect = egui::Rect::from_center_size(at, Vec2::new(17.0, 11.0));
        let name = rows
            .get(index)
            .map(|row| row.name.as_str())
            .unwrap_or("RU");
        flags::paint(ui, rect, name);
        if index < rows.len() {
            if let Some(row) = rows.get(index) {
                if app.status.server_name.as_deref() == Some(row.name.as_str()) {
                    ui.painter()
                        .circle_stroke(at, 15.5, Stroke::new(1.6, theme.palette.green));
                }
            }
        }
    }
    let pill = egui::Rect::from_center_size(
        center + Vec2::new(64.0, 44.0),
        Vec2::new(74.0, 24.0),
    );
    ui.painter()
        .rect_filled(pill, CornerRadius::same(12), theme.palette.control);
    ui.painter().rect_stroke(
        pill,
        CornerRadius::same(12),
        Stroke::new(1.0, theme.palette.border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        pill.center(),
        Align2::CENTER_CENTER,
        app.lang.tr("Вы здесь", "You are here"),
        egui::FontId::new(10.5, egui::FontFamily::Proportional),
        theme.palette.text_secondary,
    );
}

fn connect_button(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, height: f32) {
    let theme = &app.theme;
    let connecting = app.status.state == ConnState::Connecting;
    let connected = app.status.state == ConnState::Connected;
    let has_server = !app.servers.is_empty();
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
    let fill = if connecting {
        theme.palette.control
    } else if connected {
        Color32::from_rgb(236, 236, 240)
    } else if has_server {
        Color32::WHITE
    } else {
        theme.palette.control
    };
    let ink = if connected || has_server {
        Color32::from_rgb(12, 14, 20)
    } else {
        theme.palette.text
    };
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    let painter = ui.painter();
    let hovered = response.hovered() && !connecting;
    let fill = if hovered {
        fill.gamma_multiply(0.94)
    } else {
        fill
    };
    painter.rect_filled(rect, CornerRadius::same(13), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(
            1.0,
            if has_server {
                Color32::TRANSPARENT
            } else {
                theme.palette.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    let font = egui::FontId::new(14.5, egui::FontFamily::Proportional);
    let galley = painter.layout_no_wrap(label.to_owned(), font, ink);
    let show_icon = has_server;
    let icon_gap = if show_icon { 24.0 } else { 0.0 };
    let total = galley.size().x + icon_gap;
    let start = rect.center().x - total * 0.5;
    if show_icon {
        widgets::paint_glyph(
            painter,
            egui::pos2(start + 7.0, rect.center().y),
            Glyph::Power,
            ink,
        );
    }
    painter.galley(
        egui::pos2(start + icon_gap, rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
    if !connecting && response.clicked() {
        if !has_server {
            actions.push(Action::Navigate(Screen::Profiles));
        } else if !connected && !has_target {
            actions.push(Action::Navigate(Screen::Servers));
        } else {
            actions.push(Action::ToggleConnection);
        }
    }
}

fn connection_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        let color = state_color(theme, app.status.state);
        ui.horizontal(|ui| {
            widgets::dot(ui, color);
            ui.label(
                RichText::new(mode_label(app).to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(theme.palette.text_secondary)
                    .family(display_family()),
            );
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new(app.status.state_label(app.lang))
                .size(28.0)
                .color(theme.palette.text)
                .family(display_family()),
        );
        ui.add_space(2.0);
        let (hint, hint_color) = if let Some(error) = &app.status.error {
            (error.as_str(), theme.palette.red)
        } else if app.status.state == ConnState::Connected {
            (
                app.lang
                    .tr("Трафик идёт через Nimbo", "Traffic is flowing through Nimbo"),
                theme.palette.text_secondary,
            )
        } else {
            (
                app.lang.tr("Нажмите для подключения", "Tap to connect"),
                theme.palette.text_secondary,
            )
        };
        ui.label(RichText::new(hint).size(12.5).color(hint_color));
        ui.add_space(14.0);
        widgets::divider(ui, theme);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(icon.center(), 15.0, theme.palette.control);
            paint_globe(ui.painter(), icon.center(), theme.palette.text_secondary);
            ui.add_space(8.0);
            let name = app
                .status
                .server_name
                .clone()
                .or_else(|| app.active_server().map(|row| row.name.clone()))
                .unwrap_or_else(|| app.lang.tr("Сервер не выбран", "No server selected").into());
            ui.label(
                RichText::new(name)
                    .size(12.5)
                    .color(theme.palette.text),
            );
            if let Some(sub) = app.active_subscription() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&sub.name)
                        .size(11.5)
                        .color(theme.palette.text_secondary),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::ghost_icon_button(
                    ui,
                    theme,
                    Glyph::ChevronRight,
                    app.lang.tr("Выбрать сервер", "Choose a server"),
                )
                .clicked()
                {
                    actions.push(Action::Navigate(Screen::Servers));
                }
            });
        });
        ui.add_space(12.0);
        connect_button(ui, app, actions, 42.0);
    });
}

fn subscriptions_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    if app.subscriptions.is_empty() {
        widgets::card(ui, theme, |ui| {
            widgets::empty_state(
                ui,
                theme,
                app.lang.tr("Подписок пока нет", "No subscriptions yet"),
                app.lang.tr(
                    "Добавьте ссылку, чтобы получить список серверов.",
                    "Add a link to get your server list.",
                ),
            );
            ui.vertical_centered(|ui| {
                if widgets::primary_button(
                    ui,
                    theme,
                    app.lang.tr("Добавить подписку", "Add subscription"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::Navigate(Screen::Profiles));
                }
            });
        });
        return;
    }
    let subs = app.subscriptions.clone();
    for row in subs.iter().take(2) {
        subscription_card(ui, app, actions, row);
        ui.add_space(10.0);
    }
}

fn subscription_card(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    row: &SubscriptionRow,
) {
    let theme = &app.theme;
    let lang = app.lang;
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(icon, CornerRadius::same(11), theme.palette.control);
                paint_shield(ui.painter(), icon.center(), theme.palette.text);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&row.name)
                            .size(17.0)
                            .strong()
                            .color(theme.palette.text)
                            .family(display_family()),
                    );
                    ui.label(
                        RichText::new(lang.count(
                            row.servers,
                            ["сервер", "сервера", "серверов"],
                            "server",
                            "servers",
                        ))
                        .size(11.5)
                        .color(theme.palette.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::ghost_icon_button(
                        ui,
                        theme,
                        Glyph::ChevronRight,
                        lang.tr("Открыть", "Open"),
                    )
                    .clicked()
                    {
                        actions.push(Action::Navigate(Screen::Profiles));
                    }
                    ui.add_space(2.0);
                    if widgets::ghost_icon_button(
                        ui,
                        theme,
                        Glyph::Refresh,
                        lang.tr("Обновить", "Refresh"),
                    )
                    .clicked()
                    {
                        actions.push(Action::RefreshSub(row.url.clone()));
                    }
                });
            });
            ui.add_space(10.0);
            widgets::divider(ui, theme);
            ui.add_space(8.0);
            if let Some(used) = row.used_bytes {
                if let Some(total) = row.total_bytes.filter(|total| *total > 0) {
                    let fraction = (used as f32 / total as f32).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(ui.available_width())
                            .desired_height(5.0)
                            .fill(theme.palette.accent)
                            .corner_radius(3),
                    );
                    ui.add_space(5.0);
                    widgets::muted(
                        ui,
                        theme,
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
            if let Some(expire) = row.expire {
                if expire > 0 {
                    ui.add_space(4.0);
                    widgets::muted(
                        ui,
                        theme,
                        &format!(
                            "{}: {}",
                            lang.tr("Действует до", "Valid until"),
                            format::epoch_date(expire * 1000)
                        ),
                    );
                }
            }
        });
}

fn state_color(theme: &crate::theme::Theme, state: ConnState) -> Color32 {
    match state {
        ConnState::Connected => theme.palette.green,
        ConnState::Connecting => theme.palette.amber,
        ConnState::Error => theme.palette.red,
        ConnState::Disconnected => theme.palette.text_secondary,
    }
}

fn mode_label(app: &AppView) -> &'static str {
    match app.status.mode {
        nimbo_desktop_core::state::ConnectionMode::SystemProxy => {
            app.lang.tr("Прокси", "Proxy")
        }
        nimbo_desktop_core::state::ConnectionMode::Tun => "TUN",
        nimbo_desktop_core::state::ConnectionMode::Both => "TUN + PROXY",
    }
}

fn paint_globe(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    painter.circle_stroke(center, 7.5, stroke);
    painter.line_segment(
        [
            egui::pos2(center.x - 7.5, center.y),
            egui::pos2(center.x + 7.5, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - 7.5),
            egui::pos2(center.x, center.y + 7.5),
        ],
        stroke,
    );
    for offset in [-3.6_f32, 3.6] {
        let half = (7.5_f32.powi(2) - offset.powi(2)).sqrt();
        painter.line_segment(
            [
                egui::pos2(center.x - half, center.y + offset),
                egui::pos2(center.x + half, center.y + offset),
            ],
            stroke,
        );
    }
}

fn paint_shield(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    painter.add(egui::Shape::closed_line(
        vec![
            center + Vec2::new(0.0, -7.5),
            center + Vec2::new(6.5, -4.5),
            center + Vec2::new(5.5, 2.0),
            center + Vec2::new(0.0, 7.5),
            center + Vec2::new(-5.5, 2.0),
            center + Vec2::new(-6.5, -4.5),
        ],
        stroke,
    ));
    painter.circle_filled(center + Vec2::new(0.0, -1.0), 1.5, color);
}

/// Land cells of the dotted world map, normalised to the 0..1 rectangle.
fn map_points() -> &'static [(f32, f32)] {
    static POINTS: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    POINTS.get_or_init(|| {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(MAP_JSON) else {
            return Vec::new();
        };
        let Some(rows) = json.get("land").and_then(|value| value.as_array()) else {
            return Vec::new();
        };
        let mut points = Vec::new();
        for (row, line) in rows.iter().enumerate() {
            let Some(line) = line.as_str() else { continue };
            if row % 2 == 1 {
                continue;
            }
            for (index, ch) in line.chars().enumerate() {
                let Some(value) = ch.to_digit(16) else { continue };
                for bit in 0..4 {
                    if value & (1 << (3 - bit)) == 0 {
                        continue;
                    }
                    let col = index * 4 + bit;
                    if col % 2 == 1 {
                        continue;
                    }
                    points.push((
                        (col as f32 + 0.5) / 360.0,
                        (row as f32 + 0.5) / 136.0,
                    ));
                }
            }
        }
        points
    })
}
