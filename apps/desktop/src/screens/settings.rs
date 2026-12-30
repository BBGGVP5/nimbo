//! Settings: a hub with search, a simple/advanced switch and detail pages.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

use nimbo_desktop_core::state::{ConnectionMode, Language, ThemeMode, UpdateChannel};

use crate::i18n::Lang;
use crate::model::{
    Action, AppView, CorePref, PrefField, PrefsPatch, ProxyPatch, Screen, SettingsPage, StatsTab,
};
use crate::screens::scroll_page;
use crate::theme::{display, sans, Theme};
use crate::widgets;

fn network_opened_id() -> egui::Id {
    egui::Id::unique("settings-network-check-opened")
}

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    if app.settings_page != Some(SettingsPage::NetworkCheck) {
        ui.data_mut(|d| d.remove::<bool>(network_opened_id()));
    }
    // A subpage must not inherit the hub's scroll offset (or hide its back button).
    if app.settings_page.is_some()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft))
    {
        app.settings_page = None;
    }
    let scroll_id = format!("settings-{:?}", app.settings_page);
    scroll_page(ui, &scroll_id, |ui| match app.settings_page {
        Some(page) => detail(ui, app, actions, page),
        None => hub(ui, app, actions),
    });
}

#[derive(Clone, Copy)]
enum Target {
    Page(SettingsPage),
    Screen(Screen),
    Stats(StatsTab),
}

/// One `.parity-setting-link` of the React overview.
struct Entry {
    title: String,
    detail: String,
    icon: &'static str,
    target: Target,
    advanced: bool,
    keywords: &'static str,
    /// `.settings-narrow-destination`: only below 960 px or while searching.
    narrow: bool,
}

fn entry(title: &str, detail: &str, icon: &'static str, target: Target) -> Entry {
    Entry {
        title: title.to_owned(),
        detail: detail.to_owned(),
        icon,
        target,
        advanced: false,
        keywords: "",
        narrow: false,
    }
}

impl Entry {
    fn advanced(mut self) -> Self {
        self.advanced = true;
        self
    }
    fn keywords(mut self, keywords: &'static str) -> Self {
        self.keywords = keywords;
        self
    }
    fn narrow(mut self) -> Self {
        self.narrow = true;
        self
    }
}

/// `matchesSettingsEntry` of `apps/ui/src/lib/settingsDiscovery.ts`.
fn matches(query: &str, text: &str, advanced_only: bool, advanced: bool) -> bool {
    let text = text.to_lowercase();
    let tokens: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if tokens.is_empty() {
        !advanced_only || advanced
    } else {
        tokens.iter().all(|token| text.contains(token.as_str()))
    }
}

/// Single-line text galley with CSS letter spacing.
fn job(text: &str, font: FontId, color: Color32, spacing: f32) -> egui::text::LayoutJob {
    egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    )
}

/// Paints `text` with its left edge at `x`, vertically centred on `cy` (the
/// centre of the CSS line box). Returns the painted width.
fn text_at(
    ui: &Ui,
    x: f32,
    cy: f32,
    text: &str,
    font: FontId,
    color: Color32,
    spacing: f32,
) -> f32 {
    let galley = ui.painter().layout_job(job(text, font, color, spacing));
    let width = galley.size().x;
    ui.painter()
        .galley(egui::pos2(x, cy - galley.size().y / 2.0), galley, color);
    width
}

/// Like [`text_at`] but right-aligned to `right`.
fn text_right(ui: &Ui, right: f32, cy: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let galley = ui.painter().layout_job(job(text, font, color, 0.0));
    let width = galley.size().x;
    ui.painter().galley(
        egui::pos2(right - width, cy - galley.size().y / 2.0),
        galley,
        color,
    );
    width
}

/// Left-aligned text cut with an ellipsis at `max_width` (`text-overflow: ellipsis`).
fn text_clipped(
    ui: &Ui,
    x: f32,
    cy: f32,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let mut layout = job(text, font, color, 0.0);
    layout.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(layout);
    ui.painter()
        .galley(egui::pos2(x, cy - galley.size().y / 2.0), galley, color);
}

fn text_width(ui: &Ui, text: &str, font: FontId, spacing: f32) -> f32 {
    ui.painter()
        .layout_job(job(text, font, Color32::WHITE, spacing))
        .size()
        .x
}

/// Wrapped paragraph from `top`; returns its height.
fn paragraph(
    ui: &Ui,
    pos: egui::Pos2,
    width: f32,
    text: &str,
    size: f32,
    line: f32,
    color: Color32,
) -> f32 {
    let mut layout = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat {
            font_id: sans(size, 400),
            color,
            line_height: Some(line),
            ..Default::default()
        },
    );
    layout.wrap.max_width = width;
    let galley = ui.painter().layout_job(layout);
    let height = galley.size().y;
    ui.painter().galley(pos, galley, color);
    height
}

