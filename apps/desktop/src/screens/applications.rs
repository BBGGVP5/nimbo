//! Per-app routing: choose apps that bypass or use the tunnel.
//!
//! Mirrors React `pages/Applications.tsx` (`.secondary-page.applications-page`,
//! Signal style): header, metrics, the catalog surface (mode, search, toolbar,
//! filters, list) and the "Run through Nimbo" surface beside it.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, TextEdit, Ui, Vec2};

use crate::model::{Action, AppView, AppsFilter, AppsSort};
use crate::screens::routing::{
    box_paint, click, draw, draw_centered, galley, galley_elided, metrics, mix, secondary_header,
    state_content, Btn,
};
use crate::screens::scroll_page;
use crate::theme::{self, Theme};

const LAUNCH_W: f32 = 316.0;

/// One line of `.apps-list`: a saved rule or an installed program.
struct Entry {
    name: String,
    path: String,
    selected: bool,
    rule_id: Option<String>,
}

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "applications", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let origin = ui.cursor().min;
        let width = ui.available_width();

        let (header_h, _) = secondary_header(
            ui,
            &theme,
            lang,
            Rect::from_min_size(origin, Vec2::new(width, 0.0)),
            lang.tr("Маршрутизация по приложениям", "Per-app routing"),
            lang.tr(
                "Выберите приложения и сайты, для которых нужен отдельный маршрут.",
                "Pick the apps and sites that need their own route.",
            ),
            &[],
        );

        let entries = entries(app);
        let selected = entries.iter().filter(|e| e.selected).count();
        let metrics_top = origin.y + header_h + 24.0;
        let metrics_h = metrics(
            ui,
            &theme,
            Pos2::new(origin.x, metrics_top),
            width,
            [
                (lang.tr("Выбрано", "Selected"), selected.to_string()),
                (
                    lang.tr("В каталоге", "In catalog"),
                    entries.len().to_string(),
                ),
                (lang.tr("Из подписок", "From subscriptions"), "0".to_owned()),
            ],
        );
        let top = metrics_top + metrics_h + 24.0;

        // `.apps-workspace`: catalog | 290 px launch tools (>= 1100 px), stacked below.
        let stacked = ui.ctx().content_rect().width() <= 1100.0;
        let max_bottom = if stacked {
            let catalog_bottom = catalog(
                ui,
                app,
                actions,
                &entries,
                Rect::from_min_size(Pos2::new(origin.x, top), Vec2::new(width, 0.0)),
            );
            launch_tools(
                ui,
                app,
                actions,
                Rect::from_min_size(
                    Pos2::new(origin.x, catalog_bottom + 20.0),
                    Vec2::new(width, 0.0),
                ),
            )
        } else {
            let catalog_w = width - LAUNCH_W - 20.0;
            let catalog_bottom = catalog(
                ui,
                app,
                actions,
                &entries,
                Rect::from_min_size(Pos2::new(origin.x, top), Vec2::new(catalog_w, 0.0)),
            );
            let launch_bottom = launch_tools(
                ui,
                app,
                actions,
                Rect::from_min_size(
                    Pos2::new(origin.x + catalog_w + 20.0, top),
                    Vec2::new(LAUNCH_W, 0.0),
                ),
            );
            catalog_bottom.max(launch_bottom)
        };
        ui.allocate_rect(
            Rect::from_min_max(origin, Pos2::new(origin.x + width, max_bottom + 24.0)),
            Sense::hover(),
        );
    });
}

