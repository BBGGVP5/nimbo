//! Home in the Signal style of the React shell (`pages/home/SignalHome.tsx`):
//! page heading, then either the round connect button or the dotted world map
//! (`preferences.home_view`), then the «Соединение» card next to «Мои подписки».
//!
//! Everything is painted at absolute offsets measured from the React
//! computed-style dumps (`tools/design-parity/react-styles/*-home*.json`), so
//! the layout does not drift with egui's item spacing.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontFamily, FontId, Galley, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, TextFormat, Ui, Vec2,
};

use crate::flags;
use crate::icons;
use crate::model::{
    Action, AppView, Busy, ConnState, PrefField, PrefsPatch, Screen, ServerRow, SubscriptionRow,
};
use crate::screens::scroll_page;
use crate::theme::{self, display, sans, Theme};
use crate::widgets;

const MAP_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/ui/src/assets/geo/nimbo-world-map.json"
));

// Icons of the React Home (ids from `assets/icons/index.json`).
const ICON_POWER: &str = "11934bc7";
const ICON_CLOUD: &str = "c7486d6a";
const ICON_CHEVRON_RIGHT: &str = "82257366";
const ICON_CHEVRON_DOWN: &str = "afc507b6";
const ICON_CLOCK: &str = "f3a510cf";
const ICON_PULSE: &str = "fb43d9ec";
const ICON_ROUTE: &str = "86c7504b";
const ICON_INFO: &str = "1c431442";
const ICON_TRAFFIC: &str = "7e3d206a";
const ICON_CALENDAR: &str = "8a419622";
const ICON_PING: &str = "d62e2263";
const ICON_REFRESH: &str = "85cd5bc3";

pub const HOME_WIDGET_IDS: [(&str, &str, &str); 6] = [
    ("connection", "Соединение", "Connection"),
    ("subscriptions", "Мои подписки", "My subscriptions"),
    ("speed", "Скорость и график", "Speed & chart"),
    ("timer", "Время сессии", "Session timer"),
    ("network", "Сеть и статус", "Network & status"),
    ("mihomo_groups", "Группы Mihomo (свайп)", "Mihomo groups (swipe)"),
];

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    let lang = app.lang;
    scroll_page(ui, "home", |ui| {
        let subtitle = format!(
            "{} · {}",
            lang.count(
                app.servers.len(),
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
        let mut bypass_toggle_open = app.home_bypass_open;
        let mut quick_actions = Vec::new();
        {
            let header_ctx = HeaderPillsState {
                theme: app.theme.clone(),
                lang: app.lang,
                gemini_on: app.settings.prefs.gemini_routing_enabled,
                bypass: app.bypass.clone(),
                connected: app.status.state == ConnState::Connected,
            };
            crate::screens::page_header_actions(
                ui,
                app,
                header_ctx.lang.tr("Главная", "Home"),
                &subtitle,
                |ui| {
                    home_header_pills(
                        ui,
                        &header_ctx,
                        &mut bypass_toggle_open,
                        &mut quick_actions,
                    );
                },
            );
        }
        app.home_bypass_open = bypass_toggle_open;
        actions.extend(quick_actions);
        // `.universal-page-heading` margin: the next block starts 24 px below
        // the subtitle line box (egui already added its 8 px item spacing).
        ui.add_space(19.0);
        ui.spacing_mut().item_spacing.y = 0.0;

        if app.new_year_hint {
            hint_banner(app, actions, ui);
            ui.add_space(12.0);
        }

        let ctx = Ctx::new(app, now_millis);
        if app.settings.home_view_map {
            map_view(ui, &ctx, actions);
            ui.add_space(20.0);
        } else {
            connect_control(ui, &ctx, actions);
        }

        let widget_order = resolved_home_widgets(&app.settings.prefs.home_widgets);
        render_home_widgets(ui, &ctx, &widget_order, actions);
        ui.add_space(24.0);
    });

    if app.home_bypass_open {
        home_bypass_dialog(ui, app, actions);
    }
}

pub fn resolved_home_widgets(saved: &[String]) -> Vec<String> {
    if saved.is_empty() {
        return nimbo_desktop_core::state::default_home_widgets();
    }
    let mut out = Vec::new();
    for id in saved {
        if HOME_WIDGET_IDS.iter().any(|(known, _, _)| known == id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    if out.is_empty() {
        nimbo_desktop_core::state::default_home_widgets()
    } else {
        out
    }
}

struct HeaderPillsState {
    theme: Theme,
    lang: crate::i18n::Lang,
    gemini_on: bool,
    bypass: crate::model::BypassView,
    connected: bool,
}

fn home_header_pills(
    ui: &mut Ui,
    state: &HeaderPillsState,
    bypass_open: &mut bool,
    actions: &mut Vec<Action>,
) {
    let theme = &state.theme;
    let p = &theme.palette;
    let lang = state.lang;

    let gemini_btn = pill_button(
        ui,
        theme,
        "+ Gemini",
        state.gemini_on,
        p.accent,
        None,
        Some(lang.tr(
            "Открыть Gemini (ПКМ — AI Studio)",
            "Open Gemini (Right-click for AI Studio)",
        )),
    );
    if gemini_btn.clicked() {
        actions.push(Action::OpenGemini(false));
    } else if gemini_btn.secondary_clicked() {
        actions.push(Action::OpenGemini(true));
    }

    let gear = icon_pill_button(
        ui,
        theme,
        "63ce2271",
        *bypass_open,
        p.amber,
        Some(lang.tr("Выбор стратегии обхода (22)", "Bypass strategies (22)")),
    );
    if gear.clicked() {
        *bypass_open = !*bypass_open;
    }

    let bypass_dot = if state.bypass.active {
        Some(if state.bypass.running_standalone || state.connected {
            p.green
        } else {
            p.amber
        })
    } else {
        Some(p.text_secondary)
    };
    let yt_btn = pill_button(
        ui,
        theme,
        "Discord · YouTube",
        state.bypass.active,
        p.accent,
        bypass_dot,
        Some(if state.bypass.active {
            lang.tr(
                "Обход замедления включён без VPN · нажмите чтобы выключить",
                "DPI bypass active without VPN · click to disable",
            )
        } else {
            lang.tr(
                "Включить обход Discord и YouTube без VPN",
                "Enable Discord & YouTube bypass without VPN",
            )
        }),
    );
    if yt_btn.clicked() && !state.bypass.busy {
        actions.push(Action::ToggleYtDiscordBypass);
    }
}

fn pill_shell(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    active: bool,
    accent: Color32,
    tip: Option<&str>,
) -> (Rect, egui::Response) {
    let p = &theme.palette;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = match tip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    };
    let fill = if active {
        widgets::lerp_color(p.surface_strong, accent, 0.16)
    } else if resp.hovered() {
        p.surface_strong
    } else {
        p.surface
    };
    let border = if active {
        accent.gamma_multiply(0.65)
    } else if resp.hovered() {
        theme::border_strong(theme)
    } else {
        p.border
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    (rect, resp)
}

fn icon_pill_button(
    ui: &mut Ui,
    theme: &Theme,
    icon_id: &str,
    active: bool,
    accent: Color32,
    tip: Option<&str>,
) -> egui::Response {
    let p = &theme.palette;
    let (rect, resp) = pill_shell(ui, theme, 32.0, active, accent, tip);
    icons::paint(
        ui,
        icon_id,
        Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
        if active { p.text } else { p.text_secondary },
    );
    resp
}

fn pill_button(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    active: bool,
    accent: Color32,
    dot: Option<Color32>,
    tip: Option<&str>,
) -> egui::Response {
    let p = &theme.palette;
    let galley = layout(
        ui,
        label,
        sans(11.5, 600),
        if active { p.text } else { p.text_secondary },
        0.0,
        f32::INFINITY,
    );
    let dot_space = if dot.is_some() { 13.0 } else { 0.0 };
    let (rect, resp) = pill_shell(ui, theme, galley.size().x + 22.0 + dot_space, active, accent, tip);
    let mut tx = rect.left() + 11.0;
    if let Some(dot_color) = dot {
        ui.painter()
            .circle_filled(Pos2::new(tx + 3.5, rect.center().y), 3.5, dot_color);
        tx += 13.0;
    }
    ui.painter().galley(
        Pos2::new(tx, rect.center().y - galley.size().y * 0.5),
        galley,
        p.text,
    );
    resp
}

fn render_home_widgets(
    ui: &mut Ui,
    ctx: &Ctx,
    order: &[String],
    actions: &mut Vec<Action>,
) {
    let layout_mode = ctx.app.settings.prefs.home_widget_layout.as_str();
    let compact_density = ctx.app.settings.prefs.home_widget_density == "compact";
    let gap = if compact_density { 10.0 } else { 18.0 };
    let allow_pairs = layout_mode != "stack";
    let has_conn = order.iter().any(|w| w == "connection");
    let has_subs = order.iter().any(|w| w == "subscriptions");
    let has_timer = order.iter().any(|w| w == "timer");
    let has_network = order.iter().any(|w| w == "network");

    let mut conn_subs_done = false;
    let mut timer_net_done = false;

    for (idx, widget_id) in order.iter().enumerate() {
        match widget_id.as_str() {
            "connection" | "subscriptions" => {
                if allow_pairs && has_conn && has_subs {
                    if !conn_subs_done {
                        conn_subs_done = true;
                        home_grid(ui, ctx, actions);
                    }
                } else if widget_id == "connection" {
                    let width = ui.available_width();
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, HEADING + CONNECTION_HEIGHT), Sense::hover());
                    section_heading(
                        ui,
                        ctx,
                        rect.left_top(),
                        width,
                        ctx.tr("Соединение", "Connection"),
                        &ctx.profile_title,
                        None,
                    );
                    connection_card(
                        ui,
                        ctx,
                        actions,
                        Rect::from_min_size(
                            rect.left_top() + Vec2::new(0.0, HEADING),
                            Vec2::new(width, CONNECTION_HEIGHT),
                        ),
                    );
                } else {
                    subscriptions_only_block(ui, ctx, actions);
                }
            }
            "timer" | "network" => {
                if allow_pairs && has_timer && has_network {
                    if !timer_net_done {
                        timer_net_done = true;
                        timer_and_network_pair(ui, ctx, actions);
                    }
                } else if widget_id == "timer" {
                    timer_card(ui, ctx, None);
                } else {
                    network_card(ui, ctx, actions, None);
                }
            }
            "speed" => {
                if ctx.app.status.state == ConnState::Connected && ctx.app.settings.prefs.show_speed_chart {
                    speed_card(ui, ctx);
                } else {
                    continue;
                }
            }
            "mihomo_groups" => {
                mihomo_groups_card(ui, ctx, actions);
            }
            _ => continue,
        }
        if idx + 1 < order.len() {
            ui.add_space(gap);
        }
    }
}

fn subscriptions_only_block(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let width = ui.available_width();
    let subs = &ctx.app.subscriptions;
    let heights: Vec<f32> = subs
        .iter()
        .map(|s| subscription_height_with_meta(s, ctx.app.extras.sub_meta.get(&s.url)))
        .collect();
    let subs_height = if subs.is_empty() {
        EMPTY_HEIGHT
    } else {
        heights.iter().sum::<f32>() + 16.0 * (heights.len() as f32 - 1.0)
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, HEADING + subs_height), Sense::hover());
    let link = format!("{} ↗", ctx.tr("Профили", "Profiles"));
    if section_heading(
        ui,
        ctx,
        rect.left_top(),
        width,
        ctx.tr("Мои подписки", "My subscriptions"),
        &link,
        Some("home-profiles-only-link"),
    ) {
        actions.push(Action::Navigate(Screen::Profiles));
    }
    let mut y = rect.top() + HEADING;
    if subs.is_empty() {
        empty_subscriptions(
            ui,
            ctx,
            actions,
            Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(width, EMPTY_HEIGHT)),
        );
        return;
    }
    for (index, (row, height)) in subs.iter().zip(heights).enumerate() {
        let card = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(width, height));
        subscription_card(ui, ctx, actions, card, row, index);
        y += height + 16.0;
    }
}

fn timer_and_network_pair(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let width = ui.available_width();
    let two = ui.ctx().content_rect().width() >= 900.0;
    if two {
        let col = (width - 20.0) / 2.0;
        let h = 138.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
        let left = Rect::from_min_size(rect.min, Vec2::new(col, h));
        let right = Rect::from_min_size(Pos2::new(rect.left() + col + 20.0, rect.top()), Vec2::new(col, h));
        timer_card(ui, ctx, Some(left));
        network_card(ui, ctx, actions, Some(right));
    } else {
        timer_card(ui, ctx, None);
        ui.add_space(14.0);
        network_card(ui, ctx, actions, None);
    }
}

fn timer_card(ui: &mut Ui, ctx: &Ctx, fixed_rect: Option<Rect>) {
    let palette = &ctx.theme.palette;
    let rect = fixed_rect.unwrap_or_else(|| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 138.0), Sense::hover());
        r
    });
    surface(ui, ctx.theme, rect, 18);
    let x = rect.left() + 18.0;
    let right = rect.right() - 18.0;
    let top = rect.top() + 16.0;

    put(
        ui,
        layout(
            ui,
            ctx.tr("ВРЕМЯ СЕССИИ", "SESSION TIME"),
            sans(10.5, 600),
            palette.text_secondary,
            0.9,
            right - x,
        ),
        x,
        top,
        15.0,
    );
    let secs = ctx.app.status.uptime_secs.unwrap_or(0);
    let formatted = if ctx.state == HomeState::Connected {
        format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        "00:00:00".to_owned()
    };
    put(
        ui,
        layout(
            ui,
            &formatted,
            display(30.0, 700),
            palette.text,
            -0.6,
            right - x,
        ),
        x,
        top + 24.0,
        38.0,
    );
    let subline = if let Some(ping) = ctx.ping_label() {
        format!("{} · {ping}", ctx.server_name())
    } else {
        ctx.server_name()
    };
    put(
        ui,
        layout(
            ui,
            &subline,
            sans(11.5, 400),
            palette.text_secondary,
            0.0,
            right - x,
        ),
        x,
        rect.bottom() - 32.0,
        16.0,
    );
}

