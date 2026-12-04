//! Statistics area: traffic, active connections and tunnel logs.
//!
//! Mirrors the React routes `/statistics`, `/connections` and `/tunnel-logs`
//! (Signal style): the shared `.app-activity-nav` strip, then each page. All
//! geometry comes from `tools/design-parity/react-styles/*-{statistics,connections,
//! tunnel-logs}.json`, so most blocks are laid out at fixed offsets and painted.

use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, FontId, Galley, Id, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::i18n::Lang;
use crate::model::{Action, AppView, ConnState, ConnectionRow, LogRow, StatsRange, StatsTab};
use crate::screens::scroll_page;
use crate::theme::{display, sans, Theme};

// ------------------------------------------------------------------ tokens

/// Signal colour roles used by these pages (`--color-*`).
#[derive(Clone, Copy)]
struct Ink {
    dark: bool,
    surface: Color32,
    card: Color32,
    border: Color32,
    strong: Color32,
    text: Color32,
    dim: Color32,
    accent: Color32,
    on_accent: Color32,
    accent_bright: Color32,
}

impl Ink {
    fn new(theme: &Theme) -> Self {
        let p = &theme.palette;
        Ink {
            dark: theme.dark,
            surface: p.surface,
            card: p.surface_strong,
            border: p.border,
            strong: crate::theme::border_strong(theme),
            text: p.text,
            dim: p.text_secondary,
            accent: p.accent,
            on_accent: if theme.dark {
                p.background
            } else {
                Color32::WHITE
            },
            accent_bright: if theme.dark {
                Color32::from_rgb(0xe3, 0xe1, 0xef)
            } else {
                Color32::from_rgb(0x67, 0x67, 0x67)
            },
        }
    }
}

fn alpha(color: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (a * 255.0).round() as u8)
}

/// A CSS text style: font, colour, letter spacing and line height.
#[derive(Clone)]
struct Txt {
    font: FontId,
    color: Color32,
    spacing: f32,
    line: f32,
}

impl Txt {
    fn sans(size: f32, weight: u16, color: Color32) -> Self {
        Txt {
            font: sans(size, weight),
            color,
            spacing: 0.0,
            line: (size * 1.45).round_ties_even_px(),
        }
    }
    fn display(size: f32, weight: u16, color: Color32) -> Self {
        Txt {
            font: display(size, weight),
            color,
            spacing: 0.0,
            line: size * 1.4,
        }
    }
    fn mono(size: f32, color: Color32) -> Self {
        Txt {
            font: FontId::new(size, egui::FontFamily::Monospace),
            color,
            spacing: 0.0,
            line: size * 1.55,
        }
    }
    fn ls(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
    fn lh(mut self, line: f32) -> Self {
        self.line = line;
        self
    }
}

trait PxRound {
    fn round_ties_even_px(self) -> f32;
}

impl PxRound for f32 {
    /// Browsers keep fractional line heights; we only snap tiny float noise.
    fn round_ties_even_px(self) -> f32 {
        (self * 100.0).round() / 100.0
    }
}

fn layout(ui: &Ui, text: &str, style: &Txt, wrap: Option<f32>, ellipsis: bool) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: style.font.clone(),
            color: style.color,
            extra_letter_spacing: style.spacing,
            line_height: Some(style.line),
            ..Default::default()
        },
    );
    if let Some(width) = wrap {
        job.wrap.max_width = width.max(1.0);
        if ellipsis {
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
        }
    }
    ui.painter().layout_job(job)
}

/// Paints `text` with its CSS line box starting at `pos`; returns the box.
fn text_at(ui: &Ui, pos: Pos2, text: &str, style: &Txt) -> Rect {
    let galley = layout(ui, text, style, None, false);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, style.color);
    rect
}

/// Same, right-aligned to `right`.
fn text_right(ui: &Ui, right: f32, top: f32, text: &str, style: &Txt) -> Rect {
    let galley = layout(ui, text, style, None, false);
    let pos = pos2(right - galley.size().x, top);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, style.color);
    rect
}

/// Same, horizontally centred on `cx`.
fn text_center(ui: &Ui, cx: f32, top: f32, text: &str, style: &Txt) -> Rect {
    let galley = layout(ui, text, style, None, false);
    let pos = pos2(cx - galley.size().x / 2.0, top);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, style.color);
    rect
}

/// Wrapped paragraph; returns its height.
fn paragraph(ui: &Ui, pos: Pos2, width: f32, text: &str, style: &Txt, centered: bool) -> f32 {
    let galley = layout(ui, text, style, Some(width), false);
    let height = galley.size().y;
    if centered {
        // Centre every row like `text-align: center`.
        for row in &galley.rows {
            let row_galley = layout(ui, &row.text(), style, None, false);
            let x = pos.x + (width - row_galley.size().x) / 2.0;
            ui.painter()
                .galley(pos2(x, pos.y + row.pos.y), row_galley, style.color);
        }
    } else {
        ui.painter().galley(pos, galley, style.color);
    }
    height
}

/// One line truncated with an ellipsis to `width`.
fn text_clipped(ui: &Ui, pos: Pos2, width: f32, text: &str, style: &Txt) -> Rect {
    let galley = layout(ui, text, style, Some(width), true);
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, style.color);
    rect
}

fn text_width(ui: &Ui, text: &str, style: &Txt) -> f32 {
    layout(ui, text, style, None, false).size().x
}

fn icon(ui: &Ui, id: &str, center: Pos2, size: f32, color: Color32) {
    crate::icons::paint(
        ui,
        id,
        Rect::from_center_size(center, Vec2::splat(size)),
        color,
    );
}

fn click(ui: &Ui, rect: Rect, salt: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let response = ui.interact(
        rect,
        Id::unique(("nimbo-stats-click", salt)),
        Sense::click(),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// `.btn` of the Signal style: 12/600, padding 10×16, radius 12, card fill.
fn btn_width(ui: &Ui, label: &str) -> f32 {
    text_width(ui, label, &Txt::sans(12.0, 600, Color32::WHITE).lh(17.4)) + 34.0
}

fn btn(ui: &Ui, ink: &Ink, rect: Rect, label: &str, pressed: bool, salt: &str) -> Response {
    let response = click(ui, rect, salt);
    let (fill, stroke, color) = if pressed {
        (ink.accent, ink.accent, ink.on_accent)
    } else if response.hovered() {
        (ink.card, ink.strong, ink.text)
    } else {
        (ink.card, ink.border, ink.text)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    let style = Txt::sans(12.0, 600, color).lh(17.4);
    text_center(
        ui,
        rect.center().x,
        rect.center().y - style.line / 2.0 + 1.0,
        label,
        &style,
    );
    response
}

/// Round 44 px icon button (`.connections-icon-button`, `.tunnel-logs-icon-btn`).
#[allow(clippy::too_many_arguments)]
fn round_icon_button(
    ui: &Ui,
    ink: &Ink,
    rect: Rect,
    id: &str,
    size: f32,
    color: Color32,
    enabled: bool,
    tip: &str,
) -> Response {
    let response = click(ui, rect, id).on_hover_text(tip);
    let fade = if enabled { 1.0 } else { 0.45 };
    let border = if enabled && response.hovered() {
        ink.dim
    } else {
        ink.strong
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(22),
        alpha(ink.text, 0.04 * fade),
        Stroke::new(1.0, border.gamma_multiply(fade)),
        StrokeKind::Inside,
    );
    icon(ui, id, rect.center(), size, color.gamma_multiply(fade));
    response
}

// ------------------------------------------------------------------ formatting

/// `formatBytes` of `apps/ui/src/lib/api.ts` (English units in every locale).
fn fmt_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        let rounded = (bytes * 100.0).round() / 100.0;
        return format!("{} B", trim_number(rounded));
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut value = bytes / 1024.0;
    let mut index = 0;
    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    let digits = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    format!("{value:.digits$} {}", units[index])
}

fn trim_number(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn opt_bytes(value: Option<u64>) -> String {
    value.map_or_else(|| "—".to_owned(), |v| fmt_bytes(v as f64))
}

/// `Intl.NumberFormat(locale, {style: "percent", maximumFractionDigits: 1})`.
fn percent(lang: Lang, share: f64) -> String {
    let value = (share * 1000.0).round() / 10.0;
    let mut text = format!("{value:.1}");
    if text.ends_with(".0") {
        text.truncate(text.len() - 2);
    }
    if lang.is_ru() {
        format!("{}\u{a0}%", text.replace('.', ","))
    } else {
        format!("{text}%")
    }
}

fn count_label(lang: Lang, value: u64) -> String {
    let digits = value.to_string();
    if digits.len() <= 3 {
        return digits;
    }
    let separator = if lang.is_ru() { "\u{a0}" } else { "," };
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(ch);
    }
    out
}

// ------------------------------------------------------------------ page

/// Viewport width for React's media queries (`max-width: …px`).
#[derive(Clone, Copy)]
struct Bp {
    vw: f32,
}

impl Bp {
    fn of(ui: &Ui) -> Self {
        Bp {
            vw: ui.ctx().content_rect().width(),
        }
    }
    fn le(self, px: f32) -> bool {
        self.vw <= px
    }
    /// `.secondary-page { gap }`: 24, 18 at ≤767.
    fn page_gap(self) -> f32 {
        if self.le(767.0) {
            18.0
        } else {
            24.0
        }
    }
    /// Padding + border of `.statistics-chart/-apps/-sessions` and connections sections.
    fn section_pad(self, wide: f32) -> f32 {
        if self.le(767.0) {
            17.0
        } else {
            wide
        }
    }
}

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let ink = Ink::new(&app.theme);
    scroll_page(ui, "statistics", |ui| {
        activity_nav(ui, app, &ink, actions);
        match app.stats_tab {
            StatsTab::Traffic => traffic_page(ui, app, &ink, actions),
            StatsTab::Connections => connections_page(ui, app, &ink, actions),
            StatsTab::Logs => logs_page(ui, app, &ink, actions),
        }
        ui.add_space(24.0);
    });
    confirm_dialogs(ui, app, &ink, actions);
}

/// Reserves `height` px of the flow at the cursor and returns that rect.
fn block(ui: &mut Ui, height: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    rect
}

/// `flex-wrap: wrap` of fixed-height items: (x, y) offsets and the total height.
fn flow(widths: &[f32], avail: f32, gap_x: f32, gap_y: f32, height: f32) -> (Vec<Vec2>, f32) {
    let mut out = Vec::with_capacity(widths.len());
    let (mut x, mut y) = (0.0, 0.0);
    for &w in widths {
        if x > 0.0 && x + w > avail + 0.5 {
            x = 0.0;
            y += height + gap_y;
        }
        out.push(vec2(x, y));
        x += w + gap_x;
    }
    let total = if widths.is_empty() { 0.0 } else { y + height };
    (out, total)
}

/// `.app-activity-nav`: three links, 44 px, gap 4, margin-bottom 20; at ≤480 the
/// links share the row equally (`flex: 1 1 0`, 11 px labels).
fn activity_nav(ui: &mut Ui, app: &mut AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let narrow = Bp::of(ui).le(480.0);
    let row = block(ui, 44.0);
    ui.add_space(20.0 - ui.spacing().item_spacing.y);
    let tabs = [
        (StatsTab::Traffic, "eb56aae6"),
        (StatsTab::Connections, "25f952f6"),
        (StatsTab::Logs, "5e460c08"),
    ];
    let style = if narrow {
        Txt::sans(11.0, 400, ink.text).lh(15.95)
    } else {
        Txt::sans(13.0, 400, ink.text).lh(18.85)
    };
    let gap_x = if narrow { 2.0 } else { 4.0 };
    let icon_gap = if narrow { 5.0 } else { 8.0 };
    let equal = (row.width() - 2.0 * gap_x) / 3.0;
    let mut x = row.left();
    for (tab, id) in tabs {
        let label = tab.label(app.lang);
        let content = 18.0 + icon_gap + text_width(ui, label, &style);
        let width = if narrow { equal } else { 12.0 + content + 12.0 };
        let rect = Rect::from_min_size(pos2(x, row.top()), vec2(width, 44.0));
        let response = click(ui, rect, ("activity", label));
        let active = app.stats_tab == tab;
        let color = if active || response.hovered() {
            ink.text
        } else {
            ink.dim
        };
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(10), ink.card);
        }
        let start = rect.center().x - content / 2.0;
        icon(ui, id, pos2(start + 9.0, rect.center().y), 18.0, color);
        text_at(
            ui,
            pos2(
                start + 18.0 + icon_gap,
                rect.center().y - style.line / 2.0 - 0.6,
            ),
            label,
            &Txt {
                color,
                ..style.clone()
            },
        );
        if response.clicked() && !active {
            app.stats_tab = tab;
            actions.push(match tab {
                StatsTab::Logs => Action::RefreshLogs,
                _ => Action::RefreshStats,
            });
        }
        x += width + gap_x;
    }
}

