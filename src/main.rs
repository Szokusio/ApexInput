// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Szokusio1337
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
include!("linux.rs");
#[cfg(windows)]
mod win;
#[cfg(windows)]
fn main() -> eframe::Result {
    win::run()
}

#[cfg(any(windows, test))]
mod preview;

fn license_notice(ui: &mut eframe::egui::Ui) {
    ui.collapsing("© 2026 Szokusio1337 · GPL-3.0-only", |ui| {
        ui.hyperlink(env!("CARGO_PKG_REPOSITORY"));
        eframe::egui::ScrollArea::vertical()
            .max_height(220.)
            .show(ui, |ui| {
                ui.label(include_str!("../LICENSE"));
            });
    });
}
