//! Sync: paired phones, auto-sync and the pairing flow.
//!
//! Mirrors React `pages/CrossPlatformSync.tsx` with the Signal style
//! (`universal.css` `.cross-sync-*` overrides on top of `styles.css`):
//! header, overview card or the two-column pairing panel (QR, countdown,
//! verification code, categories), the protocol state cards, the devices
//! card with expandable rows, and the encryption footer.

use std::sync::Arc;

use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};

use crate::i18n::Lang;
use crate::model::{Action, AppView, SyncDeviceRow, SyncRemoteView};
use crate::screens::scroll_page;
use crate::theme::{display, sans, Theme};

const GAP: f32 = 16.0;

/// Phone is mid-handshake: the pairing panel stays open (React `LIVE_PAIRING_STATES`).
const LIVE_STATES: [&str; 4] = [
    "awaiting_approval",
    "paired",
    "awaiting_import_confirmation",
    "export_authorized",
];

/// Responsive breakpoints of `styles.css` / `universal.css`, by window width.
#[derive(Clone, Copy)]
struct Layout {
    /// `max-width: 920px` (`styles.css`): the overview stacks, its button goes full width.
    narrow: bool,
    /// `max-width: 899px` (Signal `universal.css`): the pairing cards become one column.
    single: bool,
    /// `max-width: 599px`: card padding 16, bigger code.
    compact: bool,
}

impl Layout {
    fn pad(self) -> f32 {
        if self.compact {
            16.0
        } else {
            20.0
        }
    }
}

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, now_millis: u64) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let window = ui.ctx().content_rect().width();
    let layout = Layout {
        narrow: window <= 920.0,
        single: window < 900.0,
        compact: window < 600.0,
    };
    let state = app.sync_pair_state.clone().unwrap_or_else(|| "idle".into());
    let busy = app.sync_session.busy;

    // Nothing to show on a fresh install: React opens the pairing panel and
    // creates a QR right away.
    if app.sync_pairing.is_none() && app.sync_devices.is_empty() {
        app.sync_pairing = Some(true);
        if !busy && app.sync_session.qr_payload.is_none() {
            actions.push(Action::SyncStart);
        }
    }
    let live = LIVE_STATES.contains(&state.as_str());
    let show_pairing = app.sync_pairing.unwrap_or(false) || live;

    // The one-time QR renews itself 250 ms after it expires.
    if show_pairing && state == "showing_qr" && !busy {
        if let Some(expires) = app.sync_session.expires_at_ms {
            if now_millis >= expires + 250 {
                app.sync_session.busy = true;
                actions.push(Action::SyncStart);
            }
        }
    }
    if show_pairing {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    scroll_page(ui, "sync", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        header(ui, app, &theme, actions, show_pairing, live);
        ui.add_space(GAP);

        if show_pairing {
            pairing_panel(ui, app, &theme, actions, now_millis, layout);
        } else {
            overview(ui, app, &theme, actions, layout);
        }
        ui.add_space(GAP);

        if state_cards(ui, app, &theme, actions, &state, layout) {
            ui.add_space(GAP);
        }
        if let Some(error) = app.sync_session.error.clone() {
            error_card(ui, &theme, &error, layout);
            ui.add_space(GAP);
        }

        if !app.sync_devices.is_empty() {
            devices_card(ui, app, &theme, actions, now_millis, show_pairing, layout);
            ui.add_space(GAP);
        }

        footer(ui, app, &theme, lang);
        ui.add_space(32.0);
    });
}

/// `.cross-sync-footer`: 11 px dim, padding 0 5, space-between, wraps.
fn footer(ui: &mut Ui, app: &AppView, theme: &Theme, lang: Lang) {
    let dim = theme.palette.text_secondary;
    let left = lang.tr(
        "Шифрование AES\u{2011}256\u{2011}GCM · локальная сеть",
        "AES\u{2011}256\u{2011}GCM encryption · local network",
    );
    let last = app.sync_devices.iter().max_by_key(|row| row.last_seen_ms);
    let right = match last {
        Some(device) if device.last_seen_ms > 0 => format!(
            "{} {} · {}",
            lang.tr("Последняя синхронизация:", "Last sync:"),
            date_time(device.last_seen_ms),
            device.name
        ),
        _ => lang
            .tr("Синхронизаций ещё не было", "No syncs yet")
            .to_owned(),
    };
    let width = ui.available_width() - 10.0;
    let left_g = ui
        .painter()
        .layout_no_wrap(left.to_owned(), sans(11.0, 400), dim);
    let right_g = ui.painter().layout_no_wrap(right, sans(11.0, 400), dim);
    let wraps = left_g.size().x + 10.0 + right_g.size().x > width;
    let height = if wraps { 16.0 * 2.0 + 10.0 } else { 16.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let x = rect.left() + 5.0;
    ui.painter().galley(
        Pos2::new(x, rect.top() + (16.0 - left_g.size().y) / 2.0),
        left_g,
        dim,
    );
    let (rx, ry) = if wraps {
        (x, rect.top() + 26.0)
    } else {
        (rect.right() - 5.0 - right_g.size().x, rect.top())
    };
    ui.painter().galley(
        Pos2::new(rx, ry + (16.0 - right_g.size().y) / 2.0),
        right_g,
        dim,
    );
}

/// `.cross-sync-header`: title + 12 px subtitle; "Hide QR" while pairing (wraps when narrow).
fn header(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    show_pairing: bool,
    live: bool,
) {
    let lang = app.lang;
    let title = lang.tr("Синхронизация", "Sync");
    let subtitle = lang.tr(
        "Подписки и настройки между компьютером и телефоном",
        "Subscriptions and settings between your computer and phone",
    );
    let width = ui.available_width();
    let label = if app.sync_devices.is_empty() {
        lang.tr("Скрыть QR", "Hide QR")
    } else {
        lang.tr("К списку устройств", "Back to devices")
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.into(), sans(13.0, 750), theme.palette.text);
    let button_w = galley.size().x + 34.0;
    let text_w = ui
        .painter()
        .layout_no_wrap(subtitle.into(), sans(12.0, 400), theme.palette.text)
        .size()
        .x
        .max(
            ui.painter()
                .layout_job(spaced(title, display(28.0, 650), theme.palette.text, -0.98))
                .size()
                .x,
        );
    let wraps = show_pairing && text_w + 20.0 + button_w > width;
    let height = if wraps { 60.0 + 16.0 + 44.0 } else { 60.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    line_text(
        ui,
        rect.left(),
        rect.top(),
        35.0,
        title,
        display(28.0, 650),
        theme.palette.text,
        -0.98,
    );
    line_text(
        ui,
        rect.left(),
        rect.top() + 43.0,
        17.4,
        subtitle,
        sans(12.0, 400),
        theme.palette.text_secondary,
        0.0,
    );
    if show_pairing {
        let min = if wraps {
            Pos2::new(rect.left(), rect.top() + 76.0)
        } else {
            Pos2::new(rect.right() - button_w, rect.top())
        };
        let button = Rect::from_min_size(min, Vec2::new(button_w, 44.0));
        let enabled = !app.sync_session.busy && !live;
        let response =
            secondary(ui, theme, button, galley, "sync-hide", enabled).on_hover_text(if live {
                lang.tr(
                    "Дождитесь завершения сеанса с телефоном",
                    "Wait until the phone session finishes",
                )
            } else {
                lang.tr(
                    "Скрыть QR и вернуться к списку устройств",
                    "Hide the QR code and return to the device list",
                )
            });
        if response.clicked() {
            app.sync_pairing = Some(false);
            actions.push(Action::SyncCancel);
        }
    }
}

/// `.cross-sync-overview`: shield icon, device count, hint, primary button.
fn overview(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    layout: Layout,
) {
    let lang = app.lang;
    let count = app.sync_devices.len();
    card(ui, theme, layout.pad(), |ui| {
        let width = ui.available_width();
        let label = if count > 0 {
            lang.tr("Добавить ещё", "Add another")
        } else {
            lang.tr("Подключить телефон", "Connect a phone")
        };
        let galley = ui
            .painter()
            .layout_no_wrap(label.into(), sans(13.0, 750), on_primary(theme));
        let button_w = if layout.narrow {
            width
        } else {
            galley.size().x + 34.0
        };
        let text_w = if layout.narrow {
            width - 46.0 - 14.0
        } else {
            width - 46.0 - 14.0 - 20.0 - button_w
        };
        let title = if count > 0 {
            if lang.is_ru() {
                format!(
                    "{count} {} на связи",
                    crate::i18n::ru_plural(count as u64, "устройство", "устройства", "устройств")
                )
            } else {
                format!(
                    "{count} {} connected",
                    if count == 1 { "device" } else { "devices" }
                )
            }
        } else {
            lang.tr("Устройства не подключены", "No devices connected")
                .to_owned()
        };
        let hint = if count > 0 {
            lang.tr(
                "Данные расходятся по локальной сети сами. QR нужен только для нового устройства.",
                "Data travels over your local network on its own. The QR code is only needed for a new device.",
            )
        } else {
            lang.tr(
                "Подключите телефон, чтобы переносить подписки и настройки между Nimbo Desktop и Android.",
                "Connect a phone to move subscriptions and settings between Nimbo Desktop and Android.",
            )
        };
        let hint_galley = ui.painter().layout_job(paragraph(
            hint,
            sans(13.0, 400),
            theme.palette.text_secondary,
            19.5,
            text_w,
        ));
        let text_h = 26.1 + 5.0 + hint_galley.size().y;
        let main_h = text_h.max(46.0);
        let height = if layout.narrow {
            main_h + 20.0 + 44.0
        } else {
            main_h.max(44.0)
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let main_center = if layout.narrow {
            rect.top() + main_h / 2.0
        } else {
            rect.center().y
        };
        let icon = Rect::from_min_size(
            Pos2::new(rect.left(), main_center - 23.0),
            Vec2::splat(46.0),
        );
        chip_box(ui, theme, icon, 16);
        crate::icons::paint(
            ui,
            "sync-shield",
            Rect::from_center_size(icon.center(), Vec2::splat(25.0)),
            theme.palette.text,
        );
        let tx = icon.right() + 14.0;
        let ty = main_center - text_h / 2.0;
        line_text(
            ui,
            tx,
            ty,
            26.1,
            &title,
            display(18.0, 400),
            theme.palette.text,
            -0.396,
        );
        ui.painter().galley(
            Pos2::new(tx, ty + 31.1),
            hint_galley,
            theme.palette.text_secondary,
        );
        let button = if layout.narrow {
            Rect::from_min_size(
                Pos2::new(rect.left(), rect.bottom() - 44.0),
                Vec2::new(button_w, 44.0),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(rect.right() - button_w, rect.center().y - 22.0),
                Vec2::new(button_w, 44.0),
            )
        };
        if primary(
            ui,
            theme,
            button,
            galley,
            "sync-add",
            !app.sync_session.busy,
        )
        .clicked()
        {
            app.sync_pairing = Some(true);
            actions.push(Action::SyncStart);
        }
    });
}

/// `.cross-sync-layout`: "1 Connect a phone" and "2 What to sync"; one column when narrow.
fn pairing_panel(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    now_millis: u64,
    layout: Layout,
) {
    if layout.single {
        pair_card(ui, app, theme, actions, now_millis, layout);
        ui.add_space(GAP);
        categories_card(ui, app, theme, layout);
        return;
    }
    let column = (ui.available_width() - GAP) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| pair_card(ui, app, theme, actions, now_millis, layout),
        );
        ui.add_space(GAP);
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| categories_card(ui, app, theme, layout),
        );
    });
}

