//! Profiles (React `/subscriptions`, Signal style): page head with favourite
//! filter and add button, server search, one `.signal-profile` card per
//! subscription with summary, quota, footer and the parity server list.
//!
//! Geometry follows `tools/design-parity/react-styles/*-subscriptions.json`;
//! the small painting kit at the bottom is shared with `servers` and `mihomo`.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, FontId, Galley, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextFormat, Ui, Vec2,
};

use crate::flags;
use crate::i18n::{ru_plural, Lang};
use crate::model::{Action, AppView, Busy, Screen, ServerRow, SubscriptionRow};
use crate::screens::routing::mix;
use crate::screens::scroll_page;
use crate::theme::{self, Theme};

const ICON_STAR: &str = "7847e0d3";
const ICON_PLUS: &str = "ff0d4ca1";
const ICON_SEARCH: &str = "bd3a8118";
const ICON_CHEVRON_UP: &str = "9831e5ae";
const ICON_CHEVRON_DOWN: &str = "afc507b6";
const ICON_INFO: &str = "1c431442";
const ICON_DOTS: &str = "8ade2b03";
const ICON_TRAFFIC: &str = "7e3d206a";
const ICON_CALENDAR: &str = "8a419622";
const ICON_PING: &str = "d62e2263";
const ICON_REFRESH: &str = "85cd5bc3";
const ICON_BOLT: &str = "e0dd9845";
const ICON_SERVER_STAR: &str = "e0ccecbd";

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "profiles", |ui| body(ui, app, actions));
    sub_dialogs(ui, app, actions);
}

fn body(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let p = theme.palette;
    let x0 = ui.min_rect().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    let favorites = favorites(ui.ctx());
    let fav_only_id = egui::Id::unique("profiles-favorites-only");
    let fav_only = ui
        .ctx()
        .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(fav_only_id));

    // `.page-title` + `.page-subtitle` (constant plural words, like React).
    let servers_total: usize = app.subscriptions.iter().map(|row| row.servers).sum();
    text(
        ui,
        x0,
        top,
        35.0,
        lang.tr("Профили", "Profiles"),
        theme::display(28.0, 650),
        p.text,
        -0.98,
        width,
    );
    let subtitle = format!(
        "{servers_total} {} · {} {}",
        lang.tr("серверов", "servers"),
        app.subscriptions.len(),
        lang.tr("подписок", "subscriptions")
    );
    text(
        ui,
        x0,
        top + 43.0,
        17.4,
        &subtitle,
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        width,
    );

    // Header icon buttons: 48 px, radius 12, text 4 % fill, strong border.
    let head_fill = alpha(p.text, 0.04);
    let head_stroke = theme::border_strong(&theme);
    let plus = Rect::from_min_size(Pos2::new(x0 + width - 48.0, top), Vec2::splat(48.0));
    let star = plus.translate(Vec2::new(-60.0, 0.0));
    let star_fill = if fav_only {
        alpha(p.text, 0.12)
    } else {
        head_fill
    };
    if icon_button(
        ui,
        "profiles-fav",
        star,
        ICON_STAR,
        20.0,
        p.text_secondary,
        star_fill,
        head_stroke,
        12,
    )
    .on_hover_text(if fav_only {
        lang.tr("Показать все", "Show all")
    } else {
        lang.tr("Избранное", "Favorites")
    })
    .clicked()
    {
        ui.ctx()
            .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(fav_only_id) = !fav_only);
    }
    if icon_button(
        ui,
        "profiles-add",
        plus,
        ICON_PLUS,
        24.0,
        p.text_secondary,
        head_fill,
        head_stroke,
        12,
    )
    .on_hover_text(lang.tr("Добавить", "Add"))
    .clicked()
    {
        app.show_add_sub = !app.show_add_sub;
    }
    let mut y = top + 60.0 + 28.0;

    if app.show_add_sub {
        y = add_form(ui, app, actions, x0, y, width) + 16.0;
    }

    if app.subscriptions.is_empty() {
        empty_profiles(ui, app, x0, y, width);
        return;
    }

    // `.dark-input` search: 44 px, radius 10, translucent fill, icon at 16 px.
    let search = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(width, 44.0));
    let search_fill = if theme.dark {
        Color32::from_black_alpha(66)
    } else {
        Color32::from_rgba_unmultiplied(12, 16, 26, 10)
    };
    ui.painter().rect(
        search,
        CornerRadius::same(10),
        search_fill,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        ICON_SEARCH,
        Rect::from_min_size(Pos2::new(x0 + 16.0, y + 12.0), Vec2::splat(20.0)),
        p.text_secondary,
    );
    let hint = lang.tr("Поиск серверов...", "Search servers...");
    text_input(
        ui,
        Rect::from_min_max(
            Pos2::new(x0 + 48.0, y + 1.0),
            Pos2::new(x0 + width - 48.0, y + 43.0),
        ),
        &mut app.search,
        hint,
        theme::sans(14.0, 400),
        &theme,
    );
    if !app.search.is_empty() {
        let clear =
            Rect::from_center_size(Pos2::new(x0 + width - 28.0, y + 22.0), Vec2::splat(32.0));
        let response = ui.interact(
            clear,
            ui.scope_id().with("profiles-search-clear"),
            Sense::click(),
        );
        if response.hovered() {
            ui.painter()
                .rect_filled(clear, CornerRadius::same(8), alpha(p.text, 0.06));
        }
        paint_cross(ui, clear.center(), 5.0, p.text_secondary);
        if response.clicked() {
            app.search.clear();
        }
    }
    y += 44.0 + 27.0;

    let needle = app.search.trim().to_lowercase();
    let subs = app.subscriptions.clone();
    let mut drawn = 0;
    for sub in &subs {
        let mut servers: Vec<ServerRow> = app
            .servers
            .iter()
            .filter(|server| server.subscription == sub.name)
            .cloned()
            .collect();
        if fav_only {
            servers.retain(|server| favorites.contains(&server.id));
            if servers.is_empty() {
                continue;
            }
        }
        let all_count = servers.len();
        if !needle.is_empty() {
            servers.retain(|server| {
                format!("{} {}", server.name, server.protocol)
                    .to_lowercase()
                    .contains(&needle)
            });
            if servers.is_empty() {
                continue;
            }
        }
        if drawn > 0 {
            y += 16.0;
        }
        y = profile_card(
            ui, app, actions, sub, &servers, all_count, &needle, &favorites, x0, y, width,
        );
        drawn += 1;
    }
    ui.allocate_rect(
        Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, y + 24.0)),
        Sense::hover(),
    );
}

