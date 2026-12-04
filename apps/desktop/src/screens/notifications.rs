//! Notification centre: persisted history of updates, errors and activity.
//!
//! Mirrors React `pages/Notifications.tsx` with the Signal style
//! (`secondary.css`, `pages/notifications-polish.css`): secondary header,
//! three metrics, the "latest" note and one workspace surface holding the
//! filter chips and the history grouped by day.

use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};

use crate::model::{Action, AppView, NotifFilter, NotificationKind, NotificationRow};
use crate::screens::scroll_page;
use crate::theme::{display, sans, Theme};

const DAY_MS: u64 = 86_400_000;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    let theme = app.theme.clone();
    scroll_page(ui, "notifications", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        header(ui, app, &theme, actions);
        ui.add_space(14.0);
        metrics(ui, app, &theme);
        ui.add_space(14.0);
        if let Some(latest) = app.notifications.iter().map(|row| row.at_ms).max() {
            let text = format!(
                "{}: {}",
                app.lang.tr("Последнее", "Latest"),
                relative(now_millis, latest, app.lang)
            );
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 21.45), Sense::hover());
            line_text(
                ui,
                rect.left(),
                rect.top(),
                21.45,
                &text,
                sans(13.0, 400),
                theme.palette.text_secondary,
                0.0,
            );
            ui.add_space(14.0);
        }
        workspace(ui, app, &theme, actions, now_millis);
        ui.add_space(24.0);
    });
    if app.extras.confirm_clear_notifications {
        let lang = app.lang;
        let mut clear = false;
        let closed = crate::widgets::universal_dialog(
            ui.ctx(),
            "notif-clear-confirm",
            &theme,
            lang.tr("Очистить историю?", "Clear history?"),
            440.0,
            |ui, close| {
                crate::widgets::muted(
                    ui,
                    &theme,
                    lang.tr(
                        "Все сохранённые уведомления будут удалены.",
                        "All saved notifications will be deleted.",
                    ),
                );
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::primary_button(
                        ui,
                        &theme,
                        lang.tr("Очистить всё", "Clear all"),
                        true,
                    )
                    .clicked()
                    {
                        clear = true;
                        *close = true;
                    }
                    if crate::widgets::secondary_button(ui, &theme, lang.tr("Отмена", "Cancel"))
                        .clicked()
                    {
                        *close = true;
                    }
                });
            },
        );
        if clear {
            actions.push(Action::ClearNotifications);
            app.notif_filter = NotifFilter::All;
        }
        if closed {
            app.extras.confirm_clear_notifications = false;
        }
    }
}

/// `.secondary-header`: eyebrow, title, count; "Clear all" bottom-aligned on the right.
fn header(ui: &mut Ui, app: &mut AppView, theme: &Theme, _actions: &mut Vec<Action>) {
    let lang = app.lang;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 89.0), Sense::hover());
    let x = rect.left();
    line_text(
        ui,
        x,
        rect.top() + 1.0,
        14.5,
        &lang.tr("Инструменты Nimbo", "Nimbo tools").to_uppercase(),
        sans(10.0, 650),
        theme.palette.text_secondary,
        1.4,
    );
    line_text(
        ui,
        x,
        rect.top() + 25.0,
        35.0,
        lang.tr("Уведомления", "Notifications"),
        display(28.0, 650),
        theme.palette.text,
        -0.98,
    );
    let count = app.notifications.len();
    let subtitle = if count == 0 {
        lang.tr("Центр событий Nimbo", "Nimbo event center")
            .to_owned()
    } else if lang.is_ru() {
        format!(
            "{count} {} в истории",
            crate::i18n::ru_plural(count as u64, "событие", "события", "событий")
        )
    } else {
        format!(
            "{count} {} in history",
            if count == 1 { "event" } else { "events" }
        )
    };
    line_text(
        ui,
        x,
        rect.top() + 68.0,
        21.45,
        &subtitle,
        sans(13.0, 400),
        theme.palette.text_secondary,
        0.0,
    );

    if count > 0 {
        // `.btn`: card fill, border, radius 12, padding 10/16, 12 px / 600.
        let label = lang.tr("Очистить всё", "Clear all");
        let galley = ui
            .painter()
            .layout_no_wrap(label.into(), sans(12.0, 600), theme.palette.text);
        let size = Vec2::new(galley.size().x + 34.0, 44.0);
        let button = Rect::from_min_size(
            Pos2::new(rect.right() - size.x, rect.bottom() - size.y),
            size,
        );
        let response = ui.interact(button, ui.scope_id().with("notif-clear"), Sense::click());
        let fill = if response.hovered() {
            theme.palette.soft
        } else {
            theme.palette.surface_strong
        };
        ui.painter().rect(
            button,
            CornerRadius::same(12),
            fill,
            Stroke::new(1.0, theme.palette.border),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            button.center() - galley.size() / 2.0,
            galley,
            theme.palette.text,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            app.extras.confirm_clear_notifications = true;
        }
    }
}

