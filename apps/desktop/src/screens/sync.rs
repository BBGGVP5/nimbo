//! Sync: paired phones, auto-sync and the pairing entry point.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2};

use crate::format;
use crate::model::{Action, AppView, SyncDeviceRow};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "sync", |ui| {
        page_header_actions(
            ui,
            app,
            lang.tr("Синхронизация", "Sync"),
            lang.tr(
                "Подписки и настройки между компьютером и телефоном",
                "Subscriptions and settings between desktop and phone",
            ),
            |_ui| {},
        );
        ui.add_space(18.0);

        widgets::card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(13), theme.palette.control);
                paint_device_shield(ui.painter(), rect.center(), theme.palette.text_secondary);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    let count = app.sync_devices.len();
                    ui.label(
                        RichText::new(if count == 0 {
                            lang.tr("Устройств пока нет", "No devices yet").to_owned()
                        } else {
                            format!(
                                "{} {}",
                                count,
                                if lang.is_ru() {
                                    crate::i18n::ru_plural(
                                        count as u64,
                                        "устройство на связи",
                                        "устройства на связи",
                                        "устройств на связи",
                                    )
                                } else if count == 1 {
                                    "device connected"
                                } else {
                                    "devices connected"
                                }
                            )
                        })
                        .size(20.0)
                        .color(theme.palette.text)
                        .family(crate::theme::display_family()),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(lang.tr(
                            "Данные расходятся по локальной сети сами. QR нужен только для нового устройства.",
                            "Data syncs itself over the local network. The QR is only needed for a new device.",
                        ))
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::primary_white_button(
                        ui,
                        &theme,
                        lang.tr("Добавить ещё", "Add another"),
                    )
                    .clicked()
                    {
                        actions.push(Action::SyncStart);
                    }
                });
            });
        });
        ui.add_space(14.0);

        if let Some(code) = app.sync_pair_code.clone() {
            let state = app
                .sync_pair_state
                .clone()
                .unwrap_or_else(|| lang.tr("Ожидание устройства", "Waiting for a device").into());
            widgets::card_tinted(ui, &theme, theme.palette.accent, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(lang.tr("Код сопряжения", "Pairing code"))
                                .size(12.0)
                                .color(theme.palette.text_secondary),
                        );
                        ui.label(
                            RichText::new(&code)
                                .size(24.0)
                                .strong()
                                .color(theme.palette.text)
                                .family(crate::theme::display_family()),
                        );
                        ui.label(
                            RichText::new(&state)
                                .size(12.0)
                                .color(theme.palette.text_secondary),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::secondary_button(
                            ui,
                            &theme,
                            lang.tr("Отмена", "Cancel"),
                        )
                        .clicked()
                        {
                            actions.push(Action::SyncStart);
                        }
                    });
                });
            });
            ui.add_space(14.0);
        }

        let devices = app.sync_devices.clone();
        widgets::card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(9), theme.palette.control);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    devices.len().to_string(),
                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                    theme.palette.text,
                );
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(lang.tr("Устройства", "Devices"))
                            .size(20.0)
                            .color(theme.palette.text)
                            .family(crate::theme::display_family()),
                    );
                    ui.label(
                        RichText::new(lang.tr(
                            "Синхронизированные устройства и автосинхронизация по локальной сети.",
                            "Paired devices and local-network auto-sync.",
                        ))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                    );
                });
            });
            ui.add_space(14.0);
            if devices.is_empty() {
                widgets::empty_state(
                    ui,
                    &theme,
                    lang.tr("Нет подключённых устройств", "No paired devices"),
                    lang.tr(
                        "Откройте Nimbo на телефоне и добавьте это устройство.",
                        "Open Nimbo on your phone and add this device.",
                    ),
                );
                ui.vertical_centered(|ui| {
                    if widgets::primary_button(
                        ui,
                        &theme,
                        lang.tr("Сопрячь устройство", "Pair a device"),
                        true,
                    )
                    .clicked()
                    {
                        actions.push(Action::SyncStart);
                    }
                });
                return;
            }
            for device in &devices {
                device_row(ui, app, actions, device, now_millis);
            }
        });
        if !app.sync_devices.is_empty() {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                widgets::muted(
                    ui,
                    &theme,
                    lang.tr(
                        "Шифрование AES-256-GCM · локальная сеть",
                        "AES-256-GCM encryption · local network",
                    ),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = app
                        .sync_devices
                        .iter()
                        .map(|row| row.last_seen_ms)
                        .max()
                        .unwrap_or(0);
                    widgets::muted(
                        ui,
                        &theme,
                        &format!(
                            "{} {} · {}",
                            lang.tr("Последняя синхронизация:", "Last sync:"),
                            if last == 0 {
                                "—".to_owned()
                            } else {
                                format::epoch_date(last as i64)
                            },
                            app.sync_devices
                                .first()
                                .map(|row| row.name.as_str())
                                .unwrap_or("—")
                        ),
                    );
                });
            });
        }
        ui.add_space(12.0);
    });
}