/// `.secondary-header`: eyebrow, h1, description. `action` is the size of the
/// actions block: bottom-right when wide, under the text (gap 16) at ≤767.
/// Returns where the actions go.
fn secondary_header(
    ui: &mut Ui,
    ink: &Ink,
    lang: Lang,
    title: &str,
    description: &str,
    action: Option<Vec2>,
) -> Option<Rect> {
    let column = Bp::of(ui).le(767.0);
    let width = ui.available_width();
    let p = Txt::sans(13.0, 400, ink.dim).lh(21.45);
    let text_w = match action {
        Some(size) if !column => width - size.x - 24.0,
        _ => width,
    };
    let desc_h = layout(ui, description, &p, Some(text_w), false).size().y;
    let text_h = 89.0 - 21.45 + desc_h;
    let height = match action {
        Some(size) if column => text_h + 16.0 + size.y,
        Some(size) => text_h.max(size.y),
        None => text_h,
    };
    let rect = block(ui, height);
    let eyebrow = Txt::sans(10.0, 650, ink.dim).ls(1.4).lh(14.5);
    text_at(
        ui,
        pos2(rect.left(), rect.top() + 2.0),
        &lang.tr("Инструменты Nimbo", "Nimbo tools").to_uppercase(),
        &eyebrow,
    );
    let h1 = Txt::display(28.0, 650, ink.text).ls(-0.98).lh(35.0);
    text_at(ui, pos2(rect.left(), rect.top() + 25.0), title, &h1);
    paragraph(
        ui,
        pos2(rect.left(), rect.top() + 68.0),
        text_w,
        description,
        &p,
        false,
    );
    action.map(|size| {
        if column {
            Rect::from_min_size(pos2(rect.left(), rect.bottom() - size.y), size)
        } else {
            // Align vertically with the h1 heading row instead of sinking to the bottom corner.
            let top = (rect.top() + 25.0 + (35.0 - size.y) * 0.5).max(rect.top());
            Rect::from_min_size(pos2(rect.right() - size.x, top), size)
        }
    })
}
fn gap(ui: &mut Ui, px: f32) {
    ui.add_space(px - ui.spacing().item_spacing.y);
}

/// `.secondary-section-head`: h2 left, small count right.
fn section_head(ui: &Ui, ink: &Ink, rect: Rect, title: &str, aside: &str) {
    let h2 = Txt::display(16.0, 600, ink.text).ls(-0.352).lh(22.4);
    text_at(ui, rect.left_top(), title, &h2);
    let span = Txt::sans(12.0, 400, ink.dim).lh(17.4);
    text_right(ui, rect.right(), rect.top() + 2.5, aside, &span);
}

/// `StatePanel` (`.secondary-state`): mark, title, optional detail, centred.
/// Returns the height it occupies (`min_height` at least).
fn state_panel(
    ui: &Ui,
    ink: &Ink,
    rect: Rect,
    min_height: f32,
    mark: &str,
    title: &str,
    detail: Option<&str>,
) -> f32 {
    let h3 = Txt::display(15.0, 600, ink.text).ls(-0.33).lh(22.5);
    let p = Txt::sans(12.0, 400, ink.dim).lh(19.2);
    let text_width = (rect.width() - 40.0).min(640.0);
    let detail_height = detail
        .map(|d| layout(ui, d, &p, Some(text_width), false).size().y)
        .unwrap_or(0.0);
    let content = 40.0
        + 12.0
        + 22.5
        + if detail.is_some() {
            12.0 + detail_height
        } else {
            0.0
        };
    let height = (content + 60.0).max(min_height);
    let mut y = rect.top() + (height - content) / 2.0;
    let cx = rect.center().x;
    let mark_rect = Rect::from_min_size(pos2(cx - 20.0, y), Vec2::splat(40.0));
    ui.painter().rect_stroke(
        mark_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
    let mark_style = Txt::sans(13.0, 400, ink.dim).lh(18.85);
    text_center(ui, cx, mark_rect.center().y - 9.4, mark, &mark_style);
    y += 52.0;
    text_center(ui, cx, y, title, &h3);
    y += 22.5 + 12.0;
    if let Some(detail) = detail {
        paragraph(
            ui,
            pos2(cx - text_width / 2.0, y + 2.0),
            text_width,
            detail,
            &p,
            true,
        );
    }
    height
}

fn surface(ui: &Ui, ink: &Ink, rect: Rect, radius: u8) {
    ui.painter().rect(
        rect,
        CornerRadius::same(radius),
        ink.surface,
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
}

// ------------------------------------------------------------------ /statistics

struct TrafficValues {
    upload: Option<u64>,
    download: Option<u64>,
    upload_speed: Option<f64>,
    download_speed: Option<f64>,
    /// proxy, direct, total
    route: Option<(u64, u64, u64)>,
    tcp: Option<u64>,
    udp: Option<u64>,
}

/// `trafficDashboardValues` of `lib/statisticsPresentation.ts`: session numbers
/// exist only while connected; month/all-time totals always.
fn traffic_values(app: &AppView) -> TrafficValues {
    let stats = &app.stats;
    let connected = app.status.state == ConnState::Connected;
    let session = connected
        && (stats.connected
            || stats.up_bps > 0.0
            || stats.down_bps > 0.0
            || stats.session_up > 0
            || stats.session_down > 0);
    let (up, down) = match app.stats_range {
        StatsRange::Session => (stats.session_up, stats.session_down),
        StatsRange::Month => (stats.month_up, stats.month_down),
        StatsRange::AllTime => (stats.all_up, stats.all_down),
    };
    let totals = app.stats_range != StatsRange::Session || session;
    let proxy = stats.proxy_up + stats.proxy_down;
    let direct = stats.direct_up + stats.direct_down;
    TrafficValues {
        upload: totals.then_some(up),
        download: totals.then_some(down),
        upload_speed: session.then_some(stats.up_bps.max(0.0)),
        download_speed: session.then_some(stats.down_bps.max(0.0)),
        route: (app.stats_range == StatsRange::Session && session).then_some((
            proxy,
            direct,
            proxy + direct,
        )),
        tcp: session.then_some(stats.tcp),
        udp: session.then_some(stats.udp),
    }
}

fn traffic_page(ui: &mut Ui, app: &mut AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let status = match app.status.state {
        ConnState::Connected => lang.tr("подключено", "connected"),
        ConnState::Connecting => lang.tr("подключение", "connecting"),
        _ => lang.tr("отключено", "disconnected"),
    };
    let reset = lang.tr("Сбросить", "Reset");
    let size = vec2(btn_width(ui, reset), 44.0);
    let title = lang.tr("Статистика", "Statistics");
    if let Some(rect) = secondary_header(ui, ink, lang, title, status, Some(size)) {
        if btn(ui, ink, rect, reset, false, "reset").clicked() {
            open_confirm(ui, Confirm::ResetTraffic);
        }
    }
    gap(ui, bp.page_gap());

    // `.secondary-segments` (flex-wrap, gap 8).
    let ranges = [
        (
            StatsRange::Session,
            lang.tr("Текущая сессия", "Current session"),
        ),
        (StatsRange::Month, lang.tr("Текущий месяц", "This month")),
        (StatsRange::AllTime, lang.tr("За всё время", "All time")),
    ];
    let widths: Vec<f32> = ranges.iter().map(|(_, l)| btn_width(ui, l)).collect();
    let (offsets, height) = flow(&widths, ui.available_width(), 8.0, 8.0, 44.0);
    let row = block(ui, height);
    for (i, (range, label)) in ranges.into_iter().enumerate() {
        let rect = Rect::from_min_size(row.left_top() + offsets[i], vec2(widths[i], 44.0));
        if btn(ui, ink, rect, label, app.stats_range == range, label).clicked()
            && app.stats_range != range
        {
            app.stats_range = range;
            actions.push(Action::RefreshStats);
        }
    }
    gap(ui, bp.page_gap());

    let values = traffic_values(app);
    dashboard(ui, app, ink, &values);
    gap(ui, bp.page_gap());
    analysis(ui, app, ink);
    gap(ui, bp.page_gap());
    sessions(ui, app, ink);
}

/// `.traffic-volume-value` font size: `clamp(30px, 4vw, 46px)`, at ≤640
/// `clamp(22px, 6.5vw, 30px)`.
fn volume_value_size(bp: Bp) -> f32 {
    if bp.le(640.0) {
        (bp.vw * 0.065).clamp(22.0, 30.0)
    } else {
        (bp.vw * 0.04).clamp(30.0, 46.0)
    }
}

fn volume_card_height(bp: Bp) -> f32 {
    let value_h = volume_value_size(bp) * 1.15;
    if bp.le(640.0) {
        // pad 12 + heading 24 + 6 + live 14.5 + 16 + value + 16 + 14 + 15.95 + 4 + 17.4 + pad 12
        13.0 + 24.0 + 6.0 + 14.5 + 16.0 + value_h + 16.0 + 14.0 + 15.95 + 4.0 + 17.4 + 13.0
    } else {
        219.0 - (52.9 - value_h)
    }
}

fn dashboard(ui: &mut Ui, app: &AppView, ink: &Ink, values: &TrafficValues) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let narrow = bp.le(640.0);
    let card_h = volume_card_height(bp).round();
    let row = block(ui, card_h);
    let grid_gap = if narrow { 10.0 } else { 18.0 };
    let column = (row.width() - grid_gap) / 2.0;
    let scope = match app.stats_range {
        StatsRange::Session => lang.tr("Текущая сессия", "Current session"),
        StatsRange::Month => lang.tr("Текущий месяц", "This month"),
        StatsRange::AllTime => lang.tr("За всё время", "All time"),
    };
    for (index, upload) in [true, false].into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(row.left() + index as f32 * (column + grid_gap), row.top()),
            vec2(column, card_h),
        );
        volume_card(ui, ink, lang, bp, rect, upload, values, scope);
    }
    gap(ui, if narrow { 12.0 } else { 18.0 });

    // `.traffic-detail-grid`: 1.3fr / 1fr, one column at ≤900.
    let note = Txt::sans(11.0, 400, ink.dim).lh(18.15);
    let stacked = bp.le(900.0);
    let pad = if narrow { 19.0 } else { 25.0 };
    let h2_line = if narrow { 18.2 } else { 22.4 };
    let ring = if narrow { 128.0 } else { 158.0 };
    let avail = ui.available_width();
    let (route_w, protocol_w) = if stacked {
        (avail, avail)
    } else {
        let total = avail - 18.0;
        let route_w = total * 1.3 / 2.3;
        (route_w, total - route_w)
    };
    let route_hint = if app.stats_range != StatsRange::Session {
        lang.tr(
            "Разбивка маршрутов доступна только для текущей сессии.",
            "Route breakdown is available for the current session only.",
        )
    } else if app.status.state != ConnState::Connected {
        lang.tr(
            "Подключитесь, чтобы увидеть измерения маршрутов.",
            "Connect to see route measurements.",
        )
    } else if values.route.is_none() {
        lang.tr(
            "Ядро не предоставило счётчики маршрутов.",
            "The core has not reported route counters.",
        )
    } else if values.route.is_some_and(|r| r.2 == 0) {
        lang.tr(
            "Счётчики доступны. Трафика пока нет.",
            "Counters are available. No traffic yet.",
        )
    } else {
        lang.tr(
            "Измеренные байты через Nimbo · текущая сессия",
            "Measured bytes handled by Nimbo · current session",
        )
    };
    let protocol_note = lang.tr(
        "Соединения, отслеживаемые ядром. Не число пакетов; при отсутствии данных показано «—».",
        "Connections tracked by the core. These are not packet counts; missing data is shown as “—”.",
    );
    let route_note_h = layout(ui, route_hint, &note, Some(route_w - 2.0 * pad), false)
        .size()
        .y;
    let protocol_note_h = layout(
        ui,
        protocol_note,
        &note,
        Some(protocol_w - 2.0 * pad),
        false,
    )
    .size()
    .y;
    let route_h = (2.0 * pad + h2_line + 18.0 + ring + 18.0 + route_note_h).round();
    let protocol_h = (2.0 * pad + h2_line + 28.0 + 92.0 + 26.0 + protocol_note_h).round();
    if stacked {
        let rect = block(ui, route_h);
        route_card(ui, ink, lang, narrow, rect, values, route_hint, &note);
        gap(ui, 18.0);
        let rect = block(ui, protocol_h);
        protocol_card(ui, ink, lang, narrow, rect, values, protocol_note, &note);
    } else {
        let height = route_h.max(protocol_h);
        let row = block(ui, height);
        let route_rect = Rect::from_min_size(row.left_top(), vec2(route_w, height));
        let protocol_rect = Rect::from_min_size(
            pos2(row.left() + route_w + 18.0, row.top()),
            vec2(protocol_w, height),
        );
        route_card(ui, ink, lang, narrow, route_rect, values, route_hint, &note);
        protocol_card(
            ui,
            ink,
            lang,
            narrow,
            protocol_rect,
            values,
            protocol_note,
            &note,
        );
    }
}