/// `--color-text` on `--universal-primary`: the page background in the dark
/// theme, white in the light one.
fn on_primary(theme: &Theme) -> Color32 {
    if theme.dark {
        theme.palette.background
    } else {
        Color32::WHITE
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ButtonKind {
    /// `.btn.primary-button`
    Primary,
    /// `.btn`
    Secondary,
}

/// React `.btn` (44 px, radius 12, padding 10/16, 12/600) at `rect`.
fn button_at(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    id: &str,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
) -> bool {
    let response = ui.interact(
        rect,
        ui.scope_id().with(id),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let (fill, stroke, color) = match kind {
        ButtonKind::Primary => (
            theme.palette.accent,
            Color32::TRANSPARENT,
            on_primary(theme),
        ),
        ButtonKind::Secondary => (
            theme.palette.surface_strong,
            theme.palette.border,
            theme.palette.text,
        ),
    };
    let alpha = if enabled { 1.0 } else { 0.55 };
    let fill = if enabled && response.hovered() {
        match kind {
            ButtonKind::Primary => fill.gamma_multiply(0.92),
            ButtonKind::Secondary => theme.palette.soft,
        }
    } else {
        fill
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill.gamma_multiply(alpha),
        Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let spacing = if kind == ButtonKind::Primary {
        -0.12
    } else {
        0.0
    };
    let width = text_width(ui, text, sans(12.0, 600), spacing);
    text_at(
        ui,
        rect.center().x - width / 2.0,
        rect.center().y,
        text,
        sans(12.0, 600),
        color.gamma_multiply(alpha),
        spacing,
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && response.clicked()
}

fn button_width(ui: &Ui, text: &str) -> f32 {
    text_width(ui, text, sans(12.0, 600), 0.0) + 34.0
}

fn hub(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let left = ui.cursor().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    let p = &theme.palette;

    // `.parity-page-heading`: h1 Manrope 28/650 (line 35), p 14 px 8 px below.
    let head = |ui: &mut Ui| {
        text_at(
            ui,
            left,
            top + 17.5,
            lang.tr("Настройки", "Settings"),
            display(28.0, 650),
            p.text,
            -0.98,
        );
        text_at(
            ui,
            left,
            top + 53.0,
            lang.tr(
                "Всё нужное — на своём месте.",
                "Everything you need, in its place.",
            ),
            sans(14.0, 400),
            p.text_secondary,
            0.0,
        );
    };

    // `.settings-discovery`: full-width search bar, 48 px.
    let window_w = ui.ctx().content_rect().width();
    let bar_top = top + 89.0;
    let search = Rect::from_min_size(egui::pos2(left, bar_top), Vec2::new(width, 48.0));
    let bar_bottom = bar_top + 48.0;

    let advanced = true;
    let query = app.settings_query.clone();
    let core = match app.settings.core {
        CorePref::Auto => lang.tr("Авто", "Auto"),
        other => other.label(),
    };
    let latency =
        if app.settings.latency_protocol == "nimbo" || app.settings.latency_protocol.is_empty() {
            "Nimbo Ping".to_owned()
        } else {
            app.settings.latency_protocol.clone()
        };
    let version = app.about.version.clone();
    let groups: Vec<(&str, Vec<Entry>)> = vec![
        (
            lang.tr("Соединение", "Connection"),
            vec![
                entry(
                    lang.tr("Соединение", "Connection"),
                    &format!("{}: {core} · TUN · Kill Switch", lang.tr("Ядро", "Core")),
                    "3ffa649a",
                    Target::Page(SettingsPage::Connection),
                )
                .keywords("Xray Mihomo AWG SOCKS proxy прокси"),
                entry(
                    lang.tr("Туннель", "Tunnel"),
                    "DNS · TLS · MTU",
                    "settings-shield",
                    Target::Page(SettingsPage::Tunnel),
                )
                .advanced(),
                entry(
                    "LAN",
                    lang.tr("Доступ к локальной сети", "Local network access"),
                    "settings-home",
                    Target::Page(SettingsPage::Lan),
                )
                .advanced(),
                entry(
                    lang.tr("Маршрутизация", "Routing"),
                    lang.tr(
                        "Правила и модули · блокировка рекламы",
                        "Rules and modules · ad blocking",
                    ),
                    "settings-route",
                    Target::Screen(Screen::Routing),
                )
                .narrow(),
                entry(
                    lang.tr("Модули", "Modules"),
                    "",
                    "settings-list",
                    Target::Screen(Screen::Modules),
                )
                .narrow()
                .advanced(),
                entry(
                    lang.tr("По приложениям", "Per-app"),
                    lang.tr("Правила для приложений", "Application rules"),
                    "settings-connections",
                    Target::Screen(Screen::Applications),
                )
                .narrow(),
            ],
        ),
        (
            lang.tr("Подписки", "Subscriptions"),
            vec![
                entry(
                    lang.tr("Подписки", "Subscriptions"),
                    lang.tr("Обновление и импорт", "Refresh and import"),
                    "1bc440cb",
                    Target::Page(SettingsPage::Subscriptions),
                )
                .keywords("user agent UA заголовки"),
                entry(
                    lang.tr("Серверы", "Servers"),
                    lang.tr("Сортировка и отображение", "Sorting and display"),
                    "settings-list",
                    Target::Page(SettingsPage::Servers),
                )
                .advanced(),
                entry(
                    lang.tr("Синхронизация", "Sync"),
                    lang.tr("Обмен между устройствами", "Device sync"),
                    "1bc440cb",
                    Target::Screen(Screen::Sync),
                )
                .narrow(),
                entry(
                    lang.tr("Резервная копия", "Backup"),
                    lang.tr("Экспорт и восстановление", "Export and restore"),
                    "8a277582",
                    Target::Page(SettingsPage::Backup),
                ),
            ],
        ),
        (
            lang.tr("Диагностика", "Diagnostics"),
            vec![
                entry(
                    lang.tr("Проверка задержки", "Latency check"),
                    &latency,
                    "5400eb67",
                    Target::Page(SettingsPage::Latency),
                )
                .keywords("пинг ping timeout таймаут URL"),
                entry(
                    lang.tr("Проверка сети", "Network check"),
                    lang.tr(
                        "Белые списки, пинг и скорость",
                        "Allowlists, ping and speed",
                    ),
                    "f2cd42f7",
                    Target::Page(SettingsPage::NetworkCheck),
                ),
                entry(
                    lang.tr("Соединения", "Connections"),
                    lang.tr("Активные соединения", "Active connections"),
                    "settings-connections",
                    Target::Stats(StatsTab::Connections),
                )
                .advanced(),
                entry(
                    lang.tr("Логи", "Logs"),
                    lang.tr("Отчёт об ошибке · журнал ядра", "Error report · core log"),
                    "643212cf",
                    Target::Stats(StatsTab::Logs),
                ),
            ],
        ),
        (
            lang.tr("Приложение", "Application"),
            vec![
                entry(
                    lang.tr("Внешний вид", "Appearance"),
                    lang.tr("Тема, цвет и язык", "Theme, colour and language"),
                    "7f4951f1",
                    Target::Page(SettingsPage::Appearance),
                ),
                entry(
                    lang.tr("Виджеты", "Widgets"),
                    lang.tr(
                        "Карта, 3D-шар, пресеты и стопки Главной",
                        "Map, 3D globe, presets and Home stacks",
                    ),
                    "4fdd22d8",
                    Target::Screen(Screen::Widgets),
                )
                .keywords("виджеты главная стопки карта глобус widgets home stack globe"),
                entry(
                    lang.tr("Общие", "General"),
                    lang.tr("Запуск и поведение", "Startup and behaviour"),
                    "8ad2e1c9",
                    Target::Page(SettingsPage::General),
                ),
                entry(
                    lang.tr("Уведомления", "Notifications"),
                    lang.tr("События и сообщения", "Events and messages"),
                    "fd1c2e26",
                    Target::Screen(Screen::Notifications),
                )
                .narrow(),
                entry(
                    lang.tr("Обновления", "Updates"),
                    &format!("v{version}"),
                    "6a151fe0",
                    Target::Page(SettingsPage::Updates),
                ),
                entry(
                    lang.tr("О программе", "About"),
                    &format!("Nimbo · {version}"),
                    "fd1c2e26",
                    Target::Screen(Screen::About),
                ),
            ],
        ),
    ];
    let narrow_window = ui.ctx().content_rect().width() < 960.0;
    let groups: Vec<(&str, Vec<Entry>)> = groups
        .into_iter()
        .map(|(title, entries)| {
            let entries = entries
                .into_iter()
                .filter(|e| {
                    matches(
                        &query,
                        &format!("{} {} {}", e.title, e.detail, e.keywords),
                        e.advanced,
                        advanced,
                    ) && (!e.narrow || narrow_window || !query.trim().is_empty())
                })
                .collect::<Vec<_>>();
            (title, entries)
        })
        .filter(|(_, entries)| !entries.is_empty())
        .collect();

    // `.parity-settings-overview`: two columns (>= 720 px), gap 24; 1 column below.
    let cols = if window_w < 720.0 { 1 } else { 2 };
    let grid_top = bar_bottom + 28.0;
    let column = if cols == 1 {
        width
    } else {
        (width - 24.0) / 2.0
    };
    let group_height = |n: usize| 29.0 + 14.0 + 76.0 * n as f32;
    let mut height = 0.0;
    for pair in groups.chunks(cols) {
        let row = pair
            .iter()
            .map(|(_, e)| group_height(e.len()))
            .fold(0.0, f32::max);
        height += row + 24.0;
    }
    if groups.is_empty() {
        height = 19.0 + 24.0;
    }
    let total = grid_top - top + height + 8.0;
    let (_, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
    head(ui);

    // Search field: transparent, 1 px border, radius 14, icon 18 px dim.
    let search_id = ui.scope_id().with("settings-search");
    let focused = ui.memory(|m| m.has_focus(search_id));
    ui.painter().rect_stroke(
        search,
        CornerRadius::same(14),
        Stroke::new(1.0, if focused { p.text_secondary } else { p.border }),
        egui::StrokeKind::Inside,
    );
    crate::icons::paint(
        ui,
        "db218b67",
        Rect::from_center_size(
            egui::pos2(search.left() + 24.0, search.center().y),
            Vec2::splat(18.0),
        ),
        p.text_secondary,
    );
    let input = Rect::from_min_max(
        egui::pos2(search.left() + 43.0, search.top() + 1.0),
        egui::pos2(search.right() - 15.0, search.bottom() - 1.0),
    );
    ui.put(
        input,
        egui::TextEdit::singleline(&mut app.settings_query)
            .id(search_id)
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .font(sans(14.0, 400))
            .text_color(p.text)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(input.width())
            .hint_text(
                RichText::new(lang.tr("Поиск: DNS, ядро, тема…", "Search: DNS, core, theme…"))
                    .font(sans(14.0, 400))
                    .color(p.text_secondary),
            ),
    );

    if groups.is_empty() {
        text_at(
            ui,
            left,
            grid_top + 9.5,
            lang.tr(
                "Ничего не найдено. Попробуйте другое название.",
                "No results. Try another name.",
            ),
            sans(13.0, 400),
            p.text,
            0.0,
        );
        return;
    }

    let mut picked = None;
    let mut row_top = grid_top;
    for (pair_index, pair) in groups.chunks(cols).enumerate() {
        let mut row_height: f32 = 0.0;
        for (col, (title, entries)) in pair.iter().enumerate() {
            let x = left + col as f32 * (column + 24.0);
            row_height = row_height.max(group_height(entries.len()));
            // h2: Manrope 13/500, dim, 2 px inset.
            text_at(
                ui,
                x + 2.0,
                row_top + 9.5,
                title,
                display(13.0, 500),
                p.text_secondary,
                -0.286,
            );
            let list = Rect::from_min_size(
                egui::pos2(x, row_top + 29.0),
                Vec2::new(column, 14.0 + 76.0 * entries.len() as f32),
            );
            ui.painter().rect(
                list,
                CornerRadius::same(16),
                p.surface,
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            for (index, item) in entries.iter().enumerate() {
                let rect = Rect::from_min_size(
                    egui::pos2(list.left() + 7.0, list.top() + 7.0 + 76.0 * index as f32),
                    Vec2::new(column - 14.0, 76.0),
                );
                let id = ui
                    .scope_id()
                    .with(("settings-entry", pair_index, col, index));
                if overview_row(ui, &theme, id, rect, item, index > 0) {
                    picked = Some(item.target);
                }
            }
        }
        row_top += row_height + 24.0;
    }

    match picked {
        Some(Target::Page(page)) => app.settings_page = Some(page),
        Some(Target::Screen(screen)) => actions.push(Action::Navigate(screen)),
        Some(Target::Stats(tab)) => {
            app.stats_tab = tab;
            actions.push(Action::Navigate(Screen::Statistics));
        }
        None => {}
    }
}

/// `.parity-setting-link`: 76 px, padding 14/12, icon tile 34 px, gap 13.
fn overview_row(
    ui: &mut Ui,
    theme: &Theme,
    id: egui::Id,
    rect: Rect,
    item: &Entry,
    separator: bool,
) -> bool {
    let p = &theme.palette;
    let response = ui.interact(rect, id, Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), p.surface_strong);
    } else if separator {
        ui.painter().rect_filled(
            Rect::from_min_max(
                egui::pos2(rect.left() + 58.0, rect.top()),
                egui::pos2(rect.right() - 12.0, rect.top() + 1.0),
            ),
            CornerRadius::ZERO,
            p.border,
        );
    }
    let icon = Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.center().y - 17.0),
        Vec2::splat(34.0),
    );
    ui.painter()
        .rect_filled(icon, CornerRadius::same(10), p.surface_strong);
    crate::icons::paint(
        ui,
        item.icon,
        Rect::from_center_size(icon.center(), Vec2::splat(19.0)),
        p.text_secondary,
    );
    let text_x = icon.right() + 13.0;
    let text_width = rect.right() - 12.0 - 7.0 - 13.0 - text_x;
    if item.detail.is_empty() {
        text_clipped(
            ui,
            text_x,
            rect.center().y,
            text_width,
            &item.title,
            sans(14.0, 550),
            p.text,
        );
    } else {
        text_clipped(
            ui,
            text_x,
            rect.top() + 28.0,
            text_width,
            &item.title,
            sans(14.0, 550),
            p.text,
        );
        text_clipped(
            ui,
            text_x,
            rect.top() + 50.5,
            text_width,
            &item.detail,
            sans(12.0, 400),
            p.text_secondary,
        );
    }
    text_right(
        ui,
        rect.right() - 12.0,
        rect.center().y,
        "›",
        sans(21.0, 400),
        p.text_secondary,
    );
    response.clicked()
}

// ---------------------------------------------------------------------------
// Detail pages: `.parity-back` + h1, then `.parity-settings-detail` (max 760 px)
// with `.settings-card` (surface, radius 18, padding 0 8) of `.settings-row`s.
// ---------------------------------------------------------------------------

enum Ctl {
    None,
    Toggle(bool),
    /// `.btn` secondary button on the right.
    Button(String),
    /// `.settings-choice-control` below the label (equal-width pills).
    Choice(Vec<String>, usize),
    /// `.upd-channel-pills` on the right.
    Pills(Vec<String>, usize),
    /// Muted value on the right.
    Value(String, Color32),
}

struct Row {
    icon: Option<&'static str>,
    title: String,
    desc: Vec<String>,
    ctl: Ctl,
}

fn row(icon: Option<&'static str>, title: &str, desc: &str, ctl: Ctl) -> Row {
    Row {
        icon,
        title: title.to_owned(),
        desc: if desc.is_empty() {
            Vec::new()
        } else {
            vec![desc.to_owned()]
        },
        ctl,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum RowEvent {
    Toggle(usize, bool),
    Button(usize),
    Choice(usize, usize),
}

fn desc_galley(ui: &Ui, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut layout = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat {
            font_id: sans(12.0, 400),
            color,
            line_height: Some(19.2),
            ..Default::default()
        },
    );
    layout.wrap.max_width = width;
    ui.painter().layout_job(layout)
}

/// Signal `.settings-toggle`: 44×24 track (`--color-card`, strong border),
/// 16 px knob; on = primary track, on-primary knob.
fn toggle_at(ui: &mut Ui, theme: &Theme, id: egui::Id, hit: Rect, on: bool) -> bool {
    let p = &theme.palette;
    let response = ui.interact(hit, id, Sense::click());
    let t = ui.ctx().animate_bool_with_time(id, on, 0.16);
    let track = Rect::from_min_size(
        egui::pos2(hit.left(), hit.center().y - 12.0),
        Vec2::new(44.0, 24.0),
    );
    let fill = widgets::lerp_color(p.surface_strong, p.accent, t);
    let stroke = widgets::lerp_color(crate::theme::border_strong(theme), p.accent, t);
    ui.painter().rect(
        track,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let knob = widgets::lerp_color(p.text_secondary, on_primary(theme), t);
    ui.painter().circle_filled(
        egui::pos2(track.left() + 12.0 + 20.0 * t, track.center().y),
        8.0,
        knob,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

fn pills_width(ui: &Ui, labels: &[String]) -> f32 {
    labels
        .iter()
        .map(|l| text_width(ui, l, sans(12.0, 600), 0.0) + 26.0)
        .sum::<f32>()
        + 5.0 * (labels.len().saturating_sub(1)) as f32
}

type Measured = (Vec<f32>, Vec<Vec<std::sync::Arc<egui::Galley>>>);

/// Row heights (separators excluded) and wrapped descriptions for `inner` px.
fn measure_rows(ui: &Ui, theme: &Theme, inner: f32, rows: &[Row]) -> Measured {
    let p = &theme.palette;
    let mut heights = Vec::new();
    let mut galleys = Vec::new();
    for r in rows {
        let control_w = match &r.ctl {
            Ctl::Toggle(_) => 44.0,
            Ctl::Button(label) => button_width(ui, label),
            Ctl::Pills(labels, _) => pills_width(ui, labels),
            Ctl::Value(value, _) => text_width(ui, value, sans(12.0, 400), 0.0),
            Ctl::None | Ctl::Choice(..) => 0.0,
        };
        let text_w = inner
            - 24.0
            - if r.icon.is_some() { 42.0 } else { 0.0 }
            - if control_w > 0.0 {
                control_w + 16.0
            } else {
                0.0
            };
        let descs: Vec<_> = r
            .desc
            .iter()
            .map(|d| desc_galley(ui, d, text_w.max(80.0), p.text_secondary))
            .collect();
        let mut text_h = 16.25;
        for g in &descs {
            text_h += 4.75 + g.size().y;
        }
        let label_h = if r.icon.is_some() {
            text_h.max(28.0)
        } else {
            text_h
        };
        let control_h: f32 = match &r.ctl {
            Ctl::Toggle(_) | Ctl::Button(_) => 44.0,
            Ctl::Pills(..) => 34.0,
            _ => 0.0,
        };
        let mut h = 28.0 + label_h.max(control_h);
        if let Ctl::Choice(..) = r.ctl {
            h += 16.0 + 46.0;
        }
        heights.push(h);
        galleys.push(descs);
    }
    (heights, galleys)
}

fn rows_height(measured: &Measured) -> f32 {
    measured.0.iter().sum::<f32>() + measured.0.len().saturating_sub(1) as f32
}

/// One `.settings-card` with rows; returns what was clicked.
fn rows_card(ui: &mut Ui, theme: &Theme, salt: &str, rows: &[Row]) -> Option<RowEvent> {
    let p = &theme.palette;
    let width = ui.available_width().min(760.0);
    let measured = measure_rows(ui, theme, width - 18.0, rows);
    let (card, _) = ui.allocate_exact_size(
        Vec2::new(width, 2.0 + rows_height(&measured)),
        Sense::hover(),
    );
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    paint_rows(
        ui,
        theme,
        salt,
        egui::pos2(card.left() + 9.0, card.top() + 1.0),
        width - 18.0,
        rows,
        &measured,
    )
}

/// Paints measured rows from `origin` (inside a card, after its 8 px inset).
fn paint_rows(
    ui: &mut Ui,
    theme: &Theme,
    salt: &str,
    origin: egui::Pos2,
    inner: f32,
    rows: &[Row],
    measured: &Measured,
) -> Option<RowEvent> {
    let p = &theme.palette;
    let (heights, galleys) = measured;
    let mut event = None;
    let mut y = origin.y;
    for (index, r) in rows.iter().enumerate() {
        let rect = Rect::from_min_size(egui::pos2(origin.x, y), Vec2::new(inner, heights[index]));
        y += heights[index];
        if index + 1 < rows.len() {
            ui.painter().rect_filled(
                Rect::from_min_size(egui::pos2(rect.left(), y), Vec2::new(inner, 1.0)),
                CornerRadius::ZERO,
                p.border,
            );
            y += 1.0;
        }
        let choice = matches!(r.ctl, Ctl::Choice(..));
        let head_h = if choice {
            heights[index] - 28.0 - 62.0
        } else {
            heights[index] - 28.0
        };
        let cy = rect.top() + 14.0 + head_h / 2.0;
        let mut x = rect.left() + 12.0;
        if let Some(icon) = r.icon {
            let tile = Rect::from_min_size(egui::pos2(x, cy - 14.0), Vec2::splat(28.0));
            ui.painter().rect(
                tile,
                CornerRadius::same(9),
                p.accent.gamma_multiply(0.1),
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            crate::icons::paint(
                ui,
                icon,
                Rect::from_center_size(tile.center(), Vec2::splat(16.0)),
                p.accent_ice,
            );
            x += 42.0;
        }
        let mut text_h = 16.25;
        for g in &galleys[index] {
            text_h += 4.75 + g.size().y;
        }
        let mut ty = cy - text_h / 2.0;
        text_at(ui, x, ty + 8.1, &r.title, sans(13.0, 600), p.text, 0.0);
        ty += 16.25;
        for g in &galleys[index] {
            ty += 4.75;
            let h = g.size().y;
            ui.painter()
                .galley(egui::pos2(x, ty), g.clone(), p.text_secondary);
            ty += h;
        }
        let right = rect.right() - 12.0;
        let id = ui.scope_id().with((salt, index));
        match &r.ctl {
            Ctl::Toggle(on) => {
                let hit =
                    Rect::from_min_size(egui::pos2(right - 44.0, cy - 22.0), Vec2::splat(44.0));
                if toggle_at(ui, theme, id, hit, *on) {
                    event = Some(RowEvent::Toggle(index, !*on));
                }
            }
            Ctl::Button(label) => {
                let w = button_width(ui, label);
                let b = Rect::from_min_size(egui::pos2(right - w, cy - 22.0), Vec2::new(w, 44.0));
                if button_at(
                    ui,
                    theme,
                    b,
                    &format!("{salt}-{index}"),
                    label,
                    ButtonKind::Secondary,
                    true,
                ) {
                    event = Some(RowEvent::Button(index));
                }
            }
            Ctl::Value(value, color) => {
                text_right(ui, right, cy, value, sans(12.0, 400), *color);
            }
            Ctl::Pills(labels, selected) => {
                let mut px = right - pills_width(ui, labels);
                for (i, label) in labels.iter().enumerate() {
                    let w = text_width(ui, label, sans(12.0, 600), 0.0) + 26.0;
                    let pill = Rect::from_min_size(egui::pos2(px, cy - 17.0), Vec2::new(w, 34.0));
                    px += w + 5.0;
                    let active = i == *selected;
                    let resp = ui.interact(pill, id.with(i), Sense::click());
                    ui.painter().rect(
                        pill,
                        CornerRadius::same(11),
                        if active {
                            p.accent.gamma_multiply(0.12)
                        } else {
                            p.text.gamma_multiply(0.04)
                        },
                        Stroke::new(
                            1.0,
                            if active {
                                crate::theme::border_strong(theme)
                            } else {
                                p.border
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let (font, color) = if active {
                        (sans(12.0, 600), p.text)
                    } else {
                        (sans(12.0, 500), p.text_secondary)
                    };
                    let tw = text_width(ui, label, font.clone(), 0.0);
                    text_at(
                        ui,
                        pill.center().x - tw / 2.0,
                        pill.center().y,
                        label,
                        font,
                        color,
                        0.0,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !active {
                        event = Some(RowEvent::Choice(index, i));
                    }
                }
            }
            Ctl::Choice(labels, selected) => {
                let control = Rect::from_min_size(
                    egui::pos2(rect.left() + 12.0, rect.top() + 14.0 + head_h + 16.0),
                    Vec2::new(inner - 24.0, 46.0),
                );
                ui.painter().rect(
                    control,
                    CornerRadius::same(23),
                    if theme.dark {
                        Color32::from_black_alpha(61)
                    } else {
                        p.surface_strong
                    },
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                let n = labels.len().max(1) as f32;
                let w = (control.width() - 10.0 - 2.0 * (n - 1.0)) / n;
                for (i, label) in labels.iter().enumerate() {
                    let b = Rect::from_min_size(
                        egui::pos2(
                            control.left() + 5.0 + i as f32 * (w + 2.0),
                            control.top() + 5.0,
                        ),
                        Vec2::new(w, 36.0),
                    );
                    let active = i == *selected;
                    let resp = ui.interact(b, id.with(i), Sense::click());
                    if active {
                        ui.painter().rect(
                            b,
                            CornerRadius::same(18),
                            p.text.gamma_multiply(0.1),
                            Stroke::new(1.0, p.border),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let (font, color) = if active {
                        (sans(13.0, 700), p.text)
                    } else {
                        (sans(13.0, 550), p.text_secondary)
                    };
                    let tw = text_width(ui, label, font.clone(), -0.13);
                    text_at(
                        ui,
                        b.center().x - tw / 2.0,
                        b.center().y,
                        label,
                        font,
                        color,
                        -0.13,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !active {
                        event = Some(RowEvent::Choice(index, i));
                    }
                }
            }
            Ctl::None => {}
        }
    }
    event
}

/// `.parity-back` (36 px, radius 10) + h1, 18/16 px gaps like React.
fn detail_header(ui: &mut Ui, theme: &Theme, lang: Lang, title: &str) -> bool {
    let p = &theme.palette;
    let left = ui.cursor().left();
    let top = ui.cursor().top();
    let width = ui.available_width();
    ui.allocate_exact_size(Vec2::new(width, 105.0), Sense::hover());
    let label = lang.tr("Назад", "Back");
    let w = 11.0 + 17.0 + 7.0 + text_width(ui, label, sans(12.0, 500), 0.0) + 12.0;
    let back = Rect::from_min_size(egui::pos2(left, top), Vec2::new(w, 36.0));
    let response = ui
        .interact(back, ui.scope_id().with("settings-back"), Sense::click())
        .on_hover_text(lang.tr("Назад к настройкам", "Back to settings"));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hovered = response.hovered();
    ui.painter().rect(
        back,
        CornerRadius::same(10),
        if hovered { p.surface_strong } else { p.surface },
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let color = if hovered { p.text } else { p.text_secondary };
    crate::icons::paint(
        ui,
        "settings-back",
        Rect::from_min_size(
            egui::pos2(left + 12.0, back.center().y - 8.5),
            Vec2::splat(17.0),
        ),
        color,
    );
    text_at(
        ui,
        left + 36.0,
        back.center().y,
        label,
        sans(12.0, 500),
        color,
        0.0,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    text_at(
        ui,
        left,
        top + 54.0 + 17.5,
        title,
        display(28.0, 650),
        p.text,
        -0.98,
    );
    response.clicked()
}

fn detail(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, page: SettingsPage) {
    let theme = app.theme.clone();
    let lang = app.lang;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let title = match page {
        SettingsPage::Connection => lang.tr("Соединение", "Connection"),
        SettingsPage::Tunnel => lang.tr("Туннель", "Tunnel"),
        SettingsPage::Lan => "LAN",
        SettingsPage::Subscriptions => lang.tr("Подписки", "Subscriptions"),
        SettingsPage::Servers => lang.tr("Серверы", "Servers"),
        SettingsPage::Latency => lang.tr("Проверка задержки", "Latency check"),
        SettingsPage::Backup => lang.tr("Резервная копия", "Backup"),
        SettingsPage::NetworkCheck => lang.tr("Проверка сети", "Network check"),
        SettingsPage::Appearance => lang.tr("Внешний вид", "Appearance"),
        SettingsPage::General => lang.tr("Общие", "General"),
        SettingsPage::Updates => lang.tr("Обновления", "Updates"),
    };
    let back = detail_header(ui, &theme, lang, title);
    match page {
        SettingsPage::General => general_page(ui, app, actions),
        SettingsPage::Appearance => appearance_page(ui, app, actions),
        SettingsPage::Connection => connection_page(ui, app, actions),
        SettingsPage::Tunnel => tunnel_page(ui, app, actions),
        SettingsPage::Lan => lan_page(ui, app, actions),
        SettingsPage::Subscriptions => subscriptions_page(ui, app, actions),
        SettingsPage::Servers => servers_page(ui, app, actions),
        SettingsPage::Latency => latency_page(ui, app, actions),
        SettingsPage::Backup => backup_page(ui, app, actions),
        SettingsPage::Updates => updates_page(ui, app, actions),
        SettingsPage::NetworkCheck => network_check_page(ui, app, actions),
    }
    ui.add_space(32.0);
    if back {
        app.settings_page = None;
    }
}

fn general_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    let s = &app.settings;
    let p = &s.prefs;
    let rows = [
        row(
            Some("settings-power"),
            lang.tr("Запуск с системой", "Launch at login"),
            lang.tr(
                "Добавляет Nimbo в автозапуск Windows для текущего пользователя",
                "Adds Nimbo to Windows startup for the current user",
            ),
            Ctl::Toggle(s.launch_at_login),
        ),
        row(
            Some("settings-zap"),
            lang.tr(
                "Автоподключение при запуске приложения",
                "Auto-connect on launch",
            ),
            lang.tr(
                "Подключает выбранный сервер после загрузки профилей",
                "Connects the selected server once profiles load",
            ),
            Ctl::Toggle(s.auto_connect),
        ),
        row(
            Some("settings-zap"),
            lang.tr("Подключаться к самому быстрому", "Auto-connect to fastest"),
            lang.tr(
                "Выбирает узел с наименьшим пингом вместо последнего использованного",
                "Picks the lowest-ping node instead of the last used one",
            ),
            Ctl::Toggle(p.auto_connect_fastest),
        ),
        row(
            Some("settings-minimize"),
            lang.tr("Запуск свёрнутым", "Start minimized"),
            "",
            Ctl::Toggle(s.start_minimized),
        ),
        row(
            Some("settings-tray"),
            lang.tr("Сворачивать в трей", "Minimize to tray"),
            lang.tr(
                "Крестик прячет окно, приложение продолжает работать из трея",
                "Closing hides the window; the app keeps running in the tray",
            ),
            Ctl::Toggle(s.minimize_to_tray),
        ),
        row(
            Some("5400eb67"),
            lang.tr("Пинг серверов при запуске", "Ping servers on launch"),
            "",
            Ctl::Toggle(s.ping_on_launch),
        ),
        row(
            Some("settings-activity"),
            lang.tr("График скорости на главной", "Show speed chart on Home"),
            lang.tr(
                "Отображает живой график загрузки и отдачи при подключении",
                "Shows a live download/upload chart while connected",
            ),
            Ctl::Toggle(p.show_speed_chart),
        ),
        row(
            Some("settings-cpu"),
            lang.tr("Использование памяти", "Show memory usage"),
            lang.tr(
                "Показывает потребление памяти приложением и ядром",
                "Displays app and core memory usage",
            ),
            Ctl::Toggle(p.show_memory_usage),
        ),
    ];
    if let Some(RowEvent::Toggle(i, on)) = rows_card(ui, &app.theme, "general", &rows) {
        actions.push(Action::PatchPreferences(match i {
            0 => PrefsPatch::LaunchAtLogin(on),
            1 => PrefsPatch::AutoConnect(on),
            2 => PrefsPatch::Pref(PrefField::AutoConnectFastest(on)),
            3 => PrefsPatch::StartMinimized(on),
            4 => PrefsPatch::MinimizeToTray(on),
            5 => PrefsPatch::PingOnLaunch(on),
            6 => PrefsPatch::Pref(PrefField::ShowSpeedChart(on)),
            _ => PrefsPatch::Pref(PrefField::ShowMemoryUsage(on)),
        }));
    }
    if cfg!(windows) {
        ui.add_space(12.0);
        let economy = row(
            Some("settings-cpu"),
            lang.tr("Экономичный режим в трее", "Tray economy mode"),
            lang.tr(
                "Через 30 секунд освобождает кэши интерфейса. Туннель продолжает работать.",
                "Releases interface caches after 30 seconds. The tunnel keeps running.",
            ),
            Ctl::Toggle(p.tray_economy_mode),
        );
        if let Some(RowEvent::Toggle(_, enabled)) =
            rows_card(ui, &app.theme, "tray-economy", &[economy])
        {
            actions.push(Action::PatchPreferences(PrefsPatch::TrayEconomyMode(
                enabled,
            )));
        }
    }
}

/// React preset accents (`AppearanceSection`).
const PRESETS: [(&str, &str, &str); 4] = [
    (
        crate::theme::DEFAULT_ACCENT_HEX,
        "Чёрно-белая",
        "Monochrome",
    ),
    ("#7298ee", "Кобальт", "Cobalt"),
    ("#55b8b0", "Лагуна", "Lagoon"),
    ("#c77e67", "Терракота", "Terracotta"),
];

/// `.parity-selection-mark`: 18 px circle, filled with a check when selected.
fn selection_mark(ui: &Ui, theme: &Theme, center: egui::Pos2, selected: bool, plus: bool) {
    let p = &theme.palette;
    if selected {
        ui.painter().circle_filled(center, 9.0, p.accent);
        crate::icons::paint(
            ui,
            "settings-check",
            Rect::from_center_size(center, Vec2::splat(12.0)),
            on_primary(theme),
        );
    } else {
        ui.painter().circle_stroke(
            center,
            8.5,
            Stroke::new(1.0, crate::theme::border_strong(theme)),
        );
        if plus {
            let w = text_width(ui, "+", sans(11.0, 400), 0.0);
            text_at(
                ui,
                center.x - w / 2.0,
                center.y,
                "+",
                sans(11.0, 400),
                p.text_secondary,
                0.0,
            );
        }
    }
}

/// `.parity-theme-mini`: a tiny window with rail, cards and a chart line.
fn theme_mini(ui: &Ui, rect: Rect, bg: Color32, panel: Color32, line: Color32, ink: Color32) {
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0, line),
        egui::StrokeKind::Inside,
    );
    let rail = Rect::from_min_max(
        rect.min + Vec2::splat(1.0),
        egui::pos2(rect.left() + rect.width() * 0.26, rect.bottom() - 1.0),
    );
    painter.rect_filled(rail, CornerRadius::ZERO, panel);
    painter.rect_filled(
        Rect::from_min_size(
            egui::pos2(rail.right(), rail.top()),
            Vec2::new(1.0, rail.height()),
        ),
        CornerRadius::ZERO,
        line,
    );
    painter.circle_filled(
        egui::pos2(rail.center().x, rail.top() + rail.height() * 0.25),
        rail.width() * 0.16,
        ink.gamma_multiply(0.75),
    );
    for i in 0..3 {
        let y = rail.top() + rail.height() * (0.5 + 0.12 * i as f32);
        painter.rect_filled(
            Rect::from_min_size(
                egui::pos2(rail.left() + rail.width() * 0.3, y),
                Vec2::new(rail.width() * 0.4, 2.5),
            ),
            CornerRadius::same(1),
            ink.gamma_multiply(0.35),
        );
    }
    let main = Rect::from_min_max(
        egui::pos2(rail.right() + 8.0, rect.top() + 8.0),
        rect.max - Vec2::splat(8.0),
    );
    painter.rect_filled(
        Rect::from_min_size(main.min, Vec2::new(main.width() * 0.45, 3.0)),
        CornerRadius::same(1),
        ink.gamma_multiply(0.45),
    );
    let card = |r: Rect| {
        painter.rect(
            r,
            CornerRadius::same(4),
            panel,
            Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        )
    };
    let h = main.height();
    card(Rect::from_min_size(
        main.min + Vec2::new(0.0, h * 0.2),
        Vec2::new(main.width() * 0.52, h * 0.42),
    ));
    card(Rect::from_min_size(
        main.min + Vec2::new(main.width() * 0.58, h * 0.2),
        Vec2::new(main.width() * 0.42, h * 0.18),
    ));
    card(Rect::from_min_size(
        main.min + Vec2::new(main.width() * 0.58, h * 0.44),
        Vec2::new(main.width() * 0.42, h * 0.18),
    ));
    card(Rect::from_min_size(
        main.min + Vec2::new(0.0, h * 0.7),
        Vec2::new(main.width(), h * 0.3),
    ));
}

fn appearance_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    crate::appearance::settings(ui, &app.theme, app.lang);
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let prefs = &app.settings.prefs;
    let width = ui.available_width().min(760.0);
    let left = ui.cursor().left();
    let inner_left = left + 9.0;
    let inner = width - 18.0;
    let theme_cols = if width < 520.0 { 2usize } else { 4usize };
    let col = (inner - 12.0 * (theme_cols - 1) as f32) / theme_cols as f32;
    let mini_h = (col - 18.0) / 1.7;
    let card_h = 9.0 + mini_h + 11.0 + 20.0 + 9.0;
    let theme_rows = 4 / theme_cols;
    let block1 =
        20.0 + 20.0 + 14.0 + card_h * theme_rows as f32 + 12.0 * (theme_rows - 1) as f32 + 20.0;
    let hint = app.new_year_hint && !app.settings.seasonal;
    let block2 =
        20.0 + 20.0 + 9.0 + 17.0 + 12.0 + if hint { 64.0 + 14.0 } else { 0.0 } + card_h + 20.0;
    let mut palette_rows = 1;
    {
        let mut x = 0.0;
        for (_, ru, en) in PRESETS {
            let w = text_width(ui, lang.tr(ru, en), sans(13.0, 400), 0.0)
                + 24.0
                + 18.0
                + 9.0
                + 18.0
                + 9.0
                + 2.0;
            if x + w > inner && x > 0.0 {
                palette_rows += 1;
                x = 0.0;
            }
            x += w + 10.0;
        }
    }
    let block3 = 20.0
        + 20.0
        + 14.0
        + 43.0 * palette_rows as f32
        + 10.0 * (palette_rows - 1) as f32
        + 9.0
        + 55.0
        + 20.0;
    let home_selected = if app.settings.home_view_map { 1 } else { 0 };
    let font_options = [
        (
            nimbo_desktop_core::state::DisplayFont::Unbounded,
            "Unbounded",
        ),
        (nimbo_desktop_core::state::DisplayFont::Manrope, "Manrope"),
        (nimbo_desktop_core::state::DisplayFont::Golos, "Golos Text"),
    ];
    let font_selected = font_options
        .iter()
        .position(|(f, _)| *f == prefs.display_font)
        .unwrap_or(0);
    let options = [
        (Language::System, lang.tr("Как в системе", "System")),
        (Language::Ru, "Русский"),
        (Language::En, "English"),
    ];
    let selected = options
        .iter()
        .position(|(l, _)| *l == app.settings.language)
        .unwrap_or(0);
    let rows = [
        row(
            None,
            lang.tr("Вид главного экрана", "Home screen view"),
            lang.tr(
                "Глобус или карта серверов в карточке подключения",
                "Globe or server map in the connection panel",
            ),
            Ctl::Choice(
                vec![
                    lang.tr("Глобус", "Globe").to_owned(),
                    lang.tr("Карта", "Map").to_owned(),
                ],
                home_selected,
            ),
        ),
        row(
            None,
            lang.tr("Шрифт заголовков", "Display font"),
            lang.tr(
                "Геометрический Unbounded по умолчанию или классический Manrope",
                "Geometric Unbounded by default or classic Manrope",
            ),
            Ctl::Choice(
                font_options.iter().map(|(_, l)| (*l).to_owned()).collect(),
                font_selected,
            ),
        ),
        row(
            None,
            lang.tr("Язык", "Language"),
            "",
            Ctl::Choice(
                options.iter().map(|(_, l)| (*l).to_owned()).collect(),
                selected,
            ),
        ),
        row(
            None,
            lang.tr("Анимация значков меню", "Navigation icon motion"),
            lang.tr(
                "Плавный отклик иконок при наведении и переключении",
                "Subtle motion on sidebar icon hover and switch",
            ),
            Ctl::Toggle(prefs.nav_icon_motion),
        ),
        row(
            None,
            lang.tr("Показывать логотип подписки", "Show subscription logo"),
            "",
            Ctl::Toggle(prefs.show_subscription_logo),
        ),
        row(
            None,
            lang.tr("Тема от провайдера", "Provider theme"),
            lang.tr(
                "Подстраивает цвета под активную подписку, если она передала оформление",
                "Applies theme colours sent by the active subscription",
            ),
            Ctl::Toggle(prefs.provider_theme),
        ),
    ];
    let measured = measure_rows(ui, theme, inner, &rows);
    let total = 2.0 + block1 + 1.0 + block2 + 1.0 + block3 + 1.0 + rows_height(&measured);
    let (card, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let h3 = |ui: &Ui, y: f32, text: &str| {
        text_at(
            ui,
            inner_left,
            y + 10.0,
            text,
            sans(14.0, 550),
            p.text,
            -0.308,
        )
    };
    let divider = |ui: &Ui, y: f32| {
        ui.painter().rect_filled(
            Rect::from_min_size(egui::pos2(inner_left, y), Vec2::new(inner, 1.0)),
            CornerRadius::ZERO,
            p.border,
        )
    };
    // Theme cards (`.parity-theme-card`).
    let theme_card = |ui: &mut Ui,
                      rect: Rect,
                      salt: (&str, usize),
                      title: &str,
                      selected: bool,
                      paint: &dyn Fn(&Ui, Rect)|
     -> bool {
        let resp = ui.interact(rect, ui.scope_id().with(salt), Sense::click());
        let fill = if selected || resp.hovered() {
            p.surface_strong
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if selected {
            crate::theme::border_strong(theme)
        } else {
            p.border
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(14),
            fill,
            Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        let mini = Rect::from_min_size(
            rect.min + Vec2::splat(9.0),
            Vec2::new(rect.width() - 18.0, mini_h),
        );
        paint(ui, mini);
        let cy = mini.bottom() + 11.0 + 10.0;
        text_at(
            ui,
            rect.left() + 12.0,
            cy,
            title,
            sans(12.0, 500),
            if selected { p.text } else { p.text_secondary },
            0.0,
        );
        selection_mark(
            ui,
            theme,
            egui::pos2(rect.right() - 21.0, cy),
            selected,
            false,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    };
    let mut y = card.top() + 1.0;
    h3(ui, y + 20.0, lang.tr("Тема", "Theme"));
    let modes = [
        (ThemeMode::System, lang.tr("Как в системе", "System")),
        (ThemeMode::Light, lang.tr("Светлая", "Light")),
        (ThemeMode::Dark, lang.tr("Тёмная", "Dark")),
        (ThemeMode::Black, lang.tr("Чёрная", "Black")),
    ];
    let row_top = y + 54.0;
    for (i, (mode, label)) in modes.iter().enumerate() {
        let grid_col = i % theme_cols;
        let grid_row = i / theme_cols;
        let rect = Rect::from_min_size(
            egui::pos2(
                inner_left + grid_col as f32 * (col + 12.0),
                row_top + grid_row as f32 * (card_h + 12.0),
            ),
            Vec2::new(col, card_h),
        );
        let mode = *mode;
        let paint = move |ui: &Ui, r: Rect| {
            let (bg, panel, line, ink) = match mode {
                ThemeMode::Light => (0xf5f4f1, 0xffffff, 0xdddcd8, 0x555555),
                ThemeMode::Black => (0x000000, 0x101010, 0x242424, 0xcccccc),
                ThemeMode::System if !theme.dark => (0xf5f4f1, 0xffffff, 0xdddcd8, 0x555555),
                _ => (0x121212, 0x202020, 0x393939, 0xd8d8d8),
            };
            let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
            theme_mini(ui, r, c(bg), c(panel), c(line), c(ink));
        };
        if theme_card(
            ui,
            rect,
            ("theme-mode", i),
            label,
            app.settings.theme_mode == mode,
            &paint,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::ThemeMode(mode)));
        }
    }
    y += block1;
    divider(ui, y);
    y += 1.0;
    h3(
        ui,
        y + 20.0,
        lang.tr("Сезонное оформление", "Seasonal theme"),
    );
    text_at(
        ui,
        inner_left,
        y + 20.0 + 20.0 + 9.0 + 8.5,
        lang.tr(
            "Праздничная палитра поверх светлой или тёмной темы",
            "A festive palette over the light or dark theme",
        ),
        sans(12.0, 400),
        p.text_secondary,
        0.0,
    );
    let mut row_top = y + 20.0 + 20.0 + 9.0 + 17.0 + 12.0;
    if hint {
        // `.parity-season-hint`: accent-tinted card with two small buttons.
        let r = Rect::from_min_size(egui::pos2(inner_left, row_top), Vec2::new(inner, 64.0));
        ui.painter().rect(
            r,
            CornerRadius::same(12),
            widgets::lerp_color(p.surface_strong, p.accent, 0.08),
            Stroke::new(1.0, p.accent.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
        text_at(
            ui,
            r.left() + 15.0,
            r.top() + 13.0 + 8.7,
            lang.tr("Новогоднее оформление", "New Year theme"),
            sans(13.0, 600),
            p.text,
            0.0,
        );
        text_at(
            ui,
            r.left() + 15.0,
            r.top() + 13.0 + 19.0 + 8.7,
            lang.tr(
                "Полуночный синий, лёд и золото — доступно до 15 января.",
                "Midnight blue, ice and gold — until 15 January.",
            ),
            sans(12.0, 400),
            p.text_secondary,
            0.0,
        );
        let labels = [
            lang.tr("Включить", "Enable"),
            lang.tr("Не сейчас", "Not now"),
        ];
        let mut bx = r.right() - 15.0;
        for (i, label) in labels.iter().enumerate().rev() {
            let w = text_width(ui, label, sans(12.0, 400), 0.0) + 30.0;
            bx -= w;
            let b = Rect::from_min_size(egui::pos2(bx, r.center().y - 17.0), Vec2::new(w, 34.0));
            bx -= 8.0;
            // React computes both as `--color-card` buttons in the Signal style.
            let primary = false;
            let resp = ui.interact(b, ui.scope_id().with(("season-hint", i)), Sense::click());
            ui.painter().rect(
                b,
                CornerRadius::same(9),
                if primary { p.accent } else { p.surface_strong },
                Stroke::new(
                    1.0,
                    if primary {
                        Color32::TRANSPARENT
                    } else {
                        crate::theme::border_strong(theme)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let tw = text_width(ui, label, sans(12.0, 400), 0.0);
            text_at(
                ui,
                b.center().x - tw / 2.0,
                b.center().y,
                label,
                sans(12.0, 400),
                if primary { on_primary(theme) } else { p.text },
                0.0,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                if i == 0 {
                    actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(true)));
                }
                actions.push(Action::DismissHint);
            }
        }
        row_top += 64.0 + 14.0;
    }
    let seasons = [
        (false, lang.tr("Стандартное", "Default")),
        (true, lang.tr("Новый год", "New Year")),
    ];
    for (i, (value, label)) in seasons.iter().enumerate() {
        let rect = Rect::from_min_size(
            egui::pos2(inner_left + i as f32 * (col + 12.0), row_top),
            Vec2::new(col, card_h),
        );
        let value = *value;
        let dark = theme.dark;
        let paint = move |ui: &Ui, r: Rect| {
            if value {
                let (grad, gold, ice) = crate::theme::new_year_preview(dark);
                let inner_r = r.shrink(1.0);
                widgets::paint_gradient_3(ui, inner_r, grad);
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                let garland_strip = Rect::from_min_size(
                    egui::pos2(inner_r.left(), inner_r.top() + 2.0),
                    Vec2::new(inner_r.width(), 16.0),
                );
                widgets::paint_garland(ui, garland_strip, gold, ice, 0.0);
                for flake in 0..8 {
                    let fx = inner_r.left() + inner_r.width() * (0.11 + 0.11 * flake as f32);
                    let fy = inner_r.top() + 22.0 + ((flake * 19) % 26) as f32;
                    ui.painter()
                        .circle_filled(egui::pos2(fx, fy), 1.1, ice.gamma_multiply(0.55));
                }
            } else {
                widgets::paint_gradient(ui, r, p.surface_strong, p.background);
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                let box_r = r.shrink(11.0);
                widgets::paint_gradient(ui, box_r, p.surface_strong, p.background);
                let outline = [
                    box_r.left_top(),
                    box_r.right_top(),
                    box_r.right_bottom(),
                    box_r.left_bottom(),
                    box_r.left_top(),
                ];
                ui.painter().extend(egui::Shape::dashed_line(
                    &outline,
                    Stroke::new(1.0, p.border),
                    4.0,
                    3.0,
                ));
            }
        };
        if theme_card(
            ui,
            rect,
            ("season", i),
            label,
            app.settings.seasonal == value,
            &paint,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(value)));
        }
    }
    y += block2;
    divider(ui, y);
    y += 1.0;
    h3(ui, y + 20.0, lang.tr("Акцентный цвет", "Accent colour"));
    // `.parity-palette` buttons: 43 px, radius 12, swatch 18, mark 18.
    let mut x = inner_left;
    let mut py = y + 54.0;
    let current = app.settings.accent_color.to_lowercase();
    let preset_selected = PRESETS.iter().any(|(hex, _, _)| *hex == current);
    for (i, (hex, ru, en)) in PRESETS.iter().enumerate() {
        let label = lang.tr(ru, en);
        let w = text_width(ui, label, sans(13.0, 400), 0.0) + 24.0 + 18.0 + 9.0 + 18.0 + 9.0 + 2.0;
        if x + w > inner_left + inner && x > inner_left {
            x = inner_left;
            py += 53.0;
        }
        let rect = Rect::from_min_size(egui::pos2(x, py), Vec2::new(w, 43.0));
        x += w + 10.0;
        let selected = *hex == current;
        let resp = ui.interact(rect, ui.scope_id().with(("accent", i)), Sense::click());
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            if selected || resp.hovered() {
                p.surface_strong
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(
                1.0,
                if selected {
                    crate::theme::border_strong(theme)
                } else {
                    p.border
                },
            ),
            egui::StrokeKind::Inside,
        );
        let sw = egui::pos2(rect.left() + 13.0 + 9.0, rect.center().y);
        if i == 0 {
            ui.painter()
                .circle_filled(sw, 9.0, Color32::from_rgb(0xee, 0xee, 0xee));
            let pts: Vec<egui::Pos2> = (0..=24)
                .map(|k| {
                    let a = std::f32::consts::PI * (0.75 + k as f32 / 24.0);
                    egui::pos2(sw.x + 9.0 * a.cos(), sw.y + 9.0 * a.sin())
                })
                .collect();
            ui.painter().add(egui::Shape::convex_polygon(
                pts,
                Color32::from_rgb(0x33, 0x33, 0x33),
                Stroke::NONE,
            ));
        } else {
            ui.painter()
                .circle_filled(sw, 9.0, crate::theme::parse_hex(hex).unwrap_or(p.accent));
        }
        text_at(
            ui,
            sw.x + 9.0 + 9.0,
            rect.center().y,
            label,
            sans(13.0, 400),
            p.text,
            0.0,
        );
        selection_mark(
            ui,
            theme,
            egui::pos2(rect.right() - 13.0 - 9.0, rect.center().y),
            selected,
            false,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !selected {
            actions.push(Action::PatchPreferences(PrefsPatch::Accent(
                (*hex).to_owned(),
            )));
        }
    }
    // `.parity-custom-color`: opens an inline popup colour picker.
    let custom = Rect::from_min_size(
        egui::pos2(inner_left, py + 43.0 + 9.0),
        Vec2::new(148.0, 55.0),
    );
    let custom_resp = ui.interact(custom, ui.scope_id().with("accent-custom"), Sense::click());
    if custom_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().rect(
        custom,
        CornerRadius::same(12),
        if preset_selected && !custom_resp.hovered() {
            Color32::TRANSPARENT
        } else {
            p.surface_strong
        },
        Stroke::new(
            1.0,
            if preset_selected {
                p.border
            } else {
                crate::theme::border_strong(theme)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let sw = egui::pos2(custom.left() + 13.0 + 11.0, custom.center().y);
    ui.painter().circle_filled(
        sw,
        11.0,
        crate::theme::parse_hex(&app.settings.accent_color).unwrap_or(p.accent),
    );
    text_at(
        ui,
        sw.x + 21.0,
        custom.center().y - 8.0,
        lang.tr("Свой", "Custom"),
        sans(13.0, 400),
        p.text,
        0.0,
    );
    let sub = if preset_selected {
        lang.tr("Выбрать цвет", "Choose colour").to_owned()
    } else {
        app.settings.accent_color.to_uppercase()
    };
    text_at(
        ui,
        sw.x + 21.0,
        custom.center().y + 9.5,
        &sub,
        sans(10.0, 400),
        p.text_secondary,
        0.0,
    );
    selection_mark(
        ui,
        theme,
        egui::pos2(custom.right() - 13.0 - 9.0, custom.center().y),
        !preset_selected,
        true,
    );
    let picker_id = ui.scope_id().with("accent-picker-open");
    let color_id = ui.scope_id().with("accent-picker-color");
    if custom_resp.clicked() {
        let open = ui.data(|d| d.get_temp::<bool>(picker_id).unwrap_or(false));
        ui.data_mut(|d| {
            d.insert_temp(picker_id, !open);
            let parsed = crate::theme::parse_hex(&app.settings.accent_color).unwrap_or(p.accent);
            d.insert_temp(color_id, parsed);
        });
    }
    if ui.data(|d| d.get_temp::<bool>(picker_id).unwrap_or(false)) {
        let mut draft_color = ui
            .data(|d| d.get_temp::<Color32>(color_id))
            .unwrap_or(p.accent);
        egui::Area::new(ui.scope_id().with("accent-picker-area"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(custom.left(), custom.bottom() + 6.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, crate::theme::border_strong(theme)))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_max_width(240.0);
                        egui::widgets::color_picker::color_picker_color32(
                            ui,
                            &mut draft_color,
                            egui::widgets::color_picker::Alpha::Opaque,
                        );
                        ui.data_mut(|d| d.insert_temp(color_id, draft_color));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if widgets::primary_button(
                                ui,
                                theme,
                                lang.tr("Применить", "Apply"),
                                true,
                            )
                            .clicked()
                            {
                                let hex = format!(
                                    "#{:02x}{:02x}{:02x}",
                                    draft_color.r(),
                                    draft_color.g(),
                                    draft_color.b()
                                );
                                actions.push(Action::PatchPreferences(PrefsPatch::Accent(hex)));
                                ui.data_mut(|d| d.insert_temp(picker_id, false));
                            }
                            if widgets::secondary_button(ui, theme, lang.tr("Закрыть", "Close"))
                                .clicked()
                            {
                                ui.data_mut(|d| d.insert_temp(picker_id, false));
                            }
                        });
                    });
            });
    }

    // The rest of the card: home view, language and appearance toggles.
    let lang_top = custom.bottom() + 20.0;
    divider(ui, lang_top);
    match paint_rows(
        ui,
        theme,
        "appearance-rows",
        egui::pos2(inner_left, lang_top + 1.0),
        inner,
        &rows,
        &measured,
    ) {
        Some(RowEvent::Choice(0, i)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::HomeViewMap(i == 1),
            )));
        }
        Some(RowEvent::Choice(1, i)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::DisplayFont(font_options[i].0),
        ))),
        Some(RowEvent::Choice(2, i)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::Language(options[i].0)));
        }
        Some(RowEvent::Toggle(3, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::NavIconMotion(on),
        ))),
        Some(RowEvent::Toggle(4, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::ShowSubscriptionLogo(on),
        ))),
        Some(RowEvent::Toggle(5, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::ProviderTheme(on),
        ))),
        _ => {}
    }
}

fn connection_page(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let s = &app.settings;
    let proxy_on = matches!(
        s.connection_mode,
        ConnectionMode::SystemProxy | ConnectionMode::Both
    );
    let tun_on = matches!(
        s.connection_mode,
        ConnectionMode::Tun | ConnectionMode::Both
    );
    let core = CorePref::ALL.iter().position(|c| *c == s.core).unwrap_or(0);
    let http_proxy = format!("127.0.0.1:{}", app.extras.proxy.http_port);
    let socks_proxy = format!("127.0.0.1:{}", app.extras.proxy.socks_port);
    let mut rows = vec![
        Row {
            icon: None,
            title: lang.tr("Ядро", "Core").to_owned(),
            desc: vec![format!(
                "{} {}",
                lang.tr("Со следующего подключения.", "From the next connection."),
                s.core.description(lang)
            )],
            ctl: Ctl::Choice(
                CorePref::ALL
                    .iter()
                    .map(|c| {
                        if *c == CorePref::Auto {
                            lang.tr("Авто", "Auto").to_owned()
                        } else {
                            c.label().to_owned()
                        }
                    })
                    .collect(),
                core,
            ),
        },
        row(
            None,
            lang.tr("Профили Mihomo", "Mihomo profiles"),
            lang.tr(
                "Полные YAML-профили: группы и правила Mihomo",
                "Full YAML profiles: Mihomo groups and rules",
            ),
            Ctl::Button(lang.tr("Открыть", "Open").to_owned()),
        ),
        row(
            None,
            lang.tr("Режим подключения", "Connection mode"),
            lang.tr(
                "TUN, системный прокси или оба режима.",
                "TUN, system proxy, or both.",
            ),
            Ctl::None,
        ),
        row(
            Some("settings-globe"),
            "System Proxy",
            &format!("HTTP {http_proxy} · SOCKS {socks_proxy}"),
            Ctl::Toggle(proxy_on),
        ),
        row(
            Some("settings-shield"),
            "TUN",
            lang.tr(
                "Wintun + tun2socks, требуется запуск от имени администратора",
                "Wintun + tun2socks, requires running as administrator",
            ),
            Ctl::Toggle(tun_on),
        ),
        row(
            Some("settings-zap"),
            "Kill switch",
            "",
            Ctl::Toggle(s.kill_switch),
        ),
        row(
            Some("1bc440cb"),
            lang.tr("Сбросить Kill Switch", "Reset Kill Switch"),
            lang.tr(
                "Снимает правила брандмауэра, если туннель закрылся аварийно",
                "Clears firewall rules left behind after an unclean tunnel exit",
            ),
            Ctl::Button(if app.extras.kill_switch_busy {
                lang.tr("Сброс…", "Resetting…").to_owned()
            } else {
                lang.tr("Сбросить", "Reset").to_owned()
            }),
        ),
        row(
            Some("settings-zap"),
            lang.tr("Авто-переключение при сбое", "Auto-failover on drop"),
            lang.tr(
                "Переключает на резервный сервер, если текущий перестал отвечать",
                "Switches to a backup node if the active server stops responding",
            ),
            Ctl::Toggle(s.auto_failover),
        ),
    ];
    let helper = if s.helper_installed {
        (
            lang.tr("Установлен", "Installed"),
            theme.palette.text_secondary,
        )
    } else {
        (
            lang.tr("Не установлен", "Not installed"),
            theme.palette.amber,
        )
    };
    rows.push(row(
        Some("settings-cpu"),
        lang.tr("Системный помощник", "System helper"),
        "",
        Ctl::Value(helper.0.to_owned(), helper.1),
    ));
    let tun_status = if !s.tun_message.is_empty() {
        s.tun_message.clone()
    } else if s.tun_ready {
        lang.tr("Драйвер готов", "Driver ready").to_owned()
    } else {
        lang.tr("Драйвер не установлен", "Driver not installed")
            .to_owned()
    };
    rows.push(row(
        Some("settings-shield"),
        lang.tr("Драйвер TUN", "TUN driver"),
        &tun_status,
        if s.tun_ready {
            Ctl::None
        } else {
            Ctl::Button(lang.tr("Установить", "Install").to_owned())
        },
    ));
    match rows_card(ui, &theme, "connection", &rows) {
        Some(RowEvent::Choice(0, i)) => actions.push(Action::SetCore(CorePref::ALL[i])),
        Some(RowEvent::Button(1)) => actions.push(Action::Navigate(Screen::Mihomo)),
        Some(RowEvent::Toggle(3, on)) => {
            let mode = match (on, tun_on) {
                (true, true) => ConnectionMode::Both,
                (true, false) => ConnectionMode::SystemProxy,
                (false, _) => ConnectionMode::Tun,
            };
            actions.push(Action::PatchPreferences(PrefsPatch::ConnectionMode(mode)));
        }
        Some(RowEvent::Toggle(4, on)) => {
            let mode = match (on, proxy_on) {
                (true, true) => ConnectionMode::Both,
                (true, false) => ConnectionMode::Tun,
                (false, _) => ConnectionMode::SystemProxy,
            };
            actions.push(Action::PatchPreferences(PrefsPatch::ConnectionMode(mode)));
        }
        Some(RowEvent::Toggle(5, on)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::KillSwitch(on)))
        }
        Some(RowEvent::Button(6)) if !app.extras.kill_switch_busy => {
            actions.push(Action::ResetKillSwitch);
        }
        Some(RowEvent::Toggle(7, on)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoFailover(on)))
        }
        Some(RowEvent::Button(_)) => actions.push(Action::InstallTun),
        _ => {}
    }

    ui.add_space(16.0);
    on_demand_card(ui, app, actions);
    ui.add_space(16.0);
    proxy_settings_card(ui, app, actions, &http_proxy, &socks_proxy);
}

fn settings_card_frame(ui: &mut Ui, theme: &Theme, add: impl FnOnce(&mut Ui)) {
    let p = &theme.palette;
    let width = ui.available_width().min(760.0);
    ui.allocate_ui(Vec2::new(width, 0.0), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(width - 40.0);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                add(ui);
            });
    });
}

