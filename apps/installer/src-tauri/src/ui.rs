//! Pure-Rust installer and uninstaller GUI (`eframe`/`egui`), matching Nimbo's design.

use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::payload::{
    choose_install_dir, install_nimbo, open_nimbo, probe_installation, probe_uninstallation,
    read_app_theme, repair_install_permissions, uninstall_nimbo, AppTheme, InstallOptions,
    InstallResult, InstallerProbe, ProgressEvent, ProgressSink, UninstallOptions, UninstallResult,
    UninstallerProbe,
};

const GOLOS: [(u16, &[u8]); 4] = [
    (
        400,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-1.ttf"
        )),
    ),
    (
        500,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-2.ttf"
        )),
    ),
    (
        600,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-3.ttf"
        )),
    ),
    (
        700,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-4.ttf"
        )),
    ),
];

const MANROPE: [(u16, &[u8]); 5] = [
    (
        400,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-5.ttf"
        )),
    ),
    (
        500,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-6.ttf"
        )),
    ),
    (
        600,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-7.ttf"
        )),
    ),
    (
        700,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-8.ttf"
        )),
    ),
    (
        800,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/font-9.ttf"
        )),
    ),
];

const UNBOUNDED: [(u16, &[u8]); 5] = [
    (
        400,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/src/main/res/font/unbounded_normal.ttf"
        )),
    ),
    (
        500,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/src/main/res/font/unbounded_medium.ttf"
        )),
    ),
    (
        600,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/unbounded-600.ttf"
        )),
    ),
    (
        700,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/src/main/res/font/unbounded_bold.ttf"
        )),
    ),
    (
        800,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/unbounded-800.ttf"
        )),
    ),
];

const ICON_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/icons/128x128.png"
));
const CLOUD_SVG_RAW: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../desktop/assets/icons/c7486d6a.svg"
));

const DEFAULT_WINDOW_W: f32 = 820.0;
const DEFAULT_WINDOW_H: f32 = 620.0;
const MIN_WINDOW_W: f32 = 380.0;
const MIN_WINDOW_H: f32 = 360.0;
const MAX_STAGE_W: f32 = 880.0;
const MAX_STAGE_H: f32 = 680.0;

pub(crate) fn fit_window_to_monitor(monitor_size: Vec2) -> Vec2 {
    if !monitor_size.x.is_finite()
        || !monitor_size.y.is_finite()
        || monitor_size.x <= 0.0
        || monitor_size.y <= 0.0
    {
        return Vec2::new(DEFAULT_WINDOW_W, DEFAULT_WINDOW_H);
    }
    let avail_w = (monitor_size.x - 48.0).max(MIN_WINDOW_W);
    // Reserve space for the OS taskbar (~48 pt), native titlebar (~32 pt), and breathing room.
    let avail_h = (monitor_size.y - 96.0).max(MIN_WINDOW_H);
    Vec2::new(
        DEFAULT_WINDOW_W.min(avail_w).round(),
        DEFAULT_WINDOW_H.min(avail_h).round(),
    )
}

pub fn run(uninstall_mode: bool, _single_instance: crate::SingleInstanceGuard) -> ! {
    let title = if uninstall_mode {
        "Nimbo — Удаление"
    } else {
        "Nimbo — Установка"
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([DEFAULT_WINDOW_W, DEFAULT_WINDOW_H])
            .with_min_inner_size([MIN_WINDOW_W, MIN_WINDOW_H])
            .with_resizable(true)
            .with_maximize_button(true)
            .with_decorations(true)
            .with_icon(Arc::new(decode_app_icon())),
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    if let Err(error) = eframe::run_native(
        "Nimbo Setup",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new(uninstall_mode, cc.egui_ctx.clone())))
        }),
    ) {
        eprintln!("failed to run Nimbo Setup UI: {error}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

fn decode_app_icon() -> egui::IconData {
    let decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    if let Ok(mut reader) = decoder.read_info() {
        let mut buffer = vec![0; reader.output_buffer_size()];
        if let Ok(info) = reader.next_frame(&mut buffer) {
            let rgba = match info.color_type {
                png::ColorType::Rgba => Some(buffer[..info.buffer_size()].to_vec()),
                png::ColorType::Rgb => Some(
                    buffer[..info.buffer_size()]
                        .chunks_exact(3)
                        .flat_map(|p| [p[0], p[1], p[2], 255])
                        .collect(),
                ),
                _ => None,
            };
            if let Some(rgba) = rgba {
                return egui::IconData {
                    rgba,
                    width: info.width,
                    height: info.height,
                };
            }
        }
    }
    egui::IconData {
        rgba: vec![232, 232, 232, 255],
        width: 1,
        height: 1,
    }
}

fn install_fonts(ctx: &egui::Context) {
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
    ctx.set_fonts(fonts);
}

fn sans(size: f32, weight: u16) -> FontId {
    let avail = [400u16, 500, 600, 700];
    let picked = if weight > 500 {
        avail.iter().copied().filter(|w| *w >= weight).min()
    } else {
        avail.iter().copied().filter(|w| *w <= weight).max()
    }
    .unwrap_or(400);
    FontId::new(
        size,
        egui::FontFamily::Name(format!("golos-{picked}").into()),
    )
}

fn display(size: f32, weight: u16) -> FontId {
    let avail = [400u16, 500, 600, 700, 800];
    let picked = if weight > 500 {
        avail.iter().copied().filter(|w| *w >= weight).min()
    } else {
        avail.iter().copied().filter(|w| *w <= weight).max()
    }
    .unwrap_or(700);
    let prefix = if size >= 15.0 { "unbounded" } else { "manrope" };
    FontId::new(
        size,
        egui::FontFamily::Name(format!("{prefix}-{picked}").into()),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepState {
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: String,
    pub state: StepState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Idle,
    Busy,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetupPalette {
    pub dark: bool,
    pub seasonal: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_elev: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub garland_gold: Color32,
    pub garland_ice: Color32,
}

impl SetupPalette {
    pub fn from_app_theme(theme: &AppTheme, system_dark: bool) -> Self {
        let mode = match theme.theme_mode.as_deref() {
            Some("light") => "light",
            Some("black") => "black",
            Some("dark") => "dark",
            Some("system") => {
                if system_dark {
                    "dark"
                } else {
                    "light"
                }
            }
            _ => "dark",
        };
        let seasonal = theme.seasonal_theme.as_deref() == Some("new_year");
        let custom_accent = theme
            .accent_color
            .as_deref()
            .filter(|s| !s.eq_ignore_ascii_case("#75a7ff"))
            .and_then(parse_hex);

        if seasonal {
            if mode == "light" {
                let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0xb0, 0x25, 0x2c));
                return Self {
                    dark: false,
                    seasonal: true,
                    bg: Color32::from_rgb(0xf9, 0xf6, 0xf0),
                    surface: Color32::WHITE,
                    surface_elev: Color32::from_rgb(0xf2, 0xec, 0xe0),
                    border: Color32::from_rgb(0xdc, 0xd2, 0xc3),
                    border_strong: Color32::from_rgb(0xb8, 0xab, 0x98),
                    text: Color32::from_rgb(0x1a, 0x17, 0x14),
                    muted: Color32::from_rgb(0x57, 0x4f, 0x46),
                    primary,
                    on_primary: contrast_ink(primary),
                    success: Color32::from_rgb(0x14, 0x66, 0x42),
                    danger: Color32::from_rgb(0xb0, 0x25, 0x2c),
                    garland_gold: Color32::from_rgb(0xf2, 0xc9, 0x6b),
                    garland_ice: Color32::from_rgb(0xb0, 0x25, 0x2c),
                };
            }
            let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0xf2, 0xc9, 0x6b));
            let black = mode == "black";
            return Self {
                dark: true,
                seasonal: true,
                bg: if black {
                    Color32::BLACK
                } else {
                    Color32::from_rgb(0x0b, 0x0e, 0x0d)
                },
                surface: if black {
                    Color32::from_rgb(0x0e, 0x12, 0x10)
                } else {
                    Color32::from_rgb(0x13, 0x18, 0x16)
                },
                surface_elev: if black {
                    Color32::from_rgb(0x15, 0x1b, 0x18)
                } else {
                    Color32::from_rgb(0x1a, 0x21, 0x1e)
                },
                border: Color32::from_rgb(0x28, 0x34, 0x2f),
                border_strong: Color32::from_rgb(0x3c, 0x4d, 0x45),
                text: Color32::from_rgb(0xf8, 0xf5, 0xee),
                muted: Color32::from_rgb(0xa8, 0xb3, 0xac),
                primary,
                on_primary: contrast_ink(primary),
                success: Color32::from_rgb(0x5e, 0xe0, 0x9b),
                danger: Color32::from_rgb(0xff, 0x73, 0x78),
                garland_gold: Color32::from_rgb(0xf2, 0xc9, 0x6b),
                garland_ice: Color32::from_rgb(0xe5, 0x48, 0x4d),
            };
        }

        if mode == "light" {
            let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0x18, 0x18, 0x18));
            return Self {
                dark: false,
                seasonal: false,
                bg: Color32::from_rgb(0xf6, 0xf5, 0xf2),
                surface: Color32::WHITE,
                surface_elev: Color32::from_rgb(0xf0, 0xef, 0xeb),
                border: Color32::from_rgb(0xe0, 0xdf, 0xdb),
                border_strong: Color32::from_rgb(0xc2, 0xc1, 0xbc),
                text: Color32::from_rgb(0x18, 0x18, 0x18),
                muted: Color32::from_rgb(0x64, 0x64, 0x64),
                primary,
                on_primary: contrast_ink(primary),
                success: Color32::from_rgb(0x17, 0x6b, 0x47),
                danger: Color32::from_rgb(0xc0, 0x28, 0x24),
                garland_gold: Color32::TRANSPARENT,
                garland_ice: Color32::TRANSPARENT,
            };
        }

        let black = mode == "black";
        let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0xef, 0xef, 0xef));
        Self {
            dark: true,
            seasonal: false,
            bg: if black {
                Color32::from_rgb(0x05, 0x05, 0x07)
            } else {
                Color32::from_rgb(0x10, 0x10, 0x11)
            },
            surface: if black {
                Color32::from_rgb(0x0c, 0x0d, 0x10)
            } else {
                Color32::from_rgb(0x18, 0x18, 0x1a)
            },
            surface_elev: if black {
                Color32::from_rgb(0x14, 0x15, 0x1a)
            } else {
                Color32::from_rgb(0x22, 0x22, 0x25)
            },
            border: if black {
                Color32::from_rgb(0x22, 0x24, 0x2c)
            } else {
                Color32::from_rgb(0x2c, 0x2c, 0x30)
            },
            border_strong: Color32::from_rgb(0x42, 0x42, 0x48),
            text: Color32::from_rgb(0xf4, 0xf4, 0xf5),
            muted: Color32::from_rgb(0x9a, 0x9a, 0xa2),
            primary,
            on_primary: contrast_ink(primary),
            success: Color32::from_rgb(0x5d, 0xd9, 0xa1),
            danger: Color32::from_rgb(0xff, 0x73, 0x78),
            garland_gold: Color32::TRANSPARENT,
            garland_ice: Color32::TRANSPARENT,
        }
    }
}

