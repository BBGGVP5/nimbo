//! Dedicated bypass controls shared with the home quick switch.
use eframe::egui::{self, RichText, Ui};
use nimbo_desktop_core::dpi_bypass::{
    self, strategy_by_id, BypassEngine, STRATEGIES, TELEGRAM_PROXY_PORT, ZAPRET2_SUPPORTED,
};

use crate::model::{Action, AppView, Busy, PrefField, PrefsPatch, Screen};
use crate::widgets;

pub fn show(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let theme = &app.theme;
    let p = theme.palette;
    let state = &app.bypass;
    let ready = !state.busy && app.busy != Some(Busy::Preferences);
    let selected = strategy_by_id(&state.strategy_id);
    let active_label = if lang.is_ru() {
        selected.label_ru
    } else {
        selected.label_en
    };

    super::scroll_page(ui, "zapret", |ui| {
        super::page_header(
            ui,
            app,
            Screen::Zapret.label(lang),
            lang.tr(
                "Discord и YouTube без VPN",
                "Discord and YouTube without VPN",
            ),
        );
        ui.add_space(12.0);
        widgets::card(ui, theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (status, color) = if state.busy {
                    (lang.tr("Подождите…", "Working…"), p.amber)
                } else if state.active {
                    (lang.tr("Включено", "Enabled"), p.green)
                } else {
                    (lang.tr("Выключено", "Off"), p.text_secondary)
                };
                widgets::pill(ui, theme, status, color);
                ui.label(RichText::new(active_label).font(crate::theme::sans(14.0, 600)));
                if let Some(strategy) = state
                    .zapret2_strategy
                    .filter(|_| selected.id == "zapret2_auto")
                {
                    widgets::pill(
                        ui,
                        theme,
                        if strategy.starts_with("multisplit") {
                            "Split"
                        } else {
                            "Disorder"
                        },
                        p.green,
                    );
                }
            });
            ui.add_space(4.0);
            let needs_v2 = selected.engine == BypassEngine::Zapret2 && !state.zapret2_installed;
            let needs_v1 = selected.engine == BypassEngine::Zapret && !state.zapret_installed;
            let (label, action) = if state.active {
                (
                    lang.tr("Выключить обход", "Disable bypass"),
                    Action::ToggleYtDiscordBypass,
                )
            } else if needs_v2 {
                (
                    lang.tr("Установить Zapret 2", "Install Zapret 2"),
                    Action::DownloadZapret2,
                )
            } else if needs_v1 {
                (
                    lang.tr("Установить Zapret", "Install Zapret"),
                    Action::DownloadZapret,
                )
            } else {
                (
                    lang.tr("Включить обход", "Enable bypass"),
                    Action::ToggleYtDiscordBypass,
                )
            };
            if widgets::primary_button(ui, theme, label, ready).clicked() {
                actions.push(action);
            }
        });
        if ZAPRET2_SUPPORTED {
            ui.add_space(8.0);
            widgets::card(ui, theme, |ui| {
                ui.horizontal_wrapped(|ui| {
                    widgets::heading(ui, theme, "Zapret 2");
                    if state.zapret2_installed {
                        widgets::pill(ui, theme, lang.tr("Установлен", "Installed"), p.green);
                    } else if selected.engine != BypassEngine::Zapret2
                        && widgets::secondary_button(
                            ui,
                            theme,
                            lang.tr("Установить Zapret 2", "Install Zapret 2"),
                        )
                        .clicked()
                        && ready
                    {
                        actions.push(Action::DownloadZapret2);
                    }
                });
                widgets::muted(
                    ui,
                    theme,
                    lang.tr(
                        "Для запуска отключите VPN и откройте Nimbo от имени администратора.",
                        "Disconnect the VPN and run Nimbo as administrator to start.",
                    ),
                );
                strategies(ui, app, actions, BypassEngine::Zapret2, ready);
                ui.add_space(3.0);
                ui.separator();
                let mut telegram =
                    selected.engine == BypassEngine::Zapret2 && app.settings.prefs.zapret2_telegram;
                if ui
                    .add_enabled(
                        ready && !state.active,
                        egui::Checkbox::new(
                            &mut telegram,
                            lang.tr("Прокси Telegram · Zapret 2", "Telegram proxy · Zapret 2"),
                        ),
                    )
                    .on_disabled_hover_text(
                        lang.tr("Сначала выключите обход", "Disable bypass first"),
                    )
                    .changed()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::ZapretTelegram(telegram),
                    )));
                }
                if state.telegram_running {
                    ui.horizontal_wrapped(|ui| {
                        widgets::pill(
                            ui,
                            theme,
                            &format!("SOCKS5 · 127.0.0.1:{TELEGRAM_PROXY_PORT}"),
                            p.green,
                        );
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
                        if widgets::secondary_button(
                            ui,
                            theme,
                            lang.tr("Копировать ссылку", "Copy link"),
                        )
                        .clicked()
                            && ready
                        {
                            actions.push(Action::Copy(dpi_bypass::telegram_proxy_link()));
                        }
                    });
                    widgets::muted(ui, theme, lang.tr("Подтвердите прокси в Telegram. Перед остановкой отключите его и в Telegram.",
                        "Confirm the proxy in Telegram. Turn it off there before stopping bypass."));
                } else {
                    widgets::muted(
                        ui,
                        theme,
                        if telegram && selected.id == "zapret2_auto" {
                            lang.tr("Автоподбор проверит YouTube и Discord напрямую, а Telegram Web через SOCKS5.",
                            "Auto checks YouTube and Discord directly and Telegram Web via SOCKS5.")
                        } else {
                            lang.tr("Локальный SOCKS5 только для Telegram. После запуска здесь появится ссылка для подключения.",
                            "Local SOCKS5 for Telegram only. Start bypass to see the connection link.")
                        },
                    );
                }
            });
        }
        for (engine, name) in [
            (
                BypassEngine::XrayFragment,
                lang.tr("Встроенные стратегии Xray", "Built-in Xray strategies"),
            ),
            (BypassEngine::Zapret, "Zapret 1"),
        ] {
            if engine == BypassEngine::Zapret && !cfg!(windows) {
                continue;
            }
            ui.add_space(8.0);
            widgets::card(ui, theme, |ui| {
                widgets::heading(ui, theme, name);
                strategies(ui, app, actions, engine, ready);
            });
        }
        ui.add_space(20.0);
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
    ui.horizontal_wrapped(|ui| {
        for strategy in STRATEGIES.iter().filter(|s| s.engine == engine) {
            let full = if app.lang.is_ru() {
                strategy.label_ru
            } else {
                strategy.label_en
            };
            let name = full.split_once(" · ").map_or(full, |(_, label)| label);
            let selected = app.bypass.strategy_id == strategy.id;
            let label = RichText::new(name).color(if selected { p.on_accent() } else { p.text });
            let button = egui::Button::selectable(selected, label)
                .corner_radius(10)
                .fill(if selected { p.accent } else { p.control });
            if ui.add_enabled(ready, button).on_hover_text(full).clicked() && !selected {
                actions.push(Action::SelectBypassStrategy(strategy.id.to_owned()));
            }
        }
    });
}