#[allow(clippy::too_many_arguments)]
fn profile_card(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    sub: &SubscriptionRow,
    servers: &[ServerRow],
    all_count: usize,
    needle: &str,
    favorites: &HashSet<String>,
    x0: f32,
    top: f32,
    width: f32,
) -> f32 {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let collapsed_id = egui::Id::unique(("profile-collapsed", &sub.url));
    let collapsed = ui
        .ctx()
        .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(collapsed_id));
    let ix = x0 + 17.0;
    let iw = width - 34.0;

    // Height first, so the card background goes under its content.
    let rows_h = if collapsed {
        0.0
    } else {
        let auto = if needle.is_empty() { 62.0 + 4.0 } else { 0.0 };
        let list = if servers.is_empty() {
            51.0
        } else {
            servers.len() as f32 * 78.0
        };
        14.0 + 13.0 + auto + list
    };
    let has_quota = matches!(sub.total_bytes, Some(total) if total > 0) && sub.used_bytes.is_some();
    // Summary at +79; quota 2 px with 14 / 10 px margins; footer after it.
    let footer_top = top + 79.0 + if has_quota { 42.0 } else { 30.0 };
    let bottom = footer_top + 55.0 + rows_h + 17.0;
    let card = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, bottom));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );

    // Whole-tile click toggles (React: non-interactive tile content discloses).
    let tile = ui.interact(
        card,
        ui.scope_id().with(("profile-card", &sub.url)),
        Sense::click(),
    );

    // Head: logo, name + server count, disclosure / info / menu buttons.
    let head_top = top + 17.0;
    let logo = Rect::from_min_size(Pos2::new(ix, head_top + 5.0), Vec2::splat(38.0));
    ui.painter().rect(
        logo,
        CornerRadius::same(12),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let initials: String = sub.name.chars().take(2).collect::<String>().to_uppercase();
    centered_text(ui, logo.center(), &initials, theme::sans(12.0, 800), p.text);
    let name_w = iw - 50.0 - 150.0;
    text(
        ui,
        ix + 50.0,
        head_top + 4.0,
        19.6,
        &sub.name,
        theme::sans(14.0, 600),
        p.text,
        -0.14,
        name_w,
    );
    let meta = if lang.is_ru() {
        format!(
            "{} {}",
            all_count,
            ru_plural(all_count as u64, "сервер", "сервера", "серверов")
        )
    } else {
        format!(
            "{all_count} {}",
            if all_count == 1 { "server" } else { "servers" }
        )
    };
    text(
        ui,
        ix + 50.0,
        head_top + 27.0,
        15.95,
        &meta,
        FontId::monospace(11.0),
        p.text_secondary,
        0.0,
        name_w,
    );

    let btn = |offset: f32| {
        Rect::from_min_size(
            Pos2::new(ix + iw - offset, head_top + 2.0),
            Vec2::splat(44.0),
        )
    };
    let toggle = icon_button(
        ui,
        ("profile-toggle", &sub.url),
        btn(144.0),
        if collapsed {
            ICON_CHEVRON_DOWN
        } else {
            ICON_CHEVRON_UP
        },
        18.0,
        p.text_secondary,
        Color32::TRANSPARENT,
        p.border,
        12,
    )
    .on_hover_text(if collapsed {
        lang.tr("Раскрыть", "Expand")
    } else {
        lang.tr("Свернуть", "Collapse")
    });
    let info = icon_button(
        ui,
        ("profile-info", &sub.url),
        btn(94.0),
        ICON_INFO,
        18.0,
        p.text_secondary,
        Color32::TRANSPARENT,
        p.border,
        12,
    )
    .on_hover_text(lang.tr("Описание", "Description"));
    if info.clicked() {
        open_servers(ui.ctx(), &sub.url);
        actions.push(Action::Navigate(Screen::Servers));
    }
    let menu = icon_button(
        ui,
        ("profile-menu", &sub.url),
        btn(44.0),
        ICON_DOTS,
        18.0,
        p.text_secondary,
        Color32::TRANSPARENT,
        p.border,
        12,
    )
    .on_hover_text(lang.tr("Меню подписки", "Subscription menu"));
    egui::Popup::menu(&menu).show(|ui| {
        ui.set_min_width(200.0);
        let home_label = if sub.show_on_home {
            lang.tr("Скрыть с главной", "Hide from Home")
        } else {
            lang.tr("Показывать на главной", "Show on Home")
        };
        if ui.button(home_label).clicked() {
            actions.push(Action::SetSubHome(sub.url.clone(), !sub.show_on_home));
        }
        if ui
            .button(lang.tr("Серверы и описание", "Servers and description"))
            .clicked()
        {
            open_servers(ui.ctx(), &sub.url);
            actions.push(Action::Navigate(Screen::Servers));
        }
        if ui
            .button(lang.tr("Настройки подписки", "Subscription settings"))
            .clicked()
        {
            app.extras.sub_settings = Some(crate::model::SubSettingsDraft {
                url: sub.url.clone(),
                name: sub.name.clone(),
                show_on_home: sub.show_on_home,
                interval_minutes: sub.interval_minutes.unwrap_or(60),
            });
        }
        if ui.button(lang.tr("Информация", "Information")).clicked() {
            app.extras.sub_info = Some(sub.url.clone());
        }
        if ui.button(lang.tr("Переместить выше", "Move up")).clicked() {
            actions.push(Action::MoveSub(sub.url.clone(), -1));
        }
        if ui
            .button(lang.tr("Переместить ниже", "Move down"))
            .clicked()
        {
            actions.push(Action::MoveSub(sub.url.clone(), 1));
        }
        if ui
            .button(egui::RichText::new(lang.tr("Удалить", "Delete")).color(p.red))
            .clicked()
        {
            actions.push(Action::AskRemoveSub(sub.url.clone()));
        }
    });

    // Summary: remaining / total traffic and term, 11 px dim with 13 px icons.
    let summary_top = head_top + 48.0 + 14.0;
    let info_known = sub.used_bytes.is_some() || sub.total_bytes.is_some() || sub.expire.is_some();
    let traffic = if !info_known {
        "—".to_owned()
    } else {
        match sub.total_bytes {
            Some(total) if total > 0 => format!(
                "{} / {}",
                format_bytes(total.saturating_sub(sub.used_bytes.unwrap_or(0))),
                format_bytes(total)
            ),
            _ => "∞".to_owned(),
        }
    };
    let term = if !info_known {
        "—".to_owned()
    } else {
        subscription_term(sub.expire, lang)
    };
    let mut sx = ix;
    for (icon, label) in [(ICON_TRAFFIC, traffic), (ICON_CALENDAR, term)] {
        crate::icons::paint(
            ui,
            icon,
            Rect::from_min_size(Pos2::new(sx, summary_top + 1.0), Vec2::splat(13.0)),
            p.text_secondary,
        );
        let r = text(
            ui,
            sx + 18.0,
            summary_top,
            15.95,
            &label,
            theme::sans(11.0, 400),
            p.text_secondary,
            0.0,
            iw,
        );
        sx = r.right() + 18.0;
    }

    if let (true, Some(total), Some(used)) = (has_quota, sub.total_bytes, sub.used_bytes) {
        let quota = Rect::from_min_size(Pos2::new(ix, summary_top + 30.0), Vec2::new(iw, 2.0));
        ui.painter()
            .rect_filled(quota, CornerRadius::ZERO, p.border);
        let fraction = (used as f32 / total as f32).clamp(0.0, 1.0);
        ui.painter().rect_filled(
            Rect::from_min_size(quota.min, Vec2::new(iw * fraction, 2.0)),
            CornerRadius::ZERO,
            p.text_secondary,
        );
    }

    // Footer: hairline, Ping / Refresh small ghost buttons, fetched-at stamp.
    hline(ui, ix, ix + iw, footer_top, p.border);
    let pinging = app.busy == Some(Busy::Ping);
    let ping = small_button(
        ui,
        ("profile-ping", &sub.url),
        ix,
        footer_top + 11.0,
        ICON_PING,
        if pinging {
            lang.tr("Отмена", "Cancel")
        } else {
            lang.tr("Пинг", "Ping")
        },
        &theme,
        true,
    );
    if ping.clicked() && !servers.is_empty() {
        actions.push(Action::PingAll);
    }
    let refreshing = app.busy == Some(Busy::Subscription);
    let refresh = small_button(
        ui,
        ("profile-refresh", &sub.url),
        ping.rect.right() + 8.0,
        footer_top + 11.0,
        ICON_REFRESH,
        lang.tr("Обновить", "Refresh"),
        &theme,
        !refreshing,
    );
    if refresh
        .on_hover_text(lang.tr("Обновить подписку", "Refresh subscription"))
        .clicked()
    {
        actions.push(Action::RefreshSub(sub.url.clone()));
    }
    let stamp = fetched_label(sub.fetched_at_ms, lang);
    text_right(
        ui,
        ix + iw,
        footer_top + 25.0,
        14.5,
        &stamp,
        theme::sans(10.0, 400),
        p.text_secondary,
    );

    if !collapsed {
        let list_top = footer_top + 55.0 + 14.0;
        hline(ui, ix, ix + iw, list_top, p.border);
        let mut ry = list_top + 13.0;
        if needle.is_empty() {
            auto_row(
                ui,
                app,
                actions,
                &sub.url,
                servers,
                Rect::from_min_size(Pos2::new(ix, ry), Vec2::new(iw, 62.0)),
            );
            ry += 66.0;
        }
        if servers.is_empty() {
            text(
                ui,
                ix + 16.0,
                ry + 16.0,
                18.85,
                lang.tr("Серверов пока нет", "No servers yet"),
                theme::sans(13.0, 400),
                p.text_secondary,
                0.0,
                iw,
            );
        }
        for server in servers {
            server_row(
                ui,
                app,
                actions,
                server,
                favorites,
                Rect::from_min_size(Pos2::new(ix, ry), Vec2::new(iw, 78.0)),
            );
            ry += 78.0;
        }
    }

    if tile.clicked() {
        ui.ctx()
            .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(collapsed_id) = !collapsed);
    }
    if toggle.clicked() {
        ui.ctx()
            .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(collapsed_id) = !collapsed);
    }
    bottom
}

