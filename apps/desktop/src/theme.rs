//! Design tokens for the native shell.
//!
//! The New Year pack is the same `themes/new-year.json` used by Android, iOS and
//! the React desktop shell; see `docs/themes.md` for the role mapping.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use nimbo_desktop_core::state::{DisplayFont, ThemeMode};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color32,
    pub background_deep: Color32,
    pub surface: Color32,
    pub surface_strong: Color32,
    pub control: Color32,
    pub soft: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_ice: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
}

impl Palette {
    /// Text color that stays readable on top of `background`.
    ///
    /// Picks dark ink or white by whichever gives the higher contrast ratio,
    /// so fills like the light blue accent or the green connected state keep
    /// their labels legible in both themes.
    pub fn on(&self, background: Color32) -> Color32 {
        let lum = luminance(background);
        let on_ink = (lum + 0.05) / 0.05;
        let on_white = 1.05 / (lum + 0.05);
        if on_ink >= on_white {
            Color32::from_rgb(12, 14, 20)
        } else {
            Color32::WHITE
        }
    }

    pub fn on_accent(&self) -> Color32 {
        self.on(self.accent)
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub dark: bool,
    pub seasonal: bool,
    pub palette: Palette,
    pub gradient: [Color32; 3],
    pub garland: Color32,
    pub garland_ice: Color32,
    pub snow: Color32,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeOptions {
    pub mode: ThemeMode,
    pub seasonal: bool,
    pub accent: Option<Color32>,
    pub system_dark: bool,
}

pub fn resolve(options: ThemeOptions) -> Theme {
    let dark = match options.mode {
        ThemeMode::Dark | ThemeMode::Black => true,
        ThemeMode::Light => false,
        ThemeMode::System => options.system_dark,
    };
    let black = matches!(options.mode, ThemeMode::Black);

    if options.seasonal {
        let pack = new_year_pack();
        let roles = if dark { &pack.dark } else { &pack.light };
        let mut palette = roles.palette();
        if let Some(accent) = options.accent {
            palette.accent = accent;
        }
        if black {
            palette.background = Color32::BLACK;
            palette.background_deep = Color32::BLACK;
        }
        let gradient = if black {
            [Color32::BLACK; 3]
        } else if dark {
            pack.gradient.dark.clone().map(parse_or)
        } else {
            pack.gradient.light.clone().map(parse_or)
        };
        let garland = if dark {
            parse_or(pack.decoration.garland.clone())
        } else {
            palette.amber
        };
        let garland_ice = if dark {
            parse_or(pack.decoration.garland_ice.clone())
        } else {
            palette.accent_ice
        };
        let snow = if dark {
            parse_or(pack.decoration.snow.clone())
        } else {
            palette.accent_ice
        };
        return Theme {
            dark,
            seasonal: true,
            palette,
            gradient,
            garland,
            garland_ice,
            snow,
        };
    }

    let mut palette = if dark {
        dark_palette()
    } else {
        light_palette()
    };
    if black {
        palette.background = Color32::BLACK;
        palette.background_deep = Color32::BLACK;
        palette.surface = Color32::from_rgb(10, 10, 12);
        palette.surface_strong = Color32::from_rgb(16, 16, 20);
        palette.control = Color32::from_rgb(22, 22, 27);
        palette.soft = Color32::from_rgb(28, 28, 34);
        palette.border = Color32::from_rgb(44, 44, 52);
    }
    if let Some(accent) = options.accent {
        palette.accent = accent;
    }
    Theme {
        dark,
        seasonal: false,
        gradient: if dark {
            [
                palette.background,
                Color32::from_rgb(18, 22, 36),
                palette.background_deep,
            ]
        } else {
            [
                palette.background,
                Color32::from_rgb(240, 246, 255),
                palette.background_deep,
            ]
        },
        garland: palette.accent,
        garland_ice: palette.accent_ice,
        snow: Color32::from_rgb(232, 242, 255),
        palette,
    }
}

/// Signal style tokens of the React shell (`apps/ui`, `--color-*` with ui_style=signal).
pub fn dark_palette() -> Palette {
    Palette {
        background: Color32::from_rgb(0x12, 0x12, 0x12),
        background_deep: Color32::from_rgb(0x12, 0x12, 0x12),
        surface: Color32::from_rgb(0x1c, 0x1c, 0x1c),
        surface_strong: Color32::from_rgb(0x26, 0x26, 0x26),
        control: Color32::from_rgb(0x26, 0x26, 0x26),
        soft: Color32::from_rgb(0x2e, 0x2e, 0x2e),
        border: Color32::from_rgb(0x30, 0x30, 0x30),
        text: Color32::from_rgb(0xf1, 0xf1, 0xf1),
        text_secondary: Color32::from_rgb(0xa0, 0xa0, 0xa0),
        accent: SIGNAL_ACCENT_DARK,
        accent_ice: Color32::from_rgb(0xe3, 0xe1, 0xef),
        green: Color32::from_rgb(108, 224, 166),
        amber: Color32::from_rgb(244, 206, 122),
        red: Color32::from_rgb(255, 157, 163),
    }
}

pub fn light_palette() -> Palette {
    Palette {
        background: Color32::from_rgb(0xf5, 0xf4, 0xf1),
        background_deep: Color32::from_rgb(0xf5, 0xf4, 0xf1),
        surface: Color32::from_rgb(0xff, 0xff, 0xff),
        surface_strong: Color32::from_rgb(0xef, 0xef, 0xec),
        control: Color32::from_rgb(0xef, 0xef, 0xec),
        soft: Color32::from_rgb(0xe6, 0xe6, 0xe2),
        border: Color32::from_rgb(0xde, 0xde, 0xdb),
        text: Color32::from_rgb(0x20, 0x20, 0x20),
        text_secondary: Color32::from_rgb(0x67, 0x67, 0x67),
        accent: SIGNAL_ACCENT_LIGHT,
        accent_ice: Color32::from_rgb(0x67, 0x67, 0x67),
        green: Color32::from_rgb(23, 107, 71),
        amber: Color32::from_rgb(122, 82, 0),
        red: Color32::from_rgb(179, 38, 30),
    }
}

/// `--color-border-strong` of the Signal style (or tinted seasonal border).
pub fn border_strong(theme: &Theme) -> Color32 {
    if theme.seasonal {
        let p = &theme.palette;
        let mix =
            |a: u8, b: u8| -> u8 { (f32::from(a) * 0.84 + f32::from(b) * 0.16).round() as u8 };
        Color32::from_rgb(
            mix(p.surface_strong.r(), p.text.r()),
            mix(p.surface_strong.g(), p.text.g()),
            mix(p.surface_strong.b(), p.text.b()),
        )
    } else if theme.dark {
        Color32::from_rgb(0x45, 0x45, 0x45)
    } else {
        Color32::from_rgb(0xb9, 0xb9, 0xb5)
    }
}

/// Preview gradient & bulb colours for the Settings seasonal card.
pub fn new_year_preview(dark: bool) -> ([Color32; 3], Color32, Color32) {
    let pack = new_year_pack();
    if dark {
        (
            pack.gradient.dark.clone().map(parse_or),
            parse_or(pack.decoration.garland.clone()),
            parse_or(pack.decoration.garland_ice.clone()),
        )
    } else {
        (
            pack.gradient.light.clone().map(parse_or),
            parse_or(pack.light.amber.clone()),
            parse_or(pack.light.accent_ice.clone()),
        )
    }
}

/// React keeps the Signal accent until the user picks a colour of their own.
pub const SIGNAL_ACCENT_DARK: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);
pub const SIGNAL_ACCENT_LIGHT: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
/// `DEFAULT_ACCENT_COLOR` of the React shell: an untouched preset.
pub const DEFAULT_ACCENT_HEX: &str = "#75a7ff";

pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let palette = &theme.palette;
    let kind = if theme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(if theme.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let mut style = (*ctx.style_of(kind)).clone();
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.surface;
    visuals.window_fill = palette.surface_strong;
    visuals.faint_bg_color = palette.soft;
    visuals.extreme_bg_color = palette.background_deep;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = CornerRadius::same(18);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.override_text_color = Some(palette.text);
    visuals.hyperlink_color = palette.accent_ice;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_accent());
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.noninteractive.bg_fill = palette.surface_strong;
    visuals.widgets.noninteractive.weak_bg_fill = palette.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.weak_bg_fill = palette.control;
    visuals.widgets.inactive.bg_fill = palette.control;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_secondary);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.hovered.weak_bg_fill = palette.soft;
    visuals.widgets.hovered.bg_fill = palette.soft;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.weak_bg_fill = palette.soft;
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.on_accent());
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    style.visuals = visuals;
    style.interaction.tooltip_delay = 0.18;
    style.interaction.show_tooltips_only_when_still = false;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style.spacing.interact_size.y = 36.0;
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(28.0, display_family()),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        ),
        (egui::TextStyle::Button, egui::FontId::new(13.0, golos(500))),
        (
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style_of(kind, style);
}

