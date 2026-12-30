//! Screen rendering. Every screen reads `AppView` and pushes [`Action`]s; it
//! never touches the core or the network directly.

pub mod about;
pub mod applications;
mod checks;
pub mod gaming;
pub mod home;
pub mod mihomo;
pub mod modules;
pub(crate) mod motif;
pub mod notifications;
pub mod profiles;
pub mod routing;
pub mod servers;
pub mod settings;
pub mod statistics;
pub mod sync;
pub mod widgets_page;
pub mod zapret;

use eframe::egui::{self, Align, Layout, RichText, Ui};

use crate::model::{Action, AppView, Screen};
use crate::theme::display_family;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    match app.screen {
        Screen::Gaming => gaming::show(ui, app, actions),
        Screen::Home => home::show(ui, app, actions, now_millis),
        Screen::Widgets => widgets_page::show(ui, app, actions),
        Screen::Profiles => profiles::show(ui, app, actions),
        Screen::Servers => servers::show(ui, app, actions),
        Screen::Statistics => statistics::show(ui, app, actions),
        Screen::Zapret => zapret::show(ui, app, actions),
        Screen::Routing => routing::show(ui, app, actions),
        Screen::Modules => modules::show(ui, app, actions),
        Screen::Applications => applications::show(ui, app, actions),
        Screen::Notifications => notifications::show(ui, app, actions, now_millis),
        Screen::Sync => sync::show(ui, app, actions, now_millis),
        Screen::Settings => settings::show(ui, app, actions),
        Screen::About => about::show(ui, app, actions),
        Screen::Mihomo => mihomo::show(ui, app, actions),
    }
    home::server_picker(ui.ctx(), app, actions, now_millis);
}

pub fn page_header(ui: &mut Ui, app: &AppView, title: &str, subtitle: &str) {
    page_header_actions(ui, app, title, subtitle, |_| {});
}

/// Page title block: small eyebrow on utility pages, heavy title, muted
/// subtitle and an optional right-hand action row.
pub fn page_header_actions<R>(
    ui: &mut Ui,
    app: &AppView,
    title: &str,
    subtitle: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            if app.screen.is_utility() {
                ui.label(
                    RichText::new(app.lang.tr("ИНСТРУМЕНТЫ NIMBO", "NIMBO TOOLS"))
                        .size(10.5)
                        .strong()
                        .color(app.theme.palette.text_secondary)
                        .family(display_family()),
                );
                ui.add_space(6.0);
            }
            // React `.universal-page-heading`: h1 Manrope 28/650, line 35,
            // letter spacing -0.98; subtitle 13 px dim, 8 px below.
            let title_job = egui::text::LayoutJob::single_section(
                title.to_owned(),
                egui::TextFormat {
                    font_id: crate::theme::display(28.0, 650),
                    color: app.theme.palette.text,
                    extra_letter_spacing: -0.98,
                    line_height: Some(35.0),
                    ..Default::default()
                },
            );
            ui.label(title_job);
            if !subtitle.is_empty() {
                // item_spacing (8 px) already separates the subtitle.
                ui.label(
                    RichText::new(subtitle)
                        .font(crate::theme::sans(13.0, 400))
                        .color(app.theme.palette.text_secondary),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), add)
            .inner
    })
    .inner
}

pub fn backend_error(app: &mut AppView, error: String) {
    let text = if app.lang.is_ru() {
        friendly_error_ru(&error)
    } else {
        friendly_error_en(&error)
    };
    app.push_toast(text, crate::model::ToastKind::Error);
}

fn friendly_error_ru(code: &str) -> String {
    if code.contains("CONNECTION_CANCELLED") {
        return "Подключение отменено".into();
    }
    if code.contains("MIHOMO_FULL_PROFILE_REQUIRED") {
        return "Это полный профиль Mihomo — импортируйте его через «Подписки»".into();
    }
    if code.contains("AD_BLOCKING_REQUIRES_RULE_MODE") {
        return "Блокировка рекламы требует режим правил Mihomo".into();
    }
    if code.contains("STATE_WRITE_FAILED") {
        return "Не удалось сохранить настройки на диск".into();
    }
    if code.starts_with("HTTP") || code.contains("status") {
        return format!("Сервер подписки ответил ошибкой: {code}");
    }
    format!("Не удалось выполнить действие: {code}")
}

fn friendly_error_en(code: &str) -> String {
    if code.contains("CONNECTION_CANCELLED") {
        return "Connection cancelled".into();
    }
    if code.contains("MIHOMO_FULL_PROFILE_REQUIRED") {
        return "That is a full Mihomo profile — import it from Subscriptions".into();
    }
    if code.contains("AD_BLOCKING_REQUIRES_RULE_MODE") {
        return "Ad blocking needs Mihomo rule mode".into();
    }
    if code.contains("STATE_WRITE_FAILED") {
        return "Could not save settings to disk".into();
    }
    if code.starts_with("HTTP") || code.contains("status") {
        return format!("The subscription server returned an error: {code}");
    }
    format!("Action failed: {code}")
}

pub fn scroll_page<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    // Put the scrollbar in the outer page margin, clear of right-aligned controls.
    let width = ui.available_width();
    let gutter = (ui.clip_rect().right() - ui.max_rect().right()).clamp(0.0, 14.0);
    let mut bounds = ui.available_rect_before_wrap();
    bounds.max.x += gutter;
    let mut viewport = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
    viewport.spacing_mut().scroll.bar_width = 7.0;
    let result = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR
                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .show(&mut viewport, |ui| {
            ui.set_width(width);
            add(ui)
        });
    bounds.max.x -= gutter;
    ui.advance_cursor_after_rect(bounds);
    result.inner
}