/// `.secondary-metrics`: three `.secondary-metric` cards, gap 16.
fn metrics(ui: &mut Ui, app: &AppView, theme: &Theme) {
    let lang = app.lang;
    let width = ui.available_width();
    let gap = 16.0;
    let column = (width - gap * 2.0) / 3.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 108.0), Sense::hover());
    let activity = app.notification_count(NotificationKind::Update)
        + app.notification_count(NotificationKind::Activity);
    let cards = [
        (
            lang.tr("Готово", "Completed"),
            app.notification_count(NotificationKind::Ready),
        ),
        (
            lang.tr("Ошибки", "Errors"),
            app.notification_count(NotificationKind::Error),
        ),
        (lang.tr("Активность", "Activity"), activity),
    ];
    for (index, (label, value)) in cards.into_iter().enumerate() {
        let card = Rect::from_min_size(
            Pos2::new(rect.left() + index as f32 * (column + gap), rect.top()),
            Vec2::new(column, rect.height()),
        );
        ui.painter().rect(
            card,
            CornerRadius::same(18),
            theme.palette.surface,
            Stroke::new(1.0, theme.palette.border),
            StrokeKind::Inside,
        );
        let x = card.left() + 23.0;
        line_text(
            ui,
            x,
            card.top() + 23.0,
            17.4,
            label,
            sans(12.0, 400),
            theme.palette.text_secondary,
            0.0,
        );
        line_text(
            ui,
            x,
            card.top() + 50.4,
            34.21,
            &value.to_string(),
            sans(27.368, 600),
            theme.palette.text,
            -0.958,
        );
    }
}

/// `.notification-workspace`: filters + grouped history inside one surface (padding 20).
fn workspace(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    now_millis: u64,
) {
    let lang = app.lang;
    let frame = egui::Frame::new()
        .fill(theme.palette.surface)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(20));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        filters(ui, app, theme);
        ui.add_space(24.0);

        if app.notifications.is_empty() {
            state_panel(
                ui,
                theme,
                lang.tr("История чиста", "History is clear"),
                lang.tr(
                    "Обновления подписок, результаты пинга и важные события появятся здесь.",
                    "Subscription updates, ping results, and important events will appear here.",
                ),
            );
            return;
        }
        let rows: Vec<NotificationRow> = app
            .notifications
            .iter()
            .filter(|row| app.notif_filter.matches(row.kind()))
            .cloned()
            .collect();
        if rows.is_empty() {
            state_panel(
                ui,
                theme,
                lang.tr("Нет событий этого типа", "No events of this type"),
                lang.tr(
                    "Выберите другой фильтр, чтобы увидеть остальные события.",
                    "Pick another filter to see the other events.",
                ),
            );
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                if crate::widgets::secondary_button(
                    ui,
                    theme,
                    lang.tr("Сбросить фильтры", "Reset filters"),
                )
                .clicked()
                {
                    app.notif_filter = NotifFilter::All;
                }
            });
            return;
        }

        // Day groups follow the device time zone, like React.
        let local_now = crate::format::local_ms(now_millis as i64) as u64;
        let today_start = now_millis - local_now % DAY_MS;
        let yesterday_start = today_start.saturating_sub(DAY_MS);
        let groups = [
            (lang.tr("Сегодня", "Today"), today_start, u64::MAX),
            (lang.tr("Вчера", "Yesterday"), yesterday_start, today_start),
            (lang.tr("Ранее", "Earlier"), 0, yesterday_start),
        ];
        let mut first = true;
        for (label, from, to) in groups {
            let items: Vec<&NotificationRow> = rows
                .iter()
                .filter(|row| row.at_ms >= from && row.at_ms < to)
                .collect();
            if items.is_empty() {
                continue;
            }
            if !first {
                ui.add_space(14.0);
            }
            first = false;
            group_title(ui, theme, label, items.len());
            ui.add_space(7.0);
            for (index, row) in items.iter().enumerate() {
                history_item(
                    ui,
                    app,
                    theme,
                    actions,
                    row,
                    now_millis,
                    index + 1 == items.len(),
                );
            }
        }
    });
}

