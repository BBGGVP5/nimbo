//! Per-app routing: choose apps that bypass or use the tunnel.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Sense, Stroke, Ui, Vec2};

use crate::model::{Action, AppRuleRow, AppView, AppsFilter, AppsSort, InstalledAppRow};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "applications", |ui| {
        page_header_actions(
            ui,
            app,
            lang.tr("Маршрутизация по приложениям", "Routing per app"),
            lang.tr(
                "Выберите приложения и сайты, для которых нужен отдельный маршрут.",
                "Pick apps and sites that need their own route.",
            ),
            |ui| {
                if widgets::primary_white_button(
                    ui,
                    &theme,
                    lang.tr("Добавить программу", "Add program"),
                )
                .clicked()
                {
                    actions.push(Action::PickApp);
                }
            },
        );
        ui.add_space(18.0);

        let width = ui.available_width();
        let gap = 14.0;
        let column = ((width - gap * 2.0) / 3.0).max(170.0);
        ui.horizontal_top(|ui| {
            for (label, value) in [
                (
                    lang.tr("Выбрано", "Selected"),
                    app.app_rules.iter().filter(|row| row.enabled).count().to_string(),
                ),
                (
                    lang.tr("В каталоге", "In catalog"),
                    app.installed_apps.len().to_string(),
                ),
                (lang.tr("Из подписок", "From subscriptions"), "0".to_owned()),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(column, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| widgets::stat_card(ui, &theme, label, &value),
                );
                ui.add_space(gap);
            }
        });
        ui.add_space(16.0);

        let left_width = (width * 0.64).max(360.0).min(width - 300.0);
        let right_width = (width - left_width - gap).max(260.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, 0.0),
                Layout::top_down(Align::Min),
                |ui| app_list(ui, app, actions),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(right_width, 0.0),
                Layout::top_down(Align::Min),
                |ui| run_through_card(ui, app, actions),
            );
        });
        ui.add_space(12.0);
    });
}

fn app_list(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    widgets::card(ui, &theme, |ui| {
        widgets::heading(ui, &theme, lang.tr("Приложения и сайты", "Apps and sites"));
        ui.add_space(14.0);

        let width = ui.available_width();
        ui.horizontal(|ui| {
            if mode_button(
                ui,
                &theme,
                lang.tr("В обход для выбранных", "Bypass for selected"),
                app.apps_bypass,
            ) {
                actions.push(Action::SetAppsMode(true));
            }
            ui.add_space(8.0);
            if mode_button(
                ui,
                &theme,
                lang.tr("Через VPN для выбранных", "Through VPN for selected"),
                !app.apps_bypass,
            ) {
                actions.push(Action::SetAppsMode(false));
            }
            let _ = width;
        });
        ui.add_space(8.0);
        widgets::muted(
            ui,
            &theme,
            if app.apps_bypass {
                lang.tr(
                    "Выбранные приложения будут идти напрямую, минуя VPN.",
                    "Selected apps will go directly, bypassing the VPN.",
                )
            } else {
                lang.tr(
                    "Выбранные приложения будут идти через VPN.",
                    "Selected apps will go through the VPN.",
                )
            },
        );
        ui.add_space(14.0);
        widgets::search_field(
            ui,
            &theme,
            &mut app.apps_query,
            lang.tr("Поиск приложений…", "Search apps…"),
        );
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if widgets::secondary_button(ui, &theme, lang.tr("Добавить своё", "Add custom")).clicked()
            {
                actions.push(Action::PickApp);
            }
            if widgets::secondary_button(ui, &theme, lang.tr("Из файла", "From file")).clicked() {
                actions.push(Action::ImportAppRules);
            }
            if widgets::secondary_button(ui, &theme, lang.tr("Экспорт", "Export")).clicked() {
                actions.push(Action::ExportAppRules);
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.horizontal_wrapped(|ui| {
                for filter in [
                    AppsFilter::All,
                    AppsFilter::Enabled,
                    AppsFilter::Disabled,
                    AppsFilter::FromSubscription,
                ] {
                    let selected = app.apps_filter == filter;
                    if filter_button(ui, &theme, filter.label(lang), selected) {
                        app.apps_filter = filter;
                    }
                    ui.add_space(4.0);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = app.apps_sort.label(lang).to_owned();
                if widgets::secondary_button(ui, &theme, &label).clicked() {
                    app.apps_sort = match app.apps_sort {
                        AppsSort::Default => AppsSort::Name,
                        AppsSort::Name => AppsSort::Default,
                    };
                }
            });
        });
        ui.add_space(12.0);

        let query = app.apps_query.trim().to_lowercase();
        let rules = app.app_rules.clone();
        let installed = app.installed_apps.clone();
        let mut visible_rules: Vec<&AppRuleRow> = rules
            .iter()
            .filter(|row| match app.apps_filter {
                AppsFilter::All => true,
                AppsFilter::Enabled => row.enabled,
                AppsFilter::Disabled => !row.enabled,
                AppsFilter::FromSubscription => false,
            })
            .filter(|row| query.is_empty() || row.name.to_lowercase().contains(&query))
            .collect();
        let mut visible_installed: Vec<&InstalledAppRow> = installed
            .iter()
            .filter(|row| {
                !rules
                    .iter()
                    .any(|rule| rule.path.eq_ignore_ascii_case(&row.path))
            })
            .filter(|row| {
                query.is_empty()
                    || row.name.to_lowercase().contains(&query)
                    || row.path.to_lowercase().contains(&query)
            })
            .take(40)
            .collect();
        if app.apps_sort == AppsSort::Name {
            visible_rules.sort_by_key(|row| row.name.to_lowercase());
            visible_installed.sort_by_key(|row| row.name.to_lowercase());
        }

        let selected = rules.iter().filter(|row| row.enabled).count();
        widgets::muted(
            ui,
            &theme,
            &format!(
                "{} {selected} {} {}",
                lang.tr("Выбрано", "Selected"),
                lang.tr("из", "of"),
                rules.len() + installed.len()
            ),
        );
        ui.add_space(8.0);
        widgets::divider(ui, &theme);

        if visible_rules.is_empty() && visible_installed.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                widgets::muted(
                    ui,
                    &theme,
                    lang.tr("Ничего не найдено", "Nothing found"),
                );
            });
            ui.add_space(20.0);
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("app-list")
            .max_height(460.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for rule in visible_rules {
                    rule_row(ui, app, actions, rule);
                }
                for row in visible_installed {
                    installed_row(ui, app, actions, row);
                }
            });
    });
}

