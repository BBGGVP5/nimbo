//! Mihomo (React `/mihomo`, `MihomoProfiles.tsx` + `mihomo-profiles.css`):
//! back link, "Mihomo" heading, connection-modes notice, the full-YAML import
//! panel and the profiles panel.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::model::{Action, AppView, Screen};
use crate::screens::profiles::{alpha, centered_text, hline, layout, put, text, text_input};
use crate::screens::scroll_page;
use crate::theme::{self, Theme};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "mihomo", |ui| body(ui, app, actions));
}

fn body(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let x0 = ui.min_rect().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    let body_font = theme::sans(13.0, 400);

    // `.settings-action` back link (inline box, 10 px above the page top).
    let link_label = format!(
        "← {}",
        lang.tr("Настройки подключения", "Connection settings")
    );
    let galley = layout(
        ui,
        &link_label,
        theme::sans(13.0, 500),
        p.text,
        -0.13,
        f32::INFINITY,
    );
    let link = Rect::from_min_size(
        Pos2::new(x0, top - 10.0),
        Vec2::new((galley.size().x + 30.0).round(), 38.0),
    );
    let link_response = ui
        .interact(link, ui.scope_id().with("mihomo-back"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let link_stroke = if link_response.hovered() {
        p.accent
    } else {
        theme::border_strong(&theme)
    };
    // The link pokes 10 px above the scroll viewport (blank space under the
    // workspace bar), like the browser's inline box.
    let clip = ui.clip_rect();
    let painter = egui::Painter::new(
        ui.ctx().clone(),
        ui.layer_id(),
        Rect::from_min_max(Pos2::new(clip.left(), clip.top() - 10.0), clip.max),
    );
    painter.rect(
        link,
        CornerRadius::same(12),
        p.surface_strong,
        Stroke::new(1.0, link_stroke),
        StrokeKind::Inside,
    );
    let size = galley.size();
    painter.galley(
        Pos2::new(
            link.left() + 15.0,
            link.top() + 9.5 + (18.85 - size.y) / 2.0,
        ),
        galley,
        p.text,
    );
    if link_response.clicked() {
        actions.push(Action::Navigate(Screen::Settings));
    }

    text(
        ui,
        x0,
        top + 43.0,
        55.1,
        "Mihomo",
        theme::display(38.0, 400),
        p.text,
        -0.836,
        width,
    );
    text(
        ui,
        x0,
        top + 106.0,
        20.8,
        lang.tr("Полные YAML-профили", "Complete YAML profiles"),
        body_font.clone(),
        p.text_secondary,
        0.0,
        width,
    );

    // `.mihomo-notice`: 3 px accent rule, collapsible "connection modes".
    let notice_top = top + 155.0;
    let modes_id = egui::Id::unique("mihomo-modes-open");
    let modes_open = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_default::<bool>(modes_id));
    let inner_x = x0 + 19.0;
    let inner_w = width - 35.0;
    let summary = Rect::from_min_size(
        Pos2::new(inner_x, notice_top + 8.0),
        Vec2::new(inner_w, 44.0),
    );
    if summary_row(
        ui,
        "mihomo-modes",
        summary,
        lang.tr("Режимы подключения", "Connection modes"),
        modes_open,
        &theme,
        20.8,
    )
    .clicked()
    {
        ui.ctx().data_mut(|d| d.insert_temp(modes_id, !modes_open));
    }
    let mut notice_bottom = summary.bottom() + 8.0;
    if modes_open {
        let modes = lang.tr(
            "Windows и Linux: TUN через проверенный системный помощник. Windows поддерживает System Proxy и Both, а с новым помощником — внешний Kill Switch для TUN/Both. Защита сохраняется при сбое и закрытии приложения. Правила записываются для загрузки Windows; после перезапуска нужен явный сброс перед новым подключением. Настройки подключения не меняются автоматически.",
            "Windows and Linux: TUN through the verified system helper. Windows supports System Proxy and Both; the updated helper provides external Kill Switch for TUN/Both. Protection survives failure and app exit. Windows boot protection is registered; after a restart, explicitly reset before reconnecting. Connection settings are never changed automatically.",
        );
        let rect = paragraph(ui, inner_x, summary.bottom() + 8.0, inner_w, modes, &theme);
        notice_bottom = rect.bottom() + 8.0 + 8.0;
    }
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(x0, notice_top),
            Pos2::new(x0 + 3.0, notice_bottom),
        ),
        CornerRadius::ZERO,
        p.accent,
    );
    let mut y = notice_bottom + 20.0;

    if let Some(error) = app.mihomo.error.clone() {
        let rect = paragraph_colored(ui, x0, y - 12.0, width, &error, p.red);
        y = rect.bottom() + 8.0 + 20.0;
    }

    // `.mihomo-actions`: prepare the TUN helper when a profile is not validated.
    if app.mihomo.loaded && app.mihomo.profiles.iter().any(|profile| !profile.validated) {
        let label = lang.tr("Подготовить Mihomo TUN", "Prepare Mihomo TUN");
        let button = plain_button(
            ui,
            "mihomo-prepare",
            x0,
            y,
            label,
            &theme,
            !app.mihomo.busy && !app.mihomo.profiles.iter().any(|profile| profile.active),
        );
        if button.clicked() {
            actions.push(Action::PrepareMihomoTun);
        }
        text(
            ui,
            button.rect.right() + 10.0,
            y + 13.0,
            17.4,
            lang.tr(
                "Потребуется системное подтверждение",
                "System authorization is required",
            ),
            theme::sans(12.0, 400),
            p.text_secondary,
            0.0,
            width,
        );
        y += 44.0 + 20.0;
    }

    y = import_panel(ui, app, actions, x0, y, width) + 20.0;
    if let Some(msg) = app.extras.mihomo_message.clone() {
        let rect = paragraph_colored(ui, x0, y - 6.0, width, &msg, p.text_secondary);
        y = rect.bottom() + 16.0;
    }
    y = profiles_panel(ui, app, actions, x0, y, width);

    if app.mihomo.busy {
        y = paragraph(
            ui,
            x0,
            y + 20.0,
            width,
            lang.tr("Операция выполняется…", "Working…"),
            &theme,
        )
        .bottom();
    }
    ui.allocate_rect(
        Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, y + 24.0)),
        Sense::hover(),
    );
}