fn parse_hex(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn contrast_ink(bg: Color32) -> Color32 {
    let channel = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * channel(bg.r()) + 0.7152 * channel(bg.g()) + 0.0722 * channel(bg.b());
    if lum > 0.179 {
        Color32::from_rgb(0x12, 0x12, 0x12)
    } else {
        Color32::WHITE
    }
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub(crate) fn install_steps(platform: &str) -> Vec<Step> {
    if platform == "linux" {
        vec![
            Step {
                id: "prepare",
                title: "Подготовка",
                detail: "Проверка окружения".into(),
                state: StepState::Queued,
            },
            Step {
                id: "files",
                title: "Файлы",
                detail: "Nimbo и ресурсы".into(),
                state: StepState::Queued,
            },
            Step {
                id: "helper",
                title: "Хелпер",
                detail: "Служба TUN".into(),
                state: StepState::Queued,
            },
            Step {
                id: "integrate",
                title: "Интеграция",
                detail: "desktop entry и nimbo://".into(),
                state: StepState::Queued,
            },
            Step {
                id: "shortcuts",
                title: "Ярлыки",
                detail: "Меню приложений и рабочий стол".into(),
                state: StepState::Queued,
            },
            Step {
                id: "registry",
                title: "Финиш",
                detail: "Проверка установки".into(),
                state: StepState::Queued,
            },
        ]
    } else {
        vec![
            Step {
                id: "prepare",
                title: "Подготовка",
                detail: "Проверка окружения".into(),
                state: StepState::Queued,
            },
            Step {
                id: "files",
                title: "Файлы",
                detail: "Nimbo.exe и компоненты".into(),
                state: StepState::Queued,
            },
            Step {
                id: "tun",
                title: "TUN",
                detail: "Сетевые зависимости".into(),
                state: StepState::Queued,
            },
            Step {
                id: "service",
                title: "Хелпер",
                detail: "Системный сервис".into(),
                state: StepState::Queued,
            },
            Step {
                id: "shortcuts",
                title: "Ярлыки",
                detail: "Меню Пуск и рабочий стол".into(),
                state: StepState::Queued,
            },
            Step {
                id: "registry",
                title: "Система",
                detail: "Удаление и протокол nimbo://".into(),
                state: StepState::Queued,
            },
        ]
    }
}

pub(crate) fn uninstall_steps() -> Vec<Step> {
    vec![
        Step {
            id: "prepare",
            title: "Подготовка",
            detail: "Останавливаем процессы и хелпер".into(),
            state: StepState::Queued,
        },
        Step {
            id: "shortcuts",
            title: "Ярлыки",
            detail: "Меню Пуск и рабочий стол".into(),
            state: StepState::Queued,
        },
        Step {
            id: "registry",
            title: "Система",
            detail: "Записи реестра и nimbo://".into(),
            state: StepState::Queued,
        },
        Step {
            id: "files",
            title: "Файлы",
            detail: "Nimbo.exe, хелпер, TUN-компоненты".into(),
            state: StepState::Queued,
        },
        Step {
            id: "user_data",
            title: "Данные",
            detail: "Подписки и настройки".into(),
            state: StepState::Queued,
        },
        Step {
            id: "finish",
            title: "Финиш",
            detail: "Удаление папки установки".into(),
            state: StepState::Queued,
        },
    ]
}

enum WorkerMsg {
    InstallProbe(Result<InstallerProbe, String>),
    UninstallProbe(Result<UninstallerProbe, String>),
    FolderPicked(Result<Option<String>, String>),
    InstallDone(Result<InstallResult, String>),
    RepairDone(Result<(), String>),
    UninstallDone(Result<UninstallResult, String>),
}

pub(crate) struct SetupApp {
    pub uninstall_mode: bool,
    pub ctx: Option<egui::Context>,
    pub theme: AppTheme,
    pub last_theme_poll: Instant,
    pub install_probe: Option<InstallerProbe>,
    pub uninstall_probe: Option<UninstallerProbe>,

    // Install options
    pub install_dir: String,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub launch_after_install: bool,

    // Uninstall options
    pub remove_user_data: bool,

    // Shared runtime state
    pub steps: Vec<Step>,
    pub progress: u8,
    pub phase: Phase,
    pub error: Option<String>,
    pub install_result: Option<InstallResult>,
    pub uninstall_result: Option<UninstallResult>,

    // Permission recovery
    pub permission_recovery: bool,
    pub repair_consent: bool,
    pub repairing: bool,

    // Worker channels
    progress_tx: mpsc::Sender<ProgressEvent>,
    progress_rx: mpsc::Receiver<ProgressEvent>,
    worker_tx: mpsc::Sender<WorkerMsg>,
    worker_rx: mpsc::Receiver<WorkerMsg>,

    pub test_repair_calls: usize,
    pub close_requested: bool,
    fitted_to_monitor: bool,
    #[cfg(test)]
    pub last_body_content_h: f32,
    #[cfg(test)]
    pub last_body_viewport_h: f32,
}

impl SetupApp {
    pub fn new(uninstall_mode: bool, ctx: egui::Context) -> Self {
        let mut app = Self::new_headless(uninstall_mode);
        app.ctx = Some(ctx);
        app.start_probe();
        app
    }

    pub fn new_headless(uninstall_mode: bool) -> Self {
        let (progress_tx, progress_rx) = mpsc::channel();
        let (worker_tx, worker_rx) = mpsc::channel();
        let steps = if uninstall_mode {
            uninstall_steps()
        } else {
            install_steps(if cfg!(target_os = "linux") {
                "linux"
            } else {
                "windows"
            })
        };
        Self {
            uninstall_mode,
            ctx: None,
            theme: read_app_theme(),
            last_theme_poll: Instant::now(),
            install_probe: None,
            uninstall_probe: None,
            install_dir: String::new(),
            start_menu_shortcut: true,
            desktop_shortcut: true,
            launch_after_install: true,
            remove_user_data: false,
            steps,
            progress: 0,
            phase: Phase::Idle,
            error: None,
            install_result: None,
            uninstall_result: None,
            permission_recovery: false,
            repair_consent: false,
            repairing: false,
            progress_tx,
            progress_rx,
            worker_tx,
            worker_rx,
            test_repair_calls: 0,
            close_requested: false,
            fitted_to_monitor: false,
            #[cfg(test)]
            last_body_content_h: 0.0,
            #[cfg(test)]
            last_body_viewport_h: 0.0,
        }
    }

    fn wake(&self) {
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn start_probe(&self) {
        let tx = self.worker_tx.clone();
        let ctx = self.ctx.clone();
        let uninstall = self.uninstall_mode;
        std::thread::spawn(move || {
            let msg = if uninstall {
                WorkerMsg::UninstallProbe(probe_uninstallation())
            } else {
                WorkerMsg::InstallProbe(probe_installation())
            };
            let _ = tx.send(msg);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    fn poll_workers(&mut self) {
        if self.last_theme_poll.elapsed() >= Duration::from_secs(1) {
            self.last_theme_poll = Instant::now();
            if self.ctx.is_some() {
                self.theme = read_app_theme();
            }
        }
        while let Ok(ev) = self.progress_rx.try_recv() {
            self.apply_progress_event(&ev);
        }
        while let Ok(msg) = self.worker_rx.try_recv() {
            match msg {
                WorkerMsg::InstallProbe(Ok(probe)) => {
                    if self.install_dir.is_empty() {
                        self.install_dir = probe.default_install_dir.clone();
                    }
                    self.steps = install_steps(&probe.platform);
                    self.install_probe = Some(probe);
                }
                WorkerMsg::InstallProbe(Err(err)) => {
                    self.error = Some(err);
                }
                WorkerMsg::UninstallProbe(Ok(probe)) => {
                    self.uninstall_probe = Some(probe);
                }
                WorkerMsg::UninstallProbe(Err(err)) => {
                    self.error = Some(err);
                }
                WorkerMsg::FolderPicked(Ok(Some(path))) => {
                    self.install_dir = path;
                }
                WorkerMsg::FolderPicked(Ok(None)) => {}
                WorkerMsg::FolderPicked(Err(err)) => {
                    self.error = Some(format!("Не удалось открыть выбор папки: {err}"));
                }
                WorkerMsg::InstallDone(Ok(res)) => {
                    self.install_result = Some(res);
                    self.progress = 100;
                    for step in &mut self.steps {
                        step.state = StepState::Done;
                    }
                    self.phase = Phase::Done;
                }
                WorkerMsg::InstallDone(Err(err)) => {
                    let is_linux = self
                        .install_probe
                        .as_ref()
                        .is_some_and(|p| p.platform == "linux");
                    if !is_linux && err.contains("NIMBO_PERMISSIONS_REPAIR_AVAILABLE") {
                        self.permission_recovery = true;
                        self.repair_consent = false;
                        self.error = None;
                    } else {
                        self.error = Some(err);
                    }
                    for step in &mut self.steps {
                        if step.state == StepState::Running {
                            step.state = StepState::Failed;
                        }
                    }
                    self.phase = Phase::Failed;
                }
                WorkerMsg::RepairDone(Ok(())) => {
                    self.repairing = false;
                    self.permission_recovery = false;
                    self.begin_install();
                }
                WorkerMsg::RepairDone(Err(err)) => {
                    self.repairing = false;
                    self.error = Some(err);
                }
                WorkerMsg::UninstallDone(Ok(res)) => {
                    self.uninstall_result = Some(res);
                    self.progress = 100;
                    for step in &mut self.steps {
                        step.state = StepState::Done;
                    }
                    self.phase = Phase::Done;
                }
                WorkerMsg::UninstallDone(Err(err)) => {
                    self.error = Some(err);
                    for step in &mut self.steps {
                        if step.state == StepState::Running {
                            step.state = StepState::Failed;
                        }
                    }
                    self.phase = Phase::Failed;
                }
            }
        }
    }

    pub fn apply_progress_event(&mut self, ev: &ProgressEvent) {
        self.progress = ev.progress.min(100);
        let mapped = match ev.state {
            "done" => StepState::Done,
            "failed" => StepState::Failed,
            "running" => StepState::Running,
            // Linux helper step can emit "warning" cleanly without halting install.
            "warning" => StepState::Done,
            _ => StepState::Queued,
        };
        for step in &mut self.steps {
            if step.id == ev.step {
                step.state = mapped;
                if !ev.detail.is_empty() {
                    step.detail = ev.detail.clone();
                }
            }
        }
        if mapped == StepState::Failed {
            self.phase = Phase::Failed;
            if !ev.detail.is_empty() {
                self.error = Some(ev.detail.clone());
            }
        }
    }

    pub fn begin_folder_pick(&self) {
        if self.phase == Phase::Busy || self.ctx.is_none() {
            return;
        }
        let current = self.install_dir.clone();
        let tx = self.worker_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let res = choose_install_dir(current);
            let _ = tx.send(WorkerMsg::FolderPicked(res));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub fn begin_install(&mut self) {
        if self.phase == Phase::Busy {
            return;
        }
        self.phase = Phase::Busy;
        self.error = None;
        self.install_result = None;
        self.progress = 0;
        let platform = self
            .install_probe
            .as_ref()
            .map(|p| p.platform.as_str())
            .unwrap_or(if cfg!(target_os = "linux") {
                "linux"
            } else {
                "windows"
            });
        self.steps = install_steps(platform);

        if self.ctx.is_none() {
            // Headless UI test path keeps state transitioning cleanly without touching host disk.
            return;
        }
        let sink = ProgressSink::new(self.progress_tx.clone(), self.ctx.clone());
        let tx = self.worker_tx.clone();
        let ctx = self.ctx.clone();
        let options = InstallOptions {
            install_dir: self.install_dir.clone(),
            start_menu_shortcut: self.start_menu_shortcut,
            desktop_shortcut: self.desktop_shortcut,
            launch_after_install: self.launch_after_install,
        };
        std::thread::spawn(move || {
            let res = install_nimbo(Some(sink), options);
            let _ = tx.send(WorkerMsg::InstallDone(res));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub fn begin_repair(&mut self) {
        if !self.repair_consent || self.repairing {
            return;
        }
        self.repairing = true;
        self.error = None;
        self.test_repair_calls += 1;
        if self.ctx.is_none() {
            return;
        }
        let tx = self.worker_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let res = repair_install_permissions(true);
            let _ = tx.send(WorkerMsg::RepairDone(res));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub fn cancel_repair(&mut self) {
        if self.repairing {
            return;
        }
        self.permission_recovery = false;
        self.repair_consent = false;
        self.error = None;
        self.phase = Phase::Idle;
        self.progress = 0;
        let platform = self
            .install_probe
            .as_ref()
            .map(|p| p.platform.as_str())
            .unwrap_or(if cfg!(target_os = "linux") {
                "linux"
            } else {
                "windows"
            });
        self.steps = install_steps(platform);
    }

    pub fn begin_uninstall(&mut self) {
        if self.phase == Phase::Busy {
            return;
        }
        self.phase = Phase::Busy;
        self.error = None;
        self.uninstall_result = None;
        self.progress = 0;
        self.steps = uninstall_steps();
        if self.ctx.is_none() {
            return;
        }
        let sink = ProgressSink::new(self.progress_tx.clone(), self.ctx.clone());
        let tx = self.worker_tx.clone();
        let ctx = self.ctx.clone();
        let options = UninstallOptions {
            remove_user_data: self.remove_user_data,
        };
        std::thread::spawn(move || {
            let res = uninstall_nimbo(Some(sink), options);
            let _ = tx.send(WorkerMsg::UninstallDone(res));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    fn request_close(&mut self, ctx: &egui::Context) {
        if self.repairing {
            return;
        }
        self.close_requested = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn current_step(&self) -> (usize, &Step) {
        if let Some((idx, s)) = self
            .steps
            .iter()
            .enumerate()
            .find(|(_, s)| s.state == StepState::Running)
        {
            return (idx, s);
        }
        if let Some((idx, s)) = self
            .steps
            .iter()
            .enumerate()
            .find(|(_, s)| s.state == StepState::Failed)
        {
            return (idx, s);
        }
        if let Some((idx, s)) = self
            .steps
            .iter()
            .enumerate()
            .rev()
            .find(|(_, s)| s.state == StepState::Done)
        {
            return (idx, s);
        }
        (0, &self.steps[0])
    }

    fn has_progress_activity(&self) -> bool {
        self.phase == Phase::Busy
            || (self.phase == Phase::Failed
                && self.steps.iter().any(|s| s.state != StepState::Queued))
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.poll_workers();

        let (minimized, monitor_size) = ui.ctx().input(|i| {
            (
                i.viewport().minimized.unwrap_or(false),
                i.viewport().monitor_size,
            )
        });
        let full = ui.max_rect();
        if minimized || full.width() < 2.0 || full.height() < 2.0 {
            if self.phase == Phase::Busy || self.repairing {
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
            return;
        }

        // On first frame with monitor geometry, shrink & re-center only if the default window
        // would overflow a compact or high-DPI screen (e.g. 1366×768 @ 125% or 1280×720 @ 150%).
        if self.ctx.is_some() && !self.fitted_to_monitor {
            if let Some(mon) = monitor_size {
                self.fitted_to_monitor = true;
                let target = fit_window_to_monitor(mon);
                if full.width() > target.x + 4.0 || full.height() > target.y + 4.0 {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
                    let pos = Pos2::new(
                        ((mon.x - target.x) * 0.5).max(8.0),
                        ((mon.y - target.y - 40.0) * 0.5).max(8.0),
                    );
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                }
            }
        }

        let system_dark = matches!(ui.ctx().theme(), egui::Theme::Dark);
        let p = SetupPalette::from_app_theme(&self.theme, system_dark);
        let visuals = ui.visuals_mut();
        visuals.dark_mode = p.dark;
        visuals.override_text_color = Some(p.text);
        visuals.selection.bg_fill = p.primary;
        visuals.selection.stroke = Stroke::new(1.0, p.on_primary);

        if p.seasonal {
            paint_seasonal_backdrop(ui, full, &p);
            if self.ctx.is_some() {
                ui.ctx().request_repaint();
            }
        } else {
            paint_clean_backdrop(ui, full, &p, self.uninstall_mode);
        }

        let narrow = full.width() < 520.0;
        let ultra_narrow = full.width() < 420.0;
        let compact_h = full.height() < 540.0;

        let top_pad = if p.seasonal {
            if compact_h {
                20.0
            } else {
                28.0
            }
        } else if compact_h {
            14.0
        } else {
            22.0
        };
        let bottom_pad = if compact_h { 12.0 } else { 20.0 };
        let side_pad = if ultra_narrow {
            14.0
        } else if narrow {
            22.0
        } else if full.width() > 960.0 {
            40.0
        } else {
            34.0
        };

        let avail_w = (full.width() - side_pad * 2.0).max(260.0);
        let avail_h = (full.height() - top_pad - bottom_pad).max(240.0);
        let stage_w = avail_w.min(MAX_STAGE_W);
        let stage_h = avail_h.min(MAX_STAGE_H);
        let framed_dialog =
            full.width() > MAX_STAGE_W + 120.0 || full.height() > MAX_STAGE_H + 100.0;

        let stage_left = full.center().x - stage_w * 0.5;
        let stage_top = if framed_dialog {
            (full.top() + top_pad + (avail_h - stage_h) * 0.5).max(full.top() + top_pad)
        } else {
            full.top() + top_pad
        };

        let stage_rect = Rect::from_min_size(
            Pos2::new(stage_left, stage_top),
            Vec2::new(stage_w, stage_h),
        );

        // When maximized or opened on a very large window, center the dialog inside a subtle
        // elevated container so the content never stretches into an unreadable ribbon.
        if framed_dialog {
            let shell = stage_rect.expand2(Vec2::new(26.0, 22.0));
            ui.painter().rect(
                shell,
                CornerRadius::same(22),
                with_alpha(p.bg, 238),
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
        }

        let mut stage_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(stage_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        stage_ui.set_width(stage_rect.width());
        stage_ui.spacing_mut().item_spacing = Vec2::new(10.0, if compact_h { 6.0 } else { 10.0 });

        self.render_top_bar(&mut stage_ui, &p, ultra_narrow);

        // Reserve space for pinned footer with a clean breathing gap, scrolling body only on very small screens.
        let footer_h = self.footer_height(compact_h);
        let body_gap_top = if compact_h { 2.0 } else { 8.0 };
        let body_gap_bottom = if compact_h { 6.0 } else { 10.0 };
        let body_top = stage_ui.cursor().top() + body_gap_top;
        let body_h = (stage_rect.bottom() - footer_h - body_gap_bottom - body_top).max(100.0);
        let body_rect = Rect::from_min_size(
            Pos2::new(stage_rect.left(), body_top),
            Vec2::new(stage_rect.width(), body_h),
        );

        let mut body_ui = stage_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let scroll_out = egui::ScrollArea::vertical()
            .id_salt("setup-stage-body")
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| {
                ui.set_width(body_rect.width());
                ui.spacing_mut().item_spacing = Vec2::new(10.0, if compact_h { 8.0 } else { 12.0 });

                if self.permission_recovery {
                    self.render_permission_recovery_body(ui, &p, narrow, ultra_narrow);
                } else if self.phase == Phase::Done {
                    self.render_done_body(ui, &p, body_rect.height(), narrow, ultra_narrow);
                } else if self.has_progress_activity() {
                    self.render_progress_body(ui, &p, narrow, ultra_narrow, compact_h);
                } else if self.uninstall_mode {
                    self.render_uninstall_body(ui, &p, narrow, ultra_narrow, compact_h);
                } else {
                    self.render_install_body(ui, &p, narrow, ultra_narrow, compact_h);
                }
                ui.add_space(4.0);
            });
        #[cfg(test)]
        {
            self.last_body_content_h = scroll_out.content_size.y;
            self.last_body_viewport_h = scroll_out.inner_rect.height();
        }
        let _ = scroll_out;

        // Position footer cleanly at the bottom of the stage.
        let footer_rect = Rect::from_min_max(
            Pos2::new(stage_rect.left(), stage_rect.bottom() - footer_h),
            stage_rect.right_bottom(),
        );
        let mut footer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        footer_ui.set_width(footer_rect.width());
        self.render_footer(&mut footer_ui, &p, ultra_narrow, compact_h);

        if p.seasonal {
            let strip = Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + 18.0));
            paint_seasonal_top(ui, strip, &p);
        }

        if self.phase == Phase::Busy || self.repairing {
            self.wake();
            ui.ctx().request_repaint();
        }
    }

    fn footer_height(&self, compact_h: bool) -> f32 {
        if compact_h {
            56.0
        } else {
            64.0
        }
    }

    fn render_top_bar(&self, ui: &mut Ui, p: &SetupPalette, narrow: bool) {
        let (version, arch) = if self.uninstall_mode {
            let pr = self.uninstall_probe.as_ref();
            (
                pr.map(|x| format!("v{}", x.product_version))
                    .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION"))),
                pr.map(|x| x.product_arch.as_str()).unwrap_or("Windows"),
            )
        } else {
            let pr = self.install_probe.as_ref();
            (
                pr.map(|x| format!("v{}", x.product_version))
                    .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION"))),
                pr.map(|x| x.product_arch.as_str())
                    .unwrap_or(if cfg!(target_os = "linux") {
                        "Linux"
                    } else {
                        "Windows"
                    }),
            )
        };

        let bar_h = 34.0;
        let (bar_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::hover());

        // Left: Crisp Nimbo icon badge + wordmark
        let icon_rect = Rect::from_min_size(
            Pos2::new(bar_rect.left(), bar_rect.center().y - 16.0),
            Vec2::splat(32.0),
        );
        let accent = if self.uninstall_mode {
            p.danger
        } else {
            p.primary
        };
        ui.painter().rect(
            icon_rect,
            CornerRadius::same(9),
            p.surface_elev,
            Stroke::new(1.0, with_alpha(accent, 70)),
            StrokeKind::Inside,
        );
        static CLOUD_WHITE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let svg_bytes = CLOUD_WHITE
            .get_or_init(|| {
                CLOUD_SVG_RAW
                    .replace("currentColor", "#ffffff")
                    .into_bytes()
            })
            .as_slice();
        let image =
            egui::Image::from_bytes("bytes://nimbo-cloud-white.svg", svg_bytes).tint(p.text);
        image.paint_at(
            ui,
            Rect::from_center_size(icon_rect.center(), Vec2::splat(19.0)),
        );
        if p.seasonal {
            paint_santa_hat_mark(ui, icon_rect);
        }

        let word_galley =
            ui.painter()
                .layout_no_wrap("nimbo".to_owned(), display(18.0, 700), p.text);
        let word_x = icon_rect.right() + 10.0;
        let word_y = bar_rect.center().y - word_galley.size().y * 0.5 - 1.0;
        ui.painter()
            .galley(Pos2::new(word_x, word_y), word_galley.clone(), p.text);

        // Right: Quiet single-line version · platform label (zero clutter pills)
        let meta = if narrow {
            version
        } else {
            format!("{version}  ·  {arch}")
        };
        let meta_galley =
            ui.painter()
                .layout_no_wrap(meta, sans(11.5, 500), with_alpha(p.muted, 210));
        let meta_x = bar_rect.right() - meta_galley.size().x;
        if meta_x > word_x + word_galley.size().x + 12.0 {
            ui.painter().galley(
                Pos2::new(meta_x, bar_rect.center().y - meta_galley.size().y * 0.5),
                meta_galley,
                with_alpha(p.muted, 210),
            );
        }
    }

    fn render_install_body(
        &mut self,
        ui: &mut Ui,
        p: &SetupPalette,
        narrow: bool,
        ultra_narrow: bool,
        compact_h: bool,
    ) {
        let probe = self.install_probe.as_ref();
        let existing = probe.is_some_and(|pr| pr.existing_install);
        let is_linux = probe.is_some_and(|pr| pr.platform == "linux");

        let (helper_label, helper_color) = if is_linux {
            ("Интеграция Linux", p.primary)
        } else if probe.is_some_and(|pr| pr.helper_running) {
            ("Хелпер активен", p.success)
        } else if probe.is_some_and(|pr| pr.helper_installed) {
            ("Хелпер установлен", p.success)
        } else {
            ("Хелпер установится", p.primary)
        };

        let heading_text = if existing {
            "Обновить Nimbo"
        } else {
            "Установить Nimbo"
        };
        let heading_size = if ultra_narrow {
            19.0
        } else if narrow {
            21.0
        } else if compact_h {
            23.0
        } else {
            26.0
        };
        let sub_size = if compact_h || narrow { 12.5 } else { 13.5 };
        let heading_w = ui
            .painter()
            .layout_no_wrap(heading_text.to_owned(), display(heading_size, 700), p.text)
            .size()
            .x;
        let badge_w = ui
            .painter()
            .layout_no_wrap(helper_label.to_owned(), sans(11.5, 500), p.muted)
            .size()
            .x
            + 16.0;
        let inline_badge = ui.available_width() >= heading_w + badge_w + 16.0;

        // Hero heading + inline status dot (wraps cleanly below on narrow widths)
        ui.add_space(if compact_h { 2.0 } else { 8.0 });
        if inline_badge {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(heading_text)
                        .font(display(heading_size, 700))
                        .color(p.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    paint_status_inline(ui, p, helper_label, helper_color);
                });
            });
        } else {
            ui.add(
                egui::Label::new(
                    RichText::new(heading_text)
                        .font(display(heading_size, 700))
                        .color(p.text),
                )
                .wrap(),
            );
            paint_status_inline(ui, p, helper_label, helper_color);
        }
        let subtitle = if existing {
            "Подписки, серверы и настройки сохранятся — обновим клиент до новой версии."
        } else if is_linux {
            "Установим нативный клиент, desktop entry и обработчик ссылок nimbo://."
        } else {
            "Установим нативный клиент, сетевой хелпер TUN и ярлыки запуска."
        };
        ui.add(
            egui::Label::new(
                RichText::new(subtitle)
                    .font(sans(sub_size, 400))
                    .color(p.muted),
            )
            .wrap(),
        );
        ui.add_space(if compact_h { 6.0 } else { 12.0 });

        // Single unified config card — ZERO nested input boxes!
        // Row 1: Seamless inline Install Path row aligned to the exact same icon axis as toggles.
        // Rows 2-4: Shortcut & launch switches.
        let busy = self.phase == Phase::Busy;
        let menu_label = if is_linux {
            "Ярлык в меню приложений"
        } else {
            "Ярлык в меню «Пуск»"
        };
        let mut pick_folder = false;
        surface_card(
            ui,
            p,
            Margin::symmetric(0, if compact_h { 4 } else { 8 }),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                if install_path_row(ui, p, &mut self.install_dir, !busy, compact_h) {
                    pick_folder = true;
                }
                card_hairline(ui, p);
                option_switch_row(
                    ui,
                    p,
                    "opt_start_menu",
                    OptionIcon::Menu,
                    menu_label,
                    None,
                    &mut self.start_menu_shortcut,
                    !busy,
                    false,
                    compact_h,
                );
                card_hairline(ui, p);
                option_switch_row(
                    ui,
                    p,
                    "opt_desktop",
                    OptionIcon::Desktop,
                    "Ярлык на рабочем столе",
                    None,
                    &mut self.desktop_shortcut,
                    !busy,
                    false,
                    compact_h,
                );
                card_hairline(ui, p);
                option_switch_row(
                    ui,
                    p,
                    "opt_launch",
                    OptionIcon::Launch,
                    "Запустить Nimbo после установки",
                    None,
                    &mut self.launch_after_install,
                    !busy,
                    false,
                    compact_h,
                );
            },
        );
        if pick_folder {
            self.begin_folder_pick();
        }

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }
    }

    fn render_uninstall_body(
        &mut self,
        ui: &mut Ui,
        p: &SetupPalette,
        narrow: bool,
        ultra_narrow: bool,
        compact_h: bool,
    ) {
        let probe = self.uninstall_probe.as_ref();
        let (helper_label, helper_color) = if probe.is_some_and(|pr| pr.helper_running) {
            ("Хелпер активен", p.danger)
        } else if probe.is_some_and(|pr| pr.helper_installed) {
            ("Хелпер будет удалён", p.muted)
        } else {
            ("Хелпер не найден", p.muted)
        };

        let heading_text = "Удалить Nimbo";
        let heading_size = if ultra_narrow {
            19.0
        } else if narrow {
            21.0
        } else if compact_h {
            23.0
        } else {
            26.0
        };
        let sub_size = if compact_h || narrow { 12.5 } else { 13.5 };
        let heading_w = ui
            .painter()
            .layout_no_wrap(heading_text.to_owned(), display(heading_size, 700), p.text)
            .size()
            .x;
        let badge_w = ui
            .painter()
            .layout_no_wrap(helper_label.to_owned(), sans(11.5, 500), p.muted)
            .size()
            .x
            + 16.0;
        let inline_badge = ui.available_width() >= heading_w + badge_w + 16.0;

        ui.add_space(if compact_h { 2.0 } else { 8.0 });
        if inline_badge {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(heading_text)
                        .font(display(heading_size, 700))
                        .color(p.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    paint_status_inline(ui, p, helper_label, helper_color);
                });
            });
        } else {
            ui.add(
                egui::Label::new(
                    RichText::new(heading_text)
                        .font(display(heading_size, 700))
                        .color(p.text),
                )
                .wrap(),
            );
            paint_status_inline(ui, p, helper_label, helper_color);
        }
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Остановим хелпер, уберём ярлыки и файлы приложения. Подписки и настройки можно сохранить.",
                )
                .font(sans(sub_size, 400))
                .color(p.muted),
            )
            .wrap(),
        );
        ui.add_space(if compact_h { 6.0 } else { 12.0 });

        let dir_display = probe
            .map(|pr| pr.install_dir.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Папка установки определяется…")
            .to_owned();

        let busy = self.phase == Phase::Busy;
        let data_absent = probe.is_some_and(|pr| !pr.user_data_present);
        let enabled = !busy && !data_absent;
        let armed = enabled && self.remove_user_data;

        let sub_text = if data_absent {
            "Сохранённых данных в AppData не найдено".to_owned()
        } else if armed {
            probe
                .map(|pr| format!("Папка {} будет удалена безвозвратно", pr.user_data_dir))
                .unwrap_or_else(|| "Подписки и настройки будут удалены безвозвратно".to_owned())
        } else {
            "Подписки и настройки останутся на компьютере".to_owned()
        };

        // Single unified removal card — zero nested boxes!
        surface_card(
            ui,
            p,
            Margin::symmetric(0, if compact_h { 4 } else { 8 }),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // Row 1: Target directory (matches exact icon/text axis of install_path_row)
                readonly_path_row(ui, p, "Папка установки", &dir_display, true);
                card_hairline(ui, p);

                // Row 2: Compact list of removed components
                let list_pad = Margin::symmetric(16, if compact_h { 10 } else { 14 });
                egui::Frame::new().inner_margin(list_pad).show(ui, |ui| {
                    ui.set_width((ui.available_width()).max(120.0));
                    ui.spacing_mut().item_spacing.y = if compact_h { 5.0 } else { 7.0 };
                    for item in [
                        "Файлы приложения Nimbo и компоненты TUN",
                        "Системный хелпер и сетевая служба",
                        "Ярлыки и обработчик ссылок nimbo://",
                    ] {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let (dot_r, _) =
                                ui.allocate_exact_size(Vec2::new(28.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                2.6,
                                with_alpha(p.danger, 200),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(item)
                                        .font(sans(if compact_h { 12.5 } else { 13.5 }, 400))
                                        .color(p.muted),
                                )
                                .wrap(),
                            );
                        });
                    }
                });

                card_hairline(ui, p);

                // Row 3: User data toggle (highlights softly with crimson tint when armed)
                if armed {
                    let before_y = ui.cursor().top();
                    let resp = option_switch_row(
                        ui,
                        p,
                        "opt_remove_data",
                        OptionIcon::Data,
                        "Удалить подписки, настройки и журналы",
                        Some((&sub_text, p.danger)),
                        &mut self.remove_user_data,
                        enabled,
                        true,
                        compact_h,
                    );
                    let tint_rect = Rect::from_min_max(
                        Pos2::new(resp.rect.left() + 6.0, before_y + 3.0),
                        Pos2::new(resp.rect.right() - 6.0, resp.rect.bottom() - 3.0),
                    );
                    ui.painter().rect_filled(
                        tint_rect,
                        CornerRadius::same(11),
                        with_alpha(p.danger, if p.dark { 22 } else { 14 }),
                    );
                    ui.painter().rect_stroke(
                        tint_rect,
                        CornerRadius::same(11),
                        Stroke::new(1.0, with_alpha(p.danger, 95)),
                        StrokeKind::Inside,
                    );
                } else {
                    option_switch_row(
                        ui,
                        p,
                        "opt_remove_data",
                        OptionIcon::Data,
                        "Удалить подписки, настройки и журналы",
                        Some((&sub_text, p.muted)),
                        &mut self.remove_user_data,
                        enabled,
                        true,
                        compact_h,
                    );
                }
            },
        );

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }
    }

    fn render_progress_body(
        &self,
        ui: &mut Ui,
        p: &SetupPalette,
        narrow: bool,
        ultra_narrow: bool,
        compact_h: bool,
    ) {
        let failed = self.phase == Phase::Failed;
        let (_, cur) = self.current_step();
        let accent = if failed || self.uninstall_mode {
            p.danger
        } else {
            p.primary
        };

        ui.add_space(2.0);
        // Header row: Active action + big crisp percentage, sized so they never collide on narrow screens.
        let pct_text = format!("{}%", self.progress);
        let title = if failed {
            if self.uninstall_mode {
                "Ошибка при удалении"
            } else {
                "Ошибка при установке"
            }
        } else if self.uninstall_mode {
            "Удаляем Nimbo…"
        } else {
            "Устанавливаем Nimbo…"
        };
        let title_size = if ultra_narrow {
            17.5
        } else if narrow {
            20.0
        } else if compact_h {
            22.0
        } else {
            25.0
        };
        let pct_size = if ultra_narrow {
            18.5
        } else if compact_h {
            22.0
        } else {
            25.0
        };
        let pct_galley = ui
            .painter()
            .layout_no_wrap(pct_text, display(pct_size, 700), accent);
        let row_w = ui.available_width();
        let row_right = ui.cursor().left() + row_w;
        let left_max_w = (row_w - pct_galley.size().x - 16.0).max(140.0);

        let left_resp = ui.allocate_ui_with_layout(
            Vec2::new(left_max_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(display(title_size, 700))
                            .color(p.text),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(&cur.detail)
                            .font(sans(13.0, 400))
                            .color(if failed { p.danger } else { p.muted }),
                    )
                    .wrap(),
                );
            },
        );
        let pct_pos = Pos2::new(
            row_right - pct_galley.size().x,
            left_resp.response.rect.center().y - pct_galley.size().y * 0.5,
        );
        ui.painter().galley(pct_pos, pct_galley, accent);

        ui.add_space(if compact_h { 2.0 } else { 4.0 });
        paint_progress_track(ui, p, self.progress as f32 / 100.0, accent);
        ui.add_space(if compact_h { 4.0 } else { 6.0 });

        // Single clean vertical timeline card (zero duplication!)
        let card_margin = if compact_h {
            Margin::symmetric(14, 9)
        } else {
            Margin::symmetric(20, 14)
        };
        surface_card(ui, p, card_margin, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let count = self.steps.len();
            let row_h = if compact_h { 34.0 } else { 44.0 };
            let total_h = count as f32 * row_h;
            let (area, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), total_h), Sense::hover());

            let time = ui.ctx().input(|i| i.time) as f32;
            let badge_cx = area.left() + 13.0;

            // Vertical connector segments between step circles
            for (i, step) in self.steps.iter().enumerate().take(count.saturating_sub(1)) {
                let y1 = area.top() + (i as f32 + 0.5) * row_h + 11.0;
                let y2 = area.top() + ((i + 1) as f32 + 0.5) * row_h - 11.0;
                let conn_color = if step.state == StepState::Done {
                    with_alpha(p.success, 140)
                } else {
                    p.border
                };
                ui.painter().line_segment(
                    [Pos2::new(badge_cx, y1), Pos2::new(badge_cx, y2)],
                    Stroke::new(1.5, conn_color),
                );
            }

            let running_word = if self.uninstall_mode {
                "Удаляется…"
            } else {
                "Выполняется…"
            };

            for (i, step) in self.steps.iter().enumerate() {
                let cy = area.top() + (i as f32 + 0.5) * row_h;
                let center = Pos2::new(badge_cx, cy);

                // Step circle indicator
                paint_timeline_node(ui.painter(), p, center, i, step.state, accent, time);

                // Right-aligned status text
                let (status_text, status_color) = match step.state {
                    StepState::Done => ("Готово", p.success),
                    StepState::Running => (running_word, accent),
                    StepState::Failed => ("Ошибка", p.danger),
                    StepState::Queued => ("Ожидает", with_alpha(p.muted, 150)),
                };
                let status_galley = ui.painter().layout_no_wrap(
                    status_text.to_owned(),
                    sans(
                        11.5,
                        if step.state == StepState::Running {
                            600
                        } else {
                            500
                        },
                    ),
                    status_color,
                );
                let status_x = area.right() - status_galley.size().x;
                ui.painter().galley(
                    Pos2::new(status_x, cy - status_galley.size().y * 0.5),
                    status_galley,
                    status_color,
                );

                // Step title + subtle detail when active/failed
                let text_x = badge_cx + 22.0;
                let title_color = match step.state {
                    StepState::Running | StepState::Failed => p.text,
                    StepState::Done => with_alpha(p.text, 225),
                    StepState::Queued => p.muted,
                };
                let title_weight = match step.state {
                    StepState::Running | StepState::Failed => 600,
                    _ => 500,
                };
                let title_galley = ui.painter().layout_no_wrap(
                    step.title.to_owned(),
                    sans(13.0, title_weight),
                    title_color,
                );

                let max_detail_w = (status_x - text_x - title_galley.size().x - 24.0).max(0.0);
                ui.painter().galley(
                    Pos2::new(text_x, cy - title_galley.size().y * 0.5),
                    title_galley.clone(),
                    title_color,
                );
                if !ultra_narrow
                    && max_detail_w > 72.0
                    && matches!(step.state, StepState::Running | StepState::Failed)
                    && !step.detail.is_empty()
                {
                    let detail_color = if step.state == StepState::Failed {
                        with_alpha(p.danger, 220)
                    } else {
                        p.muted
                    };
                    let mut detail_galley = ui.painter().layout(
                        format!("·  {}", step.detail),
                        sans(11.5, 400),
                        detail_color,
                        max_detail_w,
                    );
                    if detail_galley.rows.len() > 1 {
                        // Keep single-line crispness by clipping width if long.
                        detail_galley = ui.painter().layout_no_wrap(
                            format!("·  {}", step.detail),
                            sans(11.5, 400),
                            detail_color,
                        );
                    }
                    let clip = Rect::from_min_max(
                        Pos2::new(text_x + title_galley.size().x + 8.0, cy - row_h * 0.5),
                        Pos2::new(status_x - 10.0, cy + row_h * 0.5),
                    );
                    ui.painter().with_clip_rect(clip).galley(
                        Pos2::new(
                            text_x + title_galley.size().x + 8.0,
                            cy - detail_galley.size().y * 0.5,
                        ),
                        detail_galley,
                        detail_color,
                    );
                }
            }
        });

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }
    }

    fn render_done_body(
        &self,
        ui: &mut Ui,
        p: &SetupPalette,
        avail_h: f32,
        narrow: bool,
        ultra_narrow: bool,
    ) {
        let heading_size = if ultra_narrow {
            20.0
        } else if narrow {
            22.0
        } else {
            25.0
        };
        let content_est = 250.0;
        if avail_h > content_est + 20.0 {
            ui.add_space((avail_h - content_est) * 0.40);
        }

        ui.vertical_centered(|ui| {
            // Glowing emerald check badge
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(68.0), Sense::hover());
            let c = badge_rect.center();
            ui.painter()
                .circle_filled(c, 34.0, with_alpha(p.success, 24));
            ui.painter()
                .circle_filled(c, 26.0, with_alpha(p.success, 42));
            ui.painter()
                .circle_stroke(c, 26.0, Stroke::new(1.5, with_alpha(p.success, 140)));
            paint_check(ui.painter(), c, 12.5, p.success, 2.8);

            ui.add_space(16.0);

            if self.uninstall_mode {
                ui.add(
                    egui::Label::new(
                        RichText::new("Nimbo удалён")
                            .font(display(heading_size, 700))
                            .color(p.text),
                    )
                    .wrap(),
                );
                let removed = self
                    .uninstall_result
                    .as_ref()
                    .is_some_and(|r| r.removed_user_data);
                let msg = if removed {
                    "Приложение, хелпер и пользовательские данные полностью удалены."
                } else {
                    "Приложение и хелпер удалены. Подписки и настройки сохранены."
                };
                ui.add(
                    egui::Label::new(RichText::new(msg).font(sans(13.0, 400)).color(p.muted))
                        .wrap(),
                );
                if !removed {
                    if let Some(probe) = &self.uninstall_probe {
                        ui.add_space(14.0);
                        render_location_card(ui, p, "СОХРАНЁННЫЕ ДАННЫЕ", &probe.user_data_dir);
                    }
                }
            } else {
                let existing = self
                    .install_probe
                    .as_ref()
                    .is_some_and(|pr| pr.existing_install);
                let heading = if existing {
                    "Обновление завершено"
                } else {
                    "Nimbo готов к работе"
                };
                let subtitle = if existing {
                    "Новая версия установлена, все подписки и настройки на месте."
                } else {
                    "Приложение установлено — можно сразу открыть и подключиться."
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(heading)
                            .font(display(heading_size, 700))
                            .color(p.text),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(RichText::new(subtitle).font(sans(13.0, 400)).color(p.muted))
                        .wrap(),
                );
                let path = self
                    .install_result
                    .as_ref()
                    .map(|r| r.install_dir.as_str())
                    .unwrap_or(self.install_dir.as_str())
                    .to_owned();
                if !path.is_empty() {
                    ui.add_space(14.0);
                    render_location_card(ui, p, "ПАПКА УСТАНОВКИ", &path);
                }
            }
        });
    }

    fn render_permission_recovery_body(
        &mut self,
        ui: &mut Ui,
        p: &SetupPalette,
        narrow: bool,
        ultra_narrow: bool,
    ) {
        let heading_size = if ultra_narrow {
            18.5
        } else if narrow {
            20.5
        } else {
            23.0
        };
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new("Нужно исправить права")
                    .font(display(heading_size, 700))
                    .color(p.text),
            )
            .wrap(),
        );
        ui.add(
            egui::Label::new(
                RichText::new("Прежняя версия и подписки сохранены — удалять Nimbo не нужно.")
                    .font(sans(13.0, 400))
                    .color(p.muted),
            )
            .wrap(),
        );

        surface_card(ui, p, Margin::symmetric(16, 14), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new("Что мешает установке")
                    .font(sans(13.5, 600))
                    .color(p.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("У вашей учётной записи есть лишнее разрешение менять защищённые папки на диске с Program Files. Это небезопасно для TUN и Kill Switch.")
                        .font(sans(12.5, 400))
                        .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            card_hairline(ui, p);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Что исправит Nimbo")
                    .font(sans(13.5, 600))
                    .color(p.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Уберёт только это разрешение на корне диска, не трогая файлы и подпапки. Сначала сохранит копию прав: Nimbo-permissions-backup-*.sddl. Windows запросит подтверждение администратора.")
                        .font(sans(12.5, 400))
                        .color(p.muted),
                )
                .wrap(),
            );
        });

        // Clean full-row custom checkbox card
        let enabled = !self.repairing;
        let fill = if self.repair_consent {
            with_alpha(p.primary, 18)
        } else {
            p.surface
        };
        let border = if self.repair_consent {
            with_alpha(p.primary, 110)
        } else {
            p.border
        };
        let row_w = ui.available_width();
        let label_galley = ui.painter().layout(
            "Разрешаю исправить это разрешение на корне диска".to_owned(),
            sans(12.5, 500),
            p.text,
            (row_w - 58.0).max(80.0),
        );
        let row_h = (label_galley.size().y + 24.0).max(46.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
        ui.painter().rect(
            rect,
            CornerRadius::same(14),
            if enabled && resp.hovered() {
                p.surface_elev
            } else {
                fill
            },
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let box_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 24.0, rect.center().y),
            Vec2::splat(20.0),
        );
        ui.painter().rect(
            box_rect,
            CornerRadius::same(6),
            if self.repair_consent {
                p.primary
            } else {
                p.surface_elev
            },
            Stroke::new(
                1.0,
                if self.repair_consent {
                    p.primary
                } else {
                    p.border_strong
                },
            ),
            StrokeKind::Inside,
        );
        if self.repair_consent {
            paint_check(ui.painter(), box_rect.center(), 5.0, p.on_primary, 2.0);
        }
        ui.painter().galley(
            Pos2::new(
                box_rect.right() + 12.0,
                rect.center().y - label_galley.size().y * 0.5,
            ),
            label_galley,
            p.text,
        );
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if enabled && resp.clicked() {
            self.repair_consent = !self.repair_consent;
        }

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }
        if self.repairing {
            ui.label(
                RichText::new(
                    "Подтвердите запрос Windows. Сохраняем копию прав и проверяем исправление…",
                )
                .font(sans(12.0, 400))
                .color(p.muted),
            );
        }
    }

    fn render_footer(&mut self, ui: &mut Ui, p: &SetupPalette, narrow: bool, compact_h: bool) {
        let w = ui.available_width();
        let btn_h = if compact_h { 42.0 } else { 46.0 };
        // Top subtle hairline separating content from action bar
        let (sep, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
        ui.painter()
            .rect_filled(sep, CornerRadius::ZERO, with_alpha(p.border, 170));
        ui.add_space(if compact_h { 11.0 } else { 14.0 });

        if self.permission_recovery {
            let can_repair = self.repair_consent && !self.repairing;
            let primary_label = if self.repairing {
                "Исправляем…"
            } else {
                "Исправить и продолжить"
            };
            let (left_w, right_w) = footer_button_widths(w, narrow, 128.0, 236.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, p, "Не сейчас", !self.repairing, left_w, btn_h).clicked()
                {
                    self.cancel_repair();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, p, primary_label, can_repair, false, right_w, btn_h)
                        .clicked()
                    {
                        self.begin_repair();
                    }
                });
            });
            return;
        }

        if self.phase == Phase::Done {
            if self.uninstall_mode {
                let bw = if narrow { w } else { 196.0 };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, p, "Готово", true, false, bw, btn_h).clicked() {
                        let ctx = ui.ctx().clone();
                        self.request_close(&ctx);
                    }
                });
            } else {
                let (left_w, right_w) = footer_button_widths(w, narrow, 128.0, 212.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, p, "Закрыть", true, left_w, btn_h).clicked() {
                        let ctx = ui.ctx().clone();
                        self.request_close(&ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, p, "Открыть Nimbo", true, false, right_w, btn_h)
                            .clicked()
                        {
                            let target = self
                                .install_result
                                .as_ref()
                                .map(|r| r.install_dir.clone())
                                .unwrap_or_else(|| self.install_dir.clone());
                            let _ = open_nimbo(target);
                            let ctx = ui.ctx().clone();
                            self.request_close(&ctx);
                        }
                    });
                });
            }
            return;
        }

        if self.phase == Phase::Busy {
            let note = if self.uninstall_mode {
                "Пожалуйста, не закрывайте окно — идёт удаление…"
            } else {
                "Пожалуйста, не закрывайте окно — идёт установка…"
            };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, btn_h), Sense::hover());
            let galley = ui.painter().layout(
                note.to_owned(),
                sans(13.0, 400),
                p.muted,
                (w - 8.0).max(120.0),
            );
            ui.painter()
                .galley(rect.center() - galley.size() * 0.5, galley, p.muted);
            return;
        }

        if self.has_progress_activity() && self.phase == Phase::Failed {
            let (left_w, right_w) = footer_button_widths(w, narrow, 128.0, 196.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, p, "Закрыть", true, left_w, btn_h).clicked() {
                    let ctx = ui.ctx().clone();
                    self.request_close(&ctx);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let retry_danger = self.uninstall_mode;
                    if primary_button(ui, p, "Повторить", true, retry_danger, right_w, btn_h)
                        .clicked()
                    {
                        if self.uninstall_mode {
                            self.begin_uninstall();
                        } else {
                            self.begin_install();
                        }
                    }
                });
            });
            return;
        }

        // Idle (or pre-start error) footer
        if self.uninstall_mode {
            let (left_w, right_w) = footer_button_widths(w, narrow, 128.0, 212.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, p, "Отмена", true, left_w, btn_h).clicked() {
                    let ctx = ui.ctx().clone();
                    self.request_close(&ctx);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, p, "Удалить Nimbo", true, true, right_w, btn_h).clicked()
                    {
                        self.begin_uninstall();
                    }
                });
            });
        } else {
            let existing = self
                .install_probe
                .as_ref()
                .is_some_and(|pr| pr.existing_install);
            let can_install = !self.install_dir.trim().is_empty();
            let action_label = if existing {
                "Установить обновление"
            } else {
                "Установить Nimbo"
            };
            let (left_w, right_w) = footer_button_widths(w, narrow, 128.0, 240.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, p, "Закрыть", true, left_w, btn_h).clicked() {
                    let ctx = ui.ctx().clone();
                    self.request_close(&ctx);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, p, action_label, can_install, false, right_w, btn_h)
                        .clicked()
                    {
                        self.begin_install();
                    }
                });
            });
        }
    }
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