fn entries(app: &AppView) -> Vec<Entry> {
    let query = app.apps_query.trim().to_lowercase();
    let matches = |name: &str, path: &str| {
        query.is_empty()
            || name.to_lowercase().contains(&query)
            || path.to_lowercase().contains(&query)
    };
    let mut list: Vec<Entry> = app
        .app_rules
        .iter()
        .filter(|row| match app.apps_filter {
            AppsFilter::All => true,
            AppsFilter::Enabled => row.enabled,
            AppsFilter::Disabled => !row.enabled,
            AppsFilter::FromSubscription => false,
        })
        .filter(|row| matches(&row.name, &row.path))
        .map(|row| Entry {
            name: row.name.clone(),
            path: row.path.clone(),
            selected: row.enabled,
            rule_id: Some(row.id.clone()),
        })
        .collect();
    if matches!(app.apps_filter, AppsFilter::All | AppsFilter::Disabled) {
        list.extend(
            app.installed_apps
                .iter()
                .filter(|row| {
                    !app.app_rules
                        .iter()
                        .any(|rule| rule.path.eq_ignore_ascii_case(&row.path))
                })
                .filter(|row| matches(&row.name, &row.path))
                .map(|row| Entry {
                    name: row.name.clone(),
                    path: row.path.clone(),
                    selected: false,
                    rule_id: None,
                }),
        );
    }
    if app.apps_sort == AppsSort::Name {
        list.sort_by_key(|e| e.name.to_lowercase());
    }
    list
}