fn import_panel(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    x0: f32,
    top: f32,
    width: f32,
) -> f32 {
    let theme = app.theme.clone();
    let p = theme.palette;
    let lang = app.lang;
    let ix = x0 + 25.0;
    let iw = width - 50.0;
    let details_id = egui::Id::unique("mihomo-import-details-open");
    let details_open = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_default::<bool>(details_id));
    let bottom = top
        + if details_open {
            374.0 + 188.0 + 20.0
        } else {
            374.0
        };
    panel(
        ui,
        Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, bottom)),
        &theme,
    );

    text(
        ui,
        ix,
        top + 25.0,
        29.0,
        lang.tr("Импорт полного YAML", "Import complete YAML"),
        theme::display(20.0, 400),
        p.text,
        -0.44,
        iw,
    );
    text(
        ui,
        ix,
        top + 62.0,
        20.8,
        lang.tr(
            "Файл, ссылка или текст, до 4 МиБ. Группы и правила сохраняются.",
            "File, URL or text, up to 4 MiB. Groups and rules are preserved.",
        ),
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        iw,
    );

    let enabled = !app.mihomo.busy;
    label(
        ui,
        ix,
        top + 98.0,
        lang.tr("Название профиля", "Profile name"),
        &theme,
    );
    input(
        ui,
        Rect::from_min_size(Pos2::new(ix, top + 124.0), Vec2::new(iw, 44.0)),
        &mut app.mihomo_name,
        "",
        &theme,
        enabled,
    );

    let button_w = 144.0;
    label(
        ui,
        ix,
        top + 184.0,
        lang.tr("Ссылка на полный YAML", "Complete YAML URL"),
        &theme,
    );
    input(
        ui,
        Rect::from_min_size(
            Pos2::new(ix, top + 209.0),
            Vec2::new(iw - 12.0 - button_w, 44.0),
        ),
        &mut app.mihomo.url,
        "https://…",
        &theme,
        enabled,
    );
    let ready = enabled && !app.mihomo.url.trim().is_empty();
    let download = lang.tr("Загрузить профиль", "Download profile");
    let button = plain_button(
        ui,
        "mihomo-import-url",
        ix + iw - button_w,
        top + 209.0,
        download,
        &theme,
        ready,
    );
    if button.clicked() {
        actions.push(Action::ImportMihomoUrl(app.mihomo.url.trim().to_owned()));
    }
    text(ui, ix, top + 261.0, 20.8, lang.tr("Загрузка один раз, до 20 секунд. Ссылка не сохраняется; это не автообновляемая подписка.", "One-time download, up to 20 seconds. The URL is not stored; this is not an automatically refreshed subscription."), theme::sans(13.0, 400), p.text_secondary, 0.0, iw);

    hline(ui, ix, ix + iw, top + 298.0, p.border);
    let summary = Rect::from_min_size(Pos2::new(ix, top + 305.0), Vec2::new(iw, 44.0));
    if summary_row(
        ui,
        "mihomo-import-details",
        summary,
        lang.tr("Импорт из файла или текста", "Import from file or text"),
        details_open,
        &theme,
        18.85,
    )
    .clicked()
    {
        ui.ctx()
            .data_mut(|d| d.insert_temp(details_id, !details_open));
    }
    if details_open {
        label(
            ui,
            ix,
            top + 369.0,
            lang.tr("YAML-файл", "YAML file"),
            &theme,
        );
        let pick = plain_button(
            ui,
            "mihomo-import-file",
            ix,
            top + 394.0,
            lang.tr("Выбрать файл…", "Choose file…"),
            &theme,
            enabled,
        );
        if pick.clicked() {
            actions.push(Action::ImportMihomoFile);
        }
        let text_area = Rect::from_min_size(Pos2::new(ix, top + 450.0), Vec2::new(iw, 64.0));
        ui.painter().rect(
            text_area,
            CornerRadius::same(10),
            p.surface_strong,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        ui.put(
            text_area.shrink2(Vec2::new(12.0, 6.0)),
            egui::TextEdit::multiline(&mut app.extras.mihomo_source)
                .frame(egui::Frame::NONE)
                .font(FontId::new(12.0, egui::FontFamily::Monospace))
                .text_color(p.text)
                .hint_text(
                    egui::RichText::new(lang.tr(
                        "Или вставьте YAML-конфигурацию сюда…",
                        "Or paste YAML configuration here…",
                    ))
                    .font(theme::sans(12.0, 400))
                    .color(p.text_secondary),
                ),
        );
        let import_txt = plain_button(
            ui,
            "mihomo-import-text",
            ix,
            top + 522.0,
            lang.tr("Импортировать текст", "Import text"),
            &theme,
            enabled && !app.extras.mihomo_source.trim().is_empty(),
        );
        if import_txt.clicked() {
            let src = app.extras.mihomo_source.clone();
            actions.push(Action::ImportMihomoText(src));
        }
    }
    bottom
}