fn footer_button_widths(avail_w: f32, narrow: bool, left_pref: f32, right_pref: f32) -> (f32, f32) {
    let gap = 12.0;
    if narrow || left_pref + right_pref + gap > avail_w {
        let left = ((avail_w - gap) * 0.38).max(88.0);
        let right = (avail_w - gap - left).max(120.0);
        (left, right)
    } else {
        (left_pref, right_pref)
    }
}

fn surface_card(ui: &mut Ui, p: &SetupPalette, margin: Margin, add: impl FnOnce(&mut Ui)) {
    let target_w = ui.available_width();
    let resp = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(margin)
        .show(ui, |ui| {
            let inner = (target_w - f32::from(margin.left + margin.right)).max(120.0);
            ui.set_min_width(inner);
            ui.set_max_width(inner);
            add(ui);
        });
    paint_installer_snow_cap(ui, p, resp.response.id, resp.response.rect, 16.0);
}

fn card_hairline(ui: &mut Ui, p: &SetupPalette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    let inset = 16.0_f32.min(w * 0.1);
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.left() + inset, rect.top()),
            Pos2::new(rect.right() - inset, rect.bottom()),
        ),
        CornerRadius::ZERO,
        with_alpha(p.border, 160),
    );
}

fn paint_status_inline(ui: &mut Ui, p: &SetupPalette, text: &str, dot_color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(11.0, 500), p.muted);
    let w = galley.size().x + 14.0;
    let h = 22.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().circle_filled(
        Pos2::new(rect.left() + 4.0, rect.center().y),
        3.0,
        dot_color,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5),
        galley,
        p.muted,
    );
}

