//! Notification centre: persisted history of updates, errors and activity.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2};

use crate::format;
use crate::model::{
    Action, AppView, NotificationKind, NotificationRow, NotifFilter,
};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "notifications", |ui| {
        page_header_actions(
            ui,
            app,
            lang.tr("Уведомления", "Notifications"),
            &format!(
                "{} {}",
                app.notifications.len(),
                lang.tr("событий в истории", "events in history")
            ),
            |ui| {
                if widgets::secondary_button(
                    ui,
                    &theme,
                    lang.tr("Очистить всё", "Clear all"),
                )
                .clicked()
                {
                    actions.push(Action::ClearNotifications);
                }
            },
        );
        ui.add_space(18.0);

        let width = ui.available_width();
        let gap = 14.0;
        let column = ((width - gap * 2.0) / 3.0).max(170.0);
        ui.horizontal_top(|ui| {
            for (kind, label) in [
                (NotificationKind::Ready, lang.tr("Готово", "Ready")),
                (NotificationKind::Error, lang.tr("Ошибки", "Errors")),
                (NotificationKind::Activity, lang.tr("Активность", "Activity")),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(column, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        widgets::stat_card(
                            ui,
                            &theme,
                            label,
                            &app.notification_count(kind).to_string(),
                        )
                    },
                );
                ui.add_space(gap);
            }
        });
        ui.add_space(14.0);

        let last = app.notifications.first().map(|row| row.at_ms).unwrap_or(0);
        if last > 0 {
            widgets::muted(
                ui,
                &theme,
                &format!(
                    "{}: {}",
                    lang.tr("Последнее", "Latest"),
                    relative(now_millis, last, lang)
                ),
            );
            ui.add_space(10.0);
        }

        filters_card(ui, app, actions);
        ui.add_space(14.0);

        let rows: Vec<NotificationRow> = app
            .notifications
            .iter()
            .filter(|row| app.notif_filter.matches(row.kind()))
            .cloned()
            .collect();
        widgets::card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                widgets::section_title(ui, &theme, lang.tr("Ранее", "Earlier"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::muted(ui, &theme, &rows.len().to_string());
                });
            });
            ui.add_space(4.0);
            if rows.is_empty() {
                widgets::empty_state(
                    ui,
                    &theme,
                    lang.tr("Событий пока нет", "No events yet"),
                    lang.tr(
                        "Здесь появятся обновления, ошибки и действия Nimbo.",
                        "Updates, errors and Nimbo actions will appear here.",
                    ),
                );
                return;
            }
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    widgets::divider(ui, &theme);
                }
                notification_row(ui, app, actions, row, now_millis);
            }
        });
        ui.add_space(12.0);
    });
}

fn filters_card(ui: &mut Ui, app: &mut AppView, _actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                widgets::paint_glyph(
                    ui.painter(),
                    rect.center(),
                    Glyph::Filter,
                    theme.palette.text_secondary,
                );
                ui.add_space(6.0);
                widgets::section_title(ui, &theme, lang.tr("Фильтры", "Filters"));
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                for filter in [
                    NotifFilter::All,
                    NotifFilter::Errors,
                    NotifFilter::Updates,
                    NotifFilter::Ready,
                    NotifFilter::Activity,
                ] {
                    let count = app
                        .notifications
                        .iter()
                        .filter(|row| filter.matches(row.kind()))
                        .count();
                    let selected = app.notif_filter == filter;
                    let text = format!("{} {count}", filter.label(lang));
                    let fill = if selected {
                        theme.palette.text
                    } else {
                        theme.palette.control
                    };
                    let color = if selected {
                        theme.palette.on(fill)
                    } else {
                        theme.palette.text_secondary
                    };
                    let button = egui::Button::new(RichText::new(text).size(12.5).color(color))
                        .fill(fill)
                        .stroke(Stroke::new(
                            1.0,
                            if selected {
                                Color32::TRANSPARENT
                            } else {
                                theme.palette.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(11))
                        .min_size(Vec2::new(0.0, 34.0));
                    if ui.add(button).clicked() {
                        app.notif_filter = filter;
                    }
                    ui.add_space(6.0);
                }
            });
        });
}

fn notification_row(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    row: &NotificationRow,
    now_millis: u64,
) {
    let theme = &app.theme;
    let kind = row.kind();
    let color = match kind {
        NotificationKind::Update => theme.palette.accent,
        NotificationKind::Ready => theme.palette.green,
        NotificationKind::Error => theme.palette.red,
        NotificationKind::Activity => theme.palette.text_secondary,
    };
    let label = kind.label(app.lang);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(11), theme.palette.control);
        paint_kind(ui.painter(), rect.center(), kind, color);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(label.to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(color)
                    .family(crate::theme::display_family()),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(&row.title)
                    .size(13.5)
                    .color(theme.palette.text),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::ghost_icon_button(
                ui,
                theme,
                Glyph::Trash,
                app.lang.tr("Удалить", "Remove"),
            )
            .clicked()
            {
                actions.push(Action::DismissNotification(row.seq));
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new(relative(now_millis, row.at_ms, app.lang))
                    .size(11.5)
                    .color(theme.palette.text_secondary),
            );
        });
    });
    ui.add_space(10.0);
}

fn relative(now_millis: u64, at_ms: u64, lang: crate::i18n::Lang) -> String {
    if at_ms == 0 {
        return "—".into();
    }
    if now_millis < at_ms {
        return format::epoch_date(at_ms as i64);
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

fn paint_kind(
    painter: &egui::Painter,
    center: egui::Pos2,
    kind: NotificationKind,
    color: Color32,
) {
    let stroke = Stroke::new(1.5, color);
    match kind {
        NotificationKind::Update | NotificationKind::Activity => {
            let radius = 6.0;
            let start = -std::f32::consts::FRAC_PI_2 + 0.7;
            let end = start + std::f32::consts::TAU * 0.8;
            let mut points = Vec::new();
            for step in 0..=20 {
                let angle = start + (end - start) * step as f32 / 20.0;
                points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
            }
            painter.add(egui::Shape::line(points, stroke));
            let tip = center + Vec2::new(start.cos(), start.sin()) * radius;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    tip + Vec2::new(2.6, 2.6),
                    tip + Vec2::new(-2.2, 2.2),
                    tip + Vec2::new(1.0, -2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        NotificationKind::Ready => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-5.5, 0.0),
                    center + Vec2::new(-1.5, 4.2),
                    center + Vec2::new(5.5, -4.5),
                ],
                Stroke::new(1.8, color),
            ));
        }
        NotificationKind::Error => {
            painter.circle_stroke(center, 6.0, stroke);
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -3.0),
                    center + Vec2::new(0.0, 1.2),
                ],
                stroke,
            );
            painter.circle_filled(center + Vec2::new(0.0, 3.8), 1.0, color);
        }
    }
}
