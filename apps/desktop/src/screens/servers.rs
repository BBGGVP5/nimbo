//! Servers (React `/subscriptions/:url`, `Servers.tsx`): one subscription in a
//! page surface — back button, profile card with traffic / term / description,
//! then the server list with protocol and transport pills, selected mark,
//! latency badge and favourite heart.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::model::{Action, AppView, Screen, ServerRow, SubscriptionRow};
use crate::screens::profiles::{
    alpha, favorites, format_bytes, latency_label, layout, opened_servers, paint_flag, put,
    subscription_term, text, toggle_favorite,
};
use crate::screens::scroll_page;
use crate::theme;

const ICON_BACK: &str = "7f432072";
const ICON_SHIELD: &str = "b1d02b87";
const ICON_HEART: &str = "04cb8151";

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "servers", |ui| body(ui, app, actions));
}

/// The subscription to show: the one opened from Profiles, else the one with
/// the selected server, else the first.
fn current(ui: &Ui, app: &AppView) -> Option<SubscriptionRow> {
    let opened = opened_servers(ui.ctx());
    let by_url = opened.and_then(|url| app.subscriptions.iter().find(|row| row.url == url));
    let by_active = || {
        let active = app.servers.iter().find(|server| server.active)?;
        app.subscriptions
            .iter()
            .find(|row| row.name == active.subscription)
    };
    by_url
        .or_else(by_active)
        .or_else(|| app.active_subscription())
        .or_else(|| app.subscriptions.first())
        .cloned()
}