/// `.traffic-volume-card`; at ≤640 padding 12, 24 px icon, the live label on its
/// own line and the footer stacked.
#[allow(clippy::too_many_arguments)]
fn volume_card(
    ui: &Ui,
    ink: &Ink,
    lang: Lang,
    bp: Bp,
    rect: Rect,
    upload: bool,
    values: &TrafficValues,
    scope: &str,
) {
    let narrow = bp.le(640.0);
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        ink.surface,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    // `::after`: 2 px stripe along the top, clipped by the rounded corners.
    let stripe = if upload { ink.dim } else { ink.accent };
    top_stripe(ui, rect.shrink(1.0), 15.0, 2.0, alpha(stripe, 0.65));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );

    let pad = if narrow { 13.0 } else { 25.0 };
    let left = rect.left() + pad;
    let right = rect.right() - pad;
    let top = rect.top() + pad;
    let icon_size = if narrow { 24.0 } else { 32.0 };
    let icon_rect = Rect::from_min_size(pos2(left, top), Vec2::splat(icon_size));
    ui.painter().rect_filled(
        icon_rect,
        CornerRadius::same(if narrow { 8 } else { 10 }),
        ink.card,
    );
    icon(
        ui,
        if upload { "e4a2e354" } else { "d5eb9c55" },
        icon_rect.center(),
        if narrow { 16.0 } else { 20.0 },
        ink.text,
    );
    let title = if upload {
        lang.tr("Отправлено", "Uploaded")
    } else {
        lang.tr("Получено", "Received")
    };
    let h2 = Txt::display(16.0, 600, ink.text).ls(-0.352).lh(22.4);
    let title_x = left + icon_size + if narrow { 6.0 } else { 10.0 };
    text_clipped(
        ui,
        pos2(title_x, icon_rect.center().y - 11.2),
        right - title_x,
        title,
        &h2,
    );
    let live = Txt::sans(10.0, 400, ink.dim).lh(14.5);
    let now = lang.tr("Сейчас", "Now");
    if narrow {
        text_at(ui, pos2(left, top + icon_size + 6.0), now, &live);
    } else {
        text_right(ui, right, top + 8.0, now, &live);
    }

    let total = if upload {
        values.upload
    } else {
        values.download
    };
    let size = volume_value_size(bp);
    let value = Txt::sans(size, 600, ink.text)
        .ls(-0.045 * size)
        .lh(1.15 * size);
    let value_top = if narrow {
        top + icon_size + 6.0 + 14.5 + 16.0
    } else {
        rect.top() + 81.0
    };
    text_clipped(
        ui,
        pos2(left, value_top),
        right - left,
        &opt_bytes(total),
        &value,
    );

    let line_y = value_top + 1.15 * size + if narrow { 16.0 } else { 23.6 };
    ui.painter()
        .hline(left..=right, line_y, Stroke::new(1.0, ink.border));
    let speed = if upload {
        values.upload_speed
    } else {
        values.download_speed
    };
    let speed = speed.map_or_else(|| "—".to_owned(), |s| format!("{}/s", fmt_bytes(s)));
    let scope_style = Txt::sans(11.0, 400, ink.dim).lh(15.95);
    if narrow {
        let y = line_y + 14.0;
        text_clipped(ui, pos2(left, y), right - left, scope, &scope_style);
        text_clipped(
            ui,
            pos2(left, y + 15.95 + 4.0),
            right - left,
            &speed,
            &Txt::sans(12.0, 500, ink.text).lh(17.4),
        );
    } else {
        text_at(ui, pos2(left, line_y + 18.5), scope, &scope_style);
        text_right(
            ui,
            right,
            line_y + 13.5,
            &speed,
            &Txt::sans(15.0, 500, ink.text).lh(21.75),
        );
    }
}

/// Fills the part of a rounded rect (`radius`) that lies within `height` px
/// of its top edge — what `overflow: hidden` leaves of an `inset: 0 0 auto` bar.
fn top_stripe(ui: &Ui, rect: Rect, radius: f32, height: f32, color: Color32) {
    let top = rect.top();
    let bottom = top + height;
    let edge = |x: f32| -> f32 {
        let dx = if x < rect.left() + radius {
            rect.left() + radius - x
        } else if x > rect.right() - radius {
            x - (rect.right() - radius)
        } else {
            0.0
        };
        top + radius - (radius * radius - dx * dx).max(0.0).sqrt()
    };
    // x where the corner arc crosses `bottom`.
    let rise = radius - height;
    let inset = radius - (radius * radius - rise * rise).max(0.0).sqrt();
    let (x0, x1) = (rect.left() + inset, rect.right() - inset);
    let mut points = vec![pos2(x0, bottom)];
    let steps = 8;
    for i in 0..=steps {
        let x = x0 + (rect.left() + radius - x0) * i as f32 / steps as f32;
        points.push(pos2(x, edge(x)));
    }
    for i in 0..=steps {
        let x = rect.right() - radius + (x1 - (rect.right() - radius)) * i as f32 / steps as f32;
        points.push(pos2(x, edge(x)));
    }
    points.push(pos2(x1, bottom));
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

fn card_heading(ui: &Ui, ink: &Ink, narrow: bool, rect: Rect, title: &str, aside: &str) {
    let pad = if narrow { 19.0 } else { 25.0 };
    let left = rect.left() + pad;
    let top = rect.top() + pad;
    let h2 = if narrow {
        Txt::display(13.0, 600, ink.text).ls(-0.286).lh(18.2)
    } else {
        Txt::display(16.0, 600, ink.text).ls(-0.352).lh(22.4)
    };
    let aside_style = Txt::sans(10.0, 400, ink.dim).lh(14.5);
    let aside_w = text_width(ui, aside, &aside_style);
    text_clipped(
        ui,
        pos2(left, top),
        rect.width() - 2.0 * pad - aside_w - 12.0,
        title,
        &h2,
    );
    text_right(
        ui,
        rect.right() - pad,
        top + h2.line - 17.4,
        aside,
        &aside_style,
    );
}

/// `.traffic-route-card`: ring + legend + note (≤640: 128 px ring, padding 18).
#[allow(clippy::too_many_arguments)]
fn route_card(
    ui: &Ui,
    ink: &Ink,
    lang: Lang,
    narrow: bool,
    rect: Rect,
    values: &TrafficValues,
    hint: &str,
    note: &Txt,
) {
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        ink.surface,
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
    card_heading(
        ui,
        ink,
        narrow,
        rect,
        lang.tr("Трафик по маршрутам", "Traffic by route"),
        lang.tr("Сессия", "Session"),
    );
    let pad = if narrow { 19.0 } else { 25.0 };
    let size = if narrow { 128.0 } else { 158.0 };
    let left = rect.left() + pad;
    let body_top = rect.top() + pad + if narrow { 18.2 } else { 22.4 } + 18.0;
    let share = values
        .route
        .and_then(|(proxy, _, total)| (total > 0).then(|| proxy as f64 / total as f64));

    // SVG 160×160 scaled into the ring box: r 66, stroke 12.
    let ring = Rect::from_min_size(pos2(left, body_top), Vec2::splat(size));
    let scale = size / 160.0;
    let radius = 66.0 * scale;
    let width = 12.0 * scale;
    let center = ring.center();
    // egui strokes circles outward from `radius`; SVG strokes are centred on it.
    let ring_radius = radius - width / 2.0;
    ui.painter()
        .circle_stroke(center, ring_radius, Stroke::new(width, ink.strong));
    let direct_color = ink.dim;
    let proxy_color = ink.accent;
    if let Some(share) = share {
        ui.painter()
            .circle_stroke(center, ring_radius, Stroke::new(width, direct_color));
        if share > 0.0 {
            let start = -std::f32::consts::FRAC_PI_2;
            let sweep = std::f32::consts::TAU * share as f32;
            let steps = (96.0 * share as f32).ceil().max(2.0) as usize;
            let points: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + sweep * i as f32 / steps as f32;
                    center + vec2(a.cos(), a.sin()) * radius
                })
                .collect();
            ui.painter()
                .add(egui::Shape::line(points, Stroke::new(width, proxy_color)));
        }
    }
    let total = values.route.map(|r| r.2);
    let strong = if narrow {
        Txt::sans(17.0, 600, ink.text).ls(-0.595).lh(20.0)
    } else {
        Txt::sans(20.0, 600, ink.text).ls(-0.7).lh(23.0)
    };
    let sub = Txt::sans(10.5, 400, ink.dim).lh(14.0);
    let val_g = layout(ui, &opt_bytes(total), &strong, None, false);
    let sub_g = layout(ui, lang.tr("Всего", "Total"), &sub, None, false);
    let center_h = val_g.size().y + 3.0 + sub_g.size().y;
    let center_top = center.y - center_h * 0.5;
    ui.painter().galley(
        pos2(center.x - val_g.size().x * 0.5, center_top),
        val_g.clone(),
        Color32::PLACEHOLDER,
    );
    ui.painter().galley(
        pos2(center.x - sub_g.size().x * 0.5, center_top + val_g.size().y + 3.0),
        sub_g,
        Color32::PLACEHOLDER,
    );

    // `.traffic-route-legend` (the body is capped at 500 px at ≤900).
    let legend_left = ring.right() + if narrow { 16.0 } else { 24.0 };
    let legend_right = (rect.right() - pad).min(left + 500.0);
    let dd_left = legend_left + if narrow { 0.0 } else { 15.0 };
    let value_style = if narrow {
        Txt::sans(14.0, 500, ink.text).lh(20.3)
    } else {
        Txt::sans(16.0, 500, ink.text).lh(23.2)
    };
    let item_h = 17.4 + 6.0 + value_style.line;
    let mut y = body_top + (size - (2.0 * item_h + 20.0)) / 2.0;
    for proxy in [true, false] {
        let dot = if proxy { proxy_color } else { direct_color };
        ui.painter()
            .circle_filled(pos2(legend_left + 3.5, y + 8.7), 3.5, dot);
        let label = if proxy {
            lang.tr("Через прокси", "Proxied")
        } else {
            lang.tr("Напрямую", "Direct")
        };
        text_at(
            ui,
            pos2(legend_left + 15.0, y + 1.0),
            label,
            &Txt::sans(12.0, 400, ink.dim).lh(17.4),
        );
        let bytes = values.route.map(|(p, d, _)| if proxy { p } else { d });
        let value_rect = text_at(ui, pos2(dd_left, y + 23.4), &opt_bytes(bytes), &value_style);
        let pct = share.map_or_else(
            || "—".to_owned(),
            |s| percent(lang, if proxy { s } else { 1.0 - s }),
        );
        let pct_style = Txt::sans(11.0, 400, ink.dim).lh(15.95);
        // `flex-wrap: wrap; justify-content: space-between`: the share drops
        // under the value when both do not fit.
        if value_rect.right() + 12.0 + text_width(ui, &pct, &pct_style) <= legend_right {
            text_right(
                ui,
                legend_right,
                value_rect.bottom() - 15.95 - 1.5,
                &pct,
                &pct_style,
            );
        } else {
            text_at(
                ui,
                pos2(dd_left, value_rect.bottom() + 4.0),
                &pct,
                &pct_style,
            );
        }
        y += item_h + 20.0;
    }
    paragraph(
        ui,
        pos2(left, body_top + size + 18.0),
        rect.width() - 2.0 * pad,
        hint,
        note,
        false,
    );
}

/// `.traffic-protocol-card`: TCP / UDP counters.
#[allow(clippy::too_many_arguments)]
fn protocol_card(
    ui: &Ui,
    ink: &Ink,
    lang: Lang,
    narrow: bool,
    rect: Rect,
    values: &TrafficValues,
    text: &str,
    note: &Txt,
) {
    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        ink.surface,
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
    card_heading(
        ui,
        ink,
        narrow,
        rect,
        lang.tr("Активные соединения", "Active connections"),
        lang.tr("Сейчас", "Now"),
    );
    let pad = if narrow { 19.0 } else { 25.0 };
    let left = rect.left() + pad;
    let inner = rect.width() - 2.0 * pad;
    let top = rect.top() + pad + if narrow { 18.2 } else { 22.4 } + 28.0;
    let column = inner / 2.0;
    for (index, (name, value)) in [("TCP", values.tcp), ("UDP", values.udp)]
        .into_iter()
        .enumerate()
    {
        let mut x = left + index as f32 * column;
        if index > 0 {
            ui.painter()
                .vline(x + 0.5, top..=top + 92.0, Stroke::new(1.0, ink.border));
            x += 25.0;
        }
        text_at(
            ui,
            pos2(x, top),
            name,
            &Txt::sans(11.0, 400, ink.dim).ls(0.88).lh(15.95),
        );
        let number = value.map_or_else(|| "—".to_owned(), |v| count_label(lang, v));
        let strong = Txt::sans(38.0, 500, ink.text).ls(-1.52).lh(45.6);
        text_clipped(
            ui,
            pos2(x, top + 22.95),
            left + (index as f32 + 1.0) * column - x,
            &number,
            &strong,
        );
        let small = if value.is_none() {
            lang.tr("Нет данных", "Unavailable")
        } else {
            lang.tr("Активных", "Active")
        };
        text_at(
            ui,
            pos2(x, top + 76.55),
            small,
            &Txt::sans(10.0, 400, ink.dim).lh(14.5),
        );
    }
    paragraph(ui, pos2(left, top + 92.0 + 26.0), inner, text, note, false);
}

/// `sessionMeasured` of `lib/statisticsPresentation.ts`.
fn session_measured(app: &AppView) -> bool {
    let stats = &app.stats;
    app.status.state == ConnState::Connected
        && (stats.connected
            || stats.up_bps > 0.0
            || stats.down_bps > 0.0
            || stats.session_up > 0
            || stats.session_down > 0)
}

/// Local `HH:MM:SS` of an epoch-millis timestamp (`toLocaleTimeString`).
fn clock(at_ms: u64, seconds: bool) -> String {
    let local = crate::format::local_ms(at_ms as i64).div_euclid(1000);
    let day = local.rem_euclid(86_400);
    if seconds {
        format!("{:02}:{:02}:{:02}", day / 3600, day % 3600 / 60, day % 60)
    } else {
        format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
    }
}