/// `.server-profile-row-auto`: the "Auto — working route" line of a profile.
fn auto_row(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    sub_url: &str,
    servers: &[ServerRow],
    rect: Rect,
) {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let can_auto = servers.len() >= 2;
    let searching = app.extras.auto_searching.as_deref() == Some(sub_url);
    let response = if can_auto && !searching {
        ui.interact(
            rect,
            ui.scope_id().with(("profile-auto", sub_url)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ui.interact(
            rect,
            ui.scope_id().with(("profile-auto", sub_url)),
            Sense::hover(),
        )
    };
    let opacity = if can_auto { 1.0 } else { 0.62 };
    let fade = |c: Color32| c.gamma_multiply(opacity);
    let fill = if can_auto && response.hovered() {
        mix(p.text, p.surface_strong, 0.05)
    } else {
        fade(p.surface_strong)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    if response.clicked() && can_auto && !searching {
        actions.push(Action::ConnectAuto(sub_url.to_owned()));
    }
    let logo = Rect::from_min_size(rect.min + Vec2::new(12.0, 12.0), Vec2::splat(38.0));
    ui.painter()
        .rect_filled(logo, CornerRadius::same(11), fade(alpha(p.accent, 0.12)));
    crate::icons::paint(
        ui,
        ICON_BOLT,
        Rect::from_center_size(logo.center(), Vec2::splat(20.0)),
        fade(p.accent_ice),
    );
    let title_color = if theme.dark { p.accent_ice } else { p.text };
    let tx = rect.left() + 64.0;
    let tw = rect.width() - 76.0;
    text(
        ui,
        tx,
        rect.top() + 12.0,
        16.8,
        lang.tr("Авто — рабочий маршрут", "Auto — working route"),
        theme::sans(14.0, 760),
        fade(title_color),
        0.0,
        tw,
    );
    let active = servers.iter().find(|server| server.active);
    let subtitle = if !can_auto {
        lang.tr(
            "Для Авто нужны минимум два сервера в подписке",
            "Auto needs at least two servers in this subscription",
        )
        .to_owned()
    } else if let Some((server, ping)) =
        active.and_then(|server| server.ping_ms.map(|ping| (server, ping)))
    {
        let number = latency_number(ping);
        if lang.is_ru() {
            format!("Сейчас: {} · {number} мс", server.name)
        } else {
            format!("Now: {} · {number} ms", server.name)
        }
    } else {
        lang.tr(
            "Выберет доступный узел и удержит его, пока он работает",
            "Selects an available node and keeps it while healthy",
        )
        .to_owned()
    };
    text(
        ui,
        tx,
        rect.top() + 32.0,
        17.25,
        &subtitle,
        theme::sans(11.5, 550),
        fade(p.text_secondary),
        0.0,
        tw,
    );
}

/// `.parity-server-row`: flag tile, name + "PROTO · TRANSPORT", latency, ✓ and star.
fn server_row(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    server: &ServerRow,
    favorites: &HashSet<String>,
    rect: Rect,
) {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let select = Rect::from_min_max(
        rect.min + Vec2::new(7.0, 5.0),
        Pos2::new(rect.right() - 45.0, rect.bottom() - 5.0),
    );
    let response = ui
        .interact(
            select,
            ui.scope_id().with(("server-select", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if server.active {
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            p.surface_strong,
            Stroke::new(1.0, p.accent),
            StrokeKind::Inside,
        );
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(11),
            Stroke::new(1.0, p.accent),
            StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), alpha(p.text, 0.03));
    }
    let tile = Rect::from_min_size(
        Pos2::new(rect.left() + 15.0, rect.top() + 20.0),
        Vec2::splat(38.0),
    );
    ui.painter()
        .rect_filled(tile, CornerRadius::same(11), p.background);
    paint_flag(
        ui,
        Rect::from_center_size(tile.center(), Vec2::new(27.0, 17.0)),
        &server.name,
        3,
        p.text_secondary,
    );

    let check_w = if server.active { 23.0 } else { 0.0 };
    let latency = latency_label(server.ping_ms);
    let latency_galley = layout(
        ui,
        &latency,
        theme::sans(11.0, 400),
        p.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let right = select.right() - 8.0 - check_w;
    let copy_w = right - latency_galley.size().x - 13.0 - (rect.left() + 66.0);
    text(
        ui,
        rect.left() + 66.0,
        rect.top() + 17.0,
        20.3,
        &server.name,
        theme::sans(14.0, 550),
        p.text,
        0.0,
        copy_w,
    );
    let detail = server_detail(app, server);
    text(
        ui,
        rect.left() + 66.0,
        rect.top() + 43.0,
        17.4,
        &detail,
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        copy_w,
    );
    let lx = right - latency_galley.size().x;
    put(ui, Pos2::new(lx, rect.top() + 32.0), 13.0, latency_galley);
    if server.active {
        // "✓" (13 px text): Golos has no U+2713, so it is stroked.
        let c = Pos2::new(select.right() - 13.0, rect.top() + 39.0);
        ui.painter().add(egui::Shape::line(
            vec![
                c + Vec2::new(-4.0, 0.0),
                c + Vec2::new(-1.2, 3.2),
                c + Vec2::new(4.2, -4.0),
            ],
            Stroke::new(1.4, p.text),
        ));
    }
    let star_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 39.0, rect.top() + 21.0),
        Vec2::new(32.0, 36.0),
    );
    let fav = favorites.contains(&server.id);
    let star = ui
        .interact(
            star_rect,
            ui.scope_id().with(("server-star", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(lang.tr("Избранное", "Favorites"));
    if star.hovered() {
        ui.painter()
            .rect_filled(star_rect, CornerRadius::same(6), alpha(p.text, 0.06));
    }
    let star_icon = Rect::from_center_size(star_rect.center(), Vec2::splat(17.0));
    if fav {
        paint_star_filled(ui, star_icon, p.text);
    } else {
        crate::icons::paint(ui, ICON_SERVER_STAR, star_icon, p.text_secondary);
    }
    if star.clicked() {
        toggle_favorite(ui.ctx(), &server.id);
    }
    if response.clicked() {
        actions.push(Action::ConnectServer(server.id.clone()));
    }
}

fn add_form(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    x0: f32,
    top: f32,
    width: f32,
) -> f32 {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let h = if app.sub_error.is_some() { 102.0 } else { 78.0 };
    let card = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(width, h));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let paste_w = 44.0;
    let field = Rect::from_min_size(
        Pos2::new(x0 + 17.0, top + 17.0),
        Vec2::new((width - 34.0 - 132.0 - paste_w - 8.0).max(100.0), 44.0),
    );
    ui.painter().rect(
        field,
        CornerRadius::same(10),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    text_input(
        ui,
        field.shrink2(Vec2::new(12.0, 1.0)),
        &mut app.sub_url,
        "https://example.com/subscription",
        theme::sans(13.0, 400),
        &theme,
    );
    let paste_rect = Rect::from_min_size(
        Pos2::new(field.right() + 8.0, top + 17.0),
        Vec2::splat(44.0),
    );
    if icon_button(
        ui,
        "sub-paste",
        paste_rect,
        "0c6d4ed9",
        16.0,
        p.text_secondary,
        p.surface_strong,
        p.border,
        10,
    )
    .on_hover_text(lang.tr("Вставить из буфера обмена", "Paste from clipboard"))
    .clicked()
    {
        actions.push(Action::PasteSubscription);
    }
    let busy = app.busy == Some(Busy::Subscription);
    let ready = !app.sub_url.trim().is_empty() && !busy;
    let mut button_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                Pos2::new(paste_rect.right() + 8.0, top + 17.0),
                Vec2::new(120.0, 44.0),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let label = if busy {
        lang.tr("Добавляем…", "Adding…")
    } else {
        lang.tr("Добавить", "Add")
    };
    if crate::widgets::primary_button(&mut button_ui, &theme, label, ready).clicked() {
        let url = app.sub_url.trim().to_owned();
        app.sub_error = None;
        actions.push(Action::AddSub(url));
    }
    if let Some(error) = &app.sub_error {
        text(
            ui,
            x0 + 17.0,
            top + 69.0,
            17.4,
            error,
            theme::sans(12.0, 400),
            p.red,
            0.0,
            width - 34.0,
        );
    }
    top + h
}

fn empty_profiles(ui: &mut Ui, app: &mut AppView, x0: f32, top: f32, width: f32) {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let card = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(width, 220.0));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let cx = card.center().x;
    centered_text(
        ui,
        Pos2::new(cx, top + 70.0),
        lang.tr("Серверов пока нет", "No servers yet"),
        theme::display(18.0, 650),
        p.text,
    );
    centered_text(
        ui,
        Pos2::new(cx, top + 98.0),
        lang.tr(
            "Импортируйте ссылку или добавьте подписку",
            "Import a link or add a subscription",
        ),
        theme::sans(13.0, 400),
        p.text_secondary,
    );
    let button = Rect::from_center_size(Pos2::new(cx, top + 150.0), Vec2::new(140.0, 44.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(button)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if crate::widgets::primary_button(&mut child, &theme, lang.tr("+ Добавить", "+ Add"), true)
        .clicked()
    {
        app.show_add_sub = true;
    }
    ui.allocate_rect(
        Rect::from_min_max(card.min, card.max + Vec2::new(0.0, 24.0)),
        Sense::hover(),
    );
}

// ---------------------------------------------------------------- state

/// Remembers which subscription the Servers detail (`/subscriptions/:url`) shows.
pub(crate) fn open_servers(ctx: &egui::Context, url: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("servers-detail-url"), url.to_owned()));
}

pub(crate) fn opened_servers(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique("servers-detail-url")))
}

/// Favourite servers (React keeps them in `localStorage["nimbo.favorites"]`);
/// here they live in the persisted egui memory.
pub(crate) fn favorites(ctx: &egui::Context) -> HashSet<String> {
    ctx.data_mut(|d| {
        d.get_persisted_mut_or_default::<HashSet<String>>(egui::Id::unique("nimbo.favorites"))
            .clone()
    })
}

pub(crate) fn toggle_favorite(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| {
        let set =
            d.get_persisted_mut_or_default::<HashSet<String>>(egui::Id::unique("nimbo.favorites"));
        if !set.remove(id) {
            set.insert(id.to_owned());
        }
    });
}

/// "VLESS · TCP · REALITY" — protocol label plus transport when it is known.
pub(crate) fn server_detail(app: &AppView, server: &ServerRow) -> String {
    match app
        .server_transports
        .get(&server.id)
        .filter(|value| !value.is_empty())
    {
        Some(transport) => format!("{} · {transport}", server.protocol),
        None => server.protocol.clone(),
    }
}

// ---------------------------------------------------------------- formatting

/// `formatBytes` of the React shell: binary units, 2/1/0 decimals.
pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64 / 1024.0;
    let mut index = 0;
    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    let decimals = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    format!("{value:.decimals$} {}", units[index])
}