fn card_divider(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.palette.border);
}

fn styled_input(
    ui: &mut Ui,
    theme: &Theme,
    id: egui::Id,
    value: &mut String,
    placeholder: &str,
    password: bool,
    width: f32,
) -> egui::Response {
    let p = &theme.palette;
    egui::Frame::new()
        .fill(p.surface_strong)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.add_sized(
                Vec2::new((width - 24.0).max(60.0), 22.0),
                egui::TextEdit::singleline(value)
                    .id(id)
                    .password(password)
                    .frame(egui::Frame::NONE)
                    .font(sans(13.0, 400))
                    .text_color(p.text)
                    .hint_text(
                        RichText::new(placeholder)
                            .font(sans(13.0, 400))
                            .color(p.text_secondary),
                    ),
            )
        })
        .inner
}

#[allow(clippy::too_many_arguments)]
fn number_pref_row(
    ui: &mut Ui,
    theme: &Theme,
    salt: &str,
    icon: Option<&'static str>,
    title: &str,
    desc: &str,
    value: i64,
    min: i64,
    max: i64,
    suffix: &str,
) -> Option<i64> {
    let p = &theme.palette;
    let draft_id = ui.scope_id().with(("num-draft", salt));
    let last_id = ui.scope_id().with(("num-last", salt));
    let prev_val = ui.data(|d| d.get_temp::<i64>(last_id));
    let mut draft = if prev_val != Some(value) {
        let s = value.to_string();
        ui.data_mut(|d| {
            d.insert_temp(last_id, value);
            d.insert_temp(draft_id, s.clone());
        });
        s
    } else {
        ui.data(|d| d.get_temp::<String>(draft_id))
            .unwrap_or_else(|| value.to_string())
    };
    let mut committed = None;
    ui.horizontal(|ui| {
        if let Some(icon) = icon {
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            ui.painter().rect(
                tile,
                CornerRadius::same(9),
                p.accent.gamma_multiply(0.1),
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            crate::icons::paint(
                ui,
                icon,
                Rect::from_center_size(tile.center(), Vec2::splat(16.0)),
                p.accent_ice,
            );
        }
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 140.0).max(120.0));
            ui.label(RichText::new(title).font(sans(13.0, 600)).color(p.text));
            if !desc.is_empty() {
                ui.label(
                    RichText::new(desc)
                        .font(sans(12.0, 400))
                        .color(p.text_secondary),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !suffix.is_empty() {
                ui.label(
                    RichText::new(suffix)
                        .font(sans(12.0, 400))
                        .color(p.text_secondary),
                );
            }
            let resp = styled_input(
                ui,
                theme,
                ui.scope_id().with(("num-edit", salt)),
                &mut draft,
                "",
                false,
                84.0,
            );
            if resp.changed() {
                ui.data_mut(|d| d.insert_temp(draft_id, draft.clone()));
            }
            let enter = resp.lost_focus()
                || ui.input(|i| i.key_pressed(egui::Key::Enter) && resp.has_focus());
            if enter {
                if let Ok(parsed) = draft.trim().parse::<i64>() {
                    let clamped = parsed.clamp(min, max);
                    ui.data_mut(|d| d.insert_temp(draft_id, clamped.to_string()));
                    if clamped != value {
                        committed = Some(clamped);
                    }
                } else {
                    ui.data_mut(|d| d.insert_temp(draft_id, value.to_string()));
                }
            }
        });
    });
    committed
}