/// `.statistics-analysis-grid`: speed chart + per-app traffic (1.5fr / 1fr, one
/// column at ≤1100).
fn analysis(ui: &mut Ui, app: &AppView, ink: &Ink) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let pad = bp.section_pad(25.0);
    let stacked = bp.le(1100.0);
    let width = ui.available_width();
    let (chart_w, apps_w) = if stacked {
        (width, width)
    } else {
        let apps_w = ((width - 20.0) / 2.5).max(280.0);
        (width - 20.0 - apps_w, apps_w)
    };
    let note_style = Txt::sans(13.0, 400, ink.dim).lh(21.45);
    let note = if lang.is_ru() {
        "Учитывается только трафик через туннель Оценка по активным соединениям, не измеренные байты приложений."
    } else {
        "Only traffic through the tunnel is counted Estimated from active connections, not measured per-app bytes."
    };
    let note_h = layout(ui, note, &note_style, Some(apps_w - 2.0 * pad), false)
        .size()
        .y;

    // Speed samples (`trafficPaths`): both series share one scale.
    let points: Vec<_> = app
        .stats
        .speed_history
        .iter()
        .filter(|p| p.download.is_finite() && p.upload.is_finite())
        .filter(|p| p.download >= 0.0 && p.upload >= 0.0)
        .collect();
    let plotted = points.len() >= 2;
    let axis_line = 15.95;
    let legend_line = 15.23;
    let chart_h: f32 = 2.0 * pad
        + 22.4
        + 22.0
        + 180.0
        + if plotted {
            14.0 + axis_line + 14.0 + legend_line
        } else {
            0.0
        };

    // Per-app estimate (`apps` of `Statistics.tsx`).
    let mut apps: Vec<(String, u64)> =
        if app.stats.session_started_ms.is_some() || app.status.state == ConnState::Connected {
            if session_measured(app) {
                app.stats
                    .app_traffic
                    .iter()
                    .map(|(name, (down, up))| (name.clone(), (down + up).round() as u64))
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            app.stats
                .sessions
                .first()
                .map(|s| s.apps.iter().map(|a| (a.name.clone(), a.bytes)).collect())
                .unwrap_or_default()
        };
    apps.retain(|(_, bytes)| *bytes > 0);
    apps.sort_by_key(|a| std::cmp::Reverse(a.1));
    apps.truncate(6);
    let app_row_h = 12.0 + 17.4 + 10.0 + 4.0 + 12.0;
    let apps_body = if apps.is_empty() {
        120.0
    } else {
        apps.len() as f32 * app_row_h
    };
    let apps_h = 2.0 * pad + 22.4 + 22.0 + apps_body + note_h;

    let (chart, apps_rect) = if stacked {
        let chart = block(ui, chart_h);
        gap(ui, 20.0);
        (chart, block(ui, apps_h))
    } else {
        let height = chart_h.max(apps_h);
        let row = block(ui, height);
        (
            Rect::from_min_size(row.left_top(), vec2(chart_w, height)),
            Rect::from_min_size(
                pos2(row.left() + chart_w + 20.0, row.top()),
                vec2(apps_w, height),
            ),
        )
    };

    surface(ui, ink, chart, 18);
    let inner = chart.shrink(pad);
    let max = points
        .iter()
        .flat_map(|p| [p.download, p.upload])
        .fold(1.0_f64, f64::max);
    section_head(
        ui,
        ink,
        inner,
        lang.tr("Последние измерения · B/s", "Latest measurements · B/s"),
        &if plotted {
            format!("{}/s", fmt_bytes(max))
        } else {
            "—".to_owned()
        },
    );
    let plot = Rect::from_min_size(
        pos2(inner.left(), inner.top() + 44.4),
        vec2(inner.width(), 180.0),
    );
    if plotted {
        // viewBox 640×180, `preserveAspectRatio="none"`: x stretches, y is 1:1.
        for y in [60.0, 120.0] {
            ui.painter().hline(
                plot.x_range(),
                plot.top() + y - 0.5,
                Stroke::new(1.0, ink.border),
            );
        }
        let n = points.len() - 1;
        let series = |pick: fn(&crate::model::SpeedSample) -> f64| -> Vec<Pos2> {
            points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let x = plot.left() + plot.width() * i as f32 / n as f32;
                    let y = plot.top() + 180.0 - 8.0 - (pick(p) / max) as f32 * (180.0 - 16.0);
                    pos2(x, y)
                })
                .collect()
        };
        ui.painter().add(egui::Shape::line(
            series(|p| p.download),
            Stroke::new(2.0, ink.text),
        ));
        ui.painter().extend(egui::Shape::dashed_line(
            &series(|p| p.upload),
            Stroke::new(2.0, ink.dim),
            5.0,
            4.0,
        ));
        let axis = Txt::sans(11.0, 400, ink.dim).lh(axis_line);
        let y = plot.bottom() + 14.0;
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            text_at(ui, pos2(plot.left(), y), &clock(first.at_ms, true), &axis);
            text_right(ui, plot.right(), y, &clock(last.at_ms, true), &axis);
        }
        let legend = Txt::mono(10.5, ink.dim).lh(legend_line);
        let y = y + axis_line + 14.0;
        let first = text_at(
            ui,
            pos2(plot.left(), y),
            &format!("— {}", lang.tr("Приём", "Download")),
            &legend,
        );
        text_at(
            ui,
            pos2(first.right() + 12.0, y),
            &format!("┄ {}", lang.tr("Отдача", "Upload")),
            &legend,
        );
    } else {
        state_panel(
            ui,
            ink,
            plot,
            180.0,
            "—",
            lang.tr("Измерений пока нет", "No measurements yet"),
            Some(lang.tr(
                "График появится после получения измерений от ядра.",
                "The chart appears once the core reports measurements.",
            )),
        );
    }

    surface(ui, ink, apps_rect, 18);
    let inner = apps_rect.shrink(pad);
    section_head(
        ui,
        ink,
        inner,
        lang.tr("По приложениям", "By app"),
        &apps.len().to_string(),
    );
    let top = inner.top() + 44.4;
    let used = if apps.is_empty() {
        let panel = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), 120.0));
        state_panel(
            ui,
            ink,
            panel,
            120.0,
            "—",
            lang.tr("Пока нет данных по приложениям", "No per-app data yet"),
            None,
        )
    } else {
        let max = apps.iter().map(|a| a.1).max().unwrap_or(1).max(1) as f32;
        let name_style = Txt::sans(12.0, 500, ink.text).lh(17.4);
        let bytes_style = Txt::sans(12.0, 400, ink.dim).lh(17.4);
        for (i, (name, bytes)) in apps.iter().enumerate() {
            let y = top + i as f32 * app_row_h + 12.0;
            let value = fmt_bytes(*bytes as f64);
            let value_w = text_width(ui, &value, &bytes_style);
            text_clipped(
                ui,
                pos2(inner.left(), y),
                inner.width() - value_w - 16.0,
                name,
                &name_style,
            );
            text_right(ui, inner.right(), y, &value, &bytes_style);
            let track = Rect::from_min_size(
                pos2(inner.left(), y + 17.4 + 10.0),
                vec2(inner.width(), 4.0),
            );
            ui.painter()
                .rect_filled(track, CornerRadius::same(4), ink.border);
            let fill = Rect::from_min_size(
                track.left_top(),
                vec2(track.width() * *bytes as f32 / max, 4.0),
            );
            ui.painter()
                .rect_filled(fill, CornerRadius::same(4), ink.dim);
        }
        apps_body
    };
    paragraph(
        ui,
        pos2(inner.left(), top + used),
        inner.width(),
        note,
        &note_style,
        false,
    );
}

/// `formatDurationShort`: `HH:MM:SS`.
fn duration_short(ms: u64) -> String {
    let total = ms / 1000;
    format!(
        "{:02}:{:02}:{:02}",
        total / 3600,
        total % 3600 / 60,
        total % 60
    )
}

/// `formatSessionStart`: time today, `DD.MM HH:MM` otherwise.
fn session_start_label(at_ms: u64) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let day = |ms: u64| crate::format::local_ms(ms as i64).div_euclid(86_400_000);
    if day(at_ms) == day(now_ms) {
        clock(at_ms, false)
    } else {
        let date = crate::format::epoch_date(at_ms as i64);
        format!("{} {}", &date[..5.min(date.len())], clock(at_ms, false))
    }
}

/// `.statistics-sessions`: the running session, then up to 12 finished ones; at
/// ≤767 every row becomes a labelled two-column card.
fn sessions(ui: &mut Ui, app: &AppView, ink: &Ink) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let pad = bp.section_pad(25.0);
    let stacked = bp.le(767.0);
    let ms = lang.tr("мс", "ms");
    let ping = |value: Option<u64>| value.map_or_else(|| "—".to_owned(), |v| format!("{v} {ms}"));
    let no_server = lang.tr("Сервер не выбран", "No server selected");
    let mut rows: Vec<[String; 6]> = Vec::new();
    if app.status.state == ConnState::Connected {
        let duration = app
            .status
            .uptime_secs
            .map_or_else(|| "—".to_owned(), |s| duration_short(s * 1000));
        let measured = session_measured(app);
        rows.push([
            format!("{duration} {}", lang.tr("сейчас", "now")),
            app.status
                .server_name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| no_server.to_owned()),
            duration,
            if measured {
                fmt_bytes(app.stats.session_down as f64)
            } else {
                "—".to_owned()
            },
            if measured {
                fmt_bytes(app.stats.session_up as f64)
            } else {
                "—".to_owned()
            },
            ping(app.status.ping_ms),
        ]);
    }
    for record in app.stats.sessions.iter().take(12) {
        rows.push([
            session_start_label(record.started_at_ms),
            if record.server_name.is_empty() {
                no_server.to_owned()
            } else {
                record.server_name.clone()
            },
            duration_short(record.ended_at_ms.saturating_sub(record.started_at_ms)),
            fmt_bytes(record.download as f64),
            fmt_bytes(record.upload as f64),
            ping(record.ping),
        ]);
    }

    let pair_h = 14.5 + 4.0 + 17.4;
    let stacked_row_h = 18.0 + 3.0 * pair_h + 2.0 * 12.0 + 18.0;
    let body_h = if rows.is_empty() {
        180.0
    } else if stacked {
        rows.len() as f32 * stacked_row_h
    } else {
        46.0 + rows.len() as f32 * 47.0
    };
    let rect = block(ui, 2.0 * pad + 22.4 + 22.0 + body_h);
    surface(ui, ink, rect, 18);
    let inner = rect.shrink(pad);
    section_head(
        ui,
        ink,
        inner,
        lang.tr("История сессий", "Session history"),
        &rows.len().to_string(),
    );
    let top = inner.top() + 44.4;
    if rows.is_empty() {
        state_panel(
            ui,
            ink,
            Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), 180.0)),
            180.0,
            "—",
            lang.tr("Сессий пока не было", "No sessions yet"),
            None,
        );
        return;
    }
    let columns = [
        lang.tr("Сессия", "Session"),
        lang.tr("Сервер", "Server"),
        lang.tr("Длительность", "Duration"),
        lang.tr("Приём", "Download"),
        lang.tr("Отдача", "Upload"),
        lang.tr("Средний пинг", "Average ping"),
    ];
    let head = Txt::sans(10.0, 500, ink.dim).lh(14.5);
    let body = Txt::sans(12.0, 400, ink.text).lh(17.4);
    let line = |y: f32| {
        ui.painter().hline(
            inner.left()..=inner.right(),
            y - 0.5,
            Stroke::new(1.0, ink.border),
        );
    };
    if stacked {
        let cell = (inner.width() - 12.0) / 2.0;
        for (r, row) in rows.iter().enumerate() {
            let row_top = top + r as f32 * stacked_row_h;
            for (i, value) in row.iter().enumerate() {
                let x = inner.left() + (i % 2) as f32 * (cell + 12.0);
                let y = row_top + 18.0 + (i / 2) as f32 * (pair_h + 12.0);
                text_clipped(
                    ui,
                    pos2(x, y),
                    cell,
                    columns[i],
                    &Txt::sans(10.0, 400, ink.dim).lh(14.5),
                );
                text_clipped(ui, pos2(x, y + 18.5), cell, value, &body);
            }
            line(row_top + stacked_row_h);
        }
        return;
    }
    let cell = inner.width() / columns.len() as f32;
    for (i, title) in columns.iter().enumerate() {
        let x = inner.left() + i as f32 * cell + 8.0;
        text_clipped(ui, pos2(x, top + 14.0), cell - 16.0, title, &head);
    }
    line(top + 46.0);
    for (r, row) in rows.iter().enumerate() {
        let row_top = top + 46.0 + r as f32 * 47.0;
        for (i, value) in row.iter().enumerate() {
            let x = inner.left() + i as f32 * cell + 8.0;
            text_clipped(ui, pos2(x, row_top + 14.0), cell - 16.0, value, &body);
        }
        line(row_top + 47.0);
    }
}

// ------------------------------------------------------------------ /connections

fn memory_string(ui: &Ui, key: &str) -> String {
    ui.data(|d| d.get_temp::<String>(Id::unique(("nimbo-stats", key))))
        .unwrap_or_default()
}

fn set_memory_string(ui: &Ui, key: &str, value: String) {
    ui.data_mut(|d| d.insert_temp(Id::unique(("nimbo-stats", key)), value));
}

fn memory_flag(ui: &Ui, key: &str, default: bool) -> bool {
    ui.data(|d| d.get_temp::<bool>(Id::unique(("nimbo-stats", key))))
        .unwrap_or(default)
}

fn set_memory_flag(ui: &Ui, key: &str, value: bool) {
    ui.data_mut(|d| d.insert_temp(Id::unique(("nimbo-stats", key)), value));
}

/// Borderless single-line input painted inside `rect` (`.dark-input`).
fn input(
    ui: &mut Ui,
    ink: &Ink,
    rect: Rect,
    key: &str,
    hint: &str,
    size: f32,
    pad_left: f32,
) -> (String, bool) {
    let mut value = memory_string(ui, key);
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + pad_left, rect.top() + 1.0),
        pos2(rect.right() - 12.0, rect.bottom() + 1.0),
    );
    let edit = egui::TextEdit::singleline(&mut value)
        .id(Id::unique(("nimbo-stats-input", key)))
        .frame(egui::Frame::NONE)
        .font(sans(size, 400))
        .text_color(ink.text)
        .hint_text(
            egui::RichText::new(hint)
                .font(sans(size, 400))
                .color(ink.dim),
        )
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(text_rect.width())
        .min_size(text_rect.size());
    // A child Ui keeps the absolutely placed field out of the page flow.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let response = child.add(edit);
    if response.changed() {
        set_memory_string(ui, key, value.clone());
    }
    let submitted = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    (value, submitted)
}

