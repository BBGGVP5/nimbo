//! Plugin management and service diagnostics shared by Modules and Zapret.
use crate::model::{Action, AppView, ConnState, PrefField, PrefsPatch, Screen};
use crate::widgets;
use egui::{self, RichText, Ui};
use nimbo_desktop_core::service_checks::Registry;

fn heading(ui: &mut Ui, app: &AppView, title: &str) {
    ui.label(RichText::new(title).strong().color(app.theme.palette.text));
}

fn save(actions: &mut Vec<Action>, registry: Registry) {
    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
        PrefField::CheckPlugins(registry),
    )));
}

fn picker(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let registry = &app.settings.prefs.service_checks;
    let current = registry.active();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
        ui.spacing_mut().interact_size.y = 34.;
        ui.visuals_mut().selection.bg_fill = app.theme.palette.accent.gamma_multiply(0.16);
        egui::ComboBox::from_id_salt("service-plugin")
            .width(166.)
            .selected_text(&current.name)
            .show_ui(ui, |ui| {
                for plugin in registry.all() {
                    if ui
                        .selectable_label(current.name == plugin.name, &plugin.name)
                        .clicked()
                    {
                        let mut next = registry.clone();
                        next.selected = plugin.name;
                        save(actions, next);
                    }
                }
            });
        let mut services = current
            .services
            .iter()
            .map(|s| s.label())
            .collect::<Vec<_>>();
        if app.settings.prefs.zapret2_telegram {
            services.push("Telegram");
        }
        widgets::muted(
            ui,
            &app.theme,
            &format!(
                "{}  ·  {} × {:.1} {}",
                services.join(", "),
                current.rounds,
                current.timeout_ms as f32 / 1000.,
                lang.tr("с", "s")
            ),
        );
    });
}

fn plugin_manager(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, ready: bool) {
    use egui::Id;
    let l = app.lang;
    let r = &app.settings.prefs.service_checks;
    for p in r.all() {
        let custom = r.plugins.iter().any(|entry| entry.name == p.name);
        ui.horizontal_wrapped(|ui| {
            heading(ui, app, &p.name);
            if ui
                .small_button(l.tr("Скопировать JSON", "Copy JSON"))
                .clicked()
            {
                if let Ok(json) = serde_json::to_string_pretty(&p) {
                    ui.ctx().copy_text(json);
                }
            }
            if custom
                && ui
                    .add_enabled(ready, egui::Button::new(l.tr("Удалить", "Remove")))
                    .clicked()
            {
                let mut next = r.clone();
                next.plugins.retain(|entry| entry.name != p.name);
                if next.selected == p.name {
                    next.selected.clear();
                }
                save(actions, next);
            }
        });
    }
    ui.separator();
    heading(ui, app, l.tr("Установить из JSON", "Install from JSON"));
    widgets::muted(ui,&app.theme,l.tr("Доступны youtube и discord. Telegram проверяется отдельно при включённом прокси. Скрипты и произвольные адреса не принимаются.","Choose youtube or discord. Telegram is checked when its proxy is enabled. Scripts and custom URLs are rejected."));
    let key = Id::unique("service-plugin-draft");
    let mut draft = ui
        .ctx()
        .data(|d| d.get_temp::<String>(key))
        .unwrap_or_default();
    if ui.button(l.tr("Вставить пример", "Use example")).clicked() {
        draft =
            r#"{"version":1,"name":"Voice","services":["discord"],"rounds":3,"timeout_ms":2000}"#
                .to_owned();
    }
    ui.add(
        egui::TextEdit::multiline(&mut draft)
            .desired_width(f32::INFINITY)
            .desired_rows(3)
            .char_limit(4096),
    );
    let mut next = r.clone();
    let validation = next.install(&draft);
    if let Err(reason) = validation {
        if !draft.trim().is_empty() {
            ui.colored_label(app.theme.palette.amber, reason);
        }
    } else if let Some(plugin) = next.plugins.last() {
        if ui
            .add_enabled(
                ready,
                egui::Button::new(format!(
                    "{} · {}",
                    l.tr("Установить", "Install"),
                    plugin.name
                )),
            )
            .clicked()
        {
            save(actions, next);
            draft.clear();
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, draft));
}

