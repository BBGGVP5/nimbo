use super::{
    alpha, block, btn, click, field_box, input, memory_flag, memory_string, round_icon_button,
    rules_section, set_memory_flag, set_memory_string, state_panel, surface, text_at, text_center,
    text_clipped, text_right, Ink, Txt,
};
use crate::i18n::Lang;
use crate::model::{normalize_rule_target, Action, AppView, ConnState, ConnectionRow, RuleAction};
use eframe::egui::{self, pos2, vec2, CornerRadius, Rect, Stroke, Ui};

const PANEL_GAP: f32 = 14.0;
const ROW_HEIGHT: f32 = 62.0;

pub(super) fn show(ui: &mut Ui, app: &AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let connected = app.status.state == ConnState::Connected;
    let header = block(ui, 44.0);
    text_at(
        ui,
        header.left_top(),
        lang.tr("Запросы", "Requests"),
        &Txt::display(28.0, 650, ink.text),
    );
    if round_icon_button(
        ui,
        ink,
        Rect::from_min_size(pos2(header.right() - 44.0, header.top()), vec2(44.0, 44.0)),
        "stats-connections-refresh",
        17.0,
        ink.text,
        connected,
        lang.tr("Обновить", "Refresh"),
    )
    .clicked()
        && connected
    {
        actions.push(Action::RefreshStats);
    }

    ui.add_space(12.0);
    let tabs = [
        lang.tr("Соединения", "Connections"),
        "DNS",
        lang.tr("Правила", "Rules"),
    ];
    let mut tab = memory_string(ui, "requests-tab")
        .parse::<usize>()
        .unwrap_or(0);
    let strip = block(ui, 42.0);
    let width = ((strip.width() - 12.0) / 3.0).min(134.0);
    for (index, label) in tabs.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(strip.left() + index as f32 * (width + 6.0), strip.top()),
            vec2(width, 42.0),
        );
        let response = btn(ui, ink, rect, label, tab == index, label).on_hover_text(label);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, tab == index, label)
        });
        if response.clicked() && tab != index {
            tab = index;
            set_memory_string(ui, "requests-tab", index.to_string());
            set_memory_flag(ui, "requests-inspector-open", false);
            set_memory_flag(ui, "requests-full-width", false);
        }
    }
    ui.add_space(12.0);
    if tab == 2 {
        rules_section(ui, app, ink, actions);
        return;
    }

    if tab == 1 {
        ui.label(
            egui::RichText::new(lang.tr(
                "Наблюдаемые соединения на портах 53 и 853",
                "Observed connections on ports 53 and 853",
            ))
            .color(ink.dim),
        );
    }
    if app.stats.connections_failed {
        ui.label(
            egui::RichText::new(lang.tr(
                "Не удалось обновить список. Показаны последние доступные данные.",
                "Refresh failed. Showing the last available sample.",
            ))
            .color(ink.dim),
        );
    }

    let wide = ui.available_width() >= 700.0;
    let mut inspector_open = memory_flag(ui, "requests-inspector-open", false);
    let mut filter = memory_string(ui, "requests-filter");
    let field = block(ui, 40.0);
    field_box(ui, ink, field);
    let (query, _) = input(
        ui,
        ink,
        field,
        "requests-query",
        lang.tr(
            "Поиск по адресу, процессу или правилу",
            "Search address, process, or rule",
        ),
        13.0,
        12.0,
    );
    let query = query.trim().to_lowercase();

    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            ("", lang.tr("Все", "All")),
            ("active", lang.tr("Активные", "Active")),
            ("recent", lang.tr("Завершённые", "Ended")),
        ] {
            if filter_button(ui, ink, filter == value, label) {
                filter = value.to_owned();
                set_memory_string(ui, "requests-filter", filter.clone());
            }
        }
    });

    let mut rows: Vec<_> = app
        .stats
        .connections
        .iter()
        .chain(&app.stats.recent_connections)
        .filter(|row| connected && (tab != 1 || row.is_dns_connection()))
        .filter(|row| match filter.as_str() {
            "active" => row.disappeared_ms.is_none(),
            "recent" => row.disappeared_ms.is_some(),
            _ => true,
        })
        .filter(|row| {
            query.is_empty()
                || [
                    row.destination.as_str(),
                    &row.source,
                    &row.remote_address,
                    &row.process,
                    row.process_path.as_deref().unwrap_or_default(),
                    &row.rule,
                    &row.route,
                    row.server_name.as_deref().unwrap_or_default(),
                    &row.protocol,
                    &row.state,
                ]
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.first_seen_ms));
    let count = format!("{} · {}", rows.len(), lang.tr("в списке", "shown"));
    let update = app
        .stats
        .connections_updated_ms
        .filter(|_| connected)
        .map(|ms| format!("{} {}", lang.tr("Снимок", "Sample"), clock(ms)));
    let summary = block(ui, 24.0);
    let meta = Txt::mono(11.0, ink.dim);
    text_at(ui, summary.left_top(), &count, &meta);
    if let Some(update) = update {
        text_right(ui, summary.right(), summary.top(), &update, &meta);
    }

    let mut selection = memory_string(ui, "requests-selection");
    let mut selected = rows.iter().copied().find(|row| row_key(row) == selection);
    if selected.is_none() {
        selection.clear();
        inspector_open = false;
        if wide {
            selected = rows.first().copied();
            if let Some(row) = selected {
                selection = row_key(row);
            }
        }
        set_memory_string(ui, "requests-selection", selection.clone());
        set_memory_flag(ui, "requests-inspector-open", false);
    }

    let visible_height = ui.clip_rect().bottom() - ui.cursor().top() - 18.0;
    let area = block(ui, visible_height.clamp(370.0, 1200.0));
    let expanded = wide && selected.is_some() && memory_flag(ui, "requests-full-width", false);
    let (list_rect, detail_rect) = if wide && !expanded {
        let split = splitter(ui, area, ink, lang);
        (
            Rect::from_min_max(area.min, pos2(split, area.bottom())),
            Rect::from_min_max(pos2(split + PANEL_GAP, area.top()), area.max),
        )
    } else {
        (area, area)
    };

    let show_compact_details = inspector_open;
    if !expanded && (wide || !show_compact_details) {
        surface(ui, ink, list_rect, 18);
        let rect = list_rect.shrink(8.0);
        if rows.is_empty() {
            let (title, detail) = if !cfg!(windows) {
                (
                    lang.tr(
                        "Список доступен на Windows",
                        "Connection list is available on Windows",
                    ),
                    None,
                )
            } else if !connected {
                (
                    lang.tr("VPN отключён", "VPN is disconnected"),
                    Some(lang.tr(
                        "Подключитесь, чтобы просматривать соединения.",
                        "Connect to view connections.",
                    )),
                )
            } else if !filter.is_empty() || !query.is_empty() {
                (lang.tr("Нет совпадений", "No matches"), None)
            } else if tab == 1 {
                (
                    lang.tr("DNS-соединений пока нет", "No DNS connections yet"),
                    None,
                )
            } else if app.stats.connections_updated_ms.is_none() && !app.stats.connections_failed {
                (
                    lang.tr("Ожидаем первый снимок", "Waiting for the first sample"),
                    None,
                )
            } else {
                (lang.tr("Соединений пока нет", "No connections yet"), None)
            };
            state_panel(ui, ink, rect, 180.0, "—", title, detail);
        } else {
            let mut list = panel_ui(ui, rect, "requests-list-pane");
            list.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical()
                .id_salt(("requests-list", tab))
                .max_height(rect.height())
                .auto_shrink([false, false])
                .show_rows(&mut list, ROW_HEIGHT, rows.len(), |ui, range| {
                    for row in &rows[range] {
                        let key = row_key(row);
                        if request_row(ui, ink, lang, row, key == selection) {
                            selection = key;
                            selected = Some(row);
                            set_memory_string(ui, "requests-selection", selection.clone());
                            set_memory_flag(ui, "requests-inspector-open", true);
                        }
                    }
                });
        }
    }
    // On a narrow window the list click opens the inspector on the next frame.
    if wide || show_compact_details {
        surface(ui, ink, detail_rect, 18);
        let mut rect = detail_rect.shrink(16.0);
        if wide && selected.is_some() {
            let label = if expanded {
                lang.tr("Показать список", "Show list")
            } else {
                lang.tr("Развернуть сведения", "Expand details")
            };
            let mut controls = panel_ui(
                ui,
                Rect::from_min_size(rect.left_top(), vec2(rect.width(), 34.0)),
                "requests-pane-controls",
            );
            controls.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::expand_button(ui, &app.theme, expanded, label).clicked() {
                    set_memory_flag(ui, "requests-full-width", !expanded);
                }
                let text =
                    ui.painter()
                        .layout_no_wrap(label.to_string(), super::sans(12.0, 400), ink.dim);
                let (bounds, response) =
                    ui.allocate_exact_size(vec2(text.size().x, 34.0), egui::Sense::click());
                ui.painter()
                    .galley(bounds.center() - text.size() / 2.0, text, ink.dim);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    set_memory_flag(ui, "requests-full-width", !expanded);
                }
            });
            rect.min.y += 39.0;
        }
        let mut detail = panel_ui(ui, rect, "requests-detail-pane");
        egui::ScrollArea::vertical()
            .id_salt(("requests-detail", &selection))
            .max_height(rect.height())
            .auto_shrink([false, false])
            .show(&mut detail, |ui| {
                ui.set_width(ui.available_width());
                if let Some(row) = selected {
                    inspector(ui, ink, lang, row, wide, actions);
                } else {
                    let empty = block(ui, 180.0);
                    state_panel(
                        ui,
                        ink,
                        empty,
                        180.0,
                        "—",
                        lang.tr("Выберите соединение", "Select a connection"),
                        None,
                    );
                }
            });
    }
}