fn install_path_row(
    ui: &mut Ui,
    p: &SetupPalette,
    install_dir: &mut String,
    enabled: bool,
    compact_h: bool,
) -> bool {
    let w = ui.available_width().max(180.0);
    let h = if compact_h { 70.0 } else { 82.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    // Top micro-label aligned with card content
    let inner_left = rect.left() + 18.0;
    let inner_right = rect.right() - 18.0;
    let label_galley = ui.painter().layout_no_wrap(
        "Папка установки".to_owned(),
        sans(if compact_h { 11.0 } else { 11.5 }, 600),
        p.muted,
    );
    let label_y = rect.top() + if compact_h { 8.0 } else { 11.0 };
    ui.painter().galley(
        Pos2::new(inner_left, label_y),
        label_galley.clone(),
        p.muted,
    );

    // Single clean unified pill input (folder icon + editable path + inline Browse button) — zero underline clutter!
    let field_top = label_y + label_galley.size().y + if compact_h { 6.0 } else { 8.0 };
    let field_h = if compact_h { 34.0 } else { 38.0 };
    let field_rect = Rect::from_min_max(
        Pos2::new(inner_left, field_top),
        Pos2::new(inner_right, field_top + field_h),
    );

    let btn_w = if w < 380.0 {
        70.0
    } else if compact_h {
        82.0
    } else {
        88.0
    };
    let btn_h = if compact_h { 26.0 } else { 30.0 };
    let btn_rect = Rect::from_min_size(
        Pos2::new(
            field_rect.right() - 4.0 - btn_w,
            field_rect.center().y - btn_h * 0.5,
        ),
        Vec2::new(btn_w, btn_h),
    );
    let edit_left = field_rect.left() + 34.0;
    let edit_right = (btn_rect.left() - 8.0).max(edit_left + 40.0);
    let edit_h = 18.0;
    let edit_rect = Rect::from_min_max(
        Pos2::new(edit_left, field_rect.center().y - edit_h * 0.5 + 1.0),
        Pos2::new(edit_right, field_rect.center().y + edit_h * 0.5 + 1.0),
    );

    // Paint input container first; highlight border cleanly when focused
    let field_hovered = ui.rect_contains_pointer(field_rect);
    let edit_id = ui.make_persistent_id("nimbo_install_path_edit");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let field_stroke = if focused {
        Stroke::new(1.5, p.primary)
    } else if field_hovered {
        Stroke::new(1.0, p.border_strong)
    } else {
        Stroke::new(1.0, p.border)
    };
    ui.painter().rect(
        field_rect,
        CornerRadius::same(10),
        p.surface_elev,
        field_stroke,
        StrokeKind::Inside,
    );
    paint_folder_icon(
        ui.painter(),
        Pos2::new(field_rect.left() + 17.0, field_rect.center().y),
        p.primary,
    );

    let mut edit_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let _edit_resp = edit_ui
        .add_enabled_ui(enabled, |ui| {
            ui.add_sized(
                edit_rect.size(),
                egui::TextEdit::singleline(install_dir)
                    .id(edit_id)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(sans(12.5, 500))
                    .text_color(p.text),
            )
        })
        .inner;

    inline_action_button(ui, p, btn_rect, "Обзор…", enabled).clicked()
}

fn readonly_path_row(ui: &mut Ui, p: &SetupPalette, label: &str, path: &str, danger_tint: bool) {
    let w = ui.available_width().max(180.0);
    let h = 58.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        Vec2::splat(28.0),
    );
    let icon_bg = if danger_tint {
        with_alpha(p.danger, 24)
    } else {
        p.surface_elev
    };
    let icon_fg = if danger_tint { p.danger } else { p.primary };
    ui.painter()
        .rect_filled(icon_rect, CornerRadius::same(8), icon_bg);
    paint_folder_icon(ui.painter(), icon_rect.center(), icon_fg);

    let text_left = icon_rect.right() + 12.0;
    let text_right = (rect.right() - 16.0).max(text_left + 40.0);
    let label_galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), sans(10.5, 500), p.muted);
    let label_y = rect.top() + 10.0;
    ui.painter()
        .galley(Pos2::new(text_left, label_y), label_galley.clone(), p.muted);

    let clip = Rect::from_min_max(
        Pos2::new(text_left, label_y + label_galley.size().y + 2.0),
        Pos2::new(text_right, rect.bottom() - 8.0),
    );
    let path_galley = ui
        .painter()
        .layout_no_wrap(path.to_owned(), sans(12.5, 500), p.text);
    ui.painter().with_clip_rect(clip).galley(
        Pos2::new(text_left, clip.top() + 1.0),
        path_galley,
        p.text,
    );
}

