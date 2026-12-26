use super::*;
use crate::screens::profiles;

#[derive(Clone, Default)]
struct Picker {
    query: String,
    favorites: bool,
    by_ping: bool,
    focused: bool,
}

fn picker_id() -> egui::Id {
    egui::Id::unique("nimbo.quick-server")
}

pub(crate) fn open(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(picker_id(), Picker::default()));
}

pub(in crate::screens) fn server_picker(
    gui: &egui::Context,
    app: &AppView,
    actions: &mut Vec<Action>,
    now: u64,
) {
    let mut state = gui.data(|d| d.get_temp::<Picker>(picker_id()));
    if gui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
        state = Some(Picker::default());
    }
    let Some(mut picker) = state else { return };
    let ctx = Ctx::new(app, now);
    let p = ctx.theme.palette;
    let favs = profiles::favorites(gui);
    let title = if ctx.state == HomeState::Connected {
        ctx.tr("Сменить сервер", "Switch server")
    } else {
        ctx.tr("Выбрать сервер", "Select server")
    };
    let close =
        widgets::universal_dialog(gui, "quick-server", ctx.theme, title, 530., |ui, close| {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.), Sense::hover());
            ui.painter().rect_filled(r, 10, p.control);
            icon(
                ui,
                "bd3a8118",
                r.left() + 12.,
                r.top() + 12.,
                18.,
                p.text_secondary,
            );
            let mut input = r.shrink(10.);
            input.min.x += 28.;
            let search = profiles::text_input(
                ui,
                input,
                &mut picker.query,
                ctx.tr(
                    "Страна, сервер или подписка",
                    "Country, server or subscription",
                ),
                sans(14., 500),
                ctx.theme,
            );
            if !picker.focused {
                search.request_focus();
                picker.focused = true;
            }
            ui.horizontal_wrapped(|ui| {
                if pill_button(
                    ui,
                    ctx.theme,
                    ctx.tr("Все", "All"),
                    !picker.favorites,
                    p.accent,
                    None,
                    None,
                )
                .clicked()
                {
                    picker.favorites = false;
                }
                if pill_button(
                    ui,
                    ctx.theme,
                    ctx.tr("Избранное", "Favorites"),
                    picker.favorites,
                    p.accent,
                    None,
                    None,
                )
                .clicked()
                {
                    picker.favorites = true;
                }
                if pill_button(
                    ui,
                    ctx.theme,
                    ctx.tr("По пингу", "By ping"),
                    picker.by_ping,
                    p.accent,
                    None,
                    None,
                )
                .clicked()
                {
                    picker.by_ping = !picker.by_ping;
                }
            });
            let query = picker.query.trim().to_lowercase();
            let mut rows: Vec<_> = app
                .servers
                .iter()
                .filter(|s| {
                    (!picker.favorites || favs.contains(&s.id))
                        && (s.matches_search(&query)
                            || s.subscription.to_lowercase().contains(&query)
                            || flags::country_code(&s.name).is_some_and(|code| {
                                country_name(code, ctx.ru).to_lowercase().contains(&query)
                            }))
                })
                .collect();
            if picker.by_ping {
                rows.sort_by_key(|s| s.ping_ms.unwrap_or(u64::MAX));
            }
            if let [server] = rows.as_slice() {
                if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    *close = choose(&ctx, server, actions);
                }
            }
            if rows.is_empty() {
                widgets::muted(
                    ui,
                    ctx.theme,
                    if app.servers.is_empty() {
                        ctx.tr(
                            "Добавьте подписку в разделе серверов",
                            "Add a subscription under Servers",
                        )
                    } else {
                        ctx.tr("Нет подходящих серверов", "No matches")
                    },
                );
                if widgets::secondary_button(
                    ui,
                    ctx.theme,
                    ctx.tr("Открыть серверы", "Open servers"),
                )
                .clicked()
                {
                    actions.push(Action::Navigate(Screen::Profiles));
                    *close = true;
                }
            } else {
                ui.spacing_mut().item_spacing.y = 0.;
                let height = (gui.content_rect().height() - 260.)
                    .clamp(60., 410.)
                    .min(rows.len() as f32 * 60.);
                egui::ScrollArea::vertical()
                    .id_salt(("picks", &picker.query, picker.favorites, picker.by_ping))
                    .min_scrolled_height(height)
                    .max_height(height)
                    .show_rows(ui, 60., rows.len(), |ui, range| {
                        for idx in range {
                            let s = rows[idx];
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width() - 8., 60.),
                                Sense::hover(),
                            );
                            if server_row(ui, &ctx, r, s, favs.contains(&s.id), actions) {
                                *close = true;
                            }
                        }
                    });
            }
        });
    gui.data_mut(|d| {
        if close {
            d.remove::<Picker>(picker_id());
        } else {
            d.insert_temp(picker_id(), picker);
        }
    });
}