fn on_demand_card(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let od = &mut app.extras.on_demand;
    let phase = match od.phase.as_str() {
        "disabled" => lang.tr("Выключено", "Off"),
        "paused" => lang.tr("Пауза после отключения", "Paused after disconnect"),
        "waiting" => lang.tr("Ожидаем подходящую сеть", "Waiting for a matching network"),
        "network_unavailable" => lang.tr(
            "Не удалось определить сеть",
            "Network information unavailable",
        ),
        "trusted" => lang.tr(
            "Доверенный Wi-Fi · отключено",
            "Trusted Wi-Fi · disconnected",
        ),
        "connected" => lang.tr("Подключено", "Connected"),
        "connecting" => lang.tr("Подключаемся…", "Connecting…"),
        "retry" => lang.tr("Повторим подключение позже", "Will retry later"),
        "no_target" => lang.tr("Выберите доступный сервер", "Choose an available server"),
        _ if !od.loaded => lang.tr("Готово к настройке", "Ready"),
        _ => lang.tr("Ожидаем подходящую сеть", "Waiting for a matching network"),
    };
    settings_card_frame(ui, &theme, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 180.0).max(140.0));
                ui.label(
                    RichText::new(lang.tr("Автоподключение по сети", "Network auto-connect"))
                        .font(sans(14.0, 600))
                        .color(p.text),
                );
                ui.label(
                    RichText::new(lang.tr(
                        "Nimbo подключится при появлении выбранной сети.",
                        "Nimbo connects when a selected network becomes available.",
                    ))
                    .font(sans(12.0, 400))
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(p.surface_strong)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(phase)
                                .font(sans(11.0, 500))
                                .color(p.text_secondary),
                        );
                    });
            });
        });

        let mut enabled = od.draft.enabled;
        if ui
            .checkbox(
                &mut enabled,
                RichText::new(lang.tr("Включить правила", "Enable rules"))
                    .font(sans(13.0, 500))
                    .color(p.text),
            )
            .changed()
        {
            od.draft.enabled = enabled;
            od.dirty = true;
            od.saved = false;
        }

        ui.horizontal_wrapped(|ui| {
            for (label, on) in [
                ("Wi-Fi", &mut od.draft.wifi),
                ("Ethernet", &mut od.draft.ethernet),
                (lang.tr("Мобильная", "Cellular"), &mut od.draft.cellular),
            ] {
                let fill = if *on {
                    p.accent.gamma_multiply(0.14)
                } else {
                    p.surface_strong
                };
                let stroke = if *on {
                    crate::theme::border_strong(&theme)
                } else {
                    p.border
                };
                let btn = egui::Button::new(
                    RichText::new(label)
                        .font(sans(12.0, if *on { 600 } else { 500 }))
                        .color(if *on { p.text } else { p.text_secondary }),
                )
                .fill(fill)
                .stroke(Stroke::new(1.0, stroke))
                .corner_radius(CornerRadius::same(10))
                .min_size(Vec2::new(88.0, 34.0));
                if ui.add(btn).clicked() {
                    *on = !*on;
                    od.dirty = true;
                    od.saved = false;
                }
            }
        });

        ui.label(
            RichText::new(lang.tr("Доверенные Wi-Fi", "Trusted Wi-Fi"))
                .font(sans(12.0, 600))
                .color(p.text_secondary),
        );
        let resp = egui::Frame::new()
            .fill(p.surface_strong)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.add_sized(
                    Vec2::new(ui.available_width(), 64.0),
                    egui::TextEdit::multiline(&mut od.ssids)
                        .frame(egui::Frame::NONE)
                        .font(sans(12.5, 400))
                        .text_color(p.text)
                        .hint_text(
                            RichText::new(lang.tr(
                                "Имя сети — по одному на строку",
                                "One network name per line",
                            ))
                            .font(sans(12.5, 400))
                            .color(p.text_secondary),
                        ),
                )
            })
            .inner;
        if resp.changed() {
            od.dirty = true;
            od.saved = false;
        }
        ui.label(
            RichText::new(lang.tr(
                "В этих сетях Nimbo отключится. Регистр имени учитывается.",
                "Nimbo disconnects on these networks. Names are case-sensitive.",
            ))
            .font(sans(11.5, 400))
            .color(p.text_secondary),
        );

        ui.horizontal(|ui| {
            let target = od.target_name.as_deref().unwrap_or_else(|| {
                lang.tr(
                    "подключитесь перед первым включением",
                    "connect before enabling",
                )
            });
            ui.label(
                RichText::new(format!("{}{target}", lang.tr("Сервер: ", "Server: ")))
                    .font(sans(12.0, 400))
                    .color(p.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if od.saving {
                    lang.tr("Сохранение…", "Saving…")
                } else if od.paused && od.draft.enabled {
                    lang.tr("Сохранить и возобновить", "Save and resume")
                } else {
                    lang.tr("Сохранить", "Save")
                };
                if widgets::secondary_button(ui, &theme, label).clicked() && !od.saving {
                    let mut settings = od.draft.clone();
                    settings.trusted_ssids = od
                        .ssids
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect();
                    actions.push(Action::SaveOnDemand(settings));
                }
            });
        });

        if od.saved {
            ui.label(
                RichText::new(lang.tr("Правила сохранены.", "Rules saved."))
                    .font(sans(12.0, 500))
                    .color(p.green),
            );
        }
        if let Some(error) = &od.error {
            ui.label(RichText::new(error).font(sans(12.0, 400)).color(p.red));
        }
    });
}

fn proxy_settings_card(
    ui: &mut Ui,
    app: &mut AppView,
    actions: &mut Vec<Action>,
    http_proxy: &str,
    socks_proxy: &str,
) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let proxy = &mut app.extras.proxy;
    let username = proxy
        .username_draft
        .get_or_insert_with(|| proxy.username.clone());
    let mut user_val = username.clone();
    let password = proxy
        .password_draft
        .get_or_insert_with(|| proxy.password.clone());
    let mut pass_val = password.clone();
    let require_auth = proxy.require_auth;
    let block_udp = proxy.block_udp;

    settings_card_frame(ui, &theme, |ui| {
        for (label, value) in [("HTTP proxy", http_proxy), ("SOCKS5 proxy", socks_proxy)] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).font(sans(13.0, 600)).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::secondary_button(ui, &theme, lang.tr("Копировать", "Copy"))
                        .clicked()
                    {
                        actions.push(Action::Copy(value.to_owned()));
                    }
                    ui.label(
                        RichText::new(value)
                            .font(FontId::new(12.5, egui::FontFamily::Monospace))
                            .color(p.text_secondary),
                    );
                });
            });
            card_divider(ui, &theme);
        }

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.tr("Логин SOCKS", "SOCKS username"))
                    .font(sans(13.0, 600))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Копировать", "Copy")).clicked()
                    && !user_val.trim().is_empty()
                {
                    actions.push(Action::Copy(user_val.clone()));
                }
                let resp = styled_input(
                    ui,
                    &theme,
                    ui.scope_id().with("socks-user"),
                    &mut user_val,
                    "nimbo",
                    false,
                    160.0,
                );
                if resp.changed() {
                    app.extras.proxy.username_draft = Some(user_val.clone());
                }
                if (resp.lost_focus()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter) && resp.has_focus()))
                    && user_val.trim() != app.extras.proxy.username
                {
                    let next = if user_val.trim().is_empty() {
                        "nimbo".to_owned()
                    } else {
                        user_val.trim().to_owned()
                    };
                    app.extras.proxy.username_draft = Some(next.clone());
                    actions.push(Action::SetProxySettings(ProxyPatch::Username(next)));
                }
            });
        });
        card_divider(ui, &theme);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.tr("Пароль SOCKS", "SOCKS password"))
                    .font(sans(13.0, 600))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, &theme, lang.tr("Копировать", "Copy")).clicked()
                    && !pass_val.trim().is_empty()
                {
                    actions.push(Action::Copy(pass_val.clone()));
                }
                let resp = styled_input(
                    ui,
                    &theme,
                    ui.scope_id().with("socks-pass"),
                    &mut pass_val,
                    "nimbo-local",
                    true,
                    160.0,
                );
                if resp.changed() {
                    app.extras.proxy.password_draft = Some(pass_val.clone());
                }
                if (resp.lost_focus()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter) && resp.has_focus()))
                    && pass_val.trim() != app.extras.proxy.password
                {
                    let next = if pass_val.trim().is_empty() {
                        "nimbo-local".to_owned()
                    } else {
                        pass_val.trim().to_owned()
                    };
                    app.extras.proxy.password_draft = Some(next.clone());
                    actions.push(Action::SetProxySettings(ProxyPatch::Password(next)));
                }
            });
        });
    });

    ui.add_space(12.0);
    let toggles = [
        row(
            Some("settings-shield"),
            lang.tr("Требовать авторизацию SOCKS", "Require SOCKS auth"),
            lang.tr(
                "Запрашивать логин и пароль при локальных подключениях к SOCKS5",
                "Require username and password for local SOCKS5 connections",
            ),
            Ctl::Toggle(require_auth),
        ),
        row(
            Some("settings-shield"),
            lang.tr("Блокировать UDP в SOCKS", "Block UDP on SOCKS"),
            lang.tr(
                "Отключает UDP-ретрансляцию через локальный SOCKS5-порт",
                "Disables UDP relay on the local SOCKS5 port",
            ),
            Ctl::Toggle(block_udp),
        ),
    ];
    if let Some(RowEvent::Toggle(i, on)) = rows_card(ui, &theme, "proxy-toggles", &toggles) {
        let patch = if i == 0 {
            ProxyPatch::RequireAuth(on)
        } else {
            ProxyPatch::BlockUdp(on)
        };
        actions.push(Action::SetProxySettings(patch));
    }
}

fn tunnel_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let prefs = &app.settings.prefs;

    let toggles_and_choice = [
        row(
            Some("settings-shield"),
            "Sniffing",
            lang.tr(
                "Определяет домены и протоколы из трафика для точной маршрутизации",
                "Detects domains and protocols from traffic for accurate routing",
            ),
            Ctl::Toggle(prefs.tunnel_sniffing),
        ),
        row(
            Some("settings-connections"),
            "Mux",
            lang.tr(
                "Мультиплексирование TCP-соединений внутри одного туннеля",
                "Multiplexes TCP connections over a single tunnel",
            ),
            Ctl::Toggle(prefs.tunnel_mux_enabled),
        ),
        row(
            Some("5400eb67"),
            "xUDP UDP/443",
            "",
            Ctl::Choice(
                vec!["Reject".into(), "Allow".into(), "Skip".into()],
                match prefs.tunnel_xudp_udp443.as_str() {
                    "allow" => 1,
                    "skip" => 2,
                    _ => 0,
                },
            ),
        ),
        row(
            Some("settings-list"),
            lang.tr("TLS-фрагментация", "TLS fragmentation"),
            lang.tr(
                "Разбивает ClientHello на фрагменты для обхода DPI",
                "Splits ClientHello into fragments to bypass DPI",
            ),
            Ctl::Toggle(prefs.tunnel_tls_fragmentation),
        ),
    ];
    match rows_card(ui, &theme, "tunnel-toggles", &toggles_and_choice) {
        Some(RowEvent::Toggle(0, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::TunnelSniffing(on),
        ))),
        Some(RowEvent::Toggle(1, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::TunnelMux(on),
        ))),
        Some(RowEvent::Choice(2, i)) => {
            let val = match i {
                1 => "allow",
                2 => "skip",
                _ => "reject",
            };
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::TunnelXudpUdp443(val.to_owned()),
            )));
        }
        Some(RowEvent::Toggle(3, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::TunnelTlsFragmentation(on),
        ))),
        _ => {}
    }

    ui.add_space(12.0);
    settings_card_frame(ui, &theme, |ui| {
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "mux-conc",
            Some("settings-cpu"),
            "Mux concurrency",
            "",
            prefs.tunnel_mux_concurrency as i64,
            1,
            1024,
            "",
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::TunnelMuxConcurrency(v as u32),
            )));
        }
        card_divider(ui, &theme);
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "xudp-conc",
            Some("settings-cpu"),
            "xUDP concurrency",
            lang.tr(
                "-1 отключает xUDP, 0 или больше задаёт предел потоков",
                "-1 disables xUDP, 0+ sets stream concurrency",
            ),
            prefs.tunnel_xudp_concurrency as i64,
            -1,
            1024,
            "",
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::TunnelXudpConcurrency(v as i32),
            )));
        }
        card_divider(ui, &theme);

        // DNS presets + custom
        let dns_presets = [
            ("", "Cloudflare + Google"),
            ("8.8.8.8,8.8.4.4", "Google DNS"),
            ("1.1.1.1,1.0.0.1", "Cloudflare DNS"),
            ("9.9.9.9,149.112.112.112", "Quad9"),
        ];
        let is_preset = dns_presets.iter().any(|(v, _)| *v == prefs.tunnel_dns);
        let custom_open_id = ui.scope_id().with("tunnel-dns-custom-open");
        let custom_open =
            !is_preset || ui.data(|d| d.get_temp::<bool>(custom_open_id).unwrap_or(false));
        let p = &theme.palette;
        ui.label(
            RichText::new(lang.tr("DNS туннеля", "Tunnel DNS"))
                .font(sans(13.0, 600))
                .color(p.text),
        );
        ui.horizontal_wrapped(|ui| {
            for (val, label) in dns_presets {
                let selected = prefs.tunnel_dns == val
                    && !ui.data(|d| d.get_temp::<bool>(custom_open_id).unwrap_or(false));
                let btn = egui::Button::new(
                    RichText::new(label)
                        .font(sans(12.0, if selected { 600 } else { 500 }))
                        .color(if selected { p.text } else { p.text_secondary }),
                )
                .fill(if selected {
                    p.accent.gamma_multiply(0.14)
                } else {
                    p.surface_strong
                })
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        crate::theme::border_strong(&theme)
                    } else {
                        p.border
                    },
                ))
                .corner_radius(CornerRadius::same(10));
                if ui.add(btn).clicked() {
                    ui.data_mut(|d| d.insert_temp(custom_open_id, false));
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::TunnelDns(val.to_owned()),
                    )));
                }
            }
            let custom_btn = egui::Button::new(
                RichText::new(lang.tr("Свой", "Custom"))
                    .font(sans(12.0, if custom_open { 600 } else { 500 }))
                    .color(if custom_open {
                        p.text
                    } else {
                        p.text_secondary
                    }),
            )
            .fill(if custom_open {
                p.accent.gamma_multiply(0.14)
            } else {
                p.surface_strong
            })
            .stroke(Stroke::new(
                1.0,
                if custom_open {
                    crate::theme::border_strong(&theme)
                } else {
                    p.border
                },
            ))
            .corner_radius(CornerRadius::same(10));
            if ui.add(custom_btn).clicked() {
                ui.data_mut(|d| d.insert_temp(custom_open_id, true));
            }
        });
        if custom_open {
            let dns_draft_id = ui.scope_id().with("tunnel-dns-draft");
            let mut dns_draft = ui
                .data(|d| d.get_temp::<String>(dns_draft_id))
                .unwrap_or_else(|| prefs.tunnel_dns.clone());
            ui.horizontal(|ui| {
                let resp = styled_input(
                    ui,
                    &theme,
                    ui.scope_id().with("tunnel-dns-edit"),
                    &mut dns_draft,
                    "1.1.1.1, 8.8.8.8",
                    false,
                    (ui.available_width() - 120.0).max(160.0),
                );
                if resp.changed() {
                    ui.data_mut(|d| d.insert_temp(dns_draft_id, dns_draft.clone()));
                }
                if widgets::secondary_button(ui, &theme, lang.tr("Применить", "Apply")).clicked()
                    || (resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && dns_draft.trim() != prefs.tunnel_dns)
                {
                    let next = dns_draft.trim().to_owned();
                    actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                        PrefField::TunnelDns(next),
                    )));
                }
            });
        }

        card_divider(ui, &theme);
        ui.horizontal(|ui| {
            ui.label(RichText::new("MTU").font(sans(13.0, 600)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (mtu, label) in [
                    (1280u32, "1280"),
                    (1380, "1380"),
                    (1420, "1420"),
                    (0, lang.tr("Авто", "Auto")),
                ] {
                    let selected = prefs.tunnel_mtu == mtu;
                    let btn = egui::Button::new(
                        RichText::new(label)
                            .font(sans(12.0, if selected { 600 } else { 500 }))
                            .color(if selected { p.text } else { p.text_secondary }),
                    )
                    .fill(if selected {
                        p.accent.gamma_multiply(0.14)
                    } else {
                        p.surface_strong
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if selected {
                            crate::theme::border_strong(&theme)
                        } else {
                            p.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add(btn).clicked() && !selected {
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::TunnelMtu(mtu),
                        )));
                    }
                }
            });
        });
    });
}