fn render_error_box(ui: &mut Ui, p: &SetupPalette, error: &str) {
    let fill = with_alpha(p.danger, 22);
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, with_alpha(p.danger, 130)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                let c = icon_r.center();
                ui.painter()
                    .circle_stroke(c, 7.5, Stroke::new(1.5, p.danger));
                ui.painter().line_segment(
                    [Pos2::new(c.x, c.y - 3.5), Pos2::new(c.x, c.y + 0.8)],
                    Stroke::new(1.6, p.danger),
                );
                ui.painter()
                    .circle_filled(Pos2::new(c.x, c.y + 3.6), 1.1, p.danger);
                ui.add(
                    egui::Label::new(RichText::new(error).font(sans(12.0, 400)).color(p.text))
                        .wrap(),
                );
            });
        });
}

fn render_location_card(ui: &mut Ui, p: &SetupPalette, label: &str, path: &str) {
    let card_w = ui.available_width().min(560.0);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width((card_w - 32.0).max(160.0));
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(label).font(sans(10.0, 600)).color(p.muted));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_folder_icon(ui.painter(), ir.center(), p.muted);
                    ui.add(
                        egui::Label::new(RichText::new(path).font(sans(12.5, 400)).color(p.text))
                            .wrap(),
                    );
                });
            });
        });
}

#[derive(Clone, Copy)]
enum OptionIcon {
    Menu,
    Desktop,
    Launch,
    Data,
}