fn profiles_panel(
    ui: &mut Ui,
    app: &AppView,
    actions: &mut Vec<Action>,
    x0: f32,
    top: f32,
    width: f32,
) -> f32 {
    let theme = &app.theme;
    let p = theme.palette;
    let lang = app.lang;
    let ix = x0 + 25.0;
    let iw = width - 50.0;
    let profiles = &app.mihomo.profiles;
    let article_h = 148.0;
    let content_h = if !app.mihomo.loaded || profiles.is_empty() {
        8.0 + 20.8 + 8.0
    } else {
        profiles.len() as f32 * article_h + 16.0 + (profiles.len() as f32 - 1.0) * 10.0
    };
    let bottom = top + 25.0 + 44.0 + content_h + 24.0;
    panel(
        ui,
        Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + width, bottom)),
        theme,
    );

    // `.mihomo-section-head`: "Профили <small>N</small>" and Refresh.
    let head = text(
        ui,
        ix,
        top + 32.5,
        29.0,
        lang.tr("Профили", "Profiles"),
        theme::display(20.0, 400),
        p.text,
        -0.44,
        iw,
    );
    text(
        ui,
        head.right() + 5.0,
        top + 37.0,
        17.4,
        &profiles.len().to_string(),
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        80.0,
    );
    let refresh_label = lang.tr("Обновить", "Refresh");
    let refresh_w = button_width(ui, refresh_label);
    if plain_button(
        ui,
        "mihomo-refresh",
        ix + iw - refresh_w,
        top + 25.0,
        refresh_label,
        theme,
        !app.mihomo.busy,
    )
    .clicked()
    {
        actions.push(Action::RefreshMihomo);
    }

    let mut y = top + 25.0 + 44.0;
    if !app.mihomo.loaded {
        paragraph(
            ui,
            ix,
            y,
            iw,
            lang.tr("Загружаем профили Mihomo…", "Loading Mihomo profiles…"),
            theme,
        );
        return bottom;
    }
    if profiles.is_empty() {
        paragraph(
            ui,
            ix,
            y,
            iw,
            lang.tr(
                "Импортируйте полный YAML, чтобы подключиться через Mihomo.",
                "Import a complete YAML profile to connect through Mihomo.",
            ),
            theme,
        );
        return bottom;
    }
    let confirm_id = egui::Id::unique("mihomo-remove-confirm");
    let confirm = ui.ctx().data(|d| d.get_temp::<String>(confirm_id));
    for (index, profile) in profiles.iter().enumerate() {
        y += if index == 0 { 16.0 } else { 10.0 };
        let rect = Rect::from_min_size(Pos2::new(ix, y), Vec2::new(iw, article_h));
        if profile.active {
            ui.painter().rect(
                rect,
                CornerRadius::same(12),
                p.surface,
                Stroke::new(2.0, p.accent),
                StrokeKind::Inside,
            );
        } else {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
        }
        let cx = rect.left() + 17.0;
        let cw = rect.width() - 34.0;
        text(
            ui,
            cx,
            y + 17.0,
            21.75,
            &profile.name,
            theme::display(15.0, 650),
            p.text,
            -0.33,
            cw,
        );
        let mut meta = if profile.validated {
            format!(
                "{}{}{}",
                lang.tr("Проверен инспектором · ", "Inspected · "),
                profile.issues,
                lang.tr(" замечаний", " issues")
            )
        } else {
            lang.tr("Ожидает native-инспекции", "Awaiting native inspection")
                .to_owned()
        };
        let meta_rect = text(
            ui,
            cx,
            y + 17.0 + 21.75 + 8.0,
            20.8,
            &meta,
            theme::sans(13.0, 400),
            p.text_secondary,
            0.0,
            cw,
        );
        if profile.active {
            meta = format!(" · {}", lang.tr("Подключён", "Connected"));
            text(
                ui,
                meta_rect.right(),
                y + 17.0 + 21.75 + 8.0,
                20.8,
                &meta,
                theme::sans(13.0, 700),
                p.text,
                0.0,
                cw,
            );
        }
        let by = y + 17.0 + 58.55 + 12.0;
        let mut bx = cx;
        let primary = if profile.active {
            lang.tr("Отключить", "Disconnect")
        } else {
            lang.tr("Подключить", "Connect")
        };
        let connect = plain_button(
            ui,
            ("mihomo-connect", &profile.id),
            bx,
            by,
            primary,
            theme,
            !app.mihomo.busy,
        );
        if connect.clicked() {
            actions.push(if profile.active {
                Action::ToggleConnection
            } else {
                Action::ConnectMihomo(profile.id.clone())
            });
        }
        bx = connect.rect.right() + 10.0;
        let inspect = plain_button(
            ui,
            ("mihomo-inspect", &profile.id),
            bx,
            by,
            lang.tr("Проверить", "Inspect"),
            theme,
            !app.mihomo.busy,
        );
        if inspect.clicked() {
            actions.push(Action::InspectMihomo(profile.id.clone()));
        }
        bx = inspect.rect.right() + 10.0;
        let copy = plain_button(
            ui,
            ("mihomo-copy", &profile.id),
            bx,
            by,
            lang.tr("Копировать", "Copy"),
            theme,
            !app.mihomo.busy,
        );
        if copy.clicked() {
            actions.push(Action::CopyMihomoYaml(profile.id.clone()));
        }
        bx = copy.rect.right() + 10.0;
        if confirm.as_deref() == Some(profile.id.as_str()) {
            let yes = plain_button(
                ui,
                ("mihomo-remove-yes", &profile.id),
                bx,
                by,
                lang.tr("Подтвердить удаление", "Confirm removal"),
                theme,
                !app.mihomo.busy,
            );
            if yes.clicked() {
                actions.push(Action::RemoveMihomo(profile.id.clone()));
                ui.ctx().data_mut(|d| d.remove::<String>(confirm_id));
            }
            let no = plain_button(
                ui,
                ("mihomo-remove-no", &profile.id),
                yes.rect.right() + 10.0,
                by,
                lang.tr("Отмена", "Cancel"),
                theme,
                true,
            );
            if no.clicked() {
                ui.ctx().data_mut(|d| d.remove::<String>(confirm_id));
            }
        } else {
            let remove = plain_button(
                ui,
                ("mihomo-remove", &profile.id),
                bx,
                by,
                lang.tr("Удалить", "Remove"),
                theme,
                !app.mihomo.busy && !profile.active,
            );
            if remove.clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(confirm_id, profile.id.clone()));
            }
        }
        y += article_h;
    }
    bottom
}

