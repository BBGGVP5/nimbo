//! Dedicated bypass controls shared with the home quick switch.
use crate::model::{Action, AppView, Busy, ConnState, PrefField, PrefsPatch, Screen};
use crate::{theme, widgets};
use eframe::egui::{self, pos2, vec2, Rect, RichText, Stroke, Ui};
use nimbo_desktop_core::dpi_bypass::{
    self, strategy_by_id, BypassEngine, BypassStrategy, STRATEGIES, TELEGRAM_PROXY_PORT,
    ZAPRET2_SUPPORTED,
};
use BypassEngine::{XrayFragment, Zapret, Zapret2};

fn engine_name(engine: BypassEngine) -> &'static str {
    match engine {
        Zapret2 => "Zapret 2",
        Zapret => "Zapret 1",
        XrayFragment => "Xray",
    }
}
fn installed(app: &AppView, engine: BypassEngine) -> bool {
    match engine {
        Zapret2 => app.bypass.zapret2_installed,
        Zapret => app.bypass.zapret_installed,
        XrayFragment => true,
    }
}
fn strategy_title(app: &AppView, s: &BypassStrategy) -> &'static str {
    let full = app.lang.tr(s.label_ru, s.label_en);
    full.split_once(" · ").map_or(full, |(_, name)| name)
}
fn preferred(app: &AppView, engine: BypassEngine) -> &'static BypassStrategy {
    app.settings
        .prefs
        .recent_bypass_strategies
        .iter()
        .map(|id| strategy_by_id(id))
        .find(|s| s.engine == engine)
        .or_else(|| STRATEGIES.iter().find(|s| s.engine == engine))
        .unwrap_or(&STRATEGIES[0])
}

pub fn show(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let state = &app.bypass;
    let ready = !state.busy && !app.checking_services && app.busy != Some(Busy::Preferences);
    let selected = strategy_by_id(&state.strategy_id);
    let engine = selected.engine;
    let p = app.theme.palette;
    super::scroll_page(ui, "zapret", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(Screen::Zapret.label(lang))
                    .font(theme::display(28., 650))
                    .color(p.text),
            );
            ui.add_space(4.);
            widgets::muted(
                ui,
                &app.theme,
                if state.telegram_running {
                    "Discord  ·  YouTube  ·  Telegram"
                } else {
                    "Discord  ·  YouTube"
                },
            );
        });
        ui.add_space(6.);
        widgets::card(ui, &app.theme, |ui| {
            let width = ui.available_width();
            let art_width = if width >= 500. { width * 0.49 } else { width };
            let art_top = ui.next_widget_position();
            let art = Rect::from_min_size(
                art_top + vec2(width - art_width, 0.),
                vec2(art_width, if width >= 500. { 128. } else { 88. }),
            );
            signal(ui, art, app, engine);
            if width < 500. {
                ui.add_space(art.height() + 6.);
            }
            ui.vertical(|ui| {
                if width >= 500. {
                    ui.set_width(width - art_width);
                }
                let status = if state.busy {
                    lang.tr("Подождите…", "Working…")
                } else if state.active {
                    lang.tr("Обход включён", "Bypass is on")
                } else {
                    lang.tr("Обход выключен", "Bypass is off")
                };
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12., 24.), egui::Sense::hover());
                    let color = if state.busy {
                        p.amber
                    } else if state.active {
                        p.green
                    } else {
                        p.text_secondary
                    };
                    ui.painter()
                        .circle_filled(r.center(), 8., color.gamma_multiply(0.15));
                    ui.painter().circle_filled(r.center(), 4.5, color);
                    ui.label(
                        RichText::new(status)
                            .font(theme::sans(if width < 590. { 20. } else { 24. }, 700))
                            .color(p.text),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}",
                            engine_name(engine),
                            strategy_title(app, selected)
                        ))
                        .font(theme::sans(14., 600))
                        .color(p.text_secondary),
                    );
                    if let Some(strategy) = state
                        .zapret2_strategy
                        .filter(|_| state.active && selected.id == "zapret2_auto")
                    {
                        widgets::pill(
                            ui,
                            &app.theme,
                            if strategy.starts_with("multisplit") {
                                "Split"
                            } else {
                                "Disorder"
                            },
                            p.green,
                        );
                    }
                });
                ui.add_space(6.);
                let (label, action) = if state.active {
                    (
                        lang.tr("Выключить обход", "Disable bypass"),
                        Action::ToggleYtDiscordBypass,
                    )
                } else if engine == Zapret2 && !installed(app, engine) {
                    (
                        lang.tr("Установить Zapret 2", "Install Zapret 2"),
                        Action::DownloadZapret2,
                    )
                } else if engine == Zapret && !installed(app, engine) {
                    (
                        lang.tr("Установить Zapret 1", "Install Zapret 1"),
                        Action::DownloadZapret,
                    )
                } else {
                    (
                        lang.tr("Включить обход", "Enable bypass"),
                        Action::ToggleYtDiscordBypass,
                    )
                };
                let blocked = engine == Zapret2
                    && !state.active
                    && installed(app, engine)
                    && app.status.state == ConnState::Connected;
                if widgets::primary_button(ui, &app.theme, label, ready && !blocked).clicked() {
                    actions.push(action);
                }
                if blocked {
                    widgets::muted(
                        ui,
                        &app.theme,
                        lang.tr("Сначала отключите VPN", "Disconnect the VPN first"),
                    );
                }
            });
            ui.expand_to_include_rect(art);
        });
        if cfg!(windows) {
            ui.add_space(4.);
            engines(ui, app, actions, engine, ready);
        }
        ui.add_space(4.);
        widgets::card(ui, &app.theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::heading(ui, &app.theme, lang.tr("Стратегия", "Strategy"));
                if engine == Zapret2 && !state.active {
                    widgets::muted(
                        ui,
                        &app.theme,
                        lang.tr(
                            "Запуск от имени администратора, с отключённым VPN",
                            "Requires administrator rights and a disconnected VPN",
                        ),
                    );
                }
            });
            strategies(ui, app, actions, engine, ready);
            let detail=match selected.id {
                "zapret2_auto" if state.active && state.zapret2_strategy.is_some()=>lang.tr("Отчёт о выборе стратегии доступен ниже.","See the report below for results."),
                "zapret2_auto"=>lang.tr("Nimbo сравнит Split и Disorder. Сначала учитываются сбои, затем задержка.","Compares Split and Disorder by failures, then latency."),
                "zapret2_split"|"zapret2_disorder"=>lang.tr("Выбранный вариант запускается сразу, без автоматической проверки.","The selected strategy starts directly, without an automatic check."),
                _ if engine==XrayFragment=>lang.tr("Встроенный режим работает без установки Zapret.","Built-in mode runs without installing Zapret."),
                _=>lang.tr("Начните с General. Если сервис недоступен, выберите другой вариант.","Start with General. If a service is unavailable, try another option."),
            };
            widgets::muted(ui, &app.theme, detail);
        });
        ui.add_space(12.);
        super::checks::diagnostics(ui,app,actions);
        if ZAPRET2_SUPPORTED {
            ui.add_space(12.);
            telegram(ui, app, actions, engine, ready);
        }
        ui.add_space(18.);
    });
}