fn network_card(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>, fixed_rect: Option<Rect>) {
    let palette = &ctx.theme.palette;
    let rect = fixed_rect.unwrap_or_else(|| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 138.0), Sense::hover());
        r
    });
    surface(ui, ctx.theme, rect, 18);
    let x = rect.left() + 18.0;
    let right = rect.right() - 18.0;
    let top = rect.top() + 16.0;

    put(
        ui,
        layout(ui, ctx.tr("СЕТЬ", "NETWORK"), sans(10.5, 600), palette.text_secondary, 0.9, 120.0),
        x,
        top,
        15.0,
    );
    let status_text = if ctx.state == HomeState::Connected {
        ctx.tr("Защищено", "Protected")
    } else {
        ctx.tr("Ожидание", "Standby")
    };
    let status_color = if ctx.state == HomeState::Connected {
        palette.green
    } else {
        palette.text_secondary
    };
    let st_galley = layout(ui, status_text, sans(11.0, 600), status_color, 0.0, 120.0);
    let st_w = st_galley.size().x;
    put(ui, st_galley, right - st_w, top, 15.0);

    let mode_title = match ctx.app.settings.connection_mode {
        nimbo_desktop_core::state::ConnectionMode::SystemProxy => ctx.tr("Системный прокси", "System proxy"),
        nimbo_desktop_core::state::ConnectionMode::Tun => ctx.tr("Системный TUN", "System TUN"),
        nimbo_desktop_core::state::ConnectionMode::Both => "TUN + Proxy",
    };
    put(
        ui,
        layout(ui, mode_title, display(18.0, 600), palette.text, -0.3, right - x),
        x,
        top + 22.0,
        24.0,
    );
    let ports_text = format!(
        "HTTP {} · SOCKS {}",
        ctx.app.extras.proxy.http_port, ctx.app.extras.proxy.socks_port
    );
    put(
        ui,
        layout(ui, &ports_text, mono(11.0), palette.text_secondary, 0.0, right - x),
        x,
        top + 52.0,
        16.0,
    );

    // Quick status badges: DNS / Kill Switch / AdBlock
    let mut bx = x;
    let badges = [
        (
            ctx.tr("DNS в туннеле", "DNS in tunnel"),
            true,
            None,
        ),
        (
            "Kill Switch",
            ctx.app.settings.kill_switch,
            Some(Action::PatchPreferences(PrefsPatch::KillSwitch(!ctx.app.settings.kill_switch))),
        ),
        (
            ctx.tr("Без рекламы", "AdBlock"),
            ctx.app.settings.ad_blocking,
            Some(Action::PatchPreferences(PrefsPatch::AdBlocking(!ctx.app.settings.ad_blocking))),
        ),
    ];
    for (idx, (label, on, action)) in badges.into_iter().enumerate() {
        let g = layout(
            ui,
            label,
            sans(10.5, 600),
            if on { palette.text } else { palette.text_secondary },
            0.0,
            f32::INFINITY,
        );
        let bw = g.size().x + 16.0;
        if bx + bw > right {
            break;
        }
        let br = Rect::from_min_size(Pos2::new(bx, rect.bottom() - 36.0), Vec2::new(bw, 24.0));
        let fill = if on {
            widgets::lerp_color(palette.surface_strong, palette.accent, 0.16)
        } else {
            palette.surface_strong
        };
        ui.painter().rect(
            br,
            CornerRadius::same(12),
            fill,
            Stroke::new(1.0, if on { palette.accent.gamma_multiply(0.55) } else { palette.border }),
            StrokeKind::Inside,
        );
        put(ui, g, br.left() + 8.0, br.top() + 4.0, 16.0);
        if let Some(act) = action {
            let hit = ui
                .interact(br, ui.scope_id().with(("net-badge", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.clicked() {
                actions.push(act);
            }
        }
        bx += bw + 6.0;
    }
}

fn mihomo_groups_card(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let palette = &ctx.theme.palette;
    let width = ui.available_width();
    let groups = &ctx.app.mihomo.groups;

    if groups.is_empty() {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 96.0), Sense::hover());
        surface(ui, ctx.theme, rect, 18);
        let x = rect.left() + 18.0;
        put(
            ui,
            layout(ui, ctx.tr("Группы Mihomo", "Mihomo groups"), display(15.0, 600), palette.text, -0.2, width - 180.0),
            x,
            rect.top() + 18.0,
            22.0,
        );
        put(
            ui,
            layout(
                ui,
                ctx.tr("Импортируйте или выберите профиль Mihomo, чтобы переключать группы прямо с Главной.", "Import or pick a Mihomo profile to switch groups directly from Home."),
                sans(12.0, 400),
                palette.text_secondary,
                0.0,
                width - 190.0,
            ),
            x,
            rect.top() + 46.0,
            18.0,
        );
        let btn = Rect::from_min_size(Pos2::new(rect.right() - 148.0, rect.center().y - 18.0), Vec2::new(130.0, 36.0));
        let resp = ui.interact(btn, ui.scope_id().with("home-mihomo-open"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect(btn, CornerRadius::same(10), palette.surface_strong, Stroke::new(1.0, palette.border), StrokeKind::Inside);
        let t = layout(ui, ctx.tr("Открыть Mihomo →", "Open Mihomo →"), sans(11.5, 600), palette.text, 0.0, 120.0);
        ui.painter().galley(btn.center() - t.size() * 0.5, t, palette.text);
        if resp.clicked() {
            actions.push(Action::Navigate(Screen::Mihomo));
        }
        return;
    }

    let idx = ctx.app.mihomo.active_group_index.min(groups.len() - 1);
    let grp = &groups[idx];
    let nodes_to_show = grp.choices.len().min(12);
    let cols = if width >= 720.0 { 4 } else { 2 };
    let rows = nodes_to_show.max(1).div_ceil(cols);
    let height = 74.0 + rows as f32 * 40.0 + 18.0;

    let (rect, drag_resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    // Horizontal swipe switching between Mihomo groups!
    let drag_acc_id = ui.scope_id().with("mihomo-swipe-dx");
    let mut acc: f32 = ui.data(|d| d.get_temp(drag_acc_id).unwrap_or(0.0));
    if drag_resp.dragged() {
        acc += drag_resp.drag_delta().x;
        ui.data_mut(|d| d.insert_temp(drag_acc_id, acc));
    }
    if drag_resp.drag_stopped() {
        if acc <= -40.0 {
            actions.push(Action::SwitchHomeMihomoGroup(1));
        } else if acc >= 40.0 {
            actions.push(Action::SwitchHomeMihomoGroup(-1));
        }
        ui.data_mut(|d| d.insert_temp(drag_acc_id, 0.0_f32));
    }

    surface(ui, ctx.theme, rect, 18);
    let x = rect.left() + 18.0;
    let right = rect.right() - 18.0;
    let top = rect.top() + 16.0;

    let title_str = format!("{} · {}/{}", grp.group, idx + 1, groups.len());
    put(
        ui,
        layout(ui, &title_str, display(16.0, 600), palette.text, -0.3, right - x - 110.0),
        x,
        top,
        22.0,
    );
    let sub_str = format!(
        "{} · {}",
        grp.kind,
        grp.current.as_deref().unwrap_or("—")
    );
    put(
        ui,
        layout(ui, &sub_str, sans(11.5, 400), palette.text_secondary, 0.0, right - x - 110.0),
        x,
        top + 24.0,
        16.0,
    );

    // Arrow controls for switching group
    for (slot, (sym, delta)) in [("◀", -1_i32), ("▶", 1_i32)].into_iter().enumerate() {
        let ar = Rect::from_min_size(
            Pos2::new(right - 72.0 + slot as f32 * 38.0, top + 4.0),
            Vec2::splat(32.0),
        );
        let hit = ui
            .interact(ar, ui.scope_id().with(("home-mihomo-arrow", slot)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect(
            ar,
            CornerRadius::same(10),
            if hit.hovered() { palette.soft } else { palette.surface_strong },
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        let t = layout(ui, sym, sans(11.0, 700), palette.text, 0.0, 30.0);
        ui.painter().galley(ar.center() - t.size() * 0.5, t, palette.text);
        if hit.clicked() {
            actions.push(Action::SwitchHomeMihomoGroup(delta));
        }
    }

    let grid_top = top + 52.0;
    let cell_w = ((right - x) - 8.0 * (cols - 1) as f32) / cols as f32;
    for (ni, node_name) in grp.choices.iter().take(nodes_to_show).enumerate() {
        let c = ni % cols;
        let r = ni / cols;
        let nr = Rect::from_min_size(
            Pos2::new(x + c as f32 * (cell_w + 8.0), grid_top + r as f32 * 40.0),
            Vec2::new(cell_w, 32.0),
        );
        let selected = grp.current.as_deref() == Some(node_name.as_str());
        let hit = ui
            .interact(nr, ui.scope_id().with(("home-mihomo-node", idx, ni)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let fill = if selected {
            palette.accent
        } else if hit.hovered() {
            palette.soft
        } else {
            palette.surface_strong
        };
        let ink = if selected { palette.on_accent() } else { palette.text };
        ui.painter().rect(
            nr,
            CornerRadius::same(10),
            fill,
            Stroke::new(1.0, if selected { palette.accent } else { palette.border }),
            StrokeKind::Inside,
        );
        let g = layout(ui, node_name, sans(11.5, if selected { 700 } else { 500 }), ink, 0.0, cell_w - 16.0);
        ui.painter().galley(Pos2::new(nr.left() + 8.0, nr.center().y - g.size().y * 0.5), g, ink);
        if hit.clicked() {
            actions.push(Action::SelectMihomoGroupNode {
                profile_id: grp.profile_id.clone(),
                group: grp.group.clone(),
                name: node_name.clone(),
            });
        }
    }
}

fn home_bypass_dialog(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let p = theme.palette;
    let strategies = nimbo_desktop_core::dpi_bypass::STRATEGIES;
    let dismissed = widgets::universal_dialog(
        ui.ctx(),
        "home_bypass_dialog",
        &theme,
        lang.tr(
            "Discord · YouTube без VPN (22 стратегии)",
            "Discord · YouTube without VPN (22 strategies)",
        ),
        520.0,
        |ui, close| {
            ui.label(
                egui::RichText::new(lang.tr(
                    "Встроенные стратегии Xray работают сразу без сторонних файлов. Для стратегий Zapret нужен winws.exe.",
                    "Built-in Xray strategies work immediately with zero external files. Zapret strategies use winws.exe on Windows.",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let toggle_lbl = if app.bypass.active {
                    lang.tr("Выключить обход", "Disable bypass")
                } else {
                    lang.tr("Включить обход", "Enable bypass")
                };
                if widgets::primary_button(ui, &theme, toggle_lbl, !app.bypass.busy).clicked() {
                    actions.push(Action::ToggleYtDiscordBypass);
                }
                if !app.bypass.zapret_installed && cfg!(windows) {
                    let dl_lbl = if app.bypass.busy {
                        lang.tr("Загрузка Zapret...", "Downloading Zapret...")
                    } else {
                        lang.tr("Установить Zapret (офиц.)", "Install official Zapret")
                    };
                    if widgets::secondary_button(ui, &theme, dl_lbl).clicked() && !app.bypass.busy {
                        actions.push(Action::DownloadZapret);
                    }
                } else if app.bypass.zapret_installed {
                    ui.label(
                        egui::RichText::new(lang.tr("● Zapret готов", "● Zapret ready"))
                            .font(sans(11.5, 600))
                            .color(p.green),
                    );
                }
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for s in strategies {
                    let selected = app.bypass.strategy_id == s.id;
                    let label = if lang.is_ru() { s.label_ru } else { s.label_en };
                    if ui.selectable_label(selected, label).clicked() {
                        actions.push(Action::SelectBypassStrategy(s.id.to_owned()));
                    }
                }
            });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Закрыть", "Close")).clicked() {
                    *close = true;
                }
            });
        },
    );
    if dismissed {
        app.home_bypass_open = false;
    }
}

// ── Shared data ─────────────────────────────────────────────────────────────

/// Everything the Home blocks read, resolved once per frame.
struct Ctx<'a> {
    app: &'a AppView,
    theme: &'a Theme,
    ru: bool,
    now_millis: u64,
    state: HomeState,
    /// Connected / selected server, or the first one (React `fallbackEntry`).
    server: Option<&'a ServerRow>,
    /// Subscription the selected server belongs to (React `currentSub`).
    profile_title: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HomeState {
    Idle,
    Connecting,
    Connected,
}

impl<'a> Ctx<'a> {
    fn new(app: &'a AppView, now_millis: u64) -> Self {
        let state = match app.status.state {
            ConnState::Connected => HomeState::Connected,
            ConnState::Connecting => HomeState::Connecting,
            ConnState::Disconnected | ConnState::Error => HomeState::Idle,
        };
        let server = app
            .status
            .server_id
            .as_ref()
            .and_then(|id| app.servers.iter().find(|row| &row.id == id))
            .or_else(|| app.active_server())
            .or_else(|| app.servers.iter().find(|row| row.active))
            .or_else(|| app.servers.first());
        let profile_title = app
            .status
            .subscription_name
            .clone()
            .or_else(|| server.map(|row| row.subscription.clone()))
            .or_else(|| app.subscriptions.first().map(|row| row.name.clone()))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| app.lang.tr("Подписка", "Subscription").to_owned());
        Self {
            app,
            theme: &app.theme,
            ru: app.lang.is_ru(),
            now_millis,
            state,
            server,
            profile_title,
        }
    }

    fn tr(&self, ru: &'static str, en: &'static str) -> &'static str {
        if self.ru {
            ru
        } else {
            en
        }
    }

    fn busy(&self) -> bool {
        self.state == HomeState::Connecting || self.app.busy == Some(Busy::Connect)
    }

    /// `connectionActionLabel` of Home.tsx.
    fn action_label(&self) -> &'static str {
        match self.state {
            HomeState::Connecting => self.tr("Подключение...", "Connecting..."),
            HomeState::Connected => self.tr("Отключиться", "Disconnect"),
            HomeState::Idle => self.tr("Подключиться", "Connect"),
        }
    }

    /// `stateWord` of Home.tsx.
    fn state_word(&self) -> &'static str {
        match self.state {
            HomeState::Connecting => self.tr("Подключение...", "Connecting..."),
            HomeState::Connected => self.tr("Подключено", "Connected"),
            // React shows «Отключено» for a failed attempt too (the error goes to the meta line).
            HomeState::Idle if self.app.status.state == ConnState::Disconnected => {
                self.app.status.state_label(self.app.lang)
            }
            HomeState::Idle => self.tr("Отключено", "Disconnected"),
        }
    }

    /// `modeLabel` of Home.tsx.
    fn mode_label(&self) -> &'static str {
        use nimbo_desktop_core::state::ConnectionMode;
        match self.app.status.mode {
            ConnectionMode::SystemProxy => "PROXY",
            ConnectionMode::Both => "TUN + PROXY",
            ConnectionMode::Tun => "TUN",
        }
    }

    fn server_name(&self) -> String {
        self.server
            .map(|row| row.name.clone())
            .or_else(|| self.app.status.server_name.clone())
            .unwrap_or_else(|| self.tr("Сервер не выбран", "No server").to_owned())
    }

    fn server_protocol(&self) -> String {
        // React `transportLabel`: "VLESS · TCP · REALITY" when the transport is known.
        let protocol = self
            .server
            .map(|row| row.protocol.clone())
            .or_else(|| self.app.status.protocol.clone())
            .unwrap_or_default();
        match self
            .server
            .and_then(|row| self.app.server_transports.get(&row.id))
            .filter(|transport| !transport.is_empty())
        {
            Some(transport) if !protocol.is_empty() => format!("{protocol} · {transport}"),
            _ => protocol,
        }
    }

    fn session_label(&self) -> String {
        if self.state == HomeState::Connected {
            let total = self.app.status.uptime_secs.unwrap_or(0);
            format!(
                "{:02}:{:02}:{:02}",
                total / 3600,
                (total % 3600) / 60,
                total % 60
            )
        } else {
            self.tr("нет сессии", "no session").to_owned()
        }
    }

    /// `LatencyDisplay` in the default "ms" format; Nimbo Ping shows an estimate.
    fn ping_label(&self) -> Option<String> {
        let raw = self.server.and_then(|row| row.ping_ms)?;
        if self.app.settings.latency_protocol.trim() == "nimbo" {
            Some(format!("≈{} ms", (raw as f64 / 3.3).round() as u64))
        } else {
            Some(format!("{raw} ms"))
        }
    }

    fn toggle(&self, actions: &mut Vec<Action>) {
        if self.busy() {
            return;
        }
        if self.state == HomeState::Connected {
            actions.push(Action::ToggleConnection);
        } else if let Some(server) = self.server {
            if self.app.status.server_name.is_some() || self.app.active_server().is_some() {
                actions.push(Action::ToggleConnection);
            } else {
                actions.push(Action::ConnectServer(server.id.clone()));
            }
        }
    }

    fn can_toggle(&self) -> bool {
        !self.busy() && (self.state == HomeState::Connected || self.server.is_some())
    }
}

// ── Text helpers ────────────────────────────────────────────────────────────

/// One-line galley; `max_width` truncates with an ellipsis like CSS `text-overflow`.
fn layout(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    spacing: f32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// Paints `galley` at `x`, vertically centred in a CSS line box `[top, top + line]`.
fn put(ui: &Ui, galley: Arc<Galley>, x: f32, top: f32, line: f32) -> Rect {
    let pos = Pos2::new(x, top + (line - galley.size().y) * 0.5);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, Color32::PLACEHOLDER);
    rect
}

fn icon(ui: &Ui, id: &str, x: f32, y: f32, size: f32, color: Color32) {
    icons::paint(
        ui,
        id,
        Rect::from_min_size(Pos2::new(x, y), Vec2::splat(size)),
        color,
    );
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn fade(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

// ── Round connect button (`.universal-connect-control`) ─────────────────────

fn connect_control(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let palette = &ctx.theme.palette;
    // 8 px padding + 176 px button + 12 px gap + caption + 8 px padding, then 20 px margin.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 243.0), Sense::hover());
    let center = Pos2::new(rect.center().x, rect.top() + 8.0 + 88.0);
    let button = Rect::from_center_size(center, Vec2::splat(176.0));
    let enabled = ctx.can_toggle() || ctx.busy();
    let response = ui
        .interact(button, ui.scope_id().with("home-connect"), Sense::click())
        .on_hover_cursor(if ctx.can_toggle() {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        });
    if response.clicked() && ctx.can_toggle() {
        ctx.toggle(actions);
    }
    let painter = ui.painter();
    // box-shadow: 0 0 0 7px var(--color-bg), 0 0 0 8px var(--color-border).
    painter.circle_filled(center, 96.0, palette.border);
    painter.circle_filled(center, 95.0, palette.background);
    let alpha = if enabled { 1.0 } else { 0.55 };
    let mut fill = palette.accent;
    if response.hovered() && ctx.can_toggle() {
        fill = widgets::lerp_color(fill, palette.background, 0.06);
    }
    painter.circle_filled(center, 88.0, fade(fill, alpha));
    let ink = fade(palette.on_accent(), alpha);
    state_icon(
        ui,
        ctx,
        Rect::from_center_size(center, Vec2::splat(56.0)),
        ink,
    );

    let caption = layout(
        ui,
        ctx.action_label(),
        sans(13.0, 550),
        palette.text,
        0.0,
        f32::INFINITY,
    );
    let x = center.x - caption.size().x * 0.5;
    put(ui, caption, x, button.bottom() + 12.0, 18.85);
}

/// `ConnectionStateIcon`: power when idle, cloud when connected, a spinner while busy.
fn state_icon(ui: &Ui, ctx: &Ctx, rect: Rect, color: Color32) {
    if ctx.busy() {
        let time = ui.input(|input| input.time) as f32;
        ui.ctx().request_repaint();
        let radius = rect.width() * 0.4 - 1.0;
        let start = time * std::f32::consts::TAU / 0.9;
        let points: Vec<Pos2> = (0..=24)
            .map(|step| {
                let angle = start + step as f32 / 24.0 * std::f32::consts::PI * 1.5;
                rect.center() + Vec2::angled(angle) * radius
            })
            .collect();
        ui.painter()
            .add(Shape::line(points, Stroke::new(2.0, color)));
    } else if ctx.state == HomeState::Connected {
        icons::paint(ui, ICON_CLOUD, rect, color);
    } else {
        icons::paint(ui, ICON_POWER, rect, color);
    }
}

// ── Grid: «Соединение» + «Мои подписки» ─────────────────────────────────────

const CONNECTION_HEIGHT: f32 = 300.0;
const HEADING: f32 = 44.0; // 32 px heading + 12 px margin

fn home_grid(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let width = ui.available_width();
    let two = ui.ctx().content_rect().width() >= 1000.0;
    let column = if two { (width - 20.0) / 2.0 } else { width };
    let subs = &ctx.app.subscriptions;
    let heights: Vec<f32> = subs
        .iter()
        .map(|s| subscription_height_with_meta(s, ctx.app.extras.sub_meta.get(&s.url)))
        .collect();
    let mut subs_height = if subs.is_empty() {
        EMPTY_HEIGHT
    } else {
        heights.iter().sum::<f32>() + 16.0 * (heights.len() as f32 - 1.0)
    };
    // One collapsed subscription: both cards stretch to the same bottom line.
    let stretch = two && subs.len() == 1;
    let mut connection_height = CONNECTION_HEIGHT;
    if stretch {
        let tallest = connection_height.max(subs_height);
        connection_height = tallest;
        subs_height = tallest;
    }
    let total = if two {
        HEADING + connection_height.max(subs_height)
    } else {
        HEADING * 2.0 + connection_height + 20.0 + subs_height
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
    let left = Rect::from_min_size(rect.min, Vec2::new(column, HEADING + connection_height));
    let right_top = if two {
        Pos2::new(rect.left() + column + 20.0, rect.top())
    } else {
        Pos2::new(rect.left(), left.bottom() + 20.0)
    };

    section_heading(
        ui,
        ctx,
        left.left_top(),
        column,
        ctx.tr("Соединение", "Connection"),
        &ctx.profile_title,
        None,
    );
    connection_card(
        ui,
        ctx,
        actions,
        Rect::from_min_size(
            left.left_top() + Vec2::new(0.0, HEADING),
            Vec2::new(column, connection_height),
        ),
    );

    let link = format!("{} ↗", ctx.tr("Профили", "Profiles"));
    if section_heading(
        ui,
        ctx,
        right_top,
        column,
        ctx.tr("Мои подписки", "My subscriptions"),
        &link,
        Some("home-profiles-link"),
    ) {
        actions.push(Action::Navigate(Screen::Profiles));
    }
    let mut y = right_top.y + HEADING;
    if subs.is_empty() {
        empty_subscriptions(
            ui,
            ctx,
            actions,
            Rect::from_min_size(Pos2::new(right_top.x, y), Vec2::new(column, EMPTY_HEIGHT)),
        );
        return;
    }
    for (index, (row, height)) in subs.iter().zip(heights).enumerate() {
        let height = if stretch { subs_height } else { height };
        let card = Rect::from_min_size(Pos2::new(right_top.x, y), Vec2::new(column, height));
        subscription_card(ui, ctx, actions, card, row, index);
        y += height + 16.0;
    }
}

/// `.universal-section-heading`: Manrope 13/550 title, 11 px dim note on the right.
/// Returns true when the right-hand note is a link and was clicked.
fn section_heading(
    ui: &Ui,
    ctx: &Ctx,
    at: Pos2,
    width: f32,
    title: &str,
    note: &str,
    link: Option<&str>,
) -> bool {
    let palette = &ctx.theme.palette;
    let title = layout(
        ui,
        title,
        display(13.0, 550),
        palette.text,
        -0.286,
        f32::INFINITY,
    );
    let title_width = title.size().x;
    put(ui, title, at.x, at.y + 6.5, 18.85);
    let note = layout(
        ui,
        note,
        sans(11.0, 400),
        palette.text_secondary,
        0.0,
        (width - title_width - 12.0).max(0.0),
    );
    let x = at.x + width - note.size().x;
    let rect = put(ui, note, x, at.y + 8.0, 15.95);
    match link {
        Some(id) => ui
            .interact(rect.expand(2.0), ui.scope_id().with(id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked(),
        None => false,
    }
}

fn surface(ui: &Ui, theme: &Theme, rect: Rect, radius: u8) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(radius), theme.palette.surface);
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, theme.palette.border),
        StrokeKind::Inside,
    );
}

fn hline(ui: &Ui, theme: &Theme, x0: f32, x1: f32, y: f32) {
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + 1.0)),
        CornerRadius::ZERO,
        theme.palette.border,
    );
}