/// `.cross-sync-pair-card`: QR + countdown, loader, device passport, verification code.
fn pair_card(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    now_millis: u64,
    layout: Layout,
) {
    let lang = app.lang;
    let session = app.sync_session.clone();
    let state = app.sync_pair_state.as_deref().unwrap_or("idle");
    card(ui, theme, layout.pad(), |ui| {
        card_heading(
            ui,
            theme,
            "1",
            lang.tr("Подключите телефон", "Connect a phone"),
            lang.tr(
                "В Nimbo на телефоне откройте «Настройки → Синхронизация» и отсканируйте код.",
                "In Nimbo on your phone open Settings → Sync and scan the code.",
            ),
        );
        if let (Some(payload), None) = (&session.qr_payload, &session.remote) {
            let seconds = session
                .expires_at_ms
                .map_or(0, |at| at.saturating_sub(now_millis).div_ceil(1000));
            qr_block(ui, theme, lang, payload, seconds);
        }
        if matches!(state, "idle" | "expired" | "cancelled") && !session.busy {
            let label = lang.tr("Создать одноразовый QR", "Create a one-time QR code");
            let galley =
                ui.painter()
                    .layout_no_wrap(label.into(), sans(13.0, 750), on_primary(theme));
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
            let button = Rect::from_min_size(rect.min, Vec2::new(galley.size().x + 34.0, 44.0));
            if primary(ui, theme, button, galley, "sync-create-qr", true).clicked() {
                actions.push(Action::SyncStart);
            }
        }
        if session.busy {
            loading(ui, theme, lang);
        }
        if let Some(remote) = &session.remote {
            passport(ui, theme, lang, remote);
        }
        if let Some(code) = &app.sync_pair_code {
            ui.add_space(17.0);
            verify_code(ui, theme, lang, code, layout);
        }
    });
}

/// `.cross-sync-qr-wrap`: 308 px stage with the white 284 px QR, then the expiry timer.
fn qr_block(ui: &mut Ui, theme: &Theme, lang: Lang, payload: &str, seconds: u64) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 308.0 + 18.0 + 77.0), Sense::hover());
    let white = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 154.0),
        Vec2::splat(284.0),
    );
    ui.painter()
        .rect_filled(white, CornerRadius::same(12), Color32::WHITE);
    paint_qr(ui, payload, white.shrink(14.0));

    // `.cross-sync-expiry`: width min(340, 100%), timer 54 px + caption.
    let ew = width.min(340.0);
    let timer = Rect::from_min_size(
        Pos2::new(rect.center().x - ew / 2.0, rect.top() + 326.0),
        Vec2::new(ew, 54.0),
    );
    let urgent = seconds <= 15;
    let border = if urgent {
        crate::widgets::lerp_color(theme.palette.border, error_color(theme), 0.3)
    } else {
        theme.palette.border
    };
    ui.painter().rect(
        timer,
        CornerRadius::same(18),
        theme.palette.surface_strong,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let number = ui.painter().layout_no_wrap(
        seconds.to_string(),
        FontId::monospace(28.0),
        theme.palette.text,
    );
    let unit = ui.painter().layout_no_wrap(
        lang.tr("сек", "sec").to_uppercase(),
        sans(9.0, 700),
        theme.palette.text_secondary,
    );
    let nx = timer.left() + 15.0;
    let line_top = timer.top() + 13.0;
    let number_pos = Pos2::new(nx, line_top + (28.0 - number.size().y) / 2.0);
    // Baseline alignment: the unit's baseline sits on the number's.
    let unit_pos = Pos2::new(
        nx + number.size().x + 4.0,
        number_pos.y + number.rows[0].row.glyphs.first().map_or(0.0, |g| g.pos.y)
            - unit.rows[0].row.glyphs.first().map_or(0.0, |g| g.pos.y),
    );
    let track_left = unit_pos.x + unit.size().x + 14.0;
    ui.painter().galley(number_pos, number, theme.palette.text);
    ui.painter()
        .galley(unit_pos, unit, theme.palette.text_secondary);
    let track = Rect::from_min_max(
        Pos2::new(track_left, timer.center().y - 4.5 + 0.5),
        Pos2::new(timer.right() - 15.0, timer.center().y + 4.5 + 0.5),
    );
    ui.painter().rect_filled(
        track,
        CornerRadius::same(5),
        alpha(theme.palette.text, 0.10),
    );
    let progress = (seconds as f32 / 60.0).clamp(0.0, 1.0);
    if progress > 0.0 {
        let fill = Rect::from_min_size(
            track.min,
            Vec2::new(track.width() * progress, track.height()),
        );
        ui.painter()
            .rect_filled(fill, CornerRadius::same(5), theme.palette.text_secondary);
    }
    centred_text(
        ui,
        rect.center().x,
        timer.bottom() + 7.0,
        15.95,
        lang.tr(
            "QR обновится автоматически",
            "The QR code refreshes automatically",
        ),
        sans(11.0, 400),
        theme.palette.text_secondary,
        0.0,
    );
}