/// `formatSubscriptionTerm`: "30 нояб. 2026 г. (истекла)", "∞" without a term.
pub(crate) fn subscription_term(expire: Option<i64>, lang: Lang) -> String {
    let Some(expire) = expire.filter(|value| *value > 0) else {
        return "∞".into();
    };
    let ms = expire * 1000;
    let days = (ms - now_millis()).div_euclid(86_400_000);
    let (year, month, day) = civil(crate::format::local_ms(ms));
    let date = if lang.is_ru() {
        const MONTHS: [&str; 12] = [
            "янв.",
            "февр.",
            "мар.",
            "апр.",
            "мая",
            "июн.",
            "июл.",
            "авг.",
            "сент.",
            "окт.",
            "нояб.",
            "дек.",
        ];
        format!("{day:02} {} {year} г.", MONTHS[month as usize - 1])
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!("{} {day:02}, {year}", MONTHS[month as usize - 1])
    };
    let suffix = if days > 0 {
        if lang.is_ru() {
            format!("через {days} дн.")
        } else {
            format!("in {days} d.")
        }
    } else if days == 0 {
        lang.tr("сегодня", "today").to_owned()
    } else {
        lang.tr("истекла", "expired").to_owned()
    };
    format!("{date} ({suffix})")
}

/// `formatFetchedAt`: "04.12.25, 02:13" (ru) / "12/04/25, 02:13 AM" (en), local time.
fn fetched_label(value: i64, lang: Lang) -> String {
    if value <= 0 {
        return lang.tr("никогда", "never").to_owned();
    }
    let ms = if value > 10_000_000_000 {
        value
    } else {
        value * 1000
    };
    let local = crate::format::local_ms(ms);
    let (year, month, day) = civil(local);
    let minute_of_day = local.div_euclid(60_000).rem_euclid(1440);
    let (hour, minute) = (minute_of_day / 60, minute_of_day % 60);
    let yy = year % 100;
    if lang.is_ru() {
        format!("{day:02}.{month:02}.{yy:02}, {hour:02}:{minute:02}")
    } else {
        let (h12, half) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            _ => (hour - 12, "PM"),
        };
        format!("{month:02}/{day:02}/{yy:02}, {h12:02}:{minute:02} {half}")
    }
}

