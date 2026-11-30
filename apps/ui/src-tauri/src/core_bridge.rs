//! Tauri implementation of the `nimbo-desktop-core` platform boundary.
//!
//! Core code never sees `tauri::AppHandle`; this module adapts the shell's
//! window/tray/event services and the managed [`AppState`].

use std::path::PathBuf;
use std::sync::Arc;

use nimbo_desktop_core::platform::{Platform, UiEvent, UiSink};
use nimbo_desktop_core::state::AppState;
use tauri::{AppHandle, Emitter, Manager};

/// Tauri-backed platform services, managed once during `setup`.
pub struct TauriPlatform {
    adapter: Arc<Adapter>,
}

impl TauriPlatform {
    pub fn new(app: AppHandle, state: Arc<AppState>) -> Self {
        Self {
            adapter: Arc::new(Adapter {
                sink: TauriSink { app: app.clone() },
                app,
                state,
            }),
        }
    }

    pub fn handle(&self) -> nimbo_desktop_core::AppHandle {
        nimbo_desktop_core::AppHandle::new(self.adapter.clone())
    }

}

struct Adapter {
    app: AppHandle,
    state: Arc<AppState>,
    sink: TauriSink,
}

impl Platform for Adapter {
    fn state(&self) -> &AppState {
        &self.state
    }

    fn resource_dir(&self) -> Result<PathBuf, String> {
        self.app
            .path()
            .resource_dir()
            .map_err(|error| error.to_string())
    }

    fn cache_dir(&self) -> Result<PathBuf, String> {
        self.app
            .path()
            .app_cache_dir()
            .map_err(|error| error.to_string())
    }

    fn ui_sink(&self) -> Option<&dyn UiSink> {
        Some(&self.sink)
    }

    fn refresh_tray(&self) -> Result<(), String> {
        crate::tray::refresh_tray_menu(&self.app).map_err(|error| error.to_string())
    }

    fn apply_window_background(&self) {
        crate::apply_main_window_background(&self.app);
    }

    fn show_main_window(&self) {
        crate::tray::show_main_window(&self.app);
    }

    fn exit(&self, code: i32) {
        self.app.exit(code);
    }
}

struct TauriSink {
    app: AppHandle,
}

impl UiSink for TauriSink {
    fn emit(&self, event: UiEvent) {
        let _ = self.app.emit("nimbo:ui-event", &event);
    }
}

/// Core handle for the running Tauri app.
///
/// Panics only if called before `setup` managed [`TauriPlatform`]; every
/// command and background task runs after that point.
pub fn handle(app: &AppHandle) -> nimbo_desktop_core::AppHandle {
    app.state::<TauriPlatform>().handle()
}