// ---------------------------------------------------------------- pieces

/// `.mihomo-panel`: card fill, 1 px border, radius 16.
fn panel(ui: &Ui, rect: Rect, theme: &Theme) {
    let p = theme.palette;
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
}

/// `<summary>` with the "+" / "−" marker; 44 px tall.
fn summary_row(
    ui: &mut Ui,
    salt: &str,
    rect: Rect,
    label: &str,
    open: bool,
    theme: &Theme,
    line_height: f32,
) -> egui::Response {
    let p = theme.palette;
    let response = ui
        .interact(rect, ui.scope_id().with(salt), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let marker = layout(
        ui,
        if open { "−" } else { "+" },
        theme::sans(20.0, 400),
        p.text_secondary,
        0.0,
        f32::INFINITY,
    );
    let marker_w = marker.size().x;
    put(ui, Pos2::new(rect.left(), rect.top() + 7.5), 29.0, marker);
    text(
        ui,
        rect.left() + marker_w + 8.0,
        rect.center().y - line_height / 2.0,
        line_height,
        label,
        theme::sans(13.0, 400),
        p.text,
        0.0,
        rect.width() - marker_w - 8.0,
    );
    response
}

fn label(ui: &Ui, x: f32, top: f32, value: &str, theme: &Theme) {
    text(
        ui,
        x,
        top,
        17.4,
        value,
        theme::sans(12.0, 400),
        theme.palette.text_secondary,
        0.0,
        f32::INFINITY,
    );
}

/// `.mihomo-page input`: 44 px, radius 10, card fill, 12 px text.
fn input(ui: &mut Ui, rect: Rect, value: &mut String, hint: &str, theme: &Theme, enabled: bool) {
    let p = theme.palette;
    let fade = if enabled { 1.0 } else { 0.5 };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        p.surface_strong.gamma_multiply(fade),
        Stroke::new(1.0, p.border.gamma_multiply(fade)),
        StrokeKind::Inside,
    );
    ui.add_enabled_ui(enabled, |ui| {
        text_input(
            ui,
            rect.shrink2(Vec2::new(13.0, 1.0)),
            value,
            hint,
            theme::sans(12.0, 400),
            theme,
        );
    });
}