fn connections_page(ui: &mut Ui, app: &mut AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let connected = app.status.state == ConnState::Connected;
    secondary_header(
        ui,
        ink,
        lang,
        lang.tr("Соединения", "Connections"),
        lang.tr(
            "Текущие соединения и правила активного профиля.",
            "Current connections and rules for the active profile.",
        ),
        None,
    );
    gap(ui, bp.page_gap());

    // `.secondary-metrics`: three cards, gap 16 (8 and compact cards at ≤767).
    let profile = app
        .routing
        .iter()
        .find(|r| r.id == app.routing_active)
        .or_else(|| app.routing.iter().find(|r| r.active));
    let rules_count = if app.stats.rules_loaded {
        Some(app.stats.rules.len())
    } else {
        profile.map(|p| p.rules as usize)
    };
    let metrics = [
        (
            lang.tr("Активный профиль", "Active profile"),
            profile.map_or_else(|| "—".to_owned(), |p| p.name.clone()),
        ),
        (
            lang.tr("Активные", "Active"),
            if connected {
                app.stats.connections.len().to_string()
            } else {
                "—".to_owned()
            },
        ),
        (
            lang.tr("Правила", "Rules"),
            rules_count.map_or_else(|| "—".to_owned(), |n| n.to_string()),
        ),
    ];
    let compact = bp.le(767.0);
    let gap_x = if compact { 8.0 } else { 16.0 };
    let (pad_x, pad_y, inner_gap) = if compact {
        (11.0, 15.0, 8.0)
    } else {
        (23.0, 23.0, 10.0)
    };
    let label_style = if compact {
        Txt::sans(10.0, 400, ink.dim).lh(14.5)
    } else {
        Txt::sans(12.0, 400, ink.dim).lh(17.4)
    };
    let strong_size = if compact {
        20.0
    } else {
        (bp.vw * 0.022).clamp(20.0, 32.0)
    };
    let strong = Txt::sans(strong_size, 600, ink.text)
        .ls(-0.035 * strong_size)
        .lh(1.25 * strong_size);
    let cell = (ui.available_width() - 2.0 * gap_x) / 3.0;
    let text_w = cell - 2.0 * pad_x;
    let height = metrics
        .iter()
        .map(|(label, value)| {
            2.0 * pad_y
                + layout(ui, label, &label_style, Some(text_w), false)
                    .size()
                    .y
                + inner_gap
                + layout(ui, value, &strong, Some(text_w), false).size().y
        })
        .fold(0.0_f32, f32::max)
        .round();
    let row = block(ui, height);
    for (i, (label, value)) in metrics.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(row.left() + i as f32 * (cell + gap_x), row.top()),
            vec2(cell, height),
        );
        surface(ui, ink, rect, if compact { 14 } else { 18 });
        let x = rect.left() + pad_x;
        let label_h = paragraph(
            ui,
            pos2(x, rect.top() + pad_y),
            text_w,
            label,
            &label_style,
            false,
        );
        paragraph(
            ui,
            pos2(x, rect.top() + pad_y + label_h + inner_gap),
            text_w,
            value,
            &strong,
            false,
        );
    }
    gap(ui, bp.page_gap());

    // `.connections-tabs`: pill segmented control (full width at ≤900).
    let rules_tab = memory_flag(ui, "connections-rules", false);
    let tab_style = Txt::sans(12.5, 700, ink.text).lh(18.125);
    let labels = [lang.tr("Активные", "Active"), lang.tr("Правила", "Rules")];
    let full = bp.le(900.0);
    let row = block(ui, 52.0);
    let widths: Vec<f32> = if full {
        vec![(row.width() - 12.0) / 2.0; 2]
    } else {
        labels
            .iter()
            .map(|l| text_width(ui, l, &tab_style) + 30.0)
            .collect()
    };
    let strip = Rect::from_min_size(
        row.left_top(),
        vec2(widths.iter().sum::<f32>() + 4.0 + 8.0, 52.0),
    );
    ui.painter().rect(
        strip,
        CornerRadius::same(26),
        alpha(ink.text, 0.03),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
    let mut x = strip.left() + 4.0;
    for (i, label) in labels.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(x, strip.top() + 4.0), vec2(widths[i], 44.0));
        let active = (i == 1) == rules_tab;
        let response = click(ui, rect, ("conn-tab", i));
        if active {
            ui.painter().rect(
                rect,
                CornerRadius::same(22),
                alpha(ink.accent, 0.14),
                Stroke::new(1.0, alpha(ink.accent, 0.32)),
                StrokeKind::Inside,
            );
            // `box-shadow: inset 0 0 0 1px` inside the border.
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                CornerRadius::same(21),
                Stroke::new(1.0, alpha(ink.accent, 0.24)),
                StrokeKind::Inside,
            );
        }
        let color = if active || response.hovered() {
            ink.text
        } else {
            ink.dim
        };
        text_center(
            ui,
            rect.center().x,
            rect.center().y - 10.06,
            label,
            &Txt {
                color,
                ..tab_style.clone()
            },
        );
        if response.clicked() && !active {
            set_memory_flag(ui, "connections-rules", i == 1);
            actions.push(Action::RefreshStats);
        }
        x += widths[i] + 4.0;
    }
    gap(ui, bp.page_gap());

    if rules_tab {
        rules_section(ui, app, ink, actions);
    } else {
        live_section(ui, app, ink, actions);
    }
}

fn section_title_block(ui: &Ui, ink: &Ink, rect: Rect, title: &str, count: &str) {
    let h2 = Txt::display(16.0, 600, ink.text).ls(-0.352).lh(22.4);
    text_clipped(
        ui,
        pos2(rect.left(), rect.top() + 1.0),
        rect.width(),
        &title.to_uppercase(),
        &h2,
    );
    let p = Txt::mono(12.0, ink.dim).ls(1.71).lh(17.4);
    text_clipped(
        ui,
        pos2(rect.left(), rect.top() + 26.0),
        rect.width(),
        &count.to_uppercase(),
        &p,
    );
}

/// Bordered table box of the connections page (`.connections-table`).
fn table_box(ui: &Ui, ink: &Ink, rect: Rect) {
    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        alpha(ink.text, 0.02),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
}

/// Search/target field (`.dark-input.connections-input`).
fn field_box(ui: &Ui, ink: &Ink, rect: Rect) {
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        alpha(Color32::BLACK, if ink.dark { 0.25 } else { 0.04 }),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
}

fn live_section(ui: &mut Ui, app: &AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let connected = app.status.state == ConnState::Connected;
    let query = memory_string(ui, "connections-query").trim().to_lowercase();
    let rows: Vec<&ConnectionRow> = if connected {
        app.stats
            .connections
            .iter()
            .filter(|c| {
                query.is_empty()
                    || [
                        c.destination.as_str(),
                        &c.source,
                        &c.remote_address,
                        &c.process,
                        c.process_path.as_deref().unwrap_or(""),
                        &c.rule,
                        c.server_name.as_deref().unwrap_or(""),
                        c.server_protocol.as_deref().unwrap_or(""),
                        &c.state,
                    ]
                    .join(" ")
                    .to_lowercase()
                    .contains(&query)
            })
            .collect()
    } else {
        Vec::new()
    };

    let width = ui.available_width();
    let pad = bp.section_pad(17.0);
    let inner_w = width - 2.0 * pad;
    let stacked = bp.le(767.0);
    let row_heights: Vec<f32> = rows
        .iter()
        .map(|_| connection_row_height(stacked))
        .collect();
    let table_h = if !connected || rows.is_empty() {
        251.0
    } else {
        (row_heights.iter().sum::<f32>() + 2.0).max(251.0)
    };
    let height = pad + 44.0 + 12.0 + 44.0 + 12.0 + table_h + pad;
    let section = block(ui, height);
    surface(ui, ink, section, 18);
    let left = section.left() + pad;
    let right = left + inner_w;
    let mut y = section.top() + pad;

    let head = Rect::from_min_size(pos2(left, y), vec2(inner_w - 56.0, 44.0));
    let mut count = format!("{} {}", rows.len(), lang.tr("соединений", "connections"));
    if let (true, Some(time)) = (connected, &app.stats.connections_updated) {
        count.push_str(&format!(" · {time}"));
    }
    section_title_block(
        ui,
        ink,
        head,
        lang.tr("Активные соединения", "Active connections"),
        &count,
    );
    let refresh = Rect::from_min_size(pos2(right - 44.0, y), Vec2::splat(44.0));
    let tip = lang.tr("Обновить соединения", "Refresh connections");
    if round_icon_button(
        ui,
        ink,
        refresh,
        "stats-connections-refresh",
        17.0,
        ink.dim,
        connected,
        tip,
    )
    .clicked()
        && connected
    {
        actions.push(Action::RefreshStats);
    }
    y += 44.0 + 12.0;

    let field_w = if bp.le(900.0) {
        inner_w
    } else {
        inner_w.min(520.0)
    };
    let field = Rect::from_min_size(pos2(left, y), vec2(field_w, 44.0));
    field_box(ui, ink, field);
    input(
        ui,
        ink,
        field,
        "connections-query",
        lang.tr(
            "Поиск по процессу, адресу, серверу...",
            "Search process, address, server...",
        ),
        12.5,
        13.0,
    );
    y += 44.0 + 12.0;

    let table = Rect::from_min_size(pos2(left, y), vec2(inner_w, table_h));
    table_box(ui, ink, table);
    let content = table.shrink(1.0);
    if !connected {
        state_panel(
            ui,
            ink,
            Rect::from_min_size(content.left_top(), vec2(content.width(), 180.0)),
            180.0,
            "—",
            lang.tr("Нет активного подключения", "Not connected"),
            Some(lang.tr(
                "Подключитесь к VPN, чтобы увидеть реальные соединения.",
                "Connect to the VPN to see actual connections.",
            )),
        );
    } else if rows.is_empty() {
        let title = if query.is_empty() {
            lang.tr(
                "Активных TCP-соединений пока нет",
                "No active TCP connections yet",
            )
        } else {
            lang.tr("Ничего не найдено", "No matches")
        };
        let used = state_panel(
            ui,
            ink,
            Rect::from_min_size(content.left_top(), vec2(content.width(), 180.0)),
            180.0,
            "—",
            title,
            None,
        );
        if !query.is_empty() {
            let label = lang.tr("Сбросить фильтры", "Reset filters");
            let w = btn_width(ui, label);
            let rect = Rect::from_min_size(
                pos2(content.center().x - w / 2.0, content.top() + used - 22.0),
                vec2(w, 44.0),
            );
            if btn(ui, ink, rect, label, false, "connections-reset-filter").clicked() {
                set_memory_string(ui, "connections-query", String::new());
            }
        }
    } else {
        let mut row_top = content.top();
        for (i, row) in rows.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(content.left(), row_top),
                vec2(content.width(), row_heights[i]),
            );
            connection_row(ui, ink, lang, stacked, rect, row, actions);
            if i + 1 < rows.len() {
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() - 0.5,
                    Stroke::new(1.0, alpha(ink.text, 0.05)),
                );
            }
            row_top += row_heights[i];
        }
    }
}

/// Heights of the cells of a live row (`.connections-live-row`, Signal padding 10×12).
const CELL_LABELLED: f32 = 14.5 + 5.0 + 18.85 + 2.0 + 15.95;
const CELL_ENDPOINT: f32 = 18.85 + 2.0 + 15.95;
const CELL_SOURCE: f32 = 14.5 + 5.0 + 17.4;

fn connection_row_height(stacked: bool) -> f32 {
    if stacked {
        // endpoint|badge, process, server, source, state, quick actions; gap 14.
        10.0 + CELL_ENDPOINT
            + 14.0
            + CELL_LABELLED
            + 14.0
            + CELL_LABELLED
            + 14.0
            + CELL_SOURCE
            + 14.0
            + 24.0
            + 14.0
            + 44.0
            + 10.0
    } else {
        10.0 + CELL_LABELLED + 16.0 + CELL_LABELLED + 16.0 + 44.0 + 10.0
    }
}

/// A neutral pill (`.connections-badge` in Signal / `.connections-kind`).
fn pill(ui: &Ui, ink: &Ink, pos: Pos2, max_w: f32, text: &str, badge: bool) -> Rect {
    let style = if badge {
        Txt::mono(10.0, ink.dim).ls(0.8).lh(14.5)
    } else {
        Txt::sans(11.0, 700, ink.dim).lh(15.95)
    };
    let label = if badge {
        text.to_uppercase()
    } else {
        text.to_owned()
    };
    let w = (text_width(ui, &label, &style) + 18.0).min(max_w);
    let h = style.line + 8.0;
    let rect = Rect::from_min_size(pos, vec2(w, h));
    if badge {
        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            alpha(ink.text, 0.04),
            Stroke::new(1.0, alpha(ink.text, 0.075)),
            StrokeKind::Inside,
        );
    } else {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), alpha(ink.text, 0.04));
    }
    text_clipped(ui, pos + vec2(9.0, 4.0), w - 18.0, &label, &style);
    rect
}