static ACTIVE_DISPLAY_FONT: AtomicU8 = AtomicU8::new(0);

pub fn set_display_font(font: DisplayFont) {
    let code = match font {
        DisplayFont::Unbounded => 0,
        DisplayFont::Manrope => 1,
        DisplayFont::Golos => 2,
    };
    ACTIVE_DISPLAY_FONT.store(code, Ordering::Relaxed);
}

pub fn active_display_font() -> DisplayFont {
    match ACTIVE_DISPLAY_FONT.load(Ordering::Relaxed) {
        1 => DisplayFont::Manrope,
        2 => DisplayFont::Golos,
        _ => DisplayFont::Unbounded,
    }
}

pub fn display_family() -> egui::FontFamily {
    match active_display_font() {
        DisplayFont::Unbounded => unbounded(700),
        DisplayFont::Manrope => manrope(700),
        DisplayFont::Golos => golos(700),
    }
}

const GOLOS: [(u16, &[u8]); 4] = [
    (400, include_bytes!("../../ui/src/assets/fonts/font-1.ttf")),
    (500, include_bytes!("../../ui/src/assets/fonts/font-2.ttf")),
    (600, include_bytes!("../../ui/src/assets/fonts/font-3.ttf")),
    (700, include_bytes!("../../ui/src/assets/fonts/font-4.ttf")),
];
const MANROPE: [(u16, &[u8]); 5] = [
    (400, include_bytes!("../../ui/src/assets/fonts/font-5.ttf")),
    (500, include_bytes!("../../ui/src/assets/fonts/font-6.ttf")),
    (600, include_bytes!("../../ui/src/assets/fonts/font-7.ttf")),
    (700, include_bytes!("../../ui/src/assets/fonts/font-8.ttf")),
    (800, include_bytes!("../../ui/src/assets/fonts/font-9.ttf")),
];
const UNBOUNDED: [(u16, &[u8]); 5] = [
    (
        400,
        include_bytes!("../../../app/src/main/res/font/unbounded_normal.ttf"),
    ),
    (
        500,
        include_bytes!("../../../app/src/main/res/font/unbounded_medium.ttf"),
    ),
    (
        600,
        include_bytes!("../../ui/src/assets/fonts/unbounded-600.ttf"),
    ),
    (
        700,
        include_bytes!("../../../app/src/main/res/font/unbounded_bold.ttf"),
    ),
    (
        800,
        include_bytes!("../../ui/src/assets/fonts/unbounded-800.ttf"),
    ),
];

