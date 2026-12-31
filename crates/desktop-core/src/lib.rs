//! Tauri-independent backend for the Nimbo desktop app.
//!
//! The Tauri shell (`nimbo-ui`) and the native egui shell (`nimbo-desktop`) both
//! use this crate. It owns application state, runtime supervision, subscriptions,
//! networking checks and the command surface; host services arrive through
//! [`platform::Platform`].

#![allow(clippy::items_after_test_module)]

pub mod auto_route;
pub mod awg_routes;
pub mod awg_runtime;
pub mod commands;
pub mod cross_sync;
pub mod diagnostic_template;
pub mod diagnostics;
pub mod dpi_bypass;
pub mod gaming;
pub mod helper;
pub mod helper_linux;
pub mod latency;
pub mod logging;
pub mod mihomo_proxy;
pub mod mihomo_runtime;
pub mod network_check;
pub mod warp;
mod import_link;
pub mod news;
pub mod on_demand;
pub mod platform;
pub mod recovery_policy;
pub mod resources;
pub mod service_checks;
pub mod state;
pub mod trusttunnel_runtime;
pub mod updater;
pub mod xray_release;
#[cfg(all(windows, target_arch = "x86_64"))]
mod zapret2;

pub use platform::{AppHandle, LogLevel, Platform, UiEvent, UiSink};

/// Version reported by the bundled desktop core.
#[cfg(test)]
mod platform_tests;

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