/// `.connections-live-row` of the Signal connections page: endpoint, process,
/// route badge / server, source, state / quick rule buttons (one column at ≤767).
fn connection_row(
    ui: &Ui,
    ink: &Ink,
    lang: Lang,
    stacked: bool,
    rect: Rect,
    row: &ConnectionRow,
    actions: &mut Vec<Action>,
) {
    let hover = ui.rect_contains_pointer(rect);
    if hover {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, alpha(ink.text, 0.04));
    }
    let left = rect.left() + 12.0;
    let right = rect.right() - 12.0;
    let label = Txt::sans(10.0, 400, ink.dim).lh(14.5);
    let target = Txt::mono(13.0, ink.text).lh(18.85);
    let faint = Txt::sans(11.0, 700, ink.dim).lh(15.95);
    let strong = Txt::sans(13.0, 800, ink.text).lh(18.85);

    let route = match row.route.as_str() {
        "proxy" => "VPN",
        "direct" => "Direct",
        "block" => lang.tr("Блок", "Block"),
        _ => lang.tr("Неизвестно", "Unknown"),
    };
    let badge_style = Txt::mono(10.0, ink.dim).ls(0.8).lh(14.5);
    let badge_w = text_width(ui, &route.to_uppercase(), &badge_style) + 18.0;

    // Labelled cell: 10 px label, strong line, faint detail.
    let labelled = |pos: Pos2, w: f32, title: &str, main: &str, detail: &str| {
        text_at(ui, pos, title, &label);
        text_clipped(ui, pos + vec2(0.0, 19.5), w, main, &strong);
        text_clipped(ui, pos + vec2(0.0, 19.5 + 20.85), w, detail, &faint);
    };
    let endpoint = |pos: Pos2, w: f32| {
        text_clipped(ui, pos, w, &row.destination, &target);
        let proto = if row.remote_port > 0 {
            format!("{} · {}", row.protocol, row.remote_port)
        } else {
            row.protocol.clone()
        };
        text_clipped(ui, pos + vec2(0.0, 20.85), w, &proto, &faint);
    };
    let server_name = row
        .server_name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            match row.route.as_str() {
                "direct" => "Direct",
                "block" => lang.tr("Блок", "Block"),
                _ => lang.tr("Без сервера", "No server"),
            }
            .to_owned()
        });
    let server_detail = row
        .server_protocol
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| row.rule.clone());
    let source = |pos: Pos2, w: f32| {
        text_at(ui, pos, lang.tr("Источник", "Source"), &label);
        text_clipped(
            ui,
            pos + vec2(0.0, 19.5),
            w,
            &row.source,
            &Txt::mono(12.0, ink.dim).lh(17.4),
        );
    };

    let mut y = rect.top() + 10.0;
    let quick_top = if stacked {
        let w = right - left;
        endpoint(pos2(left, y), w - badge_w - 14.0);
        pill(
            ui,
            ink,
            pos2(right - badge_w, y + 6.0),
            badge_w,
            route,
            true,
        );
        y += CELL_ENDPOINT + 14.0;
        labelled(
            pos2(left, y),
            w,
            lang.tr("Процесс", "Process"),
            &row.display_process(),
            &row.process_detail(),
        );
        y += CELL_LABELLED + 14.0;
        labelled(
            pos2(left, y),
            w,
            lang.tr("Сервер", "Server"),
            &server_name,
            &server_detail,
        );
        y += CELL_LABELLED + 14.0;
        source(pos2(left, y), w);
        y += CELL_SOURCE + 14.0;
        pill(ui, ink, pos2(left, y), w, &row.state, false);
        y + 24.0 + 14.0
    } else {
        // minmax(0,1.2fr) minmax(0,1fr) auto, column gap 24.
        let free = right - left - badge_w.max(80.0) - 48.0;
        let first = free * 1.2 / 2.2;
        let second = free - first;
        let x2 = left + first + 24.0;
        let x3 = x2 + second + 24.0;
        endpoint(pos2(left, y + (CELL_LABELLED - CELL_ENDPOINT) / 2.0), first);
        labelled(
            pos2(x2, y),
            second,
            lang.tr("Процесс", "Process"),
            &row.display_process(),
            &row.process_detail(),
        );
        pill(
            ui,
            ink,
            pos2(x3, y + (CELL_LABELLED - 22.5) / 2.0),
            right - x3,
            route,
            true,
        );
        y += CELL_LABELLED + 16.0;
        labelled(
            pos2(left, y),
            first,
            lang.tr("Сервер", "Server"),
            &server_name,
            &server_detail,
        );
        source(pos2(x2, y + (CELL_LABELLED - CELL_SOURCE) / 2.0), second);
        pill(
            ui,
            ink,
            pos2(x3, y + (CELL_LABELLED - 24.0) / 2.0),
            right - x3,
            &row.state,
            false,
        );
        y + CELL_LABELLED + 16.0
    };

    // `.connections-quick-actions`: VPN / Direct per app, × blocks the address.
    let path = row.process_path.clone().filter(|p| !p.trim().is_empty());
    let target_ok = crate::model::normalize_rule_target(&row.remote_address).is_some();
    let buttons = [
        (
            "VPN",
            lang.tr("VPN для приложения", "VPN for this app"),
            path.is_some(),
            0,
        ),
        (
            "Direct",
            lang.tr("Напрямую для приложения", "Direct for this app"),
            path.is_some(),
            1,
        ),
        (
            "×",
            lang.tr("Блокировать адрес", "Block this address"),
            target_ok,
            2,
        ),
    ];
    let style = Txt::sans(11.0, 800, ink.dim).lh(15.95);
    let mut x = left;
    for (text, tip, enabled, kind) in buttons {
        let w = (text_width(ui, text, &style) + 18.0).max(44.0);
        let b = Rect::from_min_size(pos2(x, quick_top), vec2(w, 44.0));
        let response = click(ui, b, ("quick", &row.id, kind)).on_hover_text(tip);
        let fade = if enabled { 1.0 } else { 0.38 };
        let (fill, color) = match kind {
            0 => (alpha(ink.accent, 0.18), ink.accent),
            2 => (
                alpha(ink.surface, 0.88),
                Color32::from_rgb(0xff, 0x7f, 0x87),
            ),
            _ => (alpha(ink.surface, 0.88), ink.dim),
        };
        let border = if enabled && response.hovered() {
            ink.accent
        } else {
            alpha(ink.border, 0.84)
        };
        ui.painter().rect(
            b,
            CornerRadius::same(9),
            fill.gamma_multiply(fade),
            Stroke::new(1.0, border.gamma_multiply(fade)),
            StrokeKind::Inside,
        );
        let color = if enabled && response.hovered() && kind == 1 {
            ink.text
        } else {
            color
        };
        text_center(
            ui,
            b.center().x,
            b.center().y - 7.97,
            text,
            &Txt {
                color: color.gamma_multiply(fade),
                ..style.clone()
            },
        );
        if enabled && response.clicked() {
            actions.push(match (kind, &path) {
                (2, _) => Action::RouteTarget(
                    row.remote_address.clone(),
                    Some(crate::model::RuleAction::Block),
                ),
                (_, Some(path)) => {
                    Action::RouteProcess(path.clone(), row.display_process(), kind == 0)
                }
                _ => continue,
            });
        }
        x += w + 5.0;
    }
}

/// Connections → Rules: target field with Block / Direct / VPN, then the
/// rules of the active routing profile (`.connections-table`).
fn rules_section(ui: &mut Ui, app: &AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let rules = &app.stats.rules;
    let loaded = app.stats.rules_loaded;
    let width = ui.available_width();
    let pad = bp.section_pad(17.0);
    let inner_w = width - 2.0 * pad;
    let narrow_toolbar = bp.le(900.0);
    let compact = bp.le(767.0);

    // Toolbar: input + three actions in one grid row, one column at ≤900.
    let button_style = Txt::sans(13.0, 600, ink.dim).lh(18.85);
    let buttons = [
        (
            crate::model::RuleAction::Block,
            "stats-rule-block",
            lang.tr("Блокировать", "Block"),
        ),
        (
            crate::model::RuleAction::Direct,
            "stats-rule-direct",
            lang.tr("Напрямую", "Direct"),
        ),
        (
            crate::model::RuleAction::Proxy,
            "stats-rule-proxy",
            lang.tr("Через VPN", "VPN"),
        ),
    ];
    let button_w: Vec<f32> = buttons
        .iter()
        .map(|(_, _, l)| 14.0 + 17.0 + 8.0 + text_width(ui, l, &button_style) + 14.0)
        .collect();
    let toolbar_h = if narrow_toolbar {
        44.0 + 3.0 * (10.0 + 40.0)
    } else {
        44.0
    };
    let head_h = if compact { 0.0 } else { 40.95 };
    let row_h = 70.0;
    let table_h = if !loaded || rules.is_empty() {
        251.0
    } else {
        (head_h + rules.len() as f32 * row_h + 2.0).max(251.0)
    };
    let height = pad + 44.0 + 12.0 + toolbar_h + 12.0 + table_h + pad;
    let section = block(ui, height);
    surface(ui, ink, section, 18);
    let left = section.left() + pad;
    let mut y = section.top() + pad;
    section_title_block(
        ui,
        ink,
        Rect::from_min_size(pos2(left, y), vec2(inner_w, 44.0)),
        lang.tr("Правила маршрутизации", "Routing rules"),
        &format!("{} {}", rules.len(), lang.tr("правил", "rules")),
    );
    y += 44.0 + 12.0;

    let buttons_total: f32 = button_w.iter().sum::<f32>() + 3.0 * 10.0;
    let field_w = if narrow_toolbar {
        inner_w
    } else {
        inner_w - buttons_total
    };
    let field = Rect::from_min_size(pos2(left, y), vec2(field_w, 44.0));
    field_box(ui, ink, field);
    let (value, enter) = input(
        ui,
        ink,
        field,
        "connections-target",
        lang.tr(
            "site.com, domain:site.com или geoip:ru",
            "site.com, domain:site.com, or geoip:ru",
        ),
        12.5,
        13.0,
    );
    let mut submit: Option<crate::model::RuleAction> =
        enter.then_some(crate::model::RuleAction::Block);
    let mut bx = field.right() + 10.0;
    let mut by = y;
    for (i, (action, icon_id, label)) in buttons.iter().enumerate() {
        let rect = if narrow_toolbar {
            by += if i == 0 { 44.0 + 10.0 } else { 40.0 + 10.0 };
            Rect::from_min_size(pos2(left, by), vec2(inner_w, 40.0))
        } else {
            let r = Rect::from_min_size(pos2(bx, y + 2.0), vec2(button_w[i], 40.0));
            bx += button_w[i] + 10.0;
            r
        };
        let response = click(ui, rect, ("rule-action", i));
        let block = *action == crate::model::RuleAction::Block;
        let color = if block {
            Color32::from_rgb(0xff, 0x85, 0x85)
        } else if response.hovered() {
            ink.text
        } else {
            ink.dim
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(20),
            alpha(ink.text, if response.hovered() { 0.07 } else { 0.04 }),
            Stroke::new(
                1.0,
                if response.hovered() {
                    ink.strong
                } else {
                    alpha(ink.text, 0.15)
                },
            ),
            StrokeKind::Inside,
        );
        let content = 17.0 + 8.0 + text_width(ui, label, &button_style);
        let start = rect.center().x - content / 2.0;
        icon(ui, icon_id, pos2(start + 8.5, rect.center().y), 17.0, color);
        text_at(
            ui,
            pos2(start + 25.0, rect.center().y - 9.4),
            label,
            &Txt {
                color,
                ..button_style.clone()
            },
        );
        if response.clicked() {
            submit = Some(*action);
        }
    }
    if let Some(action) = submit {
        if crate::model::normalize_rule_target(&value).is_some() {
            set_memory_string(ui, "connections-target", String::new());
        }
        actions.push(Action::RouteTarget(value, Some(action)));
    }
    y += toolbar_h + 12.0;

    let table = Rect::from_min_size(pos2(left, y), vec2(inner_w, table_h));
    table_box(ui, ink, table);
    let content = table.shrink(1.0);
    if !loaded || rules.is_empty() {
        state_panel(
            ui,
            ink,
            Rect::from_min_size(content.left_top(), vec2(content.width(), 180.0)),
            180.0,
            if loaded { "—" } else { "…" },
            if loaded {
                lang.tr("Правил пока нет", "No rules yet")
            } else {
                lang.tr("Загружаем данные…", "Loading data…")
            },
            None,
        );
        return;
    }
    let mut top = content.top();
    if !compact {
        // `.connections-table-head`: 1fr 120 110 48, padding 12×18.
        let head = Txt::sans(11.0, 800, ink.dim).lh(15.95);
        let cols = [
            lang.tr("Цель", "Target"),
            lang.tr("Правило", "Rule"),
            lang.tr("Источник", "Source"),
        ];
        let first = content.width() - 36.0 - 120.0 - 110.0 - 48.0 - 36.0;
        let xs = [0.0, first + 12.0, first + 144.0];
        for (i, text) in cols.iter().enumerate() {
            text_at(
                ui,
                pos2(content.left() + 18.0 + xs[i], top + 12.0),
                &text.to_uppercase(),
                &head,
            );
        }
        ui.painter().hline(
            content.x_range(),
            top + head_h - 0.5,
            Stroke::new(1.0, ink.border),
        );
        top += head_h;
    }
    for (i, rule) in rules.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(content.left(), top + i as f32 * row_h),
            vec2(content.width(), row_h),
        );
        if ui.rect_contains_pointer(rect) {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, alpha(ink.text, 0.04));
        }
        // Signal turns the row into a flex line: target, badge, kind, remove (gap 14).
        let action_label = match rule.action {
            crate::model::RuleAction::Block => lang.tr("Блок", "Block"),
            crate::model::RuleAction::Direct => lang.tr("Напрямую", "Direct"),
            crate::model::RuleAction::Proxy => "VPN",
        };
        let kind = if rule.ip {
            "IP"
        } else {
            lang.tr("Домен", "Domain")
        };
        let target = rule
            .target
            .strip_prefix("domain:")
            .or_else(|| rule.target.strip_prefix("DOMAIN:"))
            .unwrap_or(&rule.target);
        let target_style = Txt::mono(13.0, ink.text).lh(18.85);
        let badge_w = text_width(
            ui,
            &action_label.to_uppercase(),
            &Txt::mono(10.0, ink.dim).ls(0.8),
        ) + 18.0;
        let kind_w = if compact {
            0.0
        } else {
            text_width(ui, kind, &Txt::sans(11.0, 700, ink.dim)) + 18.0 + 14.0
        };
        let fixed = badge_w + 14.0 + kind_w + 44.0 + 14.0;
        let x = rect.left() + 15.0;
        let target_w = text_width(ui, target, &target_style).min(rect.width() - 30.0 - fixed);
        text_clipped(
            ui,
            pos2(x, rect.center().y - 9.4),
            target_w,
            target,
            &target_style,
        );
        let mut px = x + target_w + 14.0;
        let badge = pill(
            ui,
            ink,
            pos2(px, rect.center().y - 11.25),
            badge_w,
            action_label,
            true,
        );
        px = badge.right() + 14.0;
        if !compact {
            let k = pill(
                ui,
                ink,
                pos2(px, rect.center().y - 12.0),
                kind_w,
                kind,
                false,
            );
            px = k.right() + 14.0;
        }
        let remove = Rect::from_min_size(pos2(px, rect.center().y - 22.0), Vec2::splat(44.0));
        let response =
            click(ui, remove, ("rule-remove", i)).on_hover_text(lang.tr("Убрать", "Remove"));
        let color = if response.hovered() {
            ui.painter().rect_filled(
                remove,
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(255, 80, 80, 31),
            );
            Color32::from_rgb(0xff, 0x6b, 0x6b)
        } else {
            ink.dim
        };
        icon(ui, "stats-rule-trash", remove.center(), 17.0, color);
        if response.clicked() {
            actions.push(Action::RouteTarget(rule.target.clone(), None));
        }
    }
}

