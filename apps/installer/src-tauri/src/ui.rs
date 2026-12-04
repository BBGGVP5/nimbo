//! Pure-Rust installer and uninstaller GUI (`eframe`/`egui`), matching Nimbo's Signal design.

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
            "/../../ui/src/assets/fonts/unbounded-400.ttf"
        )),
    ),
    (
        500,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/assets/fonts/unbounded-500.ttf"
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
            "/../../ui/src/assets/fonts/unbounded-700.ttf"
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

pub fn run(uninstall_mode: bool, _single_instance: crate::SingleInstanceGuard) -> ! {
    let title = if uninstall_mode {
        "Nimbo — Удаление"
    } else {
        "Nimbo Setup"
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1080.0, 680.0])
            .with_min_inner_size([360.0, 520.0])
            .with_decorations(true)
            .with_icon(Arc::new(decode_app_icon())),
        centered: true,
        persist_window: true,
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
                    border: Color32::from_rgb(0xd6, 0xcc, 0xbc),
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
                surface: Color32::from_rgb(0x13, 0x18, 0x16),
                surface_elev: Color32::from_rgb(0x17, 0x1d, 0x1b),
                border: Color32::from_rgb(0x2f, 0x3c, 0x36),
                border_strong: Color32::from_rgb(0x41, 0x52, 0x4a),
                text: Color32::from_rgb(0xf8, 0xf5, 0xee),
                muted: Color32::from_rgb(0xbc, 0xc4, 0xbe),
                primary,
                on_primary: contrast_ink(primary),
                success: Color32::from_rgb(0x5e, 0xe0, 0x9b),
                danger: Color32::from_rgb(0xff, 0x7a, 0x80),
                garland_gold: Color32::from_rgb(0xf2, 0xc9, 0x6b),
                garland_ice: Color32::from_rgb(0xe5, 0x48, 0x4d),
            };
        }

        if mode == "light" {
            let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0x20, 0x20, 0x20));
            return Self {
                dark: false,
                seasonal: false,
                bg: Color32::from_rgb(0xf5, 0xf4, 0xf1),
                surface: Color32::WHITE,
                surface_elev: Color32::from_rgb(0xef, 0xef, 0xec),
                border: Color32::from_rgb(0xde, 0xde, 0xdb),
                border_strong: Color32::from_rgb(0xb9, 0xb9, 0xb5),
                text: Color32::from_rgb(0x20, 0x20, 0x20),
                muted: Color32::from_rgb(0x67, 0x67, 0x67),
                primary,
                on_primary: contrast_ink(primary),
                success: Color32::from_rgb(0x17, 0x6b, 0x47),
                danger: Color32::from_rgb(0xb3, 0x26, 0x1e),
                garland_gold: Color32::TRANSPARENT,
                garland_ice: Color32::TRANSPARENT,
            };
        }

        let black = mode == "black";
        let primary = custom_accent.unwrap_or_else(|| Color32::from_rgb(0xe8, 0xe8, 0xe8));
        Self {
            dark: true,
            seasonal: false,
            bg: if black {
                Color32::from_rgb(0x04, 0x05, 0x0a)
            } else {
                Color32::from_rgb(0x12, 0x12, 0x12)
            },
            surface: if black {
                Color32::from_rgb(0x0a, 0x0b, 0x12)
            } else {
                Color32::from_rgb(0x1c, 0x1c, 0x1c)
            },
            surface_elev: if black {
                Color32::from_rgb(0x10, 0x12, 0x1b)
            } else {
                Color32::from_rgb(0x26, 0x26, 0x26)
            },
            border: if black {
                Color32::from_rgb(0x22, 0x24, 0x2e)
            } else {
                Color32::from_rgb(0x30, 0x30, 0x30)
            },
            border_strong: Color32::from_rgb(0x45, 0x45, 0x45),
            text: Color32::from_rgb(0xf1, 0xf1, 0xf1),
            muted: Color32::from_rgb(0xa0, 0xa0, 0xa0),
            primary,
            on_primary: contrast_ink(primary),
            success: Color32::from_rgb(0x5d, 0xd9, 0xa1),
            danger: Color32::from_rgb(0xff, 0x7a, 0x7a),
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
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::WHITE
    }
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

    pub fn show(&mut self, ui: &mut Ui) {
        self.poll_workers();
        let system_dark = matches!(ui.ctx().theme(), egui::Theme::Dark);
        let p = SetupPalette::from_app_theme(&self.theme, system_dark);
        let visuals = ui.visuals_mut();
        visuals.dark_mode = p.dark;
        visuals.override_text_color = Some(p.text);
        visuals.selection.bg_fill = p.primary;
        visuals.selection.stroke = Stroke::new(1.0, p.on_primary);
        let full = ui.max_rect();
        if p.seasonal {
            paint_seasonal_backdrop(ui, full, &p);
            if self.ctx.is_some() {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
        } else {
            ui.painter().rect_filled(full, CornerRadius::ZERO, p.bg);
        }

        let stacked = full.width() < 760.0;
        if stacked {
            egui::ScrollArea::vertical()
                .id_salt("setup-narrow")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(full.width());
                    self.render_rail_narrow(ui, &p);
                    self.render_panel(ui, &p, true);
                });
        } else {
            let rail_rect = Rect::from_min_size(full.min, Vec2::new(260.0, full.height()));
            let panel_rect = Rect::from_min_max(
                Pos2::new(rail_rect.right(), full.top()),
                full.right_bottom(),
            );
            let mut rail_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rail_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            self.render_rail_wide(&mut rail_ui, &p, rail_rect);

            let mut panel_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(panel_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            self.render_panel(&mut panel_ui, &p, false);
        }

        if p.seasonal {
            let strip = Rect::from_min_max(
                full.min,
                Pos2::new(full.right(), full.top() + 24.0),
            );
            paint_seasonal_top(ui, strip, &p);
        }

        if self.phase == Phase::Busy || self.repairing {
            self.wake();
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    fn render_rail_wide(&self, ui: &mut Ui, p: &SetupPalette, rect: Rect) {
        ui.painter().rect_filled(
            rect,
            CornerRadius::ZERO,
            if p.seasonal && p.dark {
                p.surface.gamma_multiply(0.82)
            } else {
                p.surface
            },
        );
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(rect.right() - 1.0, rect.top()),
                rect.right_bottom(),
            ),
            CornerRadius::ZERO,
            p.border,
        );
        let compact_h = rect.height() < 560.0;
        let pad_x = if compact_h { 20.0 } else { 24.0 };
        let pad_y = if compact_h { 20.0 } else { 32.0 };
        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + pad_x, rect.top() + pad_y),
            Pos2::new(rect.right() - pad_x - 1.0, rect.bottom() - pad_y),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        self.render_brand(&mut child, p);
        child.add_space(if compact_h { 14.0 } else { 28.0 });
        self.render_rail_progress(&mut child, p, false, compact_h);
    }

    fn render_rail_narrow(&self, ui: &mut Ui, p: &SetupPalette) {
        let w = ui.available_width();
        egui::Frame::new()
            .fill(p.surface)
            .inner_margin(Margin::symmetric(16, 16))
            .show(ui, |ui| {
                ui.set_width((w - 32.0).max(200.0));
                self.render_brand(ui, p);
                ui.add_space(12.0);
                self.render_rail_progress(ui, p, true, true);
            });
        let (sep, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
        ui.painter().rect_filled(sep, CornerRadius::ZERO, p.border);
    }

    fn render_brand(&self, ui: &mut Ui, p: &SetupPalette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            ui.painter().rect(
                icon_rect,
                CornerRadius::same(11),
                p.surface_elev,
                Stroke::new(1.0, p.border_strong),
                StrokeKind::Inside,
            );
            static CLOUD_WHITE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            let svg_bytes = CLOUD_WHITE
                .get_or_init(|| CLOUD_SVG_RAW.replace("currentColor", "#ffffff").into_bytes())
                .as_slice();
            let image = egui::Image::from_bytes("bytes://nimbo-cloud-white.svg", svg_bytes)
                .tint(p.text);
            image.paint_at(
                ui,
                Rect::from_center_size(icon_rect.center(), Vec2::splat(24.0)),
            );
            if p.seasonal {
                paint_santa_hat_mark(ui, icon_rect);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("Nimbo")
                        .font(display(24.0, 700))
                        .color(p.text),
                );
                let caption = if self.uninstall_mode {
                    "Удаление"
                } else {
                    "Установщик"
                };
                ui.label(RichText::new(caption).font(sans(12.0, 500)).color(p.muted));
            });
        });
    }

    fn render_rail_progress(&self, ui: &mut Ui, p: &SetupPalette, narrow: bool, compact: bool) {
        let phase_label = if self.uninstall_mode {
            match self.phase {
                Phase::Busy => "Удаление Nimbo",
                Phase::Done => "Готово",
                Phase::Failed => "Нужно внимание",
                Phase::Idle => "Готов к удалению",
            }
        } else {
            match self.phase {
                Phase::Busy => "Установка Nimbo",
                Phase::Done => "Готово",
                Phase::Failed => "Нужно внимание",
                Phase::Idle => "Готов к запуску",
            }
        };
        let running_label = if self.uninstall_mode {
            "Удаление"
        } else {
            "Установка"
        };
        let done_count = self
            .steps
            .iter()
            .filter(|s| s.state == StepState::Done)
            .count();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(phase_label)
                    .font(sans(12.0, 500))
                    .color(p.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}%", self.progress))
                        .font(sans(12.0, 600))
                        .color(p.text),
                );
            });
        });
        ui.add_space(10.0);
        paint_progress_track(ui, p, self.progress as f32 / 100.0);
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("{done_count} / {}", self.steps.len()))
                .font(sans(11.0, 400))
                .color(p.muted),
        );
        ui.add_space(if compact { 12.0 } else { 20.0 });

        if narrow {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                for (idx, step) in self.steps.iter().enumerate() {
                    paint_step_badge(ui, p, idx, step.state);
                }
            });
        } else {
            let gap = if compact { 10.0 } else { 14.0 };
            for (idx, step) in self.steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    paint_step_badge(ui, p, idx, step.state);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new(step.title)
                                .font(sans(12.0, 600))
                                .color(p.text),
                        );
                        let sub = match step.state {
                            StepState::Done => "Готово",
                            StepState::Running => running_label,
                            StepState::Failed => "Ошибка",
                            StepState::Queued => "Ожидает",
                        };
                        ui.label(RichText::new(sub).font(sans(10.5, 400)).color(p.muted));
                    });
                });
                ui.add_space(gap);
            }
        }

        let (_, cur) = self.current_step();
        ui.add_space(if compact { 4.0 } else { 10.0 });
        ui.add(
            egui::Label::new(
                RichText::new(&cur.detail)
                    .font(sans(11.0, 400))
                    .color(p.muted),
            )
            .wrap(),
        );
    }

    fn render_panel(&mut self, ui: &mut Ui, p: &SetupPalette, stacked: bool) {
        let rect = ui.available_rect_before_wrap();
        let compact_h = rect.height() < 600.0 && !stacked;
        let pad_x = if stacked {
            16
        } else {
            (rect.width() * 0.045).clamp(20.0, 40.0).round() as i8
        };
        let pad_y = if compact_h { 18 } else { 24 };
        let inner_body = |ui: &mut Ui, app: &mut Self| {
            let inner_w = ui.available_width();
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing = Vec2::new(10.0, if compact_h { 10.0 } else { 14.0 });

            if app.permission_recovery {
                app.render_permission_recovery(ui, p);
            } else if app.phase == Phase::Done {
                app.render_done(ui, p);
            } else if app.uninstall_mode {
                app.render_uninstall_wizard(ui, p, compact_h);
            } else {
                app.render_install_wizard(ui, p, compact_h, stacked);
            }
        };

        let frame = egui::Frame::new().inner_margin(Margin::symmetric(pad_x, pad_y));
        if stacked {
            frame.show(ui, |ui| inner_body(ui, self));
        } else {
            egui::ScrollArea::vertical()
                .id_salt("setup-panel")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    frame.show(ui, |ui| inner_body(ui, self));
                });
        }
    }

    fn render_permission_recovery(&mut self, ui: &mut Ui, p: &SetupPalette) {
        ui.label(
            RichText::new("Подготовим Windows для Nimbo")
                .font(display(26.0, 700))
                .color(p.text),
        );
        ui.add(
            egui::Label::new(
                RichText::new("Прежняя версия и подписки сохранены. Удалять Nimbo не нужно.")
                    .font(sans(13.0, 400))
                    .color(p.muted),
            )
            .wrap(),
        );

        surface_card(ui, p, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(
                RichText::new("Что мешает установке")
                    .font(sans(14.0, 600))
                    .color(p.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("У вашей учётной записи есть лишнее разрешение менять защищённые папки на диске с Program Files. Это небезопасно для TUN и Kill Switch.")
                        .font(sans(13.0, 400))
                        .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Что исправит Nimbo")
                    .font(sans(14.0, 600))
                    .color(p.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Уберёт только это разрешение на корне диска. Права файлов и подпапок не изменит. Сначала сохранит копию прав в корне диска: Nimbo-permissions-backup-*.sddl.")
                        .font(sans(13.0, 400))
                        .color(p.muted),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Windows запросит подтверждение администратора. Выберите ту же учётную запись, под которой запущен установщик.")
                        .font(sans(13.0, 400))
                        .color(p.muted),
                )
                .wrap(),
            );
        });

        ui.add_enabled_ui(!self.repairing, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.repair_consent, "");
                ui.add(
                    egui::Label::new(
                        RichText::new("Разрешаю исправить это разрешение на корне диска.")
                            .font(sans(13.0, 400))
                            .color(p.text),
                    )
                    .wrap(),
                );
            });
        });

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }
        if self.repairing {
            ui.label(
                RichText::new(
                    "Подтвердите запрос Windows. Сохраняем копию прав и проверяем исправление…",
                )
                .font(sans(12.5, 400))
                .color(p.muted),
            );
        }

        ui.add_space(6.0);
        let bw = ((ui.available_width() - 12.0) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if ghost_button(ui, p, "Не сейчас", !self.repairing, bw).clicked() {
                self.cancel_repair();
            }
            let can_repair = self.repair_consent && !self.repairing;
            let label = if self.repairing {
                "Исправляем…"
            } else {
                "Исправить и продолжить"
            };
            if primary_button(ui, p, label, can_repair, false, bw).clicked() {
                self.begin_repair();
            }
        });
    }

    fn render_done(&mut self, ui: &mut Ui, p: &SetupPalette) {
        let avail = ui.available_height();
        if avail > 360.0 {
            ui.add_space((avail - 330.0) * 0.35);
        }
        ui.vertical_centered(|ui| {
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
            ui.painter().rect(
                badge_rect,
                CornerRadius::same(20),
                p.surface,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            paint_check(ui.painter(), badge_rect.center(), 16.0, p.success, 3.0);
            ui.add_space(14.0);

            if self.uninstall_mode {
                ui.label(
                    RichText::new("Nimbo удалён")
                        .font(display(28.0, 700))
                        .color(p.text),
                );
                let removed = self
                    .uninstall_result
                    .as_ref()
                    .is_some_and(|r| r.removed_user_data);
                let msg = if removed {
                    "Папка установки и пользовательские данные удалены."
                } else {
                    "Подписки и настройки сохранены."
                };
                ui.label(RichText::new(msg).font(sans(13.0, 400)).color(p.muted));
                if !removed {
                    if let Some(probe) = &self.uninstall_probe {
                        ui.add_space(10.0);
                        render_location_box(
                            ui,
                            p,
                            "Папка пользовательских данных",
                            &probe.user_data_dir,
                        );
                    }
                }
                ui.add_space(16.0);
                let bw = ui.available_width().min(240.0);
                if primary_button(ui, p, "Закрыть", true, false, bw).clicked() {
                    let ctx = ui.ctx().clone();
                    self.request_close(&ctx);
                }
            } else {
                ui.label(
                    RichText::new("Nimbo установлен")
                        .font(display(28.0, 700))
                        .color(p.text),
                );
                let path = self
                    .install_result
                    .as_ref()
                    .map(|r| r.install_dir.as_str())
                    .unwrap_or(self.install_dir.as_str())
                    .to_owned();
                ui.add_space(10.0);
                render_location_box(ui, p, "Папка установки", &path);
                ui.add_space(16.0);
                let total_w = ui.available_width().min(480.0);
                let bw = ((total_w - 12.0) * 0.5).max(120.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(total_w, 44.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if ghost_button(ui, p, "Закрыть", true, bw).clicked() {
                            let ctx = ui.ctx().clone();
                            self.request_close(&ctx);
                        }
                        if primary_button(ui, p, "Открыть Nimbo", true, false, bw).clicked()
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
                    },
                );
            }
        });
    }

    fn render_install_wizard(
        &mut self,
        ui: &mut Ui,
        p: &SetupPalette,
        compact_h: bool,
        stacked: bool,
    ) {
        let probe = self.install_probe.as_ref();
        let existing = probe.is_some_and(|pr| pr.existing_install);
        let is_linux = probe.is_some_and(|pr| pr.platform == "linux");
        let arch =
            probe
                .map(|pr| pr.product_arch.as_str())
                .unwrap_or(if cfg!(target_os = "linux") {
                    "Linux"
                } else {
                    "Windows"
                });
        let version = probe
            .map(|pr| format!("v{}", pr.product_version))
            .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION")));
        let mode_word = if existing {
            "Обновление"
        } else {
            "Установка"
        };

        ui.label(
            RichText::new(format!("{mode_word}  ·  {arch}  ·  {version}"))
                .font(sans(11.5, 500))
                .color(p.muted),
        );
        ui.label(
            RichText::new(if existing {
                "Обновление Nimbo"
            } else {
                "Установка Nimbo"
            })
            .font(display(if compact_h { 25.0 } else { 30.0 }, 700))
            .color(p.text),
        );
        let subtitle = if existing {
            "Подписки и настройки сохранятся — подтвердите установку, чтобы получить последнюю версию."
        } else if is_linux {
            "Подготовим приложение, desktop entry и протокол nimbo://."
        } else {
            "Подготовим приложение, сетевые компоненты и ярлыки."
        };
        ui.add(
            egui::Label::new(RichText::new(subtitle).font(sans(13.0, 400)).color(p.muted)).wrap(),
        );

        let helper_text = if is_linux {
            "Интеграция: будет настроена"
        } else if probe.is_some_and(|pr| pr.helper_running) {
            "Хелпер: запущен"
        } else if probe.is_some_and(|pr| pr.helper_installed) {
            "Хелпер: установлен"
        } else {
            "Хелпер: будет установлен"
        };

        let busy = self.phase == Phase::Busy;
        surface_card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ПАПКА УСТАНОВКИ")
                        .font(sans(10.5, 600))
                        .color(p.muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(helper_text)
                            .font(sans(11.5, 400))
                            .color(p.muted),
                    );
                });
            });
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(p.surface_elev)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let pick_w = 88.0;
                        let edit_w = (ui.available_width() - pick_w - 8.0).max(80.0);
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.add_sized(
                                [edit_w, 32.0],
                                egui::TextEdit::singleline(&mut self.install_dir)
                                    .frame(egui::Frame::NONE)
                                    .font(sans(13.0, 400))
                                    .text_color(p.text),
                            );
                        });
                        if ghost_button(ui, p, "Выбрать", !busy, pick_w).clicked() {
                            self.begin_folder_pick();
                        }
                    });
                });
        });

        let menu_label = if is_linux {
            "Меню приложений"
        } else {
            "Меню Пуск"
        };
        if stacked || ui.available_width() < 520.0 {
            toggle_tile(ui, p, menu_label, &mut self.start_menu_shortcut, !busy);
            toggle_tile(ui, p, "Рабочий стол", &mut self.desktop_shortcut, !busy);
            toggle_tile(
                ui,
                p,
                "Открыть после установки",
                &mut self.launch_after_install,
                !busy,
            );
        } else {
            let gap = 10.0;
            let cw = ((ui.available_width() - gap * 2.0) / 3.0).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui(Vec2::new(cw, 46.0), |ui| {
                    toggle_tile(ui, p, menu_label, &mut self.start_menu_shortcut, !busy);
                });
                ui.allocate_ui(Vec2::new(cw, 46.0), |ui| {
                    toggle_tile(ui, p, "Рабочий стол", &mut self.desktop_shortcut, !busy);
                });
                ui.allocate_ui(Vec2::new(cw, 46.0), |ui| {
                    toggle_tile(
                        ui,
                        p,
                        "Открыть после установки",
                        &mut self.launch_after_install,
                        !busy,
                    );
                });
            });
        }

        self.render_steps_card(
            ui,
            p,
            if self.phase == Phase::Failed {
                "Нужно внимание"
            } else {
                "Ход установки"
            },
            compact_h,
        );

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }

        let gap = 12.0;
        let bw = ((ui.available_width() - gap) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ghost_button(ui, p, "Закрыть", !busy, bw).clicked() {
                let ctx = ui.ctx().clone();
                self.request_close(&ctx);
            }
            let can_install = !busy && !self.install_dir.trim().is_empty();
            let action_label = if busy {
                "Устанавливаем…"
            } else if existing {
                "Установить обновление"
            } else {
                "Установить"
            };
            if primary_button(ui, p, action_label, can_install, false, bw).clicked() {
                self.begin_install();
            }
        });
    }

    fn render_uninstall_wizard(&mut self, ui: &mut Ui, p: &SetupPalette, compact_h: bool) {
        let probe = self.uninstall_probe.as_ref();
        let arch = probe
            .map(|pr| pr.product_arch.as_str())
            .unwrap_or("Windows");
        let version = probe
            .map(|pr| format!("v{}", pr.product_version))
            .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION")));

        ui.label(
            RichText::new(format!("Удаление  ·  {arch}  ·  {version}"))
                .font(sans(11.5, 500))
                .color(p.muted),
        );
        ui.label(
            RichText::new("Удаление Nimbo")
                .font(display(if compact_h { 25.0 } else { 30.0 }, 700))
                .color(p.text),
        );
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Остановим хелпер, удалим ярлыки и файлы. Подписки и настройки можно сохранить или удалить ниже.",
                )
                .font(sans(13.0, 400))
                .color(p.muted),
            )
            .wrap(),
        );

        let helper_text = if probe.is_some_and(|pr| pr.helper_running) {
            "Хелпер: запущен"
        } else if probe.is_some_and(|pr| pr.helper_installed) {
            "Хелпер: установлен"
        } else {
            "Хелпер: не установлен"
        };
        let dir_display = probe
            .map(|pr| pr.install_dir.as_str())
            .unwrap_or("")
            .to_owned();
        surface_card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ПАПКА УСТАНОВКИ")
                        .font(sans(10.5, 600))
                        .color(p.muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(helper_text)
                            .font(sans(11.5, 400))
                            .color(p.muted),
                    );
                });
            });
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(p.surface_elev)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(&dir_display)
                                .font(sans(13.0, 400))
                                .color(p.muted),
                        )
                        .wrap(),
                    );
                });
        });

        let busy = self.phase == Phase::Busy;
        let data_absent = probe.is_some_and(|pr| !pr.user_data_present);
        let resp = toggle_tile(
            ui,
            p,
            "Удалить подписки и настройки",
            &mut self.remove_user_data,
            !busy && !data_absent,
        );
        if data_absent {
            let _ = resp.on_hover_text("В AppData нет сохранённых данных Nimbo");
        } else if let Some(pr) = probe {
            let _ = resp.on_hover_text(format!("Удалить {}", pr.user_data_dir));
        }

        self.render_steps_card(
            ui,
            p,
            if self.phase == Phase::Failed {
                "Нужно внимание"
            } else {
                "Ход удаления"
            },
            compact_h,
        );

        if let Some(error) = &self.error {
            render_error_box(ui, p, error);
        }

        let gap = 12.0;
        let bw = ((ui.available_width() - gap) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ghost_button(ui, p, "Отмена", !busy, bw).clicked() {
                let ctx = ui.ctx().clone();
                self.request_close(&ctx);
            }
            let action_label = if busy {
                "Удаляем…"
            } else {
                "Удалить Nimbo"
            };
            if primary_button(ui, p, action_label, !busy, true, bw).clicked() {
                self.begin_uninstall();
            }
        });
    }

    fn render_steps_card(&self, ui: &mut Ui, p: &SetupPalette, heading: &str, compact_h: bool) {
        surface_card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(heading).font(sans(13.0, 600)).color(p.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}%", self.progress))
                            .font(sans(13.0, 700))
                            .color(p.text),
                    );
                });
            });
            ui.add_space(6.0);
            paint_progress_track(ui, p, self.progress as f32 / 100.0);
            ui.add_space(10.0);

            let cols = if ui.available_width() >= 480.0 { 2 } else { 1 };
            let col_w =
                ((ui.available_width() - (cols - 1) as f32 * 12.0) / cols as f32).max(140.0);
            for chunk in self.steps.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for step in chunk {
                        ui.allocate_ui(
                            Vec2::new(col_w, if compact_h { 28.0 } else { 36.0 }),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    paint_step_icon(ui, p, step.state);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(
                                            RichText::new(step.title)
                                                .font(sans(12.0, 600))
                                                .color(p.text),
                                        );
                                        if !compact_h {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&step.detail)
                                                        .font(sans(11.0, 400))
                                                        .color(p.muted),
                                                )
                                                .truncate(),
                                            );
                                        }
                                    });
                                });
                            },
                        );
                    }
                });
                ui.add_space(if compact_h { 4.0 } else { 6.0 });
            }
        });
    }
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

