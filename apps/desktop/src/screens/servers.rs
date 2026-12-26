//! Servers (React `/subscriptions/:url`, `Servers.tsx`): one subscription in a
//! page surface — back button, profile card with traffic / term / description,
//! then the server list with protocol and transport pills, selected mark,
//! latency badge and favourite heart.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::i18n::ru_plural;
use crate::model::{Action, AppView, Busy, Screen, ServerQuickFilter, ServerRow, SubscriptionRow};
use crate::screens::profiles::{
    alpha, favorites, filter_and_sort_servers, format_bytes, group_desktop_servers, hline,
    latency_label_for, layout, opened_servers, paint_cross, paint_flag, paint_signal_bars, put,
    quick_filter_bar, recent_servers, scaled_latency_ms, small_button, sub_dialogs,
    subscription_term, text, text_input, toggle_favorite, ServerCategory,
};
use crate::screens::scroll_page;
use crate::theme;

const ICON_BACK: &str = "7f432072";
const ICON_SHIELD: &str = "b1d02b87";
const ICON_HEART: &str = "04cb8151";
const ICON_SEARCH: &str = "bd3a8118";
const ICON_PING: &str = "d62e2263";
const ICON_REFRESH: &str = "85cd5bc3";
const ICON_INFO: &str = "1c431442";
const ICON_BOLT: &str = "e0dd9845";

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "servers", |ui| body(ui, app, actions));
    sub_dialogs(ui, app, actions);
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