fn rule_manager(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, ready: bool) {
    use egui::Id;
    let l = app.lang;
    let key = Id::unique("rule-pack");
    let mut text = ui
        .ctx()
        .data(|d| d.get_temp::<String>(key))
        .unwrap_or_default();
    widgets::muted(ui,&app.theme,l.tr("Вставьте текст модуля. После установки он выключен. Проверьте правила, прежде чем включать его.","Paste the module text. It will be installed disabled. Review the rules before enabling it."));
    ui.add(
        egui::TextEdit::multiline(&mut text)
            .hint_text("#!name=Example\n[Rule]\nDOMAIN,example.org,PROXY")
            .desired_rows(4)
            .desired_width(f32::INFINITY)
            .char_limit(65536),
    );
    if !text.trim().is_empty() {
        match nimbo_desktop_core::commands::inspect_rule_pack(&text) {
            Ok((name, count)) => {
                let caption = format!(
                    "{} · {} · {} {}",
                    l.tr("Установить", "Install"),
                    name,
                    count,
                    l.tr("правил", "rules")
                );
                if ui.add_enabled(ready, egui::Button::new(caption)).clicked() {
                    actions.push(Action::InstallRulePack(text.clone()));
                }
            }
            Err(e) => {
                ui.colored_label(app.theme.palette.amber, e);
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, text));
    for module in &app.modules {
        if ui
            .button(format!("{} · {}", l.tr("Скопировать", "Copy"), module.name))
            .clicked()
        {
            let prefix = if module
                .text
                .lines()
                .any(|line| line.trim_start().to_lowercase().starts_with("#!name="))
            {
                String::new()
            } else {
                format!("#!name={}\n", module.name)
            };
            ui.ctx().copy_text(prefix + &module.text);
        }
    }
}

pub fn plugins(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let l = app.lang;
    let ready = !app.checking_services && !app.bypass.busy && app.busy.is_none();
    widgets::card(ui, &app.theme, |ui| {
        ui.spacing_mut().item_spacing.y = 9.;
        heading(ui, app, l.tr("Плагины и проверки", "Plugins and checks"));
        widgets::muted(
            ui,
            &app.theme,
            l.tr(
                "Выберите проверки для Zapret. Плагин задаёт сервисы, число запросов и тайм-аут.",
                "Choose the services, sample count and timeout used by Zapret.",
            ),
        );
        ui.add_enabled_ui(ready, |ui| picker(ui, app, actions));
        ui.collapsing(
            l.tr("Управление плагинами", "Manage plugins"),
            |ui| {
                plugin_manager(ui, app, actions, ready);
            },
        );
        ui.collapsing(
            l.tr(
                "Установка и обмен правилами",
                "Import and share routing modules",
            ),
            |ui| {
                rule_manager(ui, app, actions, ready);
            },
        );
        if ui
            .link(l.tr("Открыть проверки Zapret", "Open Zapret checks"))
            .clicked()
        {
            actions.push(Action::Navigate(Screen::Zapret));
        }
    });
}

pub fn diagnostics(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let l = app.lang;
    let p = app.theme.palette;
    let ready = !app.bypass.busy && !app.checking_services && app.busy.is_none();
    let direct = app.status.state == ConnState::Disconnected;
    widgets::card(ui, &app.theme, |ui| {
        ui.spacing_mut().item_spacing.y = 10.;
        ui.horizontal_wrapped(|ui| {
            heading(ui, app, l.tr("Проверка сервисов", "Service checks"));
            ui.add_space(10.);
            if ui.link(l.tr("Плагины", "Plugins")).clicked() {
                actions.push(Action::Navigate(Screen::Modules));
            }
        });
        ui.add_enabled_ui(ready, |ui| picker(ui, app, actions));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 9.;
            ui.add_enabled_ui(ready && direct, |ui| {
                let title = if app.checking_services {
                    l.tr("Проверяем…", "Checking…")
                } else {
                    l.tr("Проверить сейчас", "Test now")
                };
                if widgets::secondary_button(ui, &app.theme, title).clicked() {
                    actions.push(Action::CheckServices);
                }
                if app.bypass.active
                    && app.bypass.strategy_id == "zapret2_auto"
                    && widgets::secondary_button(
                        ui,
                        &app.theme,
                        l.tr("Подобрать заново", "Retest strategies"),
                    )
                    .clicked()
                {
                    actions.push(Action::SelectBypassStrategy("zapret2_auto".into()));
                }
            });
        });
        let hint = if !direct {
            l.tr(
                "Перед проверкой отключите VPN.",
                "Disconnect VPN before testing.",
            )
        } else if app.bypass.active && app.bypass.strategy_id == "zapret2_auto" {
            l.tr(
                "Проверка сохраняет маршрут. Повторный подбор перезапустит Zapret.",
                "Testing keeps the current route. Retesting restarts Zapret.",
            )
        } else {
            l.tr(
                "Проверка текущей сети без переключения стратегии.",
                "Tests the current network without switching strategies.",
            )
        };
        widgets::muted(ui, &app.theme, hint);
        if let Some(report) = &app.checks {
            ui.separator();
            heading(
                ui,
                app,
                &format!(
                    "{} · {}",
                    l.tr("Последняя проверка", "Last check"),
                    report.plugin
                ),
            );
            for row in &report.rows {
                let name = match row.strategy {
                    "active" => l.tr("Текущий режим", "Current route"),
                    "baseline" => l.tr("Без Zapret", "Without Zapret"),
                    "xray" => "Xray",
                    n if n.starts_with("multisplit") => "Split",
                    _ => "Disorder",
                };
                ui.horizontal_wrapped(|ui| {
                    let selected = report.selected == Some(row.strategy);
                    ui.label(
                        RichText::new(if selected {
                            format!("{} · {}", name, l.tr("выбран", "selected"))
                        } else {
                            name.to_string()
                        })
                        .strong()
                        .color(if selected { p.green } else { p.text }),
                    );
                    if report.failed_restarts.contains(&row.strategy) {
                        ui.colored_label(
                            p.red,
                            l.tr("Сбой при повторном запуске", "Failed on restart"),
                        );
                    } else if !row.available {
                        ui.colored_label(p.red, l.tr("Ошибка запуска", "Startup failed"));
                    }
                    for check in &row.checks {
                        let value = check
                            .median()
                            .map(|v| format!("{} {}", v, l.tr("мс", "ms")))
                            .unwrap_or_else(|| l.tr("нет ответа", "no reply").into());
                        let label = format!(
                            "{}  {}/{} · {}",
                            check.service.label(),
                            check.successes(),
                            check.samples.len(),
                            value
                        );
                        ui.add_space(10.);
                        ui.colored_label(
                            if check.successes() * 2 <= check.samples.len() {
                                p.red
                            } else if check.successes() == check.samples.len() {
                                p.green
                            } else {
                                p.amber
                            },
                            label,
                        );
                    }
                });
            }
        }
    });
}