fn surface_card(ui: &mut Ui, p: &SetupPalette, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn render_error_box(ui: &mut Ui, p: &SetupPalette, error: &str) {
    let fill = Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 26);
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, p.danger.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(error).font(sans(12.0, 400)).color(p.text)).wrap(),
            );
        });
}

fn render_location_box(ui: &mut Ui, p: &SetupPalette, label: &str, path: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).font(sans(12.0, 400)).color(p.muted));
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(480.0));
                ui.add(
                    egui::Label::new(RichText::new(path).font(sans(13.0, 400)).color(p.text))
                        .wrap(),
                );
            });
    });
}

fn toggle_tile(
    ui: &mut Ui,
    p: &SetupPalette,
    label: &str,
    checked: &mut bool,
    enabled: bool,
) -> egui::Response {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
    let fill = if resp.hovered() && enabled {
        p.surface_elev
    } else {
        p.surface
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );

    let track_w = 34.0;
    let track_h = 20.0;
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - 12.0 - track_w * 0.5, rect.center().y),
        Vec2::new(track_w, track_h),
    );
    let track_fill = if *checked { p.primary } else { p.surface_elev };
    let track_alpha = if enabled { 1.0 } else { 0.45 };
    ui.painter().rect(
        track,
        CornerRadius::same(10),
        track_fill.gamma_multiply(track_alpha),
        Stroke::new(
            1.0,
            if *checked { p.primary } else { p.border_strong }.gamma_multiply(track_alpha),
        ),
        StrokeKind::Inside,
    );
    let knob_x = if *checked {
        track.right() - 10.0
    } else {
        track.left() + 10.0
    };
    let knob_color = if *checked { p.on_primary } else { p.muted }.gamma_multiply(track_alpha);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, track.center().y), 7.0, knob_color);

    let galley = ui.painter().layout(
        label.to_owned(),
        sans(12.0, 400),
        p.text.gamma_multiply(if enabled { 1.0 } else { 0.55 }),
        (track.left() - rect.left() - 20.0).max(40.0),
    );
    ui.painter().galley(
        Pos2::new(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5),
        galley,
        p.text,
    );

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if enabled && resp.clicked() {
        *checked = !*checked;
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
    let draw_bg = if enabled && resp.hovered() {
        bg.gamma_multiply(0.90)
    } else {
        bg
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), draw_bg);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(13.0, 700), fg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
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
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
    let fill = if enabled && resp.hovered() {
        p.surface_elev
    } else {
        p.surface
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let fg = if enabled { p.text } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(13.0, 500), fg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn paint_progress_track(ui: &mut Ui, p: &SetupPalette, ratio: f32) {
    let w = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 4.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), p.border);
    let fill_w = (rect.width() * ratio.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 0.0 {
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(2), p.primary);
    }
}