/// QR modules (level M, quiet zone 2) drawn crisp into `area` (React `QRCodeSVG`).
fn paint_qr(ui: &Ui, payload: &str, area: Rect) {
    type Matrix = Arc<(String, usize, Vec<bool>)>;
    let id = egui::Id::unique("sync-qr-matrix");
    let cached: Option<Matrix> = ui
        .data(|data| data.get_temp::<Matrix>(id))
        .filter(|matrix| matrix.0 == payload);
    let matrix = cached.or_else(|| {
        let code =
            qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M)
                .ok()?;
        let width = code.width();
        let dark = code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect();
        let matrix: Matrix = Arc::new((payload.to_owned(), width, dark));
        ui.data_mut(|data| data.insert_temp(id, matrix.clone()));
        Some(matrix)
    });
    let Some(matrix) = matrix else {
        return;
    };
    let (_, width, dark) = &*matrix;
    let total = (*width + 4) as f32;
    let ppp = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let edge = |i: usize, origin: f32| snap(origin + area.width() * (i + 2) as f32 / total);
    for y in 0..*width {
        let mut x = 0;
        while x < *width {
            if !dark[y * width + x] {
                x += 1;
                continue;
            }
            let start = x;
            while x < *width && dark[y * width + x] {
                x += 1;
            }
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(edge(start, area.left()), edge(y, area.top())),
                    Pos2::new(edge(x, area.left()), edge(y + 1, area.top())),
                ),
                CornerRadius::ZERO,
                Color32::BLACK,
            );
        }
    }
}

/// `.cross-sync-loading`: 270 px, spinner + "Preparing a secure session…".
fn loading(ui: &mut Ui, theme: &Theme, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 270.0), Sense::hover());
    let text = ui.painter().layout_no_wrap(
        lang.tr(
            "Подготавливаем защищённый сеанс…",
            "Preparing a secure session…",
        )
        .into(),
        sans(13.0, 400),
        theme.palette.text_secondary,
    );
    let total = 17.0 + 11.0 + text.size().x;
    let x = rect.center().x - total / 2.0;
    let center = Pos2::new(x + 8.5, rect.center().y);
    ui.painter().circle_stroke(
        center,
        7.5,
        Stroke::new(2.0, alpha(theme.palette.accent, 0.22)),
    );
    let t = ui.input(|input| input.time) as f32;
    let start = t * std::f32::consts::TAU / 0.9;
    let points: Vec<Pos2> = (0..=12)
        .map(|i| {
            let a = start + std::f32::consts::FRAC_PI_2 * i as f32 / 12.0;
            center + Vec2::new(a.cos(), a.sin()) * 7.5
        })
        .collect();
    ui.painter().add(egui::Shape::line(
        points,
        Stroke::new(2.0, theme.palette.accent),
    ));
    ui.painter().galley(
        Pos2::new(x + 28.0, rect.center().y - text.size().y / 2.0),
        text,
        theme.palette.text_secondary,
    );
    ui.ctx().request_repaint();
}

/// `.cross-sync-device-passport`: the phone that scanned the QR.
fn passport(ui: &mut Ui, theme: &Theme, lang: Lang, remote: &SyncRemoteView) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(19))
        .inner_margin(egui::Margin::same(15))
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let inner = ui.available_width();
            let (top, _) = ui.allocate_exact_size(Vec2::new(inner, 42.0), Sense::hover());
            let icon = Rect::from_min_size(top.min, Vec2::splat(42.0));
            chip_box(ui, theme, icon, 15);
            crate::icons::paint(
                ui,
                platform_icon(&remote.platform),
                Rect::from_center_size(icon.center(), Vec2::splat(25.0)),
                theme.palette.text,
            );
            let online = ui.painter().layout_no_wrap(
                lang.tr("В сети", "Online").into(),
                sans(12.0, 700),
                theme.palette.text,
            );
            ui.painter().galley(
                Pos2::new(
                    top.right() - online.size().x,
                    top.center().y - online.size().y / 2.0,
                ),
                online.clone(),
                theme.palette.text,
            );
            let tx = icon.right() + 12.0;
            let ty = top.center().y - (13.0 + 1.0 + 21.75 + 1.0 + 16.0) / 2.0;
            line_text(
                ui,
                tx,
                ty,
                13.0,
                &lang
                    .tr("Обнаружено устройство", "Device found")
                    .to_uppercase(),
                sans(9.0, 800),
                theme.palette.accent,
                0.81,
            );
            let os = if remote.os.is_empty() {
                platform_label(&remote.platform).to_owned()
            } else {
                remote.os.clone()
            };
            line_text(
                ui,
                tx,
                ty + 14.0,
                21.75,
                &remote.name,
                sans(15.0, 700),
                theme.palette.text,
                0.0,
            );
            line_text(
                ui,
                tx,
                ty + 36.75,
                16.0,
                &os,
                sans(11.0, 400),
                theme.palette.text_secondary,
                0.0,
            );
            ui.add_space(13.0);
            let specs = [
                format!(
                    "Nimbo {}",
                    if remote.app_version.is_empty() {
                        "—"
                    } else {
                        &remote.app_version
                    }
                ),
                if remote.architecture.is_empty() {
                    lang.tr("архитектура не указана", "architecture unknown")
                        .to_owned()
                } else {
                    remote.architecture.clone()
                },
                if lang.is_ru() {
                    format!("{} подписок", remote.subscriptions)
                } else {
                    format!("{} subscriptions", remote.subscriptions)
                },
            ];
            spec_chips(ui, theme, &specs);
            ui.add_space(13.0);
            // `.cross-sync-subscriptions-preview` / `-empty`: border-top, padding-top 10.
            let y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                y + 0.5,
                Stroke::new(1.0, theme.palette.border),
            );
            ui.add_space(11.0);
            if remote.subscriptions == 0 {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(inner, 14.5), Sense::hover());
                line_text(
                    ui,
                    rect.left(),
                    rect.top(),
                    14.5,
                    lang.tr(
                        "На устройстве пока нет подписок",
                        "No subscriptions on the device yet",
                    ),
                    sans(10.0, 400),
                    theme.palette.text_secondary,
                    0.0,
                );
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(inner, 13.0), Sense::hover());
                line_text(
                    ui,
                    rect.left(),
                    rect.top(),
                    13.0,
                    &lang
                        .tr("Будут синхронизированы", "Will be synced")
                        .to_uppercase(),
                    sans(9.0, 750),
                    theme.palette.text_secondary,
                    0.63,
                );
                ui.add_space(7.0);
                subscription_chips(
                    ui,
                    theme,
                    lang,
                    &remote.subscription_names,
                    remote.subscriptions as usize,
                );
            }
        });
}

/// `.cross-sync-code`: centred label, the six-digit code in mono, the hint.
fn verify_code(ui: &mut Ui, theme: &Theme, lang: Lang, code: &str, layout: Layout) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width, 14.0 + 16.0 + 3.0 + 39.15 + 3.0 + 16.0 + 14.0),
        Sense::hover(),
    );
    chip_box(ui, theme, rect, 16);
    let cx = rect.center().x;
    let dim = theme.palette.text_secondary;
    centred_text(
        ui,
        cx,
        rect.top() + 14.0,
        16.0,
        lang.tr("Код проверки", "Verification code"),
        sans(11.0, 400),
        dim,
        0.0,
    );
    // letter-spacing .22em (.12em on phones) with a matching padding-left.
    let (size, spacing) = if layout.compact {
        (28.0, 3.36)
    } else {
        (27.0, 5.94)
    };
    centred_text(
        ui,
        cx + spacing / 2.0,
        rect.top() + 33.0,
        39.15,
        code,
        FontId::monospace(size),
        theme.palette.text,
        spacing,
    );
    centred_text(
        ui,
        cx,
        rect.top() + 75.15,
        16.0,
        lang.tr(
            "На телефоне должен быть такой же код",
            "The phone must show the same code",
        ),
        sans(11.0, 400),
        dim,
        0.0,
    );
}

