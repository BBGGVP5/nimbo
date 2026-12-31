//! Gaming routes: keep transport pings and measured UDP quality separate.
use crate::{
    model::{Action, AppView, ConnState, Screen},
    theme::{self, Palette},
};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use nimbo_desktop_core::gaming::Sample;
use std::time::Duration;

fn card(ui: &Ui, r: Rect, p: Palette) {
    ui.painter().rect(
        r,
        20,
        p.surface,
        Stroke::new(1., p.border),
        StrokeKind::Inside,
    );
}
fn button(ui: &mut Ui, r: Rect, label: &str, p: Palette, primary: bool, enabled: bool) -> bool {
    let response = ui.interact(
        r,
        ui.scope_id().with(("gaming-button", label)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let bg = if !enabled {
        p.soft
    } else if primary {
        p.accent
    } else if response.hovered() {
        p.surface_strong
    } else {
        p.control
    };
    ui.painter().rect(
        r,
        12,
        bg,
        Stroke::new(
            1.,
            if response.hovered() && enabled {
                p.text
            } else {
                p.border
            },
        ),
        StrokeKind::Inside,
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        theme::sans(14., 700),
        if enabled { p.on(bg) } else { p.text_secondary },
    );
    enabled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
}
fn wave(ui: &Ui, r: Rect, p: Palette, animate: bool, active: bool, connected: bool) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let t = if animate {
        ui.ctx().request_repaint_after(Duration::from_millis(40));
        ui.input(|i| i.time) as f32
    } else {
        0.
    };
    let painter = ui.painter_at(r);
    let clock = ui.input(|i| i.time);
    let id = ui.scope_id().with("gaming-enter");
    let start = ui.data_mut(|d| {
        let (mut since, last, was) = d
            .get_temp::<(f64, f64, bool)>(id)
            .unwrap_or((clock, clock, active));
        if clock - last > 0.6 || (active && !was) {
            since = clock;
        }
        d.insert_temp(id, (since, clock, active));
        since
    });
    let progress = if animate {
        ((clock - start) as f32 / 0.65).clamp(0., 1.)
    } else {
        1.
    };
    let arrival = 1. - (1. - progress).powi(3);
    let sz = (r.width() * 0.76).min(282.)
        * (0.78 + 0.22 * arrival + 0.075 * (progress * std::f32::consts::TAU).sin());
    let origin = r.center() + vec2(0., (t * 1.6).sin() * 3. + (1. - arrival) * 72.);
    if animate && (active || progress < 1.) {
        for i in 0..3 {
            let phase = (if active {
                (clock - start) as f32 * 0.72
            } else {
                progress
            } + i as f32 / 3.)
                .fract();
            painter.circle_stroke(
                origin,
                sz * (0.23 + phase * 0.55),
                Stroke::new(1.5, p.accent.gamma_multiply((1. - phase) * 0.38)),
            );
        }
    }
    if animate {
        let id = ui.scope_id().with("gaming-confirm");
        let (was, mut since) = ui
            .data_mut(|d| d.get_temp::<(bool, f64)>(id))
            .unwrap_or((false, -10.));
        if connected && !was {
            since = clock;
        }
        ui.data_mut(|d| d.insert_temp(id, (connected, since)));
        for delay in [0., 0.22, 0.44] {
            let u = ((clock - since) as f32 - delay) / 1.1;
            if connected && (0.0..1.).contains(&u) {
                painter.circle_stroke(
                    origin,
                    sz * (0.14 + 0.66 * u),
                    Stroke::new(2.5 - u, p.green.gamma_multiply(0.78 * (1. - u))),
                );
            }
        }
    }
    let at = |x: f32, y: f32| origin + vec2(x, y) * (sz / 240.);
    for i in 0..18 {
        let v = i as f32 / 17.;
        let points = (0..92)
            .map(|j| {
                let u = j as f32 / 91.;
                let phase = u * 8. + v * 1.7 + t * 0.7;
                pos2(
                    r.left() + r.width() * u,
                    r.center().y
                        + (v - 0.5) * 117.
                        + (phase.sin() * 46. + (u * 14. + v + t).sin() * 10.) * u,
                )
            })
            .collect::<Vec<_>>();
        painter.add(egui::Shape::line(
            points,
            Stroke::new(0.85, p.accent.gamma_multiply(0.07 + v * 0.19)),
        ));
    }
    // A symmetrical controller silhouette built from cubic contours.
    let mut outline = Vec::new();
    for side in [1., -1.] {
        let mut half = vec![];
        for [a, b, c, d] in [
            [(0., -48.), (30., -48.), (61., -67.), (80., -43.)],
            [(80., -43.), (100., -17.), (122., 66.), (93., 68.)],
            [(93., 68.), (73., 70.), (57., 30.), (43., 27.)],
            [(43., 27.), (30., 24.), (10., 27.), (0., 27.)],
        ] {
            for i in 0..=20 {
                let u = i as f32 / 20.;
                let v = 1. - u;
                let cv = |a: f32, b: f32, c: f32, d: f32| {
                    a * v * v * v + 3. * b * v * v * u + 3. * c * v * u * u + d * u * u * u
                };
                half.push(at(side * cv(a.0, b.0, c.0, d.0), cv(a.1, b.1, c.1, d.1)));
            }
        }
        if side < 0. {
            half.reverse();
        }
        outline.extend(half);
    }
    // Render the concave shape as horizontal slices.
    for y in -55..69 {
        let y = at(0., y as f32).y;
        let mut cuts: Vec<_> = outline
            .windows(2)
            .filter_map(|s| {
                let (a, b) = (s[0], s[1]);
                ((a.y <= y) != (b.y <= y)).then(|| a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y))
            })
            .collect();
        cuts.sort_by(f32::total_cmp);
        for pair in cuts.as_chunks::<2>().0 {
            painter.hline(pair[0]..=pair[1], y, Stroke::new(sz / 240. + 1., p.control));
        }
    }
    painter.add(egui::Shape::closed_line(outline, Stroke::new(2., p.text)));
    for side in [-1., 1.] {
        let stick = at(side * 28., 6.);
        let angle = t * 6. + side;
        let tilt = if animate && active {
            Vec2::angled(angle) * sz * 0.017
        } else {
            Vec2::ZERO
        };
        painter.circle(
            stick,
            sz * 0.062,
            p.surface,
            Stroke::new(1.7, p.text_secondary),
        );
        painter.circle_filled(stick + tilt, sz * 0.039, p.text_secondary);
        painter.line_segment(
            [at(side * 6., -24.), at(side * 16., -24.)],
            Stroke::new(2.5, p.text_secondary),
        );
        painter.line_segment(
            [at(side * 41., -59.), at(side * 67., -60.)],
            Stroke::new(3., p.text_secondary),
        );
    }
    for (x, y) in [(0., 12.), (12., 0.), (0., -12.), (-12., 0.)] {
        painter.circle_filled(
            at(58. + x, -17. + y),
            sz * 0.019,
            if animate && active {
                p.accent
                    .gamma_multiply(0.5 + 0.5 * (y.atan2(x) - t * 9.).cos())
            } else if x == 12. {
                p.accent
            } else {
                p.text
            },
        );
        painter.line_segment(
            [at(-58., -17.), at(-58. + x, -17. + y)],
            Stroke::new(sz * 0.029, p.text),
        );
    }
    for i in -2..=2 {
        painter.circle_filled(at(i as f32 * 4., -7.), 1., p.text_secondary);
    }
}
fn chart(ui: &Ui, r: Rect, p: Palette, s: &Sample) {
    let high = s.rtt.iter().flatten().copied().max().unwrap_or(0) as f32;
    let low = s.rtt.iter().flatten().copied().min().unwrap_or(0) as f32;
    let mid = (low + high) * 0.5;
    let spread = (high - low).max(12.);
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1., p.border));
    let mut last = None;
    for (i, t) in s.rtt.iter().enumerate() {
        let x = r.left() + r.width() * i as f32 / (s.rtt.len() - 1).max(1) as f32;
        let dot = t.map(|n| {
            pos2(
                x,
                r.center().y - r.height() * 0.76 * (n as f32 - mid) / spread,
            )
        });
        if let (Some(a), Some(b)) = (last, dot) {
            ui.painter()
                .line_segment([a, b], Stroke::new(1.6, p.accent));
        }
        ui.painter().circle_filled(
            dot.unwrap_or(pos2(x, r.bottom())),
            2.3,
            if dot.is_some() { p.accent } else { p.red },
        );
        last = dot;
    }
}
fn put(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32) {
    let font = theme::sans(size, 650);
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), font, c);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = ui.painter().layout_job(job);
    ui.painter()
        .galley(r.left_center() - vec2(0., g.size().y / 2.), g, c);
}
#[cfg(windows)]
fn game_binding(ctx: &egui::Context, idx: usize) -> String {
    ctx.data_mut(|d| {
        d.get_persisted(egui::Id::unique(("gaming-bind", idx)))
            .unwrap_or_default()
    })
}