/// `.notification-filters`: label with the funnel icon, then the chip row.
fn filters(ui: &mut Ui, app: &mut AppView, theme: &Theme) {
    let lang = app.lang;
    let (label_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 15.0), Sense::hover());
    let icon = Rect::from_min_size(
        Pos2::new(label_rect.left() + 4.0, label_rect.top() + 1.0),
        Vec2::splat(14.0),
    );
    crate::icons::paint(ui, "9925515f", icon, theme.palette.text_secondary);
    line_text(
        ui,
        icon.right() + 8.0,
        label_rect.top(),
        14.5,
        &lang.tr("Фильтры", "Filters").to_uppercase(),
        sans(10.0, 850),
        theme.palette.text_secondary,
        0.8,
    );
    ui.add_space(9.0);

    let count = |filter: NotifFilter| {
        app.notifications
            .iter()
            .filter(|row| filter.matches(row.kind()))
            .count()
    };
    let chips = [
        NotifFilter::All,
        NotifFilter::Errors,
        NotifFilter::Updates,
        NotifFilter::Ready,
        NotifFilter::Activity,
    ]
    .map(|filter| (filter, filter.label(lang), count(filter)));

    let font = sans(11.5, 720);
    let max_x = ui.available_width();
    let origin = ui.cursor().min + Vec2::new(2.0, 1.0);
    let mut x = 0.0;
    let mut y = 0.0;
    let mut chosen = None;
    for (filter, label, n) in chips {
        let active = app.notif_filter == filter;
        let (fill, text, dim) = if active {
            (theme.palette.accent, on_primary(theme), on_primary(theme))
        } else {
            (
                theme.palette.surface_strong,
                theme.palette.text,
                theme.palette.text_secondary,
            )
        };
        let label_galley = ui
            .painter()
            .layout_no_wrap(label.into(), font.clone(), text);
        let count_galley = ui
            .painter()
            .layout_no_wrap(n.to_string(), font.clone(), dim);
        let width = 24.0 + label_galley.size().x + 7.0 + count_galley.size().x;
        if x > 0.0 && x + width > max_x - 4.0 {
            x = 0.0;
            y += 54.0;
        }
        let chip = Rect::from_min_size(origin + Vec2::new(x, y), Vec2::new(width, 44.0));
        let response = ui.interact(
            chip,
            ui.scope_id().with(("notif-filter", label)),
            Sense::click(),
        );
        let fill = if !active && response.hovered() {
            theme.palette.soft
        } else {
            fill
        };
        let stroke = if active {
            Stroke::NONE
        } else {
            Stroke::new(1.0, theme.palette.border)
        };
        ui.painter().rect(
            chip,
            CornerRadius::same(12),
            fill,
            stroke,
            StrokeKind::Inside,
        );
        let cy = chip.center().y;
        let lx = chip.left() + 12.0;
        ui.painter().galley(
            Pos2::new(lx, cy - label_galley.size().y / 2.0),
            label_galley.clone(),
            text,
        );
        ui.painter().galley(
            Pos2::new(
                lx + label_galley.size().x + 7.0,
                cy - count_galley.size().y / 2.0,
            ),
            count_galley,
            dim,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            chosen = Some(filter);
        }
        x += width + 10.0;
    }
    ui.allocate_exact_size(Vec2::new(max_x, y + 51.0), Sense::hover());
    if let Some(filter) = chosen {
        app.notif_filter = filter;
    }
}