#[allow(clippy::too_many_arguments)]
fn option_switch_row(
    ui: &mut Ui,
    p: &SetupPalette,
    id_salt: &str,
    icon: OptionIcon,
    label: &str,
    subtitle: Option<(&str, Color32)>,
    checked: &mut bool,
    enabled: bool,
    danger_on: bool,
    compact_h: bool,
) -> egui::Response {
    let w = ui.available_width().max(160.0);
    let alpha = if enabled { 1.0 } else { 0.45 };
    let track_w = 40.0;
    let track_h = 23.0;
    let text_left_offset = 60.0;
    let text_max_w = (w - text_left_offset - track_w - 30.0).max(60.0);
    let title_color = p.text.gamma_multiply(alpha);
    let title_galley = ui.painter().layout(
        label.to_owned(),
        sans(
            if compact_h { 13.0 } else { 14.0 },
            if subtitle.is_some() { 600 } else { 500 },
        ),
        title_color,
        text_max_w,
    );
    let sub_layout = subtitle.map(|(sub_str, sub_col)| {
        let sub_color = sub_col.gamma_multiply(alpha);
        let galley = ui.painter().layout(
            sub_str.to_owned(),
            sans(if compact_h { 11.5 } else { 12.0 }, 400),
            sub_color,
            text_max_w,
        );
        (galley, sub_color)
    });
    let h = if let Some((ref sub_galley, _)) = sub_layout {
        (title_galley.size().y + 3.0 + sub_galley.size().y + if compact_h { 20.0 } else { 26.0 })
            .max(if compact_h { 58.0 } else { 68.0 })
    } else {
        (title_galley.size().y + if compact_h { 26.0 } else { 34.0 }).max(if compact_h {
            48.0
        } else {
            58.0
        })
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());

    if enabled && resp.hovered() {
        let hover_rect = rect.shrink2(Vec2::new(6.0, 3.0));
        ui.painter().rect_filled(
            hover_rect,
            CornerRadius::same(10),
            with_alpha(p.surface_elev, if p.dark { 210 } else { 190 }),
        );
    }

    // Left subtle vector icon inside a soft 28x28 tile
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        Vec2::splat(28.0),
    );
    let icon_bg = if *checked && danger_on && enabled {
        with_alpha(p.danger, 32)
    } else {
        p.surface_elev
    };
    let icon_fg = if *checked && danger_on && enabled {
        p.danger
    } else if *checked && enabled {
        p.text
    } else {
        p.muted
    }
    .gamma_multiply(alpha);

    ui.painter()
        .rect_filled(icon_rect, CornerRadius::same(8), icon_bg);
    paint_option_icon(ui.painter(), icon_rect.center(), icon, icon_fg);

    // Right toggle switch with smooth egui animation
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - 16.0 - track_w * 0.5, rect.center().y),
        Vec2::new(track_w, track_h),
    );
    let anim = ui
        .ctx()
        .animate_bool_responsive(ui.make_persistent_id(id_salt), *checked);
    let on_color = if danger_on { p.danger } else { p.primary };
    let on_knob = if danger_on {
        contrast_ink(p.danger)
    } else {
        p.on_primary
    };
    let track_fill = lerp_color(p.surface_elev, on_color, anim).gamma_multiply(alpha);
    let track_border = lerp_color(p.border_strong, on_color, anim).gamma_multiply(alpha);
    ui.painter().rect(
        track,
        CornerRadius::same(11),
        track_fill,
        Stroke::new(1.0, track_border),
        StrokeKind::Inside,
    );
    let knob_x = egui::lerp((track.left() + 11.0)..=(track.right() - 11.0), anim);
    let knob_col = lerp_color(p.muted, on_knob, anim).gamma_multiply(alpha);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, track.center().y), 7.5, knob_col);

    // Title & optional subtitle
    let text_left = icon_rect.right() + 12.0;
    if let Some((sub_galley, sub_color)) = sub_layout {
        let total_text_h = title_galley.size().y + 3.0 + sub_galley.size().y;
        let top_y = rect.center().y - total_text_h * 0.5;
        ui.painter().galley(
            Pos2::new(text_left, top_y),
            title_galley.clone(),
            title_color,
        );
        ui.painter().galley(
            Pos2::new(text_left, top_y + title_galley.size().y + 3.0),
            sub_galley,
            sub_color,
        );
    } else {
        ui.painter().galley(
            Pos2::new(text_left, rect.center().y - title_galley.size().y * 0.5),
            title_galley,
            title_color,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if enabled && resp.clicked() {
        *checked = !*checked;
    }
    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix =
        |x: u8, y: u8| -> u8 { (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn inline_action_button(
    ui: &mut Ui,
    p: &SetupPalette,
    rect: Rect,
    text: &str,
    enabled: bool,
) -> egui::Response {
    let resp = ui.interact(rect, ui.make_persistent_id(text), Sense::click());
    let hovered = enabled && resp.hovered();
    let fill = if hovered {
        with_alpha(p.primary, if p.dark { 34 } else { 22 })
    } else {
        p.surface_elev
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    if hovered {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0, with_alpha(p.primary, 95)),
            StrokeKind::Inside,
        );
    }
    let fg = if !enabled {
        p.muted
    } else if hovered {
        p.primary
    } else {
        p.text
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(12.0, 500), fg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn primary_button(
    ui: &mut Ui,
    p: &SetupPalette,
    text: &str,
    enabled: bool,
    danger: bool,
    width: f32,
    height: f32,
) -> egui::Response {
    let bg = if !enabled {
        p.surface_elev
    } else if danger {
        p.danger
    } else {
        p.primary
    };
    let fg = if !enabled {
        p.muted
    } else if danger {
        contrast_ink(p.danger)
    } else {
        p.on_primary
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let draw_bg = if enabled && resp.is_pointer_button_down_on() {
        bg.gamma_multiply(0.82)
    } else if enabled && resp.hovered() {
        bg.gamma_multiply(0.92)
    } else {
        bg
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(11), draw_bg);
    if !enabled {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(13.5, 700), fg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
    paint_installer_snow_cap(ui, p, resp.id, rect, 11.0);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn ghost_button(
    ui: &mut Ui,
    p: &SetupPalette,
    text: &str,
    enabled: bool,
    width: f32,
    height: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let fill = if enabled && resp.hovered() {
        p.surface_elev
    } else {
        p.surface
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        fill,
        Stroke::new(
            1.0,
            if enabled && resp.hovered() {
                p.border_strong
            } else {
                p.border
            },
        ),
        StrokeKind::Inside,
    );
    let fg = if enabled { p.text } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(13.0, 500), fg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
    paint_installer_snow_cap(ui, p, resp.id, rect, 11.0);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn paint_progress_track(ui: &mut Ui, p: &SetupPalette, ratio: f32, accent: Color32) {
    let w = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 8.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        p.surface_elev,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_w = (rect.width() * clamped).max(if clamped > 0.0 { 8.0 } else { 0.0 });
    if fill_w > 0.0 {
        let fill_rect =
            Rect::from_min_size(rect.min, Vec2::new(fill_w.min(rect.width()), rect.height()));
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(4), accent);
        // Subtle glow dot at leading edge while in progress
        if clamped > 0.02 && clamped < 0.99 {
            ui.painter().circle_filled(
                Pos2::new(fill_rect.right() - 4.0, fill_rect.center().y),
                7.0,
                with_alpha(accent, 45),
            );
        }
    }
}

fn paint_timeline_node(
    painter: &egui::Painter,
    p: &SetupPalette,
    center: Pos2,
    index: usize,
    state: StepState,
    accent: Color32,
    time: f32,
) {
    let r = 10.5;
    match state {
        StepState::Done => {
            painter.circle_filled(center, r, with_alpha(p.success, 34));
            painter.circle_stroke(center, r, Stroke::new(1.2, with_alpha(p.success, 150)));
            paint_check(painter, center, 4.6, p.success, 1.8);
        }
        StepState::Failed => {
            painter.circle_filled(center, r, with_alpha(p.danger, 34));
            painter.circle_stroke(center, r, Stroke::new(1.2, with_alpha(p.danger, 165)));
            let d = 3.2;
            painter.line_segment(
                [
                    Pos2::new(center.x - d, center.y - d),
                    Pos2::new(center.x + d, center.y + d),
                ],
                Stroke::new(1.8, p.danger),
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + d, center.y - d),
                    Pos2::new(center.x - d, center.y + d),
                ],
                Stroke::new(1.8, p.danger),
            );
        }
        StepState::Running => {
            painter.circle_filled(center, r, with_alpha(accent, 26));
            painter.circle_stroke(center, r, Stroke::new(1.2, with_alpha(accent, 80)));
            // Smooth spinning arc
            let start = time * 4.5;
            let arc_len = std::f32::consts::PI * 1.15;
            let steps = 14;
            let mut pts = Vec::with_capacity(steps + 1);
            for k in 0..=steps {
                let a = start + (k as f32 / steps as f32) * arc_len;
                pts.push(Pos2::new(
                    center.x + a.cos() * 5.8,
                    center.y + a.sin() * 5.8,
                ));
            }
            painter.add(Shape::line(pts, Stroke::new(1.8, accent)));
        }
        StepState::Queued => {
            painter.circle_filled(center, r, p.surface_elev);
            painter.circle_stroke(center, r, Stroke::new(1.0, p.border));
            let g = painter.layout_no_wrap((index + 1).to_string(), sans(10.0, 600), p.muted);
            painter.galley(center - g.size() * 0.5, g, p.muted);
        }
    }
}

fn paint_folder_icon(painter: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.3, color);
    // Folder outline (tab + body)
    let pts = vec![
        Pos2::new(c.x - 6.5, c.y - 4.5),
        Pos2::new(c.x - 1.8, c.y - 4.5),
        Pos2::new(c.x - 0.3, c.y - 2.6),
        Pos2::new(c.x + 6.5, c.y - 2.6),
        Pos2::new(c.x + 6.5, c.y + 4.8),
        Pos2::new(c.x - 6.5, c.y + 4.8),
        Pos2::new(c.x - 6.5, c.y - 4.5),
    ];
    painter.add(Shape::line(pts, st));
}

fn paint_option_icon(painter: &egui::Painter, c: Pos2, icon: OptionIcon, color: Color32) {
    let st = Stroke::new(1.35, color);
    match icon {
        OptionIcon::Menu => {
            // 2x2 crisp Start grid
            for (dx, dy) in [(-4.8, -4.8), (1.0, -4.8), (-4.8, 1.0), (1.0, 1.0)] {
                painter.rect_stroke(
                    Rect::from_min_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(3.8)),
                    CornerRadius::same(1),
                    st,
                    StrokeKind::Inside,
                );
            }
        }
        OptionIcon::Desktop => {
            // Minimal monitor + stand
            painter.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x, c.y - 1.2), Vec2::new(12.0, 8.5)),
                CornerRadius::same(2),
                st,
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - 3.0, c.y + 5.2),
                    Pos2::new(c.x + 3.0, c.y + 5.2),
                ],
                st,
            );
            painter.line_segment([Pos2::new(c.x, c.y + 3.0), Pos2::new(c.x, c.y + 5.2)], st);
        }
        OptionIcon::Launch => {
            // Crisp play triangle
            let pts = vec![
                Pos2::new(c.x - 3.5, c.y - 5.0),
                Pos2::new(c.x + 5.0, c.y),
                Pos2::new(c.x - 3.5, c.y + 5.0),
                Pos2::new(c.x - 3.5, c.y - 5.0),
            ];
            painter.add(Shape::line(pts, st));
        }
        OptionIcon::Data => {
            // Trash/storage outline
            painter.line_segment(
                [
                    Pos2::new(c.x - 5.5, c.y - 3.6),
                    Pos2::new(c.x + 5.5, c.y - 3.6),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - 2.2, c.y - 5.4),
                    Pos2::new(c.x + 2.2, c.y - 5.4),
                ],
                st,
            );
            painter.rect_stroke(
                Rect::from_min_max(
                    Pos2::new(c.x - 4.2, c.y - 3.6),
                    Pos2::new(c.x + 4.2, c.y + 5.4),
                ),
                CornerRadius::same(1),
                st,
                StrokeKind::Inside,
            );
        }
    }
}

fn paint_check(painter: &egui::Painter, center: Pos2, scale: f32, color: Color32, width: f32) {
    let pts = vec![
        Pos2::new(center.x - scale * 0.85, center.y + scale * 0.05),
        Pos2::new(center.x - scale * 0.18, center.y + scale * 0.72),
        Pos2::new(center.x + scale * 0.90, center.y - scale * 0.62),
    ];
    painter.add(Shape::line(pts, Stroke::new(width, color)));
}

fn paint_clean_backdrop(ui: &Ui, rect: Rect, p: &SetupPalette, uninstall_mode: bool) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.bg);
    // Subtle radial top accent glow so non-seasonal dark/light themes still feel refined.
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let glow_color = if uninstall_mode { p.danger } else { p.primary };
    let glow_alpha = if p.dark { 0.055 } else { 0.035 };
    let center = Pos2::new(rect.center().x, rect.top());
    let rx = rect.width() * 0.60;
    let ry = rect.height() * 0.42;
    let mut glow = egui::Mesh::default();
    glow.colored_vertex(center, glow_color.gamma_multiply(glow_alpha));
    let segments = 28;
    for step in 0..=segments {
        let angle = step as f32 / segments as f32 * std::f32::consts::PI;
        glow.colored_vertex(
            Pos2::new(center.x + angle.cos() * rx, center.y + angle.sin() * ry),
            Color32::TRANSPARENT,
        );
    }
    for step in 0..segments {
        glow.add_triangle(0, step + 1, step + 2);
    }
    painter.add(Shape::mesh(glow));
}

fn seasonal_noise(index: usize, salt: usize) -> f32 {
    let x = (index as f32 * 12.9898 + salt as f32 * 78.233).sin() * 43_758.547;
    x - x.floor()
}