// ------------------------------------------------------------------ /tunnel-logs

fn level_color(ink: &Ink, level: &str) -> Color32 {
    match (level, ink.dark) {
        ("info", true) => Color32::from_rgb(0x7b, 0xe0, 0x84),
        ("info", false) => Color32::from_rgb(0x08, 0x7f, 0x46),
        ("warn", true) => Color32::from_rgb(0xf5, 0xc0, 0x40),
        ("warn", false) => Color32::from_rgb(0x94, 0x62, 0x00),
        ("error", true) => Color32::from_rgb(0xff, 0x80, 0x80),
        ("error", false) => Color32::from_rgb(0xb4, 0x23, 0x18),
        ("debug", true) => ink.accent_bright,
        ("debug", false) => Color32::from_rgb(0x5b, 0x3b, 0xd6),
        _ => ink.dim,
    }
}

fn logs_page(ui: &mut Ui, app: &mut AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let bp = Bp::of(ui);
    let paused = memory_flag(ui, "logs-paused", false);
    // `.secondary-status` pill in the header actions.
    let status = if paused {
        lang.tr("Обновление приостановлено", "Updates paused")
    } else {
        lang.tr("В реальном времени", "Live updates")
    };
    let status_style = Txt::sans(12.0, 400, ink.dim).lh(17.4);
    let pill_size = vec2(text_width(ui, status, &status_style) + 30.0, 39.0);
    let pill = secondary_header(
        ui,
        ink,
        lang,
        lang.tr("Логи", "App logs"),
        lang.tr(
            "События Nimbo, Xray, TUN и системного сервиса",
            "Events from Nimbo, Xray, TUN, and the system helper",
        ),
        Some(pill_size),
    );
    if let Some(pill) = pill {
        ui.painter().rect_stroke(
            pill,
            CornerRadius::same(12),
            Stroke::new(1.0, ink.border),
            StrokeKind::Inside,
        );
        text_at(
            ui,
            pos2(pill.left() + 15.0, pill.top() + 11.0),
            status,
            &status_style,
        );
    }
    gap(ui, 12.0);

    // While paused the list keeps the snapshot taken when pausing.
    let snapshot_id = Id::unique(("nimbo-stats", "logs-snapshot"));
    let entries: Vec<LogRow> = if paused {
        ui.data(|d| d.get_temp::<Vec<LogRow>>(snapshot_id))
            .unwrap_or_else(|| app.stats.logs.clone())
    } else {
        app.stats.logs.clone()
    };
    let level = {
        let v = memory_string(ui, "logs-level");
        if v.is_empty() {
            "all".to_owned()
        } else {
            v
        }
    };
    let source = {
        let v = memory_string(ui, "logs-source");
        if v.is_empty() {
            "all".to_owned()
        } else {
            v
        }
    };
    let query = memory_string(ui, "logs-query").trim().to_lowercase();
    let filtered: Vec<&LogRow> = entries
        .iter()
        .filter(|e| level == "all" || e.level.eq_ignore_ascii_case(&level))
        .filter(|e| source == "all" || e.source == source)
        .filter(|e| {
            query.is_empty()
                || e.message.to_lowercase().contains(&query)
                || e.time.to_lowercase().contains(&query)
                || e.source.to_lowercase().contains(&query)
        })
        .collect();
    let levels = ["info", "warn", "error", "debug"];
    let counts: Vec<usize> = levels
        .iter()
        .map(|l| {
            entries
                .iter()
                .filter(|e| e.level.eq_ignore_ascii_case(l))
                .count()
        })
        .collect();
    let mut sources: Vec<String> = entries
        .iter()
        .map(|e| {
            if e.source.is_empty() {
                "core".to_owned()
            } else {
                e.source.clone()
            }
        })
        .collect();
    sources.sort();
    sources.dedup();

    // `.tunnel-logs-actions` geometry: one row when wide; wraps at ≤980 with the
    // search on its own row at ≤767 and 130 px selects.
    let pad = if bp.le(767.0) { 17.0 } else { 21.0 };
    let inner_w = ui.available_width() - 2.0 * pad;
    let report = lang.tr("Отчёт об ошибке", "Report a problem");
    let report_w = btn_width(ui, report);
    let (level_w, source_w) = if bp.le(980.0) {
        (130.0, 130.0)
    } else {
        (140.0, 155.0)
    };
    let icons_w = 3.0 * 44.0 + 2.0 * 8.0;
    let fixed = report_w + 8.0 + level_w + 8.0 + source_w + 8.0 + icons_w + 8.0;
    let one_row = !bp.le(767.0) && inner_w - fixed >= 160.0;
    // Offsets of: report, search, level, source, refresh, folder, clear.
    let (slots, actions_h): (Vec<Rect>, f32) = if one_row {
        let search_w = inner_w - fixed;
        let mut x = 0.0;
        let mut out = Vec::new();
        for w in [report_w, search_w, level_w, source_w, 44.0, 44.0, 44.0] {
            out.push(Rect::from_min_size(pos2(x, 0.0), vec2(w, 44.0)));
            x += w + 8.0;
        }
        (out, 44.0)
    } else {
        let mut out = vec![
            Rect::from_min_size(pos2(0.0, 0.0), vec2(report_w, 44.0)),
            Rect::from_min_size(pos2(0.0, 52.0), vec2(inner_w, 44.0)),
        ];
        let widths = [level_w, source_w, 44.0, 44.0, 44.0];
        let (offsets, h) = flow(&widths, inner_w, 8.0, 8.0, 44.0);
        for (i, w) in widths.iter().enumerate() {
            out.push(Rect::from_min_size(
                pos2(offsets[i].x, 104.0 + offsets[i].y),
                vec2(*w, 44.0),
            ));
        }
        (out, 104.0 + h)
    };

    // `.logs-controls`
    let controls = block(ui, pad + 34.0 + actions_h + pad - 1.0);
    surface(ui, ink, controls, 18);
    let left = controls.left() + pad;
    let summary = Txt::sans(12.0, 400, ink.dim).lh(17.4);
    let mut x = left;
    let records = if lang.is_ru() {
        format!("{} записей", entries.len())
    } else {
        format!("{} records", entries.len())
    };
    let shown = if lang.is_ru() {
        format!("показано {}", filtered.len())
    } else {
        format!("{} shown", filtered.len())
    };
    let summary_top = controls.top() + pad;
    x = text_at(ui, pos2(x, summary_top), &records, &summary).right() + 6.0;
    x = text_at(ui, pos2(x, summary_top), &shown, &summary).right() + 6.0;
    let chip_style = Txt::sans(11.0, 700, ink.dim).ls(0.2).lh(15.95);
    for (i, name) in levels.iter().enumerate() {
        if counts[i] == 0 {
            continue;
        }
        let label = format!("{} {}", name.to_uppercase(), counts[i]);
        let w = text_width(ui, &label, &chip_style) + 18.0;
        let chip = Rect::from_min_size(pos2(x, summary_top - 2.5), vec2(w, 22.0));
        let response = click(ui, chip, ("chip", *name));
        let active = level == *name;
        let color = if *name == "error" {
            level_color(ink, name)
        } else {
            ink.dim
        };
        let (fill, stroke) = if *name == "error" {
            (
                alpha(color, if active { 0.1 } else { 0.045 }),
                alpha(color, if active { 1.0 } else { 0.3 }),
            )
        } else {
            (
                ink.card,
                if active || response.hovered() {
                    ink.dim
                } else {
                    ink.border
                },
            )
        };
        ui.painter().rect(
            chip,
            CornerRadius::same(11),
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        text_center(
            ui,
            chip.center().x,
            chip.center().y - 7.97,
            &label,
            &Txt {
                color,
                ..chip_style.clone()
            },
        );
        if response.clicked() {
            set_memory_string(
                ui,
                "logs-level",
                if active {
                    "all".into()
                } else {
                    (*name).to_owned()
                },
            );
        }
        x = chip.right() + 6.0;
    }

    let origin = vec2(left, controls.top() + pad + 34.0);
    let slot = |i: usize| slots[i].translate(origin);
    if btn(ui, ink, slot(0), report, false, "report").clicked() {
        actions.push(Action::Copy(support_report(app, &entries)));
    }
    let search = slot(1).shrink2(vec2(0.0, 3.0));
    ui.painter().rect(
        search,
        CornerRadius::same(10),
        alpha(Color32::BLACK, if ink.dark { 0.25 } else { 0.04 }),
        Stroke::new(1.0, ink.border),
        StrokeKind::Inside,
    );
    icon(
        ui,
        "3c625a5e",
        pos2(search.left() + 21.0, search.center().y),
        16.0,
        ink.dim,
    );
    input(
        ui,
        ink,
        search.translate(vec2(0.0, -2.0)),
        "logs-query",
        lang.tr("Поиск по логам...", "Search logs..."),
        12.5,
        67.0,
    );

    let all = lang.tr("Все", "All");
    let mut level_options = vec![("all".to_owned(), format!("{all} · {}", entries.len()))];
    for (i, name) in levels.iter().enumerate() {
        level_options.push((
            (*name).to_owned(),
            format!("{} · {}", name.to_uppercase(), counts[i]),
        ));
    }
    select(ui, ink, slot(2), "logs-level", &level, &level_options);
    let mut source_options = vec![(
        "all".to_owned(),
        lang.tr("Все источники", "All sources").to_owned(),
    )];
    source_options.extend(sources.iter().map(|s| (s.clone(), s.clone())));
    select(ui, ink, slot(3), "logs-source", &source, &source_options);

    let buttons = [
        ("5ca7153b", 21.0, lang.tr("Обновить", "Refresh")),
        (
            "11521f9b",
            16.0,
            lang.tr("Открыть папку логов", "Open logs folder"),
        ),
        ("5432ed37", 16.0, lang.tr("Очистить", "Clear")),
    ];
    for (i, (id, size, tip)) in buttons.into_iter().enumerate() {
        if round_icon_button(ui, ink, slot(4 + i), id, size, ink.text, true, tip).clicked() {
            match i {
                0 => actions.push(Action::RefreshLogs),
                1 => actions.push(Action::OpenLogsFolder),
                _ => open_confirm(ui, Confirm::ClearLogs),
            }
        }
    }
    gap(ui, 13.0);

    // `.tunnel-logs-container`: list + footer.
    let viewport = ui.ctx().content_rect().height();
    let list_h = (viewport * 0.48).clamp(240.0, 600.0).floor();
    let style = Txt::sans(12.0, 400, ink.dim).lh(17.4);
    let never = lang.tr("Еще не обновлялось", "Not updated yet");
    let checks = [
        (
            "logs-autoscroll",
            lang.tr("Автопрокрутка", "Auto-scroll"),
            true,
        ),
        ("logs-paused", lang.tr("Пауза", "Pause"), false),
    ];
    let count = if lang.is_ru() {
        format!("{} записей", filtered.len())
    } else {
        format!("{} records", filtered.len())
    };
    // `.tunnel-logs-footer`: flex-wrap, gap 16, padding 16×20; the count is pushed right.
    let mut footer_items: Vec<f32> = Vec::new();
    if entries.is_empty() {
        footer_items.push(text_width(ui, never, &style));
    }
    for (_, label, _) in checks {
        footer_items.push(13.0 + 6.0 + text_width(ui, label, &style));
    }
    footer_items.push(text_width(ui, &count, &style));
    let footer_inner = ui.available_width() - 2.0 - 40.0;
    let (footer_pos, footer_rows_h) = flow(&footer_items, footer_inner, 16.0, 16.0, 44.0);
    let footer_h = 16.0 + footer_rows_h + 16.0 + 1.0;
    let container = block(ui, 1.0 + list_h + footer_h + 1.0);
    surface(ui, ink, container, 18);
    let list = Rect::from_min_size(
        container.left_top() + vec2(1.0, 1.0),
        vec2(container.width() - 2.0, list_h),
    );
    if filtered.is_empty() {
        let filtering = !query.is_empty() || level != "all" || source != "all";
        let used = state_panel(
            ui,
            ink,
            list.shrink(4.0),
            180.0,
            "—",
            if filtering {
                lang.tr("Ничего не найдено", "No matches")
            } else {
                lang.tr("В журнале пока нет записей", "No log entries yet")
            },
            Some(lang.tr(
                "События запуска, подключения и работы системного сервиса появятся здесь.",
                "Startup, connection, and helper-service events will appear here.",
            )),
        );
        if filtering {
            let label = lang.tr("Сбросить фильтры", "Reset filters");
            let w = btn_width(ui, label);
            let rect = Rect::from_min_size(
                pos2(list.center().x - w / 2.0, list.top() + 4.0 + used - 22.0),
                vec2(w, 44.0),
            );
            if btn(ui, ink, rect, label, false, "logs-reset-filters").clicked() {
                for key in ["logs-query", "logs-level", "logs-source"] {
                    set_memory_string(ui, key, String::new());
                }
            }
        }
    } else {
        let auto_scroll = memory_flag(ui, "logs-autoscroll", true);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(4.0)));
        egui::ScrollArea::vertical()
            .id_salt("tunnel-logs-list")
            .max_height(list_h - 8.0)
            .auto_shrink([false, false])
            .stick_to_bottom(auto_scroll)
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = ui.available_width();
                for entry in &filtered {
                    log_row(ui, ink, bp, width, entry);
                }
            });
    }

    let footer = Rect::from_min_size(
        pos2(container.left() + 1.0, list.bottom()),
        vec2(container.width() - 2.0, footer_h),
    );
    ui.painter().hline(
        footer.x_range(),
        footer.top() + 0.5,
        Stroke::new(1.0, ink.border),
    );
    let origin = footer.left_top() + vec2(20.0, 17.0);
    let mut item = 0;
    if entries.is_empty() {
        let p = origin + footer_pos[0];
        text_at(ui, pos2(p.x, p.y + 22.0 - 8.7), never, &style);
        item = 1;
    }
    for (key, label, default) in checks {
        let p = origin + footer_pos[item];
        let w = footer_items[item];
        item += 1;
        let checked = memory_flag(ui, key, default);
        let rect = Rect::from_min_size(p, vec2(w, 44.0));
        let response = click(ui, rect, key);
        let boxr = Rect::from_min_size(pos2(p.x, p.y + 22.0 - 6.5), Vec2::splat(13.0));
        if checked {
            ui.painter()
                .rect_filled(boxr, CornerRadius::same(3), ink.accent);
            let c = boxr.center();
            ui.painter().add(egui::Shape::line(
                vec![
                    c + vec2(-3.5, 0.0),
                    c + vec2(-1.0, 2.5),
                    c + vec2(3.5, -2.5),
                ],
                Stroke::new(1.6, ink.on_accent),
            ));
        } else {
            ui.painter().rect(
                boxr,
                CornerRadius::same(3),
                ink.surface,
                Stroke::new(1.0, ink.strong),
                StrokeKind::Inside,
            );
        }
        text_at(ui, pos2(p.x + 19.0, p.y + 22.0 - 8.7), label, &style);
        if response.clicked() {
            set_memory_flag(ui, key, !checked);
            if key == "logs-paused" {
                if checked {
                    ui.data_mut(|d| d.remove::<Vec<LogRow>>(snapshot_id));
                    actions.push(Action::RefreshLogs);
                } else {
                    let snapshot = app.stats.logs.clone();
                    ui.data_mut(|d| d.insert_temp(snapshot_id, snapshot));
                }
            }
        }
    }
    // `margin-left: auto`: right edge of its row.
    let p = origin + footer_pos[item];
    text_right(ui, footer.right() - 20.0, p.y + 22.0 - 8.7, &count, &style);
}