fn splitter(ui: &mut Ui, area: Rect, ink: &Ink, lang: Lang) -> f32 {
    let id = egui::Id::unique("requests-list-fraction");
    let available = area.width() - PANEL_GAP;
    let clamp = |w: f32| w.clamp(250.0, available - 340.0);
    let ratio = ui.data_mut(|d| *d.get_persisted_mut_or(id, 0.41_f32));
    let mut width = clamp(available * ratio);
    let hit = Rect::from_min_size(
        pos2(area.left() + width, area.top()),
        vec2(PANEL_GAP, area.height()),
    );
    let response = ui
        .interact(hit, id, egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text(lang.tr(
            "Потяните для изменения ширины. Двойной щелчок сбросит размер.",
            "Drag to resize. Double-click to reset.",
        ));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Splitter,
            true,
            lang.tr("Ширина списка", "List width"),
        )
    });
    if response.double_clicked() {
        width = clamp(available * 0.41);
        ui.data_mut(|d| d.insert_persisted(id, 0.41_f32));
    } else if response.dragged() {
        width = clamp(width + response.drag_delta().x);
        ui.data_mut(|d| d.insert_persisted(id, width / available));
    }
    let split = area.left() + width;
    let grip = Rect::from_center_size(
        pos2(split + PANEL_GAP / 2.0, area.center().y),
        vec2(4.0, 46.0),
    );
    ui.painter().rect_filled(
        grip,
        CornerRadius::same(2),
        if response.dragged() || response.hovered() {
            ink.accent
        } else {
            ink.strong
        },
    );
    split
}