fn lan_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let prefs = &app.settings.prefs;

    let toggles = [
        row(
            Some("settings-home"),
            lang.tr("Разрешить подключения из LAN", "Allow LAN connections"),
            lang.tr(
                "Открывает локальный прокси для устройств вашей локальной сети",
                "Exposes local proxy ports to devices on your local network",
            ),
            Ctl::Toggle(prefs.lan_allow_connections),
        ),
        row(
            Some("settings-connections"),
            lang.tr("Разрешить модем и точку доступа", "Allow tethering"),
            lang.tr(
                "Разрешает трафик через USB-модем и мобильную точку доступа",
                "Allows traffic from USB tethering and hotspots",
            ),
            Ctl::Toggle(prefs.lan_allow_tethering),
        ),
        row(
            Some("settings-globe"),
            lang.tr("Локальный прокси-сервер", "LAN proxy"),
            "",
            Ctl::Toggle(prefs.lan_proxy_enabled),
        ),
    ];
    if let Some(RowEvent::Toggle(i, on)) = rows_card(ui, &theme, "lan-toggles", &toggles) {
        let field = match i {
            0 => PrefField::LanAllowConnections(on),
            1 => PrefField::LanAllowTethering(on),
            _ => PrefField::LanProxy(on),
        };
        actions.push(Action::PatchPreferences(PrefsPatch::Pref(field)));
    }

    ui.add_space(12.0);
    settings_card_frame(ui, &theme, |ui| {
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "lan-idle",
            Some("settings-cpu"),
            lang.tr("Таймаут простоя TCP", "TCP idle timeout"),
            "",
            prefs.lan_tcp_idle_timeout_sec as i64,
            5,
            3600,
            lang.tr("с", "s"),
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::LanTcpIdleTimeout(v as u32),
            )));
        }
        card_divider(ui, &theme);
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "lan-tcp",
            Some("settings-cpu"),
            lang.tr("Макс. TCP-соединений", "Max TCP connections"),
            "",
            prefs.lan_max_tcp_connections as i64,
            1,
            100_000,
            "",
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::LanMaxTcp(v as u32),
            )));
        }
        card_divider(ui, &theme);
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "lan-udp",
            Some("settings-cpu"),
            lang.tr("Макс. UDP-соединений", "Max UDP connections"),
            "",
            prefs.lan_max_udp_connections as i64,
            1,
            100_000,
            "",
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::LanMaxUdp(v as u32),
            )));
        }
    });

    ui.add_space(12.0);
    let ip_rows = [row(
        Some("5400eb67"),
        lang.tr("Предпочитаемое семейство IP", "Preferred IP family"),
        "",
        Ctl::Choice(
            vec![
                lang.tr("Авто", "Auto").to_owned(),
                "IPv4".to_owned(),
                "IPv6".to_owned(),
            ],
            match prefs.lan_preferred_ip_family.as_str() {
                "ipv4" => 1,
                "ipv6" => 2,
                _ => 0,
            },
        ),
    )];
    if let Some(RowEvent::Choice(0, i)) = rows_card(ui, &theme, "lan-ip", &ip_rows) {
        let val = match i {
            1 => "ipv4",
            2 => "ipv6",
            _ => "auto",
        };
        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::LanIpFamily(val.to_owned()),
        )));
    }
}

fn subscriptions_page(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let prefs = &app.settings.prefs;

    let toggles = [
        row(
            Some("1bc440cb"),
            lang.tr("Автообновление подписок", "Auto-update subscriptions"),
            "",
            Ctl::Toggle(prefs.subscriptions_auto_update),
        ),
        row(
            Some("fd1c2e26"),
            lang.tr("Напоминать об истечении срока", "Notify before expiration"),
            "",
            Ctl::Toggle(prefs.subscriptions_notify_expiration),
        ),
        row(
            Some("fd1c2e26"),
            lang.tr(
                "Уведомлять об обновлении подписки",
                "Notify on subscription update",
            ),
            "",
            Ctl::Toggle(prefs.subscriptions_notify_updates),
        ),
        row(
            Some("settings-power"),
            lang.tr("Обновлять при запуске", "Update on launch"),
            "",
            Ctl::Toggle(prefs.subscriptions_update_on_launch),
        ),
        row(
            Some("5400eb67"),
            lang.tr("Пинговать после обновления", "Ping after update"),
            "",
            Ctl::Toggle(prefs.subscriptions_ping_after_update),
        ),
    ];
    if let Some(RowEvent::Toggle(i, on)) = rows_card(ui, &theme, "subs-toggles", &toggles) {
        let patch = match i {
            0 => PrefsPatch::AutoUpdate(on),
            1 => PrefsPatch::Pref(PrefField::SubscriptionsNotifyExpiration(on)),
            2 => PrefsPatch::Pref(PrefField::SubscriptionsNotifyUpdates(on)),
            3 => PrefsPatch::Pref(PrefField::SubscriptionsUpdateOnLaunch(on)),
            _ => PrefsPatch::Pref(PrefField::SubscriptionsPingAfterUpdate(on)),
        };
        actions.push(Action::PatchPreferences(patch));
    }

    ui.add_space(12.0);
    settings_card_frame(ui, &theme, |ui| {
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "subs-interval",
            Some("settings-cpu"),
            lang.tr("Интервал обновления", "Update interval"),
            "",
            prefs.subscriptions_update_interval_hours as i64,
            1,
            168,
            lang.tr("ч", "h"),
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::UpdateInterval(
                v as u32,
            )));
        }
        card_divider(ui, &theme);
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "subs-expire-days",
            Some("settings-cpu"),
            lang.tr("Порог предупреждения", "Expiration threshold"),
            "",
            prefs.subscriptions_expiration_threshold_days as i64,
            1,
            365,
            lang.tr("дн.", "d"),
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::SubscriptionsExpirationThresholdDays(v as u32),
            )));
        }
        card_divider(ui, &theme);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 130.0).max(120.0));
                ui.label(
                    RichText::new(
                        lang.tr("Обновить метаданные подписок", "Refresh subscription meta"),
                    )
                    .font(sans(13.0, 600))
                    .color(p.text),
                );
                ui.label(
                    RichText::new(lang.tr(
                        "Загружает серверы и лимиты трафика для всех подписок",
                        "Fetches servers and traffic quotas for all subscriptions",
                    ))
                    .font(sans(12.0, 400))
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = app.busy == Some(crate::model::Busy::Subscription);
                let label = if busy {
                    lang.tr("Обновление…", "Refreshing…")
                } else {
                    lang.tr("Обновить", "Refresh")
                };
                if widgets::secondary_button(ui, &theme, label).clicked() && !busy {
                    actions.push(Action::RefreshAllSubs);
                }
            });
        });
    });

    ui.add_space(12.0);
    let default_ua = if app.about.user_agent.is_empty() {
        format!("Nimbo/{}", app.about.version)
    } else {
        app.about.user_agent.clone()
    };
    let current_ua = app.extras.ua_override.clone();
    let mode_idx = match current_ua.as_deref() {
        None => 0,
        Some(v) if v == default_ua => 0,
        Some("Happ") => 1,
        Some("Incy") => 2,
        Some(_) => 3,
    };
    settings_card_frame(ui, &theme, |ui| {
        ui.label(
            RichText::new("User-Agent")
                .font(sans(13.0, 600))
                .color(p.text),
        );
        ui.label(
            RichText::new(lang.tr(
                "Заголовок, который Nimbo отправляет при загрузке подписок",
                "Header sent by Nimbo when fetching subscriptions",
            ))
            .font(sans(12.0, 400))
            .color(p.text_secondary),
        );
        ui.horizontal_wrapped(|ui| {
            for (idx, title, val) in [
                (0usize, "Default (Nimbo)", None),
                (1, "Happ", Some("Happ")),
                (2, "Incy", Some("Incy")),
                (3, lang.tr("Свой", "Custom"), Some("")),
            ] {
                let selected = mode_idx == idx;
                let btn = egui::Button::new(
                    RichText::new(title)
                        .font(sans(12.0, if selected { 600 } else { 500 }))
                        .color(if selected { p.text } else { p.text_secondary }),
                )
                .fill(if selected {
                    p.accent.gamma_multiply(0.14)
                } else {
                    p.surface_strong
                })
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        crate::theme::border_strong(&theme)
                    } else {
                        p.border
                    },
                ))
                .corner_radius(CornerRadius::same(10));
                if ui.add(btn).clicked() {
                    if idx == 3 {
                        if app.extras.ua_custom_draft.trim().is_empty() {
                            app.extras.ua_custom_draft =
                                current_ua.clone().unwrap_or_else(|| default_ua.clone());
                        }
                        let draft = app.extras.ua_custom_draft.trim().to_owned();
                        if !draft.is_empty() {
                            actions.push(Action::SetUserAgent(Some(draft)));
                        }
                    } else {
                        actions.push(Action::SetUserAgent(val.map(str::to_owned)));
                    }
                }
            }
        });
        if mode_idx == 3 {
            ui.horizontal(|ui| {
                styled_input(
                    ui,
                    &theme,
                    ui.scope_id().with("ua-custom-edit"),
                    &mut app.extras.ua_custom_draft,
                    &default_ua,
                    false,
                    (ui.available_width() - 120.0).max(160.0),
                );
                if widgets::secondary_button(ui, &theme, lang.tr("Применить", "Apply")).clicked()
                {
                    let next = app.extras.ua_custom_draft.trim().to_owned();
                    actions.push(Action::SetUserAgent((!next.is_empty()).then_some(next)));
                }
            });
        }
        let effective = current_ua.as_deref().unwrap_or(&default_ua);
        ui.label(
            RichText::new(format!(
                "{}: {effective}",
                lang.tr("Отправляется", "Will send")
            ))
            .font(FontId::new(11.5, egui::FontFamily::Monospace))
            .color(p.text_secondary),
        );
    });
}

fn servers_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let prefs = &app.settings.prefs;

    let sorting_idx = match prefs.servers_sorting.as_str() {
        "name" => 1,
        "ping" => 2,
        "protocol" => 3,
        _ => 0,
    };
    let rows = [
        row(
            Some("settings-list"),
            lang.tr("Сортировка серверов", "Server sorting"),
            "",
            Ctl::Choice(
                vec![
                    lang.tr("Провайдер", "Provider").to_owned(),
                    lang.tr("Имя", "Name").to_owned(),
                    lang.tr("Пинг", "Ping").to_owned(),
                    lang.tr("Протокол", "Protocol").to_owned(),
                ],
                sorting_idx,
            ),
        ),
        row(
            Some("settings-zap"),
            lang.tr("Кнопка «Только прокси»", "Proxy-only button"),
            "",
            Ctl::Toggle(prefs.servers_proxy_only_button),
        ),
        row(
            Some("settings-list"),
            lang.tr(
                "Группировать серверы по категориям",
                "Group servers by category",
            ),
            lang.tr(
                "Разделять список на Избранные, Без рекламы, Обход и регионы",
                "Split list into Favorites, AdBlock, Bypass, and regions",
            ),
            Ctl::Toggle(prefs.servers_group_by_category),
        ),
    ];
    match rows_card(ui, &theme, "servers-settings", &rows) {
        Some(RowEvent::Choice(0, i)) => {
            let val = match i {
                1 => "name",
                2 => "ping",
                3 => "protocol",
                _ => "provider",
            };
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::ServersSorting(val.to_owned()),
            )));
        }
        Some(RowEvent::Toggle(1, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::ServersProxyOnlyButton(on),
        ))),
        Some(RowEvent::Toggle(2, on)) => actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::ServersGroupByCategory(on),
        ))),
        _ => {}
    }

    ui.add_space(12.0);
    settings_card_frame(ui, &theme, |ui| {
        if let Some(v) = number_pref_row(
            ui,
            &theme,
            "servers-scale",
            Some("settings-cpu"),
            lang.tr("Масштаб списка", "UI scale"),
            "",
            prefs.servers_ui_scale as i64,
            80,
            125,
            "%",
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::ServersUiScale(v as u32),
            )));
        }
    });
}

fn latency_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let prefs = &app.settings.prefs;

    let protocols = [
        (
            "nimbo",
            "Nimbo Ping",
            lang.tr("≈ HTTP GET ÷ 3,3", "≈ HTTP GET ÷ 3.3"),
        ),
        (
            "tcp_connect",
            lang.tr("TCP-подключение", "TCP connect"),
            lang.tr("Время TCP-подключения", "TCP connection time"),
        ),
        (
            "http_get",
            "HTTP GET",
            lang.tr("Полное время запроса", "Full request time"),
        ),
        (
            "http_head",
            "HTTP HEAD",
            lang.tr("Только заголовки", "Headers only"),
        ),
        ("icmp", "ICMP", lang.tr("ICMP-пакеты", "ICMP packets")),
    ];
    settings_card_frame(ui, &theme, |ui| {
        ui.label(
            RichText::new(lang.tr("Протокол проверки", "Probe protocol"))
                .font(sans(13.0, 600))
                .color(p.text),
        );
        for (val, label, detail) in protocols {
            let selected = prefs.latency_protocol == val;
            let row_btn = egui::Button::new("")
                .fill(if selected {
                    p.surface_strong
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        crate::theme::border_strong(&theme)
                    } else {
                        p.border
                    },
                ))
                .corner_radius(CornerRadius::same(12))
                .min_size(Vec2::new(ui.available_width(), 48.0));
            let resp = ui.add(row_btn);
            let r = resp.rect;
            text_at(
                ui,
                r.left() + 14.0,
                r.center().y - 7.5,
                label,
                sans(13.0, 600),
                p.text,
                0.0,
            );
            text_at(
                ui,
                r.left() + 14.0,
                r.center().y + 9.0,
                detail,
                sans(11.5, 400),
                p.text_secondary,
                0.0,
            );
            selection_mark(
                ui,
                &theme,
                egui::pos2(r.right() - 22.0, r.center().y),
                selected,
                false,
            );
            if resp.clicked() && !selected {
                actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                    PrefField::LatencyProtocol(val.to_owned()),
                )));
            }
        }

        if matches!(
            prefs.latency_protocol.as_str(),
            "nimbo" | "http_get" | "http_head"
        ) {
            card_divider(ui, &theme);
            let url_presets = [
                ("https://www.gstatic.com/generate_204", "Google 204"),
                ("https://cp.cloudflare.com/generate_204", "Cloudflare 204"),
                ("https://captive.apple.com/hotspot-detect.html", "Apple"),
            ];
            let custom_url_open_id = ui.scope_id().with("latency-url-custom-open");
            let is_preset = url_presets
                .iter()
                .any(|(v, _)| *v == prefs.latency_test_url);
            let custom_url =
                !is_preset || ui.data(|d| d.get_temp::<bool>(custom_url_open_id).unwrap_or(false));
            ui.label(
                RichText::new(lang.tr("Адрес проверки", "Test URL"))
                    .font(sans(13.0, 600))
                    .color(p.text),
            );
            ui.horizontal_wrapped(|ui| {
                for (val, label) in url_presets {
                    let selected = prefs.latency_test_url == val
                        && !ui.data(|d| d.get_temp::<bool>(custom_url_open_id).unwrap_or(false));
                    let btn = egui::Button::new(
                        RichText::new(label)
                            .font(sans(12.0, if selected { 600 } else { 500 }))
                            .color(if selected { p.text } else { p.text_secondary }),
                    )
                    .fill(if selected {
                        p.accent.gamma_multiply(0.14)
                    } else {
                        p.surface_strong
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if selected {
                            crate::theme::border_strong(&theme)
                        } else {
                            p.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add(btn).clicked() {
                        ui.data_mut(|d| d.insert_temp(custom_url_open_id, false));
                        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::LatencyTestUrl(val.to_owned()),
                        )));
                    }
                }
                let custom_btn = egui::Button::new(
                    RichText::new(lang.tr("Свой адрес", "Custom URL"))
                        .font(sans(12.0, if custom_url { 600 } else { 500 }))
                        .color(if custom_url { p.text } else { p.text_secondary }),
                )
                .fill(if custom_url {
                    p.accent.gamma_multiply(0.14)
                } else {
                    p.surface_strong
                })
                .stroke(Stroke::new(
                    1.0,
                    if custom_url {
                        crate::theme::border_strong(&theme)
                    } else {
                        p.border
                    },
                ))
                .corner_radius(CornerRadius::same(10));
                if ui.add(custom_btn).clicked() {
                    ui.data_mut(|d| d.insert_temp(custom_url_open_id, true));
                }
            });
            if custom_url {
                let draft_id = ui.scope_id().with("latency-url-draft");
                let mut draft = ui
                    .data(|d| d.get_temp::<String>(draft_id))
                    .unwrap_or_else(|| prefs.latency_test_url.clone());
                ui.horizontal(|ui| {
                    let resp = styled_input(
                        ui,
                        &theme,
                        ui.scope_id().with("latency-url-edit"),
                        &mut draft,
                        "https://www.gstatic.com/generate_204",
                        false,
                        (ui.available_width() - 120.0).max(160.0),
                    );
                    if resp.changed() {
                        ui.data_mut(|d| d.insert_temp(draft_id, draft.clone()));
                    }
                    if widgets::secondary_button(ui, &theme, lang.tr("Применить", "Apply"))
                        .clicked()
                        || (resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && draft.trim() != prefs.latency_test_url)
                    {
                        let next = draft.trim().to_owned();
                        if !next.is_empty() {
                            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                                PrefField::LatencyTestUrl(next),
                            )));
                        }
                    }
                });
            }
        }

        card_divider(ui, &theme);
        if let Some(secs) = number_pref_row(
            ui,
            &theme,
            "latency-timeout",
            Some("settings-cpu"),
            lang.tr("Таймаут, с", "Timeout, s"),
            "",
            (prefs.latency_timeout_ms / 1000).max(1) as i64,
            1,
            30,
            lang.tr("с", "s"),
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Pref(
                PrefField::LatencyTimeoutMs((secs as u32) * 1000),
            )));
        }
    });

    ui.add_space(12.0);
    let fmt_idx = match prefs.latency_display_format.as_str() {
        "bars" => 1,
        "both" => 2,
        "dots" | "badge" => 3,
        _ => 0,
    };
    let fmt_rows = [row(
        Some("fd1c2e26"),
        lang.tr("Формат отображения", "Display format"),
        "",
        Ctl::Choice(
            vec![
                lang.tr("Числа", "Numeric").to_owned(),
                lang.tr("Полосы", "Bars").to_owned(),
                lang.tr("Оба", "Both").to_owned(),
                lang.tr("Точки", "Dots").to_owned(),
            ],
            fmt_idx,
        ),
    )];
    if let Some(RowEvent::Choice(0, i)) = rows_card(ui, &theme, "latency-fmt", &fmt_rows) {
        let val = match i {
            1 => "bars",
            2 => "both",
            3 => "dots",
            _ => "numeric",
        };
        actions.push(Action::PatchPreferences(PrefsPatch::Pref(
            PrefField::LatencyDisplayFormat(val.to_owned()),
        )));
    }
}

fn backup_page(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    let busy = app.extras.backup_busy;

    settings_card_frame(ui, &theme, |ui| {
        ui.label(
            RichText::new(lang.tr("Экспорт и восстановление", "Export and restore"))
                .font(sans(14.0, 600))
                .color(p.text),
        );
        ui.label(
            RichText::new(lang.tr(
                "Зашифрованный JSON: подписки, профили и настройки. Копия попадает в буфер обмена.",
                "Encrypted JSON: subscriptions, profiles and settings. Export copies to the clipboard.",
            ))
            .font(sans(12.0, 400))
            .color(p.text_secondary),
        );
        card_divider(ui, &theme);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.tr("Пароль (необязательно)", "Password (optional)"))
                    .font(sans(13.0, 600))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                styled_input(
                    ui,
                    &theme,
                    ui.scope_id().with("backup-password"),
                    &mut app.extras.backup_password,
                    lang.tr("Без пароля", "No password"),
                    true,
                    220.0,
                );
            });
        });

        let payload_resp = egui::Frame::new()
            .fill(p.surface_strong)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.add_sized(
                    Vec2::new(ui.available_width(), 96.0),
                    egui::TextEdit::multiline(&mut app.extras.backup_payload)
                        .frame(egui::Frame::NONE)
                        .font(FontId::new(12.0, egui::FontFamily::Monospace))
                        .text_color(p.text)
                        .hint_text(
                            RichText::new(lang.tr(
                                "Вставьте JSON резервной копии для импорта (или оставьте пустым, чтобы взять из буфера обмена)",
                                "Paste backup JSON to import (or leave empty to read from clipboard)",
                            ))
                            .font(sans(12.0, 400))
                            .color(p.text_secondary),
                        ),
                )
            })
            .inner;
        let _ = payload_resp;

        ui.horizontal(|ui| {
            if widgets::secondary_button(ui, &theme, lang.tr("Экспорт…", "Export…")).clicked()
                && !busy
            {
                actions.push(Action::ExportBackup);
            }
            if widgets::primary_button(ui, &theme, lang.tr("Импорт", "Import"), !busy).clicked()
                && !busy
            {
                actions.push(Action::ImportBackup(app.extras.backup_payload.clone()));
            }
        });
    });
}

/// `.upd-card`: surface-strong, radius 24, padding 18/20, with an upper-case label.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ReleaseNoteBlock {
    Heading(String),
    Bullet(String),
    Paragraph(String),
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn strip_inline_markdown(input: &str) -> String {
    // Strip markdown images `![alt](url)` and unwrap links `[text](url)` -> `text`.
    let mut cleaned = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let is_img = chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[';
        let is_link = chars[i] == '[';
        if is_img || is_link {
            let bracket_start = if is_img { i + 1 } else { i };
            if let Some(rel_end) = chars[bracket_start + 1..].iter().position(|&c| c == ']') {
                let bracket_end = bracket_start + 1 + rel_end;
                if bracket_end + 1 < chars.len() && chars[bracket_end + 1] == '(' {
                    if let Some(rel_close) = chars[bracket_end + 2..].iter().position(|&c| c == ')')
                    {
                        if !is_img {
                            for &ch in &chars[bracket_start + 1..bracket_end] {
                                cleaned.push(ch);
                            }
                        }
                        i = bracket_end + 2 + rel_close + 1;
                        continue;
                    }
                }
            }
        }
        cleaned.push(chars[i]);
        i += 1;
    }
    let no_html = strip_html_tags(&cleaned);
    let mut plain = no_html
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace(['`', '*'], "");
    plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    plain
}