/// `LatencyDisplay` with the default `nimbo` probe: "≈12 ms" estimate, "—" without data.
pub(crate) fn latency_label(ping: Option<u64>) -> String {
    match ping {
        Some(value) => format!("{} ms", latency_number(value)),
        None => "—".into(),
    }
}

fn latency_number(raw: u64) -> String {
    format!("≈{}", (raw as f64 / 3.3).round() as u64)
}

fn civil(epoch_millis: i64) -> (i64, u32, u32) {
    let days = epoch_millis.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- painting kit

/// `color` at CSS `alpha` (color-mix with transparent).
pub(crate) fn alpha(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * alpha).round() as u8)
}

/// Single-line galley, elided with "…" past `max_width`.
pub(crate) fn layout(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    letter_spacing: f32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: letter_spacing,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

/// Paints `galley` vertically centred in a CSS line box `[top, top + line_height]`.
pub(crate) fn put(ui: &Ui, pos: Pos2, line_height: f32, galley: Arc<Galley>) -> Rect {
    let size = galley.size();
    let min = Pos2::new(pos.x, pos.y + (line_height - size.y) / 2.0);
    ui.painter().galley(min, galley, Color32::PLACEHOLDER);
    Rect::from_min_size(min, size)
}

/// Text whose CSS line box starts at (`x`, `top`); returns the painted rect.
#[allow(clippy::too_many_arguments)]
pub(crate) fn text(
    ui: &Ui,
    x: f32,
    top: f32,
    line_height: f32,
    value: &str,
    font: FontId,
    color: Color32,
    letter_spacing: f32,
    max_width: f32,
) -> Rect {
    let galley = layout(ui, value, font, color, letter_spacing, max_width);
    put(ui, Pos2::new(x, top), line_height, galley)
}

/// Right-aligned text ending at `right`.
pub(crate) fn text_right(
    ui: &Ui,
    right: f32,
    top: f32,
    line_height: f32,
    value: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    let galley = layout(ui, value, font, color, 0.0, f32::INFINITY);
    let x = right - galley.size().x;
    put(ui, Pos2::new(x, top), line_height, galley)
}

pub(crate) fn centered_text(ui: &Ui, center: Pos2, value: &str, font: FontId, color: Color32) {
    ui.painter()
        .text(center, Align2::CENTER_CENTER, value, font, color);
}

pub(crate) fn hline(ui: &Ui, left: f32, right: f32, y: f32, color: Color32) {
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(left, y), Pos2::new(right, y + 1.0)),
        CornerRadius::ZERO,
        color,
    );
}

