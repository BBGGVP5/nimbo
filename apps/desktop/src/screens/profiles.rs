//! Responsive subscription library. The painting helpers are shared by the server inspector.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, FontId, Galley, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextFormat, Ui, Vec2,
};

use crate::flags;
use crate::i18n::{ru_plural, Lang};
use crate::model::{
    Action, AppView, Busy, PrefField, PrefsPatch, Screen, ServerQuickFilter, ServerRow,
    SubscriptionRow,
};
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
    if app.library.warp_dialog {
        warp_dialog(ui, app, actions);
    }
}

fn warp_dialog(ui: &Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let l = app.lang;
    let lib = &mut app.library;
    let mut close = false;
    let p = app.theme.palette;
    let modal = egui::Modal::new(egui::Id::unique("warp-setup"))
        .backdrop_color(Color32::from_black_alpha(158))
        .frame(egui::Frame::new().fill(p.surface).inner_margin(22)
            .stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(20)))
        .show(ui.ctx(), |ui| {
        ui.set_width(420.0_f32.min(ui.ctx().content_rect().width() - 76.0));
        ui.spacing_mut().item_spacing.y = 12.;
        ui.label(egui::RichText::new("Cloudflare WARP").font(theme::display(23.,700)).color(p.text));
        ui.label(l.tr("Локальный профиль Mihomo. Выберите транспорт и затем порт в группе WARP.",
            "Local Mihomo profile. Choose a transport, then select a port in the WARP group."));
        ui.add_enabled_ui(!lib.warp_busy, |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width()-ui.spacing().item_spacing.x)/2.;
                for (value, label) in [(false,"AmneziaWG · 3"),(true,"MASQUE · 2")] {
                    let chosen = lib.warp_masque == value;
                    let fill = if chosen {p.accent} else {p.control};
                    let button = egui::Button::new(egui::RichText::new(label)
                        .color(if chosen {p.on_accent()} else {p.text}).strong())
                        .fill(fill).stroke(Stroke::NONE).corner_radius(10);
                    if ui.add_sized([w,40.],button).clicked(){lib.warp_masque=value;}
                }
            });
            ui.weak(if lib.warp_masque { "UDP 443  /  500" } else { "UDP 2408  /  500  /  4500" });
            ui.label(l.tr("Cloudflare получит публичные ключи и случайный идентификатор регистрации. Приватный ключ сохранится в профиле.",
                "Cloudflare receives public keys and a random registration ID. The private key stays in the profile."));
            ui.hyperlink_to(egui::RichText::new(l.tr("Условия Cloudflare", "Cloudflare terms")).underline().color(p.accent),
                nimbo_desktop_core::warp::TERMS);
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.5,p.text_secondary);
            ui.spacing_mut().icon_width = 19.;
            ui.checkbox(&mut lib.warp_consent, l.tr("Я принимаю условия WARP", "I accept the WARP terms"));
        });
        ui.horizontal_wrapped(|ui| {
            if crate::widgets::primary_button(ui, &app.theme,
                if lib.warp_busy { l.tr("Создаём…","Creating…") } else { l.tr("Создать профиль","Create profile") },
                lib.warp_consent && !lib.warp_busy).clicked() {
                actions.push(Action::CreateWarp);
            }
            close = ui.button(l.tr("Закрыть","Close")).clicked();
        });
    });
    if close || modal.should_close() {
        lib.warp_dialog = false;
        lib.warp_consent = false;
    }
}

fn library_mode(ctx: &egui::Context) -> usize {
    ctx.data_mut(|d| *d.get_persisted_mut_or_default::<usize>(egui::Id::unique("library-layout")))
        .min(2)
}

fn library_toolbar(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let l = app.lang;
    let p = app.theme.palette;
    let countries = app
        .servers
        .iter()
        .filter_map(|s| flags::country_code(&s.name))
        .collect::<std::collections::BTreeSet<_>>();
    let lib = &mut app.library;
    let known: HashSet<_> = app.servers.iter().map(|s| s.id.as_str()).collect();
    lib.compared.retain(|id| known.contains(id.as_str()));
    lib.history.retain(|id, _| known.contains(id.as_str()));
    lib.measurements.retain(|id, _| known.contains(id.as_str()));
    if lib
        .region
        .as_ref()
        .is_some_and(|r| !countries.contains(r.as_str()))
    {
        lib.region = None;
    }
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, 0.)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    bar.spacing_mut().interact_size.y = 32.;
    bar.spacing_mut().item_spacing = Vec2::new(8., 8.);
    bar.visuals_mut().selection.bg_fill = alpha(p.accent, 0.17);
    bar.visuals_mut().selection.stroke = Stroke::new(1., p.text);
    let mut mode = library_mode(ui.ctx());
    bar.horizontal_wrapped(|ui| {
        for (idx, title) in [
            l.tr("Сетка", "Grid"),
            l.tr("Список", "List"),
            l.tr("Страны", "Countries"),
        ]
        .iter()
        .enumerate()
        {
            if ui.selectable_value(&mut mode, idx, *title).changed() {
                ui.ctx()
                    .data_mut(|d| d.insert_persisted(egui::Id::unique("library-layout"), mode));
            }
        }
        if !countries.is_empty() {
            egui::ComboBox::from_id_salt("library-country")
                .width(110.)
                .selected_text(
                    lib.region
                        .as_deref()
                        .unwrap_or(l.tr("Все страны", "All regions")),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut lib.region, None, l.tr("Все страны", "All regions"));
                    for code in countries {
                        ui.selectable_value(&mut lib.region, Some(code.to_owned()), code);
                    }
                });
        }
        ui.toggle_value(&mut lib.recent, l.tr("Недавние", "Recent"));
        ui.add_enabled_ui(lib.speed_pending.is_empty(), |ui| {
            if ui
                .toggle_value(
                    &mut lib.comparing,
                    format!("{}  {}/3", l.tr("Сравнить", "Compare"), lib.compared.len()),
                )
                .changed()
            {
                lib.speed_all = false;
            }
            if ui
                .toggle_value(&mut lib.speed_all, l.tr("Скорость", "Speed"))
                .changed()
            {
                lib.comparing = false;
            }
        });
    });
    let all = lib.speed_all;
    let comparing = lib.comparing;
    if all || comparing {
        let ids = if all {
            let recent = recent_servers(ui.ctx());
            let favorites = favorites(ui.ctx());
            let needle = app.search.trim().to_lowercase();
            let mut seen = HashSet::new();
            app.subscriptions
                .iter()
                .flat_map(|sub| {
                    filter_and_sort_servers(app, sub, &favorites, app.server_quick_filter, &needle)
                        .1
                })
                .filter(|s| {
                    app.library
                        .region
                        .as_deref()
                        .is_none_or(|region| flags::country_code(&s.name) == Some(region))
                        && (!app.library.recent || recent.contains(&s.id))
                        && seen.insert(s.id.clone())
                })
                .map(|s| s.id)
                .collect()
        } else {
            app.library.compared.clone()
        };
        speed_table(&mut bar, app, actions, ids, width);
    }
    bar.min_rect().bottom() + 16.
}