fn paint_step_badge(ui: &mut Ui, p: &SetupPalette, index: usize, state: StepState) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
    let (fill, stroke, text_col) = match state {
        StepState::Done => (p.primary, p.primary, p.on_primary),
        StepState::Running => (p.surface_elev, p.primary, p.text),
        StepState::Failed => (p.surface_elev, p.danger, p.danger),
        StepState::Queued => (Color32::TRANSPARENT, p.border, p.muted),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    if state == StepState::Done {
        paint_check(ui.painter(), rect.center(), 6.5, text_col, 2.0);
    } else {
        let galley =
            ui.painter()
                .layout_no_wrap((index + 1).to_string(), sans(11.0, 600), text_col);
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, text_col);
    }
}

fn paint_step_icon(ui: &mut Ui, p: &SetupPalette, state: StepState) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    let (fill, border) = match state {
        StepState::Done => (
            Color32::from_rgba_unmultiplied(p.success.r(), p.success.g(), p.success.b(), 32),
            p.success.gamma_multiply(0.5),
        ),
        StepState::Failed => (
            Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 32),
            p.danger.gamma_multiply(0.5),
        ),
        StepState::Running => (p.surface_elev, p.primary),
        StepState::Queued => (p.surface_elev, p.border),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let c = rect.center();
    match state {
        StepState::Done => paint_check(ui.painter(), c, 5.0, p.success, 2.0),
        StepState::Failed => {
            let d = 3.5;
            ui.painter().line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                Stroke::new(2.0, p.danger),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                Stroke::new(2.0, p.danger),
            );
        }
        StepState::Running => {
            ui.painter()
                .circle_stroke(c, 4.5, Stroke::new(1.8, p.primary));
        }
        StepState::Queued => {
            ui.painter().circle_filled(c, 2.5, p.muted);
        }
    }
}