/// `.tunnel-logs-row`: 54 / 70 / 150 / 1fr, gap 12, padding 14×18, mono 12. At
/// ≤980 the timestamp hides (50 / 76 / 1fr); at ≤767 the message moves under the
/// level (50 / 1fr, gap 8) and at ≤640 the source hides.
fn log_row(ui: &mut Ui, ink: &Ink, bp: Bp, width: f32, entry: &LogRow) {
    let text_style = Txt::mono(12.0, ink.text).lh(18.6);
    let stacked = bp.le(767.0);
    let (level_w, source_w, time_w, gap_x) = if stacked {
        (50.0, if bp.le(640.0) { 0.0 } else { 120.0 }, 0.0, 8.0)
    } else if bp.le(980.0) {
        (50.0, 76.0, 0.0, 12.0)
    } else {
        (54.0, 70.0, 150.0, 12.0)
    };
    let message_left = if stacked {
        18.0
    } else {
        18.0 + level_w + gap_x + source_w + gap_x + if time_w > 0.0 { time_w + gap_x } else { 0.0 }
    };
    let message_w = (width - message_left - 18.0).max(80.0);
    let galley = layout(ui, &entry.message, &text_style, Some(message_w), false);
    let message_top = if stacked { 18.6 + 8.0 } else { 0.0 };
    let height = 14.0 + message_top + galley.size().y.max(18.6) + 14.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, alpha(ink.text, 0.028));
    }
    let top = rect.top() + 14.0;
    let mut x = rect.left() + 18.0;
    let level = entry.level.to_lowercase();
    text_clipped(
        ui,
        pos2(x, top + 1.0),
        level_w,
        &level.to_uppercase(),
        &Txt::mono(11.0, level_color(ink, &level)).ls(0.4).lh(17.05),
    );
    x += level_w + gap_x;
    let source = if entry.source.is_empty() {
        "core"
    } else {
        entry.source.as_str()
    };
    if source_w > 0.0 {
        text_clipped(
            ui,
            pos2(x, top),
            source_w,
            source,
            &Txt::mono(12.0, ink.dim).lh(18.6),
        );
        x += source_w + gap_x;
    }
    if time_w > 0.0 {
        let time = if entry.time.is_empty() {
            "--"
        } else {
            entry.time.as_str()
        };
        text_clipped(
            ui,
            pos2(x, top),
            time_w,
            time,
            &Txt::mono(12.0, ink.dim).lh(18.6),
        );
    }
    ui.painter().galley(
        pos2(rect.left() + message_left, top + message_top),
        galley,
        ink.text,
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, ink.border),
    );
}

// ------------------------------------------------------------------ dialogs

/// Confirmations of this area (React `Dialog`): reset totals, clear logs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    ResetTraffic,
    ClearLogs,
}

fn confirm_id() -> Id {
    Id::unique(("nimbo-stats", "confirm"))
}

fn open_confirm(ui: &Ui, confirm: Confirm) {
    ui.data_mut(|d| d.insert_temp(confirm_id(), confirm));
}

/// `.universal-dialog`: 20 px radius, head 16×20 with ×, body 20, footer with
/// Cancel / primary buttons (`flex: 1 1 150px`).
fn confirm_dialogs(ui: &Ui, app: &AppView, ink: &Ink, actions: &mut Vec<Action>) {
    let Some(confirm) = ui.data(|d| d.get_temp::<Confirm>(confirm_id())) else {
        return;
    };
    let lang = app.lang;
    let (title, body, confirm_label, action) = match confirm {
        Confirm::ResetTraffic => (
            lang.tr("Сбросить", "Reset"),
            lang.tr(
                "Сброс затронет накопленные счётчики трафика.",
                "This resets accumulated traffic counters.",
            ),
            lang.tr("Сбросить", "Reset"),
            Action::ResetTraffic,
        ),
        Confirm::ClearLogs => (
            lang.tr("Очистить логи?", "Clear logs?"),
            lang.tr(
                "Записи журнала туннеля будут удалены. Настройки подключения останутся без изменений.",
                "Tunnel log entries will be removed. Connection settings will not change.",
            ),
            lang.tr("Очистить", "Clear"),
            Action::ClearLogs,
        ),
    };
    let width = (ui.ctx().content_rect().width() - 32.0).min(560.0);
    let mut close = false;
    let mut accept = false;
    let modal = egui::Modal::new(Id::unique(("nimbo-stats", "confirm-modal")))
        .backdrop_color(Color32::from_black_alpha(153))
        .frame(
            egui::Frame::new()
                .fill(ink.surface)
                .stroke(Stroke::new(1.0, ink.border))
                .corner_radius(CornerRadius::same(20)),
        )
        .show(ui.ctx(), |ui| {
            let height = 76.0 + 20.0 + 0.0 + 20.0 + 73.0;
            let body_style = Txt::sans(13.0, 400, ink.text).lh(21.45);
            let body_h = layout(ui, body, &body_style, Some(width - 40.0), false)
                .size()
                .y;
            let (rect, _) = ui.allocate_exact_size(vec2(width, height + body_h), Sense::hover());
            // Head.
            text_clipped(
                ui,
                pos2(rect.left() + 20.0, rect.top() + 25.0),
                width - 100.0,
                title,
                &Txt::sans(18.0, 600, ink.text).lh(26.1),
            );
            let x_rect = Rect::from_min_size(
                pos2(rect.right() - 20.0 - 44.0, rect.top() + 16.0),
                Vec2::splat(44.0),
            );
            if btn(ui, ink, x_rect, "×", false, "confirm-close").clicked() {
                close = true;
            }
            let head_bottom = rect.top() + 76.0;
            ui.painter().hline(
                rect.x_range(),
                head_bottom - 0.5,
                Stroke::new(1.0, ink.border),
            );
            paragraph(
                ui,
                pos2(rect.left() + 20.0, head_bottom + 20.0),
                width - 40.0,
                body,
                &body_style,
                false,
            );
            let footer_top = head_bottom + 20.0 + body_h + 20.0;
            ui.painter().hline(
                rect.x_range(),
                footer_top + 0.5,
                Stroke::new(1.0, ink.border),
            );
            let bw = (width - 40.0 - 10.0) / 2.0;
            let cancel =
                Rect::from_min_size(pos2(rect.left() + 20.0, footer_top + 15.0), vec2(bw, 44.0));
            if btn(
                ui,
                ink,
                cancel,
                lang.tr("Отмена", "Cancel"),
                false,
                "confirm-cancel",
            )
            .clicked()
            {
                close = true;
            }
            let ok = Rect::from_min_size(pos2(cancel.right() + 10.0, cancel.top()), vec2(bw, 44.0));
            if btn(ui, ink, ok, confirm_label, true, "confirm-ok").clicked() {
                accept = true;
            }
        });
    if modal.should_close() {
        close = true;
    }
    if accept {
        actions.push(action);
        if confirm == Confirm::ClearLogs {
            ui.data_mut(|d| d.remove::<Vec<LogRow>>(Id::unique(("nimbo-stats", "logs-snapshot"))));
        }
        close = true;
    }
    if close {
        ui.data_mut(|d| d.remove::<Confirm>(confirm_id()));
    }
}

/// `NimboSelect`: 44 px, surface fill, strong border, chevron; popup list.
fn select(
    ui: &mut Ui,
    ink: &Ink,
    rect: Rect,
    key: &str,
    value: &str,
    options: &[(String, String)],
) {
    let response = click(ui, rect, ("select", key));
    let border = if response.hovered() {
        ink.dim
    } else {
        ink.strong
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        ink.surface,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let label = options
        .iter()
        .find(|(v, _)| v == value)
        .map_or(value, |(_, l)| l.as_str());
    let style = Txt::sans(13.0, 400, ink.text).lh(18.85);
    text_clipped(
        ui,
        pos2(rect.left() + 15.0, rect.top() + 11.0),
        rect.width() - 62.0,
        label,
        &style,
    );
    icon(
        ui,
        "stats-select-chevron",
        pos2(rect.right() - 24.0, rect.center().y),
        18.0,
        ink.text,
    );
    egui::Popup::menu(&response).width(rect.width()).show(|ui| {
        for (option, text) in options {
            let selected = option == value;
            if ui
                .selectable_label(selected, egui::RichText::new(text).font(sans(13.0, 400)))
                .clicked()
            {
                set_memory_string(ui, key, option.clone());
                ui.close();
            }
        }
    });
}

/// Plain-text report for support, like React's `SupportReport` (copied to the clipboard).
fn support_report(app: &AppView, entries: &[LogRow]) -> String {
    let mut out = String::new();
    out.push_str(&format!("Nimbo {}\n", app.about.version));
    out.push_str(&format!("State: {:?}\n", app.status.state));
    if let Some(server) = &app.status.server_name {
        out.push_str(&format!("Server: {server}\n"));
    }
    if let Some(error) = &app.status.error {
        out.push_str(&format!("Error: {error}\n"));
    }
    out.push_str("\nLogs:\n");
    for entry in entries.iter().rev().take(1000).rev() {
        out.push_str(&format!(
            "{} [{}] {}: {}\n",
            entry.time,
            entry.level.to_uppercase(),
            entry.source,
            entry.message
        ));
    }
    out
}