/// `.apps-catalog` surface; returns its bottom edge.
fn catalog(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    entries: &[Entry],
    frame: Rect,
) -> f32 {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let compact = ui.ctx().content_rect().width() < 768.0;
    let pad = if compact { 16.0 } else { 25.0 };
    let x = frame.left() + pad;
    let w = frame.width() - pad * 2.0;
    let mut y = frame.top() + pad;
    // Background first: its height is only known at the end, so reserve a shape slot.
    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let border_slot = ui.painter().add(egui::Shape::Noop);

    let h2 = galley(
        ui,
        lang.tr("Приложения и сайты", "Apps and sites"),
        theme::display(16.0, 600),
        p.text,
        -0.352,
        22.4,
        Some(w),
    );
    draw(ui, Pos2::new(x, y), &h2);
    y += h2.size().y + 20.0;

    // `.apps-mode-options`: two equal buttons (>= 768 px), stacked below.
    let mode_cols = if compact { 1 } else { 2 };
    let mode_w = if mode_cols == 1 { w } else { (w - 8.0) / 2.0 };
    for (index, (label, active, bypass)) in [
        (
            lang.tr("В обход для выбранных", "Bypass for selected"),
            app.apps_bypass,
            true,
        ),
        (
            lang.tr("Через VPN для выбранных", "VPN for selected"),
            !app.apps_bypass,
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (rx, ry) = if mode_cols == 1 {
            (x, y + index as f32 * 52.0)
        } else {
            (x + index as f32 * (mode_w + 8.0), y)
        };
        let rect = Rect::from_min_size(Pos2::new(rx, ry), Vec2::new(mode_w, 44.0));
        let button = Btn {
            text: label,
            font: theme::sans(12.0, 600),
            color: if active {
                p.on_accent()
            } else {
                p.text_secondary
            },
            letter_spacing: 0.0,
            fill: if active {
                p.accent
            } else {
                mix(p.text, p.surface, 0.04)
            },
            border: Some(theme::border_strong(&theme)),
            radius: 16,
            pad_x: 12.0,
            icon: None,
        };
        if button.show(ui, rect, ("apps-mode", index)).clicked() && !active {
            actions.push(Action::SetAppsMode(bypass));
        }
    }
    y += if mode_cols == 1 { 96.0 } else { 44.0 } + 12.0;
    let description = galley(
        ui,
        if app.apps_bypass {
            lang.tr(
                "Выбранные приложения будут идти напрямую, минуя VPN.",
                "Selected apps go directly, bypassing the VPN.",
            )
        } else {
            lang.tr(
                "Выбранные приложения будут идти через VPN.",
                "Selected apps go through the VPN.",
            )
        },
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        19.2,
        Some(w),
    );
    draw(ui, Pos2::new(x, y), &description);
    y += description.size().y + 24.0;

    // `.apps-search input`: 45 px, radius 10, padding 12 40 12 14.
    let search = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 45.0));
    let input_fill = if theme.dark {
        mix(Color32::BLACK, p.surface, 0.26)
    } else {
        mix(Color32::from_rgb(12, 16, 26), p.surface, 0.04)
    };
    box_paint(ui, search, 10, input_fill, Some(p.border));
    let mut field = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                Pos2::new(search.left() + 15.0, search.center().y - 9.5),
                Vec2::new(w - 55.0, 19.0),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    field.add(
        TextEdit::singleline(&mut app.apps_query)
            .hint_text(
                egui::RichText::new(lang.tr("Поиск приложений...", "Search apps..."))
                    .font(theme::sans(13.0, 400))
                    .color(p.text_secondary),
            )
            .font(theme::sans(13.0, 400))
            .text_color(p.text)
            .frame(egui::Frame::NONE)
            .margin(Vec2::ZERO)
            .desired_width(w - 15.0 - 40.0),
    );
    y += 45.0 + 8.0;

    // Toolbar buttons: wrap cleanly when narrower than all buttons combined.
    let tool_fill = mix(p.text, p.surface, 0.04);
    let mut bx = x;
    for (index, (icon, label, action)) in [
        (
            "59b1d87f",
            lang.tr("Добавить своё", "Add custom"),
            Action::PickApp,
        ),
        (
            "f99c165c",
            lang.tr("Из файла", "From file"),
            Action::ImportAppRules,
        ),
        (
            "33cb81e3",
            lang.tr("Экспорт", "Export"),
            Action::ExportAppRules,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let button = Btn {
            text: label,
            font: theme::sans(12.0, 400),
            color: p.text_secondary,
            letter_spacing: 0.0,
            fill: tool_fill,
            border: Some(theme::border_strong(&theme)),
            radius: 12,
            pad_x: 12.0,
            icon: Some(icon),
        };
        let bw = button.width(ui).min(w);
        if bx + bw > x + w && bx > x {
            bx = x;
            y += 52.0;
        }
        let rect = Rect::from_min_size(Pos2::new(bx, y), Vec2::new(bw, 44.0));
        if button.show(ui, rect, ("apps-tool", index)).clicked() {
            actions.push(action);
        }
        bx += bw + 8.0;
    }
    y += 44.0 + 16.0;

    // Filter chips (13 px, padding 8 12, radius 12) + sort on the right (wrapping if tight).
    let mut fx = x;
    for filter in [
        AppsFilter::All,
        AppsFilter::Enabled,
        AppsFilter::Disabled,
        AppsFilter::FromSubscription,
    ] {
        // No subscription rules reach the desktop view yet: React disables the chip then.
        let disabled = filter == AppsFilter::FromSubscription;
        let active = app.apps_filter == filter;
        let color = if active {
            p.accent_ice
        } else {
            p.text_secondary
        };
        let button = Btn {
            text: filter.label(lang),
            font: theme::sans(13.0, 400),
            color,
            letter_spacing: 0.0,
            fill: tool_fill,
            border: Some(theme::border_strong(&theme)),
            radius: 12,
            pad_x: 12.0,
            icon: None,
        };
        let bw = button.width(ui).min(w);
        if fx + bw > x + w && fx > x {
            fx = x;
            y += 45.0;
        }
        let rect = Rect::from_min_size(Pos2::new(fx, y), Vec2::new(bw, 37.0));
        if disabled {
            let faded = Btn {
                color: mix(color, p.surface, 0.45),
                fill: mix(tool_fill, p.surface, 0.45),
                border: Some(mix(theme::border_strong(&theme), p.surface, 0.45)),
                ..button
            };
            box_paint(ui, rect, 12, faded.fill, faded.border);
            let label = galley(
                ui,
                faded.text,
                faded.font.clone(),
                faded.color,
                0.0,
                18.85,
                None,
            );
            draw_centered(ui, rect, &label);
        } else if button
            .show(ui, rect, ("apps-filter", filter.label(lang)))
            .clicked()
        {
            app.apps_filter = filter;
        }
        fx += bw + 8.0;
    }
    let sort = Btn {
        text: app.apps_sort.label(lang),
        font: theme::sans(13.0, 400),
        color: p.text_secondary,
        letter_spacing: 0.0,
        fill: tool_fill,
        border: Some(theme::border_strong(&theme)),
        radius: 12,
        pad_x: 12.0,
        icon: Some("26b5d10b"),
    };
    let sw = sort.width(ui);
    let sort_rect = if fx + sw > x + w {
        y += 45.0;
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(sw, 37.0))
    } else {
        Rect::from_min_size(Pos2::new(x + w - sw, y), Vec2::new(sw, 37.0))
    };
    if sort.show(ui, sort_rect, "apps-sort").clicked() {
        app.apps_sort = match app.apps_sort {
            AppsSort::Default => AppsSort::Name,
            AppsSort::Name => AppsSort::Default,
        };
    }
    y += 37.0 + 16.0;

    let selected = entries.iter().filter(|e| e.selected).count();
    let count = galley(
        ui,
        &format!(
            "{} {selected} {} {}",
            lang.tr("Выбрано", "Selected"),
            lang.tr("из", "of"),
            entries.len()
        ),
        theme::sans(14.0, 700),
        p.text_secondary,
        0.0,
        20.0,
        None,
    );
    draw(ui, Pos2::new(x, y), &count);
    y += 20.0 + 20.0;

    // `.apps-list`: hairline box, text 2 % fill, rows divided by text 5 %.
    let list_fill = mix(p.text, p.surface, 0.02);
    let list_top = y;
    let list_h = if entries.is_empty() {
        193.0
    } else {
        2.0 + 80.0 * entries.len() as f32
    };
    let list = Rect::from_min_size(Pos2::new(x, list_top), Vec2::new(w, list_h));
    box_paint(ui, list, 16, list_fill, Some(p.border));
    if entries.is_empty() {
        let filtered = !app.apps_query.trim().is_empty() || app.apps_filter != AppsFilter::All;
        let (title, button) = if filtered {
            (
                lang.tr("Ничего не найдено", "No matches"),
                lang.tr("Сбросить фильтры", "Reset filters"),
            )
        } else {
            (
                lang.tr("Список пуст", "The list is empty"),
                lang.tr("Добавить своё", "Add custom"),
            )
        };
        if state_content(ui, &theme, list.shrink(1.0), title, "", Some(button)) {
            if filtered {
                app.apps_query.clear();
                app.apps_filter = AppsFilter::All;
            } else {
                actions.push(Action::PickApp);
            }
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        let row = Rect::from_min_size(
            Pos2::new(list.left() + 1.0, list.top() + 1.0 + index as f32 * 80.0),
            Vec2::new(w - 2.0, 80.0),
        );
        if index > 0 {
            ui.painter().hline(
                row.x_range(),
                row.top() + 0.5,
                egui::Stroke::new(1.0, mix(p.text, list_fill, 0.05)),
            );
        }
        app_row(ui, &theme, lang, actions, entry, row);
    }
    y = list.bottom();

    let card = Rect::from_min_max(frame.min, Pos2::new(frame.right(), y + 25.0));
    let radius = egui::CornerRadius::same(18);
    ui.painter()
        .set(bg_slot, egui::Shape::rect_filled(card, radius, p.surface));
    ui.painter().set(
        border_slot,
        egui::Shape::rect_stroke(
            card,
            radius,
            egui::Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        ),
    );
    card.bottom()
}

