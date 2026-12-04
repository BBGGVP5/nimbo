//! Dedicated «Виджеты» screen where users configure the Home screen layout:
//! hero style (connect button vs map + zoom-out 3D globe), screen presets,
//! and the ordered list of Home dashboard cards.

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, Ui, Vec2};

use crate::model::{Action, AppView, PrefField, PrefsPatch, Screen};
use crate::screens::home::{resolved_home_widgets, HOME_WIDGET_IDS};
use crate::screens::{page_header_actions, scroll_page};
use crate::theme::{self, display, sans};
use crate::widgets;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let theme = app.theme.clone();
    let p = theme.palette;

    scroll_page(ui, "widgets", |ui| {
        page_header_actions(
            ui,
            app,
            lang.tr("Виджеты", "Widgets"),
            lang.tr(
                "Соберите главный экран под себя: добавляйте карточки и меняйте их порядок",
                "Customize your Home screen: add dashboard cards and change their order",
            ),
            |ui| {
                if widgets::primary_button(
                    ui,
                    &theme,
                    lang.tr("Открыть главную →", "Open Home →"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::Navigate(Screen::Home));
                }
            },
        );
        ui.add_space(18.0);

        // 1. Hero layout selector (Map + Zoom-to-Globe vs Connect button)
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Верхний блок Главной", "Home Hero Section"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(
                    "На карте мира достаточно отдалить масштаб до конца (колёсиком или кнопкой «−»), чтобы она свернулась в 3D-шар. Приближение «+» разворачивает шар обратно в карту.",
                    "On the world map, zoom all the way out (wheel or «−») to fold it into an interactive 3D globe. Zooming in expands it back.",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let map_btn = if app.settings.home_view_map {
                    widgets::primary_button(
                        ui,
                        &theme,
                        lang.tr("Карта мира и 3D-Шар", "World Map & 3D Globe"),
                        true,
                    )
                } else {
                    widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("Карта мира и 3D-Шар", "World Map & 3D Globe"),
                    )
                };
                if map_btn.clicked() && !app.settings.home_view_map {
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::HomeViewMap(true),
                    )));
                }

                let orb_btn = if !app.settings.home_view_map {
                    widgets::primary_button(
                        ui,
                        &theme,
                        lang.tr("Большая кнопка", "Classic Connect Button"),
                        true,
                    )
                } else {
                    widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("Большая кнопка", "Classic Connect Button"),
                    )
                };
                if orb_btn.clicked() && app.settings.home_view_map {
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::HomeViewMap(false),
                    )));
                }
            });
        });

        ui.add_space(16.0);

        // 2. Quick screen presets
        let active_widgets = resolved_home_widgets(&app.settings.prefs.home_widgets);
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Готовые наборы экрана", "Layout Presets"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(10.0);
            let presets: [(&str, &[&str]); 4] = [
                (
                    lang.tr("Классика Nimbo", "Nimbo Classic"),
                    &["connection", "subscriptions", "speed"],
                ),
                (
                    lang.tr("Дашборд Pro (Glory)", "Pro Dashboard (Glory)"),
                    &[
                        "connection",
                        "timer",
                        "speed",
                        "network",
                        "subscriptions",
                        "mihomo_groups",
                    ],
                ),
                (
                    lang.tr("Mihomo + Сеть", "Mihomo + Network"),
                    &["mihomo_groups", "network", "timer", "subscriptions"],
                ),
                (
                    lang.tr("Минимализм", "Minimal"),
                    &["connection", "subscriptions"],
                ),
            ];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for (title, ids) in presets {
                    let candidate: Vec<String> = ids.iter().map(|s| (*s).to_owned()).collect();
                    let is_current = active_widgets == candidate;
                    let resp = if is_current {
                        widgets::primary_button(ui, &theme, title, true)
                    } else {
                        widgets::secondary_button(ui, &theme, title)
                    };
                    if resp.clicked() && !is_current {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgets(candidate),
                        )));
                    }
                }
            });
        });

        ui.add_space(16.0);

        // 3. Active order + full catalog of widgets
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Виджеты Главного экрана", "Home Screen Widgets"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(
                    "Включённые виджеты отображаются на Главной в указанном порядке сверху вниз.",
                    "Enabled widgets appear on Home in this exact top-to-bottom order.",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(12.0);

            let mut current = active_widgets.clone();
            let mut changed = false;
            let mut catalog_order = current.clone();
            for (id, _, _) in HOME_WIDGET_IDS {
                if !catalog_order.iter().any(|existing| existing == id) {
                    catalog_order.push((*id).to_owned());
                }
            }

            let count = catalog_order.len();
            for (idx, id) in catalog_order.into_iter().enumerate() {
                let (_, title_ru, title_en) = HOME_WIDGET_IDS
                    .iter()
                    .find(|(k, _, _)| *k == id)
                    .copied()
                    .unwrap_or(("connection", "Виджет", "Widget"));
                let title = if lang.is_ru() { title_ru } else { title_en };
                let desc = widget_description(&id, lang.is_ru());
                let enabled_pos = current.iter().position(|x| x == &id);
                let enabled = enabled_pos.is_some();

                egui::Frame::new()
                    .fill(if enabled {
                        widgets::lerp_color(p.surface, p.accent, 0.05)
                    } else {
                        p.background_deep
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if enabled {
                            p.accent.gamma_multiply(0.35)
                        } else {
                            p.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 210.0).max(160.0));
                                ui.horizontal(|ui| {
                                    if let Some(pos) = enabled_pos {
                                        let badge = format!("#{}", pos + 1);
                                        egui::Frame::new()
                                            .fill(p.accent.gamma_multiply(0.18))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(badge)
                                                        .font(sans(10.5, 700))
                                                        .color(p.accent),
                                                );
                                            });
                                        ui.add_space(6.0);
                                    }
                                    ui.label(
                                        RichText::new(title)
                                            .font(display(13.5, 600))
                                            .color(p.text),
                                    );
                                });
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(desc)
                                        .font(sans(11.5, 400))
                                        .color(p.text_secondary),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let toggle_label = if enabled {
                                        lang.tr("Убрать", "Remove")
                                    } else {
                                        lang.tr("Добавить", "Add")
                                    };
                                    let btn = if enabled {
                                        widgets::secondary_button(ui, &theme, toggle_label)
                                    } else {
                                        widgets::primary_button(ui, &theme, toggle_label, true)
                                    };
                                    if btn.clicked() {
                                        if let Some(pos) = enabled_pos {
                                            if current.len() > 1 {
                                                current.remove(pos);
                                                changed = true;
                                            }
                                        } else {
                                            current.push(id.clone());
                                            changed = true;
                                        }
                                    }

                                    if let Some(pos) = enabled_pos {
                                        let can_down = pos + 1 < current.len();
                                        if ui
                                            .add_enabled(can_down, egui::Button::new("↓"))
                                            .clicked()
                                        {
                                            current.swap(pos, pos + 1);
                                            changed = true;
                                        }
                                        let can_up = pos > 0;
                                        if ui
                                            .add_enabled(can_up, egui::Button::new("↑"))
                                            .clicked()
                                        {
                                            current.swap(pos - 1, pos);
                                            changed = true;
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(8.0);
                        widget_preview(ui, &theme, &id, lang.is_ru());
                    });

                if idx + 1 < count {
                    ui.add_space(8.0);
                }
            }

            if changed {
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::HomeWidgets(current),
                )));
            }
        });
        ui.add_space(24.0);
    });
}