/// CSS font matching (as the React shell gets it from the browser): for a
/// requested weight above 500 take the nearest heavier face, otherwise the
/// nearest lighter one; fall back to the other direction.
fn css_weight(available: &[u16], wanted: u16) -> u16 {
    let heavier = available.iter().copied().filter(|w| *w >= wanted).min();
    let lighter = available.iter().copied().filter(|w| *w <= wanted).max();
    if wanted > 500 {
        heavier.or(lighter).unwrap_or(400)
    } else {
        lighter.or(heavier).unwrap_or(400)
    }
}

/// `"Golos Text"` at a CSS weight (`--font-sans` of the React shell).
pub fn golos(weight: u16) -> egui::FontFamily {
    let w = css_weight(&GOLOS.map(|(w, _)| w), weight);
    egui::FontFamily::Name(format!("golos-{w}").into())
}

/// `Manrope` at a CSS weight (headings, brand, big numbers in the React shell).
pub fn manrope(weight: u16) -> egui::FontFamily {
    let w = css_weight(&MANROPE.map(|(w, _)| w), weight);
    egui::FontFamily::Name(format!("manrope-{w}").into())
}

/// `Unbounded` at a CSS weight (bold geometric display font).
pub fn unbounded(weight: u16) -> egui::FontFamily {
    let w = css_weight(&UNBOUNDED.map(|(w, _)| w), weight);
    egui::FontFamily::Name(format!("unbounded-{w}").into())
}

/// Golos Text at `size` px and CSS `weight`.
pub fn sans(size: f32, weight: u16) -> egui::FontId {
    egui::FontId::new(size, golos(weight))
}