fn engines(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    current: BypassEngine,
    ready: bool,
) {
    let lang = app.lang;
    let p = app.theme.palette;
    let compact = ui.available_width() < 500.;
    let options = if ZAPRET2_SUPPORTED {
        &[Zapret2, Zapret, XrayFragment][..]
    } else {
        &[Zapret, XrayFragment][..]
    };
    let gap = 8.;
    let width = (ui.available_width() - gap * (options.len() - 1) as f32) / options.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for &engine in options {
            let active = current == engine;
            let name = engine_name(engine);
            let available = installed(app, engine);
            let desc = if engine == XrayFragment {
                lang.tr("Встроенный", "Built in")
            } else if !available {
                lang.tr("Нужна установка", "Install required")
            } else {
                lang.tr("Установлен", "Installed")
            };
            let blocked = app.bypass.active
                && !active
                && (!available || (engine == Zapret2 && app.status.state == ConnState::Connected));
            let (r, res) = ui.allocate_exact_size(
                vec2(width, if compact { 44. } else { 66. }),
                egui::Sense::click(),
            );
            res.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, ready && !blocked, active, name)
            });
            let paint = ui.painter();
            paint.rect(
                r,
                14.,
                if active {
                    p.control
                } else if res.hovered() {
                    p.surface_strong
                } else {
                    p.surface
                },
                Stroke::new(
                    if active { 1.5 } else { 1. },
                    if active { p.accent } else { p.border },
                ),
                egui::StrokeKind::Inside,
            );
            let title = if compact {
                r.center()
            } else {
                r.left_center() + vec2(16., -10.)
            };
            paint.text(
                title,
                if compact {
                    egui::Align2::CENTER_CENTER
                } else {
                    egui::Align2::LEFT_CENTER
                },
                name,
                theme::sans(if compact { 13. } else { 16. }, 700),
                if active { p.accent } else { p.text },
            );
            if !compact {
                paint.text(
                    r.left_center() + vec2(16., 11.),
                    egui::Align2::LEFT_CENTER,
                    desc,
                    theme::sans(12., 500),
                    p.text_secondary,
                );
                let c = r.right_center() - vec2(22., 0.);
                paint.circle_stroke(
                    c,
                    8.,
                    Stroke::new(1.5, if active { p.accent } else { p.text_secondary }),
                );
                if active {
                    paint.circle_filled(c, 4.5, p.accent);
                }
            }
            if res.clicked() && ready && !active && !blocked {
                actions.push(Action::SelectBypassStrategy(
                    preferred(app, engine).id.to_owned(),
                ));
            }
            res.on_hover_cursor(if blocked {
                egui::CursorIcon::NotAllowed
            } else {
                egui::CursorIcon::PointingHand
            })
            .on_hover_text(if blocked {
                lang.tr("Сначала выключите обход", "Disable bypass first")
            } else {
                desc
            });
        }
    });
}
fn strategies(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    engine: BypassEngine,
    ready: bool,
) {
    let p = app.theme.palette;
    let lang = app.lang;
    let mut filter = String::new();
    if engine == Zapret {
        let id = ui.make_persistent_id("zapret-v1-search");
        filter = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(lang.tr("Поиск по названию", "Search strategies"))
                    .desired_width((ui.available_width() - 100.).clamp(100., 300.)),
            );
            if !filter.is_empty() && ui.button(lang.tr("Сбросить", "Clear")).clicked() {
                filter.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(id, filter.clone()));
    }
    let query = filter.trim().to_lowercase();
    let mut shown = 0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        for s in STRATEGIES.iter().filter(|s| s.engine == engine) {
            let name = strategy_title(app, s);
            if !name.to_lowercase().contains(&query) {
                continue;
            }
            shown += 1;
            let selected = strategy_by_id(&app.bypass.strategy_id).id == s.id;
            let label = RichText::new(name)
                .font(theme::sans(13., 600))
                .color(if selected { p.on_accent() } else { p.text });
            let button = egui::Button::selectable(selected, label)
                .corner_radius(10)
                .min_size(vec2(0., 35.))
                .fill(if selected { p.accent } else { p.control });
            if ui
                .add_enabled(ready, button)
                .on_hover_text(app.lang.tr(s.label_ru, s.label_en))
                .clicked()
                && !selected
            {
                actions.push(Action::SelectBypassStrategy(s.id.to_owned()));
            }
        }
        if shown == 0 {
            widgets::muted(ui, &app.theme, lang.tr("Нет совпадений", "No matches"));
        }
    });
}