fn body(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let x0 = ui.min_rect().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    let viewport_bottom = ui.clip_rect().bottom();

    let Some(sub) = current(ui, app) else {
        not_found(ui, app, actions, x0, top, width);
        return;
    };
    let servers: Vec<ServerRow> = app
        .servers
        .iter()
        .filter(|server| server.subscription == sub.name)
        .cloned()
        .collect();

    // `.server-detail-page.page-surface`: surface, radius 18, 24 px inner padding
    // (+10 px scrollbar gutter on the right, like the browser).
    let row_h = if width - 78.0 < 540.0 { 88.0 } else { 62.0 };
    let list_h = 18.0 + servers.len() as f32 * row_h;
    let content_bottom = top + 342.0 + list_h + 24.0 + 1.0;
    let page_bottom = content_bottom.max(top + 720.0).max(viewport_bottom);
    let page = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, page_bottom));
    ui.painter().rect(
        page,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let ix = x0 + 25.0;
    let iw = width - 60.0;

    // Back button: 37 px, radius 12, chevron 16 + 13 px dim label.
    let label = lang.tr("Профили", "Profiles");
    let galley = layout(
        ui,
        label,
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let back = Rect::from_min_size(
        Pos2::new(ix, top + 25.0),
        Vec2::new(
            (1.0 + 12.0 + 16.0 + 8.0 + galley.size().x + 12.0 + 1.0).round(),
            37.0,
        ),
    );
    let back_response = ui
        .interact(back, ui.scope_id().with("servers-back"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let (back_fill, back_stroke) = if back_response.hovered() {
        (alpha(p.text, 0.06), theme::border_strong(theme))
    } else {
        (p.surface, p.border)
    };
    ui.painter().rect(
        back,
        CornerRadius::same(12),
        back_fill,
        Stroke::new(1.0, back_stroke),
        StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        ICON_BACK,
        Rect::from_min_size(
            Pos2::new(back.left() + 13.0, back.top() + 10.0),
            Vec2::splat(16.0),
        ),
        p.text_secondary,
    );
    put(
        ui,
        Pos2::new(back.left() + 37.0, back.top() + 9.0),
        18.85,
        galley,
    );
    if back_response.clicked() {
        actions.push(Action::Navigate(Screen::Profiles));
    }

    // Profile card.
    let card_top = top + 82.0;
    let card = Rect::from_min_size(Pos2::new(ix, card_top), Vec2::new(iw, 222.0));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let cx = ix + 17.0;
    let cw = iw - 34.0;
    let shield = Rect::from_min_size(Pos2::new(cx, card_top + 17.0), Vec2::splat(36.0));
    let shield_fill = if theme.dark {
        alpha(p.accent, 0.16)
    } else {
        alpha(p.accent, 0.12)
    };
    ui.painter()
        .rect_filled(shield, CornerRadius::same(12), shield_fill);
    crate::icons::paint(
        ui,
        ICON_SHIELD,
        Rect::from_center_size(shield.center(), Vec2::splat(20.0)),
        p.accent_ice,
    );
    let strong = if theme.dark { Color32::WHITE } else { p.text };
    let name = text(
        ui,
        cx + 48.0,
        card_top + 21.0,
        28.0,
        &sub.name,
        theme::sans(18.0, 700),
        strong,
        0.0,
        cw - 100.0,
    );
    let count = servers.len().to_string();
    let count_galley = layout(
        ui,
        &count,
        theme::sans(12.0, 700),
        p.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let pill = Rect::from_min_size(
        Pos2::new(name.right() + 8.0, card_top + 25.0),
        Vec2::new(count_galley.size().x + 20.0, 20.0),
    );
    ui.painter()
        .rect_filled(pill, CornerRadius::same(10), Color32::from_white_alpha(20));
    put(
        ui,
        Pos2::new(pill.left() + 10.0, pill.top() + 2.0),
        16.0,
        count_galley,
    );

    let used = sub.used_bytes.unwrap_or(0);
    let traffic = match sub.total_bytes {
        Some(total) if total > 0 => format!("{} / {}", format_bytes(used), format_bytes(total)),
        _ => format!("{} / ∞", format_bytes(used)),
    };
    let term = subscription_term(sub.expire, lang);
    let stat_w = (cw - 8.0) / 2.0;
    for (index, (label, value)) in [
        (lang.tr("Трафик", "Traffic"), traffic),
        (lang.tr("Истекает", "Expires"), term),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            Pos2::new(cx + index as f32 * (stat_w + 8.0), card_top + 65.0),
            Vec2::new(stat_w, 50.0),
        );
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            p.surface,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        text(
            ui,
            rect.left() + 13.0,
            rect.top() + 9.0,
            12.0,
            &label.to_uppercase(),
            theme::sans(9.0, 400),
            p.text_secondary,
            0.45,
            stat_w - 26.0,
        );
        text(
            ui,
            rect.left() + 13.0,
            rect.top() + 25.0,
            16.0,
            &value,
            theme::sans(12.0, 600),
            p.text_secondary,
            0.0,
            stat_w - 26.0,
        );
    }

    // Description panel (the view model carries no provider description yet).
    let desc = Rect::from_min_size(Pos2::new(cx, card_top + 127.0), Vec2::new(cw, 66.0));
    let desc_fill = if theme.dark {
        alpha(p.accent, 0.10)
    } else {
        alpha(p.accent, 0.08)
    };
    ui.painter().rect(
        desc,
        CornerRadius::same(12),
        desc_fill,
        Stroke::new(1.0, theme::border_strong(theme)),
        StrokeKind::Inside,
    );
    text(
        ui,
        desc.left() + 13.0,
        desc.top() + 13.0,
        13.05,
        &lang.tr("Описание", "Description").to_uppercase(),
        theme::sans(9.0, 400),
        p.text_secondary,
        0.45,
        cw - 26.0,
    );
    text(
        ui,
        desc.left() + 13.0,
        desc.top() + 30.0,
        22.75,
        lang.tr(
            "Описание не получено из подписки",
            "No description received from subscription",
        ),
        theme::sans(14.0, 400),
        p.text_secondary,
        0.0,
        cw - 26.0,
    );

    // "3 СЕРВЕРОВ" caption and the list panel.
    let caption = format!("{} {}", servers.len(), lang.tr("серверов", "servers")).to_uppercase();
    text(
        ui,
        ix + 4.0,
        card_top + 238.0,
        14.5,
        &caption,
        theme::sans(10.0, 400),
        p.text_secondary,
        0.5,
        iw - 8.0,
    );
    let list_top = card_top + 260.0;
    let list = Rect::from_min_size(Pos2::new(ix, list_top), Vec2::new(iw, list_h));
    ui.painter().rect(
        list,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let rows = Rect::from_min_size(
        Pos2::new(ix + 9.0, list_top + 9.0),
        Vec2::new(iw - 18.0, list_h - 18.0),
    );
    ui.painter()
        .rect_filled(rows, CornerRadius::ZERO, Color32::from_white_alpha(5));
    let favorites = favorites(ui.ctx());
    for (index, server) in servers.iter().enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(rows.left(), rows.top() + index as f32 * row_h),
            Vec2::new(rows.width(), row_h),
        );
        server_row(
            ui,
            app,
            actions,
            server,
            favorites.contains(&server.id),
            rect,
        );
    }

    ui.allocate_rect(
        Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, page_bottom)),
        Sense::hover(),
    );
}