/// Cleans GitHub Release markdown for the Desktop "What's new" card:
/// skips Android/iOS-only marker sections, HTML blocks, tables, rules and raw `#`/`**` syntax,
/// and drops orphan headings that have no content underneath.
fn parse_desktop_release_notes(raw: &str) -> Vec<ReleaseNoteBlock> {
    let mut blocks: Vec<ReleaseNoteBlock> = Vec::new();
    let mut skip_platform = false;
    let mut in_code_fence = false;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("<!-- nimbo:android:start") || lower.contains("<!-- nimbo:ios:start") {
            skip_platform = true;
            continue;
        }
        if lower.contains("<!-- nimbo:android:end") || lower.contains("<!-- nimbo:ios:end") {
            skip_platform = false;
            continue;
        }
        if skip_platform {
            continue;
        }
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("<!--")
            || trimmed.starts_with("<p")
            || trimmed.starts_with("</p")
            || trimmed.starts_with("<img")
            || trimmed.starts_with("<sub")
            || trimmed.starts_with("<div")
            || trimmed.starts_with("</div")
            || trimmed.starts_with('|')
        {
            continue;
        }
        let is_rule = trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-')
                || trimmed.chars().all(|c| c == '*')
                || trimmed.chars().all(|c| c == '_'));
        if is_rule {
            continue;
        }
        // Skip top-level release title `# Nimbo ...` (card header already shows version).
        if trimmed.starts_with("# ") {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("### "))
            .or_else(|| trimmed.strip_prefix("#### "))
        {
            let title = strip_inline_markdown(rest);
            if !title.is_empty() {
                blocks.push(ReleaseNoteBlock::Heading(title));
            }
            continue;
        }
        let bullet_rest = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "));
        if let Some(rest) = bullet_rest {
            let text = strip_inline_markdown(rest);
            if !text.is_empty() {
                blocks.push(ReleaseNoteBlock::Bullet(text));
            }
            continue;
        }
        let clean = strip_inline_markdown(trimmed.trim_start_matches('>').trim());
        if clean.is_empty()
            || clean.starts_with("[!")
            || clean.to_ascii_lowercase().starts_with("full changelog")
        {
            continue;
        }
        blocks.push(ReleaseNoteBlock::Paragraph(clean));
    }

    // Remove orphan headings that have no following bullet/paragraph (e.g. stripped screenshot tables).
    let mut pruned: Vec<ReleaseNoteBlock> = Vec::with_capacity(blocks.len());
    for (idx, item) in blocks.iter().enumerate() {
        if matches!(item, ReleaseNoteBlock::Heading(_)) {
            let has_body = matches!(
                blocks.get(idx + 1),
                Some(ReleaseNoteBlock::Bullet(_) | ReleaseNoteBlock::Paragraph(_))
            );
            if !has_body {
                continue;
            }
        }
        pruned.push(item.clone());
    }
    pruned
}

fn upd_card(ui: &mut Ui, theme: &Theme, label: &str, body_h: f32) -> Rect {
    let p = &theme.palette;
    let width = ui.available_width();
    let (card, _) = ui.allocate_exact_size(
        Vec2::new(width, 2.0 + 18.0 + 15.0 + body_h + 18.0),
        Sense::hover(),
    );
    ui.painter().rect(
        card,
        CornerRadius::same(24),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    text_at(
        ui,
        card.left() + 21.0,
        card.top() + 19.0 + 7.6,
        &label.to_uppercase(),
        sans(10.5, 700),
        p.text_secondary,
        1.575,
    );
    Rect::from_min_max(
        egui::pos2(card.left() + 21.0, card.top() + 34.0),
        egui::pos2(card.right() - 21.0, card.bottom() - 19.0),
    )
}

fn format_update_bytes(bytes: u64, lang: Lang) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} {}", b / GB, lang.tr("ГБ", "GB"))
    } else if b >= MB {
        format!("{:.1} {}", b / MB, lang.tr("МБ", "MB"))
    } else if b >= KB {
        format!("{:.0} {}", b / KB, lang.tr("КБ", "KB"))
    } else {
        format!("{bytes} {}", lang.tr("Б", "B"))
    }
}

fn format_eta(secs: u64, lang: Lang) -> String {
    if secs < 60 {
        format!("~{secs} {}", lang.tr("сек", "s"))
    } else {
        let mins = secs / 60;
        let rem = secs % 60;
        if rem == 0 {
            format!("~{mins} {}", lang.tr("мин", "m"))
        } else {
            format!(
                "~{mins} {} {rem} {}",
                lang.tr("мин", "m"),
                lang.tr("сек", "s")
            )
        }
    }
}

fn updates_page(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let width = ui.available_width();
    let version = app.about.version.clone();
    let info = app.updates.info.as_ref();
    let available = info.is_some_and(|i| i.available);
    let is_rebuild = info.is_some_and(|i| i.available && i.is_rebuild);

    // `.upd-hero`: version in Manrope 80/800 with an eyebrow and a subtitle.
    let (hero, _) = ui.allocate_exact_size(Vec2::new(width, 235.0), Sense::hover());
    ui.painter().rect(
        hero,
        CornerRadius::same(24),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let eyebrow_text = if app.updates.checking {
        lang.tr("Проверяем…", "Checking…")
    } else if is_rebuild {
        lang.tr("Доступно доп-обновление", "Additional update available")
    } else if available {
        lang.tr("Доступно обновление", "Update available")
    } else {
        lang.tr("У вас последняя версия", "You are up to date")
    };
    text_at(
        ui,
        hero.left() + 23.0,
        hero.top() + 23.0 + 12.0,
        &eyebrow_text.to_uppercase(),
        sans(10.5, 700),
        p.text_secondary,
        1.785,
    );
    // Seal.
    let seal = egui::pos2(hero.right() - 23.0 - 31.0, hero.top() + 23.0 + 31.0);
    let seal_color = if available { p.accent } else { p.green };
    let seal_luma = (0.299 * seal_color.r() as f32
        + 0.587 * seal_color.g() as f32
        + 0.114 * seal_color.b() as f32)
        / 255.0;
    let seal_ink = if seal_luma > 0.58 {
        Color32::from_rgb(0x14, 0x16, 0x15)
    } else {
        Color32::WHITE
    };
    let pts: Vec<egui::Pos2> = (0..24)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 24.0;
            let r = if k % 2 == 0 { 31.0 } else { 26.0 };
            egui::pos2(seal.x + r * a.cos(), seal.y + r * a.sin())
        })
        .collect();
    ui.painter().add(egui::Shape::convex_polygon(
        pts.clone(),
        seal_color,
        Stroke::NONE,
    ));
    ui.painter().circle_filled(seal, 26.0, seal_color);
    crate::icons::paint(
        ui,
        "settings-check",
        Rect::from_center_size(seal, Vec2::splat(28.0)),
        seal_ink,
    );
    let shown = info
        .filter(|_| available)
        .map(|i| i.latest_version.clone())
        .unwrap_or_else(|| version.clone());
    let max_ver_w = (hero.width() - 46.0).max(120.0);
    let base_ver_w = text_width(ui, &shown, display(79.6, 800), -3.58).max(1.0);
    let ver_scale = (max_ver_w / base_ver_w).clamp(0.42, 1.0);
    text_at(
        ui,
        hero.left() + 23.0,
        hero.top() + 109.0 + 40.5,
        &shown,
        display(79.6 * ver_scale, 800),
        p.text,
        -3.58 * ver_scale,
    );
    let subtitle = if is_rebuild {
        format!(
            "{} {version}",
            lang.tr("Новая сборка для", "New build available for")
        )
    } else if available {
        format!("{} {version}", lang.tr("Установлена", "Installed"))
    } else {
        format!(
            "{version} — {}",
            lang.tr("самая свежая версия", "the latest version")
        )
    };
    text_at(
        ui,
        hero.left() + 23.0,
        hero.top() + 194.0 + 8.7,
        &subtitle,
        sans(12.0, 400),
        p.text_secondary,
        0.0,
    );
    ui.add_space(16.0);

    // `.upd-cta`: 60 px pill on the primary colour, or live download progress card while downloading.
    if app.updates.downloading {
        use nimbo_desktop_core::updater::DownloadStage;
        let stage = app
            .updates
            .download_stage
            .unwrap_or(DownloadStage::Connecting);
        let downloaded = app.updates.download_bytes;
        let total = app.updates.download_total.max(
            info.and_then(|i| i.asset.as_ref())
                .map(|a| a.size)
                .unwrap_or(0),
        );
        let speed = app.updates.download_speed_bps;
        let ratio = match stage {
            DownloadStage::Verifying | DownloadStage::Ready => Some(1.0_f32),
            DownloadStage::Downloading if total > 0 => {
                Some((downloaded as f64 / total as f64).clamp(0.0, 1.0) as f32)
            }
            _ => None,
        };

        let card_h = 136.0;
        let (card, _) = ui.allocate_exact_size(Vec2::new(width, card_h), Sense::hover());
        ui.painter().rect(
            card,
            CornerRadius::same(20),
            p.surface_strong,
            Stroke::new(1.0, p.accent.gamma_multiply(0.42)),
            egui::StrokeKind::Inside,
        );

        let pad_x = 22.0;
        let inner_left = card.left() + pad_x;
        let inner_right = card.right() - pad_x;
        let inner_w = (inner_right - inner_left).max(120.0);

        let stage_title = match stage {
            DownloadStage::Connecting => {
                lang.tr("Подключаемся к серверу…", "Connecting to server…")
            }
            DownloadStage::Downloading => {
                lang.tr("Скачиваем установщик…", "Downloading installer…")
            }
            DownloadStage::Verifying => {
                lang.tr("Проверяем контрольную сумму…", "Verifying SHA-256 digest…")
            }
            DownloadStage::Ready => lang.tr("Запускаем установщик…", "Launching installer…"),
        };

        // Top row: stage title on left, percentage + Cancel button on right.
        let cancel_label = lang.tr("Отмена", "Cancel");
        let cancel_w = (text_width(ui, cancel_label, sans(12.5, 500), 0.0) + 26.0).max(74.0);
        let cancel_rect = Rect::from_min_size(
            egui::pos2(inner_right - cancel_w, card.top() + 16.0),
            Vec2::new(cancel_w, 32.0),
        );
        let can_cancel = matches!(
            stage,
            DownloadStage::Connecting | DownloadStage::Downloading
        );
        if can_cancel
            && button_at(
                ui,
                theme,
                cancel_rect,
                "upd-cancel-download",
                cancel_label,
                ButtonKind::Secondary,
                true,
            )
        {
            actions.push(Action::CancelUpdateDownload);
        }

        let pct_str = ratio.map(|r| format!("{}%", (r * 100.0).round() as u32));
        if let Some(ref pct) = pct_str {
            let pct_w = text_width(ui, pct, display(21.0, 700), -0.4);
            let pct_right = if can_cancel {
                cancel_rect.left() - 14.0
            } else {
                inner_right
            };
            text_at(
                ui,
                pct_right - pct_w,
                card.top() + 31.0,
                pct,
                display(21.0, 700),
                if stage == DownloadStage::Ready {
                    p.green
                } else {
                    p.accent
                },
                -0.4,
            );
        }

        text_at(
            ui,
            inner_left,
            card.top() + 26.0,
            stage_title,
            sans(15.0, 600),
            p.text,
            -0.2,
        );

        // Metrics subtitle: downloaded / total MB · speed · ETA (or asset name while connecting).
        let detail = match stage {
            DownloadStage::Connecting => info
                .and_then(|i| i.asset.as_ref())
                .map(|a| {
                    if a.size > 0 {
                        format!("{}  ·  {}", a.name, format_update_bytes(a.size, lang))
                    } else {
                        a.name.clone()
                    }
                })
                .unwrap_or_else(|| {
                    lang.tr("Подготовка загрузки…", "Preparing download…")
                        .to_owned()
                }),
            DownloadStage::Downloading => {
                let mut parts = Vec::new();
                if total > 0 {
                    parts.push(format!(
                        "{} / {}",
                        format_update_bytes(downloaded, lang),
                        format_update_bytes(total, lang),
                    ));
                } else if downloaded > 0 {
                    parts.push(format_update_bytes(downloaded, lang));
                }
                if speed > 0 {
                    parts.push(format!(
                        "{}/{}",
                        format_update_bytes(speed, lang),
                        lang.tr("с", "s")
                    ));
                    if total > downloaded {
                        let eta_secs = ((total - downloaded) as f64 / speed as f64).ceil() as u64;
                        parts.push(format_eta(eta_secs, lang));
                    }
                }
                if parts.is_empty() {
                    lang.tr("Получаем данные…", "Receiving data…").to_owned()
                } else {
                    parts.join("  ·  ")
                }
            }
            DownloadStage::Verifying => lang
                .tr(
                    "Сверяем SHA-256 загруженного файла перед запуском",
                    "Checking SHA-256 of the downloaded package",
                )
                .to_owned(),
            DownloadStage::Ready => lang
                .tr(
                    "Файл проверен, открываем установщик…",
                    "Verified, opening installer…",
                )
                .to_owned(),
        };
        text_at(
            ui,
            inner_left,
            card.top() + 49.0,
            &detail,
            sans(12.5, 400),
            p.text_secondary,
            0.0,
        );

        // Smooth progress track.
        let track = Rect::from_min_size(
            egui::pos2(inner_left, card.top() + 74.0),
            Vec2::new(inner_w, 10.0),
        );
        ui.painter().rect(
            track,
            CornerRadius::same(5),
            p.surface,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let time = ui.ctx().input(|i| i.time) as f32;
        if let Some(r) = ratio {
            let fill_color = if stage == DownloadStage::Ready {
                p.green
            } else {
                p.accent
            };
            let fill_w = (track.width() * r).max(if r > 0.0 { 10.0 } else { 0.0 });
            if fill_w > 0.0 {
                let fill_rect = Rect::from_min_size(
                    track.min,
                    Vec2::new(fill_w.min(track.width()), track.height()),
                );
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(5), fill_color);
                if r > 0.02 && r < 0.99 {
                    ui.painter().circle_filled(
                        egui::pos2(fill_rect.right() - 5.0, fill_rect.center().y),
                        8.0,
                        fill_color.gamma_multiply(0.32),
                    );
                }
            }
            if stage == DownloadStage::Verifying {
                // Gentle shimmer across the completed track during SHA-256 check.
                let shimmer_w = (track.width() * 0.24).clamp(48.0, 140.0);
                let phase = (time * 0.95).fract();
                let sx = track.left() - shimmer_w + phase * (track.width() + shimmer_w);
                let shimmer = Rect::from_min_size(
                    egui::pos2(sx, track.top()),
                    Vec2::new(shimmer_w, track.height()),
                )
                .intersect(track);
                if shimmer.width() > 0.0 {
                    ui.painter().rect_filled(
                        shimmer,
                        CornerRadius::same(5),
                        Color32::WHITE.gamma_multiply(0.28),
                    );
                }
                ui.ctx().request_repaint();
            }
        } else {
            // Indeterminate bar while connecting or when Content-Length is unknown.
            let bar_w = (track.width() * 0.28).clamp(56.0, 160.0);
            let phase = (time * 0.72).fract();
            let bx = track.left() - bar_w + phase * (track.width() + bar_w);
            let bar = Rect::from_min_size(
                egui::pos2(bx, track.top()),
                Vec2::new(bar_w, track.height()),
            )
            .intersect(track);
            if bar.width() > 0.0 {
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(5), p.accent);
            }
            ui.ctx().request_repaint();
        }

        // Bottom mini step indicators: 1. Загрузка · 2. Проверка SHA-256 · 3. Запуск
        let steps = [
            (
                lang.tr("Загрузка", "Download"),
                matches!(stage, DownloadStage::Verifying | DownloadStage::Ready),
                matches!(
                    stage,
                    DownloadStage::Connecting | DownloadStage::Downloading
                ),
            ),
            (
                lang.tr("Проверка SHA-256", "SHA-256 check"),
                stage == DownloadStage::Ready,
                stage == DownloadStage::Verifying,
            ),
            (
                lang.tr("Запуск установщика", "Launch installer"),
                false,
                stage == DownloadStage::Ready,
            ),
        ];
        let mut sx = inner_left;
        let sy = card.top() + 107.0;
        for (idx, (step_label, done, active)) in steps.iter().enumerate() {
            let dot_col = if *done {
                p.green
            } else if *active {
                p.accent
            } else {
                p.text_secondary.gamma_multiply(0.45)
            };
            let text_col = if *done || *active {
                p.text
            } else {
                p.text_secondary.gamma_multiply(0.65)
            };
            let font = if *active {
                sans(12.0, 600)
            } else {
                sans(12.0, 400)
            };
            let lw = text_width(ui, step_label, font.clone(), 0.0);
            if sx + 14.0 + lw > inner_right + 4.0 && idx > 0 {
                break;
            }
            ui.painter()
                .circle_filled(egui::pos2(sx + 4.0, sy), 3.2, dot_col);
            text_at(ui, sx + 13.0, sy, step_label, font, text_col, 0.0);
            sx += 13.0 + lw + 22.0;
        }
        ui.add_space(16.0);
    } else {
        let (cta, _) = ui.allocate_exact_size(Vec2::new(width, 60.0), Sense::hover());
        let busy = app.updates.checking;
        let has_downloaded = app.updates.downloaded_path.is_some();
        let asset_size = info
            .and_then(|i| i.asset.as_ref())
            .map(|a| a.size)
            .unwrap_or(0);
        let label_owned = if app.updates.checking {
            lang.tr("Проверяем…", "Checking…").to_owned()
        } else if has_downloaded {
            lang.tr("Запустить установщик", "Run installer").to_owned()
        } else if available && asset_size > 0 {
            format!(
                "{}  ·  {}",
                lang.tr("Скачать и установить", "Download and install"),
                format_update_bytes(asset_size, lang),
            )
        } else if available {
            lang.tr("Скачать и установить", "Download and install")
                .to_owned()
        } else {
            lang.tr("Проверить обновления", "Check for updates")
                .to_owned()
        };
        let label = label_owned.as_str();
        let resp = ui.interact(
            cta,
            ui.scope_id().with("upd-cta"),
            if busy { Sense::hover() } else { Sense::click() },
        );
        let base_fill = if has_downloaded { p.green } else { p.accent };
        let fill = if resp.hovered() && !busy {
            base_fill.gamma_multiply(0.92)
        } else {
            base_fill
        };
        ui.painter().rect_filled(
            cta,
            CornerRadius::same(30),
            fill.gamma_multiply(if busy { 0.6 } else { 1.0 }),
        );
        let btn_ink = if has_downloaded {
            Color32::from_rgb(0x10, 0x16, 0x12)
        } else {
            on_primary(theme)
        };
        let tw = text_width(ui, label, sans(16.0, 600), -0.16);
        let start = cta.center().x - (tw + 31.0) / 2.0;
        crate::icons::paint(
            ui,
            if has_downloaded {
                "settings-check"
            } else if available {
                "6a151fe0"
            } else {
                "1bc440cb"
            },
            Rect::from_min_size(egui::pos2(start, cta.center().y - 10.5), Vec2::splat(21.0)),
            btn_ink,
        );
        text_at(
            ui,
            start + 31.0,
            cta.center().y,
            label,
            sans(16.0, 600),
            btn_ink,
            -0.16,
        );
        if resp.hovered() && !busy {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            actions.push(if has_downloaded {
                Action::OpenDownloadedUpdate
            } else if available {
                Action::DownloadUpdate
            } else {
                Action::CheckUpdates
            });
        }
        ui.add_space(16.0);
    }

    if let Some(error) = &app.updates.error {
        let card = upd_card(ui, theme, lang.tr("Ошибка", "Error"), 6.0 + 19.0);
        text_at(
            ui,
            card.left(),
            card.top() + 6.0 + 9.5,
            error,
            sans(13.0, 400),
            p.red,
            0.0,
        );
        ui.add_space(12.0);
    }
    if !app.extras.hide_release_notes {
        if let Some(info) = info {
            let notes_raw = info.notes.clone().unwrap_or_default();
            let all_blocks = parse_desktop_release_notes(&notes_raw);
            let expand_id = ui.scope_id().with("upd-notes-expanded");
            let mut expanded: bool = ui.data(|d| d.get_temp(expand_id)).unwrap_or(false);
            let collapsed_limit = 7usize;
            let has_more = all_blocks.len() > collapsed_limit;
            let shown_blocks: Vec<ReleaseNoteBlock> = if all_blocks.is_empty() {
                vec![ReleaseNoteBlock::Paragraph(
                    lang.tr(
                        "Описание релиза пока пустое.",
                        "The release notes are empty.",
                    )
                    .to_owned(),
                )]
            } else if expanded {
                all_blocks
            } else {
                all_blocks.into_iter().take(collapsed_limit).collect()
            };

            let max_text_w = (width - 42.0).max(160.0);
            let mut measured_blocks: Vec<(ReleaseNoteBlock, std::sync::Arc<egui::Galley>, f32)> =
                Vec::with_capacity(shown_blocks.len());
            let mut content_h = 0.0_f32;
            for (idx, item) in shown_blocks.into_iter().enumerate() {
                let (top_gap, left_indent, font, col, text_ref) = match &item {
                    ReleaseNoteBlock::Heading(t) => (
                        if idx == 0 { 2.0 } else { 10.0 },
                        0.0,
                        sans(13.5, 600),
                        p.text,
                        t.as_str(),
                    ),
                    ReleaseNoteBlock::Bullet(t) => {
                        (5.0, 16.0, sans(13.0, 400), p.text_secondary, t.as_str())
                    }
                    ReleaseNoteBlock::Paragraph(t) => {
                        (4.0, 0.0, sans(13.0, 400), p.text_secondary, t.as_str())
                    }
                };
                let mut layout = job(text_ref, font, col, 0.0);
                layout.wrap.max_width = (max_text_w - left_indent).max(120.0);
                let galley = ui.painter().layout_job(layout);
                content_h += top_gap + galley.size().y;
                measured_blocks.push((item, galley, top_gap));
            }

            let show_release_btn = !info.release_url.is_empty();
            let extra_buttons_h = if has_more || show_release_btn {
                12.0 + 38.0
            } else {
                0.0
            };
            let card = upd_card(
                ui,
                theme,
                &format!("{} {}", lang.tr("Версия", "Version"), info.latest_version),
                6.0 + 26.4 + 8.0 + content_h + extra_buttons_h,
            );
            text_at(
                ui,
                card.left(),
                card.top() + 6.0 + 13.2,
                lang.tr("Что нового", "What's new"),
                display(22.0, 700),
                p.text,
                -0.484,
            );
            let mut cursor_y = card.top() + 6.0 + 26.4 + 8.0;
            for (item, galley, top_gap) in measured_blocks {
                cursor_y += top_gap;
                let gh = galley.size().y;
                match item {
                    ReleaseNoteBlock::Heading(_) => {
                        ui.painter()
                            .galley(egui::pos2(card.left(), cursor_y), galley, p.text);
                    }
                    ReleaseNoteBlock::Bullet(_) => {
                        ui.painter().circle_filled(
                            egui::pos2(card.left() + 4.0, cursor_y + 8.0),
                            2.8,
                            p.accent,
                        );
                        ui.painter().galley(
                            egui::pos2(card.left() + 16.0, cursor_y),
                            galley,
                            p.text_secondary,
                        );
                    }
                    ReleaseNoteBlock::Paragraph(_) => {
                        ui.painter().galley(
                            egui::pos2(card.left(), cursor_y),
                            galley,
                            p.text_secondary,
                        );
                    }
                }
                cursor_y += gh;
            }
            if has_more || show_release_btn {
                let mut bx = card.left();
                let by = cursor_y + 12.0;
                if has_more {
                    let toggle_label = if expanded {
                        lang.tr("Свернуть", "Show less")
                    } else {
                        lang.tr("Все изменения", "All changes")
                    };
                    let tw = button_width(ui, toggle_label);
                    let tb = Rect::from_min_size(egui::pos2(bx, by), Vec2::new(tw, 38.0));
                    if button_at(
                        ui,
                        theme,
                        tb,
                        "upd-notes-toggle",
                        toggle_label,
                        ButtonKind::Secondary,
                        true,
                    ) {
                        expanded = !expanded;
                        ui.data_mut(|d| d.insert_temp(expand_id, expanded));
                    }
                    bx += tw + 10.0;
                }
                if show_release_btn {
                    let label = lang.tr("Открыть страницу релиза", "Open release page");
                    let w = button_width(ui, label);
                    let b = Rect::from_min_size(egui::pos2(bx, by), Vec2::new(w, 38.0));
                    if button_at(
                        ui,
                        theme,
                        b,
                        "upd-release",
                        label,
                        ButtonKind::Secondary,
                        true,
                    ) {
                        actions.push(Action::OpenUrl(info.release_url.clone()));
                    }
                }
            }
            ui.add_space(12.0);
        }
    }

    // `.upd-options`
    let channel = match app.settings.channel {
        UpdateChannel::Stable => 0,
        _ => 1,
    };
    let s = &app.settings;
    let rows = [
        row(
            None,
            lang.tr("Проверять автоматически", "Check automatically"),
            lang.tr("При запуске приложения", "When the app starts"),
            Ctl::Toggle(s.check_updates),
        ),
        row(
            None,
            lang.tr("Показывать «Что нового»", "Show release notes"),
            lang.tr(
                "Список изменений и карточка релиза на этой странице",
                "Changelog and release card on this page",
            ),
            Ctl::Toggle(!app.extras.hide_release_notes),
        ),
        row(
            None,
            lang.tr("Канал обновлений", "Update channel"),
            if channel == 0 {
                lang.tr("Только стабильные сборки", "Stable builds only")
            } else {
                lang.tr("Бета и стабильные сборки", "Beta and stable builds")
            },
            Ctl::Pills(
                vec![
                    lang.tr("Стабильный", "Stable").to_owned(),
                    lang.tr("Бета", "Beta").to_owned(),
                ],
                channel,
            ),
        ),
        row(
            None,
            lang.tr("Автообновление подписок", "Auto-update subscriptions"),
            &if s.auto_update {
                format!(
                    "{} {} {}",
                    lang.tr("Каждые", "Every"),
                    s.update_interval_hours,
                    lang.tr("ч", "h")
                )
            } else {
                String::new()
            },
            Ctl::Toggle(s.auto_update),
        ),
    ];
    let width_inner = width - 42.0 + 24.0;
    let measured = measure_rows(ui, theme, width_inner, &rows);
    let body = upd_card(
        ui,
        theme,
        lang.tr("Параметры", "Options"),
        rows_height(&measured),
    );
    let event = paint_rows(
        ui,
        theme,
        "updates",
        egui::pos2(body.left() - 12.0, body.top()),
        width_inner,
        &rows,
        &measured,
    );
    match event {
        Some(RowEvent::Toggle(0, on)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::CheckUpdates(on)))
        }
        Some(RowEvent::Toggle(1, on)) => {
            app.extras.hide_release_notes = !on;
        }
        Some(RowEvent::Choice(2, i)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::Channel(if i == 0 {
                UpdateChannel::Stable
            } else {
                UpdateChannel::Beta
            })))
        }
        Some(RowEvent::Toggle(3, on)) => {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoUpdate(on)))
        }
        _ => {}
    }
    if s.auto_update {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(lang.tr("Интервал", "Interval"))
                    .font(sans(12.0, 400))
                    .color(p.text_secondary),
            );
            let mut hours = s.update_interval_hours as f64;
            if ui
                .add(
                    egui::Slider::new(&mut hours, 1.0..=48.0)
                        .integer()
                        .suffix(format!(" {}", lang.tr("ч", "h"))),
                )
                .changed()
            {
                actions.push(Action::PatchPreferences(PrefsPatch::UpdateInterval(
                    hours.round() as u32,
                )));
            }
        });
    }
    ui.add_space(16.0);
    let channel_name = if channel == 0 {
        lang.tr("Стабильный", "Stable")
    } else {
        lang.tr("Бета", "Beta")
    };
    let foot = format!(
        "{} {version} · {channel_name}",
        lang.tr("Установлена", "Installed")
    );
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
    let w = text_width(ui, &foot, sans(11.0, 400), 0.0);
    text_at(
        ui,
        r.center().x - w / 2.0,
        r.center().y,
        &foot,
        sans(11.0, 400),
        p.text_secondary,
        0.0,
    );
    if let Some(asset) = info.and_then(|i| i.asset.as_ref()) {
        let size = asset.size as f64 / (1024.0 * 1024.0);
        let line = format!("{} · {size:.1} {}", asset.name, lang.tr("МБ", "MB"));
        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 19.0), Sense::hover());
        let w = text_width(ui, &line, sans(11.0, 400), 0.0);
        text_at(
            ui,
            r.center().x - w / 2.0,
            r.center().y + 1.5,
            &line,
            sans(11.0, 400),
            p.text_secondary,
            0.0,
        );
    }
    if let Some(path) = &app.updates.downloaded_path {
        let line = format!(
            "{} {path}",
            lang.tr("Установщик открыт:", "Installer opened:")
        );
        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 19.0), Sense::hover());
        let w = text_width(ui, &line, sans(11.0, 400), 0.0);
        text_at(
            ui,
            r.center().x - w / 2.0,
            r.center().y + 1.5,
            &line,
            sans(11.0, 400),
            p.text_secondary,
            0.0,
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Ok,
    Warn,
    Bad,
    Idle,
}