fn speed_table(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    mut ids: Vec<String>,
    width: f32,
) {
    let l = app.lang;
    let p = app.theme.palette;
    let lib = &mut app.library;
    let pending = lib.speed_pending.len();
    let count = ids.len();
    let all = lib.speed_all;
    let running = pending > 0;
    let best = ids
        .iter()
        .filter_map(|id| lib.measurements.get(id)?.download_mbps)
        .fold(0., f64::max);
    if !all {
        ui.weak(l.tr(
            "Выберите до трёх серверов ниже.",
            "Choose up to three servers below.",
        ));
    }
    if count == 0 && !running {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if running {
            ui.spinner();
            ui.label(format!(
                "{}  {}/{}",
                l.tr("Замер", "Test"),
                lib.measurements.len() + 1,
                lib.speed_total
            ));
            if pending > 1
                && ui
                    .button(l.tr("Остановить после замера", "Stop after this test"))
                    .clicked()
            {
                actions.push(Action::StopComparison);
            }
        } else {
            let label = if all {
                l.tr("Проверить список", "Test list")
            } else {
                l.tr("Пинг и скорость", "Latency & speed")
            };
            if crate::widgets::primary_button(
                ui,
                &app.theme,
                label,
                app.busy.is_none() && count > 0,
            )
            .clicked()
            {
                actions.push(Action::CompareSpeed(ids.clone()));
            }
            ui.weak(format!(
                "Cloudflare  ·  {} {} {}  ·  {} {}",
                l.tr("до", "up to"),
                count * 2,
                l.tr("МБ", "MB"),
                count,
                if l.is_ru() {
                    ru_plural(count as u64, "узел", "узла", "узлов")
                } else {
                    "nodes"
                }
            ));
            if all {
                ui.selectable_value(&mut lib.speed_by_delay, false, l.tr("По скорости", "Speed"));
                ui.selectable_value(
                    &mut lib.speed_by_delay,
                    true,
                    l.tr("По задержке", "Latency"),
                );
            }
        }
    });
    if all && !running {
        if lib.speed_by_delay {
            ids.sort_by_key(|id| {
                lib.measurements
                    .get(id)
                    .and_then(|r| r.ttfb_ms)
                    .unwrap_or(u64::MAX)
            });
        } else {
            ids.sort_by(|x, y| {
                let speed = |id: &String| {
                    lib.measurements
                        .get(id)
                        .and_then(|r| r.download_mbps)
                        .unwrap_or(-1.)
                };
                speed(y).total_cmp(&speed(x))
            });
        }
    }
    let servers: std::collections::HashMap<_, _> =
        app.servers.iter().map(|s| (s.id.as_str(), s)).collect();
    let queued: HashSet<_> = lib.speed_pending.iter().cloned().collect();
    let row_h = if width < 640. { 70. } else { 46. };
    let compact = width < 640.;
    let table_h = (count.min(5) as f32 * (row_h + 8.)).min(274.);
    if count == 0 {
        return;
    }
    let rect = ui.allocate_space(Vec2::new(width, table_h)).1;
    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    egui::ScrollArea::vertical()
        .id_salt("network-rank")
        .max_height(table_h)
        .show_rows(&mut list, row_h, count, |ui, range| {
            for idx in range {
                let id = &ids[idx];
                let Some(s) = servers.get(id.as_str()) else {
                    continue;
                };
                let w = ui.available_width() - 6.;
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());
                let snapshot = lib.measurements.get(id).cloned();
                let report = snapshot.as_ref();
                let mbps = report.and_then(|m| m.download_mbps);
                let ms = report.and_then(|m| m.ttfb_ms);
                let main = if compact { r.top() + 18. } else { r.center().y };
                let detail = if compact { r.bottom() - 17. } else { main };
                let value_w = if compact {
                    w - 30.
                } else {
                    (w * 0.47).min(450.)
                };
                let value_x = if compact {
                    r.left() + 14.
                } else {
                    r.right() - value_w - 108.
                };
                let flag_left = r.left() + if all { 14. } else { 44. };
                let start = flag_left + 36.;
                let active = mbps == Some(best) && best > 0.;
                ui.painter().rect_filled(
                    r,
                    10.,
                    if active {
                        alpha(p.accent, 0.10)
                    } else {
                        p.surface
                    },
                );
                paint_flag(
                    ui,
                    Rect::from_center_size(Pos2::new(flag_left + 12., main), Vec2::new(24., 18.)),
                    &s.name,
                    3,
                    p.text_secondary,
                );
                let pick =
                    Rect::from_center_size(Pos2::new(r.right() - 51., main), Vec2::new(88., 30.));
                if !all
                    && ui
                        .put(
                            Rect::from_center_size(
                                Pos2::new(r.left() + 21., main),
                                Vec2::splat(28.),
                            ),
                            egui::Button::new("×").sense(if running {
                                Sense::hover()
                            } else {
                                Sense::click()
                            }),
                        )
                        .clicked()
                {
                    lib.toggle(id);
                }
                let end = if compact { pick.left() } else { value_x };
                let series = lib
                    .history
                    .get(id)
                    .filter(|v| !all && v.len() > 1 && end - start > 220.);
                let padding = if series.is_some() { 112. } else { 8. };
                text(
                    ui,
                    start,
                    main - 12.,
                    24.,
                    &flags::title(&s.name),
                    theme::sans(14., 650),
                    p.text,
                    0.,
                    (end - start - padding).max(10.),
                );
                if let Some(history) = series {
                    let max = history.iter().flatten().copied().max().unwrap_or(1).max(1);
                    let mut last = None;
                    for (i, sample) in history.iter().enumerate() {
                        let x = end - 100. + 82. * i as f32 / (history.len() - 1) as f32;
                        let point = Pos2::new(
                            x,
                            main + 10. - 20. * sample.unwrap_or_default() as f32 / max as f32,
                        );
                        if let Some(prev) = last.filter(|_| sample.is_some()) {
                            ui.painter()
                                .line_segment([prev, point], Stroke::new(1.5, p.accent));
                        }
                        ui.painter().circle_filled(
                            point,
                            2.,
                            if sample.is_some() { p.accent } else { p.red },
                        );
                        last = sample.map(|_| point);
                    }
                }
                let latency = ms
                    .map(|v| format!("HTTP {v} {}", l.tr("мс", "ms")))
                    .unwrap_or_else(|| latency_label(s.ping_ms));
                let latency_box = text(
                    ui,
                    value_x,
                    detail - 11.,
                    22.,
                    &latency,
                    theme::sans(12., 500),
                    p.text_secondary,
                    0.,
                    105.,
                );
                if !running
                    && ms.is_none()
                    && app.busy.is_none()
                    && ui
                        .interact(
                            latency_box.expand(3.),
                            ui.scope_id().with(("bench-ping", id)),
                            Sense::click(),
                        )
                        .on_hover_text(l.tr("Проверить пинг", "Ping"))
                        .clicked()
                {
                    actions.push(Action::PingServer(id.clone()));
                }
                let color = if active { p.accent } else { p.text };
                let label = if let Some(rate) = mbps {
                    let len = value_w - 250.;
                    if len > 20. {
                        let track = Rect::from_min_size(
                            Pos2::new(value_x + 110., detail - 2.5),
                            Vec2::new(len, 5.),
                        );
                        ui.painter().rect_filled(track, 3., p.border);
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                track.min,
                                Vec2::new(len * (rate / best.max(0.1)) as f32, 5.),
                            ),
                            3.,
                            p.accent,
                        );
                    }
                    format!("{rate:.1} {}", l.tr("Мбит/с", "Mbps"))
                } else if lib.speed_pending.first() == Some(id) {
                    l.tr("Замер…", "Testing…").into()
                } else if queued.contains(id) {
                    l.tr("В очереди", "Queued").into()
                } else if report.is_some() {
                    l.tr("Нет замера", "Unavailable").into()
                } else {
                    s.protocol.clone()
                };
                let end = value_x + value_w;
                let info = Rect::from_min_max(
                    Pos2::new(end - 133., detail - 15.),
                    Pos2::new(end, detail + 15.),
                );
                ui.painter().text(
                    Pos2::new(end, detail),
                    Align2::RIGHT_CENTER,
                    label,
                    theme::sans(13., 600),
                    color,
                );
                if let Some(message) = report.and_then(|m| m.error.as_deref()) {
                    ui.interact(info, ui.scope_id().with(("bench-err", id)), Sense::hover())
                        .on_hover_text(message);
                }
                if !running
                    && ui
                        .put(pick, egui::Button::new(l.tr("Выбрать", "Select")))
                        .clicked()
                {
                    actions.push(Action::SelectServer(id.clone()));
                    lib.comparing = false;
                    lib.speed_all = false;
                }
            }
        });
}