fn panel_ui(ui: &mut Ui, rect: Rect, id: &str) -> Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_width(rect.width());
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child
}

fn filter_button(ui: &mut Ui, ink: &Ink, selected: bool, label: &str) -> bool {
    let text = egui::RichText::new(label).color(if selected { ink.on_accent } else { ink.text });
    let button = egui::Button::selectable(selected, text);
    ui.add(if selected {
        button.fill(ink.accent)
    } else {
        button
    })
    .on_hover_text(label)
    .clicked()
}

fn row_key(row: &ConnectionRow) -> String {
    format!("{}:{}:{}", row.protocol, row.first_seen_ms, row.id)
}

fn route(row: &ConnectionRow, lang: Lang) -> &'static str {
    match row.route.as_str() {
        "proxy" => "VPN",
        "direct" => "DIRECT",
        "block" => lang.tr("БЛОК", "BLOCK"),
        _ => lang.tr("Неизвестно", "Unknown"),
    }
}

fn clock(ms: u64) -> String {
    let secs = crate::format::local_ms(ms as i64)
        .div_euclid(1000)
        .rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

fn request_row(ui: &mut Ui, ink: &Ink, lang: Lang, row: &ConnectionRow, selected: bool) -> bool {
    let rect = block(ui, ROW_HEIGHT);
    let response = click(ui, rect, ("request", row_key(row)));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &row.destination)
    });
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(10),
            alpha(ink.accent, if selected { 0.14 } else { 0.07 }),
        );
    }
    let marker = Rect::from_min_size(rect.left_top() + vec2(8.0, 11.0), vec2(40.0, 40.0));
    ui.painter()
        .rect_filled(marker, CornerRadius::same(10), alpha(ink.accent, 0.12));
    let small = Txt::mono(10.0, ink.dim);
    text_center(
        ui,
        marker.center().x,
        marker.top() + 11.0,
        &row.protocol.to_uppercase(),
        &small,
    );
    if row.disappeared_ms.is_none() {
        ui.painter()
            .circle_filled(marker.right_bottom() - vec2(1.0, 1.0), 4.0, ink.accent);
    }
    let text_left = marker.right() + 10.0;
    let time = if row.last_seen_ms > 0 {
        clock(row.last_seen_ms)
    } else {
        String::new()
    };
    text_right(ui, rect.right() - 8.0, rect.top() + 11.0, &time, &small);
    text_clipped(
        ui,
        pos2(text_left, rect.top() + 8.0),
        rect.right() - text_left - 74.0,
        &row.destination,
        &Txt::mono(13.0, ink.text),
    );
    text_clipped(
        ui,
        pos2(text_left, rect.top() + 32.0),
        rect.right() - text_left - 8.0,
        &format!("{}  ·  {}", route(row, lang), row.display_process()),
        &Txt::sans(12.0, 500, ink.dim),
    );
    ui.painter().hline(
        (text_left)..=(rect.right() - 8.0),
        rect.bottom() - 1.0,
        Stroke::new(1.0, alpha(ink.text, 0.08)),
    );
    let activated = response.clicked();
    response.on_hover_text(&row.destination);
    activated
}