/// Active display font (`Unbounded` by default, switchable to `Manrope` / `Golos`)
/// at `size` px and CSS `weight`.
pub fn display(size: f32, weight: u16) -> egui::FontId {
    let family = match active_display_font() {
        DisplayFont::Unbounded => unbounded(weight),
        DisplayFont::Manrope => manrope(weight),
        DisplayFont::Golos => golos(weight),
    };
    egui::FontId::new(size, family)
}

pub fn install_fonts(ctx: &egui::Context) {
    // SVG icons (crate::icons) are decoded by the egui_extras loaders.
    egui_extras::install_image_loaders(ctx);
    let mut fonts = egui::FontDefinitions::default();
    let fallbacks = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (prefix, faces) in [
        ("golos", &GOLOS[..]),
        ("manrope", &MANROPE[..]),
        ("unbounded", &UNBOUNDED[..]),
    ] {
        for (weight, bytes) in faces {
            let name = format!("{prefix}-{weight}");
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_static(bytes).into());
            // Emoji/symbol fallbacks of egui stay behind the face, like the browser's.
            let mut chain = vec![name.clone()];
            chain.extend(fallbacks.iter().cloned());
            fonts
                .families
                .insert(egui::FontFamily::Name(name.into()), chain);
        }
    }
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "golos-400".into());
    // Older call sites: "display" = Manrope 700, "display-medium" = Manrope 500.
    for (alias, face) in [
        ("display", "manrope-700"),
        ("display-medium", "manrope-500"),
    ] {
        let mut chain = vec![face.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts
            .families
            .insert(egui::FontFamily::Name(alias.into()), chain);
    }
    install_system_fonts(&mut fonts);
    ctx.set_fonts(fonts);
}

/// Faces the browser substitutes on Windows for fonts the React shell names but
/// does not bundle: `Azeret Mono` → Cascadia Mono (`--font-mono`), and
/// `Inter` / `Chivo` (`--font-display`) → Segoe UI. Without them (other OS)
/// the families fall back to egui's monospace / Golos.
fn install_system_fonts(fonts: &mut egui::FontDefinitions) {
    let dir = std::env::var_os("WINDIR")
        .map(|dir| std::path::PathBuf::from(dir).join("Fonts"))
        .unwrap_or_default();
    let read = |file: &str| std::fs::read(dir.join(file)).ok();
    if let Some(bytes) = read("CascadiaMono.ttf") {
        fonts.font_data.insert(
            "cascadia-mono".into(),
            egui::FontData::from_owned(bytes).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "cascadia-mono".into());
    }
    for (weight, file, fallback) in [
        (300, "segoeuisl.ttf", "golos-400"),
        (400, "segoeui.ttf", "golos-400"),
        (600, "seguisb.ttf", "golos-600"),
        (700, "segoeuib.ttf", "golos-700"),
    ] {
        let name = format!("segoe-{weight}");
        let mut chain = Vec::new();
        if let Some(bytes) = read(file) {
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(bytes).into());
            chain.push(name.clone());
        }
        chain.push(fallback.to_owned());
        fonts
            .families
            .insert(egui::FontFamily::Name(name.into()), chain);
    }
}

/// `--font-display` / `Inter` of the React shell as the browser renders it on
/// Windows (Segoe UI), at a CSS weight.
#[allow(dead_code)]
pub fn system(size: f32, weight: u16) -> egui::FontId {
    let w = css_weight(&[300, 400, 600, 700], weight);
    egui::FontId::new(size, egui::FontFamily::Name(format!("segoe-{w}").into()))
}

pub fn parse_hex(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn parse_or(value: String) -> Color32 {
    parse_hex(&value).unwrap_or(Color32::GRAY)
}

fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// December 1 through January 15 inclusive.
pub fn is_new_year_season(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && (1..=15).contains(&day))
}

/// UTC month/day from the Unix epoch, using the civil-from-days algorithm.
pub fn utc_month_day(epoch_millis: u64) -> (u32, u32) {
    let days = (epoch_millis / 86_400_000) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let _ = y;
    (month as u32, day as u32)
}

pub fn seasonal_hint_visible(now_millis: u64, seasonal: bool, dismissed: bool) -> bool {
    if seasonal || dismissed {
        return false;
    }
    let (month, day) = utc_month_day(now_millis);
    is_new_year_season(month, day)
}