fn body(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let p = theme.palette;
    let x0 = ui.min_rect().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    let favorites = favorites(ui.ctx());
    let fav_only = app.server_quick_filter == ServerQuickFilter::Favorites;

    // `.page-title` + `.page-subtitle` (correct Russian plurals).
    let servers_total: usize = app.subscriptions.iter().map(|row| row.servers).sum();
    let subs_total = app.subscriptions.len();
    text(
        ui,
        x0,
        top,
        35.0,
        Screen::Profiles.label(lang),
        theme::display(28.0, 650),
        p.text,
        -0.98,
        width,
    );
    let subtitle = if lang.is_ru() {
        format!(
            "{servers_total} {} · {subs_total} {}",
            ru_plural(servers_total as u64, "сервер", "сервера", "серверов"),
            ru_plural(subs_total as u64, "подписка", "подписки", "подписок")
        )
    } else {
        format!(
            "{servers_total} {} · {subs_total} {}",
            if servers_total == 1 {
                "server"
            } else {
                "servers"
            },
            if subs_total == 1 {
                "subscription"
            } else {
                "subscriptions"
            }
        )
    };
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
        if fav_only {
            p.accent_ice
        } else {
            p.text_secondary
        },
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
        app.server_quick_filter = if fav_only {
            ServerQuickFilter::All
        } else {
            ServerQuickFilter::Favorites
        };
    }
    let add = icon_button(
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
    .on_hover_text(lang.tr("Добавить", "Add"));
    add.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            lang.tr("Добавить подписку", "Add subscription"),
        )
    });
    if app.show_add_sub {
        if add.clicked() {
            app.show_add_sub = false;
        }
    } else if let Some(method) = crate::flow::menu(
        ui,
        app,
        &add,
        &[
            lang.tr("Ввести ссылку", "Enter link"),
            lang.tr("Вставить из буфера", "Paste from clipboard"),
            "Cloudflare WARP",
            lang.tr("Профили Mihomo", "Mihomo profiles"),
        ],
        false,
    ) {
        app.show_add_sub = method < 2;
        if method == 2 {
            app.library.warp_dialog = true;
            app.library.warp_consent = false;
        } else if method == 3 {
            actions.push(Action::Navigate(Screen::Mihomo));
        }
        if method == 1 {
            actions.push(Action::PasteSubscription);
        }
    }
    let mut y = top + 60.0 + 14.0;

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
    let search_resp = text_input(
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
    if app.focus_search {
        search_resp.request_focus();
        app.focus_search = false;
    }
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
    y += 44.0 + 12.0;
    y = quick_filter_bar(ui, app, actions, x0, y, width) + 18.0;

    let needle = app.search.trim().to_lowercase();
    if !app.servers.is_empty() {
        y = library_toolbar(ui, app, actions, x0, y, width);
    }
    let mode = library_mode(ui.ctx());
    let recent = recent_servers(ui.ctx());
    let has_filter = !needle.is_empty()
        || app.server_quick_filter != ServerQuickFilter::All
        || app.library.region.is_some()
        || app.library.recent;
    let subs = app.subscriptions.clone();
    let draggable = subs.len() > 1 && !has_filter;
    let drag_id = egui::Id::unique("profiles-drag-sub");
    let dragged_url: Option<String> = if draggable {
        ui.ctx().data_mut(|d| d.get_temp(drag_id))
    } else {
        ui.ctx().data_mut(|d| d.remove::<String>(drag_id));
        None
    };
    let mut card_rects: Vec<(String, Rect)> = Vec::with_capacity(subs.len());
    let mut drawn = 0;
    for sub in &subs {
        let (all_count, mut servers) =
            filter_and_sort_servers(app, sub, &favorites, app.server_quick_filter, &needle);
        if let Some(region) = &app.library.region {
            servers.retain(|s| flags::country_code(&s.name) == Some(region.as_str()));
        }
        if app.library.recent {
            servers.retain(|s| recent.contains(&s.id));
            servers.sort_by_key(|s| recent.iter().position(|id| id == &s.id));
        }
        if mode == 2 {
            servers.sort_by_cached_key(|s| flags::country_code(&s.name).unwrap_or("~"));
        }
        if has_filter && servers.is_empty() {
            continue;
        }
        if drawn > 0 {
            y += 16.0;
        }
        let card_top = y;
        let is_dragged = dragged_url.as_deref() == Some(sub.url.as_str());
        y = profile_card(
            ui,
            app,
            actions,
            sub,
            &servers,
            all_count,
            !has_filter,
            draggable,
            is_dragged,
            &favorites,
            x0,
            card_top,
            width,
        );
        if draggable {
            card_rects.push((
                sub.url.clone(),
                Rect::from_min_max(Pos2::new(x0, card_top), Pos2::new(x0 + width, y)),
            ));
        }
        drawn += 1;
    }
    if let Some(dragged) = dragged_url {
        if let Some(pointer_pos) = ui.ctx().pointer_latest_pos() {
            if let Some(indicator_y) = insertion_indicator_y(pointer_pos.y, &card_rects) {
                ui.painter().line_segment(
                    [
                        Pos2::new(x0, indicator_y),
                        Pos2::new(x0 + width, indicator_y),
                    ],
                    Stroke::new(2.0, p.accent),
                );
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                ui.ctx().data_mut(|d| d.remove::<String>(drag_id));
                let all_urls: Vec<String> = subs.iter().map(|s| s.url.clone()).collect();
                if let Some(next_urls) =
                    compute_reordered_urls(&all_urls, &dragged, pointer_pos.y, &card_rects)
                {
                    actions.push(Action::ReorderSubs(next_urls));
                }
            }
        } else if !ui.input(|i| i.pointer.primary_down()) {
            ui.ctx().data_mut(|d| d.remove::<String>(drag_id));
        }
    }
    if drawn == 0 && !subs.is_empty() {
        y = empty_filtered_profiles(ui, app, x0, y, width);
    }
    if !app.mihomo.groups.is_empty() {
        y += 16.0;
        y = mihomo_groups_card(ui, app, actions, x0, y, width);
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
    show_auto: bool,
    draggable: bool,
    is_dragged: bool,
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
    let row_scale = (app.settings.prefs.servers_ui_scale as f32 / 100.0).clamp(0.85, 1.25);
    let row_h = (76.0 * row_scale).round();
    let gap = 16.;
    let show_auto = show_auto && servers.len() >= 2;
    let cols = ((iw + gap) / (366. * row_scale + gap))
        .floor()
        .clamp(1., 3.) as usize;
    let mode = library_mode(ui.ctx());
    let cols = if mode == 0 {
        cols.min((servers.len() + usize::from(show_auto)).max(1))
    } else {
        1
    };
    let mut groups = Vec::new();
    if mode == 2 && !collapsed {
        let mut last = None;
        for (i, s) in servers.iter().enumerate() {
            let code = flags::country_code(&s.name).unwrap_or("—");
            if last != Some(code) {
                groups.push((i, code));
                last = Some(code);
            }
        }
    }
    let col_w = (iw - gap * (cols - 1) as f32) / cols as f32;
    let compact_header = iw >= 760.;
    let footer_h = if compact_header { 0. } else { 55. };
    let slot = |idx: usize, y: f32| {
        Rect::from_min_size(
            Pos2::new(
                ix + (idx % cols) as f32 * (col_w + gap),
                y + (idx / cols) as f32 * (row_h + gap),
            ),
            Vec2::new(col_w, row_h),
        )
    };

    // Height first, so the card background goes under its content.
    let rows_h = if collapsed {
        0.0
    } else {
        let count = servers.len() + usize::from(show_auto);
        let list = if servers.is_empty() {
            51.0
        } else {
            count.div_ceil(cols) as f32 * (row_h + gap) - gap + groups.len() as f32 * 33.
        };
        if compact_header {
            16. + list
        } else {
            27. + list
        }
    };
    let has_quota = matches!(sub.total_bytes, Some(total) if total > 0) && sub.used_bytes.is_some();
    // Summary at +79; quota 2 px with 14 / 10 px margins; footer after it.
    let footer_top = top + 79.0 + if has_quota { 42.0 } else { 30.0 };
    let bottom = footer_top + footer_h + rows_h + 17.0;
    let card = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, bottom));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(
            if is_dragged { 1.5 } else { 1.0 },
            if is_dragged { p.accent_ice } else { p.border },
        ),
        StrokeKind::Inside,
    );

    // Whole-tile click toggles (React: non-interactive tile content discloses).
    let tile = ui.interact(
        card,
        ui.scope_id().with(("profile-card", &sub.url)),
        Sense::click(),
    );

    // Head: optional drag handle, logo, name + server count, disclosure / info / menu buttons.
    let head_top = top + 17.0;
    let drag_offset = if draggable { 18.0 } else { 0.0 };
    if draggable {
        let grip = Rect::from_min_size(Pos2::new(ix - 2.0, head_top + 10.0), Vec2::new(16.0, 28.0));
        let grip_resp = ui
            .interact(
                grip,
                ui.scope_id().with(("profile-grip", &sub.url)),
                Sense::drag(),
            )
            .on_hover_cursor(if is_dragged {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            })
            .on_hover_text(lang.tr("Перетащите для сортировки", "Drag to reorder"));
        let dot_color = if grip_resp.hovered() || is_dragged {
            p.accent_ice
        } else {
            p.text_secondary
        };
        let cx = grip.center().x;
        let cy = grip.center().y;
        for dy in [-5.0_f32, 0.0, 5.0] {
            for dx in [-2.5_f32, 2.5] {
                ui.painter()
                    .circle_filled(Pos2::new(cx + dx, cy + dy), 1.3, dot_color);
            }
        }
        if grip_resp.drag_started() {
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::unique("profiles-drag-sub"), sub.url.clone())
            });
        }
    }
    let logo = Rect::from_min_size(
        Pos2::new(ix + drag_offset, head_top + 5.0),
        Vec2::splat(38.0),
    );
    ui.painter().rect(
        logo,
        CornerRadius::same(12),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let initials: String = sub.name.chars().take(2).collect::<String>().to_uppercase();
    centered_text(ui, logo.center(), &initials, theme::sans(12.0, 800), p.text);
    let name_w = (iw - 50.0 - drag_offset - if compact_header { 450. } else { 170. }).max(44.);
    text(
        ui,
        ix + 50.0 + drag_offset,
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
        ix + 50.0 + drag_offset,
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
        btn(156.0),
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
        btn(100.0),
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
    menu.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            lang.tr("Меню подписки", "Subscription menu"),
        )
    });
    let labels = [
        if sub.show_on_home {
            lang.tr("Скрыть с главной", "Hide from Home")
        } else {
            lang.tr("Показывать на главной", "Show on Home")
        },
        lang.tr("Серверы и описание", "Servers and description"),
        lang.tr("Настройки подписки", "Subscription settings"),
        lang.tr("Информация", "Information"),
        lang.tr("Переместить выше", "Move up"),
        lang.tr("Переместить ниже", "Move down"),
        lang.tr("Удалить", "Delete"),
    ];
    match crate::flow::menu(ui, app, &menu, &labels, true) {
        Some(0) => actions.push(Action::SetSubHome(sub.url.clone(), !sub.show_on_home)),
        Some(1) => {
            open_servers(ui.ctx(), &sub.url);
            actions.push(Action::Navigate(Screen::Servers));
        }
        Some(2) => {
            app.extras.sub_settings = Some(crate::model::SubSettingsDraft {
                url: sub.url.clone(),
                name: sub.name.clone(),
                show_on_home: sub.show_on_home,
                interval_minutes: sub.interval_minutes.unwrap_or(60),
            })
        }
        Some(3) => app.extras.sub_info = Some(sub.url.clone()),
        Some(4) => actions.push(Action::MoveSub(sub.url.clone(), -1)),
        Some(5) => actions.push(Action::MoveSub(sub.url.clone(), 1)),
        Some(6) => actions.push(Action::AskRemoveSub(sub.url.clone())),
        _ => {}
    }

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
    if !compact_header {
        hline(ui, ix, ix + iw, footer_top, p.border);
    }
    let action_y = if compact_header {
        head_top + 2.
    } else {
        footer_top + 11.
    };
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
    let refresh_label = lang.tr("Обновить", "Refresh");
    let action_width = |label: &str| {
        (42. + layout(ui, label, theme::sans(10., 600), p.text, 0., f32::INFINITY)
            .size()
            .x)
            .round()
    };
    let space = action_width(&ping_label) + action_width(refresh_label) + 12.;
    let ping = small_button(
        ui,
        ("profile-ping", &sub.url),
        if compact_header {
            ix + iw - 172. - space
        } else {
            ix
        },
        action_y,
        ICON_PING,
        &ping_label,
        &theme,
        pinging || !servers.is_empty(),
    );
    if ping.clicked() {
        if pinging {
            actions.push(Action::CancelPing);
        } else if !servers.is_empty() {
            actions.push(Action::PingSubscription(sub.url.clone()));
        }
    }
    let refreshing = app.busy == Some(Busy::Subscription);
    let refresh = small_button(
        ui,
        ("profile-refresh", &sub.url),
        ping.rect.right() + 12.0,
        action_y,
        ICON_REFRESH,
        refresh_label,
        &theme,
        !refreshing,
    );
    if refresh
        .on_hover_text(lang.tr("Обновить подписку", "Refresh subscription"))
        .clicked()
    {
        actions.push(Action::RefreshSub(sub.url.clone()));
    }
    if compact_header || iw >= 418. {
        let stamp = fetched_label(sub.fetched_at_ms, lang);
        text_right(
            ui,
            ix + iw,
            if compact_header {
                summary_top
            } else {
                footer_top + 25.
            },
            14.5,
            &stamp,
            theme::sans(10.0, 400),
            p.text_secondary,
        );
    }
    if !collapsed {
        let ry = if compact_header {
            footer_top + 16.
        } else {
            let list_top = footer_top + footer_h + 14.;
            hline(ui, ix, ix + iw, list_top, p.border);
            list_top + 13.
        };
        if show_auto {
            auto_row(ui, app, actions, &sub.url, servers, slot(0, ry));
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
        let mut header_index = 0;
        for (idx, server) in servers.iter().enumerate() {
            if let Some(&(start, code)) =
                groups.get(header_index).filter(|(start, _)| *start == idx)
            {
                let stop = groups
                    .get(header_index + 1)
                    .map(|g| g.0)
                    .unwrap_or(servers.len());
                let place = slot(idx + usize::from(show_auto), ry + 33. * header_index as f32);
                paint_flag(
                    ui,
                    Rect::from_min_size(place.min + Vec2::new(8., 3.), Vec2::new(24., 18.)),
                    &server.name,
                    3,
                    p.text_secondary,
                );
                ui.painter().text(
                    place.min + Vec2::new(44., 12.),
                    Align2::LEFT_CENTER,
                    format!("{code}   ·   {}", stop - start),
                    theme::sans(13., 700),
                    p.text_secondary,
                );
                header_index += 1;
            }
            let rect = slot(idx + usize::from(show_auto), ry + 33. * header_index as f32);
            if ui.is_rect_visible(rect) {
                server_row(ui, app, actions, server, favorites, rect);
            }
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
    ui.painter().rect(
        rect,
        15,
        fill,
        Stroke::new(1., p.border),
        StrokeKind::Inside,
    );
    let row_top = rect.center().y - 22.;
    if response.clicked() && can_auto && !searching {
        actions.push(Action::ConnectAuto(sub_url.to_owned()));
    }
    let logo = Rect::from_min_size(rect.left_center() + Vec2::new(15., -19.), Vec2::splat(38.0));
    ui.painter()
        .rect_filled(logo, CornerRadius::same(11), fade(alpha(p.accent, 0.12)));
    crate::icons::paint(
        ui,
        ICON_BOLT,
        Rect::from_center_size(logo.center(), Vec2::splat(20.0)),
        fade(p.accent),
    );
    let title_color = p.text;
    let tx = rect.left() + 66.0;
    let tw = rect.width() - 76.0;
    text(
        ui,
        tx,
        row_top,
        20.3,
        lang.tr("Автовыбор", "Auto select"),
        theme::sans(14.0, 760),
        fade(title_color),
        0.0,
        tw,
    );
    let subtitle = if searching {
        lang.tr("Проверяем доступность…", "Checking availability…")
    } else {
        lang.tr("Подобрать доступный сервер", "Find an available server")
    };
    text(
        ui,
        tx,
        row_top + 24.,
        17.25,
        subtitle,
        theme::sans(12., 400),
        fade(p.text_secondary),
        0.0,
        tw,
    );
}

/// `.parity-server-row`: flag tile, name + "PROTO · TRANSPORT", latency, ✓ and star.
fn server_row(
    ui: &mut Ui,
    app: &mut AppView,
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
    let alias_id = egui::Id::unique(("server-alias", &server.id));
    let mut alias = ui
        .ctx()
        .data_mut(|d| d.get_persisted::<String>(alias_id))
        .unwrap_or_default();
    let response = response.on_hover_ui(|ui| {
        ui.label(egui::RichText::new(&server.name).strong().color(p.text));
        ui.label(server_detail(app, server));
        ui.label(&server.subscription);
        ui.weak(lang.tr("Правый клик для действий", "Right-click for actions"));
    });
    let comparing = app.library.comparing;
    let marked = app.library.compared.contains(&server.id);
    let highlighted = server.active || response.hovered() || (comparing && marked);
    let fill = if server.active {
        alpha(p.accent, 0.10)
    } else if highlighted {
        alpha(p.text, 0.08)
    } else {
        p.control
    };
    ui.painter().rect(
        rect,
        15,
        fill,
        Stroke::new(
            1.,
            if highlighted {
                alpha(p.accent, 0.56)
            } else {
                p.border
            },
        ),
        StrokeKind::Inside,
    );
    let tile = Rect::from_min_size(
        Pos2::new(
            rect.left() + 15.0,
            rect.top() + (rect.height() - 38.0) / 2.0,
        ),
        Vec2::splat(38.0),
    );
    ui.painter()
        .rect_filled(tile, CornerRadius::same(11), p.background);
    paint_flag(
        ui,
        Rect::from_center_size(tile.center(), Vec2::new(28.0, 21.0)),
        &server.name,
        3,
        p.text_secondary,
    );

    let check_w = if server.active || comparing {
        23.0
    } else {
        0.0
    };
    let latency = latency_label_for(
        server.ping_ms,
        &app.settings.latency_protocol,
        &app.settings.prefs.latency_display_format,
    );
    let latency_color = server
        .ping_ms
        .map(|raw| {
            let ms = scaled_latency_ms(raw, &app.settings.latency_protocol);
            if ms < 100 {
                Color32::from_rgb(0x7b, 0xe0, 0x84)
            } else if ms < 250 {
                Color32::from_rgb(0xf5, 0xc0, 0x40)
            } else {
                Color32::from_rgb(0xff, 0x80, 0x80)
            }
        })
        .unwrap_or(p.text_secondary);
    let latency_galley = layout(
        ui,
        &latency,
        theme::sans(11.0, 400),
        latency_color,
        0.0,
        f32::INFINITY,
    );
    let right = select.right() - 8.0 - check_w;
    let bars_w = 18.0;
    let copy_w = (right - latency_galley.size().x - bars_w - 22.0 - (rect.left() + 66.0)).max(60.0);
    let text_top = rect.top() + ((rect.height() - 44.0) * 0.5).max(8.0);
    text(
        ui,
        rect.left() + 66.0,
        text_top,
        20.3,
        &if alias.is_empty() {
            flags::title(&server.name)
        } else {
            alias.clone()
        },
        theme::sans(14.0, 650),
        p.text,
        0.0,
        copy_w,
    );
    let detail = server_detail(app, server);
    text(
        ui,
        rect.left() + 66.0,
        text_top + 24.0,
        17.4,
        &detail,
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        copy_w,
    );
    let lx = right - latency_galley.size().x;
    let bars_rect = Rect::from_min_size(
        Pos2::new(lx - 22.0, rect.top() + (rect.height() - 12.0) / 2.0),
        Vec2::new(14.0, 12.0),
    );
    paint_signal_bars(
        ui,
        bars_rect,
        server.ping_ms,
        &app.settings.latency_protocol,
        theme,
    );
    let ping_btn = Rect::from_min_size(
        Pos2::new(lx - 6.0, rect.top() + (rect.height() - 26.0) / 2.0),
        Vec2::new(latency_galley.size().x + 12.0, 26.0),
    );
    let ping_resp = ui
        .interact(
            ping_btn,
            ui.scope_id().with(("server-ping", &server.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(lang.tr("Проверить пинг сервера", "Ping server"));
    if ping_resp.hovered() {
        let opacity = 0.14;
        ui.painter()
            .rect_filled(ping_btn, CornerRadius::same(8), alpha(p.accent, opacity));
    }
    put(
        ui,
        Pos2::new(lx, ping_btn.top() + 5.0),
        13.0,
        latency_galley,
    );
    if ping_resp.clicked() {
        actions.push(Action::PingServer(server.id.clone()));
    }
    if comparing && !marked {
        ui.painter().text(
            Pos2::new(select.right() - 13., rect.center().y),
            Align2::CENTER_CENTER,
            "+",
            theme::sans(19., 500),
            p.text_secondary,
        );
    } else if server.active || (comparing && marked) {
        // "✓" (13 px text): Golos has no U+2713, so it is stroked.
        let c = Pos2::new(select.right() - 13.0, rect.center().y);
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
        Pos2::new(
            rect.right() - 39.0,
            rect.top() + (rect.height() - 36.0) / 2.0,
        ),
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
            .rect_filled(star_rect, CornerRadius::same(8), alpha(p.text, 0.06));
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
    response.context_menu(|ui| {
        ui.label(lang.tr("Название в списке", "List name"));
        if ui
            .add(
                egui::TextEdit::singleline(&mut alias)
                    .char_limit(48)
                    .hint_text(flags::title(&server.name)),
            )
            .changed()
        {
            ui.ctx()
                .data_mut(|d| d.insert_persisted(alias_id, alias.clone()));
        }
        if ui
            .add_enabled(
                app.library.speed_pending.is_empty() && (marked || app.library.compared.len() < 3),
                egui::Button::new(if marked {
                    lang.tr("Убрать из сравнения", "Remove from comparison")
                } else {
                    lang.tr("Сравнить", "Compare")
                }),
            )
            .clicked()
        {
            app.library.toggle(&server.id);
            ui.close();
        }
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
        let fav_label = if fav {
            lang.tr("Убрать из избранного", "Remove from favorites")
        } else {
            lang.tr("В избранное", "Add to favorites")
        };
        if ui.button(fav_label).clicked() {
            toggle_favorite(ui.ctx(), &server.id);
            ui.close();
        }
        if ui
            .button(lang.tr("Копировать название", "Copy name"))
            .clicked()
        {
            actions.push(Action::Copy(server.name.clone()));
            ui.close();
        }
    });
    if response.clicked() && !ping_resp.clicked() && !star.clicked() {
        if comparing {
            app.library.toggle(&server.id);
        } else {
            actions.push(Action::ConnectServer(server.id.clone()));
        }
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

pub(crate) fn recent_servers(ctx: &egui::Context) -> Vec<String> {
    ctx.data_mut(|d| {
        d.get_persisted_mut_or_default::<Vec<String>>(egui::Id::unique("nimbo.recent_servers"))
            .clone()
    })
}

pub(crate) fn record_recent_server(ctx: &egui::Context, id: &str) {
    if id.trim().is_empty() {
        return;
    }
    ctx.data_mut(|d| {
        let list =
            d.get_persisted_mut_or_default::<Vec<String>>(egui::Id::unique("nimbo.recent_servers"));
        list.retain(|existing| existing != id);
        list.insert(0, id.to_owned());
        list.truncate(3);
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ServerCategory {
    Favorites,
    AdBlock,
    Bypass,
    Regions,
}

impl ServerCategory {
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            ServerCategory::Favorites => lang.tr("Избранные", "Favorites"),
            ServerCategory::AdBlock => lang.tr("Без рекламы", "AdBlock"),
            ServerCategory::Bypass => lang.tr("Обход LTE", "Bypass"),
            ServerCategory::Regions => lang.tr("Европа и регионы", "Regions"),
        }
    }
}

pub(crate) fn group_desktop_servers(
    servers: &[ServerRow],
    favorites: &HashSet<String>,
) -> Vec<(ServerCategory, Vec<ServerRow>)> {
    let mut favs = Vec::new();
    let mut adblock = Vec::new();
    let mut bypass = Vec::new();
    let mut regions = Vec::new();
    for srv in servers {
        if favorites.contains(&srv.id) {
            favs.push(srv.clone());
        } else if crate::model::is_adblock_server(&srv.name) {
            adblock.push(srv.clone());
        } else if crate::model::is_bypass_server(&srv.name) {
            bypass.push(srv.clone());
        } else {
            regions.push(srv.clone());
        }
    }
    let mut out = Vec::new();
    for (cat, list) in [
        (ServerCategory::Favorites, favs),
        (ServerCategory::AdBlock, adblock),
        (ServerCategory::Bypass, bypass),
        (ServerCategory::Regions, regions),
    ] {
        if !list.is_empty() {
            out.push((cat, list));
        }
    }
    out
}

pub(crate) fn paint_signal_bars(
    ui: &Ui,
    rect: Rect,
    ping_ms: Option<u64>,
    latency_proto: &str,
    theme: &Theme,
) {
    let p = theme.palette;
    let (active_bars, active_color) = match ping_ms {
        Some(raw) => {
            let ms = scaled_latency_ms(raw, latency_proto);
            if ms < 100 {
                (3, Color32::from_rgb(0x7b, 0xe0, 0x84))
            } else if ms < 250 {
                (2, Color32::from_rgb(0xf5, 0xc0, 0x40))
            } else {
                (1, Color32::from_rgb(0xff, 0x80, 0x80))
            }
        }
        None => (0, alpha(p.text_secondary, 0.35)),
    };
    let bar_w = 3.0;
    let gap = 2.0;
    let base_x = rect.left();
    for i in 0..3 {
        let h = match i {
            0 => (rect.height() * 0.42).max(4.0),
            1 => (rect.height() * 0.70).max(6.0),
            _ => rect.height().max(8.0),
        };
        let bar = Rect::from_min_size(
            Pos2::new(base_x + i as f32 * (bar_w + gap), rect.bottom() - h),
            Vec2::new(bar_w, h),
        );
        let color = if i < active_bars {
            active_color
        } else {
            alpha(p.text_secondary, 0.25)
        };
        ui.painter().rect_filled(bar, CornerRadius::same(1), color);
    }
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

/// Filter subscription servers by URL/name, quick-filter chip, search aliases, and sort order.
pub(crate) fn filter_and_sort_servers(
    app: &AppView,
    sub: &SubscriptionRow,
    favorites: &HashSet<String>,
    filter: ServerQuickFilter,
    needle: &str,
) -> (usize, Vec<ServerRow>) {
    let mut servers: Vec<ServerRow> = app
        .servers
        .iter()
        .filter(|server| {
            if !server.subscription_url.is_empty() && !sub.url.is_empty() {
                server.subscription_url == sub.url
            } else {
                server.subscription == sub.name
            }
        })
        .cloned()
        .collect();
    let all_count = servers.len();
    servers.retain(|server| filter.matches(server, favorites));
    if !needle.is_empty() {
        servers.retain(|server| server.matches_search(needle));
    }
    match app.settings.prefs.servers_sorting.as_str() {
        "latency" | "ping" => {
            servers.sort_by_key(|s| (!favorites.contains(&s.id), s.ping_ms.unwrap_or(u64::MAX)));
        }
        "name" => {
            servers.sort_by(|a, b| {
                (!favorites.contains(&a.id))
                    .cmp(&!favorites.contains(&b.id))
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        _ => {
            servers.sort_by_key(|s| !favorites.contains(&s.id));
        }
    }
    (all_count, servers)
}

/// Shared filter & sort strip used by both Profiles and Servers screens.
pub(crate) fn quick_filter_bar(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    x0: f32,
    y: f32,
    width: f32,
) -> f32 {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let mut cx = x0;
    let mut cy = y;
    let right_limit = x0 + width;

    for filter in ServerQuickFilter::ALL {
        let label = filter.label(lang);
        let active = app.server_quick_filter == filter;
        let color = if active {
            p.accent_ice
        } else {
            p.text_secondary
        };
        let galley = layout(ui, label, theme::sans(11.5, 600), color, 0.0, f32::INFINITY);
        let pill_w = galley.size().x + 22.0;
        if cx + pill_w > right_limit && cx > x0 {
            cx = x0;
            cy += 34.0;
        }
        let rect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(pill_w, 28.0));
        let resp = ui
            .interact(
                rect,
                ui.scope_id().with(("quick-filter", filter as u8)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let (fill, stroke) = if active {
            (alpha(p.accent, 0.16), alpha(p.accent, 0.55))
        } else if resp.hovered() {
            (alpha(p.text, 0.08), theme::border_strong(theme))
        } else {
            (p.surface, p.border)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(14),
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        put(
            ui,
            Pos2::new(rect.left() + 11.0, rect.top() + 6.0),
            16.0,
            galley,
        );
        if resp.clicked() {
            app.server_quick_filter = filter;
        }
        cx += pill_w + 8.0;
    }

    let sort_key = app.settings.prefs.servers_sorting.as_str();
    let sorts = [
        ("default", lang.tr("По порядку", "Default")),
        ("latency", lang.tr("По пингу", "By ping")),
        ("name", lang.tr("По имени", "By name")),
    ];
    let sort_widths: Vec<f32> = sorts
        .iter()
        .map(|(_, label)| {
            layout(
                ui,
                label,
                theme::sans(11.0, 500),
                p.text_secondary,
                0.0,
                f32::INFINITY,
            )
            .size()
            .x + 18.0
        })
        .collect();
    let sort_total: f32 = sort_widths.iter().sum::<f32>() + 12.0;
    let mut sx = if cx + sort_total + 12.0 <= right_limit {
        right_limit - sort_total
    } else {
        cy += 34.0;
        x0
    };
    for ((key, label), pill_w) in sorts.into_iter().zip(sort_widths) {
        let active = sort_key == key
            || (key == "default"
                && sort_key != "latency"
                && sort_key != "ping"
                && sort_key != "name");
        let color = if active { p.text } else { p.text_secondary };
        let galley = layout(ui, label, theme::sans(11.0, 500), color, 0.0, f32::INFINITY);
        let rect = Rect::from_min_size(Pos2::new(sx, cy + 1.0), Vec2::new(pill_w, 26.0));
        let resp = ui
            .interact(rect, ui.scope_id().with(("sort-pill", key)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let fill = if active {
            p.surface_strong
        } else if resp.hovered() {
            alpha(p.text, 0.06)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(13),
            fill,
            Stroke::new(
                1.0,
                if active {
                    theme::border_strong(theme)
                } else {
                    p.border
                },
            ),
            StrokeKind::Inside,
        );
        put(
            ui,
            Pos2::new(rect.left() + 9.0, rect.top() + 5.0),
            16.0,
            galley,
        );
        if resp.clicked() && !active {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::ServersSorting(key.to_owned()),
            )));
        }
        sx += pill_w + 6.0;
    }
    cy + 28.0
}

fn empty_filtered_profiles(ui: &mut Ui, app: &mut AppView, x0: f32, top: f32, width: f32) -> f32 {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let card = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(width, 132.0));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    centered_text(
        ui,
        Pos2::new(card.center().x, card.top() + 42.0),
        lang.tr("Ничего не найдено", "Nothing found"),
        theme::sans(15.0, 600),
        p.text,
    );
    let btn_rect = Rect::from_center_size(
        Pos2::new(card.center().x, card.top() + 86.0),
        Vec2::new(168.0, 34.0),
    );
    let resp = ui
        .interact(
            btn_rect,
            ui.scope_id().with("reset-filters"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect(
        btn_rect,
        CornerRadius::same(10),
        if resp.hovered() {
            alpha(p.accent, 0.2)
        } else {
            p.surface_strong
        },
        Stroke::new(1.0, theme::border_strong(&theme)),
        StrokeKind::Inside,
    );
    centered_text(
        ui,
        btn_rect.center(),
        lang.tr("Сбросить фильтры", "Reset filters"),
        theme::sans(12.5, 600),
        p.text,
    );
    if resp.clicked() {
        app.search.clear();
        app.server_quick_filter = ServerQuickFilter::All;
    }
    card.bottom()
}

fn mihomo_groups_card(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    x0: f32,
    top: f32,
    width: f32,
) -> f32 {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let ix = x0 + 17.0;
    let iw = width - 34.0;
    let mut cy = top + 46.0;

    // Pre-measure height needed for group chips.
    let mut rows_layout = Vec::new();
    for group in app.mihomo.groups.iter().take(6) {
        let mut gx = ix;
        let mut group_chips = Vec::new();
        cy += 22.0;
        for choice in group.choices.iter().take(18) {
            let galley = layout(ui, choice, theme::sans(11.0, 500), p.text, 0.0, 180.0);
            let w = (galley.size().x + 20.0).min(iw);
            if gx + w > ix + iw && gx > ix {
                gx = ix;
                cy += 30.0;
            }
            group_chips.push((
                choice.clone(),
                Rect::from_min_size(Pos2::new(gx, cy), Vec2::new(w, 26.0)),
            ));
            gx += w + 6.0;
        }
        cy += 34.0;
        rows_layout.push((group, group_chips));
    }

    let card = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, cy + 10.0));
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    text(
        ui,
        ix,
        top + 16.0,
        20.0,
        lang.tr("Группы прокси (Mihomo)", "Proxy groups (Mihomo)"),
        theme::sans(14.0, 600),
        p.text,
        0.0,
        iw,
    );
    for (group, chips) in rows_layout {
        let header_y = chips
            .first()
            .map(|(_, r)| r.top() - 20.0)
            .unwrap_or(top + 46.0);
        text(
            ui,
            ix,
            header_y,
            16.0,
            &format!("{} · {}", group.group, group.kind),
            theme::sans(11.5, 600),
            p.text_secondary,
            0.0,
            iw,
        );
        for (choice, rect) in chips {
            let selected = group.current.as_deref() == Some(choice.as_str());
            let resp = ui
                .interact(
                    rect,
                    ui.scope_id()
                        .with(("mihomo-choice", &group.profile_id, &group.group, &choice)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let (fill, stroke) = if selected {
                (alpha(p.accent, 0.18), p.accent)
            } else if resp.hovered() {
                (alpha(p.text, 0.08), theme::border_strong(theme))
            } else {
                (p.surface_strong, p.border)
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(10),
                fill,
                Stroke::new(1.0, stroke),
                StrokeKind::Inside,
            );
            text(
                ui,
                rect.left() + 10.0,
                rect.top() + 5.0,
                16.0,
                &choice,
                theme::sans(11.0, if selected { 600 } else { 500 }),
                if selected { p.accent_ice } else { p.text },
                0.0,
                rect.width() - 20.0,
            );
            if resp.clicked() && !selected {
                actions.push(Action::SelectMihomoGroupNode {
                    profile_id: group.profile_id.clone(),
                    group: group.group.clone(),
                    name: choice,
                });
            }
        }
    }
    card.bottom()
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

/// Scale raw Nimbo Ping only for `"nimbo"` (or empty default); raw for other protocols.
pub(crate) fn scaled_latency_ms(raw: u64, protocol: &str) -> u64 {
    if protocol.is_empty() || protocol.eq_ignore_ascii_case("nimbo") {
        (raw as f64 / 3.3).round().max(1.0) as u64
    } else {
        raw
    }
}

pub(crate) fn latency_number_for(raw: u64, protocol: &str, format: &str) -> String {
    let scaled = if format.eq_ignore_ascii_case("raw") {
        raw
    } else {
        scaled_latency_ms(raw, protocol)
    };
    if (protocol.is_empty() || protocol.eq_ignore_ascii_case("nimbo"))
        && !format.eq_ignore_ascii_case("raw")
    {
        format!("≈{scaled}")
    } else {
        scaled.to_string()
    }
}

pub(crate) fn latency_label_for(ping: Option<u64>, protocol: &str, format: &str) -> String {
    match ping {
        Some(value) => format!("{} ms", latency_number_for(value, protocol, format)),
        None => "—".into(),
    }
}

/// `LatencyDisplay` with the default `nimbo` probe: "≈12 ms" estimate, "—" without data.
#[allow(dead_code)]
pub(crate) fn latency_label(ping: Option<u64>) -> String {
    latency_label_for(ping, "nimbo", "ms")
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
pub(crate) fn small_button(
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

pub(crate) fn paint_cross(ui: &Ui, center: Pos2, half: f32, color: Color32) {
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

pub(crate) fn sub_dialogs(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let theme = app.theme.clone();
    server_inspector_dialog(ui, app, actions);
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

fn server_inspector_dialog(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let Some(mut state) = app.extras.server_inspector.clone() else {
        return;
    };
    let lang = app.lang;
    let theme = app.theme.clone();
    let p = theme.palette;
    let mut should_close = false;
    let closed = crate::widgets::universal_dialog(
        ui.ctx(),
        "server-inspector-dialog",
        &theme,
        &state.meta.name,
        480.0,
        |ui, close| {
            let endpoint = if state.meta.port > 0 {
                format!(
                    "{}:{} · {} · {} ({})",
                    state.meta.host,
                    state.meta.port,
                    state.meta.protocol,
                    state.meta.transport,
                    state.meta.security
                )
            } else {
                format!("{} · {}", state.meta.protocol, state.meta.transport)
            };
            ui.label(
                egui::RichText::new(endpoint)
                    .font(crate::theme::sans(12.0, 500))
                    .color(p.text_secondary),
            );
            if let Some(sni) = &state.meta.sni {
                ui.label(
                    egui::RichText::new(format!("SNI: {sni}"))
                        .font(FontId::monospace(11.0))
                        .color(p.text_secondary),
                );
            }
            ui.add_space(6.0);

            let report = state.report.as_ref();
            let tcp_val = report
                .and_then(|r| r.tcp_ms)
                .map(|ms| format!("{ms} ms"))
                .unwrap_or_else(|| "—".into());
            let ttfb_val = report
                .and_then(|r| r.ttfb_ms)
                .map(|ms| format!("{ms} ms"))
                .unwrap_or_else(|| "—".into());
            let dl_val = report
                .and_then(|r| r.download_mbps)
                .map(|v| format!("{v:.1} Mbps"))
                .unwrap_or_else(|| "—".into());
            let exit_val = match (
                report.and_then(|r| r.exit_ip.as_deref()),
                report.and_then(|r| r.exit_country.as_deref()),
            ) {
                (Some(ip), Some(cc)) => format!("{ip} ({cc})"),
                (Some(ip), None) => ip.to_owned(),
                (None, Some(cc)) => cc.to_owned(),
                _ => "—".into(),
            };
            ui.columns(2, |cols| {
                for (col_idx, label, value) in [
                    (0, "TCP", tcp_val),
                    (1, "TTFB", ttfb_val),
                    (0, lang.tr("Скорость ↓", "Download ↓"), dl_val),
                    (1, lang.tr("Выходной IP", "Exit IP"), exit_val),
                ] {
                    cols[col_idx].group(|ui| {
                        ui.label(
                            egui::RichText::new(label)
                                .font(crate::theme::sans(10.5, 500))
                                .color(p.text_secondary),
                        );
                        ui.label(
                            egui::RichText::new(value)
                                .font(FontId::monospace(12.5))
                                .color(p.text),
                        );
                    });
                }
            });

            if let Some(err) = &state.error {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(err)
                        .font(crate::theme::sans(11.5, 400))
                        .color(p.amber),
                );
            }

            if state.show_qr {
                ui.add_space(8.0);
                if let Ok(code) = qrcode::QrCode::new(state.meta.share_text.as_bytes()) {
                    let qr_w = code.width();
                    let size = 164.0_f32;
                    let (qr_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(size + 16.0), Sense::hover());
                    ui.painter()
                        .rect_filled(qr_rect, CornerRadius::same(10), Color32::WHITE);
                    let cell = size / qr_w as f32;
                    let origin = qr_rect.min + Vec2::splat(8.0);
                    for y in 0..qr_w {
                        for x in 0..qr_w {
                            if code[(x, y)] == qrcode::Color::Dark {
                                let module = Rect::from_min_size(
                                    origin + Vec2::new(x as f32 * cell, y as f32 * cell),
                                    Vec2::splat(cell.ceil()),
                                );
                                ui.painter().rect_filled(
                                    module,
                                    CornerRadius::ZERO,
                                    Color32::BLACK,
                                );
                            }
                        }
                    }
                }
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let speed_label = if state.testing {
                    lang.tr("Замер…", "Testing…")
                } else {
                    lang.tr("Тест скорости", "Speed test")
                };
                if crate::widgets::primary_button(ui, &theme, speed_label, !state.testing).clicked()
                {
                    actions.push(Action::RunServerSpeedTest(state.meta.id.clone()));
                }
                if crate::widgets::secondary_button(
                    ui,
                    &theme,
                    if state.show_qr {
                        lang.tr("Скрыть QR", "Hide QR")
                    } else {
                        "QR"
                    },
                )
                .clicked()
                {
                    state.show_qr = !state.show_qr;
                }
                if crate::widgets::secondary_button(ui, &theme, lang.tr("Копировать", "Copy"))
                    .clicked()
                {
                    actions.push(Action::Copy(state.meta.share_text.clone()));
                }
                if crate::widgets::secondary_button(ui, &theme, lang.tr("Подключиться", "Connect"))
                    .clicked()
                {
                    actions.push(Action::ConnectServer(state.meta.id.clone()));
                    *close = true;
                    should_close = true;
                }
                if crate::widgets::secondary_button(ui, &theme, lang.tr("Закрыть", "Close"))
                    .clicked()
                {
                    *close = true;
                    should_close = true;
                }
            });
        },
    );
    if closed || should_close {
        actions.push(Action::CloseServerInspector);
        app.extras.server_inspector = None;
    } else {
        app.extras.server_inspector = Some(state);
    }
}

pub(crate) fn compute_reordered_urls(
    urls: &[String],
    dragged: &str,
    pointer_y: f32,
    card_rects: &[(String, Rect)],
) -> Option<Vec<String>> {
    if !urls.iter().any(|u| u == dragged) || card_rects.len() < 2 {
        return None;
    }
    let remaining: Vec<&String> = urls.iter().filter(|u| u.as_str() != dragged).collect();
    let insert_at = remaining
        .iter()
        .filter(|url| {
            card_rects
                .iter()
                .find(|(u, _)| u == url.as_str())
                .is_some_and(|(_, r)| r.center().y < pointer_y)
        })
        .count();
    let mut next: Vec<String> = remaining.into_iter().cloned().collect();
    next.insert(insert_at, dragged.to_owned());
    if next == urls {
        None
    } else {
        Some(next)
    }
}

fn insertion_indicator_y(pointer_y: f32, card_rects: &[(String, Rect)]) -> Option<f32> {
    if card_rects.is_empty() {
        return None;
    }
    for (idx, (_, rect)) in card_rects.iter().enumerate() {
        if pointer_y <= rect.center().y {
            return Some(if idx == 0 {
                rect.top() - 8.0
            } else {
                (card_rects[idx - 1].1.bottom() + rect.top()) * 0.5
            });
        }
    }
    card_rects.last().map(|(_, rect)| rect.bottom() + 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_latency_applies_only_to_nimbo() {
        assert_eq!(scaled_latency_ms(330, "nimbo"), 100);
        assert_eq!(scaled_latency_ms(330, ""), 100);
        assert_eq!(scaled_latency_ms(330, "tcp"), 330);
        assert_eq!(latency_label_for(Some(330), "nimbo", "ms"), "≈100 ms");
        assert_eq!(latency_label_for(Some(330), "tcp", "ms"), "330 ms");
        assert_eq!(latency_label_for(None, "nimbo", "ms"), "—");
    }

    #[test]
    fn reorders_subscription_urls_by_drop_position() {
        let urls = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let rects = vec![
            (
                "a".to_owned(),
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0)),
            ),
            (
                "b".to_owned(),
                Rect::from_min_max(Pos2::new(0.0, 116.0), Pos2::new(100.0, 216.0)),
            ),
            (
                "c".to_owned(),
                Rect::from_min_max(Pos2::new(0.0, 232.0), Pos2::new(100.0, 332.0)),
            ),
        ];
        assert_eq!(compute_reordered_urls(&urls, "a", 60.0, &rects), None);
        assert_eq!(
            compute_reordered_urls(&urls, "a", 200.0, &rects),
            Some(vec!["b".to_owned(), "a".to_owned(), "c".to_owned()])
        );
        assert_eq!(
            compute_reordered_urls(&urls, "a", 320.0, &rects),
            Some(vec!["b".to_owned(), "c".to_owned(), "a".to_owned()])
        );
        assert_eq!(
            compute_reordered_urls(&urls, "c", 10.0, &rects),
            Some(vec!["c".to_owned(), "a".to_owned(), "b".to_owned()])
        );
    }
}
