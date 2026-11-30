//! Subscriptions: add, refresh, per-subscription update interval, removal.

use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2};

use crate::format;
use crate::model::{Action, AppView, Busy};
use crate::screens::{page_header, scroll_page};
use crate::widgets;

const INTERVALS: [(Option<u32>, &str); 7] = [
    (None, "Как в настройках"),
    (Some(30), "30 минут"),
    (Some(60), "1 час"),
    (Some(180), "3 часа"),
    (Some(360), "6 часов"),
    (Some(720), "12 часов"),
    (Some(1440), "24 часа"),
];

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "subscriptions", |ui| {
        page_header(
            ui,
            app,
            lang.tr("Подписки", "Subscriptions"),
            lang.tr(
                "Ссылки на конфигурации и их обновление",
                "Configuration links and their refresh schedule",
            ),
        );
        ui.add_space(14.0);

        widgets::card(ui, &theme, |ui| {
            widgets::section_title(ui, &theme, lang.tr("Новая подписка", "New subscription"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 130.0).max(160.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.sub_url)
                        .hint_text("https://example.com/subscription")
                        .desired_width(width)
                        .margin(Vec2::new(12.0, 9.0)),
                );
                let ready = !app.sub_url.trim().is_empty()
                    && app.busy != Some(Busy::Subscription);
                if widgets::primary_button(
                    ui,
                    &theme,
                    if app.busy == Some(Busy::Subscription) {
                        lang.tr("Добавляем…", "Adding…")
                    } else {
                        lang.tr("Добавить", "Add")
                    },
                    ready,
                )
                .clicked()
                {
                    let url = app.sub_url.trim().to_owned();
                    app.sub_error = None;
                    actions.push(Action::AddSub(url));
                }
            });
            if let Some(error) = &app.sub_error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(12.0).color(theme.palette.red));
            }
            ui.add_space(4.0);
            widgets::muted(
                ui,
                &theme,
                lang.tr(
                    "Поддерживаются VLESS, VMess, Trojan, Shadowsocks, Hysteria2, AmneziaWG и YAML Mihomo.",
                    "VLESS, VMess, Trojan, Shadowsocks, Hysteria2, AmneziaWG and Mihomo YAML are supported.",
                ),
            );
        });

        ui.add_space(16.0);
        if app.subscriptions.is_empty() {
            widgets::card(ui, &theme, |ui| {
                widgets::empty_state(
                    ui,
                    &theme,
                    lang.tr("Подписок пока нет", "No subscriptions yet"),
                    lang.tr(
                        "Вставьте ссылку выше — Nimbo загрузит серверы автоматически.",
                        "Paste a link above and Nimbo will fetch the servers automatically.",
                    ),
                );
            });
            return;
        }

        widgets::section_title(
            ui,
            &theme,
            &format!(
                "{} · {}",
                lang.tr("Ваши подписки", "Your subscriptions"),
                app.subscriptions.len()
            ),
        );
        ui.add_space(8.0);

        let rows = app.subscriptions.clone();
        for row in rows {
            subscription_card(ui, app, actions, &row);
            ui.add_space(10.0);
        }
    });
}