/// Second pairing card: the five categories, locked once the phone is paired.
fn categories_card(ui: &mut Ui, app: &mut AppView, theme: &Theme, layout: Layout) {
    let lang = app.lang;
    let locked = matches!(
        app.sync_pair_state.as_deref(),
        Some("paired" | "awaiting_import_confirmation" | "export_authorized" | "completed")
    );
    card(ui, theme, layout.pad(), |ui| {
        card_heading(
            ui,
            theme,
            "2",
            lang.tr("Что синхронизировать", "What to sync"),
            lang.tr(
                "Настройка сохраняется для следующих ручных синхронизаций.",
                "The choice is kept for the next manual sync.",
            ),
        );
        let details = [
            lang.tr(
                "Ссылки и названия; серверы заново проверяются",
                "Links and names; servers are re-checked",
            ),
            lang.tr(
                "Тема, акцентный цвет и логотип подписки",
                "Theme, accent colour and subscription logo",
            ),
            lang.tr(
                "Kill Switch, TLS-фрагментация и график скорости",
                "Kill Switch, TLS fragmentation and the speed chart",
            ),
            lang.tr(
                "Обновления, ping при запуске, язык и интервалы",
                "Updates, ping on launch, language and intervals",
            ),
            lang.tr("Свои правила", "Your rules"),
        ];
        for (index, detail) in details.into_iter().enumerate() {
            if index > 0 {
                ui.add_space(8.0);
            }
            let mut value = app.sync_categories[index];
            if sync_option(
                ui,
                theme,
                category_title(lang, index),
                detail,
                &mut value,
                OptionKind::Plain,
                !locked,
                ("sync-cat", index),
            ) {
                app.sync_categories[index] = value;
            }
        }
        ui.add_space(13.0);
        // `.cross-sync-excluded`: card fill, radius 14, padding 12, 11 px / 16.5.
        let width = ui.available_width();
        let job = paragraph(
            lang.tr(
                "Не переносятся разрешения VPN, списки приложений и пути к .exe, пароли локального SOCKS, логи, статистика и текущее подключение.",
                "VPN permissions, app lists and .exe paths, local SOCKS passwords, logs, statistics and the current connection are not transferred.",
            ),
            sans(11.0, 400),
            theme.palette.text,
            16.5,
            width - 26.0,
        );
        let galley = ui.painter().layout_job(job);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(width, galley.size().y + 26.0), Sense::hover());
        chip_box(ui, theme, rect, 14);
        ui.painter()
            .galley(rect.min + Vec2::new(13.0, 13.0), galley, theme.palette.text);
    });
}

fn category_title(lang: Lang, index: usize) -> &'static str {
    match index {
        0 => lang.tr("Подписки", "Subscriptions"),
        1 => lang.tr("Оформление", "Appearance"),
        2 => lang.tr("Подключение", "Connection"),
        3 => lang.tr("Автоматизация", "Automation"),
        _ => lang.tr("Модули маршрутизации", "Routing modules"),
    }
}

/// The protocol state cards under the pairing panel. Returns whether one was drawn.
fn state_cards(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    state: &str,
    layout: Layout,
) -> bool {
    let lang = app.lang;
    let busy = app.sync_session.busy;
    let device = app
        .sync_session
        .remote
        .as_ref()
        .map(|remote| remote.name.clone())
        .unwrap_or_default();
    let remote_subs = app
        .sync_session
        .remote
        .as_ref()
        .map_or(0, |remote| remote.subscriptions);
    match state {
        "awaiting_approval" => {
            let selected = app.sync_categories.iter().filter(|on| **on).count();
            let recommended = if app.sync_session.remote.is_none() {
                None
            } else if app.subscriptions.is_empty() && remote_subs > 0 {
                Some(lang.tr(
                    "перенести данные с телефона на пустой ПК",
                    "move data from the phone to the empty PC",
                ))
            } else if remote_subs == 0 && !app.subscriptions.is_empty() {
                Some(lang.tr(
                    "перенести данные с ПК на телефон",
                    "move data from the PC to the phone",
                ))
            } else {
                None
            };
            card(ui, theme, layout.pad(), |ui| {
                confirm_text(
                    ui,
                    theme,
                    &if lang.is_ru() {
                        format!("Разрешить сопряжение с {device}?")
                    } else {
                        format!("Allow pairing with {device}?")
                    },
                    &if lang.is_ru() {
                        format!("Телефон увидит только выбранные выше {selected} категории. Сверьте шестизначный код.")
                    } else {
                        format!("The phone will only see the {selected} categories selected above. Check the six-digit code.")
                    },
                );
                if let Some(text) = recommended {
                    ui.add_space(9.0);
                    let label = if lang.is_ru() {
                        format!("Рекомендуем: {text}.")
                    } else {
                        format!("Recommended: {text}.")
                    };
                    let galley =
                        ui.painter()
                            .layout_no_wrap(label, sans(12.0, 650), theme.palette.text);
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(galley.size().x + 22.0, galley.size().y + 18.0),
                        Sense::hover(),
                    );
                    chip_box(ui, theme, rect, 11);
                    ui.painter().galley(
                        rect.min + Vec2::new(11.0, 9.0),
                        galley,
                        theme.palette.text,
                    );
                }
                ui.add_space(13.0);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 17.4), Sense::hover());
                line_text(
                    ui,
                    rect.left(),
                    rect.top(),
                    17.4,
                    lang.tr("Куда передать данные:", "Where to send the data:"),
                    sans(12.0, 700),
                    theme.palette.text_secondary,
                    0.0,
                );
                let options = [
                    (
                        false,
                        lang.tr("С ПК на телефон", "PC to phone"),
                        lang.tr(
                            "Настройки и подписки этого компьютера будут перенесены на телефон",
                            "Settings and subscriptions from this computer will be copied to your phone",
                        ),
                    ),
                    (
                        true,
                        lang.tr("С телефона на ПК", "Phone to PC"),
                        lang.tr(
                            "Подписки и настройки телефона будут перенесены на этот компьютер",
                            "Subscriptions and settings from your phone will be copied to this computer",
                        ),
                    ),
                ];
                for (value, title, detail) in options {
                    ui.add_space(8.0);
                    let checked = app.sync_session.phone_to_pc == value;
                    if direction_option(ui, theme, title, detail, checked, ("sync-dir", value)) {
                        app.sync_session.phone_to_pc = value;
                    }
                }
                ui.add_space(16.0);
                let (reject, allow) = action_row(
                    ui,
                    theme,
                    lang.tr("Отклонить", "Reject"),
                    lang.tr("Разрешить", "Allow"),
                    !busy,
                    !busy && selected > 0,
                );
                if reject {
                    actions.push(Action::SyncReject);
                }
                if allow {
                    actions.push(Action::SyncApprove);
                }
            });
            true
        }
        "awaiting_import_confirmation" => {
            card(ui, theme, layout.pad(), |ui| {
                confirm_text(
                    ui,
                    theme,
                    &if lang.is_ru() {
                        format!("Импортировать данные с {device}?")
                    } else {
                        format!("Import data from {device}?")
                    },
                    &if lang.is_ru() {
                        format!("{remote_subs} подписок. Существующие подписки не удаляются, совпадения объединяются.")
                    } else {
                        format!("{remote_subs} subscriptions. Existing subscriptions are kept, matches are merged.")
                    },
                );
                ui.add_space(16.0);
                let (reject, import) = action_row(
                    ui,
                    theme,
                    lang.tr("Отклонить", "Reject"),
                    lang.tr("Импортировать", "Import"),
                    !busy,
                    !busy,
                );
                if reject {
                    actions.push(Action::SyncReject);
                }
                if import {
                    actions.push(Action::SyncAcceptImport);
                }
            });
            true
        }
        "paired" | "export_authorized" | "device_offline" => {
            let (title, hint, dot) = match state {
                "paired" => (
                    lang.tr("Сопряжение подтверждено", "Pairing confirmed"),
                    lang.tr(
                        "Выберите направление и категории на телефоне.",
                        "Choose the direction and categories on the phone.",
                    ),
                    theme.palette.text_secondary,
                ),
                "export_authorized" => (
                    lang.tr("Передача на Android разрешена", "Transfer to Android allowed"),
                    lang.tr(
                        "Подтвердите применение данных на телефоне.",
                        "Confirm applying the data on the phone.",
                    ),
                    theme.palette.text_secondary,
                ),
                _ => (
                    lang.tr("Устройство не в сети", "Device offline"),
                    lang.tr(
                        "Связь с телефоном потеряна во время сеанса — вероятно, приложение на нём было закрыто. Откройте Nimbo на телефоне и запустите синхронизацию заново.",
                        "The phone was lost during the session — the app there was probably closed. Open Nimbo on the phone and start syncing again.",
                    ),
                    Color32::from_rgb(0xff, 0x5a, 0x6e),
                ),
            };
            card(ui, theme, layout.pad(), |ui| {
                let width = ui.available_width();
                let galley = ui.painter().layout_job(paragraph(
                    hint,
                    sans(13.0, 400),
                    theme.palette.text_secondary,
                    19.5,
                    width - 28.0,
                ));
                let text_h = 26.1 + 5.0 + galley.size().y;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, text_h), Sense::hover());
                ui.painter()
                    .circle_filled(Pos2::new(rect.left() + 7.0, rect.center().y), 7.0, dot);
                let tx = rect.left() + 28.0;
                line_text(
                    ui,
                    tx,
                    rect.top(),
                    26.1,
                    title,
                    display(18.0, 400),
                    theme.palette.text,
                    -0.396,
                );
                ui.painter().galley(
                    Pos2::new(tx, rect.top() + 31.1),
                    galley,
                    theme.palette.text_secondary,
                );
            });
            true
        }
        "completed" => {
            let added = app.sync_session.added_subscriptions;
            egui::Frame::new()
                .fill(theme.palette.surface)
                .stroke(Stroke::new(1.0, crate::theme::border_strong(theme)))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(egui::Margin::same(layout.pad() as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let width = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
                    let title_y = rect.center().y - (18.85 + 2.0 + 18.85) / 2.0;
                    line_text(
                        ui,
                        rect.left(),
                        title_y,
                        18.85,
                        lang.tr("Устройство подключено", "Device connected"),
                        sans(13.0, 700),
                        theme.palette.text,
                        0.0,
                    );
                    line_text(
                        ui,
                        rect.left(),
                        title_y + 20.85,
                        18.85,
                        &if lang.is_ru() {
                            format!("Добавлено подписок: {added}. Дальше устройство синхронизируется само.")
                        } else {
                            format!("Subscriptions added: {added}. From now on the device syncs by itself.")
                        },
                        sans(13.0, 400),
                        theme.palette.text_secondary,
                        0.0,
                    );
                    let done = ui.painter().layout_no_wrap(
                        lang.tr("Готово", "Done").into(),
                        sans(13.0, 750),
                        on_primary(theme),
                    );
                    let more = ui.painter().layout_no_wrap(
                        lang.tr("Добавить ещё", "Add another").into(),
                        sans(13.0, 750),
                        theme.palette.text,
                    );
                    let done_w = done.size().x + 34.0;
                    let more_w = more.size().x + 34.0;
                    let done_rect = Rect::from_min_size(
                        Pos2::new(rect.right() - done_w, rect.top()),
                        Vec2::new(done_w, 44.0),
                    );
                    let more_rect = Rect::from_min_size(
                        Pos2::new(done_rect.left() - 9.0 - more_w, rect.top()),
                        Vec2::new(more_w, 44.0),
                    );
                    if secondary(ui, theme, more_rect, more, "sync-more", !busy).clicked() {
                        actions.push(Action::SyncStart);
                    }
                    if primary(ui, theme, done_rect, done, "sync-done", !busy).clicked() {
                        app.sync_pairing = Some(false);
                        actions.push(Action::SyncCancel);
                    }
                });
            true
        }
        _ => false,
    }
}