/// `.universal-connection` (SignalHome.tsx): state, selected server, session, routing summary.
fn connection_card(ui: &Ui, ctx: &Ctx, actions: &mut Vec<Action>, rect: Rect) {
    let theme = ctx.theme;
    let palette = &theme.palette;
    surface(ui, theme, rect, 18);
    let x = rect.left() + 17.0; // 1 px border + 16 px padding
    let inner_right = rect.right() - 17.0;
    let connected = ctx.state == HomeState::Connected;

    // Top: eyebrow · h2 · meta line.
    let top = rect.top() + 13.0;
    let eyebrow = if connected {
        format!(
            "{} · {}",
            ctx.tr("VPN АКТИВЕН", "VPN ACTIVE"),
            ctx.mode_label()
        )
    } else {
        ctx.mode_label().to_owned()
    };
    let dot = if connected {
        palette.text
    } else {
        palette.text_secondary
    };
    ui.painter()
        .circle_filled(Pos2::new(x + 2.5, top + 7.5), 2.5, dot);
    put(
        ui,
        layout(
            ui,
            &eyebrow,
            sans(10.0, 400),
            palette.text_secondary,
            0.8,
            f32::INFINITY,
        ),
        x + 12.0,
        top,
        15.0,
    );
    let heading = if connected {
        ctx.tr("Вы подключены", "You are connected")
    } else {
        ctx.state_word()
    };
    put(
        ui,
        layout(
            ui,
            heading,
            display(22.0, 600),
            palette.text,
            -0.8,
            inner_right - x,
        ),
        x,
        top + 21.0,
        27.5,
    );
    let (meta, meta_color) =
        if let Some(error) = ctx.app.status.error.as_deref().filter(|_| !connected) {
            (error.to_owned(), palette.red)
        } else if connected {
            (
                ctx.tr("Через выбранный сервер", "Using the selected server")
                    .to_owned(),
                palette.text_secondary,
            )
        } else if ctx.state == HomeState::Connecting {
            (ctx.state_word().to_owned(), palette.text_secondary)
        } else if ctx.server.is_some() {
            (
                ctx.tr("Нажмите для подключения", "Press to connect")
                    .to_owned(),
                palette.text_secondary,
            )
        } else {
            (
                ctx.tr(
                    "Сначала добавьте профиль и выберите сервер.",
                    "Add a profile and select a server first.",
                )
                .to_owned(),
                palette.text_secondary,
            )
        };
    put(
        ui,
        layout(ui, &meta, sans(11.0, 400), meta_color, 0.0, inner_right - x),
        x,
        top + 51.5,
        17.6,
    );

    // Selected server: 77 px row between two hairlines.
    let row = Rect::from_min_max(
        Pos2::new(x, rect.top() + 94.0),
        Pos2::new(inner_right, rect.top() + 171.0),
    );
    let response = ui
        .interact(
            row,
            ui.scope_id().with("home-selected-server"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(ctx.tr("Серверы", "Servers"));
    if response.clicked() {
        actions.push(Action::Navigate(Screen::Servers));
    }
    hline(ui, theme, row.left(), row.right(), row.top());
    hline(ui, theme, row.left(), row.right(), row.bottom() - 1.0);
    let flag_box = Rect::from_min_size(Pos2::new(x, row.center().y - 18.0), Vec2::splat(36.0));
    ui.painter()
        .rect_filled(flag_box, CornerRadius::same(12), palette.surface_strong);
    match ctx.server.and_then(|row| flags::country_code(&row.name)) {
        Some(_) => {
            let flag = Rect::from_center_size(flag_box.center(), Vec2::new(25.0, 18.0));
            ui.painter().rect_filled(
                flag.translate(Vec2::new(0.0, 2.0)).expand(1.0),
                CornerRadius::same(5),
                Color32::from_black_alpha(if theme.dark { 40 } else { 24 }),
            );
            flags::paint(ui, flag, &ctx.server_name());
            ui.painter().rect_stroke(
                flag,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_white_alpha(41)),
                StrokeKind::Outside,
            );
        }
        None => paint_globe(ui.painter(), flag_box.center(), palette.text_secondary),
    }
    let copy_x = x + 50.0;
    let copy_width = row.right() - 28.0 - copy_x;
    let key = if connected && ctx.app.status.server_name.is_none() {
        ctx.tr("Авто · текущий сервер", "Auto · current server")
    } else {
        ctx.tr("Выбранный сервер", "Selected server")
    };
    let copy_top = row.top() + 11.0;
    put(
        ui,
        layout(
            ui,
            key,
            sans(10.0, 400),
            palette.text_secondary,
            0.0,
            copy_width,
        ),
        copy_x,
        copy_top,
        12.5,
    );
    put(
        ui,
        layout(
            ui,
            &ctx.server_name(),
            sans(13.0, 500),
            palette.text,
            0.0,
            copy_width,
        ),
        copy_x,
        copy_top + 15.5,
        19.5,
    );
    let protocol = ctx.server_protocol();
    let small = if protocol.is_empty() {
        ctx.profile_title.clone()
    } else {
        format!("{} · {}", ctx.profile_title, protocol)
    };
    put(
        ui,
        layout(
            ui,
            &small,
            sans(11.0, 400),
            palette.text_secondary,
            0.0,
            copy_width,
        ),
        copy_x,
        copy_top + 38.0,
        16.5,
    );
    icon(
        ui,
        ICON_CHEVRON_RIGHT,
        row.right() - 16.0,
        row.center().y - 8.0,
        16.0,
        palette.text,
    );

    // Session: two equal columns, 20 px apart.
    let session_top = rect.top() + 171.0 + 12.0;
    let half = (inner_right - x - 20.0) / 2.0;
    let cells = [
        (
            ICON_CLOCK,
            ctx.tr("Время сессии", "Session time"),
            Some(ctx.session_label()),
        ),
        (
            ICON_PULSE,
            ctx.tr("Пинг сервера", "Server latency"),
            ctx.ping_label(),
        ),
    ];
    for (index, (glyph, label, value)) in cells.into_iter().enumerate() {
        let cx = x + index as f32 * (half + 20.0);
        icon(
            ui,
            glyph,
            cx,
            session_top + 1.5,
            13.0,
            palette.text_secondary,
        );
        put(
            ui,
            layout(
                ui,
                label,
                sans(11.0, 400),
                palette.text_secondary,
                0.0,
                half - 18.0,
            ),
            cx + 18.0,
            session_top,
            15.95,
        );
        let value_top = session_top + 15.95 + 6.0;
        match value {
            // The ping is a `LatencyDisplay`: 11 px dim inside the 16 px value line.
            Some(text) if index == 0 => {
                put(
                    ui,
                    layout(ui, &text, sans(16.0, 500), palette.text, 0.0, half),
                    cx,
                    value_top,
                    22.4,
                );
            }
            Some(text) => {
                put(
                    ui,
                    layout(
                        ui,
                        &text,
                        sans(11.0, 400),
                        palette.text_secondary,
                        0.0,
                        half,
                    ),
                    cx,
                    value_top + 3.0,
                    15.4,
                );
            }
            None => {
                put(
                    ui,
                    layout(ui, "—", sans(11.0, 400), palette.text_secondary, 0.0, half),
                    cx,
                    value_top + 3.0,
                    15.4,
                );
            }
        }
    }

    // Routing summary: link to /routing pinned to the card bottom.
    let route = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.bottom() - 61.0),
        Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
    );
    hline(ui, theme, route.left(), route.right(), route.top());
    let response = ui
        .interact(
            route,
            ui.scope_id().with("home-route-summary"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        actions.push(Action::Navigate(Screen::Routing));
    }
    let mid = route.top() + 1.0 + 29.5;
    icon(ui, ICON_ROUTE, x, mid - 8.0, 16.0, palette.text);
    let text_x = x + 28.0;
    let text_width = inner_right - 28.0 - text_x;
    put(
        ui,
        layout(
            ui,
            ctx.tr("Маршрутизация", "Routing"),
            sans(11.0, 500),
            palette.text,
            0.0,
            text_width,
        ),
        text_x,
        mid - 17.0,
        15.95,
    );
    put(
        ui,
        layout(
            ui,
            &route_tiles(ctx),
            sans(10.0, 400),
            palette.text_secondary,
            0.0,
            text_width,
        ),
        text_x,
        mid + 2.0,
        16.0,
    );
    icon(
        ui,
        ICON_CHEVRON_RIGHT,
        inner_right - 16.0,
        mid - 8.0,
        16.0,
        palette.text,
    );
}

/// `signalTiles` values joined: mode · protection · app exceptions.
fn route_tiles(ctx: &Ctx) -> String {
    let protection = if ctx.app.settings.kill_switch {
        "Kill Switch".to_owned()
    } else {
        ctx.tr("Выключена", "Off").to_owned()
    };
    let rules = ctx.app.app_rules.iter().filter(|rule| rule.enabled).count();
    let exceptions = if rules > 0 {
        format!("{rules} {}", ctx.tr("правил", "rules"))
    } else {
        ctx.tr("не заданы", "none").to_owned()
    };
    format!("{} · {} · {}", ctx.mode_label(), protection, exceptions)
}

// ── Subscription cards (`SignalProfileCard`, collapsed) ──────────────────────

const EMPTY_HEIGHT: f32 = 128.0;

fn has_info(row: &SubscriptionRow) -> bool {
    row.used_bytes.is_some() || row.total_bytes.is_some() || row.expire.is_some()
}

fn has_quota(row: &SubscriptionRow) -> bool {
    row.total_bytes.is_some_and(|total| total > 0)
}

/// 1 + 16 + head 48 + 14 + summary 16 + (desc? 22) + (quota? 42 | 14) + footer 40 + 16 + 1.
fn subscription_height_with_meta(
    row: &SubscriptionRow,
    meta: Option<&crate::model::SubMeta>,
) -> f32 {
    let has_desc = meta.is_some_and(|m| !m.description.trim().is_empty());
    let desc_h = if has_desc { 22.0 } else { 0.0 };
    let middle = if has_quota(row) { 42.0 } else { 14.0 };
    1.0 + 16.0 + 48.0 + 14.0 + 16.0 + desc_h + middle + 40.0 + 16.0 + 1.0
}