fn inspector(
    ui: &mut Ui,
    ink: &Ink,
    lang: Lang,
    row: &ConnectionRow,
    wide: bool,
    actions: &mut Vec<Action>,
) {
    if !wide && ui.button(lang.tr("← К списку", "← Back to list")).clicked() {
        set_memory_flag(ui, "requests-inspector-open", false);
    }
    ui.label(
        egui::RichText::new(&row.destination)
            .font(super::display(21.0, 650))
            .color(ink.text),
    );
    let live = if row.disappeared_ms.is_none() {
        lang.tr("Активное", "Active")
    } else {
        lang.tr("Завершено", "Ended")
    };
    ui.label(
        egui::RichText::new(format!(
            "{}  ·  {}  ·  {live}",
            row.protocol.to_uppercase(),
            route(row, lang)
        ))
        .color(ink.dim),
    );
    ui.add_space(8.0);
    let mut details = memory_flag(ui, "requests-details", false);
    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            (false, lang.tr("Хронология", "Timeline")),
            (true, lang.tr("Сведения", "Details")),
        ] {
            if filter_button(ui, ink, details == value, label) {
                details = value;
                set_memory_flag(ui, "requests-details", details);
            }
        }
    });
    ui.add_space(8.0);

    if details {
        for (label, value) in [
            (
                lang.tr("Назначение", "Destination"),
                row.destination.as_str(),
            ),
            (lang.tr("Источник", "Source"), &row.source),
            (lang.tr("Процесс", "Process"), &row.process),
            (
                lang.tr("Путь к приложению", "Application path"),
                row.process_path.as_deref().unwrap_or_default(),
            ),
            (
                lang.tr("Сервер VPN", "VPN server"),
                row.server_name.as_deref().unwrap_or_default(),
            ),
            (lang.tr("Состояние сокета", "Socket state"), &row.state),
        ] {
            if !value.trim().is_empty() {
                ui.label(egui::RichText::new(label).color(ink.dim));
                ui.add(
                    egui::Label::new(egui::RichText::new(value).color(ink.text))
                        .wrap()
                        .selectable(true),
                );
                ui.add_space(4.0);
            }
        }
    } else {
        let rule = if row.rule.is_empty() {
            lang.tr("Правило не определено", "No rule identified")
        } else {
            &row.rule
        };
        let events = [
            (
                lang.tr("Оценка маршрута", "Estimated route"),
                format!("{rule}  →  {}", route(row, lang)),
                None,
            ),
            (
                lang.tr("Впервые замечено", "First observed"),
                row.source.clone(),
                Some(row.first_seen_ms),
            ),
            (
                if row.disappeared_ms.is_some() {
                    lang.tr("Пропало из списка", "No longer observed")
                } else {
                    lang.tr("Последний снимок", "Last observed")
                },
                row.state.clone(),
                Some(row.disappeared_ms.unwrap_or(row.last_seen_ms)),
            ),
        ];
        for (index, (title, value, time)) in events.into_iter().enumerate() {
            let rect = block(ui, 55.0);
            let marker = rect.left_top() + vec2(10.0, 12.0);
            if index < 2 {
                ui.painter().line_segment(
                    [marker, marker + vec2(0.0, 59.0)],
                    Stroke::new(1.0, ink.strong),
                );
            }
            ui.painter()
                .circle_filled(marker, 4.5, if index == 2 { ink.accent } else { ink.dim });
            let text_x = marker.x + 14.0;
            if let Some(time) = time.filter(|ms| *ms > 0) {
                text_right(
                    ui,
                    rect.right(),
                    rect.top() + 2.0,
                    &clock(time),
                    &Txt::mono(11.0, ink.dim),
                );
            }
            text_clipped(
                ui,
                pos2(text_x, rect.top()),
                rect.right() - text_x - 76.0,
                title,
                &Txt::sans(13.0, 650, ink.text),
            );
            text_clipped(
                ui,
                pos2(text_x, rect.top() + 23.0),
                rect.right() - text_x,
                &value,
                &Txt::sans(12.0, 450, ink.dim),
            );
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if let Some(path) = row
            .process_path
            .as_deref()
            .filter(|path| !path.trim().is_empty())
        {
            for (vpn, label) in [
                (true, lang.tr("VPN для приложения", "App via VPN")),
                (false, lang.tr("Приложение напрямую", "App direct")),
            ] {
                if ui.button(label).clicked() {
                    actions.push(Action::RouteProcess(
                        path.to_owned(),
                        row.display_process(),
                        vpn,
                    ));
                }
            }
        }
        if row.remote_port != 0
            && normalize_rule_target(&row.remote_address).is_some()
            && ui
                .button(lang.tr("Блокировать адрес", "Block address"))
                .clicked()
        {
            actions.push(Action::RouteTarget(
                row.remote_address.clone(),
                Some(RuleAction::Block),
            ));
        }
        if ui
            .button(lang.tr("Копировать адрес", "Copy address"))
            .clicked()
        {
            ui.ctx().copy_text(row.destination.clone());
        }
    });
}