fn telegram(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    engine: BypassEngine,
    ready: bool,
) {
    let lang = app.lang;
    let state = &app.bypass;
    let theme = &app.theme;
    let p = theme.palette;
    widgets::card(ui, theme, |ui| {
        let mut enabled = engine == Zapret2 && app.settings.prefs.zapret2_telegram;
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(32., 32.), egui::Sense::hover());
            let c = r.center();
            let ink = if state.telegram_running {
                p.green
            } else {
                p.accent
            };
            let paint = ui.painter();
            paint.circle_filled(c, 16., ink.gamma_multiply(0.13));
            let tip = c + vec2(8., -7.);
            paint.add(egui::Shape::convex_polygon(
                vec![tip, c + vec2(5., 7.), c + vec2(-2., 2.)],
                ink,
                Stroke::NONE,
            ));
            paint.add(egui::Shape::convex_polygon(
                vec![tip, c + vec2(-4., 0.), c + vec2(-9., -2.)],
                ink,
                Stroke::NONE,
            ));
            if ui
                .add_enabled(
                    ready && !state.active,
                    egui::Checkbox::new(
                        &mut enabled,
                        lang.tr("Прокси Telegram · Zapret 2", "Telegram proxy · Zapret 2"),
                    ),
                )
                .on_disabled_hover_text(lang.tr("Сначала выключите обход", "Disable bypass first"))
                .changed()
            {
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::ZapretTelegram(enabled),
                )));
            }
            if state.telegram_running {
                widgets::pill(
                    ui,
                    theme,
                    &format!("SOCKS5 · 127.0.0.1:{TELEGRAM_PROXY_PORT}"),
                    p.green,
                );
            }
        });
        if state.telegram_running {
            ui.horizontal_wrapped(|ui| {
                if widgets::secondary_button(
                    ui,
                    theme,
                    lang.tr("Открыть Telegram", "Open Telegram"),
                )
                .clicked()
                    && ready
                {
                    actions.push(Action::OpenTelegramProxy);
                }
                if widgets::secondary_button(ui, theme, lang.tr("Копировать ссылку", "Copy link"))
                    .clicked()
                    && ready
                {
                    actions.push(Action::Copy(dpi_bypass::telegram_proxy_link()));
                }
                if widgets::secondary_button(ui, theme, lang.tr("Копировать адрес", "Copy address"))
                    .clicked()
                    && ready
                {
                    actions.push(Action::Copy(format!("127.0.0.1:{TELEGRAM_PROXY_PORT}")));
                }
            });
            widgets::muted(
                ui,
                theme,
                lang.tr(
                    "Подтвердите прокси в Telegram. Перед остановкой отключите его и в Telegram.",
                    "Confirm the proxy in Telegram. Turn it off there before stopping bypass.",
                ),
            );
        } else {
            widgets::muted(
                ui,
                theme,
                if engine != Zapret2 {
                    lang.tr(
                        "Для локального SOCKS5 нужен Zapret 2. Включение прокси сменит движок.",
                        "Local SOCKS5 requires Zapret 2. Enabling the proxy switches engines.",
                    )
                } else if enabled && state.strategy_id == "zapret2_auto" {
                    lang.tr("При запуске Nimbo проверит Telegram Web через SOCKS5. Затем здесь появится ссылка.","Nimbo checks Telegram Web via SOCKS5 at startup, then shows the link here.")
                } else {
                    lang.tr("Локальный SOCKS5 для Telegram. Ссылка появится после запуска обхода с прокси.","Local SOCKS5 for Telegram. Start bypass with the proxy enabled to get the link.")
                },
            );
        }
    });
}