fn subscription_card(
    ui: &Ui,
    ctx: &Ctx,
    actions: &mut Vec<Action>,
    rect: Rect,
    row: &SubscriptionRow,
    index: usize,
) {
    let theme = ctx.theme;
    let palette = &theme.palette;
    surface(ui, theme, rect, 18);
    let x = rect.left() + 17.0;
    let right = rect.right() - 17.0;
    let top = rect.top() + 17.0;
    let id = ui.scope_id().with(("home-sub", &row.url));

    // Head: logo, name + server count, disclosure and info buttons.
    let logo = Rect::from_min_size(Pos2::new(x, top + 5.0), Vec2::splat(38.0));
    let (logo_fill, logo_ink) = if index.is_multiple_of(2) {
        (palette.accent, palette.on_accent())
    } else {
        (palette.surface_strong, palette.text)
    };
    ui.painter()
        .rect_filled(logo, CornerRadius::same(12), logo_fill);
    ui.painter().rect_stroke(
        logo,
        CornerRadius::same(12),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    let name = if row.name.trim().is_empty() {
        ctx.tr("Подписка", "Subscription").to_owned()
    } else {
        row.name.trim().to_owned()
    };
    let initials: String = name.chars().take(2).collect::<String>().to_uppercase();
    let initials = layout(ui, &initials, sans(14.0, 650), logo_ink, 0.0, f32::INFINITY);
    let at = logo.center() - initials.size() * 0.5;
    ui.painter().galley(at, initials, logo_ink);

    let buttons_left = right - 44.0 - 6.0 - 44.0;
    let copy_x = x + 50.0;
    let copy_width = buttons_left - 6.0 - copy_x;
    put(
        ui,
        layout(ui, &name, sans(14.0, 600), palette.text, -0.14, copy_width),
        copy_x,
        top + 4.0,
        19.6,
    );
    let count = ctx.app.lang.count(
        row.servers,
        ["сервер", "сервера", "серверов"],
        "server",
        "servers",
    );
    put(
        ui,
        layout(
            ui,
            &count,
            mono(11.0),
            palette.text_secondary,
            0.0,
            copy_width,
        ),
        copy_x,
        top + 27.0,
        15.95,
    );
    let toggle = Rect::from_min_max(Pos2::new(x, top), Pos2::new(buttons_left - 6.0, top + 48.0));
    if ui
        .interact(toggle, id.with("open"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        actions.push(Action::Navigate(Screen::Servers));
    }
    let buttons = [
        (
            ICON_CHEVRON_DOWN,
            ctx.tr("Показать серверы", "Show servers"),
            Screen::Servers,
        ),
        (
            ICON_INFO,
            ctx.tr("Описание", "Description"),
            Screen::Profiles,
        ),
    ];
    for (slot, (glyph, tip, screen)) in buttons.into_iter().enumerate() {
        let button = Rect::from_min_size(
            Pos2::new(buttons_left + slot as f32 * 50.0, top + 2.0),
            Vec2::splat(44.0),
        );
        let response = ui
            .interact(button, id.with(("icon", slot)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip);
        if response.hovered() {
            ui.painter()
                .rect_filled(button, CornerRadius::same(12), palette.surface_strong);
        }
        // React draws these without a visible frame (transparent border) until hovered.
        icon(
            ui,
            glyph,
            button.center().x - 9.0,
            button.center().y - 9.0,
            18.0,
            palette.text_secondary,
        );
        if response.clicked() {
            actions.push(Action::Navigate(screen));
        }
    }

    let meta = ctx.app.extras.sub_meta.get(&row.url);

    // Summary: remaining / total traffic, percentage and expiry term.
    let summary_top = top + 48.0 + 14.0;
    let traffic = if let Some(total) = row.total_bytes.filter(|t| *t > 0) {
        let used = row.used_bytes.unwrap_or(0);
        let pct = ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0).round() as u32;
        format!("{} ({pct}%)", traffic_label(row))
    } else {
        traffic_label(row)
    };
    let term = term_label(ctx, row);
    let mut item_x = x;
    for (glyph, text) in [(ICON_TRAFFIC, traffic), (ICON_CALENDAR, term)] {
        icon(
            ui,
            glyph,
            item_x,
            summary_top + 1.5,
            13.0,
            palette.text_secondary,
        );
        let galley = layout(
            ui,
            &text,
            sans(11.0, 400),
            palette.text_secondary,
            0.0,
            (right - item_x - 18.0).max(0.0),
        );
        let width = galley.size().x;
        put(ui, galley, item_x + 18.0, summary_top, 15.95);
        item_x += 18.0 + width + 18.0;
    }

    let mut cur_y = summary_top + 18.0;
    if let Some(desc) = meta.map(|m| m.description.trim()).filter(|d| !d.is_empty()) {
        let one_line = desc.lines().next().unwrap_or(desc).trim();
        put(
            ui,
            layout(ui, one_line, sans(11.0, 400), palette.text_secondary, 0.0, right - x),
            x,
            cur_y + 4.0,
            16.0,
        );
        cur_y += 22.0;
    }

    // Quota bar: rounded 4 px track with accent / warn / red fill + used/total label.
    if let (Some(total), true) = (row.total_bytes, has_quota(row)) {
        let used_bytes = row.used_bytes.unwrap_or(0);
        let frac = (used_bytes as f32 / total as f32).clamp(0.0, 1.0);
        let bar_color = if frac >= 0.90 {
            palette.red
        } else if frac >= 0.75 {
            palette.amber
        } else {
            palette.accent
        };
        let used_label = format!(
            "{}: {} · {}: {}",
            ctx.tr("Использовано", "Used"),
            format_bytes(used_bytes as f64),
            ctx.tr("Осталось", "Left"),
            format_bytes(total.saturating_sub(used_bytes) as f64),
        );
        put(
            ui,
            layout(ui, &used_label, sans(10.5, 400), palette.text_secondary, 0.0, right - x),
            x,
            cur_y + 4.0,
            15.0,
        );
        let bar = Rect::from_min_size(
            Pos2::new(x, cur_y + 23.0),
            Vec2::new(right - x, 4.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), palette.border);
        let mut fill = bar;
        fill.set_width((bar.width() * frac).max(if frac > 0.0 { 4.0 } else { 0.0 }));
        ui.painter()
            .rect_filled(fill, CornerRadius::same(2), bar_color);
    }

    // Footer pinned to the card bottom: Ping, Refresh, Renew/Site (if URL), last update time.
    let footer_top = rect.bottom() - 17.0 - 36.0;
    let ping_busy = ctx.app.busy == Some(Busy::Ping);
    let refresh_busy = ctx.app.busy == Some(Busy::Subscription);
    let ping_label = if ping_busy {
        ctx.tr("Отмена", "Cancel")
    } else {
        ctx.tr("Пинг", "Ping")
    };
    let mut bx = x;
    let footer = [
        (ICON_PING, ping_label, Action::PingAll, !ping_busy),
        (
            ICON_REFRESH,
            ctx.tr("Обновить", "Refresh"),
            Action::RefreshSub(row.url.clone()),
            !refresh_busy,
        ),
    ];
    for (slot, (glyph, label, action, enabled)) in footer.into_iter().enumerate() {
        let text = layout(ui, label, sans(11.0, 500), palette.text, 0.0, f32::INFINITY);
        let width = 11.0 + 16.0 + 6.0 + text.size().x + 11.0;
        let button = Rect::from_min_size(Pos2::new(bx, footer_top), Vec2::new(width, 36.0));
        let response = ui
            .interact(button, id.with(("footer", slot)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let alpha = if enabled { 1.0 } else { 0.55 };
        let fill = if response.hovered() && enabled {
            palette.soft
        } else {
            palette.surface_strong
        };
        ui.painter()
            .rect_filled(button, CornerRadius::same(8), fade(fill, alpha));
        ui.painter().rect_stroke(
            button,
            CornerRadius::same(8),
            Stroke::new(1.0, fade(palette.border, alpha)),
            StrokeKind::Inside,
        );
        icon(
            ui,
            glyph,
            bx + 11.0,
            button.center().y - 8.0,
            16.0,
            fade(palette.text, alpha),
        );
        put(ui, text, bx + 11.0 + 16.0 + 6.0, button.top() + 10.0, 15.95);
        if response.clicked() && enabled {
            actions.push(action);
        }
        bx += width + 8.0;
    }
    let updated = layout(
        ui,
        &updated_label(ctx, row),
        sans(10.0, 400),
        palette.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let updated_reserve = updated.size().x + 12.0;
    let renew_url = meta
        .and_then(|m| m.website_url.as_ref().or(m.support_url.as_ref()))
        .cloned();
    if let Some(url) = renew_url {
        let label = if meta.and_then(|m| m.website_url.as_ref()).is_some() {
            ctx.tr("Продлить ↗", "Renew ↗")
        } else {
            ctx.tr("Поддержка ↗", "Support ↗")
        };
        let text = layout(ui, label, sans(11.0, 600), palette.on_accent(), 0.0, f32::INFINITY);
        let width = text.size().x + 22.0;
        if bx + width + updated_reserve <= right {
            let button = Rect::from_min_size(Pos2::new(bx, footer_top), Vec2::new(width, 36.0));
            let response = ui
                .interact(button, id.with("footer-renew"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if response.hovered() {
                widgets::lerp_color(palette.accent, palette.background, 0.08)
            } else {
                palette.accent
            };
            ui.painter()
                .rect_filled(button, CornerRadius::same(8), fill);
            put(ui, text, bx + 11.0, button.top() + 10.0, 15.95);
            if response.clicked() {
                actions.push(Action::OpenUrl(url));
            }
        }
    }
    let ux = right - updated.size().x;
    put(ui, updated, ux, footer_top + 10.5, 14.5);
}

fn empty_subscriptions(ui: &Ui, ctx: &Ctx, actions: &mut Vec<Action>, rect: Rect) {
    let palette = &ctx.theme.palette;
    surface(ui, ctx.theme, rect, 18);
    let x = rect.left() + 29.0;
    put(
        ui,
        layout(
            ui,
            ctx.tr("Серверов пока нет", "No servers yet"),
            sans(13.0, 400),
            palette.text_secondary,
            0.0,
            rect.width() - 58.0,
        ),
        x,
        rect.top() + 29.0,
        18.85,
    );
    let label = layout(
        ui,
        ctx.tr(
            "Сначала добавьте профиль и выберите сервер.",
            "Add a profile and select a server first.",
        ),
        sans(13.0, 700),
        palette.text,
        0.0,
        rect.width() - 58.0 - 32.0,
    );
    let button = Rect::from_min_size(
        Pos2::new(x, rect.top() + 29.0 + 18.85 + 16.0),
        Vec2::new(label.size().x + 32.0, 44.0),
    );
    let response = ui
        .interact(button, ui.scope_id().with("home-empty-add"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter()
        .rect_filled(button, CornerRadius::same(12), palette.surface_strong);
    ui.painter().rect_stroke(
        button,
        CornerRadius::same(12),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    put(ui, label, button.left() + 16.0, button.top() + 12.5, 18.85);
    if response.clicked() {
        actions.push(Action::Navigate(Screen::Profiles));
    }
}

/// `{left} / {total}` in React `formatBytes`, `∞` without a quota, `—` without info.
fn traffic_label(row: &SubscriptionRow) -> String {
    if !has_info(row) {
        return "—".into();
    }
    match row.total_bytes.filter(|total| *total > 0) {
        Some(total) => {
            let used = row.used_bytes.unwrap_or(0);
            format!(
                "{} / {}",
                format_bytes(total.saturating_sub(used) as f64),
                format_bytes(total as f64)
            )
        }
        None => "∞".into(),
    }
}

/// `formatSubscriptionTerm` → `formatExpire`: «30 нояб. 2026 г. (истекла)».
fn term_label(ctx: &Ctx, row: &SubscriptionRow) -> String {
    if !has_info(row) {
        return "—".into();
    }
    let Some(expire) = row.expire.filter(|value| *value > 0) else {
        return "∞".into();
    };
    let ms = expire * 1000;
    let days = (ms - ctx.now_millis as i64).div_euclid(86_400_000);
    let (year, month, day) = civil_date(ms + local_offset_minutes() * 60_000);
    let date = if ctx.ru {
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
        format!("{day:02} {} {year} г.", MONTHS[(month - 1) as usize])
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!("{} {day:02}, {year}", MONTHS[(month - 1) as usize])
    };
    let suffix = if days > 0 {
        if ctx.ru {
            format!("через {days} дн.")
        } else {
            format!("in {days} d.")
        }
    } else if days == 0 {
        ctx.tr("сегодня", "today").to_owned()
    } else {
        ctx.tr("истекла", "expired").to_owned()
    };
    format!("{date} ({suffix})")
}

/// Local `HH:MM` of the last refresh (`toLocaleTimeString` with 2-digit parts).
fn updated_label(ctx: &Ctx, row: &SubscriptionRow) -> String {
    if row.fetched_at_ms <= 0 {
        return "—".into();
    }
    // The core stores seconds; fixtures and older rows carry milliseconds.
    let ms = if row.fetched_at_ms < 100_000_000_000 {
        row.fetched_at_ms * 1000
    } else {
        row.fetched_at_ms
    };
    let local = ms + local_offset_minutes() * 60_000;
    let minutes = local.div_euclid(60_000).rem_euclid(24 * 60);
    let (hour, minute) = (minutes / 60, minutes % 60);
    if ctx.ru {
        format!("{hour:02}:{minute:02}")
    } else {
        let suffix = if hour < 12 { "AM" } else { "PM" };
        let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
        format!("{hour12:02}:{minute:02} {suffix}")
    }
}

/// React `formatBytes`: binary steps, English units, 2/1/0 decimals.
fn format_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        let rounded = (bytes * 100.0).round() / 100.0;
        return format!("{rounded} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    format!("{value:.digits$} {}", UNITS[unit])
}

/// Civil (year, month, day) of a UNIX millisecond timestamp.
fn civil_date(epoch_millis: i64) -> (i64, i64, i64) {
    let days = epoch_millis.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

// ── Local time zone (dates, «Вы здесь») ─────────────────────────────────────

struct LocalZone {
    offset_minutes: i64,
    iana: Option<String>,
}

fn local_zone() -> &'static LocalZone {
    static ZONE: OnceLock<LocalZone> = OnceLock::new();
    ZONE.get_or_init(read_local_zone)
}

pub(crate) fn local_offset_minutes() -> i64 {
    local_zone().offset_minutes
}

#[cfg(windows)]
fn read_local_zone() -> LocalZone {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation")
        .ok();
    // ActiveTimeBias: minutes to add to local time to get UTC (DST included).
    let bias = key
        .as_ref()
        .and_then(|key| key.get_value::<u32, _>("ActiveTimeBias").ok())
        .map(|value| value as i32 as i64)
        .unwrap_or(0);
    let name: Option<String> = key
        .as_ref()
        .and_then(|key| key.get_value("TimeZoneKeyName").ok());
    LocalZone {
        offset_minutes: -bias,
        iana: name
            .and_then(|name| windows_zone_to_iana(name.trim_end_matches('\0')).map(str::to_owned)),
    }
}

#[cfg(not(windows))]
fn read_local_zone() -> LocalZone {
    let offset_minutes = std::process::Command::new("date")
        .arg("+%z")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| {
            let text = text.trim();
            let sign = if text.starts_with('-') { -1 } else { 1 };
            let digits = text.trim_start_matches(['+', '-']);
            let hours: i64 = digits.get(..2)?.parse().ok()?;
            let minutes: i64 = digits.get(2..4)?.parse().ok()?;
            Some(sign * (hours * 60 + minutes))
        })
        .unwrap_or(0);
    let iana = std::env::var("TZ")
        .ok()
        .map(|value| value.trim_start_matches(':').to_owned())
        .filter(|value| value.contains('/'))
        .or_else(|| {
            let target = std::fs::read_link("/etc/localtime").ok()?;
            let text = target.to_string_lossy().into_owned();
            text.split("zoneinfo/").nth(1).map(str::to_owned)
        });
    LocalZone {
        offset_minutes,
        iana,
    }
}

#[cfg(windows)]
fn windows_zone_to_iana(name: &str) -> Option<&'static str> {
    Some(match name {
        "Russian Standard Time" => "Europe/Moscow",
        "Russia Time Zone 3" => "Europe/Samara",
        "Kaliningrad Standard Time" => "Europe/Kaliningrad",
        "Astrakhan Standard Time" => "Europe/Astrakhan",
        "Saratov Standard Time" => "Europe/Saratov",
        "Volgograd Standard Time" => "Europe/Volgograd",
        "Ekaterinburg Standard Time" => "Asia/Yekaterinburg",
        "Omsk Standard Time" => "Asia/Omsk",
        "N. Central Asia Standard Time" => "Asia/Novosibirsk",
        "Altai Standard Time" => "Asia/Barnaul",
        "Tomsk Standard Time" => "Asia/Tomsk",
        "North Asia Standard Time" => "Asia/Krasnoyarsk",
        "North Asia East Standard Time" => "Asia/Irkutsk",
        "Transbaikal Standard Time" => "Asia/Chita",
        "Yakutsk Standard Time" => "Asia/Yakutsk",
        "Vladivostok Standard Time" => "Asia/Vladivostok",
        "Sakhalin Standard Time" => "Asia/Sakhalin",
        "Magadan Standard Time" => "Asia/Magadan",
        "Russia Time Zone 11" => "Asia/Kamchatka",
        "Belarus Standard Time" => "Europe/Minsk",
        "FLE Standard Time" => "Europe/Kyiv",
        "E. Europe Standard Time" => "Europe/Chisinau",
        "GTB Standard Time" => "Europe/Bucharest",
        "W. Europe Standard Time" => "Europe/Berlin",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Central European Standard Time" => "Europe/Warsaw",
        "Romance Standard Time" => "Europe/Paris",
        "GMT Standard Time" => "Europe/London",
        "Turkey Standard Time" => "Europe/Istanbul",
        "Israel Standard Time" => "Asia/Jerusalem",
        "Arabian Standard Time" => "Asia/Dubai",
        "Caucasus Standard Time" => "Asia/Yerevan",
        "Georgian Standard Time" => "Asia/Tbilisi",
        "Azerbaijan Standard Time" => "Asia/Baku",
        "Iran Standard Time" => "Asia/Tehran",
        "West Asia Standard Time" => "Asia/Tashkent",
        "Central Asia Standard Time" => "Asia/Almaty",
        "Qyzylorda Standard Time" => "Asia/Qyzylorda",
        "India Standard Time" => "Asia/Kolkata",
        "SE Asia Standard Time" => "Asia/Bangkok",
        "China Standard Time" => "Asia/Shanghai",
        "Singapore Standard Time" => "Asia/Singapore",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "Korea Standard Time" => "Asia/Seoul",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        "Eastern Standard Time" => "America/New_York",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "Pacific Standard Time" => "America/Los_Angeles",
        "E. South America Standard Time" => "America/Sao_Paulo",
        _ => return None,
    })
}

// ── Speed card (connected only) ─────────────────────────────────────────────

fn speed_card(ui: &mut Ui, ctx: &Ctx) {
    let palette = &ctx.theme.palette;
    let stats = &ctx.app.stats;
    let width = ui.available_width();
    let two = ui.ctx().content_rect().width() >= 1000.0;
    let column = if two { (width - 20.0) / 2.0 } else { width };
    let telemetry = stats.connected;
    let height = if telemetry {
        20.0 + 18.85 + 20.0 + 16.0 + 4.0 + 34.0 + 4.0 + 16.0 + 20.0 + 2.0
    } else {
        20.0 + 18.85 + 8.0 + 18.85 + 20.0 + 2.0
    };
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let rect = Rect::from_min_size(row.min, Vec2::new(column, height));
    surface(ui, ctx.theme, rect, 18);
    let x = rect.left() + 21.0;
    let top = rect.top() + 21.0;
    put(
        ui,
        layout(
            ui,
            ctx.tr("Скорость соединения", "Connection speed"),
            sans(13.0, 600),
            palette.text,
            0.0,
            f32::INFINITY,
        ),
        x,
        top,
        18.85,
    );
    if !telemetry {
        put(
            ui,
            layout(
                ui,
                ctx.tr("Ожидаем данные от ядра", "Waiting for core measurements"),
                sans(12.0, 400),
                palette.text_secondary,
                0.0,
                column - 42.0,
            ),
            x,
            top + 18.85 + 8.0,
            18.85,
        );
        return;
    }
    let half = (column - 42.0 - 30.0) / 2.0;
    let cells = [
        (
            format!("↓ {}", ctx.tr("Приём", "Download")),
            stats.down_bps,
            stats.session_down,
        ),
        (
            format!("↑ {}", ctx.tr("Отдача", "Upload")),
            stats.up_bps,
            stats.session_up,
        ),
    ];
    for (index, (label, rate, total)) in cells.into_iter().enumerate() {
        let cx = x + index as f32 * (half + 30.0);
        let mut y = top + 18.85 + 20.0;
        put(
            ui,
            layout(
                ui,
                &label,
                sans(11.0, 400),
                palette.text_secondary,
                0.0,
                half,
            ),
            cx,
            y,
            16.0,
        );
        y += 20.0;
        let text = format_bytes(rate.max(0.0));
        let (value, unit) = text.split_once(' ').unwrap_or((text.as_str(), "B"));
        let value = layout(ui, value, sans(28.0, 600), palette.text, -0.84, half);
        let vw = value.size().x;
        put(ui, value, cx, y, 34.0);
        put(
            ui,
            layout(
                ui,
                &format!("{unit}/s"),
                mono(12.0),
                palette.text_secondary,
                0.0,
                half,
            ),
            cx + vw + 4.0,
            y + 9.0,
            18.0,
        );
        y += 38.0;
        let session = if ctx.ru {
            format!("за сессию {}", format_bytes(total as f64))
        } else {
            format!("{} this session", format_bytes(total as f64))
        };
        put(
            ui,
            layout(
                ui,
                &session,
                sans(10.0, 400),
                palette.text_secondary,
                0.0,
                half,
            ),
            cx,
            y,
            16.0,
        );
    }
}

// ── Map view (`HomeMap.tsx`) ────────────────────────────────────────────────

const MARKER_RADIUS: f32 = 21.0;
const TARGET_RADIUS: f32 = 26.0;
const EDGE_INSET: f32 = 24.0;
const ROUTE_MIN_SPAN: f32 = 25.0;
const LAT_MIN: f32 = -56.0;
const LAT_MAX: f32 = 80.0;

struct World {
    step: f32,
    /// Land cell centres: (lon, lat).
    land: Vec<(f32, f32)>,
    /// Precomputed 3D unit-sphere vectors for fast zero-trig 3D globe rendering.
    globe_land: Vec<[f32; 3]>,
    /// ISO2 → (lat, lon).
    countries: HashMap<String, (f32, f32)>,
    timezones: HashMap<String, (f32, f32)>,
}

fn world() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(|| {
        let json: serde_json::Value = serde_json::from_str(MAP_JSON).unwrap_or_default();
        let grid = &json["grid"];
        let step = grid["step"].as_f64().unwrap_or(1.0) as f32;
        let lon_west = grid["lonWest"].as_f64().unwrap_or(-180.0) as f32;
        let lat_north = grid["latNorth"].as_f64().unwrap_or(80.0) as f32;
        let cols = grid["cols"].as_u64().unwrap_or(360) as usize;
        let mut land = Vec::new();
        for (r, row) in json["land"].as_array().into_iter().flatten().enumerate() {
            let Some(row) = row.as_str() else { continue };
            let lat = lat_north - (r as f32 + 0.5) * step;
            for (nibble, ch) in row.chars().enumerate() {
                let value = ch.to_digit(16).unwrap_or(0);
                for bit in 0..4 {
                    if value & (8 >> bit) == 0 {
                        continue;
                    }
                    let c = nibble * 4 + bit;
                    if c < cols {
                        land.push((lon_west + (c as f32 + 0.5) * step, lat));
                    }
                }
            }
        }
        let points = |key: &str| -> HashMap<String, (f32, f32)> {
            json[key]
                .as_object()
                .map(|map| {
                    map.iter()
                        .filter_map(|(name, value)| {
                            let lat = value.get(0)?.as_f64()? as f32;
                            let lon = value.get(1)?.as_f64()? as f32;
                            Some((name.clone(), (lat, lon)))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let globe_land: Vec<[f32; 3]> = land
            .iter()
            .enumerate()
            .filter(|(idx, &(_, lat))| (*idx % 2 == 0) && ((lat.round() as i32) & 1 == 0))
            .map(|(_, &(lon, lat))| ll_to_vec3(lat, lon))
            .collect();
        World {
            step,
            land,
            globe_land,
            countries: points("countries"),
            timezones: points("timezones"),
        }
    })
}

/// «Вы здесь»: device time zone → its city, else Moscow (React `resolveHomeLocation`).
fn home_point(world: &World) -> (f32, f32) {
    local_zone()
        .iana
        .as_deref()
        .and_then(|zone| world.timezones.get(zone).copied())
        .unwrap_or((55.76, 37.62))
}

/// Centre (degrees), pixels per degree of latitude and the longitude factor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MapView {
    cx: f32,
    cy: f32,
    ppd: f32,
    kx: f32,
}

struct Viewport {
    lon_west: f32,
    lat_north: f32,
    px_lon: f32,
    px_lat: f32,
}

impl MapView {
    fn viewport(&self, width: f32, height: f32) -> Viewport {
        let px_lon = self.ppd * self.kx;
        Viewport {
            lon_west: self.cx - width / 2.0 / px_lon,
            lat_north: self.cy + height / 2.0 / self.ppd,
            px_lon,
            px_lat: self.ppd,
        }
    }
}

impl Viewport {
    fn project(&self, lat: f32, lon: f32) -> Vec2 {
        Vec2::new(
            (lon - self.lon_west) * self.px_lon,
            (self.lat_north - lat) * self.px_lat,
        )
    }
}

/// `fitView` of worldMap.ts: bbox of the points with padding, at least
/// `min_span` degrees of longitude, inside the given insets.
fn fit_view(points: &[(f32, f32)], width: f32, height: f32, min_span: f32) -> MapView {
    let (top, right, bottom, left) = (34.0, 30.0, 30.0, 30.0);
    let padding = 0.2;
    let inner_w = (width - left - right).max(80.0);
    let inner_h = (height - top - bottom).max(80.0);
    let lats = points.iter().map(|p| p.0);
    let lons = points.iter().map(|p| p.1);
    let south = lats.clone().fold(f32::INFINITY, f32::min);
    let north = lats.fold(f32::NEG_INFINITY, f32::max);
    let west = lons.clone().fold(f32::INFINITY, f32::min);
    let east = lons.fold(f32::NEG_INFINITY, f32::max);
    let (south, north, west, east) = if points.is_empty() {
        (30.0, 60.0, 0.0, 60.0)
    } else {
        (south, north, west, east)
    };
    let center_lat = (south + north) / 2.0;
    let kx = (center_lat.to_radians().cos()).max(0.35);
    let aspect = inner_w / inner_h.max(1.0);
    let mut span_x = ((east - west) * kx).max(min_span * kx);
    let mut span_y = (north - south).max(min_span * kx / aspect);
    span_x *= 1.0 + padding * 2.0;
    span_y *= 1.0 + padding * 2.0;
    if span_x / span_y > aspect {
        span_y = span_x / aspect;
    } else {
        span_x = span_y * aspect;
    }
    let center_lon = (west + east) / 2.0;
    let lon_west = center_lon - span_x / kx / 2.0;
    let mut lat_north = center_lat + span_y / 2.0;
    if lat_north > LAT_MAX + 6.0 {
        lat_north = LAT_MAX + 6.0;
    }
    if lat_north - span_y < LAT_MIN - 6.0 {
        lat_north = (LAT_MAX + 6.0).min(LAT_MIN - 6.0 + span_y);
    }
    let px_lat = inner_h / span_y;
    let px_lon = px_lat * kx;
    // Insets: the points fit the inner box, land covers the whole canvas.
    let lon_west = lon_west - left / px_lon;
    let lat_north = lat_north + top / px_lat;
    MapView {
        cx: lon_west + width / 2.0 / px_lon,
        cy: lat_north - height / 2.0 / px_lat,
        ppd: px_lat,
        kx,
    }
}

/// `clampView`: whole world at most, ~6° across at least; keep inside the data.
fn clamp_view(view: MapView, width: f32, height: f32) -> MapView {
    let min_ppd = (width / (360.0 * view.kx)).max(height / ((LAT_MAX - LAT_MIN) + 24.0)) * 0.98;
    let max_ppd = min_ppd.max(width.min(height) / 6.0);
    let ppd = view.ppd.clamp(min_ppd, max_ppd);
    let half_lon = width / 2.0 / (ppd * view.kx);
    let half_lat = height / 2.0 / ppd;
    let cx = if half_lon >= 180.0 {
        0.0
    } else {
        view.cx.clamp(-180.0 + half_lon, 180.0 - half_lon)
    };
    let (top, bottom) = (LAT_MAX + 8.0, LAT_MIN - 8.0);
    let cy = if half_lat * 2.0 >= top - bottom {
        (top + bottom) / 2.0
    } else {
        view.cy.clamp(bottom + half_lat, top - half_lat)
    };
    MapView {
        cx,
        cy,
        ppd,
        ..view
    }
}

fn arc_control(a: Vec2, b: Vec2) -> Vec2 {
    let mid = (a + b) * 0.5;
    let d = b - a;
    let length = d.length().max(1.0);
    let mut normal = Vec2::new(-d.y / length, d.x / length);
    if normal.y > 0.0 {
        normal = -normal;
    }
    mid + normal * (length * 0.28).min(160.0)
}

fn quad(a: Vec2, c: Vec2, b: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    a * (u * u) + c * (2.0 * u * t) + b * (t * t)
}

fn distance_to_polyline(p: Vec2, path: &[Vec2]) -> f32 {
    path.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let d = b - a;
            let len = d.length_sq();
            let t = if len > 0.0 {
                ((p - a).dot(d) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p - (a + d * t)).length()
        })
        .fold(f32::INFINITY, f32::min)
}

/// Point on the border of `rect` towards an off-screen marker, with the angle.
fn edge_anchor(p: Vec2, rect: Rect) -> Option<(Vec2, f32)> {
    if rect.contains(p.to_pos2()) {
        return None;
    }
    let center = rect.center().to_vec2();
    let d = p - center;
    let sx = if d.x == 0.0 {
        f32::INFINITY
    } else {
        ((if d.x > 0.0 { rect.right() } else { rect.left() }) - center.x) / d.x
    };
    let sy = if d.y == 0.0 {
        f32::INFINITY
    } else {
        ((if d.y > 0.0 { rect.bottom() } else { rect.top() }) - center.y) / d.y
    };
    let s = sx.min(sy);
    Some((center + d * s, d.y.atan2(d.x)))
}

struct Marker {
    at: Vec2,
    iso: String,
    weight: usize,
    /// Members (ISO codes) merged into this marker.
    members: Vec<String>,
    angle: f32,
}

/// Greedy screen-space clustering (`clusterMarkers`).
fn cluster(mut markers: Vec<Marker>, radius: f32) -> Vec<Marker> {
    markers.sort_by_key(|marker| std::cmp::Reverse(marker.weight));
    let mut clusters: Vec<Marker> = Vec::new();
    for marker in markers {
        if let Some(hit) = clusters
            .iter_mut()
            .find(|c| (c.at - marker.at).length() < radius * 2.0)
        {
            hit.members.extend(marker.members);
        } else {
            clusters.push(marker);
        }
    }
    let mut i = 0;
    while i < clusters.len() {
        let mut j = clusters.len() - 1;
        while j > i {
            if (clusters[i].at - clusters[j].at).length() < radius * 2.0 {
                let merged = clusters.remove(j);
                clusters[i].members.extend(merged.members);
            }
            j -= 1;
        }
        i += 1;
    }
    clusters
}

fn country_name(iso: &str, ru: bool) -> String {
    let (ru_name, en_name) = match iso {
        "RU" => ("Россия", "Russia"),
        "NL" => ("Нидерланды", "Netherlands"),
        "DE" => ("Германия", "Germany"),
        "FI" => ("Финляндия", "Finland"),
        "JP" => ("Япония", "Japan"),
        "US" => ("Соединенные Штаты", "United States"),
        "GB" => ("Великобритания", "United Kingdom"),
        "FR" => ("Франция", "France"),
        "SE" => ("Швеция", "Sweden"),
        "PL" => ("Польша", "Poland"),
        "TR" => ("Турция", "Türkiye"),
        "SG" => ("Сингапур", "Singapore"),
        "HK" => ("Гонконг (САР)", "Hong Kong SAR China"),
        "KR" => ("Республика Корея", "South Korea"),
        "CA" => ("Канада", "Canada"),
        "CH" => ("Швейцария", "Switzerland"),
        "AT" => ("Австрия", "Austria"),
        "CZ" => ("Чехия", "Czechia"),
        "IT" => ("Италия", "Italy"),
        "ES" => ("Испания", "Spain"),
        "NO" => ("Норвегия", "Norway"),
        "DK" => ("Дания", "Denmark"),
        "RO" => ("Румыния", "Romania"),
        "UA" => ("Украина", "Ukraine"),
        "KZ" => ("Казахстан", "Kazakhstan"),
        "AE" => ("ОАЭ", "United Arab Emirates"),
        _ => return iso.to_owned(),
    };
    if ru { ru_name } else { en_name }.to_owned()
}

/// A round flag: the 1×1 flag square with the corners masked by `ring` colour.
fn round_flag(ui: &Ui, center: Pos2, radius: f32, name: &str, ring: Color32) {
    let square = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    flags::paint(ui, square, name);
    let outer = radius * std::f32::consts::SQRT_2 + 0.5;
    ui.painter().circle_stroke(
        center,
        (radius + outer) * 0.5,
        Stroke::new(outer - radius + 0.5, ring),
    );
}

#[derive(Clone, Copy)]
struct MapMemory {
    manual: Option<MapView>,
    globe_yaw: Option<f32>,
    globe_pitch: Option<f32>,
    globe_vel_yaw: f32,
    globe_vel_pitch: f32,
    globe_zoom: f32,
    globe_morph: f32,
    switch_cooldown_until: f64,
    last_time: f64,
}

impl Default for MapMemory {
    fn default() -> Self {
        Self {
            manual: None,
            globe_yaw: None,
            globe_pitch: None,
            globe_vel_yaw: 0.0,
            globe_vel_pitch: 0.0,
            globe_zoom: 1.0,
            globe_morph: 0.0,
            switch_cooldown_until: 0.0,
            last_time: 0.0,
        }
    }
}

/// Append a tiny crisp dot to a single batched `egui::Mesh` (4-vertex quad or 6-gon)
/// instead of thousands of individual `painter.circle_filled` calls.
#[inline]
fn push_mesh_dot(mesh: &mut egui::Mesh, center: Pos2, radius: f32, color: Color32, hex: bool) {
    let base = mesh.vertices.len() as u32;
    if hex {
        const COS6: [f32; 6] = [1.0, 0.5, -0.5, -1.0, -0.5, 0.5];
        const SIN6: [f32; 6] = [0.0, 0.866_025_4, 0.866_025_4, 0.0, -0.866_025_4, -0.866_025_4];
        mesh.colored_vertex(center, color);
        for k in 0..6 {
            mesh.colored_vertex(
                Pos2::new(center.x + COS6[k] * radius, center.y + SIN6[k] * radius),
                color,
            );
        }
        for k in 0..6u32 {
            mesh.add_triangle(base, base + 1 + k, base + 1 + (k + 1) % 6);
        }
    } else {
        let r = radius * 1.08;
        mesh.colored_vertex(Pos2::new(center.x - r, center.y - r), color);
        mesh.colored_vertex(Pos2::new(center.x + r, center.y - r), color);
        mesh.colored_vertex(Pos2::new(center.x + r, center.y + r), color);
        mesh.colored_vertex(Pos2::new(center.x - r, center.y + r), color);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
}

/// Top-left status pill + 1-click Map / 3D-Globe toggle shared by both modes so nothing flickers.
fn paint_map_top_left_bar(
    ui: &Ui,
    ctx: &Ctx,
    painter: &egui::Painter,
    frame: Rect,
    is_globe: bool,
) -> bool {
    let palette = &ctx.theme.palette;
    let connected = ctx.state == HomeState::Connected;
    let connecting = ctx.state == HomeState::Connecting;
    let word = if connected {
        ctx.tr("ЗАЩИЩЕНО", "PROTECTED")
    } else if connecting {
        ctx.tr("ПОДКЛЮЧЕНИЕ", "CONNECTING")
    } else {
        ctx.tr("ОТКЛЮЧЕНО", "DISCONNECTED")
    };
    let label = layout(
        ui,
        word,
        sans(10.0, 700),
        if connected {
            palette.accent
        } else {
            palette.text_secondary
        },
        0.8,
        f32::INFINITY,
    );
    let pill_r = Rect::from_min_size(
        Pos2::new(frame.left() + 12.0, frame.top() + 12.0),
        Vec2::new(label.size().x + 28.0, 28.0),
    );
    painter.rect_filled(pill_r, CornerRadius::same(14), fade(palette.surface, 0.90));
    painter.rect_stroke(
        pill_r,
        CornerRadius::same(14),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    let dot = Pos2::new(pill_r.left() + 12.0, pill_r.center().y);
    painter.circle_filled(
        dot,
        3.5,
        if connected {
            palette.accent
        } else if connecting {
            palette.amber
        } else {
            palette.text_secondary
        },
    );
    painter.galley(
        Pos2::new(pill_r.left() + 20.0, pill_r.center().y - label.size().y * 0.5),
        label,
        palette.text,
    );

    // Compact 1-click mode toggle right beside status pill
    let mode_text = if is_globe {
        ctx.tr("Карта", "Map")
    } else {
        ctx.tr("3D-шар", "3D Globe")
    };
    let mode_galley = layout(ui, mode_text, sans(10.5, 600), palette.text, 0.2, f32::INFINITY);
    let btn_r = Rect::from_min_size(
        Pos2::new(pill_r.right() + 8.0, frame.top() + 12.0),
        Vec2::new(mode_galley.size().x + 20.0, 28.0),
    );
    let hit = ui
        .interact(
            btn_r,
            ui.scope_id().with("home-map-mode-toggle"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if is_globe {
            ctx.tr("Переключить на плоскую карту", "Switch to flat world map")
        } else {
            ctx.tr("Свернуть в 3D-глобус", "Fold into interactive 3D globe")
        });
    let fill = if hit.hovered() {
        palette.surface_strong
    } else {
        fade(palette.surface, 0.90)
    };
    painter.rect_filled(btn_r, CornerRadius::same(14), fill);
    painter.rect_stroke(
        btn_r,
        CornerRadius::same(14),
        Stroke::new(1.0, if hit.hovered() { palette.accent } else { palette.border }),
        StrokeKind::Inside,
    );
    painter.galley(
        btn_r.center() - mode_galley.size() * 0.5,
        mode_galley,
        palette.text,
    );
    hit.clicked()
}

fn ll_to_vec3(lat_deg: f32, lon_deg: f32) -> [f32; 3] {
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    let cl = lat.cos();
    [cl * lon.cos(), lat.sin(), cl * lon.sin()]
}

fn project_sphere(
    lat_deg: f32,
    lon_deg: f32,
    cam_lat_deg: f32,
    cam_lon_deg: f32,
    center: Pos2,
    radius: f32,
) -> Option<(Pos2, f32)> {
    let d_lon = (lon_deg - cam_lon_deg).to_radians();
    let lat = lat_deg.to_radians();
    let cam_lat = cam_lat_deg.to_radians();
    let (sl, cl) = lat.sin_cos();
    let (sc, cc) = cam_lat.sin_cos();
    let (sdl, cdl) = d_lon.sin_cos();
    let z = sc * sl + cc * cl * cdl;
    if z < -0.04 {
        return None;
    }
    let x = cl * sdl;
    let y = cc * sl - sc * cl * cdl;
    Some((Pos2::new(center.x + x * radius, center.y - y * radius), z))
}

fn project_vec3(v: [f32; 3], cam_lat_deg: f32, cam_lon_deg: f32, center: Pos2, radius: f32) -> (Pos2, f32) {
    let cam_lon = cam_lon_deg.to_radians();
    let cam_lat = cam_lat_deg.to_radians();
    let (slon, clon) = cam_lon.sin_cos();
    let (sc, cc) = cam_lat.sin_cos();
    // Rotate around Y by -cam_lon so cam_lon aligns with +X.
    let rx = v[0] * clon + v[2] * slon;
    let rz = -v[0] * slon + v[2] * clon;
    let ry = v[1];
    // Rotate around Z/horizon by cam_lat.
    let z = cc * rx + sc * ry;
    let y = cc * ry - sc * rx;
    let x = rz;
    (Pos2::new(center.x + x * radius, center.y - y * radius), z)
}

enum ZoomControlClick {
    ZoomIn,
    ZoomOut,
    Reset,
}

fn paint_zoom_tools(
    ui: &Ui,
    ctx: &Ctx,
    painter: &egui::Painter,
    frame: Rect,
    show_reset: bool,
    is_globe: bool,
    id_salt: &str,
) -> Option<ZoomControlClick> {
    let palette = &ctx.theme.palette;
    let mut clicked = None;
    let tools = [
        (
            "+",
            ZoomControlClick::ZoomIn,
            if is_globe {
                ctx.tr("Приблизить (развернуть карту)", "Zoom in (expand to map)")
            } else {
                ctx.tr("Приблизить", "Zoom in")
            },
        ),
        (
            "−",
            ZoomControlClick::ZoomOut,
            if is_globe {
                ctx.tr("Отдалить", "Zoom out")
            } else {
                ctx.tr("Отдалить (до конца → 3D-шар)", "Zoom out (to limit → 3D globe)")
            },
        ),
    ];
    for (slot, (label, action, tip)) in tools.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(
                frame.right() - 12.0 - 32.0,
                frame.top() + 12.0 + slot as f32 * 38.0,
            ),
            Vec2::splat(32.0),
        );
        let hit = ui
            .interact(rect, ui.scope_id().with((id_salt, slot)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip);
        let fill = if hit.hovered() {
            palette.surface_strong
        } else {
            fade(palette.surface, 0.88)
        };
        painter.rect_filled(rect, CornerRadius::same(10), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        let text = layout(ui, label, sans(18.0, 400), palette.text, 0.0, f32::INFINITY);
        painter.galley(rect.center() - text.size() * 0.5, text, palette.text);
        if hit.clicked() {
            clicked = Some(action);
        }
    }
    if show_reset {
        let rect = Rect::from_min_size(
            Pos2::new(frame.right() - 44.0, frame.top() + 12.0 + 76.0),
            Vec2::splat(32.0),
        );
        let hit = ui
            .interact(rect, ui.scope_id().with((id_salt, "reset")), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(ctx.tr("Показать маршрут", "Reset view"));
        let fill = if hit.hovered() {
            palette.surface_strong
        } else {
            fade(palette.surface, 0.88)
        };
        painter.rect_filled(rect, CornerRadius::same(10), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        icons::paint(
            ui,
            ICON_REFRESH,
            Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
            palette.text,
        );
        if hit.clicked() {
            clicked = Some(ZoomControlClick::Reset);
        }
    }
    clicked
}

struct GlobeTarget<'a> {
    home: (f32, f32),
    route_end: Option<(f32, f32)>,
    target_iso: Option<&'a str>,
    groups: &'a [(String, Vec<&'a ServerRow>)],
}

#[allow(clippy::too_many_arguments)]
fn paint_globe_scene(
    ui: &mut Ui,
    ctx: &Ctx,
    world: &World,
    frame: Rect,
    target: &GlobeTarget<'_>,
    memory: &mut MapMemory,
    dt: f32,
    now_sec: f64,
    actions: &mut Vec<Action>,
) {
    let home = target.home;
    let route_end = target.route_end;
    let target_iso = target.target_iso;
    let groups = target.groups;
    let theme = ctx.theme;
    let palette = &theme.palette;
    let clip = frame.intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);

    let auto_lon = match route_end {
        Some(end) => {
            let d = (end.1 - home.1).rem_euclid(360.0);
            let d = if d > 180.0 { d - 360.0 } else { d };
            home.1 + d * 0.45
        }
        None => home.1,
    };
    let auto_lat = match route_end {
        Some(end) => ((home.0 + end.0) * 0.5).clamp(-55.0, 55.0),
        None => home.0.clamp(-55.0, 55.0),
    };

    let response = ui.interact(
        frame,
        ui.scope_id().with("home-globe-frame"),
        Sense::click_and_drag(),
    );
    if response.dragged() {
        let delta = response.drag_delta();
        let dyaw = -delta.x * 0.34;
        let dpitch = delta.y * 0.28;
        let yaw = memory.globe_yaw.unwrap_or(auto_lon) + dyaw;
        let pitch = (memory.globe_pitch.unwrap_or(auto_lat) + dpitch).clamp(-75.0, 75.0);
        memory.globe_yaw = Some(yaw);
        memory.globe_pitch = Some(pitch);
        if dt > 0.0005 {
            memory.globe_vel_yaw = (dyaw / dt).clamp(-220.0, 220.0);
            memory.globe_vel_pitch = (dpitch / dt).clamp(-160.0, 160.0);
        }
    } else if memory.globe_vel_yaw.abs() > 0.5 || memory.globe_vel_pitch.abs() > 0.5 {
        let yaw = memory.globe_yaw.unwrap_or(auto_lon) + memory.globe_vel_yaw * dt;
        let pitch = (memory.globe_pitch.unwrap_or(auto_lat) + memory.globe_vel_pitch * dt)
            .clamp(-75.0, 75.0);
        memory.globe_yaw = Some(yaw);
        memory.globe_pitch = Some(pitch);
        let decay = (-dt * 5.8).exp();
        memory.globe_vel_yaw *= decay;
        memory.globe_vel_pitch *= decay;
        ui.ctx().request_repaint();
    } else {
        memory.globe_vel_yaw = 0.0;
        memory.globe_vel_pitch = 0.0;
    }
    if response.double_clicked() {
        memory.globe_yaw = None;
        memory.globe_pitch = None;
        memory.globe_vel_yaw = 0.0;
        memory.globe_vel_pitch = 0.0;
        memory.globe_zoom = 1.0;
    }

    // Intercept wheel scroll anywhere inside `frame` (including over flags/controls)
    // so the outer page ScrollArea never fights map zooming.
    let mut zoom_delta = 0.0_f32;
    if ui.rect_contains_pointer(frame) {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            zoom_delta += scroll;
            ui.input_mut(|input| {
                input.smooth_scroll_delta = Vec2::ZERO;
                input
                    .events
                    .retain(|ev| !matches!(ev, egui::Event::MouseWheel { .. }));
            });
        }
    }

    let time = now_sec as f32;
    let connected = ctx.state == HomeState::Connected;
    let connecting = ctx.state == HomeState::Connecting;
    let idle_drift = if memory.globe_yaw.is_none() && (connected || connecting) {
        ui.ctx().request_repaint();
        (time * 0.35).sin() * 6.0
    } else {
        0.0
    };
    let cam_lon = memory.globe_yaw.unwrap_or(auto_lon) + idle_drift;
    let cam_lat = memory.globe_pitch.unwrap_or(auto_lat);

    let center = frame.center();
    let zoom_scale = memory.globe_zoom.clamp(0.76, 1.24);
    let morph_scale = 0.90 + 0.10 * memory.globe_morph;
    let radius = (frame.height().min(frame.width()) * 0.42 * zoom_scale * morph_scale).clamp(84.0, 185.0);

    // Outer sphere atmospheric glow & shaded orb.
    for ring in 0..3 {
        let glow_r = radius + 6.0 + ring as f32 * 8.0;
        painter.circle_filled(
            center,
            glow_r,
            fade(palette.accent, if connected { 0.045 } else { 0.02 }),
        );
    }
    let orb_fill = if theme.dark {
        widgets::lerp_color(palette.surface, palette.background_deep, 0.38)
    } else {
        widgets::lerp_color(palette.surface, palette.background, 0.25)
    };
    painter.circle_filled(center, radius, orb_fill);
    {
        let hl = center + Vec2::new(-radius * 0.3, -radius * 0.35);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(hl, fade(palette.text, if theme.dark { 0.06 } else { 0.10 }));
        let segs = 48;
        for step in 0..=segs {
            let a = step as f32 / segs as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(
                center + Vec2::new(a.cos() * radius, a.sin() * radius),
                Color32::TRANSPARENT,
            );
        }
        for step in 0..segs {
            mesh.add_triangle(0, step + 1, step + 2);
        }
        painter.add(Shape::mesh(mesh));
    }
    painter.circle_stroke(center, radius, Stroke::new(1.0, fade(palette.border, 0.9)));

    // Subtle latitude grid lines on front hemisphere.
    let grid_color = fade(palette.text, if theme.dark { 0.06 } else { 0.08 });
    for &lat in &[-30.0_f32, 0.0, 30.0, 60.0] {
        let mut pts = Vec::new();
        for step in 0..=72 {
            let lon = -180.0 + step as f32 * 5.0;
            if let Some((p, _)) = project_sphere(lat, lon, cam_lat, cam_lon, center, radius) {
                pts.push(p);
            } else if pts.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut pts), Stroke::new(0.8, grid_color)));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, Stroke::new(0.8, grid_color)));
        }
    }

    // Fast zero-trig batched-Mesh 3D dotted continents (1 draw call instead of thousands).
    let (slon, clon) = cam_lon.to_radians().sin_cos();
    let (sc, cc) = cam_lat.to_radians().sin_cos();
    let dot_base = if theme.dark { 0.42 } else { 0.36 };
    let mut land_mesh = egui::Mesh::default();
    land_mesh.vertices.reserve(world.globe_land.len() * 2);
    land_mesh.indices.reserve(world.globe_land.len() * 3);
    for &v in &world.globe_land {
        let rx = v[0] * clon + v[2] * slon;
        let z = cc * rx + sc * v[1];
        if z < -0.02 {
            continue;
        }
        let x = -v[0] * slon + v[2] * clon;
        let y = cc * v[1] - sc * rx;
        let p = Pos2::new(center.x + x * radius, center.y - y * radius);
        let depth = z.clamp(0.0, 1.0);
        let alpha = (0.12 + dot_base * depth.powf(0.8)).min(0.66);
        let r = (0.72 + 0.62 * depth).clamp(0.7, 1.38);
        push_mesh_dot(&mut land_mesh, p, r, fade(palette.text, alpha), false);
    }
    if !land_mesh.is_empty() {
        painter.add(Shape::mesh(land_mesh));
    }

    // 3D great-circle route arc with elevated midpoint.
    let home_pos = project_sphere(home.0, home.1, cam_lat, cam_lon, center, radius);
    let end_pos = route_end.and_then(|end| project_sphere(end.0, end.1, cam_lat, cam_lon, center, radius));
    if let Some(end_pt) = route_end {
        let v0 = ll_to_vec3(home.0, home.1);
        let v1 = ll_to_vec3(end_pt.0, end_pt.1);
        let dot_v = (v0[0] * v1[0] + v0[1] * v1[1] + v0[2] * v1[2]).clamp(-1.0, 1.0);
        let omega = dot_v.acos();
        let steps = 40usize;
        let mut arc_pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let s = if omega > 0.001 {
                let sin_o = omega.sin();
                let a = ((1.0 - f) * omega).sin() / sin_o;
                let b = (f * omega).sin() / sin_o;
                [v0[0] * a + v1[0] * b, v0[1] * a + v1[1] * b, v0[2] * a + v1[2] * b]
            } else {
                v0
            };
            let elev = 1.0 + 0.16 * (std::f32::consts::PI * f).sin();
            let lifted = [s[0] * elev, s[1] * elev, s[2] * elev];
            let (pt, z) = project_vec3(lifted, cam_lat, cam_lon, center, radius);
            if z > -0.15 {
                arc_pts.push(pt);
            }
        }
        if arc_pts.len() >= 2 {
            if connected || connecting {
                painter.add(Shape::line(
                    arc_pts.clone(),
                    Stroke::new(5.5, fade(palette.accent, 0.25)),
                ));
                painter.add(Shape::line(
                    arc_pts.clone(),
                    Stroke::new(2.2, palette.accent),
                ));
                if connected {
                    ui.ctx().request_repaint();
                    let k_count = 6;
                    for k in 0..k_count {
                        let idx_f = ((time * 0.45 + k as f32 / k_count as f32).fract())
                            * (arc_pts.len() - 1) as f32;
                        let i0 = (idx_f as usize).min(arc_pts.len() - 1);
                        let p = arc_pts[i0];
                        painter.circle_filled(p, 4.5, fade(palette.accent, 0.28));
                        painter.circle_filled(p, 2.2, Color32::WHITE);
                    }
                }
            } else {
                painter.extend(Shape::dashed_line(
                    &arc_pts,
                    Stroke::new(1.8, fade(palette.accent, 0.72)),
                    5.0,
                    6.0,
                ));
            }
        }
    }

    if let Some((you, z)) = home_pos {
        if z > 0.04 {
            painter.circle_filled(you, 6.5, fade(palette.accent, 0.28));
            painter.circle_filled(you, 3.6, palette.accent);
        }
    }

    // Front-hemisphere server nodes with screen-space clustering so Europe flags never pile up.
    let flag_name = |iso: &str| -> String {
        groups
            .iter()
            .find(|(code, _)| code == iso)
            .and_then(|(_, list)| list.first())
            .map(|row| row.name.clone())
            .unwrap_or_else(|| iso.to_owned())
    };
    let target_visible = end_pos.filter(|(_, z)| *z >= 0.06);
    let mut free = Vec::new();
    let mut under_target: Vec<String> = Vec::new();
    for (iso, list) in groups {
        if Some(iso.as_str()) == target_iso {
            continue;
        }
        let Some(geo) = world.countries.get(iso) else {
            continue;
        };
        let Some((at, z)) = project_sphere(geo.0, geo.1, cam_lat, cam_lon, center, radius) else {
            continue;
        };
        if z < 0.08 {
            continue;
        }
        if let Some((end, _)) = target_visible {
            if (end - at).length() < 26.0 {
                under_target.push(iso.clone());
                continue;
            }
        }
        free.push(Marker {
            at: at.to_vec2(),
            iso: iso.clone(),
            weight: list.len(),
            members: vec![iso.clone()],
            angle: z, // reuse `angle` field to carry depth `z` for smooth horizon scaling
        });
    }
    let clusters = cluster(free, 15.0);
    let mut picked: Option<String> = None;

    let badge = |painter: &egui::Painter,
                 c: Pos2,
                 r: f32,
                 text: String,
                 fill: Color32,
                 ink: Color32| {
        let galley = painter.layout_no_wrap(text, sans(9.5, 700), ink);
        let size = Vec2::new((galley.size().x + 8.0).max(17.0), 15.5);
        let rect = Rect::from_min_size(
            Pos2::new(c.x + r + 7.0 - size.x, c.y - r - 5.0),
            size,
        );
        painter.rect_filled(rect.expand(1.5), CornerRadius::same(9), orb_fill);
        painter.rect_filled(rect, CornerRadius::same(8), fill);
        painter.galley(rect.center() - galley.size() * 0.5, galley, ink);
    };

    {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(frame));
        child.set_clip_rect(clip);
        let ui = &child;
        let clipped = ui.painter();
        for marker in &clusters {
            let at = marker.at.to_pos2();
            let depth_scale = ((marker.angle - 0.08) / 0.18).clamp(0.72, 1.0);
            let r = 10.5 * depth_scale;
            clipped.circle_filled(at, r + 1.8, orb_fill);
            round_flag(ui, at, r, &flag_name(&marker.iso), orb_fill);
            if marker.members.len() > 1 {
                clipped.circle_stroke(at, r + 3.2, Stroke::new(1.2, fade(palette.text, 0.42)));
                badge(
                    clipped,
                    at,
                    r + 1.5,
                    format!("+{}", marker.members.len() - 1),
                    palette.surface_strong,
                    palette.text,
                );
            }
            let tip = if marker.members.len() > 1 {
                format!(
                    "{} (+{})",
                    country_name(&marker.iso, ctx.ru),
                    marker.members.len() - 1
                )
            } else {
                country_name(&marker.iso, ctx.ru)
            };
            let hit = ui
                .interact(
                    Rect::from_center_size(at, Vec2::splat(26.0)),
                    ui.scope_id().with(("home-globe-flag", &marker.iso)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tip);
            if hit.clicked() {
                picked = Some(marker.iso.clone());
            }
        }
        if let (Some(iso), Some((end, _))) = (target_iso, target_visible) {
            clipped.circle_filled(end, 17.5, fade(palette.accent, 0.24));
            clipped.circle_filled(end, 14.0, orb_fill);
            round_flag(ui, end, 12.0, &flag_name(iso), orb_fill);
            clipped.circle_stroke(end, 14.0, Stroke::new(2.0, palette.accent));
            if !under_target.is_empty() {
                badge(
                    clipped,
                    end,
                    14.0,
                    format!("+{}", under_target.len()),
                    palette.accent,
                    palette.on_accent(),
                );
            }
        }
    }

    if let Some(iso) = picked {
        if let Some((_, list)) = groups.iter().find(|(code, _)| *code == iso) {
            if let Some(best) = list.iter().min_by_key(|row| row.ping_ms.unwrap_or(u64::MAX)) {
                actions.push(Action::ConnectServer(best.id.clone()));
            }
        }
    }

    // Shared top-left status pill + 1-click Map toggle.
    let switch_to_map = paint_map_top_left_bar(ui, ctx, &painter, frame, true);

    let has_override = memory.globe_yaw.is_some()
        || memory.globe_pitch.is_some()
        || (memory.globe_zoom - 1.0).abs() > 0.02;
    let can_switch = now_sec >= memory.switch_cooldown_until;
    let mut new_zoom = memory.globe_zoom * (zoom_delta * 0.0018).exp();
    let mut want_map = switch_to_map;
    match paint_zoom_tools(ui, ctx, &painter, frame, has_override, true, "home-globe-zoom") {
        Some(ZoomControlClick::ZoomIn) => {
            if memory.globe_zoom >= 1.12 {
                want_map = true;
            } else {
                new_zoom = (memory.globe_zoom + 0.18).min(1.22);
            }
        }
        Some(ZoomControlClick::ZoomOut) => new_zoom = (memory.globe_zoom - 0.12).max(0.76),
        Some(ZoomControlClick::Reset) => {
            memory.globe_yaw = None;
            memory.globe_pitch = None;
            memory.globe_vel_yaw = 0.0;
            memory.globe_vel_pitch = 0.0;
            new_zoom = 1.0;
        }
        None => {}
    }
    if want_map || (can_switch && new_zoom >= 1.22) {
        let kx = cam_lat.to_radians().cos().max(0.35);
        let min_ppd = (frame.width() / (360.0 * kx))
            .max(frame.height() / ((LAT_MAX - LAT_MIN) + 24.0))
            * 0.98;
        memory.globe_zoom = 1.0;
        memory.globe_vel_yaw = 0.0;
        memory.globe_vel_pitch = 0.0;
        memory.switch_cooldown_until = now_sec + 0.35;
        memory.manual = Some(clamp_view(
            MapView {
                cx: cam_lon.rem_euclid(360.0).let_wrap_lon(),
                cy: cam_lat.clamp(-60.0, 60.0),
                ppd: min_ppd * 1.45,
                kx,
            },
            frame.width(),
            frame.height(),
        ));
        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::HomeMapGlobe(false),
        )));
    } else {
        memory.globe_zoom = new_zoom.clamp(0.76, 1.22);
    }
}

trait WrapLon {
    fn let_wrap_lon(self) -> f32;
}

impl WrapLon for f32 {
    fn let_wrap_lon(self) -> f32 {
        if self > 180.0 { self - 360.0 } else { self }
    }
}

fn map_view(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let theme = ctx.theme;
    let palette = &theme.palette;
    let world = world();
    let width = ui.available_width();
    let is_globe = ctx.app.settings.prefs.home_map_globe;
    let window_h = ui.ctx().content_rect().height();
    let memory_id = ui.scope_id().with("home-map-view");
    let mut memory: MapMemory = ui.data(|data| data.get_temp(memory_id)).unwrap_or_default();
    let now_sec = ui.input(|i| i.time);
    let target_morph = if is_globe { 1.0_f32 } else { 0.0_f32 };
    let dt = if memory.last_time == 0.0 {
        memory.globe_morph = target_morph;
        0.016_f32
    } else {
        let dt = (now_sec - memory.last_time).clamp(0.0, 0.05) as f32;
        let diff = target_morph - memory.globe_morph;
        if diff.abs() > 0.002 {
            let step = (dt * 5.0).min(diff.abs());
            memory.globe_morph += diff.signum() * step;
            ui.ctx().request_repaint();
        } else {
            memory.globe_morph = target_morph;
        }
        dt
    };
    memory.last_time = now_sec;
    // Constant height across flat map & 3D globe so switching never jumps the page by 300px.
    let frame_h = (window_h - 420.0).clamp(350.0, 460.0);
    let dock_h = 69.0;
    let (section, _) =
        ui.allocate_exact_size(Vec2::new(width, frame_h + dock_h + 2.0), Sense::hover());
    let panel = palette.surface;
    ui.painter()
        .rect_filled(section, CornerRadius::same(22), panel);
    let frame = Rect::from_min_size(
        section.min + Vec2::splat(1.0),
        Vec2::new(width - 2.0, frame_h),
    );
    let (fw, fh) = (frame.width(), frame.height());

    // Data: servers of the current subscription (+ the target), grouped by country.
    let target = ctx.server;
    let target_iso = target
        .and_then(|row| flags::country_code(&row.name))
        .filter(|iso| world.countries.contains_key(*iso));
    let mut groups: Vec<(String, Vec<&ServerRow>)> = Vec::new();
    let pool = ctx.app.servers.iter().filter(|row| {
        row.subscription == ctx.profile_title || target.is_some_and(|t| t.id == row.id)
    });
    for row in pool {
        let Some(iso) =
            flags::country_code(&row.name).filter(|iso| world.countries.contains_key(*iso))
        else {
            continue;
        };
        match groups.iter_mut().find(|(code, _)| code == iso) {
            Some((_, list)) => list.push(row),
            None => groups.push((iso.to_owned(), vec![row])),
        }
    }
    let home = home_point(world);
    let route_end = target_iso.and_then(|iso| world.countries.get(iso).copied());

    // View: auto fit «you are here» + route, unless the user zoomed or dragged.
    if is_globe {
        let globe_target = GlobeTarget {
            home,
            route_end,
            target_iso,
            groups: &groups,
        };
        paint_globe_scene(
            ui,
            ctx,
            world,
            frame,
            &globe_target,
            &mut memory,
            dt,
            now_sec,
            actions,
        );
        ui.data_mut(|data| data.insert_temp(memory_id, memory));
        if !theme.seasonal {
            let outside = theme.palette.background;
            for (corner, sign) in [
                (section.left_top(), Vec2::new(1.0, 1.0)),
                (section.right_top(), Vec2::new(-1.0, 1.0)),
            ] {
                let r = 22.0;
                let c = corner + sign * r;
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(corner, outside);
                for step in 0..=12 {
                    let angle = step as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
                    mesh.colored_vertex(
                        c - Vec2::new(sign.x * angle.cos(), sign.y * angle.sin()) * r,
                        outside,
                    );
                }
                for step in 0..12 {
                    mesh.add_triangle(0, step + 1, step + 2);
                }
                ui.painter().add(Shape::mesh(mesh));
            }
        }
        ui.painter().rect_stroke(
            section,
            CornerRadius::same(22),
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        map_dock(
            ui,
            ctx,
            actions,
            Rect::from_min_max(
                Pos2::new(section.left() + 1.0, frame.bottom()),
                section.max - Vec2::splat(1.0),
            ),
            target_iso,
        );
        return;
    }
    let auto = {
        let points: Vec<(f32, f32)> = match route_end {
            Some(end) => vec![home, end],
            None => std::iter::once(home)
                .chain(
                    groups
                        .iter()
                        .filter_map(|(iso, _)| world.countries.get(iso).copied()),
                )
                .collect(),
        };
        clamp_view(
            fit_view(&points, fw, fh, ROUTE_MIN_SPAN.max(fw / 26.0)),
            fw,
            fh,
        )
    };
    let response = ui.interact(
        frame,
        ui.scope_id().with("home-map-frame"),
        Sense::click_and_drag(),
    );
    let current = memory.manual.unwrap_or(auto);
    let mut next = memory.manual;
    if response.dragged() {
        let delta = response.drag_delta();
        next = Some(clamp_view(
            MapView {
                cx: current.cx - delta.x / (current.ppd * current.kx),
                cy: current.cy + delta.y / current.ppd,
                ..current
            },
            fw,
            fh,
        ));
    }
    if response.double_clicked() {
        next = None;
    }
    let zoom_at = |view: MapView, factor: f32, at: Vec2| -> MapView {
        let vp = view.viewport(fw, fh);
        let lat = vp.lat_north - at.y / vp.px_lat;
        let lon = vp.lon_west + at.x / vp.px_lon;
        let ppd = view.ppd * factor;
        clamp_view(
            MapView {
                ppd,
                cx: lon - (at.x - fw / 2.0) / (ppd * view.kx),
                cy: lat + (at.y - fh / 2.0) / ppd,
                kx: view.kx,
            },
            fw,
            fh,
        )
    };
    if ui.rect_contains_pointer(frame) {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let cur = next.unwrap_or(auto);
            let min_ppd = (fw / (360.0 * cur.kx)).max(fh / ((LAT_MAX - LAT_MIN) + 24.0)) * 0.98;
            let factor = (scroll * 0.0016).exp();
            let can_switch = now_sec >= memory.switch_cooldown_until;
            if can_switch
                && scroll < -1.0
                && cur.ppd <= min_ppd * 1.05
                && cur.ppd * factor <= min_ppd * 0.98
            {
                memory.globe_yaw = Some(cur.cx);
                memory.globe_pitch = Some(cur.cy.clamp(-55.0, 55.0));
                memory.globe_vel_yaw = 0.0;
                memory.globe_vel_pitch = 0.0;
                memory.globe_zoom = 1.0;
                memory.switch_cooldown_until = now_sec + 0.35;
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::HomeMapGlobe(true),
                )));
            } else if let Some(pointer) = ui.ctx().pointer_latest_pos() {
                next = Some(zoom_at(cur, factor, pointer - frame.min));
            }
            ui.input_mut(|input| {
                input.smooth_scroll_delta = Vec2::ZERO;
                input
                    .events
                    .retain(|ev| !matches!(ev, egui::Event::MouseWheel { .. }));
            });
        }
    }
    let view = next.unwrap_or(auto);
    let vp = view.viewport(fw, fh);
    let origin = frame.min.to_vec2();
    let to_screen = |v: Vec2| (v + origin).to_pos2();

    let painter = ui.painter().with_clip_rect(frame.intersect(ui.clip_rect()));
    // Soft highlight: radial-gradient(120% 90% at 40% 30%, primary 6%, transparent 62%).
    {
        let center = frame.min + Vec2::new(fw * 0.4, fh * 0.3);
        let (rx, ry) = (fw * 1.2 * 0.62, fh * 0.9 * 0.62);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, fade(palette.accent, 0.06));
        let segments = 64;
        for step in 0..=segments {
            let angle = step as f32 / segments as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(
                center + Vec2::new(angle.cos() * rx, angle.sin() * ry),
                Color32::TRANSPARENT,
            );
        }
        for step in 0..segments {
            mesh.add_triangle(0, step + 1, step + 2);
        }
        painter.add(Shape::mesh(mesh));
    }

    // Route geometry.
    let from = vp.project(home.0, home.1);
    let to = route_end.map(|end| vp.project(end.0, end.1));
    let control = to.map(|to| arc_control(from, to));
    let path: Option<Vec<Vec2>> = to.zip(control).map(|(to, c)| {
        (0..=16)
            .map(|i| quad(from, c, to, i as f32 / 16.0))
            .collect()
    });
    let solid = if matches!(ctx.state, HomeState::Connected | HomeState::Connecting) {
        1.0
    } else {
        0.0
    };
    let corridor = if path.is_some() {
        0.45 + 0.55 * solid
    } else {
        0.0
    };

    // Land dots in three brightness buckets — batched into ONE mesh with route AABB culling.
    let cell = vp.px_lat * world.step;
    let radius = (cell * 0.22).clamp(0.65, 3.8);
    let use_hex = radius >= 1.65;
    let base = if theme.dark { 0.19 } else { 0.24 };
    let fills = [
        fade(palette.text, base),
        fade(
            palette.accent,
            base + if theme.dark { 0.14 } else { 0.12 } * corridor,
        ),
        fade(
            palette.accent,
            base + if theme.dark { 0.32 } else { 0.26 } * corridor,
        ),
    ];
    let path_bbox = path.as_deref().filter(|_| corridor > 0.0).map(|pts| {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for pt in pts {
            min_x = min_x.min(pt.x);
            min_y = min_y.min(pt.y);
            max_x = max_x.max(pt.x);
            max_y = max_y.max(pt.y);
        }
        Rect::from_min_max(
            Pos2::new(min_x - 36.0, min_y - 36.0),
            Pos2::new(max_x + 36.0, max_y + 36.0),
        )
    });
    let mut land_mesh = egui::Mesh::default();
    land_mesh.vertices.reserve(4096);
    land_mesh.indices.reserve(6144);
    for &(lon, lat) in &world.land {
        let p = vp.project(lat, lon);
        if p.x < -6.0 || p.y < -6.0 || p.x > fw + 6.0 || p.y > fh + 6.0 {
            continue;
        }
        let mut bucket = 0;
        if let (Some(pts), Some(bbox)) = (path.as_deref(), path_bbox) {
            if bbox.contains(p.to_pos2()) {
                let d = distance_to_polyline(p, pts);
                if d < 34.0 * 0.45 {
                    bucket = 2;
                } else if d < 34.0 {
                    bucket = 1;
                }
            }
        }
        push_mesh_dot(&mut land_mesh, to_screen(p), radius, fills[bucket], use_hex);
    }
    if !land_mesh.is_empty() {
        painter.add(Shape::mesh(land_mesh));
    }

    // Arc: dashed hint while idle, solid with a glow when the tunnel is up.
    let time = ui.input(|input| input.time) as f32;
    if let (Some(to), Some(control)) = (to, control) {
        let points: Vec<Pos2> = (0..=48)
            .map(|i| to_screen(quad(from, control, to, i as f32 / 48.0)))
            .collect();
        if solid > 0.0 {
            painter.add(Shape::line(
                points.clone(),
                Stroke::new(5.0, fade(palette.accent, 0.42 * 0.5)),
            ));
            painter.add(Shape::line(
                points,
                Stroke::new(2.2, fade(palette.accent, 0.95)),
            ));
            if ctx.state == HomeState::Connected {
                ui.ctx().request_repaint();
                let count = 12;
                for k in 0..count {
                    let p = (k as f32 / count as f32 + time * 0.32).fract();
                    let at = to_screen(quad(from, control, to, p));
                    let alpha = 0.85 * (std::f32::consts::PI * p).sin();
                    painter.circle_filled(at, 2.6, fade(palette.accent, alpha));
                    painter.circle_filled(at, 4.5, fade(palette.accent, alpha * 0.25));
                }
            }
        } else {
            let alpha = if theme.dark { 0.78 } else { 0.7 };
            painter.extend(Shape::dashed_line(
                &points,
                Stroke::new(2.0, fade(palette.accent, alpha)),
                6.0,
                7.0,
            ));
        }
        if ctx.state == HomeState::Connected {
            let end = to_screen(to);
            for k in 0..2 {
                let phase = ((time / 2.4) + k as f32 / 2.0).fract();
                painter.circle_stroke(
                    end,
                    TARGET_RADIUS * 0.6 + phase * 30.0,
                    Stroke::new(1.6, fade(palette.accent, 0.55 * (1.0 - phase))),
                );
            }
        }
    }

    // «Вы здесь» dot.
    let you = to_screen(from);
    painter.circle_filled(you, 11.0, fade(palette.accent, 0.25));
    painter.circle_filled(you, 6.5, panel);
    painter.circle_filled(you, 4.2, palette.accent);

    // Markers: target, on-screen clusters, edge arrows.
    let inner = Rect::from_min_max(
        Pos2::new(EDGE_INSET, EDGE_INSET),
        Pos2::new(fw - EDGE_INSET, fh - EDGE_INSET),
    );
    let projected: Vec<(String, Vec2, usize)> = groups
        .iter()
        .filter_map(|(iso, list)| {
            world
                .countries
                .get(iso)
                .map(|p| (iso.clone(), vp.project(p.0, p.1), list.len()))
        })
        .collect();
    let target_marker = projected
        .iter()
        .find(|(iso, _, _)| Some(iso.as_str()) == target_iso)
        .cloned();
    let target_on_screen = target_marker
        .as_ref()
        .filter(|(_, at, _)| edge_anchor(*at, inner).is_none())
        .cloned();
    let mut under_target: Vec<String> = Vec::new();
    let mut free = Vec::new();
    let mut off = Vec::new();
    for (iso, at, count) in projected
        .iter()
        .filter(|(iso, _, _)| Some(iso.as_str()) != target_iso)
    {
        match edge_anchor(*at, inner) {
            Some((anchor, angle)) => off.push(Marker {
                at: anchor,
                iso: iso.clone(),
                weight: *count,
                members: vec![iso.clone()],
                angle,
            }),
            None => {
                if target_on_screen
                    .as_ref()
                    .is_some_and(|(_, t, _)| (*t - *at).length() < MARKER_RADIUS + TARGET_RADIUS)
                {
                    under_target.push(iso.clone());
                } else {
                    free.push(Marker {
                        at: *at,
                        iso: iso.clone(),
                        weight: *count,
                        members: vec![iso.clone()],
                        angle: 0.0,
                    });
                }
            }
        }
    }
    let mut clusters = cluster(free, MARKER_RADIUS);
    let mut arrows = Vec::new();
    for arrow in cluster(off, 16.0) {
        if target_on_screen
            .as_ref()
            .is_some_and(|(_, t, _)| (*t - arrow.at).length() < TARGET_RADIUS + 18.0)
        {
            under_target.extend(arrow.members);
        } else if let Some(hit) = clusters
            .iter_mut()
            .find(|c| (c.at - arrow.at).length() < MARKER_RADIUS + 18.0)
        {
            hit.members.extend(arrow.members);
        } else {
            arrows.push(arrow);
        }
    }

    // Label «Вы здесь»: below, above, right or left — wherever no flag is.
    let mut obstacles: Vec<(Vec2, f32)> = clusters.iter().map(|c| (c.at, MARKER_RADIUS)).collect();
    if let Some((_, at, _)) = &target_marker {
        obstacles.push((*at, TARGET_RADIUS));
    }
    obstacles.extend(arrows.iter().map(|a| (a.at, 16.0)));
    let label_w = 84.0;
    let candidates = [
        Vec2::new(0.0, 26.0),
        Vec2::new(0.0, -26.0),
        Vec2::new(16.0 + label_w / 2.0, 0.0),
        Vec2::new(-16.0 - label_w / 2.0, 0.0),
    ];
    let fits = |offset: &Vec2| {
        let l = from + *offset;
        if l.x - label_w / 2.0 < 4.0
            || l.x + label_w / 2.0 > fw - 4.0
            || l.y < 10.0
            || l.y > fh - 10.0
        {
            return false;
        }
        obstacles.iter().all(|(o, r)| {
            let nx = o.x.clamp(l.x - label_w / 2.0, l.x + label_w / 2.0);
            let ny = o.y.clamp(l.y - 10.0, l.y + 10.0);
            (*o - Vec2::new(nx, ny)).length() > r + 2.0
        })
    };
    let label_at = from
        + *candidates
            .iter()
            .find(|c| fits(c))
            .unwrap_or(&candidates[0]);
    if Rect::from_min_size(Pos2::ZERO, Vec2::new(fw, fh)).contains(from.to_pos2()) {
        let text = layout(
            ui,
            &ctx.tr("Вы здесь", "You are here").to_uppercase(),
            sans(10.0, 650),
            palette.text_secondary,
            0.6,
            f32::INFINITY,
        );
        let pill =
            Rect::from_center_size(to_screen(label_at), Vec2::new(text.size().x + 20.0, 23.0));
        painter.rect_filled(pill, CornerRadius::same(12), fade(panel, 0.86));
        painter.rect_stroke(
            pill,
            CornerRadius::same(12),
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        let at = pill.center() - text.size() * 0.5;
        painter.galley(at, text, palette.text_secondary);
    }

    let mut picked: Option<String> = None;
    let flag_name = |iso: &str| -> String {
        groups
            .iter()
            .find(|(code, _)| code == iso)
            .and_then(|(_, list)| list.first())
            .map(|row| row.name.clone())
            .unwrap_or_else(|| iso.to_owned())
    };
    let shadow = Color32::from_black_alpha(if theme.dark { 70 } else { 36 });
    let badge = |painter: &egui::Painter,
                 center: Pos2,
                 r: f32,
                 text: String,
                 fill: Color32,
                 ink: Color32| {
        let galley = painter.layout_no_wrap(text, sans(9.5, 700), ink);
        let size = Vec2::new((galley.size().x + 8.0).max(18.0), 16.0);
        let rect = Rect::from_min_size(
            Pos2::new(center.x + r + 9.0 - size.x, center.y - r - 5.0),
            size,
        );
        painter.rect_filled(rect.expand(1.5), CornerRadius::same(10), panel);
        painter.rect_filled(rect, CornerRadius::same(8), fill);
        painter.galley(rect.center() - galley.size() * 0.5, galley, ink);
    };
    for marker in &clusters {
        let center = to_screen(marker.at);
        painter.circle_filled(center + Vec2::new(0.0, 4.0), 14.0, shadow);
        painter.circle_filled(center, 15.0, panel);
        round_flag(ui, center, 13.0, &flag_name(&marker.iso), panel);
        let servers = groups
            .iter()
            .find(|(code, _)| *code == marker.iso)
            .map_or(0, |(_, list)| list.len());
        if marker.members.len() > 1 {
            painter.circle_stroke(center, 20.0, Stroke::new(1.5, fade(palette.text, 0.38)));
            badge(
                &painter,
                center,
                15.0,
                format!("+{}", marker.members.len() - 1),
                palette.surface_strong,
                palette.text,
            );
        } else if servers > 1 {
            badge(
                &painter,
                center,
                15.0,
                servers.to_string(),
                palette.surface_strong,
                palette.text,
            );
        }
        let hit = ui
            .interact(
                Rect::from_center_size(center, Vec2::splat(30.0)),
                ui.scope_id().with(("home-map-flag", &marker.iso)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(country_name(&marker.iso, ctx.ru));
        if hit.clicked() {
            picked = Some(marker.iso.clone());
        }
    }
    for arrow in &arrows {
        let center = to_screen(arrow.at);
        let dir = Vec2::angled(arrow.angle);
        let tip = center + dir * 23.0;
        let side = Vec2::new(-dir.y, dir.x);
        painter.add(Shape::convex_polygon(
            vec![
                tip + dir * 4.0,
                tip - dir * 3.0 + side * 4.0,
                tip - dir * 3.0 - side * 4.0,
            ],
            palette.text_secondary,
            Stroke::NONE,
        ));
        painter.circle_filled(center, 13.0, panel);
        round_flag(ui, center, 11.0, &flag_name(&arrow.iso), panel);
        if arrow.members.len() > 1 {
            badge(
                &painter,
                center,
                13.0,
                format!("+{}", arrow.members.len() - 1),
                palette.surface_strong,
                palette.text,
            );
        }
        let hit = ui
            .interact(
                Rect::from_center_size(center, Vec2::splat(26.0)),
                ui.scope_id().with(("home-map-edge", &arrow.iso)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit.clicked() {
            let mut points = vec![home];
            points.extend(
                arrow
                    .members
                    .iter()
                    .filter_map(|iso| world.countries.get(iso).copied()),
            );
            next = Some(clamp_view(
                fit_view(&points, fw, fh, ROUTE_MIN_SPAN),
                fw,
                fh,
            ));
        }
    }
    if let Some((iso, at, _)) = &target_marker {
        let (center, _) = match edge_anchor(*at, inner) {
            Some((anchor, angle)) => (to_screen(anchor), angle),
            None => (to_screen(*at), 0.0),
        };
        for k in 0..4 {
            painter.circle_filled(
                center,
                20.0 + 3.0 + k as f32 * 3.0,
                fade(palette.accent, 0.05),
            );
        }
        painter.circle_filled(center + Vec2::new(0.0, 4.0), 19.0, shadow);
        painter.circle_filled(center, 22.5, palette.accent);
        painter.circle_filled(center, 20.0, panel);
        round_flag(ui, center, 18.0, &flag_name(iso), panel);
        painter.circle_stroke(center, 21.25, Stroke::new(2.5, palette.accent));
        if !under_target.is_empty() {
            badge(
                &painter,
                center,
                20.0,
                format!("+{}", under_target.len()),
                palette.accent,
                palette.on_accent(),
            );
        }
    }
    if let Some(iso) = picked {
        if let Some((_, list)) = groups.iter().find(|(code, _)| *code == iso) {
            let already = list
                .iter()
                .any(|row| Some(row.id.as_str()) == target.map(|t| t.id.as_str()));
            if !already && !ctx.busy() {
                if let Some(best) = list
                    .iter()
                    .min_by_key(|row| row.ping_ms.unwrap_or(u64::MAX))
                {
                    actions.push(Action::ConnectServer(best.id.clone()));
                }
            }
        }
    }

    // Shared top-left status pill + 1-click 3D-Globe toggle (same position as globe mode).
    if paint_map_top_left_bar(ui, ctx, &painter, frame, false) {
        let cur = next.unwrap_or(auto);
        memory.globe_yaw = Some(cur.cx);
        memory.globe_pitch = Some(cur.cy.clamp(-55.0, 55.0));
        memory.globe_vel_yaw = 0.0;
        memory.globe_vel_pitch = 0.0;
        memory.globe_zoom = 1.0;
        memory.switch_cooldown_until = now_sec + 0.35;
        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::HomeMapGlobe(true),
        )));
    }

    match paint_zoom_tools(
        ui,
        ctx,
        &painter,
        frame,
        memory.manual.is_some(),
        false,
        "home-map-zoom",
    ) {
        Some(ZoomControlClick::ZoomIn) => {
            next = Some(zoom_at(
                next.unwrap_or(auto),
                1.5,
                Vec2::new(fw / 2.0, fh / 2.0),
            ));
        }
        Some(ZoomControlClick::ZoomOut) => {
            let cur = next.unwrap_or(auto);
            let min_ppd = (fw / (360.0 * cur.kx)).max(fh / ((LAT_MAX - LAT_MIN) + 24.0)) * 0.98;
            if cur.ppd <= min_ppd * 1.08 {
                memory.globe_yaw = Some(cur.cx);
                memory.globe_pitch = Some(cur.cy.clamp(-55.0, 55.0));
                memory.globe_vel_yaw = 0.0;
                memory.globe_vel_pitch = 0.0;
                memory.globe_zoom = 1.0;
                memory.switch_cooldown_until = now_sec + 0.35;
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::HomeMapGlobe(true),
                )));
            } else {
                next = Some(zoom_at(cur, 1.0 / 1.5, Vec2::new(fw / 2.0, fh / 2.0)));
            }
        }
        Some(ZoomControlClick::Reset) => {
            next = None;
        }
        None => {}
    }
    memory.manual = next;
    ui.data_mut(|data| data.insert_temp(memory_id, memory));

    // Section border on top of the map (covers clipped corners on solid backgrounds).
    if !theme.seasonal {
        let outside = theme.palette.background;
        for (corner, sign) in [
            (section.left_top(), Vec2::new(1.0, 1.0)),
            (section.right_top(), Vec2::new(-1.0, 1.0)),
        ] {
            let r = 22.0;
            let c = corner + sign * r;
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(corner, outside);
            for step in 0..=12 {
                let angle = step as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
                mesh.colored_vertex(
                    c - Vec2::new(sign.x * angle.cos(), sign.y * angle.sin()) * r,
                    outside,
                );
            }
            for step in 0..12 {
                mesh.add_triangle(0, step + 1, step + 2);
            }
            ui.painter().add(Shape::mesh(mesh));
        }
    }
    ui.painter().rect_stroke(
        section,
        CornerRadius::same(22),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );

    map_dock(
        ui,
        ctx,
        actions,
        Rect::from_min_max(
            Pos2::new(section.left() + 1.0, frame.bottom()),
            section.max - Vec2::splat(1.0),
        ),
        target_iso,
    );
}