/// h2 18 px + 13 px dim paragraph of `.cross-sync-confirm`.
fn confirm_text(ui: &mut Ui, theme: &Theme, title: &str, hint: &str) {
    let width = ui.available_width();
    let galley = ui.painter().layout_job(paragraph(
        hint,
        sans(13.0, 400),
        theme.palette.text_secondary,
        19.5,
        width,
    ));
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, 31.1 + galley.size().y), Sense::hover());
    line_text(
        ui,
        rect.left(),
        rect.top(),
        26.1,
        title,
        display(18.0, 400),
        theme.palette.text,
        -0.396,
    );
    ui.painter().galley(
        Pos2::new(rect.left(), rect.top() + 31.1),
        galley,
        theme.palette.text_secondary,
    );
}

/// `.cross-sync-actions` right-aligned: secondary then primary, gap 9.
/// Returns (secondary clicked, primary clicked).
fn action_row(
    ui: &mut Ui,
    theme: &Theme,
    secondary_label: &str,
    primary_label: &str,
    secondary_enabled: bool,
    primary_enabled: bool,
) -> (bool, bool) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
    let p = ui
        .painter()
        .layout_no_wrap(primary_label.into(), sans(13.0, 750), on_primary(theme));
    let s =
        ui.painter()
            .layout_no_wrap(secondary_label.into(), sans(13.0, 750), theme.palette.text);
    let pw = p.size().x + 34.0;
    let sw = s.size().x + 34.0;
    let p_rect = Rect::from_min_size(Pos2::new(row.right() - pw, row.top()), Vec2::new(pw, 44.0));
    let s_rect = Rect::from_min_size(
        Pos2::new(p_rect.left() - 9.0 - sw, row.top()),
        Vec2::new(sw, 44.0),
    );
    let left = secondary(ui, theme, s_rect, s, "sync-secondary", secondary_enabled).clicked();
    let right = primary(ui, theme, p_rect, p, "sync-primary", primary_enabled).clicked();
    (left, right)
}

/// `.cross-sync-direction-option`: radio ring + title + detail.
fn direction_option(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    detail: &str,
    checked: bool,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> bool {
    let width = ui.available_width();
    let text_w = width - 26.0 - 2.0 - 16.0 - 12.0;
    let detail_galley = ui.painter().layout_job(paragraph(
        detail,
        sans(11.0, 400),
        theme.palette.text_secondary,
        14.85,
        text_w,
    ));
    let text_h = 20.3 + 3.0 + detail_galley.size().y;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, text_h + 26.0), Sense::hover());
    let response = ui
        .interact(rect, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        theme.palette.surface_strong,
        Stroke::new(
            1.0,
            if checked {
                theme.palette.accent
            } else {
                theme.palette.border
            },
        ),
        StrokeKind::Inside,
    );
    let center = Pos2::new(rect.left() + 14.0 + 8.0, rect.center().y);
    if checked {
        ui.painter()
            .circle_filled(center, 8.0, theme.palette.accent);
        ui.painter()
            .circle_filled(center, 2.0, theme.palette.surface_strong);
    } else {
        ui.painter().circle_stroke(
            center,
            7.0,
            Stroke::new(2.0, alpha(theme.palette.text_secondary, 0.45)),
        );
    }
    let tx = rect.left() + 14.0 + 16.0 + 12.0;
    let ty = rect.center().y - text_h / 2.0;
    line_text(
        ui,
        tx,
        ty,
        20.3,
        title,
        sans(14.0, 700),
        theme.palette.text,
        0.0,
    );
    ui.painter().galley(
        Pos2::new(tx, ty + 23.3),
        detail_galley,
        theme.palette.text_secondary,
    );
    response.clicked()
}

/// `.cross-sync-error`: error border and text, padding 16.
fn error_card(ui: &mut Ui, theme: &Theme, error: &str, layout: Layout) {
    let _ = layout;
    let color = error_color(theme);
    egui::Frame::new()
        .fill(theme.palette.surface)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let width = ui.available_width();
            let galley =
                ui.painter()
                    .layout_job(paragraph(error, sans(13.0, 400), color, 18.85, width));
            let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, color);
        });
}

/// `.cross-sync-devices-card`: heading with the count, then one row per device.
fn devices_card(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    now_millis: u64,
    show_pairing: bool,
    layout: Layout,
) {
    let lang = app.lang;
    let devices = app.sync_devices.clone();
    card(ui, theme, layout.pad(), |ui| {
        let step = if show_pairing {
            "3".to_owned()
        } else {
            devices.len().to_string()
        };
        card_heading(
            ui,
            theme,
            &step,
            lang.tr("Устройства", "Devices"),
            lang.tr(
                "Синхронизированные устройства и автосинхронизация по локальной сети.",
                "Paired devices and automatic sync over the local network.",
            ),
        );
        for (index, device) in devices.iter().enumerate() {
            if index > 0 {
                ui.add_space(8.0);
            }
            device_row(ui, app, theme, actions, device, now_millis);
        }
    });
}

