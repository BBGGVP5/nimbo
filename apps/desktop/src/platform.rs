//! The egui host for `nimbo-desktop-core`.
//!
//! Everything platform-specific the core needs (paths, repaint, tray refresh,
//! exit, window reveal) ends up here.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;
use nimbo_desktop_core::platform::{AppHandle, Platform, UiEvent, UiSink};
use nimbo_desktop_core::state::AppState;

pub struct EguiSink {
    ctx: Mutex<Option<egui::Context>>,
    events: Mutex<Vec<UiEvent>>,
}

impl EguiSink {
    fn new() -> Self {
        Self {
            ctx: Mutex::new(None),
            events: Mutex::new(Vec::new()),
        }
    }

    pub fn attach(&self, ctx: egui::Context) {
        *self.ctx.lock().unwrap_or_else(|error| error.into_inner()) = Some(ctx);
    }

    pub fn take_events(&self) -> Vec<UiEvent> {
        std::mem::take(
            &mut *self
                .events
                .lock()
                .unwrap_or_else(|error| error.into_inner()),
        )
    }
}

impl UiSink for EguiSink {
    fn emit(&self, event: UiEvent) {
        {
            let mut events = self
                .events
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            events.push(event);
            if events.len() > 32 {
                events.remove(0);
            }
        }
        if let Some(ctx) = self
            .ctx
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            ctx.request_repaint();
        }
    }
}

pub struct DesktopPlatform {
    state: AppState,
    resource_dir: PathBuf,
    cache_dir: PathBuf,
    sink: EguiSink,
    ctx: Mutex<Option<egui::Context>>,
    tray_dirty: AtomicBool,
    window_in_tray: AtomicBool,
    quit: AtomicBool,
}

impl DesktopPlatform {
    pub fn new() -> anyhow::Result<Arc<Self>> {
        let state = AppState::load()?;
        let starts_in_tray = state.read(|snapshot| snapshot.preferences.start_minimized);
        Ok(Arc::new(Self {
            state,
            resource_dir: resolve_resource_dir(),
            cache_dir: resolve_cache_dir(),
            sink: EguiSink::new(),
            ctx: Mutex::new(None),
            tray_dirty: AtomicBool::new(true),
            window_in_tray: AtomicBool::new(starts_in_tray),
            quit: AtomicBool::new(false),
        }))
    }

    pub fn handle(self: &Arc<Self>) -> AppHandle {
        AppHandle::new(self.clone())
    }

    pub fn attach(&self, ctx: egui::Context) {
        *self.ctx.lock().unwrap_or_else(|error| error.into_inner()) = Some(ctx.clone());
        self.sink.attach(ctx);
    }

    pub fn take_events(&self) -> Vec<UiEvent> {
        self.sink.take_events()
    }

    pub fn take_tray_dirty(&self) -> bool {
        self.tray_dirty.swap(false, Ordering::SeqCst)
    }

    pub fn quit_requested(&self) -> bool {
        self.quit.load(Ordering::SeqCst)
    }

    pub fn window_in_tray(&self) -> bool {
        self.window_in_tray.load(Ordering::Relaxed)
    }

    pub fn hide_in_tray(&self, ctx: &egui::Context) {
        self.window_in_tray.store(true, Ordering::Relaxed);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }
}

impl Platform for DesktopPlatform {
    fn state(&self) -> &AppState {
        &self.state
    }

    fn resource_dir(&self) -> Result<PathBuf, String> {
        Ok(self.resource_dir.clone())
    }

    fn cache_dir(&self) -> Result<PathBuf, String> {
        Ok(self.cache_dir.clone())
    }

    fn ui_sink(&self) -> Option<&dyn UiSink> {
        Some(&self.sink)
    }

    fn refresh_tray(&self) -> Result<(), String> {
        self.tray_dirty.store(true, Ordering::SeqCst);
        if let Some(ctx) = self
            .ctx
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            ctx.request_repaint();
        }
        Ok(())
    }

    fn show_main_window(&self) {
        self.window_in_tray.store(false, Ordering::Relaxed);
        if let Some(ctx) = self
            .ctx
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    fn exit(&self, _code: i32) {
        self.quit.store(true, Ordering::SeqCst);
        if let Some(ctx) = self
            .ctx
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn resolve_resource_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NIMBO_RESOURCE_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let packaged = dir.join("resources");
            if packaged.is_dir() {
                return packaged;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/ui/src-tauri/resources")
}

fn resolve_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NIMBO_DATA_DIR") {
        return PathBuf::from(dir).join("cache");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Nimbo").join("cache")
}

/// Opens http(s) links in the user's browser and `nimbo://` routes internally.
pub fn open_external(url: &str) -> Result<(), String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        #[cfg(windows)]
        {
            shell_open(url)
        }
        #[cfg(not(windows))]
        {
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            std::process::Command::new(opener)
                .arg(url)
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
    } else if url == "nimbo://logs" {
        nimbo_desktop_core::commands::open_logs_folder()
    } else {
        Err(format!("unsupported url: {url}"))
    }
}

/// Opens a verified local file (installer/package) with the OS handler.
pub fn open_path(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        shell_open(path)
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener)
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

#[cfg(windows)]
fn shell_open(target: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = std::ffi::OsStr::new("open")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let file: Vec<u16> = std::ffi::OsStr::new(target)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        Err(format!("ShellExecuteW failed with code {result}"))
    } else {
        Ok(())
    }
}

/// Window/tray icon decoded from the shared source icon.
pub fn app_icon() -> egui::IconData {
    static ICON: &[u8] = include_bytes!("../../ui/src-tauri/icons/128x128.png");
    decode_png(ICON).unwrap_or_else(|| egui::IconData {
        rgba: vec![117, 167, 255, 255],
        width: 1,
        height: 1,
    })
}

pub fn decode_png(bytes: &[u8]) -> Option<egui::IconData> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buffer[..info.buffer_size()]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
        _ => return None,
    };
    Some(egui::IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}
