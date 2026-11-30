//! Nimbo desktop — Rust + egui shell over `nimbo-desktop-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod flags;
mod format;
mod i18n;
mod model;
mod platform;
mod screens;
mod theme;
mod tray;
mod widgets;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result<()> {
    nimbo_desktop_core::logging::init();

    let platform = match platform::DesktopPlatform::new() {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("Nimbo could not load its state: {error}");
            std::process::exit(1);
        }
    };
    let handle = platform.handle();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Nimbo")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([980.0, 640.0])
            .with_decorations(false)
            .with_icon(Arc::new(platform::app_icon())),
        centered: true,
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "Nimbo",
        options,
        Box::new(move |cc| {
            platform.attach(cc.egui_ctx.clone());
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(app::NimboApp::new(platform, handle, cc)))
        }),
    )
}