fn subscription_card(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, row: &crate::model::SubscriptionRow) {
    let theme = app.theme.clone();
    let lang = app.lang;
    widgets::card(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&row.name)
                        .size(15.5)
                        .strong()
                        .color(theme.palette.text),
                );
                ui.label(
                    RichText::new(format::compact_url(&row.url))
                        .size(11.0)
                        .color(theme.palette.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::pill(
                    ui,
                    &theme,
                    &format!("{} {}", row.servers, lang.tr("серверов", "servers")),
                    theme.palette.accent,
                );
                if row.show_on_home {
                    widgets::pill(ui, &theme, lang.tr("На главной", "On Home"), theme.palette.green);
                }
            });
        });

        ui.add_space(10.0);
        if let (Some(used), Some(total)) = (row.used_bytes, row.total_bytes) {
            if total > 0 {
                let fraction = (used as f32 / total as f32).clamp(0.0, 1.0);
                let color = if fraction > 0.9 {
                    theme.palette.red
                } else if fraction > 0.75 {
                    theme.palette.amber
                } else {
                    theme.palette.accent
                };
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .desired_width(ui.available_width())
                        .desired_height(6.0)
                        .fill(color)
                        .corner_radius(3),
                );
                ui.add_space(4.0);
                widgets::muted(
                    ui,
                    &theme,
                    &format!(
                        "{} {} · {} {}",
                        lang.tr("Использовано", "Used"),
                        format::bytes(used),
                        lang.tr("из", "of"),
                        format::bytes(total)
                    ),
                );
            }
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let now = now_secs();
            let expiry = match row.expire {
                Some(value) if value <= 0 => lang.tr("Срок не указан", "No expiry").to_owned(),
                Some(value) if value <= now => {
                    format!("{} {}", lang.tr("Истекла", "Expired"), format::epoch_date(value * 1000))
                }
                Some(value) => format!(
                    "{} {}",
                    lang.tr("До", "Until"),
                    format::epoch_date(value * 1000)
                ),
                None => lang.tr("Срок не указан", "No expiry").to_owned(),
            };
            let expired = row.expire.map(|value| value > 0 && value <= now).unwrap_or(false);
            ui.label(
                RichText::new(expiry)
                    .size(11.5)
                    .color(if expired {
                        theme.palette.red
                    } else {
                        theme.palette.text_secondary
                    }),
            );
            widgets::divider(ui, &theme);
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    lang.tr("Обновлено", "Updated"),
                    format::epoch_date(row.fetched_at_ms)
                ))
                .size(11.5)
                .color(theme.palette.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::danger_button(ui, &theme, lang.tr("Удалить", "Remove")).clicked() {
                    actions.push(Action::AskRemoveSub(row.url.clone()));
                }
                if widgets::secondary_button(
                    ui,
                    &theme,
                    if app.busy == Some(Busy::Subscription) {
                        lang.tr("Обновляем…", "Refreshing…")
                    } else {
                        lang.tr("Обновить", "Refresh")
                    },
                )
                .clicked()
                {
                    actions.push(Action::RefreshSub(row.url.clone()));
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            muted_label(ui, &theme, lang.tr("Интервал обновления", "Update interval"));
            let mut selected = row.interval_minutes;
            let label = INTERVALS
                .iter()
                .find(|(value, _)| *value == selected)
                .map(|(_, label)| localized_interval(lang, label))
                .unwrap_or_else(|| localized_interval(lang, "Как в настройках"));
            egui::ComboBox::from_id_salt(("interval", &row.url))
                .selected_text(RichText::new(label).size(12.0))
                .width(170.0)
                .show_ui(ui, |ui| {
                    for (value, label) in INTERVALS {
                        ui.selectable_value(
                            &mut selected,
                            value,
                            localized_interval(lang, label),
                        );
                    }
                });
            if selected != row.interval_minutes {
                actions.push(Action::SetSubInterval(row.url.clone(), selected));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut show_on_home = row.show_on_home;
                if widgets::switch(ui, &theme, &mut show_on_home) {
                    actions.push(Action::SetSubHome(row.url.clone(), show_on_home));
                }
                muted_label(ui, &theme, lang.tr("Показывать на главной", "Show on Home"));
            });
        });
    });
}

fn localized_interval(lang: crate::i18n::Lang, label: &str) -> &str {
    if lang.is_ru() {
        label
    } else {
        match label {
            "Как в настройках" => "Use global",
            "30 минут" => "30 minutes",
            "1 час" => "1 hour",
            "3 часа" => "3 hours",
            "6 часов" => "6 hours",
            "12 часов" => "12 hours",
            "24 часа" => "24 hours",
            other => other,
        }
    }
}

fn muted_label(ui: &mut Ui, theme: &crate::theme::Theme, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(theme.palette.text_secondary));
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}