#[cfg(windows)]
fn running_games() -> Option<[bool; 3]> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    let names = ["cs2.exe", "dota2.exe", "VALORANT-Win64-Shipping.exe"];
    let mut running = [false; 3];
    // Read executable names only. Do not retain, log or open any process.
    unsafe {
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut row: PROCESSENTRY32W = std::mem::zeroed();
        row.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut valid = Process32FirstW(handle, &mut row) != 0;
        if !valid {
            CloseHandle(handle);
            return None;
        }
        while valid {
            let end = row
                .szExeFile
                .iter()
                .position(|&n| n == 0)
                .unwrap_or(row.szExeFile.len());
            for (i, &name) in names.iter().enumerate() {
                if end == name.len()
                    && row.szExeFile[..end]
                        .iter()
                        .zip(name.bytes())
                        .all(|(&c, b)| c < 128 && (c as u8).eq_ignore_ascii_case(&b))
                {
                    running[i] = true;
                }
            }
            valid = Process32NextW(handle, &mut row) != 0;
        }
        CloseHandle(handle);
    }
    Some(running)
}

#[cfg(windows)]
pub fn auto_route(
    app: &mut AppView,
    ctx: &egui::Context,
    now: std::time::Instant,
) -> Option<String> {
    let g = &mut app.gaming;
    if g.next_game_check.is_some_and(|t| t > now) {
        return None;
    }
    g.next_game_check = Some(now + Duration::from_secs(4));
    let bindings = [0, 1, 2].map(|i| game_binding(ctx, i));
    if bindings.iter().all(String::is_empty) {
        g.watching = [None; 3];
        return None;
    }
    let running = running_games()?;
    let mut candidate = None;
    for (i, id) in bindings.into_iter().enumerate() {
        let previous = g.watching[i].replace(running[i]);
        if previous == Some(false)
            && running[i]
            && !id.is_empty()
            && app.servers.iter().any(|s| s.id == id)
        {
            candidate.get_or_insert(id);
        }
    }
    candidate.filter(|_| {
        app.status.state == ConnState::Disconnected && app.busy.is_none() && g.cancel.is_none()
    })
}