/// `.notification-history-group-title`: LABEL ——— count.
fn group_title(ui: &mut Ui, theme: &Theme, label: &str, count: usize) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 15.0), Sense::hover());
    let color = theme.palette.text_secondary;
    let font = sans(10.0, 850);
    let left = line_text(
        ui,
        rect.left() + 4.0,
        rect.top(),
        14.5,
        &label.to_uppercase(),
        font.clone(),
        color,
        0.55,
    );
    let count_galley = ui
        .painter()
        .layout_job(spaced(&count.to_string(), font, color, 0.55));
    let count_x = rect.right() - 4.0 - count_galley.size().x;
    ui.painter().galley(
        Pos2::new(count_x, rect.center().y - count_galley.size().y / 2.0),
        count_galley,
        color,
    );
    let y = rect.top() + 7.5;
    ui.painter().line_segment(
        [
            Pos2::new(left.right() + 10.0, y),
            Pos2::new(count_x - 10.0, y),
        ],
        Stroke::new(1.0, theme.palette.border),
    );
}

/// `.notification-history-item`: icon · tone + message · time · delete (min height 76).
fn history_item(
    ui: &mut Ui,
    app: &AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    row: &NotificationRow,
    now_millis: u64,
    last: bool,
) {
    let lang = app.lang;
    let width = ui.available_width();
    let kind = row.kind();
    let (tone, color, icon_id, icon_fill) = match kind {
        NotificationKind::Error => (
            kind.label(lang),
            Color32::from_rgb(0xff, 0x7a, 0x7a),
            "78970f4f",
            None,
        ),
        NotificationKind::Ready => (
            kind.label(lang),
            Color32::from_rgb(0x5d, 0xd9, 0xa1),
            "notif-success",
            None,
        ),
        NotificationKind::Activity => (
            kind.label(lang),
            Color32::from_rgb(0xf5, 0xc0, 0x40),
            "notif-warning",
            None,
        ),
        NotificationKind::Update => (
            kind.label(lang),
            theme.palette.text_secondary,
            "notif-info",
            Some(theme.palette.surface_strong),
        ),
    };
    let time = relative(now_millis, row.at_ms, lang);
    let time_galley =
        ui.painter()
            .layout_no_wrap(time, sans(11.0, 400), theme.palette.text_secondary);
    // Columns: 16 | 36 | 14 | body | 14 | time | 16 | 44 | 16.
    let body_width =
        (width - 16.0 - 36.0 - 14.0 - 14.0 - time_galley.size().x - 16.0 - 44.0 - 16.0).max(120.0);
    let message = ui.painter().layout_job({
        let mut job = spaced(&row.title, sans(13.0, 400), theme.palette.text, 0.0);
        job.wrap.max_width = body_width;
        job
    });
    let lines = message.rows.len().max(1) as f32;
    let body_height = 15.0 + 2.0 + 19.5 * lines;
    let height = (body_height + 28.0).max(76.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.palette.surface_strong);
    }
    if !last {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), rect.bottom() - 0.5),
                Pos2::new(rect.right(), rect.bottom() - 0.5),
            ],
            Stroke::new(1.0, theme.palette.border),
        );
    }
    let cy = rect.center().y;
    let icon_box =
        Rect::from_center_size(Pos2::new(rect.left() + 16.0 + 18.0, cy), Vec2::splat(36.0));
    if let Some(fill) = icon_fill {
        ui.painter()
            .rect_filled(icon_box, CornerRadius::same(10), fill);
    }
    crate::icons::paint(
        ui,
        icon_id,
        Rect::from_center_size(icon_box.center(), Vec2::splat(20.0)),
        color,
    );

    let body_x = icon_box.right() + 14.0;
    let body_top = cy - body_height / 2.0;
    line_text(
        ui,
        body_x,
        body_top,
        14.5,
        &tone.to_uppercase(),
        sans(10.0, 550),
        theme.palette.text_secondary,
        0.4,
    );
    // 19.5 px lines: centre each egui row inside its CSS line box.
    let row_h = message.rows.first().map_or(19.5, |r| r.rect().height());
    ui.painter().galley(
        Pos2::new(body_x, body_top + 17.0 + (19.5 - row_h) / 2.0),
        message,
        theme.palette.text,
    );

    let delete =
        Rect::from_center_size(Pos2::new(rect.right() - 16.0 - 22.0, cy), Vec2::splat(44.0));
    let time_x = delete.left() - 16.0 - time_galley.size().x;
    ui.painter().galley(
        Pos2::new(time_x, cy - time_galley.size().y / 2.0),
        time_galley,
        theme.palette.text_secondary,
    );
    let delete_response = ui
        .interact(
            delete,
            ui.scope_id().with(("notif-delete", row.seq)),
            Sense::click(),
        )
        .on_hover_text(lang.tr("Скрыть уведомление", "Dismiss notification"));
    let icon_color = if delete_response.hovered() {
        theme.palette.text
    } else {
        theme.palette.text_secondary
    };
    crate::icons::paint(
        ui,
        "5432ed37",
        Rect::from_center_size(delete.center(), Vec2::splat(14.0)),
        icon_color,
    );
    if delete_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        actions.push(Action::DismissNotification(row.seq));
    }
}