/// `--net-*` status colours of `network-check.css`.
fn tone_color(theme: &Theme, tone: Tone) -> Color32 {
    match (tone, theme.dark) {
        (Tone::Ok, true) => Color32::from_rgb(0x7f, 0xd6, 0xa4),
        (Tone::Ok, false) => Color32::from_rgb(0x2f, 0x8a, 0x5a),
        (Tone::Warn, true) => Color32::from_rgb(0xf2, 0xb3, 0x5b),
        (Tone::Warn, false) => Color32::from_rgb(0xb5, 0x76, 0x1c),
        (Tone::Bad, true) => Color32::from_rgb(0xef, 0x7b, 0x72),
        (Tone::Bad, false) => Color32::from_rgb(0xc4, 0x47, 0x3d),
        (Tone::Idle, _) => theme.palette.text_secondary,
    }
}

/// `.network-eyebrow` / `.secondary-eyebrow`: 10/650 caps, letter spacing 0.14em.
fn eyebrow(ui: &Ui, x: f32, cy: f32, text: &str, color: Color32) -> f32 {
    text_at(ui, x, cy, &text.to_uppercase(), sans(10.0, 650), color, 1.4)
}

/// `.network-dot`: 9 px; `busy` pulses like `network-pulse`.
fn net_dot(ui: &Ui, center: egui::Pos2, color: Color32, busy: bool) {
    let color = if busy {
        let t = ui.input(|i| i.time) as f32;
        ui.ctx().request_repaint();
        color.gamma_multiply(0.65 + 0.35 * (t * std::f32::consts::TAU / 1.1).cos())
    } else {
        color
    };
    ui.painter().circle_filled(center, 4.5, color);
}

#[derive(Clone, Copy, PartialEq)]
enum NetTool {
    Check,
    Ping,
    Speed,
}

/// React `/network-check`: secondary header, tool tabs, hero card, groups.
fn network_check_page(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let p = &theme.palette;
    let lang = app.lang;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let left = ui.cursor().left();
    let top = ui.cursor().top();
    let width = ui.available_width();

    // Like React (`useEffect` on mount): check once when the page opens.
    let opened_id = network_opened_id();
    let opened = ui.data(|d| d.get_temp::<bool>(opened_id).unwrap_or(false));
    if !opened {
        ui.data_mut(|d| d.insert_temp(opened_id, true));
        if !app.network_check.ran && !app.network_check.running {
            actions.push(Action::RunNetworkCheck);
        }
    }

    let tool_id = egui::Id::unique("nimbo.networkCheck.tool");
    let tool = match ui.data_mut(|d| *d.get_persisted_mut_or(tool_id, 0u8)) {
        1 => NetTool::Ping,
        2 => NetTool::Speed,
        _ => NetTool::Check,
    };

    ui.allocate_exact_size(Vec2::new(width, 70.0), Sense::hover());
    // `.network-tabs`: surface, radius 16, padding 4, gap 4; tabs 40 px, 13/600.
    let tabs = [
        (NetTool::Check, lang.tr("Проверка", "Check")),
        (NetTool::Ping, lang.tr("Пинг", "Ping")),
        (NetTool::Speed, lang.tr("Скорость", "Speed")),
    ];
    let widths: Vec<f32> = tabs
        .iter()
        .map(|(_, label)| text_width(ui, label, sans(13.0, 600), 0.0) + 36.0)
        .collect();
    let strip_w = (10.0 + widths.iter().sum::<f32>() + 4.0 * (tabs.len() - 1) as f32).min(width);
    let strip = Rect::from_min_size(egui::pos2(left, top), Vec2::new(strip_w, 50.0));
    ui.painter().rect(
        strip,
        CornerRadius::same(16),
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let mut x = strip.left() + 5.0;
    for (index, (key, label)) in tabs.iter().enumerate() {
        let w = if strip_w < 10.0 + widths.iter().sum::<f32>() + 8.0 {
            (strip_w - 10.0 - 4.0 * (tabs.len() - 1) as f32) / tabs.len() as f32
        } else {
            widths[index]
        };
        let rect = Rect::from_min_size(egui::pos2(x, strip.top() + 5.0), Vec2::new(w, 40.0));
        x += w + 4.0;
        let active = *key == tool;
        let response = ui
            .interact(
                rect,
                ui.scope_id().with(("network-tab", index)),
                Sense::click(),
            )
            .on_hover_text(*label);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, *key == tool, *label)
        });
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), p.accent);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), p.surface_strong);
        }
        let tw = text_width(ui, label, sans(13.0, 600), 0.0);
        let color = if active { on_primary(&theme) } else { p.text };
        text_at(
            ui,
            rect.center().x - tw / 2.0,
            rect.center().y,
            label,
            sans(13.0, 600),
            color,
            0.0,
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            ui.data_mut(|d| d.insert_persisted(tool_id, index as u8));
        }
    }

    match tool {
        NetTool::Check => check_pane(ui, app, actions, left, width),
        NetTool::Ping => ping_pane(ui, app, actions, left, width),
        NetTool::Speed => speed_pane(ui, app, actions, left, width),
    }
}

/// `.network-hero`: surface card, radius 18, padding 28, gap 14. Returns the
/// rect of the foot row (44 px) so callers can draw actions into it.
/// One arc per checked host. The inner number is computed from the same
/// completed report as the list below, never from a running probe.
fn availability_dial(
    ui: &Ui,
    theme: &Theme,
    center: egui::Pos2,
    items: &[crate::model::NetworkCheckItemRow],
) {
    let paint = ui.painter();
    let p = theme.palette;
    let tau = std::f32::consts::TAU;
    let step = tau / items.len() as f32;
    paint.circle_filled(center, 41., p.control);
    let ok = items.iter().filter(|item| item.available).count();
    for (index, item) in items.iter().enumerate() {
        let start = step * index as f32 - tau / 4.;
        let gap = 0.045_f32.min(step * 0.15);
        let segments = (step * 24.).ceil() as usize;
        let points = (0..=segments)
            .map(|i| {
                let angle = start + gap + (step - gap * 2.) * i as f32 / segments as f32;
                center + Vec2::angled(angle) * 49.
            })
            .collect();
        let ink = if item.available { p.green } else { p.red };
        paint.add(egui::Shape::line(points, Stroke::new(6., ink)));
    }
    paint.text(
        center,
        egui::Align2::CENTER_CENTER,
        format!("{:.0}%", 100. * ok as f32 / items.len() as f32),
        sans(20., 700),
        p.text,
    );
}

struct Hero<'a> {
    availability: &'a [crate::model::NetworkCheckItemRow],
    eyebrow: &'a str,
    title: &'a str,
    detail: &'a str,
    tone: Tone,
    busy: bool,
    /// Extra content height between the detail and the bottom padding (gap included).
    extra: f32,
}

fn hero(ui: &mut Ui, theme: &Theme, left: f32, width: f32, hero: &Hero) -> Rect {
    let p = &theme.palette;
    let top = ui.cursor().top();
    let pad = if width < 520.0 { 22.0 } else { 29.0 };
    let show_dial = width >= 500. && !hero.availability.is_empty();
    let inner_w = (width - pad * 2.0 - if show_dial { 130. } else { 0. }).max(120.0);
    let detail_galley = if hero.detail.is_empty() {
        None
    } else {
        let mut layout = job(hero.detail, sans(13.0, 400), p.text_secondary, 0.0);
        layout.wrap.max_width = inner_w;
        Some(ui.painter().layout_job(layout))
    };
    let detail_height = detail_galley
        .as_ref()
        .map_or(0.0, |g| 14.0 + g.size().y.max(21.0));
    let height = 2.0 + 28.0 + 15.0 + 14.0 + 44.0 + detail_height + hero.extra + 28.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    if show_dial {
        availability_dial(
            ui,
            theme,
            egui::pos2(rect.right() - pad - 56., rect.top() + 80.),
            hero.availability,
        );
    }
    let x = left + pad;
    let y = top + 29.0;
    net_dot(
        ui,
        egui::pos2(x + 4.5, y + 7.5),
        tone_color(theme, hero.tone),
        hero.busy,
    );
    eyebrow(ui, x + 17.0, y + 7.5, hero.eyebrow, p.text_secondary);
    let base_size = if width < 520.0 { 28.0 } else { 36.0 };
    let title_w = text_width(ui, hero.title, display(base_size, 650), 0.0);
    let title_size = (base_size * (inner_w / title_w.max(1.0)).min(1.0)).max(15.0);
    text_clipped(
        ui,
        x,
        y + 15.0 + 14.0 + 22.0,
        inner_w,
        hero.title,
        display(title_size, 650),
        p.text,
    );
    let mut bottom = y + 15.0 + 14.0 + 44.0;
    if let Some(g) = detail_galley {
        let gh = g.size().y.max(21.0);
        ui.painter()
            .galley(egui::pos2(x, bottom + 14.0), g, p.text_secondary);
        bottom += 14.0 + gh;
    }
    Rect::from_min_max(
        egui::pos2(x, bottom + 14.0),
        egui::pos2(rect.right() - pad, rect.bottom() - 29.0),
    )
}

fn check_pane(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, left: f32, width: f32) {
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let check = &app.network_check;
    let busy = check.running;
    let report = check.ran && check.error.is_none();
    let items = &check.items;
    let ok = items.iter().filter(|i| i.available).count();
    let has = |group: &str| items.iter().any(|i| i.group == group && i.available);
    let counts = if lang.is_ru() {
        format!("Доступно {ok} из {} адресов", items.len())
    } else {
        format!("{ok} of {} hosts reachable", items.len())
    };
    let (title, detail, tone): (String, String, Tone) = if busy {
        (
            lang.tr("Проверяем…", "Checking…").into(),
            lang.tr("Опрашиваем контрольные адреса", "Probing reference hosts")
                .into(),
            Tone::Idle,
        )
    } else if let Some(error) = &check.error {
        (
            lang.tr("Не удалось проверить", "Check failed").into(),
            error.clone(),
            Tone::Bad,
        )
    } else if !check.ran {
        (
            lang.tr("Не проверено", "Not checked").into(),
            String::new(),
            Tone::Idle,
        )
    } else if ok == 0 {
        (
            lang.tr("Нет интернета", "No internet").into(),
            lang.tr(
                "Ни один контрольный адрес не ответил.",
                "No reference host answered.",
            )
            .into(),
            Tone::Bad,
        )
    } else if has("international") && has("local") && ok as f32 / items.len() as f32 >= 0.7 {
        (
            lang.tr("Сеть в норме", "Network is fine").into(),
            counts,
            Tone::Ok,
        )
    } else if !has("international") && has("local") {
        (
            lang.tr("Белые списки", "Allowlist only").into(),
            lang.tr(
                "Открываются только локальные сайты — похоже на ограничение по белому списку.",
                "Only local sites open — looks like an allowlist restriction.",
            )
            .into(),
            Tone::Warn,
        )
    } else {
        (
            lang.tr("Ограниченный доступ", "Limited access").into(),
            counts,
            Tone::Warn,
        )
    };

    let narrow_foot = width < 550.0 && report && !busy;
    let stacked = width < 360.0 && report && !busy;
    let foot = hero(
        ui,
        theme,
        left,
        width,
        &Hero {
            availability: if report && !busy { items } else { &[] },
            eyebrow: lang.tr("Состояние сети", "Network status"),
            title: &title,
            detail: &detail,
            tone,
            busy,
            extra: if stacked {
                140.0
            } else if narrow_foot {
                88.0
            } else {
                58.0
            },
        },
    );
    let buttons_top = if narrow_foot {
        foot.bottom() - 44.0
    } else {
        foot.top()
    };
    if report && !busy {
        let route = if check.via_proxy {
            lang.tr("Через прокси Nimbo", "Through Nimbo proxy")
        } else {
            lang.tr("Через системный маршрут", "Through the system route")
        };
        text_at(
            ui,
            foot.left(),
            if narrow_foot {
                foot.top() + 10.0
            } else {
                foot.center().y
            },
            route,
            sans(12.0, 400),
            p.text_secondary,
            0.0,
        );
    }
    let run_label = if busy {
        lang.tr("Проверяем…", "Checking…")
    } else if report {
        lang.tr("Проверить снова", "Check again")
    } else {
        lang.tr("Проверить", "Check")
    };
    let run_width = if stacked {
        foot.width()
    } else {
        button_width(ui, run_label)
    };
    let run = Rect::from_min_size(
        egui::pos2(foot.right() - run_width, buttons_top),
        Vec2::new(run_width, 44.0),
    );
    if button_at(
        ui,
        theme,
        run,
        "network-run",
        run_label,
        ButtonKind::Primary,
        !busy,
    ) {
        actions.push(Action::RunNetworkCheck);
    }
    if report && !busy {
        let copied_id = ui.scope_id().with("network-copied");
        let now = ui.input(|i| i.time);
        let copied = ui
            .data(|d| d.get_temp::<f64>(copied_id))
            .is_some_and(|at| now - at < 1.6);
        let label = if copied {
            ui.ctx().request_repaint();
            lang.tr("Скопировано", "Copied")
        } else {
            lang.tr("Скопировать отчёт", "Copy report")
        };
        let copy_width = button_width(ui, label);
        let copy = Rect::from_min_size(
            if stacked {
                egui::pos2(foot.left(), buttons_top - 52.0)
            } else {
                egui::pos2(run.left() - 8.0 - copy_width, buttons_top)
            },
            Vec2::new(if stacked { foot.width() } else { copy_width }, 44.0),
        );
        if button_at(
            ui,
            theme,
            copy,
            "network-copy",
            label,
            ButtonKind::Secondary,
            true,
        ) {
            let mut lines = vec![
                format!("Nimbo — {}", lang.tr("проверка сети", "network check")),
                title.clone(),
            ];
            lines.extend(items.iter().map(|i| {
                format!(
                    "{} {}: {}",
                    if i.available { "✓" } else { "✗" },
                    i.id,
                    match (i.available, i.elapsed_ms) {
                        (true, Some(ms)) => format!("{ms} ms"),
                        _ => i.detail.clone(),
                    }
                )
            }));
            actions.push(Action::Copy(lines.join("\n")));
            ui.data_mut(|d| d.insert_temp(copied_id, now));
        }
    }

    // `.network-groups`: 2 columns (>= 720 px), 1 column below; cards padding 20/22, rows 38 px.
    let groups = [
        ("international", lang.tr("Международные", "International")),
        ("local", lang.tr("Локальные", "Local")),
        ("telemetry", lang.tr("Статистика", "Analytics")),
        ("infra", lang.tr("Инфраструктура", "Infrastructure")),
    ];
    let cols = if width < 720.0 { 1 } else { 2 };
    let column = if cols == 1 {
        width
    } else {
        (width - 16.0) / 2.0
    };
    ui.add_space(24.0);
    for pair in groups.chunks(cols) {
        let rows: Vec<Vec<&crate::model::NetworkCheckItemRow>> = pair
            .iter()
            .map(|(key, _)| items.iter().filter(|i| i.group == *key).collect())
            .collect();
        let body = |n: usize| if n == 0 { 18.85 } else { 38.0 * n as f32 };
        let height =
            2.0 + 40.0 + 14.5 + 12.0 + rows.iter().map(|r| body(r.len())).fold(0.0, f32::max);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        for (col, ((_, label), list)) in pair.iter().zip(&rows).enumerate() {
            let card = Rect::from_min_size(
                egui::pos2(left + col as f32 * (column + 16.0), row_rect.top()),
                Vec2::new(column, height),
            );
            ui.painter().rect(
                card,
                CornerRadius::same(18),
                p.surface,
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            let x = card.left() + 23.0;
            let right = card.right() - 23.0;
            eyebrow(ui, x, card.top() + 21.0 + 7.25, label, p.text_secondary);
            let ul = card.top() + 21.0 + 14.5 + 12.0;
            if list.is_empty() {
                text_at(
                    ui,
                    x,
                    ul + 9.4,
                    if busy { "…" } else { "—" },
                    sans(13.0, 400),
                    p.text_secondary,
                    0.0,
                );
            }
            for (index, item) in list.iter().enumerate() {
                let row_top = ul + 38.0 * index as f32;
                if index > 0 {
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            egui::pos2(x, row_top),
                            egui::pos2(right, row_top + 1.0),
                        ),
                        CornerRadius::ZERO,
                        p.border,
                    );
                }
                let cy = row_top + 19.5;
                let tone = if item.available { Tone::Ok } else { Tone::Bad };
                net_dot(ui, egui::pos2(x + 4.5, cy), tone_color(theme, tone), false);
                let value = match (item.available, item.elapsed_ms) {
                    (true, Some(ms)) => format!("{ms} {}", lang.tr("мс", "ms")),
                    _ => item.detail.clone(),
                };
                let value_width =
                    text_right(ui, right, cy, &value, sans(12.0, 400), p.text_secondary);
                text_clipped(
                    ui,
                    x + 19.0,
                    cy,
                    right - value_width - 10.0 - x - 19.0,
                    &item.id,
                    sans(13.0, 400),
                    p.text,
                );
            }
        }
        ui.add_space(16.0);
    }
    ui.add_space(8.0);
    let note_top = ui.cursor().top();
    let note = paragraph(
        ui,
        egui::pos2(left, note_top),
        width,
        lang.tr(
            "Это доступность контрольных адресов на этом компьютере. Проверка не доказывает доступность всех приложений или отсутствие блокировки на другом маршруте.",
            "This is the reachability of reference hosts on this computer. It does not prove every app works or that another route is unblocked.",
        ),
        13.0,
        21.45,
        p.text_secondary,
    );
    ui.allocate_exact_size(Vec2::new(width, note + 32.0), Sense::hover());
}