/// `.home-map-dock`: flag, server name + details, status, connect action.
fn map_dock(ui: &Ui, ctx: &Ctx, actions: &mut Vec<Action>, rect: Rect, target_iso: Option<&str>) {
    let palette = &ctx.theme.palette;
    hline(ui, ctx.theme, rect.left(), rect.right(), rect.top());
    let mid = rect.top() + 1.0 + 12.0 + 22.0;
    let flag_center = Pos2::new(rect.left() + 16.0 + 20.0, mid);
    ui.painter()
        .circle_filled(flag_center, 20.0, palette.surface_strong);
    match target_iso {
        Some(_) => round_flag(ui, flag_center, 20.0, &ctx.server_name(), palette.surface),
        None => paint_globe(ui.painter(), flag_center, palette.text_secondary),
    }
    ui.painter()
        .circle_stroke(flag_center, 19.5, Stroke::new(1.0, palette.border));

    // Right side first: action button, status, optional ping.
    let label = ctx.action_label();
    let button = Rect::from_min_size(
        Pos2::new(rect.right() - 14.0 - 170.0, mid - 22.0),
        Vec2::new(170.0, 44.0),
    );
    let enabled = ctx.can_toggle();
    let hit = ui
        .interact(
            button,
            ui.scope_id().with("home-map-action"),
            Sense::click(),
        )
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        });
    let connected = ctx.state == HomeState::Connected;
    let alpha = if enabled || ctx.busy() { 1.0 } else { 0.55 };
    let (fill, ink, stroke) = if connected {
        (palette.surface_strong, palette.text, palette.border)
    } else {
        (palette.accent, palette.on_accent(), palette.accent)
    };
    let fill = if hit.hovered() && enabled {
        widgets::lerp_color(fill, palette.background, 0.06)
    } else {
        fill
    };
    ui.painter()
        .rect_filled(button, CornerRadius::same(12), fade(fill, alpha));
    ui.painter().rect_stroke(
        button,
        CornerRadius::same(12),
        Stroke::new(1.0, fade(stroke, alpha)),
        StrokeKind::Inside,
    );
    let text = layout(
        ui,
        label,
        sans(13.0, 700),
        fade(ink, alpha),
        0.0,
        f32::INFINITY,
    );
    let content = 20.0 + 7.0 + text.size().x;
    let start = button.center().x - content * 0.5;
    state_icon(
        ui,
        ctx,
        Rect::from_min_size(Pos2::new(start, mid - 10.0), Vec2::splat(20.0)),
        fade(ink, alpha),
    );
    put(ui, text, start + 27.0, mid - 9.425, 18.85);
    if hit.clicked() && enabled {
        ctx.toggle(actions);
    }

    let status = if connected {
        format!("{} · {}", ctx.state_word(), ctx.session_label())
    } else {
        ctx.state_word().to_owned()
    };
    let status = layout(
        ui,
        &status,
        sans(12.0, 400),
        palette.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let status_x = button.left() - 14.0 - status.size().x;
    let dot = Pos2::new(status_x - 7.0 - 3.5, mid);
    match ctx.state {
        HomeState::Connected => {
            ui.painter()
                .circle_filled(dot, 6.5, fade(palette.accent, 0.22));
            ui.painter().circle_filled(dot, 3.5, palette.accent);
        }
        HomeState::Connecting => {
            let time = ui.input(|input| input.time) as f32;
            ui.ctx().request_repaint();
            let blink = 0.65 + 0.35 * (time * std::f32::consts::TAU).cos();
            ui.painter()
                .circle_filled(dot, 3.5, fade(palette.accent, blink));
        }
        HomeState::Idle => {
            ui.painter()
                .circle_filled(dot, 3.5, theme::border_strong(ctx.theme));
        }
    }
    put(ui, status, status_x, mid - 8.7, 17.4);
    let mut copy_right = dot.x - 3.5 - 14.0;
    if let Some(ping) = ctx.ping_label() {
        let text = layout(
            ui,
            &ping,
            sans(12.0, 400),
            palette.text_secondary,
            0.0,
            f32::INFINITY,
        );
        let x = copy_right - text.size().x;
        put(ui, text, x, mid - 8.7, 17.4);
        icon(
            ui,
            ICON_PULSE,
            x - 5.0 - 13.0,
            mid - 6.5,
            13.0,
            palette.text_secondary,
        );
        copy_right = x - 5.0 - 13.0 - 14.0;
    }

    let copy_x = flag_center.x + 20.0 + 14.0;
    let copy_width = (copy_right - copy_x).max(40.0);
    let name = ctx.server_name();
    put(
        ui,
        layout(ui, &name, sans(15.0, 650), palette.text, 0.0, copy_width),
        copy_x,
        mid - 20.0,
        21.75,
    );
    let country = target_iso
        .map(|iso| country_name(iso, ctx.ru))
        .filter(|country| !name.to_lowercase().contains(&country.to_lowercase()));
    let protocol = ctx.server_protocol();
    let details: Vec<String> = country
        .into_iter()
        .chain((!protocol.is_empty()).then_some(protocol))
        .collect();
    let details = if details.is_empty() {
        ctx.tr("Выбранный сервер", "Selected server").to_owned()
    } else {
        details.join(" · ")
    };
    put(
        ui,
        layout(
            ui,
            &details,
            sans(11.5, 400),
            palette.text_secondary,
            0.0,
            copy_width,
        ),
        copy_x,
        mid + 3.75,
        16.675,
    );
}