/// `.cross-sync-device-row`: head (icon, name, last seen, chevron) + details when open.
fn device_row(
    ui: &mut Ui,
    app: &mut AppView,
    theme: &Theme,
    actions: &mut Vec<Action>,
    device: &SyncDeviceRow,
    now_millis: u64,
) {
    let lang = app.lang;
    let busy = app.sync_session.busy;
    let open = app.sync_expanded.as_deref() == Some(device.id.as_str());
    let hint_id = egui::Id::unique(("sync-now-hint", device.id.as_str()));
    let show_hint = ui
        .data(|data| data.get_temp::<bool>(hint_id))
        .unwrap_or(false);
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // Head: padding 3/5, icon 36, gap 12, meta, chevron 18.
            let (head, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
            let icon = Rect::from_min_size(
                Pos2::new(head.left() + 5.0, head.top() + 3.0),
                Vec2::splat(36.0),
            );
            chip_box(ui, theme, icon, 12);
            crate::icons::paint(
                ui,
                platform_icon(&device.platform),
                Rect::from_center_size(icon.center(), Vec2::splat(25.0)),
                theme.palette.text,
            );
            let mx = icon.right() + 12.0;
            let my = head.center().y - (20.3 + 1.0 + 15.95) / 2.0;
            line_text(
                ui,
                mx,
                my,
                20.3,
                &device.name,
                sans(14.0, 700),
                theme.palette.text,
                0.0,
            );
            let os = if device.os_name.is_empty() {
                lang.tr("Устройство", "Device").to_owned()
            } else {
                device.os_name.clone()
            };
            line_text(
                ui,
                mx,
                my + 21.3,
                15.95,
                &format!("{os} · {}", last_seen(now_millis, device.last_seen_ms, lang)),
                sans(11.0, 400),
                theme.palette.text_secondary,
                0.0,
            );
            let chevron = Rect::from_center_size(
                Pos2::new(head.right() - 5.0 - 9.0, head.center().y),
                Vec2::splat(18.0),
            );
            let chevron_color = theme.palette.text_secondary;
            if open {
                // rotate(180deg): paint the chevron flipped vertically.
                let image = egui::Image::from_bytes(
                    "bytes://icon/sync-chevron-up.svg",
                    crate::icons::svg("sync-chevron")
                        .unwrap_or_default()
                        .replace("currentColor", "#ffffff")
                        .replace("m6 9 6 6 6-6", "m6 15 6-6 6 6")
                        .into_bytes(),
                );
                image
                    .tint(chevron_color)
                    .fit_to_exact_size(chevron.size())
                    .paint_at(ui, chevron);
            } else {
                crate::icons::paint(ui, "sync-chevron", chevron, chevron_color);
            }
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.sync_expanded = if open { None } else { Some(device.id.clone()) };
            }
            if !open {
                return;
            }

            ui.add_space(4.0);
            // `.cross-sync-device-details`: dashed top border, padding 9/5/4, gap 12.
            let top = ui.cursor().top();
            let left = ui.max_rect().left();
            let right = ui.max_rect().right();
            dashed(ui, left, right, top, alpha(theme.palette.text, 0.12));
            ui.add_space(10.0);
            let inner = ui.available_width() - 10.0;
            ui.horizontal(|ui| {
                ui.add_space(5.0);
                ui.vertical(|ui| {
                    ui.set_width(inner);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let added = crate::format::epoch_date(device.created_at_ms as i64);
                    let synced = if device.last_seen_ms == 0 {
                        "—".to_owned()
                    } else {
                        date_time(device.last_seen_ms)
                    };
                    let specs = [
                        format!(
                            "Nimbo {}",
                            if device.app_version.is_empty() {
                                "—"
                            } else {
                                &device.app_version
                            }
                        ),
                        platform_label(&device.platform).to_owned(),
                        format!("{} {added}", lang.tr("Добавлено", "Added")),
                        format!("{} {synced}", lang.tr("Синхронизировано", "Synced")),
                    ];
                    spec_chips(ui, theme, &specs);
                    if device.subscriptions > 0 {
                        ui.add_space(12.0);
                        let count = device.subscriptions as u64;
                        let label = if lang.is_ru() {
                            format!(
                                "На устройстве {count} {}",
                                crate::i18n::ru_plural(count, "подписка", "подписки", "подписок")
                            )
                        } else {
                            format!(
                                "{count} {} on the device",
                                if count == 1 { "subscription" } else { "subscriptions" }
                            )
                        };
                        subs_label(ui, theme, &label);
                        if !device.subscription_names.is_empty() {
                            ui.add_space(7.0);
                            subscription_chips(
                                ui,
                                theme,
                                lang,
                                &device.subscription_names,
                                device.subscriptions as usize,
                            );
                        }
                    }
                    ui.add_space(12.0);
                    // `.cross-sync-device-categories`: label, five toggles, auto sync.
                    subs_label(
                        ui,
                        theme,
                        lang.tr("Синхронизировать с этим устройством", "Sync with this device"),
                    );
                    let short = [
                        lang.tr("Ссылки и названия", "Links and names"),
                        lang.tr("Тема и акцентный цвет", "Theme and accent colour"),
                        lang.tr("Kill Switch и сеть", "Kill Switch and network"),
                        lang.tr("Обновления и интервалы", "Updates and intervals"),
                        lang.tr("Свои правила", "Your rules"),
                    ];
                    for (index, detail) in short.into_iter().enumerate() {
                        ui.add_space(if index == 0 { 7.0 } else { 8.0 });
                        let mut value = device.categories[index];
                        if sync_option(
                            ui,
                            theme,
                            category_title(lang, index),
                            detail,
                            &mut value,
                            OptionKind::Device,
                            !busy,
                            ("sync-dev-cat", device.id.as_str(), index),
                        ) {
                            let mut categories = device.categories;
                            categories[index] = value;
                            actions.push(Action::SetSyncDeviceCategories(
                                device.id.clone(),
                                categories,
                            ));
                        }
                    }
                    ui.add_space(9.0);
                    let mut auto = device.auto_sync;
                    if sync_option(
                        ui,
                        theme,
                        lang.tr("Автосинхронизация", "Auto sync"),
                        lang.tr(
                            "Обновлять данные автоматически, без кнопки",
                            "Refresh data automatically, without pressing a button",
                        ),
                        &mut auto,
                        OptionKind::AutoSync,
                        !busy,
                        ("sync-auto", device.id.as_str()),
                    ) {
                        actions.push(Action::SetSyncAuto(device.id.clone(), auto));
                    }
                    ui.add_space(12.0);
                    let allowed=app.remote.as_ref().filter(|(id,_)|id==&device.id);
                    let label=if let Some((_,secs))=allowed{
                        format!("Nimbo Remote  ·  {}  {:02}:{:02}",lang.tr("Отключить","Revoke"),secs/60,secs%60)
                    }else{lang.tr("Nimbo Remote  ·  Разрешить на 15 мин","Nimbo Remote  ·  Allow for 15 min").to_string()};
                    ui.label(egui::RichText::new(lang.tr("С телефона можно будет подключать и отключать VPN на ПК и менять сервер.","This phone can start or stop the PC VPN and switch servers.")).size(12.).color(theme.palette.text_secondary));
                    ui.add_space(6.);
                    if ui.add_sized([inner,40.],egui::Button::new(label).corner_radius(12.)).clicked(){
                        actions.push(Action::RemoteAccess(allowed.is_none().then(||device.id.clone())));
                    }
                    ui.add_space(12.);
                    // Actions: "Sync now" (primary) left, "Remove" (surface, error text) right.
                    let (row, _) = ui.allocate_exact_size(Vec2::new(inner, 44.0), Sense::hover());
                    let now_label = ui.painter().layout_no_wrap(
                        lang.tr("Синхронизировать", "Sync now").into(),
                        sans(12.0, 650),
                        on_primary(theme),
                    );
                    let now_rect = Rect::from_min_size(
                        row.min,
                        Vec2::new(now_label.size().x + 26.0 + 22.0, 44.0),
                    );
                    if icon_button(
                        ui,
                        theme,
                        now_rect,
                        now_label,
                        "sync-now",
                        true,
                        ("sync-now", device.id.as_str()),
                    )
                    .clicked()
                    {
                        ui.data_mut(|data| data.insert_temp(hint_id, true));
                    }
                    let remove_label = ui.painter().layout_no_wrap(
                        lang.tr("Удалить", "Remove").into(),
                        sans(12.0, 650),
                        error_color(theme),
                    );
                    let width = remove_label.size().x + 26.0 + 22.0;
                    let remove_rect = Rect::from_min_size(
                        Pos2::new(row.right() - width, row.top()),
                        Vec2::new(width, 44.0),
                    );
                    if icon_button(
                        ui,
                        theme,
                        remove_rect,
                        remove_label,
                        "sync-remove",
                        false,
                        ("sync-remove", device.id.as_str()),
                    )
                    .on_hover_text(lang.tr(
                        "Удалить устройство и отключить синхронизацию",
                        "Remove the device and stop syncing",
                    ))
                    .clicked()
                    {
                        actions.push(Action::SyncRemoveDevice(device.id.clone()));
                    }
                    if show_hint {
                        ui.add_space(12.0);
                        let job = paragraph(
                            lang.tr(
                                "Nimbo на Android сам подключается к этому компьютеру. Откройте приложение на телефоне (Настройки → Синхронизация) — данные обновятся автоматически.",
                                "Nimbo on Android connects to this computer on its own. Open the app on the phone (Settings → Sync) and the data refreshes automatically.",
                            ),
                            sans(11.5, 400),
                            theme.palette.text,
                            17.25,
                            inner - 22.0,
                        );
                        let galley = ui.painter().layout_job(job);
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(inner, galley.size().y + 18.0),
                            Sense::hover(),
                        );
                        chip_box(ui, theme, rect, 11);
                        ui.painter().galley(
                            rect.min + Vec2::new(11.0, 9.0),
                            galley,
                            theme.palette.text,
                        );
                    }
                    ui.add_space(4.0);
                });
            });
        });
}