/// `.app-entry`: padding 14 0; select grid 40 | text | 28 checkbox (gap 12),
/// then a 44 px delete button (saved rules) or a 32 px spacer, gap 8.
fn app_row(
    ui: &Ui,
    theme: &Theme,
    lang: crate::i18n::Lang,
    actions: &mut Vec<Action>,
    entry: &Entry,
    row: Rect,
) {
    let p = &theme.palette;
    let trailing = if entry.rule_id.is_some() { 44.0 } else { 32.0 };
    let select = Rect::from_min_max(
        Pos2::new(row.left(), row.top() + 14.0),
        Pos2::new(row.right() - trailing - 8.0, row.bottom() - 14.0),
    );
    let response = click(ui, select, ("app-entry", &entry.path));
    if response.hovered() {
        ui.painter()
            .rect_filled(row, 0.0, mix(p.text, p.surface, 0.04).gamma_multiply(0.6));
    }
    if response.clicked() {
        actions.push(match &entry.rule_id {
            Some(id) => Action::ToggleAppRule(id.clone()),
            None => Action::AddAppFromList(entry.path.clone()),
        });
    }

    let icon = Rect::from_min_size(
        Pos2::new(select.left(), select.center().y - 20.0),
        Vec2::splat(40.0),
    );
    box_paint(ui, icon, 12, p.surface_strong, None);
    let letter = entry
        .name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".into());
    let letter = galley(ui, &letter, theme::sans(18.0, 900), p.text, 0.0, 28.0, None);
    draw_centered(ui, icon, &letter);

    let check = Rect::from_min_size(
        Pos2::new(select.right() - 28.0, select.center().y - 14.0),
        Vec2::splat(28.0),
    );
    let text_x = icon.right() + 12.0;
    let text_w = check.left() - 12.0 - text_x;
    let name = galley_elided(
        ui,
        &entry.name,
        theme::sans(14.0, 600),
        p.text,
        28.0,
        text_w,
    );
    draw(ui, Pos2::new(text_x, select.center().y - 24.0), &name);
    let path = galley_elided(
        ui,
        &entry.path,
        egui::FontId::monospace(11.0),
        p.text_secondary,
        20.0,
        text_w,
    );
    draw(ui, Pos2::new(text_x, select.center().y + 4.0), &path);

    // checkbox: radius 8, 2 px border; selected = accent fill + tick.
    if entry.selected {
        box_paint(ui, check, 8, p.accent, None);
        crate::icons::paint(
            ui,
            "apps-check",
            Rect::from_center_size(check.center(), Vec2::new(14.0, 11.67)),
            p.on_accent(),
        );
    } else {
        ui.painter().rect_stroke(
            check,
            egui::CornerRadius::same(8),
            egui::Stroke::new(2.0, theme::border_strong(theme)),
            egui::StrokeKind::Inside,
        );
    }

    if let Some(id) = &entry.rule_id {
        let trash = Rect::from_min_size(
            Pos2::new(row.right() - 44.0, row.center().y - 22.0),
            Vec2::splat(44.0),
        );
        let response = click(ui, trash, ("app-delete", id))
            .on_hover_text(lang.tr("Удалить правило", "Delete rule"));
        if response.hovered() {
            box_paint(
                ui,
                trash,
                8,
                Color32::from_rgba_unmultiplied(255, 80, 80, 30),
                None,
            );
        }
        crate::icons::paint(
            ui,
            "apps-trash",
            Rect::from_center_size(trash.center(), Vec2::splat(16.0)),
            if response.hovered() {
                Color32::from_rgb(0xff, 0x6b, 0x6b)
            } else {
                p.text_secondary
            },
        );
        if response.clicked() {
            actions.push(Action::RemoveAppRule(id.clone()));
        }
    }
}