/// Bordered square button with a centred SVG icon (`.signal-icon-btn` family).
#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_button(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    icon: &str,
    icon_size: f32,
    color: Color32,
    fill: Color32,
    stroke: Color32,
    radius: u8,
) -> egui::Response {
    let response = ui
        .interact(rect, ui.scope_id().with(salt), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.hovered() {
        alpha(color, 0.10)
    } else {
        fill
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(radius),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
        color,
    );
    response
}

/// `.signal-btn--sm.signal-btn--ghost` of the profile footer: 44 px, icon 16 + 10/600 label.
#[allow(clippy::too_many_arguments)]
fn small_button(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    x: f32,
    top: f32,
    icon: &str,
    label: &str,
    theme: &Theme,
    enabled: bool,
) -> egui::Response {
    let p = theme.palette;
    let galley = layout(
        ui,
        label,
        theme::sans(10.0, 600),
        p.text,
        0.0,
        f32::INFINITY,
    );
    let width = 1.0 + 8.0 + 16.0 + 6.0 + galley.size().x + 10.0 + 1.0;
    let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(width.round(), 44.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with(salt), sense);
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    let fill = if enabled && response.hovered() {
        p.soft
    } else {
        p.surface_strong
    };
    let fade = if enabled { 1.0 } else { 0.5 };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill.gamma_multiply(fade),
        Stroke::new(1.0, p.border.gamma_multiply(fade)),
        StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        icon,
        Rect::from_min_size(Pos2::new(x + 9.0, top + 14.0), Vec2::splat(16.0)),
        p.text.gamma_multiply(fade),
    );
    let galley = layout(
        ui,
        label,
        theme::sans(10.0, 600),
        p.text.gamma_multiply(fade),
        0.0,
        f32::INFINITY,
    );
    put(ui, Pos2::new(x + 31.0, top + 14.75), 14.5, galley);
    response
}