/// `.cross-sync-subs-label`: 11 px / 650, dim, uppercase, letter-spacing .04em.
fn subs_label(ui: &mut Ui, theme: &Theme, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
    line_text(
        ui,
        rect.left(),
        rect.top(),
        16.0,
        &text.to_uppercase(),
        sans(11.0, 650),
        theme.palette.text_secondary,
        0.44,
    );
}

/// `.cross-sync-subscription-chips`: up to six names (max 180 px, ellipsis) + "+N more".
fn subscription_chips(ui: &mut Ui, theme: &Theme, lang: Lang, names: &[String], total: usize) {
    let origin = ui.cursor().min;
    let max_w = ui.available_width();
    let shown = &names[..names.len().min(6)];
    let hidden = total.saturating_sub(shown.len());
    let mut items: Vec<(String, bool)> = shown.iter().map(|name| (name.clone(), false)).collect();
    if hidden > 0 {
        items.push((
            if lang.is_ru() {
                format!("+{hidden} ещё")
            } else {
                format!("+{hidden} more")
            },
            true,
        ));
    }
    let (mut x, mut y) = (0.0, 0.0);
    let height = 14.5 + 12.0 + 2.0;
    for (text, more) in items {
        let (font, color) = if more {
            (sans(10.0, 750), theme.palette.accent)
        } else {
            (sans(10.0, 400), theme.palette.text)
        };
        let mut job = LayoutJob::single_section(
            text,
            egui::TextFormat {
                font_id: font,
                color,
                ..Default::default()
            },
        );
        job.wrap.max_width = 180.0 - 20.0;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let galley = ui.painter().layout_job(job);
        let size = Vec2::new(galley.size().x + 20.0, height);
        if x > 0.0 && x + size.x > max_w {
            x = 0.0;
            y += size.y + 6.0;
        }
        let rect = Rect::from_min_size(origin + Vec2::new(x, y), size);
        chip_box(ui, theme, rect, 10);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
        x += size.x + 6.0;
    }
    ui.allocate_exact_size(Vec2::new(max_w, y + height), Sense::hover());
}

#[derive(Clone, Copy, PartialEq)]
enum OptionKind {
    Plain,
    Device,
    AutoSync,
}

/// `.cross-sync-option`: 64 px row (padding 12/0), title 14/700, detail 11, 43×25 switch.
#[allow(clippy::too_many_arguments)]
fn sync_option(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    detail: &str,
    value: &mut bool,
    kind: OptionKind,
    enabled: bool,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> bool {
    let width = ui.available_width();
    let detail_job = paragraph(
        detail,
        sans(11.0, 400),
        theme.palette.text_secondary,
        14.85,
        width - 2.0 - 14.0 - 44.0,
    );
    let detail_galley = ui.painter().layout_job(detail_job);
    let text_h = 20.3 + 3.0 + detail_galley.size().y;
    let height = (text_h + 26.0).max(64.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with(id), sense);
    // `.is-disabled`: opacity .72.
    let fade = |color: Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(0.72)
        }
    };
    let (fill, radius) = match kind {
        OptionKind::Plain => (theme.palette.surface, 16),
        OptionKind::Device => (theme.palette.surface, 13),
        OptionKind::AutoSync => (theme.palette.surface_strong, 13),
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
    if kind == OptionKind::AutoSync && !*value {
        dashed_rect(ui, rect, radius as f32, theme.palette.border);
    } else {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0, theme.palette.border),
            StrokeKind::Inside,
        );
    }
    let tx = rect.left() + 1.0;
    let ty = rect.center().y - text_h / 2.0;
    line_text(
        ui,
        tx,
        ty,
        20.3,
        title,
        sans(14.0, 700),
        fade(theme.palette.text),
        0.0,
    );
    ui.painter().galley(
        Pos2::new(tx, ty + 23.3),
        detail_galley,
        fade(theme.palette.text_secondary),
    );

    let clicked = enabled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
    if clicked {
        *value = !*value;
    }
    let track = Rect::from_min_size(
        Pos2::new(rect.right() - 1.0 - 43.0, rect.center().y - 12.5),
        Vec2::new(43.0, 25.0),
    );
    let t = ui.ctx().animate_bool_with_time(
        ui.scope_id()
            .with("switch")
            .with(track.min.x as i32)
            .with(track.min.y as i32),
        *value,
        0.2,
    );
    let off = alpha(theme.palette.text_secondary, 0.25);
    let on = theme.palette.accent;
    let track_fill = if t >= 1.0 {
        on
    } else if t <= 0.0 {
        off
    } else {
        crate::widgets::lerp_color(off, on, t)
    };
    ui.painter()
        .rect_filled(track, CornerRadius::same(13), fade(track_fill));
    let knob_on = on_primary(theme);
    let knob = crate::widgets::lerp_color(Color32::WHITE, knob_on, t);
    ui.painter().circle_filled(
        Pos2::new(track.left() + 3.0 + 9.5 + 18.0 * t, track.center().y),
        9.5,
        fade(knob),
    );
    clicked
}

/// `.cross-sync-device-specs span`: padding 4/9, radius 9, 11 px dim, text 6 % fill.
fn spec_chips(ui: &mut Ui, theme: &Theme, specs: &[String]) {
    let origin = ui.cursor().min;
    let max_w = ui.available_width();
    let fill = alpha(theme.palette.text, 0.06);
    let (mut x, mut y) = (0.0, 0.0);
    for spec in specs {
        let galley = ui.painter().layout_no_wrap(
            spec.clone(),
            sans(11.0, 400),
            theme.palette.text_secondary,
        );
        let size = Vec2::new(galley.size().x + 20.0, 25.95);
        if x > 0.0 && x + size.x > max_w {
            x = 0.0;
            y += size.y + 6.0;
        }
        let rect = Rect::from_min_size(origin + Vec2::new(x, y), size);
        ui.painter().rect(
            rect,
            CornerRadius::same(9),
            fill,
            Stroke::new(1.0, theme.palette.border),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            theme.palette.text_secondary,
        );
        x += size.x + 6.0;
    }
    ui.allocate_exact_size(Vec2::new(max_w, y + 25.95), Sense::hover());
}