/// `.apps-launch-tools`: title, hint, "Choose a program" pill and the
/// Explorer-menu toggle row with an ON/OFF badge. Returns the bottom edge.
fn launch_tools(ui: &Ui, app: &AppView, actions: &mut Vec<Action>, frame: Rect) -> f32 {
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let x = frame.left() + 25.0;
    let w = frame.width() - 50.0;
    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let mut y = frame.top() + 25.0;

    let h2 = galley(
        ui,
        lang.tr("Запустить через Nimbo", "Run through Nimbo"),
        theme::display(16.0, 600),
        p.text,
        -0.352,
        22.4,
        Some(w),
    );
    draw(ui, Pos2::new(x, y), &h2);
    y += h2.size().y + 4.0;
    let hint = galley(
        ui,
        lang.tr(
            "Nimbo сначала применит правило VPN и только после готовности туннеля откроет программу.",
            "Nimbo applies the VPN rule first and opens the program once the tunnel is ready.",
        ),
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        19.8,
        Some(w),
    );
    draw(ui, Pos2::new(x, y), &hint);
    y += hint.size().y + 16.0;

    // `.connections-action`: 40 px pill, hairline-strong border, 13/600 dim.
    let pick = Btn {
        text: lang.tr("Выбрать программу", "Choose a program"),
        font: theme::sans(13.0, 600),
        color: p.text_secondary,
        letter_spacing: -0.13,
        fill: mix(p.text, p.surface, 0.04),
        border: Some(theme::border_strong(theme)),
        radius: 20,
        pad_x: 14.0,
        icon: None,
    };
    if pick
        .show(
            ui,
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 40.0)),
            "apps-pick",
        )
        .clicked()
    {
        actions.push(Action::PickApp);
    }
    y += 40.0 + 16.0;

    // Explorer integration row: top line has title + ON/OFF pill, description spans full width below
    // so text never collides with the badge.
    let on = app.settings.run_through_menu;
    let badge_text = if on { "ON" } else { "OFF" };
    let badge_label = galley(
        ui,
        badge_text,
        egui::FontId::monospace(10.0),
        if on { p.on_accent() } else { p.text_secondary },
        0.8,
        14.5,
        None,
    );
    let badge_w = (badge_label.size().x + 18.0).max(40.0);
    let inner_w = (w - 32.0).max(120.0);
    let title_w = (inner_w - badge_w - 10.0).max(80.0);
    let strong = galley(
        ui,
        lang.tr("Пункт в меню Проводника", "Explorer menu item"),
        theme::sans(13.0, 600),
        p.text,
        0.0,
        18.5,
        Some(title_w),
    );
    let small = galley(
        ui,
        lang.tr(
            "Добавляет «Запустить через Nimbo» в меню EXE-файлов Windows.",
            "Adds “Run through Nimbo” to the Windows EXE menu.",
        ),
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        18.0,
        Some(inner_w),
    );
    let header_h = strong.size().y.max(24.0);
    let row_h = 14.0 + header_h + 8.0 + small.size().y + 14.0;
    let row = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, row_h));
    let response = click(ui, row, "apps-explorer");
    let row_fill = if response.hovered() {
        mix(p.text, p.surface, 0.04)
    } else {
        Color32::TRANSPARENT
    };
    box_paint(ui, row, 16, row_fill, Some(p.border));
    draw(
        ui,
        Pos2::new(x + 16.0, y + 14.0 + (header_h - strong.size().y) * 0.5),
        &strong,
    );
    let badge = Rect::from_min_size(
        Pos2::new(
            row.right() - 16.0 - badge_w,
            y + 14.0 + (header_h - 24.0) * 0.5,
        ),
        Vec2::new(badge_w, 24.0),
    );
    let badge_fill = if on {
        p.accent
    } else {
        mix(p.text, p.surface, 0.06)
    };
    box_paint(
        ui,
        badge,
        7,
        badge_fill,
        if on { None } else { Some(p.border) },
    );
    draw_centered(ui, badge, &badge_label);
    draw(ui, Pos2::new(x + 16.0, y + 14.0 + header_h + 8.0), &small);
    if response.clicked() {
        actions.push(Action::SetRunThroughMenu(!on));
    }
    y += row_h;

    let card = Rect::from_min_max(frame.min, Pos2::new(frame.right(), y + 25.0));
    ui.painter().set(
        bg_slot,
        egui::Shape::Vec(vec![
            egui::Shape::rect_filled(card, egui::CornerRadius::same(18), p.surface),
            egui::Shape::rect_stroke(
                card,
                egui::CornerRadius::same(18),
                egui::Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            ),
        ]),
    );
    card.bottom()
}