fn rule_row(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, rule: &AppRuleRow) {
    let theme = &app.theme;
    let lang = app.lang;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        app_icon(ui, theme, &rule.name);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&rule.name)
                    .size(13.5)
                    .color(theme.palette.text),
            );
            ui.label(
                RichText::new(crate::format::shorten(&rule.path, 56))
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut enabled = rule.enabled;
            if widgets::switch(ui, theme, &mut enabled) {
                actions.push(Action::ToggleAppRule(rule.id.clone()));
            }
            ui.add_space(6.0);
            if widgets::ghost_icon_button(ui, theme, Glyph::Trash, lang.tr("Удалить", "Remove"))
                .clicked()
            {
                actions.push(Action::RemoveAppRule(rule.id.clone()));
            }
            ui.add_space(10.0);
            widgets::pill(
                ui,
                theme,
                if rule.proxy {
                    "VPN"
                } else {
                    lang.tr("Напрямую", "Direct")
                },
                if rule.proxy {
                    theme.palette.accent
                } else {
                    theme.palette.green
                },
            );
        });
    });
    ui.add_space(8.0);
    widgets::divider(ui, theme);
}

fn installed_row(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, row: &InstalledAppRow) {
    let theme = &app.theme;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        app_icon(ui, theme, &row.name);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&row.name)
                    .size(13.5)
                    .color(theme.palette.text),
            );
            ui.label(
                RichText::new(crate::format::shorten(&row.path, 56))
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::ghost_icon_button(ui, theme, Glyph::Plus, app.lang.tr("Добавить", "Add"))
                .clicked()
            {
                actions.push(Action::AddAppFromList(row.path.clone()));
            }
        });
    });
    ui.add_space(8.0);
    widgets::divider(ui, theme);
}

fn run_through_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let lang = app.lang;
    widgets::card(ui, theme, |ui| {
        widgets::heading(ui, theme, lang.tr("Запустить через Nimbo", "Run through Nimbo"));
        ui.add_space(8.0);
        widgets::muted(
            ui,
            theme,
            lang.tr(
                "Nimbo сначала применит правило VPN и только после готовности туннеля откроет программу.",
                "Nimbo applies the VPN rule first and opens the program once the tunnel is ready.",
            ),
        );
        ui.add_space(14.0);
        if widgets::secondary_button(ui, theme, lang.tr("Выбрать программу", "Choose a program"))
            .clicked()
        {
            actions.push(Action::PickApp);
        }
        ui.add_space(14.0);
        widgets::divider(ui, theme);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(lang.tr("Пункт в меню", "Context menu item"))
                        .size(13.5)
                        .color(theme.palette.text),
                );
                ui.label(
                    RichText::new(lang.tr(
                        "Добавляет «Запустить через Nimbo» в меню EXE-файлов Windows.",
                        "Adds “Run through Nimbo” to the Windows EXE menu.",
                    ))
                    .size(11.0)
                    .color(theme.palette.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut enabled = app.settings.run_through_menu;
                if widgets::switch(ui, theme, &mut enabled) {
                    actions.push(Action::SetRunThroughMenu(enabled));
                }
            });
        });
    });
}

fn mode_button(ui: &mut Ui, theme: &crate::theme::Theme, text: &str, selected: bool) -> bool {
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
    let width = (ui.available_width() - 8.0) / 2.0;
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(color))
            .fill(fill)
            .stroke(Stroke::new(
                1.0,
                if selected {
                    Color32::TRANSPARENT
                } else {
                    theme.palette.border
                },
            ))
            .corner_radius(CornerRadius::same(12))
            .min_size(Vec2::new(width.min(240.0), 38.0)),
    )
    .clicked()
}

fn filter_button(ui: &mut Ui, theme: &crate::theme::Theme, text: &str, selected: bool) -> bool {
    let fill = if selected {
        theme.palette.text
    } else {
        Color32::TRANSPARENT
    };
    let color = if selected {
        theme.palette.on(fill)
    } else {
        theme.palette.text_secondary
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(color))
            .fill(fill)
            .stroke(Stroke::new(1.0, theme.palette.border))
            .corner_radius(CornerRadius::same(11))
            .min_size(Vec2::new(0.0, 34.0)),
    )
    .clicked()
}

fn app_icon(ui: &mut Ui, theme: &crate::theme::Theme, name: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), theme.palette.control);
    let letter = name
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        egui::FontId::new(13.0, egui::FontFamily::Proportional),
        theme.palette.text,
    );
}
