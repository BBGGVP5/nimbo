//! Screen rendering. Every screen reads `AppView` and pushes [`Action`]s; it
//! never touches the core or the network directly.

pub mod about;
pub mod home;
pub mod servers;
pub mod settings;
pub mod subscriptions;

use eframe::egui::{self, Align, Layout, RichText, Ui};

use crate::model::{Action, AppView, Screen};
use crate::theme::display_family;
use crate::widgets;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    match app.screen {
        Screen::Home => home::show(ui, app, actions, now_millis),
        Screen::Servers => servers::show(ui, app, actions),
        Screen::Subscriptions => subscriptions::show(ui, app, actions),
        Screen::Settings => settings::show(ui, app, actions),
        Screen::About => about::show(ui, app, actions),
    }
}

pub fn page_header(ui: &mut Ui, app: &AppView, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(26.0)
                    .color(app.theme.palette.text)
                    .family(display_family()),
            );
            if !subtitle.is_empty() {
                ui.label(
                    RichText::new(subtitle)
                        .size(12.5)
                        .color(app.theme.palette.text_secondary),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            status_pill(ui, app);
        });
    });
}

pub fn status_pill(ui: &mut Ui, app: &AppView) {
    let color = match app.status.state {
        crate::model::ConnState::Connected => app.theme.palette.green,
        crate::model::ConnState::Connecting => app.theme.palette.amber,
        crate::model::ConnState::Error => app.theme.palette.red,
        crate::model::ConnState::Disconnected => app.theme.palette.text_secondary,
    };
    ui.horizontal(|ui| {
        widgets::dot(ui, color);
        ui.label(
            RichText::new(app.status.state_label(app.lang))
                .size(12.0)
                .color(color),
        );
    });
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

pub fn scroll_page<R>(
    ui: &mut Ui,
    id: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}
