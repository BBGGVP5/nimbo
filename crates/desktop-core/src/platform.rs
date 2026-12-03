//! Platform boundary for the desktop backend.
//!
//! The Tauri shell and the egui app both implement [`Platform`]; core code never
//! talks to a webview or an `AppHandle` from Tauri.

use std::path::PathBuf;
use std::sync::Arc;

use crate::state::AppState;

/// Typed events that cross the core → UI boundary. No JSON strings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEvent {
    StatusChanged,
    Traffic {
        upload_bps: u64,
        download_bps: u64,
        total_upload: u64,
        total_download: u64,
    },
    Log {
        level: LogLevel,
        message: String,
    },
    Notification {
        title: String,
        body: String,
    },
    UpdateProgress {
        percent: u8,
        stage: String,
    },
    Navigate {
        route: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

pub trait UiSink: Send + Sync {
    fn emit(&self, event: UiEvent);
}

/// Host services the backend needs. Implemented by the Tauri adapter and by the
/// egui shell; tests use a no-op implementation with a temp resource dir.
pub trait Platform: Send + Sync + 'static {
    fn state(&self) -> &AppState;
    fn resource_dir(&self) -> Result<PathBuf, String>;

    fn cache_dir(&self) -> Result<PathBuf, String> {
        Ok(std::env::temp_dir())
    }

    fn ui_sink(&self) -> Option<&dyn UiSink> {
        None
    }

    fn refresh_tray(&self) -> Result<(), String> {
        Ok(())
    }

    fn apply_window_background(&self) {}

    fn show_main_window(&self) {}
    fn exit(&self, _code: i32) {}
}

#[derive(Clone)]
pub struct AppHandle {
    platform: Arc<dyn Platform>,
}

impl AppHandle {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self { platform }
    }

    pub fn state(&self) -> &AppState {
        self.platform.state()
    }

    pub fn path(&self) -> CorePaths {
        CorePaths {
            resource_dir: self.platform.resource_dir(),
            cache_dir: self.platform.cache_dir(),
        }
    }

    pub fn exit(&self, code: i32) {
        self.platform.exit(code);
    }

    pub fn refresh_tray(&self) -> Result<(), String> {
        self.platform.refresh_tray()
    }

    pub fn apply_window_background(&self) {
        self.platform.apply_window_background();
    }

    pub fn show_main_window(&self) {
        self.platform.show_main_window();
    }

    pub fn emit(&self, event: UiEvent) {
        if let Some(sink) = self.platform.ui_sink() {
            sink.emit(event);
        }
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }
}

pub struct CorePaths {
    resource_dir: Result<PathBuf, String>,
    cache_dir: Result<PathBuf, String>,
}

impl CorePaths {
    pub fn resource_dir(&self) -> Result<PathBuf, String> {
        self.resource_dir.clone()
    }

    pub fn app_cache_dir(&self) -> Result<PathBuf, String> {
        self.cache_dir.clone()
    }

    pub fn app_local_data_dir(&self) -> Result<PathBuf, String> {
        crate::commands::nimbo_data_dir()
    }
}

/// Marker trait kept so moved Tauri code can keep `use ...::Manager`.
pub trait Manager {}

/// Tauri's command extractor, shimmed for core functions and tests.
pub struct State<'a, T>(&'a T);

impl<'a, T> State<'a, T> {
    pub fn new(value: &'a T) -> Self {
        Self(value)
    }

    pub fn inner(&self) -> &'a T {
        self.0
    }
}

impl<T> Clone for State<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for State<'_, T> {}

impl<T> std::ops::Deref for State<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
    }
}

pub mod async_runtime {
    use std::future::Future;

    /// Mirrors `tauri::async_runtime::spawn`; callers drop the handle.
    pub fn spawn<F>(future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        std::mem::drop(tokio::spawn(future));
    }

    pub fn spawn_blocking<F, R>(work: F) -> tokio::task::JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        tokio::task::spawn_blocking(work)
    }
}