fn favorite_button(ui: &Ui, ctx: &Ctx, r: Rect, s: &ServerRow, selected: bool) {
    let p = ctx.theme.palette;
    let resp = ui
        .interact(r, ui.scope_id().with(("pin", &s.id)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if selected {
            ctx.tr("Убрать из избранного", "Remove from favorites")
        } else {
            ctx.tr("В избранное", "Add to favorites")
        });
    if resp.hovered() {
        ui.painter().rect_filled(r, 10, p.control);
    }
    icons::paint(
        ui,
        "04cb8151",
        Rect::from_center_size(r.center(), Vec2::splat(18.)),
        if selected { p.red } else { p.text_secondary },
    );
    if resp.clicked() {
        profiles::toggle_favorite(ui.ctx(), &s.id);
    }
}

fn server_text(ui: &Ui, ctx: &Ctx, r: Rect, s: &ServerRow, hero: bool) {
    let p = ctx.theme.palette;
    let y = r.center().y;
    let mut x = r.left();
    if r.width() > 170. {
        profiles::paint_flag(
            ui,
            Rect::from_center_size(egui::pos2(x + 15., y), egui::vec2(30., 22.)),
            &s.name,
            5,
            p.text_secondary,
        );
        x += 43.;
    }
    let ping = s.ping_ms.map(|raw| {
        if ctx.app.settings.latency_protocol.trim() == "nimbo" {
            format!("≈{} ms", (raw as f64 / 3.3).round() as u64)
        } else {
            format!("{raw} ms")
        }
    });
    let mut right = r.right();
    if let Some(label) = ping.filter(|_| r.width() > 155.) {
        let g = layout(ui, &label, sans(12., 600), p.text_secondary, 0., 78.);
        let tx = right - g.size().x;
        put(ui, g, tx, r.top(), r.height());
        right = tx - 10.;
    }
    let width = (right - x).max(10.);
    let name = s
        .name
        .trim_start_matches(|c: char| ('🇦'..='🇿').contains(&c))
        .trim();
    put(
        ui,
        layout(
            ui,
            name,
            sans(if hero { 15. } else { 14. }, 650),
            p.text,
            0.,
            width,
        ),
        x,
        y - 20.,
        21.,
    );
    let detail = if s.subscription.is_empty() {
        s.protocol.clone()
    } else {
        format!("{} · {}", s.subscription, s.protocol)
    };
    put(
        ui,
        layout(ui, &detail, sans(11.5, 500), p.text_secondary, 0., width),
        x,
        y + 1.,
        18.,
    );
}

fn server_row(
    ui: &Ui,
    ctx: &Ctx,
    r: Rect,
    s: &ServerRow,
    fav: bool,
    actions: &mut Vec<Action>,
) -> bool {
    let p = ctx.theme.palette;
    let mut body = r;
    body.max.x -= 38.;
    let resp = ui
        .interact(body, ui.scope_id().with(("switch", &s.id)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&s.name);
    let active = ctx.server.is_some_and(|row| row.id == s.id);
    if resp.hovered() || active {
        ui.painter().rect_filled(
            body.shrink2(egui::vec2(0., 2.)),
            10,
            if resp.hovered() {
                p.control
            } else {
                fade(p.accent, 0.07)
            },
        );
    }
    server_text(ui, ctx, body.shrink2(egui::vec2(9., 0.)), s, false);
    favorite_button(
        ui,
        ctx,
        Rect::from_center_size(egui::pos2(r.right() - 18., r.center().y), Vec2::splat(34.)),
        s,
        fav,
    );
    resp.clicked() && choose(ctx, s, actions)
}

fn choose(ctx: &Ctx, s: &ServerRow, actions: &mut Vec<Action>) -> bool {
    if ctx.busy() {
        return false;
    }
    if ctx.state == HomeState::Connected {
        if !ctx.server.is_some_and(|row| row.id == s.id) {
            actions.push(Action::ConnectServer(s.id.clone()));
        }
    } else {
        actions.push(Action::SelectServer(s.id.clone()));
    }
    true
}

pub(super) fn quick_picks(ui: &mut Ui, ctx: &Ctx, r: Rect, actions: &mut Vec<Action>) {
    let p = ctx.theme.palette;
    surface(ui, ctx.theme, r, 18);
    let inner = r.shrink(if r.width() < 230. { 10. } else { 18. });
    let favs = profiles::favorites(ui.ctx());
    let mut rows: Vec<_> = ctx
        .app
        .servers
        .iter()
        .filter(|s| favs.contains(&s.id))
        .take(4)
        .collect();
    let mut title = ctx.tr("Избранное", "Favorites");
    if rows.is_empty() {
        rows = profiles::recent_servers(ui.ctx())
            .iter()
            .filter_map(|id| ctx.app.servers.iter().find(|s| &s.id == id))
            .collect();
        title = ctx.tr("Недавние", "Recent");
    }
    if rows.is_empty() {
        rows = ctx.app.servers.iter().take(4).collect();
        title = ctx.tr("Серверы", "Servers");
    }
    let link = if inner.width() < 222. {
        ctx.tr("Все", "All")
    } else {
        ctx.tr("Все серверы", "All servers")
    };
    let g = layout(ui, link, sans(12., 600), p.accent, 0., 100.);
    let x = inner.right() - g.size().x - 18.;
    put(ui, g, x, inner.top(), 26.);
    icon(
        ui,
        ICON_CHEVRON_RIGHT,
        inner.right() - 14.,
        inner.top() + 6.,
        14.,
        p.accent,
    );
    put(
        ui,
        layout(
            ui,
            title,
            sans(17., 700),
            p.text,
            0.,
            (x - inner.left() - 6.).max(5.),
        ),
        inner.left(),
        inner.top(),
        26.,
    );
    if ui
        .interact(
            Rect::from_min_size(inner.min, egui::vec2(inner.width(), 30.)),
            ui.scope_id().with("all-servers"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        open(ui);
    }
    if rows.is_empty() {
        put(
            ui,
            layout(
                ui,
                ctx.tr("Добавить подписку", "Add subscription"),
                sans(14., 600),
                p.text,
                0.,
                inner.width(),
            ),
            inner.left(),
            inner.top() + 40.,
            32.,
        );
        if ui
            .interact(
                Rect::from_min_max(inner.min + egui::vec2(0., 35.), inner.max),
                ui.scope_id().with("add-server"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(Action::Navigate(Screen::Profiles));
        }
        return;
    }
    let available = inner.height() - 34.;
    let count = rows.len().min(((available / 55.) as usize).max(1));
    let height = (available / count as f32).min(68.);
    for (idx, s) in rows.iter().take(count).enumerate() {
        let row = Rect::from_min_size(
            inner.min + egui::vec2(0., 34. + idx as f32 * height),
            egui::vec2(inner.width(), height),
        );
        if idx > 0 {
            hline(ui, ctx.theme, row.left() + 10., row.right() - 8., row.top());
        }
        server_row(ui, ctx, row, s, favs.contains(&s.id), actions);
    }
}

pub(super) fn hero(ui: &mut Ui, ctx: &Ctx, actions: &mut Vec<Action>) {
    let p = ctx.theme.palette;
    let w = (ui.available_width() - 10.).max(200.);
    let expanded = ctx.app.settings.home_view_map;
    let motion = ctx.app.settings.prefs.nav_icon_motion;
    let t = if motion {
        ui.ctx()
            .animate_bool_with_time(ui.scope_id().with("dashboard-map"), expanded, 0.38)
    } else if expanded {
        1.
    } else {
        0.
    };
    let progress = t * t * (3. - 2. * t);
    let stacked = w < 748.;
    let base = if w < 540. { 260. } else { 298. };
    let map_h = (ui.ctx().content_rect().height() - 416.).clamp(332., 438.);
    let height = base + progress * if stacked { map_h } else { map_h + 18. - base };
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    surface(ui, ctx.theme, r, 22);
    let margin = (w * 0.045).clamp(16., 40.);
    let x = r.left() + margin;
    let compact_width = if w < 540. {
        (w - 2. * margin).min(360.)
    } else {
        (w * 0.4).clamp(270., 360.)
    };
    let width = if stacked {
        egui::lerp(compact_width..=w - 2. * margin, progress)
    } else {
        compact_width
    };
    // Hand off a single viewport at the midpoint, including during reversed transitions.
    if progress < 0.5 && w >= 540. {
        let left = x + width + 12.;
        let clip = Rect::from_min_max(egui::pos2(left, r.top()), r.right_bottom());
        let mut preview = ui.new_child(egui::UiBuilder::new().max_rect(clip));
        preview.set_opacity(1. - 2. * progress);
        globe(&preview, ctx, r, left, progress);
        let label = ctx.tr("Открыть карту", "Open map");
        let hit = ui
            .interact(clip, ui.scope_id().with("expand-globe"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label);
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !expanded, label));
        if !expanded && hit.clicked() {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::HomeViewMap(true),
            )));
        }
    } else if progress >= 0.5 {
        let mut slot = r.shrink(9.);
        if stacked {
            slot.min.y = r.top() + base - 9.;
        } else {
            slot.min.x = x + width + 14.;
        }
        let mut map = ui.new_child(egui::UiBuilder::new().max_rect(slot));
        map.set_clip_rect(slot.intersect(ui.clip_rect()));
        map.set_opacity(2. * progress - 1.);
        if progress < 1. {
            map.disable();
        }
        map_view(&mut map, ctx, actions, slot);
    }
    let y = r.top() + (if stacked { base } else { height }) * 0.5 - 108.;
    let status = match ctx.app.status.state {
        ConnState::Error => p.red,
        ConnState::Connected => p.green,
        ConnState::Connecting => p.amber,
        _ => p.text_secondary,
    };
    let dot = egui::pos2(x + 8., y + 10.);
    ui.painter().circle_filled(dot, 9., fade(status, 0.15));
    ui.painter().circle_filled(dot, 4., status);
    let meta = if ctx.state == HomeState::Connected {
        format!("{}   ·   {}", ctx.mode_label(), ctx.session_label())
    } else {
        ctx.mode_label().to_owned()
    };
    put(
        ui,
        layout(ui, &meta, sans(13., 600), p.text_secondary, 0., width - 24.),
        x + 24.,
        y,
        20.,
    );
    let title = if ctx.app.status.state == ConnState::Error {
        ctx.tr("Ошибка VPN", "VPN error")
    } else {
        ctx.state_word()
    };
    put(
        ui,
        layout(
            ui,
            title,
            sans((width / 8.5).clamp(20., 40.), 700),
            p.text,
            -0.8,
            width,
        ),
        x,
        y + 22.,
        52.,
    );
    let server = Rect::from_min_size(egui::pos2(x, y + 87.), egui::vec2(width, 64.));
    let resp = ui
        .interact(server, ui.scope_id().with("choose-server"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect(
        server,
        14,
        if resp.hovered() {
            p.surface_strong
        } else {
            p.control
        },
        Stroke::new(1., p.border),
        StrokeKind::Inside,
    );
    let mut body = server.shrink2(egui::vec2(14., 0.));
    body.max.x -= 23.;
    if let Some(s) = ctx.server {
        server_text(ui, ctx, body, s, true);
        if resp.on_hover_text(&s.name).clicked() {
            open(ui);
        }
    } else {
        put(
            ui,
            layout(
                ui,
                ctx.tr("Серверов пока нет", "No servers yet"),
                sans(14., 600),
                p.text_secondary,
                0.,
                body.width(),
            ),
            body.left(),
            server.top(),
            64.,
        );
        if resp.clicked() {
            actions.push(Action::Navigate(Screen::Profiles));
        }
    }
    icon(
        ui,
        ICON_CHEVRON_RIGHT,
        server.right() - 29.,
        server.center().y - 8.,
        16.,
        p.text,
    );
    let mut button = Rect::from_min_size(egui::pos2(x, y + 168.), egui::vec2(width, 48.));
    if let Some(s) = ctx.server.filter(|_| width >= 238.) {
        let heart = Rect::from_center_size(
            button.right_center() - egui::vec2(24., 0.),
            Vec2::splat(48.),
        );
        ui.painter().rect(
            heart,
            14,
            p.control,
            Stroke::new(1., p.border),
            StrokeKind::Inside,
        );
        favorite_button(
            ui,
            ctx,
            heart,
            s,
            profiles::favorites(ui.ctx()).contains(&s.id),
        );
        button.max.x -= 60.;
    }
    let add = ctx.server.is_none() && ctx.state == HomeState::Idle;
    let enabled = ctx.can_toggle() || add;
    let resp = ui.interact(button, ui.scope_id().with("home-connect"), Sense::click());
    let fill = if enabled && resp.hovered() {
        widgets::lerp_color(p.accent, p.background, 0.1)
    } else {
        p.accent
    };
    ui.painter()
        .rect_filled(button, 14, fade(fill, if enabled { 1. } else { 0.65 }));
    let label = if add {
        ctx.tr("Добавить подписку", "Add subscription")
    } else {
        ctx.action_label()
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let g = layout(
        ui,
        label,
        sans(14., 650),
        p.on_accent(),
        0.,
        button.width() - 42.,
    );
    let tx = button.center().x - (g.size().x + 28.) * 0.5;
    let icon_rect =
        Rect::from_center_size(egui::pos2(tx + 9., button.center().y), Vec2::splat(18.));
    if add {
        icons::paint(ui, ICON_CHEVRON_RIGHT, icon_rect, p.on_accent());
    } else {
        state_icon(ui, ctx, icon_rect, p.on_accent());
    }
    put(ui, g, tx + 28., button.top(), 48.);
    if enabled
        && resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        if add {
            actions.push(Action::Navigate(Screen::Profiles));
        } else {
            ctx.toggle(actions);
        }
    }
}

// Orthographic projection of the bundled map. No network lookups or idle animation.
fn globe(ui: &Ui, ctx: &Ctx, r: Rect, left: f32, progress: f32) {
    let p = ctx.theme.palette;
    let map = world();
    let iso = ctx.server.and_then(|s| flags::country_code(&s.name));
    let dest = iso.and_then(|code| map.countries.get(code)).copied();
    let (lat, lon) = dest.unwrap_or((50., 15.));
    let clip = Rect::from_min_max(
        egui::pos2(left, r.top() + 2.),
        r.right_bottom() - egui::vec2(11., 5.),
    );
    let painter = ui.painter().with_clip_rect(clip);
    let radius = (clip.width() * 0.49).min(305.) * (1. - progress * 0.55);
    let center = egui::pos2(clip.center().x, r.top() + radius + 32.);
    let cam = (lat - 24.).clamp(-57., 42.);
    let project = |a, b| project_sphere(a, b, cam, lon + 10., center, radius);
    let ink = if ctx.state == HomeState::Connected {
        p.accent
    } else {
        p.text_secondary
    };
    for i in 1..=12 {
        painter.circle_stroke(
            center,
            radius + i as f32,
            Stroke::new(2., fade(ink, 0.022 * (1. - i as f32 / 13.))),
        );
    }
    painter.circle_filled(center, radius, fade(p.accent, 0.044));
    painter.circle_stroke(center, radius, Stroke::new(1.3, fade(ink, 0.36)));
    let grid = Stroke::new(0.7, fade(ink, 0.13));
    for n in 0..24 {
        let path: Vec<_> = (-45..=45)
            .filter_map(|j| project(j as f32 * 2., n as f32 * 15.).map(|v| v.0))
            .collect();
        if path.len() > 1 {
            painter.add(Shape::line(path, grid));
        }
    }
    for n in -5..=5 {
        let path: Vec<_> = (-90..=90)
            .filter_map(|j| project(n as f32 * 15., lon + 10. + j as f32 * 2.).map(|v| v.0))
            .collect();
        if path.len() > 1 {
            painter.add(Shape::line(path, grid));
        }
    }
    // Keep a single mesh per dashboard. Repainting telemetry should not reproject
    // thousands of points, and resizing should not retain old meshes.
    let key = (clip, iso, ink);
    let id = ui.scope_id().with("dashboard-land");
    type CachedLand = ((Rect, Option<&'static str>, Color32), Arc<egui::Mesh>);
    if let Some((_, mesh)) = ui
        .data(|d| d.get_temp::<CachedLand>(id))
        .filter(|(k, _)| *k == key)
    {
        painter.add(Shape::Mesh(mesh));
    } else {
        let mut mesh = egui::Mesh::default();
        for &(b, a) in &map.land {
            if let Some((pos, z)) = project(a, b) {
                if clip.contains(pos) {
                    push_mesh_dot(
                        &mut mesh,
                        pos,
                        (radius / 240.).clamp(0.65, 1.15),
                        fade(ink, 0.12 + z * 0.42),
                        true,
                    );
                }
            }
        }
        let mesh = Arc::new(mesh);
        ui.data_mut(|d| d.insert_temp(id, (key, mesh.clone())));
        painter.add(Shape::Mesh(mesh));
    }
    let Some((end, _)) = dest.and_then(|(a, b)| project(a, b)) else {
        return;
    };
    if ctx.state == HomeState::Connected {
        #[cfg(test)]
        let origin = map.timezones.get("Europe/Moscow");
        #[cfg(not(test))]
        let origin = local_zone()
            .iana
            .as_deref()
            .and_then(|zone| map.timezones.get(zone));
        if let Some((a, b)) = origin {
            if let Some((start, _)) = project(*a, *b) {
                let control =
                    start.lerp(end, 0.5) - egui::vec2(0., (start.distance(end) * 0.74).min(112.));
                let points: Vec<_> = (0..=48)
                    .map(|i| {
                        let t = i as f32 / 48.;
                        start.lerp(control, t).lerp(control.lerp(end, t), t)
                    })
                    .collect();
                painter.add(Shape::line(points, Stroke::new(2., p.accent)));
                painter.circle_filled(start, 4., p.text);
            }
        }
    }
    painter.circle_filled(end, 16., fade(ink, 0.23));
    painter.circle_filled(end, 6., ink);
    painter.circle_filled(end, 2.5, p.surface);
    let name = country_name(iso.unwrap_or_default(), ctx.ru);
    let g = layout(ui, &name, sans(12., 650), p.text, 0., clip.width() * 0.6);
    let tag = Rect::from_center_size(end + egui::vec2(0., 31.), egui::vec2(g.size().x + 24., 28.));
    painter.rect(
        tag,
        14,
        p.surface,
        Stroke::new(1., p.border),
        StrokeKind::Inside,
    );
    put(ui, g, tag.left() + 12., tag.top(), 28.);
}