/// `StatePanel`: centred title and hint.
fn state_panel(ui: &mut Ui, theme: &Theme, title: &str, detail: &str) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(sans(15.0, 650))
                .color(theme.palette.text),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(detail)
                .font(sans(13.0, 400))
                .color(theme.palette.text_secondary),
        );
    });
    ui.add_space(24.0);
}

fn on_primary(theme: &Theme) -> Color32 {
    if theme.dark {
        theme.palette.background
    } else {
        Color32::WHITE
    }
}

fn spaced(text: &str, font: FontId, color: Color32, spacing: f32) -> LayoutJob {
    LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    )
}

/// Paints one line of text vertically centred in a CSS line box; returns its rect.
#[allow(clippy::too_many_arguments)]
fn line_text(
    ui: &Ui,
    x: f32,
    top: f32,
    line_height: f32,
    text: &str,
    font: FontId,
    color: Color32,
    spacing: f32,
) -> Rect {
    let galley = ui.painter().layout_job(spaced(text, font, color, spacing));
    let pos = Pos2::new(x, top + (line_height - galley.size().y) / 2.0);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, color);
    rect
}

/// React `relativeTime`: just now / N min / N h / N d (≤ 7), then dd.mm.yy, hh:mm.
fn relative(now_millis: u64, at_ms: u64, lang: crate::i18n::Lang) -> String {
    if at_ms == 0 {
        return "—".into();
    }
    let minutes = now_millis.saturating_sub(at_ms) / 60_000;
    if minutes < 1 {
        return lang.tr("только что", "just now").into();
    }
    if minutes < 60 {
        return format!("{minutes} {}", lang.tr("мин назад", "min ago"));
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours} {}", lang.tr("ч назад", "h ago"));
    }
    let days = hours / 24;
    if days <= 7 {
        return format!("{days} {}", lang.tr("дн назад", "d ago"));
    }
    let date = crate::format::epoch_date(at_ms as i64);
    let short = format!("{}{}", &date[..6], &date[date.len() - 2..]);
    let minute_of_day = (crate::format::local_ms(at_ms as i64) as u64 % DAY_MS) / 60_000;
    format!(
        "{short}, {:02}:{:02}",
        minute_of_day / 60,
        minute_of_day % 60
    )
}