fn ping_pane(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, left: f32, width: f32) {
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let ping = &app.extras.net_ping;
    let busy = ping.running;
    let received: Vec<u64> = ping.samples.iter().flatten().copied().collect();
    let has_report = !ping.samples.is_empty();
    let avg = (!received.is_empty())
        .then(|| (received.iter().sum::<u64>() as f64 / received.len() as f64).round() as u64);
    let jitter = (received.len() > 1).then(|| {
        let sum: u64 = received.windows(2).map(|w| w[0].abs_diff(w[1])).sum();
        (sum as f64 / (received.len() - 1) as f64).round() as u64
    });
    let loss = has_report.then(|| {
        let lost = ping.samples.len() - received.len();
        ((lost * 100) as f64 / ping.samples.len() as f64).round() as u64
    });
    let tone = if busy || !has_report {
        if ping.error.is_some() {
            Tone::Bad
        } else {
            Tone::Idle
        }
    } else if avg.is_none() || loss.unwrap_or(0) > 20 || avg.unwrap_or(0) > 300 {
        Tone::Bad
    } else if loss.unwrap_or(0) > 0 || avg.unwrap_or(0) > 120 {
        Tone::Warn
    } else {
        Tone::Ok
    };
    let hero_title = if busy {
        lang.tr("Измеряем…", "Measuring…").to_owned()
    } else if let Some(avg) = avg {
        format!("{avg} {}", lang.tr("мс", "ms"))
    } else if has_report {
        lang.tr("Нет ответа", "No response").to_owned()
    } else {
        "—".to_owned()
    };
    let hero_detail = if let Some(err) = &ping.error {
        err.clone()
    } else if has_report {
        format!(
            "{} · {} {} {} {}",
            ping.host,
            received.len(),
            lang.tr("из", "of"),
            ping.samples.len(),
            lang.tr("ответов", "replies")
        )
    } else {
        lang.tr(
            "Время TCP-рукопожатия с адресом через текущий маршрут.",
            "TCP handshake time to the host through the current route.",
        )
        .to_owned()
    };
    let stats_h = 66.0;
    let foot = hero(
        ui,
        theme,
        left,
        width,
        &Hero {
            availability: &[],
            eyebrow: lang.tr("Задержка · TCP 443", "Latency · TCP 443"),
            title: &hero_title,
            detail: &hero_detail,
            tone,
            busy,
            extra: if has_report { 14.0 + stats_h } else { 0.0 },
        },
    );
    if has_report {
        let min_val = received
            .iter()
            .min()
            .map_or_else(|| "—".to_owned(), |v| v.to_string());
        let jitter_val = jitter.map_or_else(|| "—".to_owned(), |v| v.to_string());
        let loss_val = loss.map_or_else(|| "—".to_owned(), |v| v.to_string());
        let cols = [
            (lang.tr("Мин", "Min"), min_val, lang.tr("мс", "ms")),
            (
                lang.tr("Джиттер", "Jitter"),
                jitter_val,
                lang.tr("мс", "ms"),
            ),
            (lang.tr("Потери", "Loss"), loss_val, "%"),
        ];
        let col_w = (foot.width() - 20.0) / 3.0;
        for (i, (label, val, unit)) in cols.iter().enumerate() {
            let r = Rect::from_min_size(
                egui::pos2(foot.left() + i as f32 * (col_w + 10.0), foot.top()),
                Vec2::new(col_w, stats_h),
            );
            ui.painter()
                .rect_filled(r, CornerRadius::same(16), p.surface_strong);
            text_at(
                ui,
                r.left() + 14.0,
                r.top() + 20.0,
                &label.to_uppercase(),
                sans(10.0, 650),
                p.text_secondary,
                1.2,
            );
            let w = text_at(
                ui,
                r.left() + 14.0,
                r.top() + 45.0,
                val,
                sans(20.0, 650),
                p.text,
                0.0,
            );
            text_at(
                ui,
                r.left() + 14.0 + w + 4.0,
                r.top() + 47.0,
                unit,
                sans(12.0, 500),
                p.text_secondary,
                0.0,
            );
        }
    }

    ui.add_space(24.0);
    // `.network-ping-form`: padding 22, gap 10 inside the form.
    let target_id = egui::Id::unique("nimbo.networkCheck.pingTarget");
    let mut target = ui.data_mut(|d| {
        d.get_persisted_mut_or_insert_with(target_id, || "google.com".to_owned())
            .clone()
    });
    let chips = ["google.com", "ya.ru", "1.1.1.1", "8.8.8.8", "telegram.org"];
    let chip_font = FontId::new(13.0, egui::FontFamily::Monospace);
    let inner_w = width - 46.0;
    let mut chip_rows = 1usize;
    {
        let mut cx = 0.0;
        for host in chips {
            let w = text_width(ui, host, chip_font.clone(), 0.0) + 30.0;
            if cx + w > inner_w && cx > 0.0 {
                chip_rows += 1;
                cx = 0.0;
            }
            cx += w + 8.0;
        }
    }
    let chips_h = 38.0 * chip_rows as f32 + 8.0 * (chip_rows - 1) as f32;
    let samples_h = if has_report {
        16.0 + 36.0 * ping.samples.len() as f32
    } else {
        0.0
    };
    let height = 2.0 + 22.0 + 15.0 + 10.0 + 44.0 + 10.0 + 15.0 + 10.0 + chips_h + samples_h + 22.0;
    let (card, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect(
        card,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let x = card.left() + 23.0;
    let right = card.right() - 23.0;
    let mut y = card.top() + 23.0;
    eyebrow(ui, x, y + 7.5, lang.tr("Адрес", "Host"), p.text_secondary);
    y += 25.0;
    let run_label = if busy {
        lang.tr("Измеряем…", "Measuring…")
    } else {
        lang.tr("Запустить", "Run")
    };
    let run_width = button_width(ui, run_label);
    let input = Rect::from_min_max(
        egui::pos2(x, y),
        egui::pos2((right - run_width - 8.0).max(x + 80.0), y + 44.0),
    );
    ui.painter().rect(
        input,
        CornerRadius::same(12),
        p.surface_strong,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let response = ui.put(
        input.shrink2(Vec2::new(15.0, 1.0)),
        egui::TextEdit::singleline(&mut target)
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .font(sans(14.0, 400))
            .text_color(p.text)
            .align(egui::Align2::LEFT_CENTER)
            .hint_text(
                RichText::new(lang.tr("Домен или IP-адрес", "Domain or IP address"))
                    .font(sans(14.0, 400))
                    .color(p.text_secondary),
            ),
    );
    if response.changed() {
        ui.data_mut(|d| d.insert_persisted(target_id, target.clone()));
    }
    let submitted = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let run = Rect::from_min_size(egui::pos2(right - run_width, y), Vec2::new(run_width, 44.0));
    let can_run = !busy && !target.trim().is_empty();
    if button_at(
        ui,
        theme,
        run,
        "ping-run",
        run_label,
        ButtonKind::Primary,
        can_run,
    ) || (submitted && can_run)
    {
        actions.push(Action::NetworkPing(target.trim().to_owned()));
    }
    y += 54.0;
    eyebrow(
        ui,
        x,
        y + 7.5,
        lang.tr("Быстрый выбор", "Quick pick"),
        p.text_secondary,
    );
    y += 25.0;
    let mut chip_x = x;
    let mut chip_y = y;
    for (idx, host) in chips.iter().enumerate() {
        let w = text_width(ui, host, chip_font.clone(), 0.0) + 30.0;
        if chip_x + w > right && chip_x > x {
            chip_x = x;
            chip_y += 46.0;
        }
        let chip = Rect::from_min_size(egui::pos2(chip_x, chip_y), Vec2::new(w, 38.0));
        chip_x += w + 8.0;
        let pressed = target.trim() == *host;
        let resp = ui.interact(
            chip,
            ui.scope_id().with(("ping-chip", idx)),
            if busy { Sense::hover() } else { Sense::click() },
        );
        ui.painter().rect(
            chip,
            CornerRadius::same(12),
            if pressed || resp.hovered() {
                p.surface_strong
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(1.0, if pressed { p.text_secondary } else { p.border }),
            egui::StrokeKind::Inside,
        );
        text_at(
            ui,
            chip.left() + 15.0,
            chip.center().y,
            host,
            chip_font.clone(),
            if pressed || resp.hovered() {
                p.text
            } else {
                p.text.gamma_multiply(0.72)
            },
            0.0,
        );
        if !busy && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if !busy && resp.clicked() {
            target = (*host).to_owned();
            ui.data_mut(|d| d.insert_persisted(target_id, target.clone()));
            actions.push(Action::NetworkPing((*host).to_owned()));
        }
    }
    if has_report {
        let mut sy = chip_y + 38.0 + 16.0;
        for (i, sample) in ping.samples.iter().enumerate() {
            if i > 0 {
                ui.painter().rect_filled(
                    Rect::from_min_max(egui::pos2(x, sy), egui::pos2(right, sy + 1.0)),
                    CornerRadius::ZERO,
                    p.border,
                );
            }
            let cy = sy + 18.0;
            text_at(
                ui,
                x,
                cy,
                &format!("#{}", i + 1),
                chip_font.clone(),
                p.text_secondary,
                0.0,
            );
            let val = match sample {
                Some(ms) => format!("{ms} {}", lang.tr("мс", "ms")),
                None => lang.tr("нет ответа", "no reply").to_owned(),
            };
            let color = if sample.is_some() {
                p.text
            } else {
                tone_color(theme, Tone::Bad)
            };
            text_right(ui, right, cy, &val, sans(13.0, 500), color);
            sy += 36.0;
        }
    }
    ui.add_space(32.0);
}

/// `SpeedPane` of React wired to `Action::NetworkSpeed` / `NetworkSpeedStop`.
fn speed_pane(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, left: f32, width: f32) {
    let theme = &app.theme;
    let p = &theme.palette;
    let lang = app.lang;
    let speed = &app.extras.net_speed;
    let running = speed.running;
    let headline = if speed.stage == "upload" {
        speed.upload_mbps
    } else {
        speed.download_mbps.or(speed.upload_mbps)
    };
    let tone = if speed.error.is_some() {
        Tone::Bad
    } else if speed.stage != "done" {
        Tone::Idle
    } else {
        match speed.download_mbps {
            Some(d) if d >= 20.0 => Tone::Ok,
            Some(d) if d >= 5.0 => Tone::Warn,
            Some(_) => Tone::Bad,
            None => Tone::Idle,
        }
    };
    let eyebrow_label = match speed.stage.as_str() {
        "latency" => lang.tr("Пинг", "Latency"),
        "download" => lang.tr("Загрузка", "Download"),
        "upload" => lang.tr("Отдача", "Upload"),
        "done" => lang.tr("Готово", "Done"),
        _ if speed.error.is_some() => lang.tr("Ошибка", "Error"),
        _ => lang.tr("Скорость", "Speed"),
    };
    let hero_title = if let Some(v) = headline {
        format!("{v:.1} {}", lang.tr("Мбит/с", "Mbit/s"))
    } else if running {
        lang.tr("Измеряем…", "Measuring…").to_owned()
    } else {
        "—".to_owned()
    };
    let hero_detail = if let Some(err) = &speed.error {
        err.as_str()
    } else if speed.stage.is_empty() {
        lang.tr(
            "Загрузка и отдача через текущий маршрут, включая VPN.",
            "Download and upload through the current route, VPN included.",
        )
    } else {
        ""
    };
    // Gauge (≈ 320×176 + scale 16) + gap + stats (≈ 66) + gap + actions (44).
    let gauge_w = 320.0_f32.min((width - 58.0).max(180.0));
    let gauge_arc_h = gauge_w * 110.0 / 200.0;
    let gauge_h = gauge_arc_h + 16.0;
    let stats_h = 66.0;
    let extra = 14.0 + gauge_h + 14.0 + stats_h + 14.0 + 44.0;
    let foot = hero(
        ui,
        theme,
        left,
        width,
        &Hero {
            availability: &[],
            eyebrow: eyebrow_label,
            title: &hero_title,
            detail: hero_detail,
            tone,
            busy: running,
            extra,
        },
    );
    // Gauge: half ring, stroke 12, track = --color-card, fill = accent.
    let val = headline.unwrap_or(0.0);
    let max_scale = [50.0_f64, 100.0, 250.0, 500.0, 1000.0]
        .into_iter()
        .find(|m| val <= m * 0.9)
        .unwrap_or(1000.0);
    let share = (val / max_scale).clamp(0.0, 1.0) as f32;
    let gauge = Rect::from_min_size(
        egui::pos2(foot.center().x - gauge_w / 2.0, foot.top()),
        Vec2::new(gauge_w, gauge_arc_h),
    );
    let scale = gauge_w / 200.0;
    let center = egui::pos2(gauge.left() + 100.0 * scale, gauge.top() + 100.0 * scale);
    let radius = 80.0 * scale;
    let points: Vec<egui::Pos2> = (0..=64)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 64.0);
            egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    ui.painter().add(egui::Shape::line(
        points,
        Stroke::new(12.0 * scale, p.surface_strong),
    ));
    if share > 0.005 {
        let steps = ((64.0 * share).ceil() as usize).max(2);
        let fill_pts: Vec<egui::Pos2> = (0..=steps)
            .map(|i| {
                let frac = (i as f32 / steps as f32) * share;
                let a = std::f32::consts::PI * (1.0 + frac);
                egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            fill_pts,
            Stroke::new(12.0 * scale, p.accent),
        ));
    }
    let max_label = format!("{}", max_scale as u32);
    for (cx, label) in [
        (gauge.left() + 6.0, "0"),
        (gauge.right() - 6.0, max_label.as_str()),
    ] {
        let w = text_width(ui, label, sans(11.0, 400), 0.0);
        let x = if label == "0" { cx } else { cx - w };
        text_at(
            ui,
            x,
            gauge.bottom() + 8.0,
            label,
            sans(11.0, 400),
            p.text_secondary,
            0.0,
        );
    }
    // `.network-stats`: 3 columns, gap 10, cards radius 16 on --color-card.
    let stats_top = gauge.bottom() + 16.0 + 14.0;
    let col = (foot.width() - 20.0) / 3.0;
    let down_str = speed
        .download_mbps
        .map_or_else(|| "—".to_owned(), |v| format!("{v:.1}"));
    let up_str = speed
        .upload_mbps
        .map_or_else(|| "—".to_owned(), |v| format!("{v:.1}"));
    let lat_str = speed
        .latency_ms
        .map_or_else(|| "—".to_owned(), |v| format!("{}", v.round() as u64));
    let stats = [
        (
            lang.tr("Загрузка", "Download"),
            down_str,
            lang.tr("Мбит/с", "Mbit/s"),
        ),
        (
            lang.tr("Отдача", "Upload"),
            up_str,
            lang.tr("Мбит/с", "Mbit/s"),
        ),
        (lang.tr("Пинг", "Latency"), lat_str, lang.tr("мс", "ms")),
    ];
    for (i, (label, val, unit)) in stats.iter().enumerate() {
        let r = Rect::from_min_size(
            egui::pos2(foot.left() + i as f32 * (col + 10.0), stats_top),
            Vec2::new(col, stats_h),
        );
        ui.painter()
            .rect_filled(r, CornerRadius::same(16), p.surface_strong);
        text_at(
            ui,
            r.left() + 14.0,
            r.top() + 14.0 + 7.0,
            &label.to_uppercase(),
            sans(10.0, 650),
            p.text_secondary,
            1.2,
        );
        let val_font = sans(if width < 480.0 { 18.0 } else { 22.0 }, 650);
        let w = text_at(
            ui,
            r.left() + 14.0,
            r.top() + 14.0 + 14.5 + 6.0 + 14.0,
            val,
            val_font,
            p.text,
            0.0,
        );
        text_at(
            ui,
            r.left() + 14.0 + w + 4.0,
            r.top() + 14.0 + 14.5 + 6.0 + 16.0,
            unit,
            sans(11.5, 500),
            p.text_secondary,
            0.0,
        );
    }
    let label = if running {
        lang.tr("Остановить", "Stop")
    } else if speed.stage.is_empty() {
        lang.tr("Начать тест", "Start test")
    } else {
        lang.tr("Повторить", "Run again")
    };
    let w = button_width(ui, label);
    let start = Rect::from_min_size(
        egui::pos2(foot.right() - w, foot.bottom() - 44.0),
        Vec2::new(w, 44.0),
    );
    if button_at(
        ui,
        theme,
        start,
        "speed-start",
        label,
        if running {
            ButtonKind::Secondary
        } else {
            ButtonKind::Primary
        },
        true,
    ) {
        actions.push(if running {
            Action::NetworkSpeedStop
        } else {
            Action::NetworkSpeed
        });
    }
    ui.add_space(24.0);
    let top = ui.cursor().top();
    let h = paragraph(
        ui,
        egui::pos2(left, top),
        width,
        lang.tr(
            "Тест расходует около 33 МБ (25 МБ загрузки и 8 МБ отдачи) через speed.cloudflare.com.",
            "The test uses about 33 MB (25 MB down, 8 MB up) via speed.cloudflare.com.",
        ),
        13.0,
        21.45,
        p.text_secondary,
    );
    ui.allocate_exact_size(Vec2::new(width, h + 32.0), Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::{parse_desktop_release_notes, ReleaseNoteBlock};

    #[test]
    fn desktop_release_notes_strip_markdown_html_and_mobile_sections() {
        let raw = r#"
<p align="center"><img src="icon.png" width="96" /></p>

# Nimbo 1.4.0 Beta 1

Крупная бета-версия 1.4.

## Превью обновлений

| A | B |
|---|---|
| <img> | <img> |

<sub>Нажмите на скриншот</sub>

---

## Интерактивная карта мира

- Новый режим **Карта / 3D-шар** в `Настройки → Виджеты`.

<!-- nimbo:desktop:start -->
## Windows и Linux (Desktop)
- **Нативный Rust/egui-клиент** без WebView.
<!-- nimbo:desktop:end -->

<!-- nimbo:android:start -->
## Android
- Код версии Android: **22**.
<!-- nimbo:android:end -->
"#;
        let blocks = parse_desktop_release_notes(raw);
        assert!(
            !blocks.iter().any(|b| match b {
                ReleaseNoteBlock::Heading(t)
                | ReleaseNoteBlock::Bullet(t)
                | ReleaseNoteBlock::Paragraph(t) =>
                    t.contains('#')
                        || t.contains("**")
                        || t.contains("Превью обновлений")
                        || t.contains("Код версии Android")
                        || t.contains('<'),
            }),
            "unexpected raw markdown/html or android block in: {blocks:?}"
        );
        assert!(blocks.contains(&ReleaseNoteBlock::Bullet(
            "Новый режим Карта / 3D-шар в Настройки → Виджеты.".into()
        )));
        assert!(blocks.contains(&ReleaseNoteBlock::Bullet(
            "Нативный Rust/egui-клиент без WebView.".into()
        )));
    }
}