/// `.cross-sync-card-heading`: step badge 30 px, h2 18 px Manrope, dim paragraph; 18 px below.
fn card_heading(ui: &mut Ui, theme: &Theme, step: &str, title: &str, detail: &str) {
    let width = ui.available_width();
    let text_w = width - 30.0 - 13.0;
    let job = paragraph(
        detail,
        sans(13.0, 400),
        theme.palette.text_secondary,
        19.5,
        text_w,
    );
    let galley = ui.painter().layout_job(job);
    let height = (26.1 + 5.0 + galley.size().y).max(30.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let badge = Rect::from_min_size(rect.min, Vec2::splat(30.0));
    chip_box(ui, theme, badge, 11);
    let step_galley = ui
        .painter()
        .layout_no_wrap(step.into(), sans(13.0, 800), theme.palette.text);
    ui.painter().galley(
        badge.center() - step_galley.size() / 2.0,
        step_galley,
        theme.palette.text,
    );
    let tx = badge.right() + 13.0;
    line_text(
        ui,
        tx,
        rect.top(),
        26.1,
        title,
        display(18.0, 400),
        theme.palette.text,
        -0.396,
    );
    ui.painter().galley(
        Pos2::new(tx, rect.top() + 31.1),
        galley,
        theme.palette.text_secondary,
    );
    ui.add_space(18.0);
}

/// `.universal-surface.cross-sync-card`: surface, 1 px border, radius 18, padding 20 (16 on phones).
fn card<R>(ui: &mut Ui, theme: &Theme, pad: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme.palette.surface)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(pad as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add(ui)
        })
        .inner
}

/// `--color-card` box with a 1 px border (step badge, icons, excluded note…).
fn chip_box(ui: &Ui, theme: &Theme, rect: Rect, radius: u8) {
    ui.painter().rect(
        rect,
        CornerRadius::same(radius),
        theme.palette.surface_strong,
        Stroke::new(1.0, theme.palette.border),
        StrokeKind::Inside,
    );
}

/// `.cross-sync-primary`: accent fill, 44 px, radius 12, 13 px / 750; opacity .45 when disabled.
fn primary(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    galley: Arc<egui::Galley>,
    id: &str,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with(id), sense);
    let mut fill = if enabled && response.hovered() {
        theme.palette.accent.gamma_multiply(0.92)
    } else {
        theme.palette.accent
    };
    let mut text = on_primary(theme);
    if !enabled {
        fill = fill.gamma_multiply(0.45);
        text = text.gamma_multiply(0.45);
    }
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, text);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// `.cross-sync-secondary`: surface fill, border, 44 px, radius 12.
fn secondary(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    galley: Arc<egui::Galley>,
    id: &str,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with(id), sense);
    let fill = if enabled && response.hovered() {
        theme.palette.surface_strong
    } else {
        theme.palette.surface
    };
    let factor = if enabled { 1.0 } else { 0.45 };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill.gamma_multiply(factor),
        Stroke::new(1.0, theme.palette.border.gamma_multiply(factor)),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        theme.palette.text.gamma_multiply(factor),
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// `.cross-sync-sync-now` (primary) / `.cross-sync-remove` (surface, error text) with a 15 px icon.
fn icon_button(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    galley: Arc<egui::Galley>,
    icon: &str,
    primary: bool,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    let (fill, color) = if primary {
        (theme.palette.accent, on_primary(theme))
    } else {
        (theme.palette.surface, error_color(theme))
    };
    let fill = if response.hovered() {
        fill.gamma_multiply(0.92)
    } else {
        fill
    };
    let stroke = if primary {
        Stroke::NONE
    } else {
        Stroke::new(1.0, theme.palette.border)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    let content_w = 15.0 + 7.0 + galley.size().x;
    let x = rect.center().x - content_w / 2.0;
    crate::icons::paint(
        ui,
        icon,
        Rect::from_min_size(Pos2::new(x, rect.center().y - 7.5), Vec2::splat(15.0)),
        color,
    );
    ui.painter().galley(
        Pos2::new(x + 22.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn dashed(ui: &Ui, left: f32, right: f32, y: f32, color: Color32) {
    let mut x = left;
    while x < right {
        let end = (x + 3.0).min(right);
        ui.painter().line_segment(
            [Pos2::new(x, y + 0.5), Pos2::new(end, y + 0.5)],
            Stroke::new(1.0, color),
        );
        x += 6.0;
    }
}

fn dashed_rect(ui: &Ui, rect: Rect, radius: f32, color: Color32) {
    let r = rect.shrink(0.5);
    dashed(
        ui,
        r.left() + radius,
        r.right() - radius,
        r.top() - 0.5,
        color,
    );
    dashed(
        ui,
        r.left() + radius,
        r.right() - radius,
        r.bottom() - 0.5,
        color,
    );
    let mut y = r.top() + radius;
    while y < r.bottom() - radius {
        let end = (y + 3.0).min(r.bottom() - radius);
        for x in [r.left(), r.right()] {
            ui.painter().line_segment(
                [Pos2::new(x, y), Pos2::new(x, end)],
                Stroke::new(1.0, color),
            );
        }
        y += 6.0;
    }
    // Rounded corners stay solid: dashes on a 13 px arc read as noise.
    let stroke = Stroke::new(1.0, color);
    for (center, start) in [
        (
            Pos2::new(r.left() + radius, r.top() + radius),
            std::f32::consts::PI,
        ),
        (
            Pos2::new(r.right() - radius, r.top() + radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (Pos2::new(r.right() - radius, r.bottom() - radius), 0.0),
        (
            Pos2::new(r.left() + radius, r.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ] {
        let points: Vec<Pos2> = (0..=8)
            .map(|i| {
                let a = start + std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
                center + Vec2::new(a.cos(), a.sin()) * radius
            })
            .collect();
        ui.painter().add(egui::Shape::line(points, stroke));
    }
}

/// CSS `color-mix(in srgb, color N%, transparent)`.
fn alpha(color: Color32, amount: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (amount * 255.0).round() as u8,
    )
}

fn on_primary(theme: &Theme) -> Color32 {
    if theme.dark {
        theme.palette.background
    } else {
        Color32::WHITE
    }
}

/// `--color-status-error`.
fn error_color(_theme: &Theme) -> Color32 {
    Color32::from_rgb(0xff, 0x7a, 0x7a)
}

fn platform_icon(platform: &str) -> &'static str {
    match platform.to_lowercase().as_str() {
        "ios" | "iphone" | "ipad" | "apple" => "sync-apple",
        "android" => "sync-android",
        _ => "sync-desktop",
    }
}

fn platform_label(platform: &str) -> &'static str {
    match platform.to_lowercase().as_str() {
        "android" => "Android",
        "ios" | "iphone" | "ipad" => "iOS",
        _ => "Desktop",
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

fn paragraph(text: &str, font: FontId, color: Color32, line_height: f32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font,
            color,
            line_height: Some(line_height),
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    job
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

#[allow(clippy::too_many_arguments)]
fn centred_text(
    ui: &Ui,
    cx: f32,
    top: f32,
    line_height: f32,
    text: &str,
    font: FontId,
    color: Color32,
    spacing: f32,
) {
    let galley = ui.painter().layout_job(spaced(text, font, color, spacing));
    let pos = Pos2::new(
        cx - galley.size().x / 2.0,
        top + (line_height - galley.size().y) / 2.0,
    );
    ui.painter().galley(pos, galley, color);
}

/// React `formatLastSeen`.
fn last_seen(now_millis: u64, at_ms: u64, lang: Lang) -> String {
    if at_ms == 0 {
        return lang.tr("ещё не синхронизировалось", "never synced").into();
    }
    let seconds = now_millis.saturating_sub(at_ms) / 1000;
    if seconds < 60 {
        return lang.tr("в сети · только что", "online · just now").into();
    }
    if seconds < 3_600 {
        return format!(
            "{} {} {}",
            lang.tr("синхронизировано", "synced"),
            seconds / 60,
            lang.tr("мин назад", "min ago")
        );
    }
    let hours = seconds / 3_600;
    if hours < 24 {
        return format!(
            "{} {hours} {}",
            lang.tr("синхронизировано", "synced"),
            lang.tr("ч назад", "h ago")
        );
    }
    format!(
        "{} {}",
        lang.tr("синхронизировано", "synced"),
        date_time(at_ms)
    )
}

/// `toLocaleString("ru")`: `dd.mm.yyyy, hh:mm:ss` in the device time zone.
fn date_time(at_ms: u64) -> String {
    let second_of_day = crate::format::local_ms(at_ms as i64).rem_euclid(86_400_000) / 1000;
    format!(
        "{}, {:02}:{:02}:{:02}",
        crate::format::epoch_date(at_ms as i64),
        second_of_day / 3600,
        second_of_day / 60 % 60,
        second_of_day % 60
    )
}