fn device_row(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    device: &SyncDeviceRow,
    now_millis: u64,
) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let expanded = app.sync_expanded.as_deref() == Some(device.id.as_str());
    egui::Frame::new()
        .fill(theme.palette.control.gamma_multiply(0.55))
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            let mut toggle = false;
            ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(10), theme.palette.surface_strong);
                    paint_platform(ui.painter(), rect.center(), &device.platform, &theme);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&device.name)
                                .size(14.0)
                                .strong()
                                .color(theme.palette.text),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {} {}",
                                device.os_name,
                                lang.tr("синхронизировано", "synced"),
                                relative(now_millis, device.last_seen_ms, lang)
                            ))
                            .size(11.5)
                            .color(theme.palette.text_secondary),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
                        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                        widgets::paint_glyph(
                            ui.painter(),
                            rect.center(),
                            if expanded {
                                Glyph::ChevronDown
                            } else {
                                Glyph::ChevronRight
                            },
                            theme.palette.text_secondary,
                        );
                        if response.clicked() {
                            toggle = true;
                        }
                    });
                });
            if toggle {
                app.sync_expanded = if expanded {
                    None
                } else {
                    Some(device.id.clone())
                };
            }

            if expanded {
                ui.add_space(10.0);
                widgets::divider(ui, &theme);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        widgets::muted(
                            ui,
                            &theme,
                            &format!(
                                "{}: {}",
                                lang.tr("Подписок", "Subscriptions"),
                                device.subscriptions
                            ),
                        );
                        widgets::muted(
                            ui,
                            &theme,
                            &format!(
                                "{}: {}",
                                lang.tr("Платформа", "Platform"),
                                device.platform
                            ),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::danger_button(
                            ui,
                            &theme,
                            lang.tr("Удалить устройство", "Remove device"),
                        )
                        .clicked()
                        {
                            actions.push(Action::SyncRemoveDevice(device.id.clone()));
                        }
                        ui.add_space(10.0);
                        let mut auto = device.auto_sync;
                        if widgets::switch(ui, &theme, &mut auto) {
                            actions.push(Action::SetSyncAuto(device.id.clone(), auto));
                        }
                        widgets::muted(
                            ui,
                            &theme,
                            lang.tr("Автосинхронизация", "Auto-sync"),
                        );
                    });
                });
            }
        });
    ui.add_space(8.0);
}

fn relative(now_millis: u64, at_ms: u64, lang: crate::i18n::Lang) -> String {
    if at_ms == 0 || now_millis < at_ms {
        return "—".into();
    }
    let seconds = (now_millis - at_ms) / 1000;
    if seconds < 60 {
        lang.tr("только что", "just now").into()
    } else if seconds < 3_600 {
        format!("{} {}", seconds / 60, lang.tr("мин назад", "min ago"))
    } else if seconds < 86_400 {
        format!("{} {}", seconds / 3_600, lang.tr("ч назад", "h ago"))
    } else if seconds < 7 * 86_400 {
        format!("{} {}", seconds / 86_400, lang.tr("дн назад", "d ago"))
    } else {
        format::epoch_date(at_ms as i64)
    }
}

fn paint_device_shield(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    painter.add(egui::Shape::closed_line(
        vec![
            center + Vec2::new(0.0, -8.0),
            center + Vec2::new(7.0, -5.0),
            center + Vec2::new(6.0, 2.0),
            center + Vec2::new(0.0, 8.0),
            center + Vec2::new(-6.0, 2.0),
            center + Vec2::new(-7.0, -5.0),
        ],
        stroke,
    ));
    painter.circle_filled(center + Vec2::new(0.0, -1.0), 1.5, color);
    painter.line_segment(
        [
            center + Vec2::new(0.0, 0.0),
            center + Vec2::new(0.0, 4.0),
        ],
        stroke,
    );
}

fn paint_platform(
    painter: &egui::Painter,
    center: egui::Pos2,
    platform: &str,
    theme: &crate::theme::Theme,
) {
    let stroke = Stroke::new(1.5, theme.palette.text);
    if platform.to_lowercase().contains("android") {
        painter.rect_stroke(
            egui::Rect::from_center_size(center, Vec2::new(10.0, 15.0)),
            CornerRadius::same(2),
            stroke,
            egui::StrokeKind::Inside,
        );
        for (dx, dy) in [(-5.5_f32, -9.0_f32), (5.5, -9.0), (-5.5, 9.0), (5.5, 9.0)] {
            painter.line_segment(
                [
                    center + Vec2::new(dx, dy - 1.5),
                    center + Vec2::new(dx, dy + 1.5),
                ],
                stroke,
            );
        }
    } else {
        painter.rect_stroke(
            egui::Rect::from_center_size(center, Vec2::new(15.0, 11.0)),
            CornerRadius::same(2),
            stroke,
            egui::StrokeKind::Inside,
        );
        painter.line_segment(
            [
                center + Vec2::new(-4.0, 5.5),
                center + Vec2::new(4.0, 5.5),
            ],
            stroke,
        );
    }
}
