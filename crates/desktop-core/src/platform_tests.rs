//! Characterization tests for the host boundary of the desktop core.
//!
//! They prove that core code reaches the host only through [`Platform`],
//! carries typed events (never JSON strings) and persists state through an
//! ordinary file path, so both shells can supply their own services.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::platform::{AppHandle, Platform, UiEvent, UiSink};
use crate::state::AppState;

struct FakeSink(Mutex<Vec<UiEvent>>);

impl UiSink for FakeSink {
    fn emit(&self, event: UiEvent) {
        self.0.lock().unwrap().push(event);
    }
}

struct FakePlatform {
    state: Arc<AppState>,
    resources: PathBuf,
    sink: FakeSink,
}

impl Platform for FakePlatform {
    fn state(&self) -> &AppState {
        &self.state
    }

    fn resource_dir(&self) -> Result<PathBuf, String> {
        Ok(self.resources.clone())
    }

    fn ui_sink(&self) -> Option<&dyn UiSink> {
        Some(&self.sink)
    }
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nimbo-core-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn platform(name: &str) -> (Arc<FakePlatform>, PathBuf) {
    let dir = scratch_dir(name);
    let state = AppState::load_from_path(dir.join("state.json")).unwrap();
    let platform = Arc::new(FakePlatform {
        state: Arc::new(state),
        resources: dir.join("resources"),
        sink: FakeSink(Mutex::new(Vec::new())),
    });
    (platform, dir)
}

#[test]
fn typed_ui_events_reach_the_host_sink() {
    let (platform, dir) = platform("events");
    let handle = AppHandle::new(platform.clone());

    handle.emit(UiEvent::Navigate {
        route: "servers".into(),
    });
    handle.emit(UiEvent::Traffic {
        upload_bps: 12,
        download_bps: 34,
        total_upload: 56,
        total_download: 78,
    });

    let events = platform.sink.0.lock().unwrap();
    assert_eq!(
        events[0],
        UiEvent::Navigate {
            route: "servers".into()
        }
    );
    assert_eq!(
        events[1],
        UiEvent::Traffic {
            upload_bps: 12,
            download_bps: 34,
            total_upload: 56,
            total_download: 78,
        }
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn platform_paths_come_from_the_host() {
    let (platform, dir) = platform("paths");
    let handle = AppHandle::new(platform.clone());

    assert_eq!(handle.path().resource_dir(), Ok(dir.join("resources")));
    assert!(std::ptr::eq(handle.state(), platform.state()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_round_trip_through_the_state_file() {
    let dir = scratch_dir("settings");
    let path = dir.join("state.json");

    let state = AppState::load_from_path(path.clone()).unwrap();
    let mut preferences = state.snapshot().preferences;
    preferences.accent_color = "mint".into();
    preferences.interface_rounding = 77;
    state
        .mutate(|saved| saved.preferences = preferences.clone())
        .unwrap();
    drop(state);

    let reloaded = AppState::load_from_path(path).unwrap();
    let saved = reloaded.snapshot().preferences;
    assert_eq!(saved.accent_color, "mint");
    assert_eq!(saved.interface_rounding, 77);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn command_surface_reads_shared_state() {
    let (platform, dir) = platform("commands");
    let handle = AppHandle::new(platform.clone());

    let status = crate::commands::get_status(handle.state());
    assert_eq!(status.state, crate::commands::ConnectionState::Disconnected);
    assert_eq!(status.server_count, 0);
    assert!(crate::commands::list_subscriptions(handle.state()).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