fn paint_check(painter: &egui::Painter, center: Pos2, scale: f32, color: Color32, width: f32) {
    let pts = vec![
        Pos2::new(center.x - scale * 0.9, center.y + scale * 0.05),
        Pos2::new(center.x - scale * 0.2, center.y + scale * 0.75),
        Pos2::new(center.x + scale * 0.95, center.y - scale * 0.65),
    ];
    painter.add(Shape::line(pts, Stroke::new(width, color)));
}

fn seasonal_noise(index: usize, salt: usize) -> f32 {
    let x = (index as f32 * 12.9898 + salt as f32 * 78.233).sin() * 43_758.547;
    x - x.floor()
}

fn paint_seasonal_backdrop(ui: &Ui, rect: Rect, p: &SetupPalette) {
    let stops = if p.dark && p.bg != Color32::BLACK {
        [
            Color32::from_rgb(0x0a, 0x10, 0x29),
            Color32::from_rgb(0x14, 0x1c, 0x42),
            Color32::from_rgb(0x06, 0x0a, 0x1c),
        ]
    } else if !p.dark {
        [
            Color32::from_rgb(0xee, 0xf3, 0xfc),
            Color32::from_rgb(0xe6, 0xee, 0xfb),
            Color32::from_rgb(0xdc, 0xe6, 0xf6),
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
    let rx = rect.width() * 0.54;
    let ry = rect.height() * 0.48;
    let mut glow = egui::Mesh::default();
    glow.colored_vertex(center, p.primary.gamma_multiply(0.11));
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

    // Subtle festive pine trees at bottom corners.
    let tree_fill = if p.dark {
        Color32::from_rgba_unmultiplied(0x1a, 0x2f, 0x24, 150)
    } else {
        Color32::from_rgba_unmultiplied(0x14, 0x66, 0x42, 34)
    };
    for &(x_norm, tree_h, half_w) in &[(0.06_f32, 92.0_f32, 36.0_f32), (0.94, 96.0, 38.0)] {
        let bx = rect.left() + rect.width() * x_norm;
        let by = rect.bottom();
        for tier in 0..3 {
            let t = tier as f32;
            let top = by - tree_h * (1.0 - t * 0.25);
            let bot = by - tree_h * (0.46 - t * 0.23);
            let hw = half_w * (0.48 + t * 0.28);
            painter.add(Shape::convex_polygon(
                vec![Pos2::new(bx, top), Pos2::new(bx + hw, bot), Pos2::new(bx - hw, bot)],
                tree_fill,
                Stroke::NONE,
            ));
        }
        let star = Pos2::new(bx, by - tree_h - 2.0);
        painter.circle_filled(star, 4.5, p.garland_gold.gamma_multiply(0.28));
        painter.circle_filled(star, 1.9, p.garland_gold.gamma_multiply(0.85));
    }

    let count = ((rect.width() * rect.height()) / 20_000.0)
        .round()
        .clamp(20.0, 40.0) as usize;
    for index in 0..count {
        let base_x = seasonal_noise(index, 11);
        let base_y = seasonal_noise(index, 22);
        let depth = seasonal_noise(index, 77);
        let speed = 0.022 + seasonal_noise(index, 33) * 0.036;
        let y_norm = (base_y + time * speed).rem_euclid(1.0);
        let sway_speed = 0.42 + seasonal_noise(index, 44) * 0.48;
        let sway_phase = seasonal_noise(index, 55) * std::f32::consts::TAU;
        let sway_amp = 4.0 + seasonal_noise(index, 66) * 9.0;
        let x =
            rect.left() + base_x * rect.width() + (time * sway_speed + sway_phase).sin() * sway_amp;
        let y = rect.top() + y_norm * rect.height();
        let radius = 0.8 + depth * 1.1;
        let alpha = if p.dark {
            0.22 + seasonal_noise(index, 88) * 0.34
        } else {
            0.16 + seasonal_noise(index, 88) * 0.22
        };
        if depth > 0.55 {
            painter.circle_filled(Pos2::new(x, y), radius * 2.0, snow_color.gamma_multiply(alpha * 0.28));
        }
        painter.circle_filled(Pos2::new(x, y), radius, snow_color.gamma_multiply(alpha));
    }

    // Foreground 6-point crystal snowflakes.
    for idx in 0..10usize {
        let base_x = seasonal_noise(idx + 100, 13);
        let speed = 0.025 + seasonal_noise(idx + 100, 29) * 0.03;
        let y_norm = (seasonal_noise(idx + 100, 19) + time * speed).rem_euclid(1.0);
        let sway = (time * 0.65 + seasonal_noise(idx + 100, 37) * std::f32::consts::TAU).sin() * 12.0;
        let center = Pos2::new(rect.left() + base_x * rect.width() + sway, rect.top() + y_norm * rect.height());
        let r = 3.6 + seasonal_noise(idx + 100, 53) * 3.0;
        let spin = time * 0.35 + seasonal_noise(idx + 100, 61) * std::f32::consts::TAU;
        let c = snow_color.gamma_multiply(if p.dark { 0.36 } else { 0.24 });
        let st = Stroke::new(1.0, c);
        for arm in 0..6 {
            let a = spin + arm as f32 * (std::f32::consts::PI / 3.0);
            let tip = Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r);
            painter.line_segment([center, tip], st);
            let mid = Pos2::new(center.x + a.cos() * r * 0.6, center.y + a.sin() * r * 0.6);
            for side in [-0.58_f32, 0.58_f32] {
                let ba = a + side;
                painter.line_segment([mid, Pos2::new(mid.x + ba.cos() * r * 0.34, mid.y + ba.sin() * r * 0.34)], st);
            }
        }
    }
}

fn paint_santa_hat_mark(ui: &Ui, mark: Rect) {
    let painter = ui.painter();
    let w = mark.width();
    let base_l = Pos2::new(mark.left() - w * 0.08, mark.top() + 3.0);
    let base_r = Pos2::new(mark.left() + w * 0.60, mark.top() - 2.0);
    let peak = Pos2::new(mark.left() + w * 0.16, mark.top() - 13.0);
    let tip = Pos2::new(mark.left() + w * 0.72, mark.top() - 9.5);
    let crimson = Color32::from_rgb(0xdc, 0x35, 0x45);
    painter.add(Shape::convex_polygon(vec![base_l, peak, base_r], crimson, Stroke::NONE));
    painter.add(Shape::convex_polygon(
        vec![peak, tip, Pos2::new((base_r.x + tip.x) * 0.52, (base_r.y + tip.y) * 0.52)],
        crimson,
        Stroke::NONE,
    ));
    let snow = Color32::from_rgb(0xf8, 0xf5, 0xee);
    painter.line_segment([base_l, base_r], Stroke::new(4.2, snow));
    painter.circle_filled(base_l, 2.1, snow);
    painter.circle_filled(base_r, 2.1, snow);
    painter.circle_filled(tip, 3.0, snow);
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
    let sag = (rect.height() * 0.46).clamp(6.5, 11.0);
    let wire_color = Color32::from_rgba_unmultiplied(0x3e, 0x59, 0x4a, 165);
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
    painter.add(Shape::line(wire_pts, Stroke::new(1.3, wire_color)));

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
            let r = if slot == 1 { 2.2 } else { 1.65 };
            painter.circle_filled(pos, r * 2.9, bulb.gamma_multiply(0.19 * pulse));
            painter.circle_filled(pos, r, bulb.gamma_multiply(0.92 * pulse));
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
    fn setup_renders_cleanly_across_sizes_and_modes() {
        for (w, h) in [
            (1080.0, 680.0),
            (900.0, 600.0),
            (780.0, 520.0),
            (360.0, 520.0),
        ] {
            for uninstall in [false, true] {
                for mode in ["dark", "light", "black"] {
                    let mut app = SetupApp::new_headless(uninstall);
                    app.theme.theme_mode = Some(mode.into());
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
}