fn paint_seasonal_backdrop(ui: &Ui, rect: Rect, p: &SetupPalette) {
    // Matches Nimbo's winter pine-charcoal (dark) and warm parchment (light) New Year palette.
    let stops = if p.dark && p.bg != Color32::BLACK {
        [
            Color32::from_rgb(0x0b, 0x0e, 0x0d),
            Color32::from_rgb(0x11, 0x18, 0x15),
            Color32::from_rgb(0x07, 0x0a, 0x09),
        ]
    } else if !p.dark {
        [
            Color32::from_rgb(0xfa, 0xf7, 0xf1),
            Color32::from_rgb(0xf4, 0xef, 0xe4),
            Color32::from_rgb(0xec, 0xe4, 0xd4),
        ]
    } else {
        [Color32::BLACK; 3]
    };
    let mid_y = rect.top() + rect.height() * 0.45;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), stops[0]);
    mesh.colored_vertex(rect.right_top(), stops[0]);
    mesh.colored_vertex(Pos2::new(rect.left(), mid_y), stops[1]);
    mesh.colored_vertex(Pos2::new(rect.right(), mid_y), stops[1]);
    mesh.colored_vertex(rect.left_bottom(), stops[2]);
    mesh.colored_vertex(rect.right_bottom(), stops[2]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 5, 4);
    ui.painter().add(Shape::mesh(mesh));

    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let center = Pos2::new(rect.center().x, rect.top());
    let rx = rect.width() * 0.56;
    let ry = rect.height() * 0.44;
    let mut glow = egui::Mesh::default();
    glow.colored_vertex(
        center,
        p.garland_gold
            .gamma_multiply(if p.dark { 0.08 } else { 0.12 }),
    );
    let segments = 32;
    for step in 0..=segments {
        let angle = step as f32 / segments as f32 * std::f32::consts::PI;
        glow.colored_vertex(
            Pos2::new(center.x + angle.cos() * rx, center.y + angle.sin() * ry),
            Color32::TRANSPARENT,
        );
    }
    for step in 0..segments {
        glow.add_triangle(0, step + 1, step + 2);
    }
    painter.add(Shape::mesh(glow));

    let snow_color = if p.dark {
        Color32::from_rgb(0xf8, 0xf5, 0xee)
    } else {
        p.muted
    };
    let time = ui.ctx().input(|i| i.time) as f32;

    // Subtle winter pine silhouettes framing the bottom corners.
    let tree_fill = if p.dark {
        Color32::from_rgba_unmultiplied(0x1b, 0x33, 0x27, 130)
    } else {
        Color32::from_rgba_unmultiplied(0x14, 0x66, 0x42, 32)
    };
    for &(x_norm, tree_h, half_w) in &[(0.055_f32, 86.0_f32, 34.0_f32), (0.945, 92.0, 36.0)] {
        let bx = rect.left() + rect.width() * x_norm;
        let by = rect.bottom();
        for tier in 0..3 {
            let t = tier as f32;
            let top = by - tree_h * (1.0 - t * 0.25);
            let bot = by - tree_h * (0.46 - t * 0.23);
            let hw = half_w * (0.48 + t * 0.28);
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(bx, top),
                    Pos2::new(bx + hw, bot),
                    Pos2::new(bx - hw, bot),
                ],
                tree_fill,
                Stroke::NONE,
            ));
        }
        let star = Pos2::new(bx, by - tree_h - 2.0);
        painter.circle_filled(star, 4.5, p.garland_gold.gamma_multiply(0.24));
        painter.circle_filled(star, 1.8, p.garland_gold.gamma_multiply(0.85));
    }

    let count = ((rect.width() * rect.height()) / 7_500.0)
        .round()
        .clamp(44.0, 84.0) as usize;
    let pointer = ui.ctx().pointer_latest_pos();
    for index in 0..count {
        let base_x = seasonal_noise(index, 11);
        let base_y = seasonal_noise(index, 22);
        let depth = seasonal_noise(index, 77);
        let speed = 0.048 + seasonal_noise(index, 33) * 0.068;
        let y_norm = (base_y + time * speed).rem_euclid(1.0);
        let sway_speed = 0.62 + seasonal_noise(index, 44) * 0.65;
        let sway_phase = seasonal_noise(index, 55) * std::f32::consts::TAU;
        let sway_amp = 5.0 + seasonal_noise(index, 66) * 10.0;
        let mut x =
            rect.left() + base_x * rect.width() + (time * sway_speed + sway_phase).sin() * sway_amp;
        let mut y = rect.top() + y_norm * rect.height();
        if let Some(pt) = pointer {
            let d = Vec2::new(x - pt.x, y - pt.y);
            let dist = d.length();
            if dist > 1.0 && dist < 68.0 {
                let push = (1.0 - dist / 68.0).powi(2) * 16.0;
                x += (d.x / dist) * push;
                y += (d.y / dist) * push * 0.5;
            }
        }
        let radius = 0.9 + depth * 1.25;
        let alpha = if p.dark {
            0.22 + seasonal_noise(index, 88) * 0.34
        } else {
            0.18 + seasonal_noise(index, 88) * 0.24
        };
        if depth > 0.52 {
            painter.circle_filled(
                Pos2::new(x, y),
                radius * 2.1,
                snow_color.gamma_multiply(alpha * 0.26),
            );
        }
        painter.circle_filled(Pos2::new(x, y), radius, snow_color.gamma_multiply(alpha));
    }

    // Foreground 6-point crystal snowflakes.
    for idx in 0..18usize {
        let base_x = seasonal_noise(idx + 100, 13);
        let speed = 0.055 + seasonal_noise(idx + 100, 29) * 0.065;
        let y_norm = (seasonal_noise(idx + 100, 19) + time * speed).rem_euclid(1.0);
        let sway =
            (time * 0.85 + seasonal_noise(idx + 100, 37) * std::f32::consts::TAU).sin() * 13.0;
        let center = Pos2::new(
            rect.left() + base_x * rect.width() + sway,
            rect.top() + y_norm * rect.height(),
        );
        let r = 3.6 + seasonal_noise(idx + 100, 53) * 2.8;
        let spin = time * 0.48 + seasonal_noise(idx + 100, 61) * std::f32::consts::TAU;
        let c = snow_color.gamma_multiply(if p.dark { 0.34 } else { 0.24 });
        let st = Stroke::new(1.0, c);
        for arm in 0..6 {
            let a = spin + arm as f32 * (std::f32::consts::PI / 3.0);
            let tip = Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r);
            painter.line_segment([center, tip], st);
            let mid = Pos2::new(center.x + a.cos() * r * 0.6, center.y + a.sin() * r * 0.6);
            for side in [-0.58_f32, 0.58_f32] {
                let ba = a + side;
                painter.line_segment(
                    [
                        mid,
                        Pos2::new(mid.x + ba.cos() * r * 0.34, mid.y + ba.sin() * r * 0.34),
                    ],
                    st,
                );
            }
        }
    }
}

const INSTALLER_SNOW_SEGS: usize = 28;
const INSTALLER_SNOW_COLS: usize = INSTALLER_SNOW_SEGS + 1;
const INSTALLER_SNOW_PUFFS: usize = 20;

#[derive(Clone, Copy, Default)]
struct InstallerSnowParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    radius: f32,
}

#[derive(Clone, Copy)]
struct InstallerSnowCap {
    buckets: [f32; INSTALLER_SNOW_COLS],
    last_time: f64,
    last_brush_time: f64,
    last_pointer: Option<Pos2>,
    particles: [InstallerSnowParticle; INSTALLER_SNOW_PUFFS],
    next_particle: usize,
}

impl Default for InstallerSnowCap {
    fn default() -> Self {
        Self {
            buckets: [1.0; INSTALLER_SNOW_COLS],
            last_time: 0.0,
            last_brush_time: -10.0,
            last_pointer: None,
            particles: [InstallerSnowParticle::default(); INSTALLER_SNOW_PUFFS],
            next_particle: 0,
        }
    }
}

fn brush_installer_snow_buckets(
    buckets: &mut [f32; INSTALLER_SNOW_COLS],
    x0: f32,
    x1: f32,
    from_x: f32,
    to_x: f32,
    radius_px: f32,
    strength: f32,
) -> f32 {
    let span = (x1 - x0).max(1.0);
    let seg_min = from_x.min(to_x);
    let seg_max = from_x.max(to_x);
    let mut cleared = 0.0_f32;
    for (i, slot) in buckets.iter_mut().enumerate() {
        let vx = x0 + span * (i as f32 / INSTALLER_SNOW_SEGS as f32);
        let dist = if vx < seg_min {
            seg_min - vx
        } else if vx > seg_max {
            vx - seg_max
        } else {
            0.0
        };
        if dist < radius_px && *slot > 0.001 {
            let falloff = (1.0 - dist / radius_px).powf(1.45);
            let drop = (*slot * falloff * strength).min(*slot);
            *slot = (*slot - drop).max(0.0);
            cleared += drop;
        }
    }
    cleared
}

fn paint_installer_snow_cap(
    ui: &Ui,
    p: &SetupPalette,
    id: egui::Id,
    rect: Rect,
    corner_radius: f32,
) {
    if !p.seasonal || rect.width() < 56.0 || rect.height() < 24.0 {
        return;
    }
    let inset = (corner_radius * 0.55).clamp(5.0, 14.0);
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    if x1 <= x0 + 16.0 {
        return;
    }

    let state_id = id.with("installer-snow-cap-v2");
    let now = ui.input(|i| i.time);
    let pointer = ui.ctx().pointer_latest_pos();
    let clicked_here =
        pointer.is_some_and(|pt| rect.contains(pt)) && ui.input(|i| i.pointer.primary_pressed());

    let mut st: InstallerSnowCap = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    let dt = if st.last_time > 0.0 {
        (now - st.last_time).clamp(0.0, 0.1) as f32
    } else {
        0.0
    };
    st.last_time = now;

    let mut has_active_particles = false;
    if dt > 0.0 {
        for pt in &mut st.particles {
            if pt.life > 0.0 {
                pt.age += dt;
                if pt.age >= pt.life {
                    pt.life = 0.0;
                } else {
                    pt.x += pt.vx * dt;
                    pt.y += pt.vy * dt;
                    pt.vy += 170.0 * dt;
                    pt.vx *= (1.0 - 1.4 * dt).max(0.0);
                    has_active_particles = true;
                }
            }
        }
    } else {
        has_active_particles = st.particles.iter().any(|pt| pt.life > 0.0);
    }

    let spawn_flakes =
        |st: &mut InstallerSnowCap, origin_x: f32, origin_y: f32, dir_x: f32, count: usize| {
            for k in 0..count {
                let slot = st.next_particle % INSTALLER_SNOW_PUFFS;
                st.next_particle = st.next_particle.wrapping_add(1);
                let n1 = seasonal_noise(slot + k * 7, 17);
                let n2 = seasonal_noise(slot + k * 11, 23);
                let n3 = seasonal_noise(slot + k * 13, 31);
                let ang = (n1 - 0.5) * 2.2 - std::f32::consts::FRAC_PI_2;
                let spd = 22.0 + n2 * 40.0;
                st.particles[slot] = InstallerSnowParticle {
                    x: origin_x + (n3 - 0.5) * 10.0,
                    y: origin_y,
                    vx: ang.cos() * spd + dir_x * 4.2,
                    vy: ang.sin() * spd * 0.65 - 10.0,
                    age: 0.0,
                    life: 0.45 + n2 * 0.30,
                    radius: 1.3 + n3 * 1.7,
                };
            }
        };

    let brush_zone = Rect::from_min_max(
        Pos2::new(rect.left() - 4.0, rect.top() - 9.0),
        Pos2::new(rect.right() + 4.0, (rect.top() + 20.0).min(rect.bottom())),
    );
    let mut brushed = false;
    if let Some(pt) = pointer {
        if clicked_here {
            let cleared =
                brush_installer_snow_buckets(&mut st.buckets, x0, x1, pt.x, pt.x, 22.0, 0.78);
            if cleared > 0.06 {
                spawn_flakes(&mut st, pt.x.clamp(x0, x1), rect.top() + 1.0, 0.0, 5);
                st.last_brush_time = now;
                brushed = true;
                has_active_particles = true;
            }
        }
        if brush_zone.contains(pt) {
            if let Some(prev) = st.last_pointer {
                let delta = pt - prev;
                let dist = delta.length();
                if dist > 1.5 {
                    let strength = (dist / 14.0).clamp(0.30, 0.92);
                    let cleared = brush_installer_snow_buckets(
                        &mut st.buckets,
                        x0,
                        x1,
                        prev.x,
                        pt.x,
                        22.0,
                        strength,
                    );
                    if cleared > 0.04 {
                        let count = (2 + (cleared * 2.5) as usize).min(5);
                        spawn_flakes(
                            &mut st,
                            pt.x.clamp(x0, x1),
                            rect.top() + 1.0,
                            delta.x.clamp(-24.0, 24.0),
                            count,
                        );
                        st.last_brush_time = now;
                        brushed = true;
                        has_active_particles = true;
                    }
                }
            }
            st.last_pointer = Some(pt);
        } else {
            st.last_pointer = None;
        }
    } else {
        st.last_pointer = None;
    }

    let idle_age = (now - st.last_brush_time) as f32;
    let mut any_depleted = false;
    if !brushed && idle_age > 2.4 && dt > 0.0 {
        for slot in &mut st.buckets {
            if *slot < 1.0 {
                *slot = (*slot + dt * 0.056).min(1.0);
                if *slot < 1.0 {
                    any_depleted = true;
                }
            }
        }
    } else {
        any_depleted = st.buckets.iter().any(|&v| v < 0.999);
    }

    if brushed || any_depleted || has_active_particles {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(state_id, st));

    let painter = ui.painter();
    let snow_fill = if p.dark {
        Color32::from_rgba_unmultiplied(0xf7, 0xfa, 0xff, 224)
    } else {
        Color32::from_rgba_unmultiplied(0xdf, 0xec, 0xfc, 232)
    };
    let snow_edge = if p.dark {
        Color32::from_rgba_unmultiplied(0xc9, 0xdf, 0xf8, 120)
    } else {
        Color32::from_rgba_unmultiplied(0x9b, 0xbd, 0xe4, 155)
    };

    if st.buckets.iter().any(|&v| v > 0.02) {
        let span = x1 - x0;
        let seed = (rect.left().round() as usize).wrapping_mul(31) ^ (rect.top().round() as usize);
        let phase = seasonal_noise(seed, 5) * std::f32::consts::TAU;
        let mut mesh = egui::Mesh::default();
        for i in 0..INSTALLER_SNOW_COLS {
            let t = i as f32 / INSTALLER_SNOW_SEGS as f32;
            let x = x0 + span * t;
            let left = st.buckets[i.saturating_sub(1)];
            let mid = st.buckets[i];
            let right = st.buckets[(i + 1).min(INSTALLER_SNOW_SEGS)];
            let local_amt = (left * 0.2 + mid * 0.6 + right * 0.2).clamp(0.0, 1.0);
            let alpha = local_amt.sqrt().clamp(0.0, 1.0);
            let taper = (t * std::f32::consts::PI).sin().max(0.0).powf(0.42);
            let mound = 0.56 + 0.44 * (t * std::f32::consts::PI * 3.0 + phase).sin().abs();
            let drip = 0.42 + 0.58 * (t * std::f32::consts::PI * 5.0 + phase * 1.3).cos().abs();
            let top_y = rect.top() + 0.5 - (5.4 * local_amt * taper * mound);
            let bot_y = rect.top() + 0.8 + (2.4 * local_amt * taper * drip);
            mesh.colored_vertex(Pos2::new(x, top_y), snow_fill.gamma_multiply(alpha));
            mesh.colored_vertex(Pos2::new(x, bot_y), snow_edge.gamma_multiply(alpha));
        }
        for i in 0..INSTALLER_SNOW_SEGS as u32 {
            let v = i * 2;
            mesh.add_triangle(v, v + 2, v + 1);
            mesh.add_triangle(v + 1, v + 2, v + 3);
        }
        painter.add(Shape::mesh(mesh));
    }

    for pt in &st.particles {
        if pt.life > 0.0 {
            let frac = (pt.age / pt.life).clamp(0.0, 1.0);
            let fade = (1.0 - frac).powf(1.4);
            let pr = pt.radius * (1.0 - frac * 0.45);
            painter.circle_filled(Pos2::new(pt.x, pt.y), pr, snow_fill.gamma_multiply(fade));
        }
    }
}