// A decorative signal, never a measurement. Each engine has a different waveform.
fn signal(ui: &Ui, r: Rect, app: &AppView, engine: BypassEngine) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let p = app.theme.palette;
    let state = &app.bypass;
    let moving = !cfg!(test)
        && app.settings.prefs.nav_icon_motion
        && (state.active || state.busy)
        && ui.ctx().input(|i| i.focused);
    let time = if moving {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
        ui.input(|i| i.time as f32) * if state.busy { 2. } else { 0.6 }
    } else {
        0.
    };
    let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let c = r.center();
    let unit = (r.height() / 128.).min(1.);
    let accent = if state.busy { p.amber } else { p.accent };
    let glow = if state.active { p.green } else { p.accent_ice };
    let radius = 30. * unit;
    for i in (1..=12).rev() {
        painter.circle_filled(
            c,
            radius * (1. + i as f32 * 0.095),
            accent.gamma_multiply(0.018),
        );
    }
    let freq = match engine {
        Zapret2 => 10.,
        Zapret => 15.,
        XrayFragment => 6.,
    };
    for line in 0..21 {
        let u = line as f32 / 20.;
        let mut pts = Vec::with_capacity(65);
        for col in 0..=64 {
            let t = col as f32 / 64.;
            let x = (t - 0.5) * 2.;
            let spread = (x.abs() * 4.).min(1.) * (1. - x.abs().powi(3));
            let y = ((x * freq + u * 3.2 - time).sin() * 23.
                + (x * 5. + time * 0.7).sin() * 15.
                + (u - 0.5) * 32.)
                * spread;
            let pos = pos2(c.x + x * r.width() * 0.5, c.y + y * unit);
            pts.push(pos);
            if (col + line) % 8 == 0 && line % 3 == 0 {
                painter.circle_filled(pos, 1.4, glow.gamma_multiply(0.75));
            }
        }
        let color = if line < 10 { glow } else { accent };
        painter.add(egui::Shape::line(
            pts,
            Stroke::new(
                if line % 5 == 0 { 1.5 } else { 0.8 },
                color.gamma_multiply(if line % 5 == 0 { 0.72 } else { 0.33 }),
            ),
        ));
    }
    for i in 0..60 {
        let angle = i as f32 * std::f32::consts::TAU / 60. + time * 0.25;
        let dir = egui::Vec2::angled(angle);
        let strong = i % 5 == 0;
        painter.line_segment(
            [
                c + dir * (radius + 9. * unit),
                c + dir * (radius + if strong { 15. } else { 12. } * unit),
            ],
            Stroke::new(1.3, accent.gamma_multiply(if strong { 0.78 } else { 0.32 })),
        );
    }
    painter.circle(
        c,
        radius + 4. * unit,
        p.background,
        Stroke::new(1., accent.gamma_multiply(0.55)),
    );
    painter.circle_filled(c, radius, accent);
    crate::icons::paint(
        ui,
        "settings-zap",
        Rect::from_center_size(c, vec2(34., 34.) * unit),
        p.on_accent(),
    );
}