fn button_width(ui: &Ui, label: &str) -> f32 {
    let galley = layout(
        ui,
        label,
        theme::sans(12.0, 400),
        Color32::WHITE,
        0.0,
        f32::INFINITY,
    );
    (galley.size().x + 30.0).round()
}

/// `.mihomo-page button`: 44 px, padding 14, radius 9, surface fill, strong border.
fn plain_button(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    x: f32,
    top: f32,
    label: &str,
    theme: &Theme,
    enabled: bool,
) -> egui::Response {
    let p = theme.palette;
    let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(button_width(ui, label), 44.0));
    let response = ui.interact(
        rect,
        ui.scope_id().with(salt),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    let fade = if enabled { 1.0 } else { 0.45 };
    let stroke = if enabled && response.hovered() {
        p.accent
    } else {
        theme::border_strong(theme)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        p.surface.gamma_multiply(fade),
        Stroke::new(1.0, stroke.gamma_multiply(fade)),
        StrokeKind::Inside,
    );
    centered_text(
        ui,
        rect.center(),
        label,
        theme::sans(12.0, 400),
        p.text.gamma_multiply(fade),
    );
    response
}

/// `.mihomo-page p`: 13 px / 1.6 dim, wrapped, 8 px top margin.
fn paragraph(ui: &Ui, x: f32, top: f32, width: f32, value: &str, theme: &Theme) -> Rect {
    paragraph_colored(ui, x, top, width, value, theme.palette.text_secondary)
}

fn paragraph_colored(ui: &Ui, x: f32, top: f32, width: f32, value: &str, color: Color32) -> Rect {
    let mut job = egui::text::LayoutJob::single_section(
        value.to_owned(),
        egui::TextFormat {
            font_id: FontId::new(13.0, theme::golos(400)),
            color,
            line_height: Some(20.8),
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    let galley = ui.painter().layout_job(job);
    let rect = Rect::from_min_size(Pos2::new(x, top + 8.0), galley.size());
    ui.painter().galley(rect.min, galley, color);
    let _ = alpha;
    rect
}