fn body(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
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
    let favorites = favorites(ui.ctx());
    let needle = app.search.trim().to_lowercase();
    let (_all_count, servers) =
        filter_and_sort_servers(app, &sub, &favorites, app.server_quick_filter, &needle);

    let meta = app.extras.sub_meta.get(&sub.url).cloned();
    let has_links = meta
        .as_ref()
        .is_some_and(|m| m.website_url.is_some() || m.support_url.is_some());
    let desc_extra = if has_links { 24.0 } else { 0.0 };
    let card_h = 222.0 + desc_extra;
    let row_scale = (app.settings.prefs.servers_ui_scale as f32 / 100.0).clamp(0.85, 1.25);
    let base_row_h = if width - 78.0 < 540.0 { 88.0 } else { 62.0 };
    let row_h = (base_row_h * row_scale).round();
    let recent_ids = recent_servers(ui.ctx());
    let recent_rows: Vec<ServerRow> = recent_ids
        .iter()
        .filter_map(|id| servers.iter().find(|s| &s.id == id).cloned())
        .collect();
    let use_sections = app.settings.prefs.servers_group_by_category
        && app.server_quick_filter == ServerQuickFilter::All
        && !servers.is_empty()
        && {
            let secs = group_desktop_servers(&servers, &favorites);
            secs.len() >= 2 || secs.iter().any(|(c, _)| *c == ServerCategory::Favorites)
        };
    let sections = if use_sections {
        group_desktop_servers(&servers, &favorites)
    } else {
        Vec::new()
    };
    let health_h = 44.0 + 10.0;
    let recent_h = if recent_rows.is_empty() {
        0.0
    } else {
        36.0 + 10.0
    };
    let controls_h = 44.0 + 12.0 + 62.0 + health_h + recent_h + 52.0;
    let mut list_h = 18.0_f32;
    if servers.is_empty() {
        list_h += row_h;
    } else if use_sections {
        for (cat, list) in &sections {
            let cat_id = egui::Id::unique(("servers-cat-collapsed", &sub.url, format!("{cat:?}")));
            let collapsed = needle.is_empty()
                && ui
                    .ctx()
                    .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(cat_id));
            list_h += 32.0;
            if !collapsed {
                list_h += list.len() as f32 * row_h;
            }
            list_h += 6.0;
        }
    } else {
        list_h += servers.len() as f32 * row_h;
    }
    let content_bottom = top + 82.0 + card_h + 16.0 + controls_h + list_h + 24.0 + 1.0;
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
        (alpha(p.text, 0.06), theme::border_strong(&theme))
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
    let card = Rect::from_min_size(Pos2::new(ix, card_top), Vec2::new(iw, card_h));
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

    // Description panel with provider metadata + Support/Website links.
    let desc = Rect::from_min_size(
        Pos2::new(cx, card_top + 127.0),
        Vec2::new(cw, 66.0 + desc_extra),
    );
    let desc_fill = if theme.dark {
        alpha(p.accent, 0.10)
    } else {
        alpha(p.accent, 0.08)
    };
    ui.painter().rect(
        desc,
        CornerRadius::same(12),
        desc_fill,
        Stroke::new(1.0, theme::border_strong(&theme)),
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
    let desc_text = meta
        .as_ref()
        .map(|m| m.description.trim())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| {
            lang.tr(
                "Описание не получено из подписки",
                "No description received from subscription",
            )
        });
    text(
        ui,
        desc.left() + 13.0,
        desc.top() + 30.0,
        22.75,
        desc_text,
        theme::sans(14.0, 400),
        if meta
            .as_ref()
            .is_some_and(|m| !m.description.trim().is_empty())
        {
            p.text
        } else {
            p.text_secondary
        },
        0.0,
        cw - 26.0,
    );
    if let Some(meta_ref) = &meta {
        let mut lx = desc.left() + 13.0;
        let ly = desc.bottom() - 26.0;
        for (label, url_opt) in [
            (lang.tr("Сайт", "Website"), meta_ref.website_url.as_ref()),
            (
                lang.tr("Поддержка", "Support"),
                meta_ref.support_url.as_ref(),
            ),
        ] {
            let Some(link_url) = url_opt else { continue };
            let link_galley = layout(ui, label, theme::sans(11.5, 600), p.accent_ice, 0.0, 200.0);
            let link_rect = Rect::from_min_size(
                Pos2::new(lx, ly),
                Vec2::new(link_galley.size().x + 8.0, 20.0),
            );
            let resp = ui
                .interact(
                    link_rect,
                    ui.scope_id().with(("sub-link", label)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(link_url);
            put(ui, Pos2::new(lx, ly + 2.0), 16.0, link_galley);
            if resp.clicked() {
                actions.push(Action::OpenUrl(link_url.clone()));
            }
            lx += link_rect.width() + 12.0;
        }
    }

    // Search + quick filters + sort + Ping button.
    let mut sy = card.bottom() + 16.0;
    let search = Rect::from_min_size(Pos2::new(ix, sy), Vec2::new(iw, 44.0));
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
        Rect::from_min_size(Pos2::new(ix + 16.0, sy + 12.0), Vec2::splat(20.0)),
        p.text_secondary,
    );
    let search_resp = text_input(
        ui,
        Rect::from_min_max(
            Pos2::new(ix + 48.0, sy + 1.0),
            Pos2::new(ix + iw - 48.0, sy + 43.0),
        ),
        &mut app.search,
        lang.tr("Поиск серверов...", "Search servers..."),
        theme::sans(14.0, 400),
        &theme,
    );
    if app.focus_search {
        search_resp.request_focus();
        app.focus_search = false;
    }
    if !app.search.is_empty() {
        let clear = Rect::from_center_size(Pos2::new(ix + iw - 28.0, sy + 22.0), Vec2::splat(32.0));
        let resp = ui.interact(
            clear,
            ui.scope_id().with("servers-search-clear"),
            Sense::click(),
        );
        if resp.hovered() {
            ui.painter()
                .rect_filled(clear, CornerRadius::same(8), alpha(p.text, 0.06));
        }
        paint_cross(ui, clear.center(), 5.0, p.text_secondary);
        if resp.clicked() {
            app.search.clear();
        }
    }
    sy += 44.0 + 12.0;
    sy = quick_filter_bar(ui, app, actions, ix, sy, iw) + 12.0;

    // Сводка здоровья подписки + 1-клик выбор быстрейшего узла.
    let pinged_count = servers.iter().filter(|s| s.ping_ms.is_some()).count();
    let fastest = servers
        .iter()
        .filter_map(|s| s.ping_ms.map(|ms| (s, ms)))
        .min_by_key(|(_, ms)| *ms);
    let health_rect = Rect::from_min_size(Pos2::new(ix, sy), Vec2::new(iw, 44.0));
    ui.painter().rect(
        health_rect,
        CornerRadius::same(12),
        alpha(p.text, 0.03),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let health_summary = if let Some((best, raw_ms)) = fastest {
        let shown = scaled_latency_ms(raw_ms, &app.settings.latency_protocol);
        if lang.is_ru() {
            format!(
                "Доступно {pinged_count}/{} · Лучший: {} (~{shown} ms)",
                servers.len(),
                best.name
            )
        } else {
            format!(
                "Online {pinged_count}/{} · Best: {} (~{shown} ms)",
                servers.len(),
                best.name
            )
        }
    } else if lang.is_ru() {
        format!("Серверов: {} · Запустите пинг для оценки", servers.len())
    } else {
        format!("Servers: {} · Run ping to measure", servers.len())
    };
    let fast_label = lang.tr("Быстрейший", "Fastest");
    let fast_btn_w = if fastest.is_some() {
        layout(
            ui,
            fast_label,
            theme::sans(10.0, 600),
            p.text,
            0.0,
            f32::INFINITY,
        )
        .size()
        .x + 42.0
    } else {
        0.0
    };
    text(
        ui,
        health_rect.left() + 14.0,
        health_rect.top() + 14.0,
        16.0,
        &health_summary,
        theme::sans(12.0, 500),
        p.text_secondary,
        0.0,
        (iw - fast_btn_w - 28.0).max(80.0),
    );
    if let Some((best, _)) = fastest {
        let fast_btn = small_button(
            ui,
            ("servers-fastest", &sub.url),
            health_rect.right() - fast_btn_w - 6.0,
            health_rect.top() + 5.0,
            ICON_BOLT,
            fast_label,
            &theme,
            true,
        );
        if fast_btn.clicked() {
            actions.push(Action::ConnectServer(best.id.clone()));
        }
    }
    sy += 44.0 + 10.0;

    // Недавние серверы (до 3).
    if !recent_rows.is_empty() {
        let mut rx = ix;
        let label_g = layout(
            ui,
            lang.tr("Недавние:", "Recent:"),
            theme::sans(11.0, 600),
            p.text_secondary,
            0.0,
            f32::INFINITY,
        );
        let lw = label_g.size().x;
        put(ui, Pos2::new(rx + 2.0, sy + 10.0), 14.0, label_g);
        rx += lw + 10.0;
        for srv in &recent_rows {
            let chip_label = if srv.ping_ms.is_some() {
                format!(
                    "{} · {}",
                    srv.name,
                    latency_label_for(
                        srv.ping_ms,
                        &app.settings.latency_protocol,
                        &app.settings.prefs.latency_display_format
                    )
                )
            } else {
                srv.name.clone()
            };
            let g = layout(ui, &chip_label, theme::sans(11.0, 500), p.text, 0.0, 180.0);
            let cw = g.size().x + 20.0;
            if rx + cw > ix + iw {
                break;
            }
            let chip = Rect::from_min_size(Pos2::new(rx, sy + 3.0), Vec2::new(cw, 28.0));
            let resp = ui
                .interact(
                    chip,
                    ui.scope_id().with(("recent-srv", &srv.id)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect(
                chip,
                CornerRadius::same(14),
                if srv.active {
                    alpha(p.accent, 0.16)
                } else if resp.hovered() {
                    alpha(p.text, 0.08)
                } else {
                    alpha(p.text, 0.04)
                },
                Stroke::new(1.0, if srv.active { p.accent } else { p.border }),
                StrokeKind::Inside,
            );
            put(ui, Pos2::new(chip.left() + 10.0, chip.top() + 7.0), 14.0, g);
            if resp.clicked() {
                actions.push(Action::ConnectServer(srv.id.clone()));
            }
            rx += cw + 8.0;
        }
        sy += 36.0 + 10.0;
    }

    // Caption + Refresh + Ping buttons row.
    let caption = if lang.is_ru() {
        format!(
            "{} {}",
            servers.len(),
            ru_plural(servers.len() as u64, "сервер", "сервера", "серверов")
        )
        .to_uppercase()
    } else {
        format!(
            "{} {}",
            servers.len(),
            if servers.len() == 1 {
                "server"
            } else {
                "servers"
            }
        )
        .to_uppercase()
    };
    text(
        ui,
        ix + 4.0,
        sy + 14.0,
        14.5,
        &caption,
        theme::sans(10.0, 400),
        p.text_secondary,
        0.5,
        iw - 260.0,
    );
    let pinging = app.busy == Some(Busy::Ping);
    let ping_label = if pinging {
        match app.ping_progress {
            Some((done, total)) if total > 0 => {
                format!("{} ({done}/{total})", lang.tr("Отмена", "Cancel"))
            }
            _ => lang.tr("Отмена", "Cancel").to_owned(),
        }
    } else {
        lang.tr("Пинг", "Ping").to_owned()
    };
    let ping_btn_w = layout(
        ui,
        &ping_label,
        theme::sans(10.0, 600),
        p.text,
        0.0,
        f32::INFINITY,
    )
    .size()
    .x + 42.0;
    let ping_btn = small_button(
        ui,
        ("servers-ping", &sub.url),
        ix + iw - ping_btn_w,
        sy,
        ICON_PING,
        &ping_label,
        &theme,
        pinging || !servers.is_empty(),
    );
    if ping_btn.clicked() {
        if pinging {
            actions.push(Action::CancelPing);
        } else if !servers.is_empty() {
            actions.push(Action::PingSubscription(sub.url.clone()));
        }
    }
    let refresh_label = lang.tr("Обновить", "Refresh");
    let refresh_w = layout(
        ui,
        refresh_label,
        theme::sans(10.0, 600),
        p.text,
        0.0,
        f32::INFINITY,
    )
    .size()
    .x + 42.0;
    let refresh_btn = small_button(
        ui,
        ("servers-refresh", &sub.url),
        ping_btn.rect.left() - refresh_w - 8.0,
        sy,
        ICON_REFRESH,
        refresh_label,
        &theme,
        app.busy != Some(Busy::Subscription),
    );
    if refresh_btn.clicked() {
        actions.push(Action::RefreshSub(sub.url.clone()));
    }

    let list_top = sy + 50.0;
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
    if servers.is_empty() {
        crate::screens::profiles::centered_text(
            ui,
            rows.center(),
            lang.tr(
                "Нет серверов по текущим фильтрам",
                "No servers match current filters",
            ),
            theme::sans(13.0, 400),
            p.text_secondary,
        );
    } else if use_sections {
        let mut cy = rows.top();
        for (cat, list) in &sections {
            let cat_id = egui::Id::unique(("servers-cat-collapsed", &sub.url, format!("{cat:?}")));
            let collapsed = needle.is_empty()
                && ui
                    .ctx()
                    .data_mut(|d| *d.get_persisted_mut_or_default::<bool>(cat_id));
            let header =
                Rect::from_min_size(Pos2::new(rows.left(), cy), Vec2::new(rows.width(), 28.0));
            let h_resp = ui
                .interact(header, cat_id.with("hdr"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if h_resp.hovered() {
                ui.painter()
                    .rect_filled(header, CornerRadius::same(8), alpha(p.text, 0.04));
            }
            let h_label = format!(
                "{} · {}  {}",
                cat.title(lang).to_uppercase(),
                list.len(),
                if collapsed { "▸" } else { "▾" }
            );
            text(
                ui,
                header.left() + 10.0,
                header.top() + 7.0,
                14.0,
                &h_label,
                theme::sans(10.5, 700),
                p.text_secondary,
                0.5,
                header.width() - 20.0,
            );
            if h_resp.clicked() && needle.is_empty() {
                ui.ctx().data_mut(|d| {
                    *d.get_persisted_mut_or_default::<bool>(cat_id) = !collapsed;
                });
            }
            cy += 32.0;
            if !collapsed {
                for (idx, server) in list.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        Pos2::new(rows.left(), cy),
                        Vec2::new(rows.width(), row_h),
                    );
                    if ui.is_rect_visible(rect) {
                        let next_active = list.get(idx + 1).is_some_and(|next| next.active);
                        let show_divider = idx + 1 < list.len() && !server.active && !next_active;
                        server_row(
                            ui,
                            app,
                            actions,
                            server,
                            favorites.contains(&server.id),
                            show_divider,
                            rect,
                        );
                    }
                    cy += row_h;
                }
            }
            cy += 6.0;
        }
    } else {
        for (index, server) in servers.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(rows.left(), rows.top() + index as f32 * row_h),
                Vec2::new(rows.width(), row_h),
            );
            if ui.is_rect_visible(rect) {
                let next_active = servers.get(index + 1).is_some_and(|next| next.active);
                let show_divider = index + 1 < servers.len() && !server.active && !next_active;
                server_row(
                    ui,
                    app,
                    actions,
                    server,
                    favorites.contains(&server.id),
                    show_divider,
                    rect,
                );
            }
        }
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
    show_divider: bool,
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
    if show_divider {
        hline(
            ui,
            rect.left() + 14.0,
            rect.right() - 14.0,
            rect.bottom() - 1.0,
            p.border,
        );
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

    // Right-hand actions: heart + inspector buttons.
    let heart = Rect::from_min_size(
        Pos2::new(
            rect.right() - 44.0,
            rect.top() + (rect.height() - 32.0) / 2.0,
        ),
        Vec2::splat(32.0),
    );
    let heart_response = ui
        .interact(
            heart,
            ui.scope_id().with(("detail-heart", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if favorite {
            lang.tr("Убрать из избранного", "Remove from favorites")
        } else {
            lang.tr("В избранное", "Add to favorites")
        });
    ui.painter().rect(
        heart,
        CornerRadius::same(10),
        alpha(p.text, if heart_response.hovered() { 0.08 } else { 0.04 }),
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
    if heart_response.clicked() {
        toggle_favorite(ui.ctx(), &server.id);
    }

    let inspect_rect = Rect::from_min_size(
        Pos2::new(
            heart.left() - 38.0,
            rect.top() + (rect.height() - 32.0) / 2.0,
        ),
        Vec2::splat(32.0),
    );
    let inspect_resp = ui
        .interact(
            inspect_rect,
            ui.scope_id().with(("detail-inspect", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(lang.tr("Инспектор и тест скорости", "Inspector & speed test"));
    ui.painter().rect(
        inspect_rect,
        CornerRadius::same(10),
        alpha(p.text, if inspect_resp.hovered() { 0.08 } else { 0.04 }),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        ICON_INFO,
        Rect::from_center_size(inspect_rect.center(), Vec2::splat(16.0)),
        p.text_secondary,
    );
    if inspect_resp.clicked() {
        actions.push(Action::InspectServer(server.id.clone()));
    }

    response.context_menu(|ui| {
        if ui.button(lang.tr("Подключиться", "Connect")).clicked() {
            actions.push(Action::ConnectServer(server.id.clone()));
            ui.close();
        }
        if ui
            .button(lang.tr("Проверить пинг", "Ping server"))
            .clicked()
        {
            actions.push(Action::PingServer(server.id.clone()));
            ui.close();
        }
        if ui
            .button(lang.tr("Инспектор и тест скорости", "Inspector & speed test"))
            .clicked()
        {
            actions.push(Action::InspectServer(server.id.clone()));
            ui.close();
        }
        let fav_label = if favorite {
            lang.tr("Убрать из избранного", "Remove from favorites")
        } else {
            lang.tr("В избранное", "Add to favorites")
        };
        if ui.button(fav_label).clicked() {
            toggle_favorite(ui.ctx(), &server.id);
            ui.close();
        }
    });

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
            (inspect_rect.left() - title_left - 8.0).max(40.0),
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
        let mut ping_clicked = false;
        let latency = latency_label_for(
            server.ping_ms,
            &app.settings.latency_protocol,
            &app.settings.prefs.latency_display_format,
        );
        let (badge_rect, click_ok) = paint_ping_badge(
            ui,
            app,
            server,
            &latency,
            Pos2::new(px, py),
            false,
            rect.right() - 12.0,
        );
        if let Some(badge) = badge_rect {
            if click_ok {
                let r = ui
                    .interact(
                        badge,
                        ui.scope_id().with(("detail-ping-n", &server.id)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(lang.tr("Проверить пинг сервера", "Ping server"));
                if r.clicked() {
                    ping_clicked = true;
                    actions.push(Action::PingServer(server.id.clone()));
                }
            }
        }
        if response.secondary_clicked() {
            actions.push(Action::SelectServer(server.id.clone()));
        } else if response.clicked()
            && !heart_response.clicked()
            && !inspect_resp.clicked()
            && !ping_clicked
        {
            actions.push(Action::ConnectServer(server.id.clone()));
        }
    } else {
        let mid = rect.center().y;
        let mut right = inspect_rect.left() - 10.0;
        let mut ping_clicked = false;
        let latency = latency_label_for(
            server.ping_ms,
            &app.settings.latency_protocol,
            &app.settings.prefs.latency_display_format,
        );
        let (badge_rect, _) = paint_ping_badge(
            ui,
            app,
            server,
            &latency,
            Pos2::new(right, mid),
            true,
            rect.right() - 12.0,
        );
        if let Some(badge) = badge_rect {
            let r = ui
                .interact(
                    badge,
                    ui.scope_id().with(("detail-ping-w", &server.id)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(lang.tr("Проверить пинг сервера", "Ping server"));
            if r.clicked() {
                ping_clicked = true;
                actions.push(Action::PingServer(server.id.clone()));
            }
            let bars_rect = Rect::from_min_size(
                Pos2::new(badge.left() - 18.0, mid - 6.0),
                Vec2::new(14.0, 12.0),
            );
            paint_signal_bars(
                ui,
                bars_rect,
                server.ping_ms,
                &app.settings.latency_protocol,
                theme,
            );
            right = badge.left() - 24.0;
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
            rect.top() + (rect.height() - 18.0) / 2.0,
            18.0,
            &server.name,
            theme::sans(15.0, 760),
            title_color,
            0.0,
            (right - title_left - 4.0).max(40.0),
        );

        if response.secondary_clicked() {
            actions.push(Action::SelectServer(server.id.clone()));
        } else if response.clicked()
            && !heart_response.clicked()
            && !inspect_resp.clicked()
            && !ping_clicked
        {
            actions.push(Action::ConnectServer(server.id.clone()));
        }
    }
}

fn paint_ping_badge(
    ui: &Ui,
    app: &AppView,
    server: &ServerRow,
    latency: &str,
    anchor: Pos2,
    align_right: bool,
    max_right: f32,
) -> (Option<Rect>, bool) {
    let p = app.theme.palette;
    match server.ping_ms {
        Some(raw) => {
            let ms = scaled_latency_ms(raw, &app.settings.latency_protocol);
            let (bg, fg) = if ms < 100 {
                (
                    Color32::from_rgba_unmultiplied(76, 217, 100, 41),
                    Color32::from_rgb(0x7b, 0xe0, 0x84),
                )
            } else if ms < 250 {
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
                latency,
                egui::FontId::monospace(11.0),
                fg,
                0.0,
                f32::INFINITY,
            );
            let min_w = if align_right { 70.0 } else { 0.0 };
            let w = (galley.size().x + 16.0).max(min_w);
            if !align_right && anchor.x + w > max_right {
                return (None, false);
            }
            let badge = if align_right {
                Rect::from_min_max(
                    Pos2::new(anchor.x - w, anchor.y - 13.0),
                    Pos2::new(anchor.x, anchor.y + 13.0),
                )
            } else {
                Rect::from_min_max(
                    Pos2::new(anchor.x, anchor.y - 13.0),
                    Pos2::new(anchor.x + w, anchor.y + 13.0),
                )
            };
            ui.painter().rect_filled(badge, CornerRadius::same(13), bg);
            put(
                ui,
                Pos2::new(badge.center().x - galley.size().x / 2.0, anchor.y - 8.0),
                16.0,
                galley,
            );
            (Some(badge), true)
        }
        None => {
            let galley = layout(
                ui,
                latency,
                theme::sans(11.0, 400),
                p.text_secondary,
                0.0,
                f32::INFINITY,
            );
            let w = (galley.size().x + 12.0).max(28.0);
            let badge = if align_right {
                Rect::from_min_max(
                    Pos2::new(anchor.x - w, anchor.y - 13.0),
                    Pos2::new(anchor.x, anchor.y + 13.0),
                )
            } else {
                Rect::from_min_max(
                    Pos2::new(anchor.x, anchor.y - 13.0),
                    Pos2::new(anchor.x + w, anchor.y + 13.0),
                )
            };
            put(
                ui,
                Pos2::new(badge.center().x - galley.size().x / 2.0, anchor.y - 8.0),
                16.0,
                galley,
            );
            (Some(badge), true)
        }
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