// ── Seasonal hint (unchanged from the previous Home) ─────────────────────────

fn hint_banner(app: &mut AppView, actions: &mut Vec<Action>, ui: &mut Ui) {
    let theme = app.theme.clone();
    ui.spacing_mut().item_spacing.y = 8.0;
    widgets::card_tinted(ui, &theme, theme.palette.accent, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(app.lang.tr("Новогоднее оформление", "New Year theme"))
                        .size(14.5)
                        .strong()
                        .color(theme.palette.text),
                );
                ui.label(
                    egui::RichText::new(app.lang.tr(
                        "До 15 января можно включить ёлочки, шапочку Санты, гирлянду и снежинки.",
                        "Until January 15 you can turn on festive trees, Santa hat, garland and snowflakes.",
                    ))
                    .size(12.0)
                    .color(theme.palette.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, &theme, app.lang.tr("Включить", "Enable"), true)
                    .clicked()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(true)));
                }
                if widgets::secondary_button(ui, &theme, app.lang.tr("Позже", "Later")).clicked()
                {
                    actions.push(Action::DismissHint);
                }
            });
        });
    });
    ui.spacing_mut().item_spacing.y = 0.0;
}

fn paint_globe(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    painter.circle_stroke(center, 7.5, stroke);
    painter.line_segment(
        [center - Vec2::new(7.5, 0.0), center + Vec2::new(7.5, 0.0)],
        stroke,
    );
    painter.add(Shape::ellipse_stroke(center, Vec2::new(3.4, 7.5), stroke));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_match_react_format_bytes() {
        assert_eq!(format_bytes(161_600_000_000.0), "151 GB");
        assert_eq!(format_bytes(200_000_000_000.0), "186 GB");
        assert_eq!(format_bytes(1536.0), "1.50 KB");
        assert_eq!(format_bytes(12.5), "12.5 B");
    }

    #[test]
    fn civil_dates_are_gregorian() {
        assert_eq!(civil_date(1_796_000_000_000), (2026, 11, 30));
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(951_782_400_000), (2000, 2, 29));
    }

    #[test]
    fn route_view_fits_both_ends() {
        let view = clamp_view(
            fit_view(&[(53.2, 50.15), (52.37, 4.9)], 958.0, 470.0, 36.8),
            958.0,
            470.0,
        );
        let vp = view.viewport(958.0, 470.0);
        for (lat, lon) in [(53.2, 50.15), (52.37, 4.9)] {
            let p = vp.project(lat, lon);
            assert!(
                p.x > 0.0 && p.x < 958.0 && p.y > 0.0 && p.y < 470.0,
                "{p:?}"
            );
        }
    }
}