/// Frameless single-line `TextEdit` inside an already painted field.
pub(crate) fn text_input(
    ui: &mut Ui,
    rect: Rect,
    value: &mut String,
    hint: &str,
    font: FontId,
    theme: &Theme,
) -> egui::Response {
    let p = theme.palette;
    let placeholder = crate::widgets::lerp_color(
        p.text,
        if theme.dark {
            Color32::from_gray(13)
        } else {
            Color32::from_rgb(235, 235, 233)
        },
        0.5,
    );
    let height = font.size * 1.45;
    let edit = egui::TextEdit::singleline(value)
        .hint_text(
            egui::RichText::new(hint)
                .font(font.clone())
                .color(placeholder),
        )
        .font(font)
        .text_color(p.text)
        .frame(egui::Frame::NONE)
        .margin(Vec2::ZERO)
        .desired_width(rect.width());
    ui.put(
        Rect::from_center_size(rect.center(), Vec2::new(rect.width(), height)),
        edit,
    )
}

/// Rectangular flag like `.fi` of flag-icons; globe outline when unknown.
pub(crate) fn paint_flag(ui: &Ui, rect: Rect, name: &str, radius: u8, fallback: Color32) {
    if flags::country_code(name).is_some() {
        flags::paint(ui, rect, name);
        let _ = radius;
    } else {
        let center = rect.center();
        let r = rect.height().min(rect.width()) * 0.5;
        ui.painter()
            .circle_stroke(center, r, Stroke::new(1.4, fallback));
        ui.painter().line_segment(
            [center - Vec2::new(r, 0.0), center + Vec2::new(r, 0.0)],
            Stroke::new(1.2, fallback),
        );
    }
}