#[derive(Debug, Deserialize)]
struct NewYearPack {
    dark: Roles,
    light: Roles,
    gradient: Gradients,
    decoration: Decoration,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Roles {
    background: String,
    background_deep: String,
    surface: String,
    surface_strong: String,
    control: String,
    soft: String,
    border: String,
    text: String,
    text_secondary: String,
    accent: String,
    accent_ice: String,
    green: String,
    amber: String,
    red: String,
}

impl Roles {
    fn palette(&self) -> Palette {
        Palette {
            background: parse_or(self.background.clone()),
            background_deep: parse_or(self.background_deep.clone()),
            surface: parse_or(self.surface.clone()),
            surface_strong: parse_or(self.surface_strong.clone()),
            control: parse_or(self.control.clone()),
            soft: parse_or(self.soft.clone()),
            border: parse_or(self.border.clone()),
            text: parse_or(self.text.clone()),
            text_secondary: parse_or(self.text_secondary.clone()),
            accent: parse_or(self.accent.clone()),
            accent_ice: parse_or(self.accent_ice.clone()),
            green: parse_or(self.green.clone()),
            amber: parse_or(self.amber.clone()),
            red: parse_or(self.red.clone()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Gradients {
    dark: [String; 3],
    light: [String; 3],
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decoration {
    garland: String,
    garland_ice: String,
    snow: String,
}

fn new_year_pack() -> &'static NewYearPack {
    static PACK: OnceLock<NewYearPack> = OnceLock::new();
    PACK.get_or_init(|| {
        serde_json::from_str(include_str!("../../../themes/new-year.json"))
            .expect("themes/new-year.json is valid")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_year_season_is_december_and_early_january() {
        assert!(is_new_year_season(12, 1));
        assert!(is_new_year_season(12, 31));
        assert!(is_new_year_season(1, 1));
        assert!(is_new_year_season(1, 15));
        assert!(!is_new_year_season(1, 16));
        assert!(!is_new_year_season(11, 30));
        assert!(!is_new_year_season(2, 1));
    }

    #[test]
    fn utc_month_day_matches_known_epochs() {
        assert_eq!(utc_month_day(0), (1, 1));
        // 2026-11-30T00:00:00Z
        assert_eq!(utc_month_day(1_796_006_400_000), (11, 30));
        // 2026-12-01T00:00:00Z
        assert_eq!(utc_month_day(1_796_092_800_000), (12, 1));
        // leap day 2028-02-29T12:00:00Z
        assert_eq!(utc_month_day(1_835_464_800_000), (2, 29));
    }

    #[test]
    fn hint_appears_only_outside_the_pack_and_only_in_season() {
        assert!(seasonal_hint_visible(1_796_092_800_000, false, false));
        assert!(!seasonal_hint_visible(1_796_092_800_000, true, false));
        assert!(!seasonal_hint_visible(1_796_092_800_000, false, true));
        assert!(!seasonal_hint_visible(1_779_000_000_000, false, false));
    }

    #[test]
    fn seasonal_pack_keeps_wcag_contrast_for_body_text() {
        for dark in [true, false] {
            let theme = resolve(ThemeOptions {
                mode: if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
                seasonal: true,
                accent: None,
                system_dark: dark,
            });
            let contrast = contrast_ratio(theme.palette.text, theme.palette.surface);
            assert!(contrast >= 4.5, "text/surface contrast {contrast}");
            let secondary = contrast_ratio(theme.palette.text_secondary, theme.palette.surface);
            assert!(secondary >= 4.5, "secondary/surface contrast {secondary}");
        }
    }

    #[test]
    fn new_year_pack_overrides_black_but_keeps_canvas_black() {
        let theme = resolve(ThemeOptions {
            mode: ThemeMode::Black,
            seasonal: true,
            accent: None,
            system_dark: true,
        });
        assert_eq!(theme.palette.background, Color32::BLACK);
        assert_eq!(theme.gradient, [Color32::BLACK; 3]);
        assert!(theme.seasonal);
    }

    #[test]
    fn light_new_year_uses_contrasting_decoration_colors() {
        let light = resolve(ThemeOptions {
            mode: ThemeMode::Light,
            seasonal: true,
            accent: None,
            system_dark: false,
        });
        assert_eq!(light.snow, light.palette.accent_ice);
        assert_eq!(light.garland, light.palette.amber);
        assert_eq!(light.garland_ice, light.palette.accent_ice);
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
        (light + 0.05) / (dark + 0.05)
    }
}