fn server_row(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    server: &ServerRow,
    favorite: bool,
    rect: Rect,
) {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let response = ui
        .interact(
            rect,
            ui.scope_id().with(("detail-row", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let active = server.active;
    if active {
        // Green 9 % tint, 4 px accent bar and a 2 px accent ring, radius 10.
        let green = if theme.dark {
            Color32::from_rgb(67, 217, 138)
        } else {
            Color32::from_rgb(24, 154, 94)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), alpha(green, 0.09));
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(2.0, p.accent),
            StrokeKind::Inside,
        );
        let bar = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 5.0, rect.bottom()));
        ui.painter().rect_filled(
            bar,
            CornerRadius {
                nw: 10,
                sw: 10,
                ne: 0,
                se: 0,
            },
            p.accent,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), alpha(p.text, 0.04));
    }

    // Flag tile: 36 px, radius 11, faint gradient, 26×19 flag.
    let logo = Rect::from_min_size(
        Pos2::new(rect.left() + 15.0, rect.top() + 13.0),
        Vec2::splat(36.0),
    );
    if !active {
        ui.painter()
            .rect_filled(logo, CornerRadius::same(11), alpha(p.text, 0.035));
    }
    paint_flag(
        ui,
        Rect::from_center_size(logo.center(), Vec2::new(26.0, 19.0)),
        &server.name,
        4,
        p.text_secondary,
    );
    if favorite {
        let mark =
            Rect::from_center_size(logo.right_bottom() - Vec2::splat(6.0), Vec2::splat(18.0));
        ui.painter().circle(
            mark.center(),
            9.0,
            Color32::from_rgb(0xff, 0x69, 0x78),
            Stroke::new(2.0, p.surface),
        );
        crate::icons::paint(
            ui,
            ICON_HEART,
            Rect::from_center_size(mark.center(), Vec2::splat(10.0)),
            Color32::WHITE,
        );
    }

    // Right-hand actions, laid out from the heart button leftwards.
    let heart = Rect::from_min_size(
        Pos2::new(
            rect.left() + 839.0_f32.min(rect.width() - 43.0),
            rect.top() + 15.0,
        ),
        Vec2::splat(32.0),
    );
    let heart_response = ui
        .interact(
            heart,
            ui.scope_id().with(("detail-heart", &server.id)),
            Sense::click(),
        )
        .on_hover_text(if favorite {
            lang.tr("Убрать из избранного", "Remove from favorites")
        } else {
            lang.tr("В избранное", "Add to favorites")
        });
    if response.hovered() || heart_response.hovered() || favorite {
        ui.painter().rect(
            heart,
            CornerRadius::same(10),
            alpha(p.text, 0.04),
            Stroke::new(1.0, theme::border_strong(theme)),
            StrokeKind::Inside,
        );
        crate::icons::paint(
            ui,
            ICON_HEART,
            Rect::from_center_size(heart.center(), Vec2::splat(17.0)),
            if favorite {
                Color32::from_rgb(0xff, 0x69, 0x78)
            } else {
                p.text_secondary
            },
        );
    }
    if heart_response.clicked() {
        toggle_favorite(ui.ctx(), &server.id);
    }

    let transport = app
        .server_transports
        .get(&server.id)
        .filter(|value| !value.is_empty())
        .map(|value| value.replacen(" · ", " • ", 1).to_uppercase());
    let pill_text = if theme.dark { p.accent_ice } else { p.text };
    let proto_text = if theme.dark {
        p.accent_ice
    } else {
        Color32::from_gray(72)
    };
    let narrow_row = rect.height() > 70.0;
    if narrow_row {
        let title_color = if theme.dark { Color32::WHITE } else { p.text };
        let title_left = rect.left() + 67.0;
        text(
            ui,
            title_left,
            rect.top() + 20.0,
            18.0,
            &server.name,
            theme::sans(15.0, 760),
            title_color,
            0.0,
            (heart.left() - title_left - 8.0).max(40.0),
        );
        let mut px = title_left;
        let py = rect.top() + 56.0;
        for (value, color) in [
            (Some(server.protocol.to_uppercase()), proto_text),
            (transport, pill_text),
        ] {
            let Some(value) = value else { continue };
            let galley = layout(
                ui,
                &value,
                egui::FontId::monospace(9.5),
                color,
                0.855,
                f32::INFINITY,
            );
            let w = galley.size().x + 18.0;
            if px + w > rect.right() - 12.0 {
                continue;
            }
            let pill = Rect::from_min_max(Pos2::new(px, py - 10.0), Pos2::new(px + w, py + 10.0));
            ui.painter().rect(
                pill,
                CornerRadius::same(4),
                alpha(p.text, 0.04),
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            put(ui, Pos2::new(pill.left() + 9.0, py - 5.5), 11.0, galley);
            px = pill.right() + 6.0;
        }
        if active {
            let galley = layout(
                ui,
                lang.tr("Выбрано", "Selected"),
                theme::sans(10.5, 600),
                if theme.dark { p.accent_ice } else { p.text },
                -0.105,
                f32::INFINITY,
            );
            let w = 1.0 + 8.0 + 8.0 + 4.0 + galley.size().x + 8.0 + 1.0;
            if px + w <= rect.right() - 12.0 {
                let pill =
                    Rect::from_min_max(Pos2::new(px, py - 10.0), Pos2::new(px + w, py + 10.0));
                ui.painter().rect_stroke(
                    pill,
                    CornerRadius::same(6),
                    Stroke::new(1.0, alpha(p.accent, 0.5)),
                    StrokeKind::Inside,
                );
                let dot = Pos2::new(pill.left() + 13.0, py);
                ui.painter().circle_filled(dot, 4.0, alpha(p.accent, 0.3));
                ui.painter().circle_filled(dot, 2.0, p.accent);
                put(ui, Pos2::new(pill.left() + 21.0, py - 5.25), 10.5, galley);
                px = pill.right() + 6.0;
            }
        }
        let latency = latency_label(server.ping_ms);
        match server.ping_ms {
            Some(ping) => {
                let (bg, fg) = if ping < 100 {
                    (
                        Color32::from_rgba_unmultiplied(76, 217, 100, 41),
                        Color32::from_rgb(0x7b, 0xe0, 0x84),
                    )
                } else if ping < 300 {
                    (
                        Color32::from_rgba_unmultiplied(245, 192, 64, 41),
                        Color32::from_rgb(0xf5, 0xc0, 0x40),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(239, 83, 80, 46),
                        Color32::from_rgb(0xff, 0x80, 0x80),
                    )
                };
                let galley = layout(
                    ui,
                    &latency,
                    egui::FontId::monospace(11.0),
                    fg,
                    0.0,
                    f32::INFINITY,
                );
                let w = galley.size().x + 16.0;
                if px + w <= rect.right() - 12.0 {
                    let badge =
                        Rect::from_min_max(Pos2::new(px, py - 13.0), Pos2::new(px + w, py + 13.0));
                    ui.painter().rect_filled(badge, CornerRadius::same(13), bg);
                    put(
                        ui,
                        Pos2::new(badge.center().x - galley.size().x / 2.0, py - 8.0),
                        16.0,
                        galley,
                    );
                }
            }
            None => {
                let galley = layout(
                    ui,
                    &latency,
                    theme::sans(11.0, 400),
                    p.text,
                    0.0,
                    f32::INFINITY,
                );
                put(ui, Pos2::new(px + 4.0, py - 8.0), 16.0, galley);
            }
        }
    } else {
        let mid = rect.top() + 31.0;
        let mut right = heart.left() - 12.0;
        let latency = latency_label(server.ping_ms);
        match server.ping_ms {
            Some(ping) => {
                let (bg, fg) = if ping < 100 {
                    (
                        Color32::from_rgba_unmultiplied(76, 217, 100, 41),
                        Color32::from_rgb(0x7b, 0xe0, 0x84),
                    )
                } else if ping < 300 {
                    (
                        Color32::from_rgba_unmultiplied(245, 192, 64, 41),
                        Color32::from_rgb(0xf5, 0xc0, 0x40),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(239, 83, 80, 46),
                        Color32::from_rgb(0xff, 0x80, 0x80),
                    )
                };
                let galley = layout(
                    ui,
                    &latency,
                    egui::FontId::monospace(11.0),
                    fg,
                    0.0,
                    f32::INFINITY,
                );
                let w = galley.size().x.max(70.0 - 16.0) + 16.0;
                let badge = Rect::from_min_max(
                    Pos2::new(right - w, mid - 13.0),
                    Pos2::new(right, mid + 13.0),
                );
                ui.painter().rect_filled(badge, CornerRadius::same(13), bg);
                put(
                    ui,
                    Pos2::new(badge.center().x - galley.size().x / 2.0, mid - 8.0),
                    16.0,
                    galley,
                );
                right = badge.left() - 8.0;
            }
            None => {
                let galley = layout(
                    ui,
                    &latency,
                    theme::sans(11.0, 400),
                    p.text,
                    0.0,
                    f32::INFINITY,
                );
                let x = right - galley.size().x;
                put(ui, Pos2::new(x, mid - 8.0), 16.0, galley);
                right = x - 8.0;
            }
        }
        if active {
            let galley = layout(
                ui,
                lang.tr("Выбрано", "Selected"),
                theme::sans(10.5, 600),
                if theme.dark { p.accent_ice } else { p.text },
                -0.105,
                f32::INFINITY,
            );
            let w = 1.0 + 8.0 + 8.0 + 4.0 + galley.size().x + 8.0 + 1.0;
            let pill = Rect::from_min_max(
                Pos2::new(right - w, mid - 10.0),
                Pos2::new(right, mid + 10.0),
            );
            ui.painter().rect_stroke(
                pill,
                CornerRadius::same(6),
                Stroke::new(1.0, alpha(p.accent, 0.5)),
                StrokeKind::Inside,
            );
            let dot = Pos2::new(pill.left() + 13.0, mid);
            ui.painter().circle_filled(dot, 4.0, alpha(p.accent, 0.3));
            ui.painter().circle_filled(dot, 2.0, p.accent);
            put(ui, Pos2::new(pill.left() + 21.0, mid - 5.25), 10.5, galley);
            right = pill.left() - 8.0;
        }
        for (value, color) in [
            (transport, pill_text),
            (Some(server.protocol.to_uppercase()), proto_text),
        ] {
            let Some(value) = value else { continue };
            let galley = layout(
                ui,
                &value,
                egui::FontId::monospace(9.5),
                color,
                0.855,
                f32::INFINITY,
            );
            let w = galley.size().x + 18.0;
            let pill = Rect::from_min_max(
                Pos2::new(right - w, mid - 10.0),
                Pos2::new(right, mid + 10.0),
            );
            ui.painter().rect(
                pill,
                CornerRadius::same(4),
                alpha(p.text, 0.04),
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            put(ui, Pos2::new(pill.left() + 9.0, mid - 5.5), 11.0, galley);
            right = pill.left() - 8.0;
        }

        let title_color = if theme.dark { Color32::WHITE } else { p.text };
        let title_left = rect.left() + 67.0;
        text(
            ui,
            title_left,
            rect.top() + 22.0,
            18.0,
            &server.name,
            theme::sans(15.0, 760),
            title_color,
            0.0,
            (right - title_left - 4.0).max(40.0),
        );
    }

    if response.secondary_clicked() {
        actions.push(Action::SelectServer(server.id.clone()));
    } else if response.clicked() && !heart_response.clicked() {
        actions.push(Action::ConnectServer(server.id.clone()));
    }
}

fn not_found(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, x0: f32, top: f32, width: f32) {
    let p = app.theme.palette;
    let lang = app.lang;
    let page = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(width, 160.0));
    ui.painter().rect(
        page,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    crate::screens::profiles::centered_text(
        ui,
        Pos2::new(page.center().x, top + 56.0),
        lang.tr("Подписка не найдена", "Subscription not found"),
        theme::sans(14.0, 400),
        p.text_secondary,
    );
    let back = Rect::from_center_size(
        Pos2::new(page.center().x, top + 96.0),
        Vec2::new(120.0, 28.0),
    );
    let response = ui
        .interact(
            back,
            ui.scope_id().with("servers-missing-back"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    crate::screens::profiles::centered_text(
        ui,
        back.center(),
        &format!("← {}", lang.tr("Профили", "Profiles")),
        theme::sans(14.0, 400),
        p.accent,
    );
    if response.clicked() {
        actions.push(Action::Navigate(Screen::Profiles));
    }
    ui.allocate_rect(page, Sense::hover());
}