fn paint_cross(ui: &Ui, center: Pos2, half: f32, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    ui.painter().line_segment(
        [center - Vec2::splat(half), center + Vec2::splat(half)],
        stroke,
    );
    ui.painter().line_segment(
        [
            center + Vec2::new(-half, half),
            center + Vec2::new(half, -half),
        ],
        stroke,
    );
}

/// Filled variant of the row star (same outline as `e0ccecbd`).
fn paint_star_filled(ui: &Ui, rect: Rect, color: Color32) {
    let s = rect.width() / 24.0;
    let pts = [
        (12.0, 3.6),
        (14.6, 8.9),
        (20.5, 9.8),
        (16.2, 13.9),
        (17.2, 19.7),
        (12.0, 17.0),
        (6.8, 19.7),
        (7.8, 13.9),
        (3.5, 9.8),
        (9.4, 8.9),
    ];
    let center = rect.min + Vec2::new(12.0 * s, 12.0 * s);
    for i in 0..pts.len() {
        let a = rect.min + Vec2::new(pts[i].0 * s, pts[i].1 * s);
        let b = rect.min
            + Vec2::new(
                pts[(i + 1) % pts.len()].0 * s,
                pts[(i + 1) % pts.len()].1 * s,
            );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![center, a, b],
            color,
            Stroke::NONE,
        ));
    }
    crate::icons::paint(ui, ICON_SERVER_STAR, rect, color);
}

fn sub_dialogs(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let theme = app.theme.clone();
    if let Some(mut draft) = app.extras.sub_settings.clone() {
        let mut save = false;
        let closed = crate::widgets::universal_dialog(
            ui.ctx(),
            "sub-settings-dialog",
            &theme,
            lang.tr("Настройки подписки", "Subscription settings"),
            460.0,
            |ui, close| {
                ui.label(
                    egui::RichText::new(lang.tr("Название", "Name"))
                        .font(crate::theme::sans(12.0, 500))
                        .color(theme.palette.text_secondary),
                );
                ui.add_sized(
                    [ui.available_width(), 36.0],
                    egui::TextEdit::singleline(&mut draft.name),
                );
                ui.checkbox(
                    &mut draft.show_on_home,
                    lang.tr("Показывать на главной", "Show on Home"),
                );
                ui.horizontal(|ui| {
                    ui.label(lang.tr("Интервал (мин):", "Interval (min):"));
                    ui.add(egui::DragValue::new(&mut draft.interval_minutes).range(5..=10080));
                });
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::primary_button(
                        ui,
                        &theme,
                        lang.tr("Сохранить", "Save"),
                        true,
                    )
                    .clicked()
                    {
                        save = true;
                        *close = true;
                    }
                    if crate::widgets::secondary_button(ui, &theme, lang.tr("Отмена", "Cancel"))
                        .clicked()
                    {
                        *close = true;
                    }
                });
            },
        );
        if save {
            actions.push(Action::SaveSubSettings(draft));
            app.extras.sub_settings = None;
        } else if closed {
            app.extras.sub_settings = None;
        } else {
            app.extras.sub_settings = Some(draft);
        }
    }

    if let Some(url) = app.extras.sub_info.clone() {
        let sub = app.subscriptions.iter().find(|s| s.url == url);
        let meta = app.extras.sub_meta.get(&url);
        let title = sub
            .map(|s| s.name.as_str())
            .unwrap_or_else(|| lang.tr("Информация о подписке", "Subscription info"));
        let closed = crate::widgets::universal_dialog(
            ui.ctx(),
            "sub-info-dialog",
            &theme,
            title,
            480.0,
            |ui, close| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&url)
                            .font(crate::theme::sans(11.5, 400))
                            .color(theme.palette.text_secondary),
                    )
                    .wrap(),
                );
                if let Some(m) = meta {
                    if !m.description.trim().is_empty() {
                        ui.add(egui::Label::new(&m.description).wrap());
                    }
                    if let Some(site) = &m.website_url {
                        if ui.link(site).clicked() {
                            actions.push(Action::OpenUrl(site.clone()));
                        }
                    }
                    if let Some(support) = &m.support_url {
                        if ui.link(support).clicked() {
                            actions.push(Action::OpenUrl(support.clone()));
                        }
                    }
                } else {
                    crate::widgets::muted(
                        ui,
                        &theme,
                        lang.tr(
                            "Дополнительные сведения не переданы провайдером.",
                            "No extra metadata provided by subscription.",
                        ),
                    );
                }
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::secondary_button(ui, &theme, lang.tr("Закрыть", "Close"))
                        .clicked()
                    {
                        *close = true;
                    }
                });
            },
        );
        if closed {
            app.extras.sub_info = None;
        }
    }
}