fn section_card(ui: &mut Ui, theme: &theme::Theme, body: impl FnOnce(&mut Ui)) {
    let p = theme.palette;
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

fn widget_description(id: &str, ru: bool) -> &'static str {
    match id {
        "connection" => if ru {
            "Статус туннеля, активный узел, пинг и быстрый доступ к серверам и режимам TUN/Proxy"
        } else {
            "Tunnel status, active node, latency and quick access to servers and TUN/Proxy"
        },
        "subscriptions" => if ru {
            "Карточки подписок с прогрессом трафика, остатком ГБ, датой продления и кнопкой «Продлить»"
        } else {
            "Subscription cards showing quota bar, remaining GB, expiry days and quick renew link"
        },
        "speed" => if ru {
            "Живая скорость скачивания и отдачи, график нагрузки и счётчик за текущую сессию"
        } else {
            "Live download & upload speeds, sparkline chart and session traffic counter"
        },
        "timer" => if ru {
            "Крупный цифровой счётчик ВРЕМЯ в стиле Glory — длительность активного подключения"
        } else {
            "Large digital SESSION TIMER card tracking active VPN duration"
        },
        "network" => if ru {
            "Карточка СЕТЬ: режим TUN + Системный прокси, локальные порты HTTP/SOCKS и защита DNS"
        } else {
            "NETWORK card displaying TUN + System Proxy ports, DNS tunnel state and IPv6 shield"
        },
        "mihomo_groups" => if ru {
            "Быстрое переключение selector-групп и узлов Mihomo свайпом прямо с Главной"
        } else {
            "Swipe between Mihomo selector groups and switch nodes right from Home"
        },
        _ => "",
    }
}

fn widget_preview(ui: &mut Ui, theme: &theme::Theme, id: &str, ru: bool) {
    let p = theme.palette;
    egui::Frame::new()
        .fill(p.background_deep)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match id {
                "connection" => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if ru { "NL-01 · Защищено · 12 ms" } else { "NL-01 · Protected · 12 ms" })
                                .font(sans(11.5, 600))
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("TUN · VLESS").font(sans(10.5, 500)).color(p.accent));
                        });
                    });
                }
                "subscriptions" => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Nimbo Premium · 151 / 186 GB").font(sans(11.5, 600)).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(if ru { "осталось 26 дн." } else { "26 days left" }).font(sans(10.5, 400)).color(p.text_secondary));
                        });
                    });
                }
                "speed" => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("↓ 12.6 MB/s   ↑ 2.1 MB/s").font(sans(11.5, 600)).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(if ru { "график + трафик" } else { "chart + session" }).font(sans(10.5, 400)).color(p.accent));
                        });
                    });
                }
                "timer" => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if ru { "ВРЕМЯ СЕССИИ" } else { "SESSION TIME" }).font(sans(10.5, 600)).color(p.text_secondary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("00:42:17").font(display(13.0, 700)).color(p.text));
                        });
                    });
                }
                "network" => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if ru { "СЕТЬ · Защищено" } else { "NETWORK · Protected" }).font(sans(11.5, 600)).color(p.accent));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("HTTP 10819 · SOCKS 10818 · DNS").font(sans(10.5, 400)).color(p.text_secondary));
                        });
                    });
                }
                "mihomo_groups" => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Proxy · Auto  [NL-01] [DE-02] [FI-01]").font(sans(11.5, 500)).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(if ru { "свайп ← / →" } else { "swipe ← / →" }).font(sans(10.5, 400)).color(p.text_secondary));
                        });
                    });
                }
                _ => {}
            }
        });
}