fn rank(sample: &Sample, preset: usize) -> Option<u32> {
    sample.score()?;
    let (jitter, loss) = match preset {
        1 => (4, 8),
        2 => (2, 12),
        3 => (5, 10),
        _ => (2, 5),
    };
    Some(
        sample
            .median()?
            .saturating_add(sample.jitter()?.saturating_mul(jitter))
            .saturating_add(sample.loss() * loss),
    )
}
pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let p = app.theme.palette;
    let l = app.lang;
    let connected = app.status.state == ConnState::Connected;
    let free = app.busy.is_none() && app.status.state != ConnState::Connecting;
    let g = &mut app.gaming;
    let running = g.cancel.is_some();
    let fresh = g
        .checked_at
        .is_some_and(|t| t.elapsed() < Duration::from_secs(300));
    let quality = |id: &str| {
        g.samples
            .get(id)
            .and_then(Option::as_ref)
            .filter(|_| fresh || running)
    };
    let regions = app
        .servers
        .iter()
        .filter_map(|s| crate::flags::country_code(&s.name))
        .collect::<std::collections::BTreeSet<_>>();
    let preset = g.preset;
    if g.region.as_deref().is_some_and(|r| !regions.contains(r)) {
        g.region = None;
    }
    let tune = |s: &Sample| rank(s, preset);
    let query = g.query.to_lowercase();
    let mut rows: Vec<_> = app
        .servers
        .iter()
        .filter(|s| {
            g.region
                .as_deref()
                .is_none_or(|r| crate::flags::country_code(&s.name) == Some(r))
                && (s.name.to_lowercase().contains(&query)
                    || s.subscription.to_lowercase().contains(&query)
                    || s.protocol.to_lowercase().contains(&query))
        })
        .collect();
    rows.sort_by_key(|s| {
        (
            quality(&s.id).and_then(tune).unwrap_or(u32::MAX),
            s.ping_ms.unwrap_or(u64::MAX),
        )
    });
    let best = rows
        .iter()
        .copied()
        .find(|s| quality(&s.id).and_then(tune).is_some());
    let active = app.status.server_id.as_deref();
    let choice = if connected {
        app.servers.iter().find(|s| Some(s.id.as_str()) == active)
    } else if g.auto && fresh {
        best
    } else {
        rows.iter()
            .copied()
            .find(|s| Some(s.id.as_str()) == g.selected.as_deref().or(active))
            .or_else(|| rows.first().copied())
    };
    let live = Sample {
        rtt: g.live.iter().map(|(_, ms)| *ms).collect(),
    };
    let sample = if connected {
        (!live.rtt.is_empty()).then_some(&live)
    } else {
        choice.and_then(|s| quality(&s.id))
    };
    let tun = app.status.mode.uses_tun();
    let ms = l.tr("мс", "ms");
    let time = |v: Option<u32>| v.map_or("—".to_string(), |n| format!("{n} {ms}"));
    super::scroll_page(ui, "gaming", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let w = ui.available_width() - 8.;
        let small = w < 610.;
        let reserve = |ui: &mut Ui, h| ui.allocate_exact_size(vec2(w, h), Sense::hover()).0;
        let h = reserve(ui, if small { 228. } else { 250. });
        card(ui, h, p);
        let x = h.left() + 24.;
        let left = if small { w - 48. } else { w * 0.53 - 24. };
        if !small {
            wave(
                ui,
                Rect::from_min_max(
                    pos2(x + left + 10., h.top() + 6.),
                    h.right_bottom() - vec2(12., 6.),
                ),
                p,
                app.settings.prefs.nav_icon_motion,
                running || app.status.state == ConnState::Connecting,
                connected,
            );
        }
        let row = |y, ht| Rect::from_min_size(pos2(x, h.top() + y), vec2(left, ht));
        let meta = if connected {
            l.tr("ПОДКЛЮЧЕНО", "CONNECTED")
        } else if running {
            l.tr("ЗАМЕР UDP", "UDP TEST")
        } else {
            "GAMING   /   2.0"
        };
        put(
            ui,
            row(20., 18.),
            meta,
            11.,
            if connected { p.green } else { p.text_secondary },
        );
        let title = if connected {
            app.status.server_name.as_deref().unwrap_or("VPN")
        } else {
            choice.map_or(l.tr("Выбери сервер", "Choose a server"), |s| {
                s.name.as_str()
            })
        };
        let mut name_rect = row(45., 45.);
        if crate::flags::country_code(title).is_some() {
            let size = if small { 28. } else { 36. };
            crate::flags::paint(
                ui,
                Rect::from_center_size(
                    name_rect.left_center() + vec2(size / 2., 0.),
                    vec2(size, size * 0.75),
                ),
                title,
            );
            name_rect.min.x += size + 12.;
        }
        put(
            ui,
            name_rect,
            &crate::flags::title(title),
            if small { 24. } else { 31. },
            p.text,
        );
        let status = if running {
            format!("UDP   {} / {}", g.samples.len(), g.pending)
        } else if connected {
            if tun {
                l.tr(
                    "Ноутбук  ·  TUN  ·  системный маршрут",
                    "Device  ·  TUN  ·  system route",
                )
            } else {
                l.tr("Прокси  ·  UDP вне туннеля", "Proxy  ·  UDP outside tunnel")
            }
            .to_owned()
        } else if g.auto {
            l.tr(
                "Автовыбор по задержке, джиттеру и потерям",
                "Auto by delay, jitter and loss",
            )
            .to_owned()
        } else {
            l.tr("Сервер выбран вручную", "Manual selection").to_owned()
        };
        put(ui, row(96., 24.), &status, 14., p.text_secondary);
        if !connected || g.session_active {
            put(
                ui,
                row(123., 20.),
                l.tr("Сервисы РФ напрямую", "Russian services go direct"),
                13.,
                p.text_secondary,
            );
        }
        let bar = row(h.height() - 72., 48.);
        let first = Rect::from_min_size(bar.min, vec2(bar.width() * 0.54, bar.height()));
        let action = if app.status.state == ConnState::Connecting {
            l.tr("Запуск…", "Starting…")
        } else if connected {
            l.tr("Отключить", "Disconnect")
        } else if app.servers.is_empty() {
            l.tr("Добавить", "Add server")
        } else {
            l.tr("Подключить", "Connect")
        };
        if button(
            ui,
            first,
            action,
            p,
            true,
            free && !running
                && (connected || choice.is_some() && (!g.auto || fresh) || app.servers.is_empty()),
        ) {
            if connected {
                actions.push(Action::ToggleConnection)
            } else if let Some(server) = choice {
                actions.push(Action::ConnectGaming(server.id.clone()))
            } else {
                actions.push(Action::Navigate(Screen::Profiles))
            }
        }
        let second = Rect::from_min_max(first.right_top() + vec2(10., 0.), bar.max);
        let test_label = if running {
            l.tr("Отменить", "Cancel")
        } else {
            if connected {
                if g.monitor {
                    l.tr("Стоп", "Pause")
                } else {
                    l.tr("Эфир", "Live")
                }
            } else {
                l.tr("Тест UDP", "UDP test")
            }
        };
        if button(
            ui,
            second,
            test_label,
            p,
            false,
            running || free && (if connected { tun } else { !rows.is_empty() }),
        ) {
            if running {
                actions.push(Action::GamingCancel)
            } else if connected {
                g.monitor = !g.monitor;
            } else {
                let mut ids = Vec::new();
                if let Some(s) = choice {
                    ids.push(s.id.clone());
                }
                for s in &rows {
                    if ids.len() >= 12 {
                        break;
                    }
                    if !ids.contains(&s.id) {
                        ids.push(s.id.clone())
                    }
                }
                actions.push(Action::GamingTest(ids));
            }
        }
        ui.add_space(12.);
        let strip = reserve(ui, 94.);
        card(ui, strip, p);
        let cols = if small { 3 } else { 4 };
        let col = w / cols as f32;
        for i in 1..cols {
            ui.painter().vline(
                strip.left() + col * i as f32,
                strip.shrink(21.).y_range(),
                Stroke::new(1., p.border),
            );
        }
        let values = [
            (
                l.tr("Пинг UDP", "UDP ping"),
                if connected {
                    time(live.rtt.last().copied().flatten())
                } else {
                    time(sample.and_then(Sample::median))
                },
            ),
            (
                l.tr("Джиттер", "Jitter"),
                time(sample.and_then(Sample::jitter)),
            ),
            (
                l.tr("Потери", "Loss"),
                sample.map_or("—".into(), |s| format!("{}%", s.loss())),
            ),
        ];
        for (i, (key, value)) in values.iter().enumerate() {
            let a = strip.min + vec2(i as f32 * col + 16., 16.);
            put(
                ui,
                Rect::from_min_size(a, vec2(col - 20., 20.)),
                key,
                12.,
                p.text_secondary,
            );
            put(
                ui,
                Rect::from_min_size(a + vec2(0., 26.), vec2(col - 18., 34.)),
                value,
                if small { 20. } else { 25. },
                p.text,
            );
        }
        if !small {
            let graph = Rect::from_min_max(
                strip.min + vec2(col * 3. + 22., 20.),
                strip.max - vec2(24., 20.),
            );
            if let Some(s) = sample {
                chart(ui, graph, p, s);
            } else {
                ui.painter()
                    .hline(graph.x_range(), graph.center().y, Stroke::new(1., p.border));
            }
        }
        ui.add_space(10.);
        if !connected && fresh {
            if let (Some(base), Some(measured)) = (
                g.baseline.as_ref().and_then(Sample::median),
                sample.and_then(Sample::median),
            ) {
                let delta = measured as i64 - base as i64;
                let label = format!(
                    "{}  {base} {ms}     /     {}  {measured} {ms}     ·     {delta:+} {ms}",
                    l.tr("Без Nimbo", "Without Nimbo"),
                    l.tr("Через сервер", "Via server")
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .size(14.)
                            .strong()
                            .color(if delta < 0 { p.green } else { p.text }),
                    )
                    .wrap(),
                );
                ui.add_space(8.);
            }
        }
        let tip = if let Some(err) = g.error.as_deref() {
            err
        } else if connected {
            l.tr(
                if !tun {"В режиме прокси UDP может идти вне VPN. Для эфира выберите TUN."}
                else if g.live_error {"Проба не выполнена. Проверьте сеть и DNS."}
                else if g.monitor {"Эфир · за 60 с · Cloudflare STUN каждые 4 с по системному маршруту. Это не пинг до игры."}
                else {"Нажмите «Эфир» для замеров UDP по системному маршруту."},
                if !tun {"Use TUN for UDP monitoring."}else if g.monitor {"Live · last 60 s · system route to Cloudflare STUN every 4 s."}else{"Press Live to measure UDP on the system route."},
            )
        } else if g.checked_at.is_some() && !fresh {
            l.tr(
                "Замеры устарели. Повторите тест UDP.",
                "Measurements expired. Repeat the UDP test.",
            )
        } else if fresh && best.is_none() {
            l.tr(
                "Нет устойчивого ответа UDP. Выберите другой сервер или проверьте сеть.",
                "No reliable UDP response. Try a different server or network.",
            )
        } else {
            l.tr("До 12 серверов за тест · 10 проб до Cloudflare STUN. Задержка до игры может отличаться.","Up to 12 routes per run · 10 samples to Cloudflare STUN. Game latency can differ.")
        };
        ui.add(egui::Label::new(egui::RichText::new(tip).size(12.).color(p.text_secondary)).wrap());
        ui.add_space(16.);
        #[cfg(windows)]
        {
            let hud = reserve(ui, if small { 78. } else { 42. });
            let msg = l.tr(
                "FPS, пинг TCP, сеть, CPU, GPU и RAM  ·  Ctrl+Alt+F8",
                "FPS, TCP ping, network, CPU, GPU and RAM  ·  Ctrl+Alt+F8",
            );
            let action = Rect::from_min_size(
                if small {
                    hud.min + vec2(0., 32.)
                } else {
                    hud.right_top() - vec2(205., 0.)
                },
                vec2(if small { w } else { 205. }, 42.),
            );
            put(
                ui,
                Rect::from_min_size(
                    hud.min,
                    if small {
                        vec2(w, 24.)
                    } else {
                        vec2(w - 222., 42.)
                    },
                ),
                msg,
                12.,
                p.text_secondary,
            );
            if button(
                ui,
                action,
                l.tr("Игровой оверлей", "Game overlay"),
                p,
                false,
                true,
            ) && std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).arg("--gaming-hud").spawn())
                .is_err()
            {
                g.error = Some(
                    l.tr("Не удалось запустить оверлей", "Unable to start overlay")
                        .to_owned(),
                );
            }
            ui.add_space(16.);
        }
        let modes = [l.tr("Баланс", "Balanced"), "CS2", "Dota 2", "VALORANT"];
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(34.);
            egui::ComboBox::from_id_salt("game-presets")
                .selected_text(modes[g.preset])
                .width(130.)
                .show_ui(ui, |ui| {
                    for (idx, label) in modes.iter().enumerate() {
                        ui.selectable_value(&mut g.preset, idx, *label);
                    }
                });
            egui::ComboBox::from_id_salt("game-region")
                .selected_text(
                    g.region
                        .as_deref()
                        .unwrap_or(l.tr("Все страны", "All regions")),
                )
                .width(138.)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut g.region, None, l.tr("Все страны", "All regions"));
                    for code in regions {
                        ui.selectable_value(&mut g.region, Some(code.to_owned()), code);
                    }
                });
            let desc = match g.preset {
                2 => l.tr("Приоритет потерь", "Loss first"),
                1 | 3 => l.tr("Приоритет стабильности", "Stability first"),
                _ => l.tr("Пинг, джиттер и потери", "Ping, jitter and loss"),
            };
            ui.label(egui::RichText::new(desc).size(12.).color(p.text_secondary));
        });
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(12.);
        #[cfg(windows)]
        if g.preset > 0 {
            let index = g.preset - 1;
            let saved = game_binding(ui.ctx(), index);
            let name = app
                .servers
                .iter()
                .find(|s| s.id == saved)
                .map(|s| s.name.as_str());
            let mut enabled = !saved.is_empty();
            let caption = if enabled {
                format!(
                    "{} · {}",
                    l.tr("При запуске", "On launch"),
                    name.unwrap_or(l.tr("Сервер удалён", "Missing server"))
                )
            } else {
                format!(
                    "{} {}",
                    l.tr("Включать VPN при запуске", "Start VPN with"),
                    modes[g.preset]
                )
            };
            if ui
                .add_enabled(
                    enabled || choice.is_some(),
                    egui::Checkbox::new(&mut enabled, caption),
                )
                .changed()
            {
                let id = choice
                    .filter(|_| enabled)
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                ui.ctx()
                    .data_mut(|d| d.insert_persisted(egui::Id::unique(("gaming-bind", index)), id));
                g.watching[index] = None;
                g.next_game_check = None;
            }
            ui.add_space(5.);
            ui.small(l.tr("Пока Nimbo запущен. Подключает выбранный сервер, если VPN выключен. После игры VPN остаётся включён.","While Nimbo is running. Connects only when VPN is off. VPN remains on after the game."));
            ui.add_space(14.);
        }
        let head = reserve(ui, 40.);
        let bw = if small { 90. } else { 142. };
        let search = Rect::from_min_max(head.min, head.max - vec2(bw * 2. + 22., 0.));
        ui.put(
            search,
            egui::TextEdit::singleline(&mut g.query)
                .margin(egui::Margin::symmetric(12, 9))
                .hint_text(l.tr("Поиск сервера", "Find server")),
        );
        let manual = Rect::from_min_size(head.right_top() - vec2(bw, 0.), vec2(bw, 40.));
        if button(
            ui,
            manual.translate(vec2(-bw - 6., 0.)),
            l.tr("Авто", "Auto"),
            p,
            g.auto,
            !running,
        ) {
            g.auto = true;
            if !fresh && free && !connected && !rows.is_empty() {
                actions.push(Action::GamingTest(
                    rows.iter().take(12).map(|s| s.id.clone()).collect(),
                ))
            }
        }
        if button(ui, manual, l.tr("Вручную", "Manual"), p, !g.auto, !running) {
            g.auto = false;
        }
        ui.add_space(14.);
        for s in rows.iter().take(300) {
            ui.add_space(8.);
            let r = reserve(ui, 65.);
            let hit = ui
                .interact(r, ui.scope_id().with(("game-node", &s.id)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            hit.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::Button,
                    true,
                    choice == Some(*s),
                    s.name.clone(),
                )
            });
            if hit.clicked() {
                g.selected = Some(s.id.clone());
                g.auto = false;
            }
            if !ui.is_rect_visible(r) {
                continue;
            }
            let sel = choice == Some(*s);
            if sel || hit.hovered() {
                ui.painter()
                    .rect_filled(r, 13, if sel { p.control } else { p.surface });
            }
            if sel {
                ui.painter().rect_filled(
                    Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 26.)),
                    2,
                    p.accent,
                );
            }
            let m = quality(&s.id);
            let delay = if let Some(v) = m {
                time(v.median())
            } else if g.samples.contains_key(&s.id) {
                l.tr("Нет UDP", "No UDP").to_owned()
            } else {
                s.ping_ms
                    .map_or("—".into(), |ms_value| format!("≈{ms_value} {ms}"))
            };
            let flag = Rect::from_center_size(r.left_center() + vec2(31., 0.), vec2(28., 21.));
            super::profiles::paint_flag(ui, flag, &s.name, 3, p.text_secondary);
            let tw = if small { w - 172. } else { w - 330. };
            put(
                ui,
                Rect::from_min_size(r.min + vec2(58., 8.), vec2(tw, 24.)),
                &crate::flags::title(&s.name),
                15.,
                p.text,
            );
            put(
                ui,
                Rect::from_min_size(r.min + vec2(58., 33.), vec2(tw, 20.)),
                &format!("{}  ·  {}", s.subscription, s.protocol),
                12.,
                p.text_secondary,
            );
            if let Some(m) = m.filter(|_| !small) {
                chart(
                    ui,
                    Rect::from_center_size(r.right_center() - vec2(174., 0.), vec2(100., 26.)),
                    p,
                    m,
                );
            }
            ui.painter().text(
                r.right_center() - vec2(18., 0.),
                Align2::RIGHT_CENTER,
                delay,
                theme::sans(14., 650),
                if m.is_some_and(|s| s.score().is_none()) {
                    p.amber
                } else {
                    p.text
                },
            );
        }
    });
}
