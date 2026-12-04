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
            ui.columns(2, |cols| {
                hero_option_card(
                    &mut cols[0],
                    &theme,
                    lang.tr("Карта мира и 3D-Шар", "World Map & 3D Globe"),
                    true,
                    app.settings.home_view_map,
                    || {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeViewMap(true),
                        )));
                    },
                );
                hero_option_card(
                    &mut cols[1],
                    &theme,
                    lang.tr("Большая кнопка", "Classic Connect Button"),
                    false,
                    !app.settings.home_view_map,
                    || {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeViewMap(false),
                        )));
                    },
                );
            });
        });

        ui.add_space(16.0);

        // 2. Layout & density
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Компоновка и плотность", "Layout & Density"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for (id, label) in [
                    ("auto", lang.tr("Авто (сетка)", "Auto (Grid)")),
                    ("stack", lang.tr("Лента (1 колонка)", "Stack (1 col)")),
                ] {
                    let active = if id == "stack" {
                        app.settings.prefs.home_widget_layout == "stack"
                    } else {
                        app.settings.prefs.home_widget_layout != "stack"
                    };
                    let btn = if active {
                        widgets::primary_button(ui, &theme, label, true)
                    } else {
                        widgets::secondary_button(ui, &theme, label)
                    };
                    if btn.clicked() && !active {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgetLayout(id.into()),
                        )));
                    }
                }
                ui.add_space(12.0);
                for (id, label) in [
                    ("comfortable", lang.tr("Обычные отступы", "Comfortable")),
                    ("compact", lang.tr("Компактно", "Compact")),
                ] {
                    let active = app.settings.prefs.home_widget_density == id;
                    let btn = if active {
                        widgets::primary_button(ui, &theme, label, true)
                    } else {
                        widgets::secondary_button(ui, &theme, label)
                    };
                    if btn.clicked() && !active {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgetDensity(id.into()),
                        )));
                    }
                }
            });
        });

        ui.add_space(16.0);

        // 3. Quick screen presets with previews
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
            for row in presets.chunks(2) {
                ui.columns(2, |cols| {
                    for (c_idx, (title, ids)) in row.iter().enumerate() {
                        let candidate: Vec<String> = ids.iter().map(|s| (*s).to_owned()).collect();
                        let is_current = active_widgets == candidate;
                        let frame_resp = egui::Frame::new()
                            .fill(if is_current {
                                widgets::lerp_color(p.surface, p.accent, 0.08)
                            } else {
                                p.background_deep
                            })
                            .stroke(Stroke::new(
                                if is_current { 1.5 } else { 1.0 },
                                if is_current { p.accent } else { p.border },
                            ))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(&mut cols[c_idx], |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(*title)
                                            .font(display(13.0, 600))
                                            .color(p.text),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{}", ids.len()))
                                                    .font(sans(10.5, 700))
                                                    .color(if is_current {
                                                        p.accent
                                                    } else {
                                                        p.text_secondary
                                                    }),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                    for id in *ids {
                                        let short = match *id {
                                            "connection" => lang.tr("Соед.", "Conn"),
                                            "subscriptions" => lang.tr("Подписки", "Subs"),
                                            "speed" => lang.tr("Скорость", "Speed"),
                                            "timer" => lang.tr("Время", "Time"),
                                            "network" => lang.tr("Сеть", "Net"),
                                            _ => "Mihomo",
                                        };
                                        egui::Frame::new()
                                            .fill(p.surface)
                                            .stroke(Stroke::new(1.0, p.border))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(short)
                                                        .font(sans(10.0, 500))
                                                        .color(p.text_secondary),
                                                );
                                            });
                                    }
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if frame_resp.hovered() {
                            cols[c_idx].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if frame_resp.clicked() && !is_current {
                            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                                PrefField::HomeWidgets(candidate),
                            )));
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });

        ui.add_space(16.0);

        // 4. Active order (drag-and-drop) + full catalog of widgets
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Виджеты Главного экрана", "Home Screen Widgets"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(
                    "Перетаскивайте за ручку слева для изменения порядка и выбирайте размер (S / M / L).",
                    "Drag the grip on the left to reorder cards and pick sizes (S / M / L).",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(12.0);

            let mut current = active_widgets.clone();
            let mut changed = false;
            let mut next_sizes = app.settings.prefs.home_widget_sizes.clone();
            let mut sizes_changed = false;
            let mut catalog_order = current.clone();
            for (id, _, _) in HOME_WIDGET_IDS {
                if !catalog_order.iter().any(|existing| existing == id) {
                    catalog_order.push((*id).to_owned());
                }
            }

            let drag_state_id = ui.make_persistent_id("widgets_drag_state");
            let mut dragging_id: Option<String> =
                ui.ctx().data_mut(|d| d.get_temp(drag_state_id)).flatten();

            let count = catalog_order.len();
            let mut item_rects: Vec<(String, egui::Rect)> = Vec::new();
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
                let is_dragged = dragging_id.as_deref() == Some(id.as_str());
                let size_val = next_sizes
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "medium".to_owned());

                let card_resp = egui::Frame::new()
                    .fill(if is_dragged {
                        widgets::lerp_color(p.surface, p.accent, 0.12)
                    } else if enabled {
                        widgets::lerp_color(p.surface, p.accent, 0.05)
                    } else {
                        p.background_deep
                    })
                    .stroke(Stroke::new(
                        if is_dragged { 1.5 } else { 1.0 },
                        if is_dragged {
                            p.accent
                        } else if enabled {
                            p.accent.gamma_multiply(0.35)
                        } else {
                            p.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if enabled {
                                let (grip_rect, grip) = ui.allocate_exact_size(
                                    Vec2::new(16.0, 24.0),
                                    egui::Sense::drag(),
                                );
                                let dot_color = if is_dragged || grip.hovered() {
                                    p.accent
                                } else {
                                    p.text_secondary
                                };
                                for r in 0..3 {
                                    for c in 0..2 {
                                        let cx = grip_rect.center().x + (c as f32 - 0.5) * 5.0;
                                        let cy = grip_rect.center().y + (r as f32 - 1.0) * 5.0;
                                        ui.painter().circle_filled(egui::pos2(cx, cy), 1.4, dot_color);
                                    }
                                }
                                if grip.hovered() || grip.dragged() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                }
                                if grip.drag_started() {
                                    dragging_id = Some(id.clone());
                                }
                                if grip.drag_stopped() {
                                    dragging_id = None;
                                }
                                ui.add_space(6.0);
                            }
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

                                    if enabled {
                                        for (sz_key, sz_label) in [("large", "L"), ("medium", "M"), ("compact", "S")] {
                                            let sz_active = size_val == sz_key;
                                            let sz_btn = if sz_active {
                                                widgets::primary_button(ui, &theme, sz_label, true)
                                            } else {
                                                widgets::secondary_button(ui, &theme, sz_label)
                                            };
                                            if sz_btn.clicked() && !sz_active {
                                                next_sizes.insert(id.clone(), sz_key.into());
                                                sizes_changed = true;
                                            }
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(8.0);
                        widget_preview(ui, &theme, &id, lang.is_ru());
                    });

                if enabled {
                    item_rects.push((id.clone(), card_resp.response.rect));
                }

                if idx + 1 < count {
                    ui.add_space(8.0);
                }
            }

            if let Some(ref active_drag) = dragging_id {
                if let Some(pointer_pos) = ui.ctx().pointer_latest_pos() {
                    if let Some(cur_idx) = current.iter().position(|x| x == active_drag) {
                        for (other_id, rect) in &item_rects {
                            if other_id == active_drag {
                                continue;
                            }
                            if let Some(target_idx) = current.iter().position(|x| x == other_id) {
                                let mid_y = rect.center().y;
                                if (cur_idx < target_idx && pointer_pos.y > mid_y)
                                    || (cur_idx > target_idx && pointer_pos.y < mid_y)
                                {
                                    current.swap(cur_idx, target_idx);
                                    changed = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                if !ui.input(|i| i.pointer.any_down()) {
                    dragging_id = None;
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(drag_state_id, dragging_id));

            if changed {
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::HomeWidgets(current),
                )));
            }
            if sizes_changed {
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::HomeWidgetSizes(next_sizes),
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

fn hero_option_card(
    ui: &mut Ui,
    theme: &theme::Theme,
    title: &str,
    is_map: bool,
    selected: bool,
    on_click: impl FnOnce(),
) {
    let p = theme.palette;
    let resp = egui::Frame::new()
        .fill(if selected {
            widgets::lerp_color(p.surface, p.accent, 0.08)
        } else {
            p.background_deep
        })
        .stroke(Stroke::new(
            if selected { 1.5 } else { 1.0 },
            if selected { p.accent } else { p.border },
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (preview_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
            let painter = ui.painter_at(preview_rect);
            painter.rect_filled(preview_rect, CornerRadius::same(8), p.background);
            painter.rect_stroke(
                preview_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            if is_map {
                let p1 = preview_rect.lerp_inside(Vec2::new(0.28, 0.56));
                let p2 = preview_rect.lerp_inside(Vec2::new(0.72, 0.34));
                painter.line_segment([p1, p2], Stroke::new(1.5, p.accent));
                painter.circle_filled(p1, 3.5, p.accent);
                painter.circle_filled(p2, 3.0, p.text);
            } else {
                let c = preview_rect.center();
                painter.circle_filled(c, 15.0, p.accent.gamma_multiply(0.18));
                painter.circle_stroke(c, 11.0, Stroke::new(1.5, p.accent));
                painter.circle_filled(c, 3.0, p.accent);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(title)
                    .font(display(13.0, if selected { 700 } else { 500 }))
                    .color(p.text),
            );
        })
        .response
        .interact(egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        on_click();
    }
}
