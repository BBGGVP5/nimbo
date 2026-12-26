//! Dedicated «Виджеты» screen where users configure the Home screen layout:
//! hero style (world map + 3D globe vs connect button), layout & density,
//! visual layout presets, and the ordered drag-and-drop widget catalog.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::model::{Action, AppView, PrefField, PrefsPatch, Screen};
use crate::screens::home::{encode_widget_slots, home_slots, parse_widget_cells, HOME_WIDGET_IDS};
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
                "Соберите главный экран под себя: выбирайте верхний блок, пресеты и порядок карточек",
                "Customize your Home screen: pick the hero block, presets and card order",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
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
                    if widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("Сбросить сетку", "Reset layout"),
                    )
                    .clicked()
                    {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgets(nimbo_desktop_core::state::default_home_widgets()),
                        )));
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgetSizes(std::collections::BTreeMap::new()),
                        )));
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgetLayout("grid".into()),
                        )));
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeWidgetDensity("comfortable".into()),
                        )));
                    }
                    if widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("← Настройки", "← Settings"),
                    )
                    .clicked()
                    {
                        actions.push(Action::Navigate(Screen::Settings));
                    }
                });
            },
        );
        ui.add_space(18.0);

        // 1. Hero layout selector (Map + 3D Globe vs Classic Connect Button)
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Верхний блок Главной", "Home Hero Section"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(
                    "Карту под карточкой подключения можно показать или скрыть и на самой главной.",
                    "You can also toggle the interactive map below the connection panel on Home.",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(14.0);
            let gap = 12.0;
            let card_w = ((ui.available_width() - gap) * 0.5).max(160.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                hero_option_card(
                    ui,
                    &theme,
                    card_w,
                    lang.tr("С картой", "With map"),
                    lang.tr(
                        "Интерактивная карта, маршруты и глобус",
                        "Interactive map, routes and globe",
                    ),
                    true,
                    app.settings.home_view_map,
                    || {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::HomeViewMap(true),
                        )));
                    },
                );
                hero_option_card(
                    ui,
                    &theme,
                    card_w,
                    lang.tr("Без карты", "No map"),
                    lang.tr(
                        "Сервер, статус и кнопка подключения",
                        "Server, status and connection button",
                    ),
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

        // 2. Layout & density — crisp segmented controls
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Компоновка и плотность", "Layout & Density"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 10.0);
                let is_stack = app.settings.prefs.home_widget_layout == "stack";
                if let Some(chosen) = segmented_pair(
                    ui,
                    &theme,
                    "layout_seg",
                    lang.tr("Авто (сетка)", "Auto (Grid)"),
                    lang.tr("Лента (1 колонка)", "Stack (1 col)"),
                    !is_stack,
                ) {
                    let id = if chosen == 0 { "auto" } else { "stack" };
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::HomeWidgetLayout(id.into()),
                    )));
                }
                let is_compact = app.settings.prefs.home_widget_density == "compact";
                if let Some(chosen) = segmented_pair(
                    ui,
                    &theme,
                    "density_seg",
                    lang.tr("Обычные отступы", "Comfortable"),
                    lang.tr("Компактно", "Compact"),
                    !is_compact,
                ) {
                    let id = if chosen == 0 {
                        "comfortable"
                    } else {
                        "compact"
                    };
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::HomeWidgetDensity(id.into()),
                    )));
                }
            });
        });

        ui.add_space(16.0);

        // 3. Quick screen presets with equal-height visual dashboard blueprints
        let slots = home_slots(app);
        let active_widgets: Vec<_> = slots.iter().flatten().cloned().collect();
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Готовые наборы экрана", "Layout Presets"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(12.0);
            let presets: [(&str, &str, &[&str]); 4] = [
                (
                    lang.tr("Обзор Nimbo", "Nimbo overview"),
                    lang.tr(
                        "Избранное, скорость и подписки",
                        "Favorites, speed and subscriptions",
                    ),
                    &["favorites", "speed", "subscriptions", "connection"],
                ),
                (
                    lang.tr("Умная стопка (Nimbo Stack)", "Smart Stack (Nimbo Stack)"),
                    lang.tr(
                        "Стопка из времени, сети и скорости",
                        "Stacked timer, network & speed",
                    ),
                    &["connection", "subscriptions", "timer+network+speed"],
                ),
                (
                    lang.tr("Дашборд Pro (Glory)", "Pro Dashboard (Glory)"),
                    lang.tr("Все 6 виджетов мониторинга", "All 6 monitoring widgets"),
                    &[
                        "connection",
                        "subscriptions",
                        "timer",
                        "network",
                        "speed",
                        "mihomo_groups",
                    ],
                ),
                (
                    lang.tr("Минимализм", "Minimal"),
                    lang.tr(
                        "Только соединение и подписки",
                        "Connection & subscriptions only",
                    ),
                    &["connection", "subscriptions"],
                ),
            ];
            let gap = 12.0;
            let card_w = ((ui.available_width() - gap) * 0.5).max(160.0);
            let current_encoded = encode_widget_slots(&slots);
            for (row_idx, row) in presets.chunks(2).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (title, subtitle, ids) in row {
                        let candidate: Vec<String> = ids.iter().map(|s| (*s).to_owned()).collect();
                        let is_current = current_encoded == candidate;
                        if preset_blueprint_card(
                            ui, &theme, card_w, title, subtitle, ids, is_current,
                        ) && !is_current
                        {
                            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                                PrefField::HomeWidgets(candidate),
                            )));
                        }
                    }
                });
                if row_idx == 0 {
                    ui.add_space(12.0);
                }
            }
        });

        ui.add_space(16.0);

        // 4. Active order (drag-and-drop) + full catalog of widgets with rich visual previews
        section_card(ui, &theme, |ui| {
            ui.label(
                RichText::new(lang.tr("Виджеты Главного экрана", "Home Screen Widgets"))
                    .font(display(15.0, 600))
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(
                    "Перетаскивайте за ручку для порядка. Менять размер до 4 клеток и складывать виджеты в стопки можно прямо на Главной (кнопка «Настроить» или ПКМ по карточке).",
                    "Drag the grip to reorder. Resize up to 4 cells and stack widgets directly on Home («Edit grid» or right-click any widget).",
                ))
                .font(sans(12.0, 400))
                .color(p.text_secondary),
            );
            ui.add_space(14.0);

            let mut current = active_widgets.clone();
            let mut changed = false;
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
            let mut item_rects: Vec<(String, Rect)> = Vec::new();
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
                let (cell_c, cell_r) =
                    parse_widget_cells(&app.settings.prefs.home_widget_sizes, &id);

                let card_resp = egui::Frame::new()
                    .fill(if is_dragged {
                        widgets::lerp_color(p.surface, p.accent, 0.12)
                    } else if enabled {
                        widgets::lerp_color(p.surface, p.accent, 0.035)
                    } else {
                        p.background_deep
                    })
                    .stroke(Stroke::new(
                        if is_dragged { 1.5 } else { 1.0 },
                        if is_dragged {
                            p.accent
                        } else if enabled {
                            p.accent.gamma_multiply(0.32)
                        } else {
                            p.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let header_w = ui.available_width();
                        let controls_w = if enabled { 148.0 } else { 104.0 };
                        let left_w = (header_w - controls_w - 12.0).max(160.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            // Left block: grip + icon + title/description
                            ui.allocate_ui_with_layout(
                                Vec2::new(left_w, 38.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    if enabled {
                                        let (grip_rect, grip) = ui.allocate_exact_size(
                                            Vec2::new(16.0, 28.0),
                                            Sense::drag(),
                                        );
                                        let dot_color = if is_dragged || grip.hovered() {
                                            p.accent
                                        } else {
                                            p.text_secondary.gamma_multiply(0.75)
                                        };
                                        for r in 0..3 {
                                            for c in 0..2 {
                                                let cx =
                                                    grip_rect.center().x + (c as f32 - 0.5) * 4.8;
                                                let cy =
                                                    grip_rect.center().y + (r as f32 - 1.0) * 5.2;
                                                ui.painter().circle_filled(
                                                    Pos2::new(cx, cy),
                                                    1.35,
                                                    dot_color,
                                                );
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
                                    }

                                    // Vector icon tile (32x32)
                                    let (icon_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                                    ui.painter().rect(
                                        icon_r,
                                        CornerRadius::same(9),
                                        if enabled {
                                            p.accent.gamma_multiply(0.14)
                                        } else {
                                            p.surface_strong
                                        },
                                        Stroke::new(
                                            1.0,
                                            if enabled {
                                                p.accent.gamma_multiply(0.35)
                                            } else {
                                                p.border
                                            },
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    paint_widget_glyph(
                                        ui.painter(),
                                        icon_r.center(),
                                        &id,
                                        if enabled { p.accent } else { p.text_secondary },
                                    );

                                    // Title + index pill + description
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if let Some(pos) = enabled_pos {
                                                let badge = format!("#{}", pos + 1);
                                                let bg = p.accent.gamma_multiply(0.18);
                                                let g = ui.painter().layout_no_wrap(
                                                    badge,
                                                    sans(10.0, 700),
                                                    p.accent,
                                                );
                                                let (br, _) = ui.allocate_exact_size(
                                                    Vec2::new(g.size().x + 10.0, 17.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    br,
                                                    CornerRadius::same(5),
                                                    bg,
                                                );
                                                ui.painter().galley(
                                                    br.center() - g.size() * 0.5,
                                                    g,
                                                    p.accent,
                                                );
                                            }
                                            ui.label(
                                                RichText::new(title)
                                                    .font(display(13.5, 600))
                                                    .color(p.text),
                                            );
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(desc)
                                                    .font(sans(11.5, 400))
                                                    .color(p.text_secondary),
                                            )
                                            .truncate(),
                                        );
                                    });
                                },
                            );

                            // Right controls: current grid cell badge ("2×1") + Remove / Add button
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let toggle_label = if enabled {
                                    lang.tr("Убрать", "Remove")
                                } else {
                                    lang.tr("Добавить", "Add")
                                };
                                let btn_w = if enabled { 76.0 } else { 96.0 };
                                if compact_action_button(ui, &theme, toggle_label, !enabled, btn_w)
                                    .clicked()
                                {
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
                                    let cell_lbl = format!("{cell_c}×{cell_r}");
                                    let cg = ui.painter().layout_no_wrap(
                                        cell_lbl,
                                        sans(11.0, 600),
                                        p.text_secondary,
                                    );
                                    let (cr, _) = ui.allocate_exact_size(
                                        Vec2::new(cg.size().x + 14.0, 26.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect(
                                        cr,
                                        CornerRadius::same(8),
                                        p.background_deep,
                                        Stroke::new(1.0, p.border),
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().galley(
                                        cr.center() - cg.size() * 0.5,
                                        cg,
                                        p.text_secondary,
                                    );
                                }
                            });
                        });

                        ui.add_space(10.0);
                        widget_preview(ui, &theme, &id, lang.is_ru());
                    });

                if enabled {
                    item_rects.push((id.clone(), card_resp.response.rect));
                }

                if idx + 1 < count {
                    ui.add_space(10.0);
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
            ui.ctx()
                .data_mut(|d| d.insert_temp(drag_state_id, dragging_id));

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

fn segmented_pair(
    ui: &mut Ui,
    theme: &theme::Theme,
    id_salt: &str,
    left: &str,
    right: &str,
    left_active: bool,
) -> Option<usize> {
    let p = theme.palette;
    let g0 = ui
        .painter()
        .layout_no_wrap(left.to_owned(), sans(12.0, 600), p.text);
    let g1 = ui
        .painter()
        .layout_no_wrap(right.to_owned(), sans(12.0, 600), p.text);
    let w0 = g0.size().x + 26.0;
    let w1 = g1.size().x + 26.0;
    let total_w = w0 + w1 + 6.0;
    let h = 34.0;
    let (outer, _) = ui.allocate_exact_size(Vec2::new(total_w, h), Sense::hover());
    ui.painter().rect(
        outer,
        CornerRadius::same(11),
        p.background_deep,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let mut clicked = None;
    for (idx, (x_off, w, text, active)) in [
        (3.0, w0, left, left_active),
        (3.0 + w0, w1, right, !left_active),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(
            Pos2::new(outer.left() + x_off, outer.top() + 3.0),
            Vec2::new(w, h - 6.0),
        );
        let resp = ui
            .interact(r, ui.make_persistent_id((id_salt, idx)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if active {
            ui.painter().rect_filled(r, CornerRadius::same(8), p.accent);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, CornerRadius::same(8), p.surface_strong);
        }
        let col = if active {
            p.on_accent()
        } else {
            p.text_secondary
        };
        let g = ui.painter().layout_no_wrap(
            text.to_owned(),
            sans(12.0, if active { 700 } else { 500 }),
            col,
        );
        ui.painter().galley(r.center() - g.size() * 0.5, g, col);
        if resp.clicked() && !active {
            clicked = Some(idx);
        }
    }
    clicked
}

fn compact_action_button(
    ui: &mut Ui,
    theme: &theme::Theme,
    label: &str,
    primary: bool,
    width: f32,
) -> egui::Response {
    let p = theme.palette;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    let fill = if primary {
        if resp.hovered() {
            p.accent.gamma_multiply(0.90)
        } else {
            p.accent
        }
    } else if resp.hovered() {
        p.surface_strong
    } else {
        p.surface
    };
    let border = if primary { p.accent } else { p.border };
    let fg = if primary {
        p.on_accent()
    } else {
        p.text_secondary
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let g = ui.painter().layout_no_wrap(
        label.to_owned(),
        sans(11.5, if primary { 700 } else { 500 }),
        fg,
    );
    ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn preset_blueprint_card(
    ui: &mut Ui,
    theme: &theme::Theme,
    width: f32,
    title: &str,
    subtitle: &str,
    ids: &[&str],
    selected: bool,
) -> bool {
    let p = theme.palette;
    let h = 112.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let fill = if selected {
        widgets::lerp_color(p.surface, p.accent, 0.08)
    } else if resp.hovered() {
        p.surface_strong.gamma_multiply(0.65)
    } else {
        p.background_deep
    };
    let border = if selected {
        p.accent
    } else if resp.hovered() {
        p.text_secondary.gamma_multiply(0.45)
    } else {
        p.border
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        fill,
        Stroke::new(if selected { 1.5 } else { 1.0 }, border),
        StrokeKind::Inside,
    );

    let pad = 12.0;
    // Title + count pill top row
    let title_g = ui
        .painter()
        .layout_no_wrap(title.to_owned(), display(13.0, 600), p.text);
    ui.painter().galley(
        Pos2::new(rect.left() + pad, rect.top() + 10.0),
        title_g,
        p.text,
    );

    let count_str = format!("{}", ids.len());
    let cnt_col = if selected {
        p.on_accent()
    } else {
        p.text_secondary
    };
    let cnt_bg = if selected { p.accent } else { p.surface };
    let cnt_g = ui
        .painter()
        .layout_no_wrap(count_str, sans(10.0, 700), cnt_col);
    let pill_r = Rect::from_min_size(
        Pos2::new(rect.right() - pad - 22.0, rect.top() + 9.0),
        Vec2::new(22.0, 18.0),
    );
    ui.painter()
        .rect_filled(pill_r, CornerRadius::same(9), cnt_bg);
    ui.painter()
        .galley(pill_r.center() - cnt_g.size() * 0.5, cnt_g, cnt_col);

    // Subtitle
    let sub_g = ui.painter().layout(
        subtitle.to_owned(),
        sans(11.0, 400),
        p.text_secondary,
        width - pad * 2.0,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + pad, rect.top() + 29.0),
        sub_g,
        p.text_secondary,
    );

    // Mini dashboard blueprint grid (2x3 visual tiles showing actual layout!)
    let bp = Rect::from_min_max(
        Pos2::new(rect.left() + pad, rect.top() + 50.0),
        Pos2::new(rect.right() - pad, rect.bottom() - 10.0),
    );
    ui.painter().rect(
        bp,
        CornerRadius::same(8),
        p.background,
        Stroke::new(1.0, p.border.gamma_multiply(0.75)),
        StrokeKind::Inside,
    );
    let cols = if ids.len() <= 2 { 2 } else { 3 };
    let rows = ids.len().div_ceil(cols);
    let inner = bp.shrink(5.0);
    let cell_gap = 4.0;
    let cw = (inner.width() - cell_gap * (cols - 1) as f32) / cols as f32;
    let ch = (inner.height() - cell_gap * (rows.saturating_sub(1)) as f32) / rows.max(1) as f32;

    for (i, id) in ids.iter().enumerate() {
        let c = i % cols;
        let r = i / cols;
        let cell = Rect::from_min_size(
            Pos2::new(
                inner.left() + c as f32 * (cw + cell_gap),
                inner.top() + r as f32 * (ch + cell_gap),
            ),
            Vec2::new(cw, ch),
        );
        ui.painter().rect(
            cell,
            CornerRadius::same(5),
            p.surface,
            Stroke::new(
                1.0,
                if selected {
                    p.accent.gamma_multiply(0.32)
                } else {
                    p.border
                },
            ),
            StrokeKind::Inside,
        );
        // Tiny schematic content per widget type
        let bar_col = if selected {
            p.accent.gamma_multiply(0.78)
        } else {
            p.text_secondary.gamma_multiply(0.55)
        };
        let muted_bar = p.border;
        let primary_id = id.split('+').next().unwrap_or(id);
        let is_stack = id.contains('+');
        if is_stack {
            let back = Rect::from_min_size(
                cell.min + Vec2::new(3.0, 3.0),
                cell.size() - Vec2::new(6.0, 2.0),
            );
            ui.painter().rect(
                back,
                CornerRadius::same(5),
                p.surface_strong,
                Stroke::new(1.0, p.accent.gamma_multiply(0.45)),
                StrokeKind::Inside,
            );
        }
        match primary_id {
            "speed" => {
                // Mini sparkline
                let pts = [
                    cell.lerp_inside(Vec2::new(0.14, 0.72)),
                    cell.lerp_inside(Vec2::new(0.35, 0.56)),
                    cell.lerp_inside(Vec2::new(0.55, 0.64)),
                    cell.lerp_inside(Vec2::new(0.75, 0.34)),
                    cell.lerp_inside(Vec2::new(0.88, 0.42)),
                ];
                ui.painter()
                    .add(Shape::line(pts.to_vec(), Stroke::new(1.4, bar_col)));
            }
            "subscriptions" => {
                let top = Rect::from_min_size(
                    cell.lerp_inside(Vec2::new(0.12, 0.28)),
                    Vec2::new(cell.width() * 0.44, 3.0),
                );
                let track = Rect::from_min_size(
                    cell.lerp_inside(Vec2::new(0.12, 0.62)),
                    Vec2::new(cell.width() * 0.76, 3.5),
                );
                let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * 0.68, 3.5));
                ui.painter()
                    .rect_filled(top, CornerRadius::same(1), muted_bar);
                ui.painter()
                    .rect_filled(track, CornerRadius::same(2), muted_bar);
                ui.painter()
                    .rect_filled(fill, CornerRadius::same(2), bar_col);
            }
            "connection" => {
                let dot = cell.lerp_inside(Vec2::new(0.20, 0.50));
                ui.painter().circle_filled(dot, 3.2, bar_col);
                let bar = Rect::from_min_size(
                    Pos2::new(dot.x + 6.0, dot.y - 2.0),
                    Vec2::new((cell.width() * 0.52).max(12.0), 4.0),
                );
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(2), muted_bar);
            }
            _ => {
                let b1 = Rect::from_min_size(
                    cell.lerp_inside(Vec2::new(0.14, 0.32)),
                    Vec2::new(cell.width() * 0.54, 3.0),
                );
                let b2 = Rect::from_min_size(
                    cell.lerp_inside(Vec2::new(0.14, 0.60)),
                    Vec2::new(cell.width() * 0.36, 3.0),
                );
                ui.painter().rect_filled(b1, CornerRadius::same(1), bar_col);
                ui.painter()
                    .rect_filled(b2, CornerRadius::same(1), muted_bar);
            }
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn widget_description(id: &str, ru: bool) -> &'static str {
    match id {
        "favorites" => {
            if ru {
                "Избранные или недавние серверы и поиск по всем подпискам"
            } else {
                "Favorite or recent servers and search across subscriptions"
            }
        }
        "connection" => {
            if ru {
                "Активный узел, статус туннеля, пинг и быстрый доступ к режимам"
            } else {
                "Active node, tunnel state, latency and quick mode controls"
            }
        }
        "subscriptions" => {
            if ru {
                "Прогресс-бар трафика, остаток ГБ, срок действия и кнопка «Продлить»"
            } else {
                "Traffic quota bar, remaining GB, expiry days and renew button"
            }
        }
        "speed" => {
            if ru {
                "Живая скорость скачивания/отдачи, спарклайн и трафик за сессию"
            } else {
                "Live download & upload speed, sparkline chart and session traffic"
            }
        }
        "timer" => {
            if ru {
                "Крупный цифровой счётчик длительности текущей VPN-сессии"
            } else {
                "Large digital session timer tracking active VPN duration"
            }
        }
        "network" => {
            if ru {
                "Режим TUN, системный прокси, локальные порты HTTP/SOCKS и DNS"
            } else {
                "TUN mode, system proxy, local HTTP/SOCKS ports and DNS shield"
            }
        }
        "mihomo_groups" => {
            if ru {
                "Быстрое переключение прокси-групп и узлов Mihomo с Главной"
            } else {
                "Quickly switch Mihomo selector groups and nodes right from Home"
            }
        }
        _ => "",
    }
}

fn widget_preview(ui: &mut Ui, theme: &theme::Theme, id: &str, ru: bool) {
    let p = theme.palette;
    let w = ui.available_width();
    let h = 62.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        CornerRadius::same(12),
        p.background,
        Stroke::new(1.0, p.border.gamma_multiply(0.85)),
        StrokeKind::Inside,
    );

    let pad = 14.0;
    match id {
        "favorites" => {
            let center = rect.center().y;
            for (offset, code, name) in [(-14., "NL", "Amsterdam"), (14., "FI", "Helsinki")] {
                let y = center + offset;
                crate::flags::paint(
                    ui,
                    Rect::from_center_size(Pos2::new(rect.left() + 26., y), Vec2::new(22., 16.)),
                    code,
                );
                painter.text(
                    Pos2::new(rect.left() + 48., y),
                    egui::Align2::LEFT_CENTER,
                    name,
                    sans(12., 600),
                    p.text,
                );
                crate::icons::paint(
                    ui,
                    "04cb8151",
                    Rect::from_center_size(Pos2::new(rect.right() - 24., y), Vec2::splat(16.)),
                    p.red,
                );
            }
        }
        "connection" => {
            // Left: glowing green dot + node title + protocol/ping
            let dot_c = Pos2::new(rect.left() + pad + 12.0, rect.center().y);
            painter.circle_filled(dot_c, 12.0, p.green.gamma_multiply(0.16));
            painter.circle_stroke(dot_c, 12.0, Stroke::new(1.0, p.green.gamma_multiply(0.42)));
            painter.circle_filled(dot_c, 4.5, p.green);

            let tx = dot_c.x + 22.0;
            let name_g =
                painter.layout_no_wrap("Netherlands · NL-01".to_owned(), sans(12.5, 600), p.text);
            let meta_g = painter.layout_no_wrap(
                "VLESS · REALITY · 42 ms".to_owned(),
                sans(10.5, 400),
                p.text_secondary,
            );
            painter.galley(Pos2::new(tx, rect.center().y - 14.0), name_g, p.text);
            painter.galley(
                Pos2::new(tx, rect.center().y + 2.0),
                meta_g,
                p.text_secondary,
            );

            // Right: Status pill + compact action pill
            let btn_text = if ru { "Защищено" } else { "Protected" };
            let btn_g = painter.layout_no_wrap(btn_text.to_owned(), sans(11.0, 700), p.on_accent());
            let btn_r = Rect::from_min_size(
                Pos2::new(
                    rect.right() - pad - (btn_g.size().x + 22.0),
                    rect.center().y - 13.0,
                ),
                Vec2::new(btn_g.size().x + 22.0, 26.0),
            );
            painter.rect_filled(btn_r, CornerRadius::same(13), p.accent);
            painter.galley(btn_r.center() - btn_g.size() * 0.5, btn_g, p.on_accent());

            let tag_g = painter.layout_no_wrap("TUN".to_owned(), sans(10.0, 600), p.text_secondary);
            let tag_r = Rect::from_min_size(
                Pos2::new(btn_r.left() - 44.0, rect.center().y - 11.0),
                Vec2::new(36.0, 22.0),
            );
            painter.rect(
                tag_r,
                CornerRadius::same(7),
                p.surface,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            painter.galley(tag_r.center() - tag_g.size() * 0.5, tag_g, p.text_secondary);
        }
        "subscriptions" => {
            // Top row: Sub name left, expiry pill + traffic right
            let top_y = rect.top() + 12.0;
            let name_g = painter.layout_no_wrap(
                if ru {
                    "Nimbo Pro · 24 сервера"
                } else {
                    "Nimbo Pro · 24 servers"
                }
                .to_owned(),
                sans(12.5, 600),
                p.text,
            );
            painter.galley(Pos2::new(rect.left() + pad, top_y), name_g, p.text);

            let right_text = if ru {
                "151 / 186 ГБ  ·  26 дн."
            } else {
                "151 / 186 GB  ·  26d left"
            };
            let right_g =
                painter.layout_no_wrap(right_text.to_owned(), sans(11.0, 500), p.text_secondary);
            painter.galley(
                Pos2::new(rect.right() - pad - right_g.size().x, top_y + 1.0),
                right_g,
                p.text_secondary,
            );

            // Real traffic quota bar with smooth rounded fill
            let bar = Rect::from_min_max(
                Pos2::new(rect.left() + pad, rect.bottom() - 20.0),
                Pos2::new(rect.right() - pad, rect.bottom() - 13.0),
            );
            painter.rect_filled(bar, CornerRadius::same(3), p.surface_strong);
            let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * 0.78, bar.height()));
            painter.rect_filled(fill, CornerRadius::same(3), p.accent);
        }
        "speed" => {
            // Left: Live download / upload readouts
            let dl_g = painter.layout_no_wrap("↓ 12.6 MB/s".to_owned(), sans(13.0, 700), p.text);
            let ul_g =
                painter.layout_no_wrap("↑ 2.1 MB/s".to_owned(), sans(11.0, 500), p.text_secondary);
            painter.galley(
                Pos2::new(rect.left() + pad, rect.top() + 13.0),
                dl_g,
                p.text,
            );
            painter.galley(
                Pos2::new(rect.left() + pad, rect.top() + 33.0),
                ul_g,
                p.text_secondary,
            );

            // Right: Real smooth sparkline chart with soft gradient fill underneath!
            let chart = Rect::from_min_max(
                Pos2::new(rect.left() + 136.0, rect.top() + 12.0),
                Pos2::new(rect.right() - pad, rect.bottom() - 10.0),
            );
            let samples = [
                0.22_f32, 0.34, 0.28, 0.52, 0.44, 0.68, 0.61, 0.84, 0.72, 0.90, 0.78,
            ];
            let mut pts = Vec::with_capacity(samples.len());
            for (i, &val) in samples.iter().enumerate() {
                let t = i as f32 / (samples.len() - 1) as f32;
                let x = egui::lerp(chart.left()..=chart.right(), t);
                let y = egui::lerp(chart.bottom()..=chart.top(), val);
                pts.push(Pos2::new(x, y));
            }
            // Soft area fill under sparkline
            let mut area = egui::Mesh::default();
            let top_col =
                Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 48);
            for (i, pt) in pts.iter().enumerate() {
                area.colored_vertex(*pt, top_col);
                area.colored_vertex(Pos2::new(pt.x, chart.bottom()), Color32::TRANSPARENT);
                if i + 1 < pts.len() {
                    let b = (i * 2) as u32;
                    area.add_triangle(b, b + 1, b + 2);
                    area.add_triangle(b + 1, b + 3, b + 2);
                }
            }
            painter.add(Shape::mesh(area));
            painter.add(Shape::line(pts.clone(), Stroke::new(2.0, p.accent)));
            if let Some(&last) = pts.last() {
                painter.circle_filled(last, 4.5, p.accent.gamma_multiply(0.28));
                painter.circle_filled(last, 2.5, p.accent);
            }
        }
        "timer" => {
            // Left: Pulsing dot + SESSION TIME caption
            let dot = Pos2::new(rect.left() + pad + 4.0, rect.top() + 20.0);
            painter.circle_filled(dot, 3.5, p.green);
            let cap_g = painter.layout_no_wrap(
                if ru {
                    "АКТИВНАЯ СЕССИЯ"
                } else {
                    "ACTIVE SESSION"
                }
                .to_owned(),
                sans(10.0, 600),
                p.text_secondary,
            );
            painter.galley(
                Pos2::new(dot.x + 9.0, dot.y - cap_g.size().y * 0.5),
                cap_g,
                p.text_secondary,
            );
            let sub_g = painter.layout_no_wrap(
                "TUN · VLESS · NL-01".to_owned(),
                sans(11.0, 400),
                p.text_secondary,
            );
            painter.galley(
                Pos2::new(rect.left() + pad, rect.bottom() - 24.0),
                sub_g,
                p.text_secondary,
            );

            // Right: Bold crisp digital timer
            let clock_g = painter.layout_no_wrap("00:48:17".to_owned(), display(20.0, 700), p.text);
            painter.galley(
                Pos2::new(
                    rect.right() - pad - clock_g.size().x,
                    rect.center().y - clock_g.size().y * 0.5,
                ),
                clock_g,
                p.text,
            );
        }
        "network" => {
            // 3 sleek mini-stat tiles in a row
            let items = [
                ("TUN", if ru { "Активен" } else { "Active" }, p.green),
                ("DNS", if ru { "Защищён" } else { "Protected" }, p.accent),
                ("SOCKS / HTTP", "10818 · 10819", p.text),
            ];
            let gap = 8.0;
            let tw = ((rect.width() - pad * 2.0 - gap * 2.0) / 3.0).max(60.0);
            for (i, (k, v, col)) in items.into_iter().enumerate() {
                let tr = Rect::from_min_size(
                    Pos2::new(rect.left() + pad + i as f32 * (tw + gap), rect.top() + 10.0),
                    Vec2::new(tw, rect.height() - 20.0),
                );
                painter.rect(
                    tr,
                    CornerRadius::same(8),
                    p.surface,
                    Stroke::new(1.0, p.border),
                    StrokeKind::Inside,
                );
                let kg = painter.layout_no_wrap(k.to_owned(), sans(9.5, 600), p.text_secondary);
                let vg = painter.layout_no_wrap(v.to_owned(), sans(11.5, 600), col);
                painter.galley(
                    Pos2::new(tr.left() + 10.0, tr.top() + 6.0),
                    kg,
                    p.text_secondary,
                );
                painter.galley(Pos2::new(tr.left() + 10.0, tr.top() + 21.0), vg, col);
            }
        }
        "mihomo_groups" => {
            // 3 selectable Mihomo group mini-cards
            let groups = [
                ("Proxy · Auto", "NL-01 · 38 ms", true),
                ("AI · Gemini", "US-02 · 94 ms", false),
                ("Direct", if ru { "Напрямую" } else { "Direct" }, false),
            ];
            let gap = 8.0;
            let gw = ((rect.width() - pad * 2.0 - gap * 2.0) / 3.0).max(64.0);
            for (i, (name, node, active)) in groups.into_iter().enumerate() {
                let gr = Rect::from_min_size(
                    Pos2::new(rect.left() + pad + i as f32 * (gw + gap), rect.top() + 10.0),
                    Vec2::new(gw, rect.height() - 20.0),
                );
                painter.rect(
                    gr,
                    CornerRadius::same(8),
                    if active {
                        widgets::lerp_color(p.surface, p.accent, 0.10)
                    } else {
                        p.surface
                    },
                    Stroke::new(1.0, if active { p.accent } else { p.border }),
                    StrokeKind::Inside,
                );
                let ng = painter.layout_no_wrap(name.to_owned(), sans(11.0, 600), p.text);
                let sg = painter.layout_no_wrap(
                    node.to_owned(),
                    sans(10.0, 500),
                    if active { p.accent } else { p.text_secondary },
                );
                painter.galley(Pos2::new(gr.left() + 10.0, gr.top() + 6.0), ng, p.text);
                painter.galley(
                    Pos2::new(gr.left() + 10.0, gr.top() + 22.0),
                    sg,
                    if active { p.accent } else { p.text_secondary },
                );
            }
        }
        _ => {}
    }
}

fn paint_widget_glyph(painter: &egui::Painter, c: Pos2, id: &str, col: Color32) {
    let st = Stroke::new(1.5, col);
    match id {
        "favorites" => {
            let points = (0..10)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::PI / 5.;
                    c + Vec2::new(a.sin(), -a.cos()) * if i % 2 == 0 { 7. } else { 3.5 }
                })
                .collect();
            painter.add(Shape::closed_line(points, st));
        }
        "connection" => {
            // Power arc + stem
            let steps = 16;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = -0.75 + (i as f32 / steps as f32) * (std::f32::consts::TAU - 1.5);
                pts.push(Pos2::new(c.x + a.sin() * 6.0, c.y - a.cos() * 6.0));
            }
            painter.add(Shape::line(pts, st));
            painter.line_segment([Pos2::new(c.x, c.y - 7.5), Pos2::new(c.x, c.y - 1.5)], st);
        }
        "subscriptions" => {
            // Stacked layers
            for dy in [-3.5_f32, 0.5, 4.5] {
                painter.line_segment(
                    [
                        Pos2::new(c.x - 6.0, c.y + dy),
                        Pos2::new(c.x + 6.0, c.y + dy),
                    ],
                    st,
                );
            }
        }
        "speed" => {
            let pts = vec![
                Pos2::new(c.x - 6.5, c.y + 4.0),
                Pos2::new(c.x - 2.0, c.y - 1.0),
                Pos2::new(c.x + 1.5, c.y + 2.0),
                Pos2::new(c.x + 6.5, c.y - 4.5),
            ];
            painter.add(Shape::line(pts, st));
        }
        "timer" => {
            painter.circle_stroke(c, 6.2, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - 3.6)], st);
            painter.line_segment([c, Pos2::new(c.x + 3.0, c.y + 1.4)], st);
        }
        "network" => {
            painter.circle_stroke(c, 6.2, st);
            painter.line_segment([Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x + 6.0, c.y)], st);
            painter.line_segment([Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x, c.y + 6.0)], st);
        }
        _ => {
            // Sliders / groups
            for (dy, knob_x) in [(-3.5_f32, -2.0_f32), (3.5, 2.5)] {
                painter.line_segment(
                    [
                        Pos2::new(c.x - 6.5, c.y + dy),
                        Pos2::new(c.x + 6.5, c.y + dy),
                    ],
                    st,
                );
                painter.circle_filled(Pos2::new(c.x + knob_x, c.y + dy), 2.2, col);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn hero_option_card(
    ui: &mut Ui,
    theme: &theme::Theme,
    width: f32,
    title: &str,
    subtitle: &str,
    is_map: bool,
    selected: bool,
    on_click: impl FnOnce(),
) {
    let p = theme.palette;
    let h = 148.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let fill = if selected {
        widgets::lerp_color(p.surface, p.accent, 0.08)
    } else if resp.hovered() {
        p.surface_strong.gamma_multiply(0.65)
    } else {
        p.background_deep
    };
    let border = if selected {
        p.accent
    } else if resp.hovered() {
        p.text_secondary.gamma_multiply(0.45)
    } else {
        p.border
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        fill,
        Stroke::new(if selected { 1.5 } else { 1.0 }, border),
        StrokeKind::Inside,
    );

    let pad = 12.0;
    let preview = Rect::from_min_size(
        Pos2::new(rect.left() + pad, rect.top() + pad),
        Vec2::new(width - pad * 2.0, 84.0),
    );
    let painter = ui.painter_at(preview);
    painter.rect(
        preview,
        CornerRadius::same(10),
        p.background,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );

    if is_map {
        // Rich miniature World Map + glowing 3D Globe silhouette + route arc + UI pills
        let c = preview.center();
        let globe_r = 28.0;
        painter.circle_filled(c, globe_r + 6.0, p.accent.gamma_multiply(0.06));
        painter.circle_filled(c, globe_r, p.surface);
        painter.circle_stroke(c, globe_r, Stroke::new(1.0, p.border));

        // Dotted continent texture inside mini globe
        let dot_col = p.text_secondary.gamma_multiply(0.42);
        for &(dx, dy) in &[
            (-12.0, -10.0),
            (-6.0, -13.0),
            (0.0, -11.0),
            (6.0, -12.0),
            (13.0, -8.0),
            (-14.0, -3.0),
            (-8.0, -4.0),
            (-2.0, -2.0),
            (5.0, -4.0),
            (12.0, -1.0),
            (-9.0, 5.0),
            (-2.0, 6.0),
            (6.0, 4.0),
            (11.0, 8.0),
            (-4.0, 13.0),
        ] {
            painter.circle_filled(Pos2::new(c.x + dx, c.y + dy), 1.3, dot_col);
        }

        // Curved route arc across globe
        let a = Pos2::new(c.x - 16.0, c.y + 6.0);
        let ctrl = Pos2::new(c.x, c.y - 22.0);
        let b = Pos2::new(c.x + 15.0, c.y - 5.0);
        let arc_pts: Vec<Pos2> = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                Pos2::new(
                    u * u * a.x + 2.0 * u * t * ctrl.x + t * t * b.x,
                    u * u * a.y + 2.0 * u * t * ctrl.y + t * t * b.y,
                )
            })
            .collect();
        painter.add(Shape::line(
            arc_pts.clone(),
            Stroke::new(3.5, p.accent.gamma_multiply(0.22)),
        ));
        painter.add(Shape::line(arc_pts, Stroke::new(1.5, p.accent)));
        painter.circle_filled(a, 3.0, p.accent);
        painter.circle_filled(b, 5.5, p.accent.gamma_multiply(0.24));
        painter.circle_filled(b, 3.2, p.text);

        // Mini status pill top-left & zoom buttons top-right
        let pill = Rect::from_min_size(
            Pos2::new(preview.left() + 8.0, preview.top() + 8.0),
            Vec2::new(42.0, 12.0),
        );
        painter.rect(
            pill,
            CornerRadius::same(6),
            p.surface,
            Stroke::new(0.8, p.border),
            StrokeKind::Inside,
        );
        painter.circle_filled(Pos2::new(pill.left() + 6.0, pill.center().y), 2.0, p.green);
        for slot in 0..2 {
            let z = Rect::from_min_size(
                Pos2::new(
                    preview.right() - 20.0,
                    preview.top() + 8.0 + slot as f32 * 14.0,
                ),
                Vec2::splat(12.0),
            );
            painter.rect(
                z,
                CornerRadius::same(3),
                p.surface,
                Stroke::new(0.8, p.border),
                StrokeKind::Inside,
            );
        }
    } else {
        let c = preview.center();
        let width = preview.width().min(250.) * 0.43;
        let x = c.x - width;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, c.y - 22.), Vec2::new(width * 0.8, 6.)),
            3,
            p.text,
        );
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, c.y - 9.), Vec2::new(width, 15.)),
            4,
            p.control,
        );
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, c.y + 11.), Vec2::new(width, 13.)),
            4,
            p.accent,
        );
        let globe = c + Vec2::new(width * 0.6, 8.);
        let radius = width.min(69.) * 0.45;
        painter.circle_filled(globe, radius, p.accent.gamma_multiply(0.09));
        painter.circle_stroke(globe, radius, Stroke::new(1., p.border));
        for row in -5..=5 {
            for col in -5..=5 {
                let v = Vec2::new(col as f32, row as f32) / 5.;
                if v.length_sq() < 1. {
                    painter.circle_filled(globe + v * radius, 1., p.text_secondary);
                }
            }
        }
    }

    // Selected check indicator top-right of title row
    let title_y = preview.bottom() + 9.0;
    let title_g = ui.painter().layout_no_wrap(
        title.to_owned(),
        display(13.0, if selected { 700 } else { 600 }),
        p.text,
    );
    ui.painter()
        .galley(Pos2::new(rect.left() + pad, title_y), title_g, p.text);
    let sub_g = ui.painter().layout(
        subtitle.to_owned(),
        sans(11.0, 400),
        p.text_secondary,
        width - pad * 2.0 - 24.0,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + pad, title_y + 18.0),
        sub_g,
        p.text_secondary,
    );
    if selected {
        let dot = Pos2::new(rect.right() - pad - 8.0, title_y + 9.0);
        ui.painter().circle_filled(dot, 8.0, p.accent);
        let pts = vec![
            Pos2::new(dot.x - 3.4, dot.y + 0.2),
            Pos2::new(dot.x - 0.8, dot.y + 2.8),
            Pos2::new(dot.x + 3.6, dot.y - 2.6),
        ];
        ui.painter()
            .add(Shape::line(pts, Stroke::new(1.7, p.on_accent())));
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        on_click();
    }
}