fn paint_santa_hat_mark(ui: &Ui, mark: Rect) {
    let painter = ui.painter();
    let w = mark.width();
    let base_l = Pos2::new(mark.left() - w * 0.06, mark.top() + 3.0);
    let base_r = Pos2::new(mark.left() + w * 0.58, mark.top() - 1.5);
    let peak = Pos2::new(mark.left() + w * 0.16, mark.top() - 11.0);
    let tip = Pos2::new(mark.left() + w * 0.68, mark.top() - 8.0);
    let crimson = Color32::from_rgb(0xdc, 0x35, 0x45);
    painter.add(Shape::convex_polygon(
        vec![base_l, peak, base_r],
        crimson,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![
            peak,
            tip,
            Pos2::new((base_r.x + tip.x) * 0.52, (base_r.y + tip.y) * 0.52),
        ],
        crimson,
        Stroke::NONE,
    ));
    let snow = Color32::from_rgb(0xf8, 0xf5, 0xee);
    painter.line_segment([base_l, base_r], Stroke::new(3.8, snow));
    painter.circle_filled(base_l, 1.9, snow);
    painter.circle_filled(base_r, 1.9, snow);
    painter.circle_filled(tip, 2.6, snow);
}

fn paint_seasonal_top(ui: &Ui, rect: Rect, p: &SetupPalette) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let time = ui.ctx().input(|i| i.time) as f32;
    let arch_w = 104.0_f32;
    let arch_count = ((rect.width() / arch_w).ceil() as usize).max(1);
    let step_w = rect.width() / arch_count as f32;
    let top_y = rect.top() + 1.0;
    let sag = (rect.height() * 0.44).clamp(6.0, 9.5);
    let wire_color = Color32::from_rgba_unmultiplied(0x3e, 0x59, 0x4a, 155);
    let colors = [
        p.garland_gold,
        p.garland_ice,
        Color32::from_rgb(0x4a, 0xde, 0x80),
        Color32::from_rgb(0xff, 0xf3, 0xd6),
    ];

    let samples = arch_count * 12;
    let mut wire_pts = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let arch_pos = (i % 12) as f32 / 12.0;
        let f = if i == samples { 0.0 } else { arch_pos };
        let x = rect.left() + (i as f32 / samples as f32) * rect.width();
        let drop = (std::f32::consts::PI * f).sin() * sag;
        wire_pts.push(Pos2::new(x, top_y + drop));
    }
    painter.add(Shape::line(wire_pts, Stroke::new(1.2, wire_color)));

    for k in 0..arch_count {
        for (slot, frac) in [(0usize, 0.25_f32), (1, 0.50), (2, 0.75)] {
            let seed = k * 3 + slot;
            let speed = 0.75 + seasonal_noise(seed, 3) * 0.65;
            let phase = seasonal_noise(seed, 4) * std::f32::consts::TAU;
            let pulse = 0.70 + 0.30 * ((time * speed + phase).sin() * 0.5 + 0.5);
            let pos = Pos2::new(
                rect.left() + (k as f32 + frac) * step_w,
                top_y + (std::f32::consts::PI * frac).sin() * sag + 1.2,
            );
            let bulb = colors[seed % colors.len()];
            let r = if slot == 1 { 2.1 } else { 1.6 };
            painter.circle_filled(pos, r * 2.8, bulb.gamma_multiply(0.18 * pulse));
            painter.circle_filled(pos, r, bulb.gamma_multiply(0.90 * pulse));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    fn sample_install_probe(existing: bool) -> InstallerProbe {
        InstallerProbe {
            default_install_dir: r"C:\Users\User\AppData\Local\Programs\Nimbo".into(),
            product_version: env!("CARGO_PKG_VERSION").into(),
            product_arch: "Windows x64".into(),
            platform: "windows".into(),
            existing_install: existing,
            helper_installed: existing,
            helper_running: existing,
        }
    }

    fn sample_uninstall_probe(user_data_present: bool) -> UninstallerProbe {
        UninstallerProbe {
            install_dir: r"C:\Users\User\AppData\Local\Programs\Nimbo".into(),
            product_version: env!("CARGO_PKG_VERSION").into(),
            product_arch: "Windows x64".into(),
            platform: "windows".into(),
            helper_installed: true,
            helper_running: true,
            user_data_dir: r"C:\Users\User\AppData\Roaming\Nimbo".into(),
            user_data_present,
        }
    }

    #[test]
    fn fit_window_to_monitor_adapts_to_all_screens() {
        // Large & standard displays open generously at 820x620.
        assert_eq!(
            fit_window_to_monitor(Vec2::new(2560.0, 1440.0)),
            Vec2::new(820.0, 620.0)
        );
        assert_eq!(
            fit_window_to_monitor(Vec2::new(1920.0, 1080.0)),
            Vec2::new(820.0, 620.0)
        );
        assert_eq!(
            fit_window_to_monitor(Vec2::new(1536.0, 864.0)),
            Vec2::new(820.0, 620.0)
        );
        assert_eq!(
            fit_window_to_monitor(Vec2::new(1280.0, 720.0)),
            Vec2::new(820.0, 620.0)
        );
        assert_eq!(
            fit_window_to_monitor(Vec2::new(1366.0, 768.0)),
            Vec2::new(820.0, 620.0)
        );

        // 1366x768 @ 125% (~1093x614 pt): smoothly fits height.
        let s_1366_125 = fit_window_to_monitor(Vec2::new(1093.0, 614.0));
        assert_eq!(s_1366_125, Vec2::new(820.0, 518.0));
        assert!(s_1366_125.y <= 614.0 - 96.0);

        // 1280x720 @ 150% (~853x480 pt): stays inside taskbar + titlebar budget.
        let s_720_150 = fit_window_to_monitor(Vec2::new(853.0, 480.0));
        assert_eq!(s_720_150, Vec2::new(805.0, 384.0));

        // Degenerate / invalid monitor reports fall back safely.
        assert_eq!(fit_window_to_monitor(Vec2::ZERO), Vec2::new(820.0, 620.0));
        assert_eq!(
            fit_window_to_monitor(Vec2::new(f32::NAN, 720.0)),
            Vec2::new(820.0, 620.0)
        );
    }

    #[test]
    fn setup_renders_cleanly_across_sizes_and_modes() {
        for (w, h) in [
            (DEFAULT_WINDOW_W, DEFAULT_WINDOW_H),
            (640.0, 518.0),
            (640.0, 480.0),
            (1080.0, 720.0),
            (400.0, 520.0),
            (380.0, 360.0),
        ] {
            for uninstall in [false, true] {
                for mode in ["dark", "light", "black"] {
                    let mut app = SetupApp::new_headless(uninstall);
                    app.theme.theme_mode = Some(mode.into());
                    app.theme.seasonal_theme = Some("new_year".into());
                    if uninstall {
                        app.uninstall_probe = Some(sample_uninstall_probe(true));
                    } else {
                        let p = sample_install_probe(false);
                        app.install_dir = p.default_install_dir.clone();
                        app.install_probe = Some(p);
                    }
                    let mut harness = Harness::builder()
                        .with_size(Vec2::new(w, h))
                        .with_accessibility_check(false)
                        .with_context_setup(|ctx| {
                            install_fonts(ctx);
                            egui_extras::install_image_loaders(ctx);
                        })
                        .build_ui_state(|ui, state| state.show(ui), app);
                    harness.run();
                }
            }
        }
    }

    #[test]
    fn progress_screen_fits_all_six_steps_without_clipping_at_default_size() {
        for (w, h) in [(DEFAULT_WINDOW_W, DEFAULT_WINDOW_H), (640.0, 518.0)] {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Busy;
            app.progress = 18;
            app.steps[0].state = StepState::Done;
            app.steps[1].state = StepState::Running;
            app.steps[1].detail = "Обновляем исполняемые файлы".into();

            let mut harness = Harness::builder()
                .with_size(Vec2::new(w, h))
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    install_fonts(ctx);
                    egui_extras::install_image_loaders(ctx);
                })
                .build_ui_state(|ui, state| state.show(ui), app);
            harness.step();
            harness.step();
            let state = harness.state();
            assert!(
                state.last_body_content_h <= state.last_body_viewport_h + 0.5,
                "progress screen overflowed at {w}x{h}: content={} > viewport={}",
                state.last_body_content_h,
                state.last_body_viewport_h
            );
        }
    }

    #[test]
    fn permission_recovery_requires_consent_and_resets_on_cancel() {
        let mut app = SetupApp::new_headless(false);
        let probe = sample_install_probe(true);
        app.install_dir = probe.default_install_dir.clone();
        app.install_probe = Some(probe);
        app.permission_recovery = true;

        app.begin_repair();
        assert_eq!(app.test_repair_calls, 0);
        assert!(app.permission_recovery);

        app.repair_consent = true;
        app.begin_repair();
        assert_eq!(app.test_repair_calls, 1);

        app.repairing = false;
        app.cancel_repair();
        assert!(!app.permission_recovery);
        assert!(!app.repair_consent);
        assert_eq!(app.phase, Phase::Idle);
        assert_eq!(app.progress, 0);
    }

    #[test]
    fn progress_events_advance_matching_step_and_stop_on_failure() {
        let mut app = SetupApp::new_headless(false);
        app.apply_progress_event(&ProgressEvent {
            is_uninstall: false,
            step: "files",
            state: "running",
            progress: 24,
            detail: "Копируем".into(),
        });
        assert_eq!(app.progress, 24);
        assert_eq!(app.steps[1].state, StepState::Running);

        app.apply_progress_event(&ProgressEvent {
            is_uninstall: false,
            step: "files",
            state: "failed",
            progress: 24,
            detail: "Нет доступа".into(),
        });
        assert_eq!(app.phase, Phase::Failed);
        assert_eq!(app.steps[1].state, StepState::Failed);
        assert_eq!(app.error.as_deref(), Some("Нет доступа"));
    }

    #[test]
    #[ignore = "renders visual preview PNGs to NIMBO_SETUP_PREVIEW_DIR for design inspection"]
    fn render_setup_previews() {
        let out_dir = match std::env::var("NIMBO_SETUP_PREVIEW_DIR") {
            Ok(v) if !v.is_empty() => std::path::PathBuf::from(v),
            _ => return,
        };
        let _ = std::fs::create_dir_all(&out_dir);

        let save = |name: &str, size: Vec2, app: SetupApp| {
            let mut harness = Harness::builder()
                .with_size(size)
                .with_pixels_per_point(2.0)
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    install_fonts(ctx);
                    egui_extras::install_image_loaders(ctx);
                })
                .build_ui_state(|ui, state| state.show(ui), app);
            // Step a few frames so SVG images and animations settle.
            for _ in 0..4 {
                harness.step();
            }
            let image = harness.render().expect("render preview");
            image
                .save(out_dir.join(format!("{name}.png")))
                .expect("save preview png");
        };

        let std_size = Vec2::new(DEFAULT_WINDOW_W, DEFAULT_WINDOW_H);

        // 1. Installer Update (New Year Dark, default 640x560)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            save("01_install_update_ny_dark", std_size, app);
        }

        // 2. Installer Running 18% (New Year Dark, default 640x560 — all 6 steps fully visible)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Busy;
            app.progress = 18;
            app.steps[0].state = StepState::Done;
            app.steps[1].state = StepState::Running;
            app.steps[1].detail = "Обновляем исполняемые файлы".into();
            save("02_install_busy_640x560", std_size, app);
        }

        // 3. Installer Running on compact 1366x768 @ 125% laptop (640x518)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Busy;
            app.progress = 56;
            app.steps[0].state = StepState::Done;
            app.steps[1].state = StepState::Done;
            app.steps[2].state = StepState::Running;
            app.steps[2].detail = "Настройка драйвера Wintun…".into();
            save(
                "03_install_busy_compact_640x518",
                Vec2::new(640.0, 518.0),
                app,
            );
        }

        // 4. Installer Done (New Year Dark, 640x560)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(false);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Done;
            app.progress = 100;
            save("04_install_done_640x560", std_size, app);
        }

        // 5. Uninstaller Ready (New Year Dark, 640x560)
        {
            let mut app = SetupApp::new_headless(true);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            app.uninstall_probe = Some(sample_uninstall_probe(true));
            save("05_uninstall_ready_640x560", std_size, app);
        }

        // 6. Narrow 400x520 responsive check (Running)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Busy;
            app.progress = 42;
            app.steps[0].state = StepState::Done;
            app.steps[1].state = StepState::Running;
            app.steps[1].detail = "Обновляем исполняемые файлы".into();
            save(
                "06_install_busy_narrow_400x520",
                Vec2::new(400.0, 520.0),
                app,
            );
        }

        // 7. Maximized / Large 1040x700 check (centered framed dialog)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.phase = Phase::Busy;
            app.progress = 72;
            app.steps[0].state = StepState::Done;
            app.steps[1].state = StepState::Done;
            app.steps[2].state = StepState::Done;
            app.steps[3].state = StepState::Running;
            app.steps[3].detail = "Запуск системного хелпера".into();
            save(
                "07_install_busy_wide_1040x700",
                Vec2::new(1040.0, 700.0),
                app,
            );
        }

        // 8. Permission Recovery (New Year Dark, 640x560)
        {
            let mut app = SetupApp::new_headless(false);
            app.theme.theme_mode = Some("dark".into());
            app.theme.seasonal_theme = Some("new_year".into());
            let p = sample_install_probe(true);
            app.install_dir = p.default_install_dir.clone();
            app.install_probe = Some(p);
            app.permission_recovery = true;
            app.repair_consent = true;
            save("08_permission_recovery_640x560", std_size, app);
        }
    }
}
