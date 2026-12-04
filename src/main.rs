#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod code_editor;
mod config;
mod db;
mod icons;
mod markdown;
mod models;
mod siyuan;
mod theme;
mod ui;

use eframe::egui;
use std::fs;
use ui::MindGridApp;

fn configure_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Load native Windows 11 UI + Emoji + Symbol fonts so German umlauts and note symbols render crisply.
    let font_candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_emoji", r"C:\Windows\Fonts\seguiemj.ttf"),
        ("segoe_symbol", r"C:\Windows\Fonts\seguisym.ttf"),
    ];

    let mut prop_idx = 0usize;
    for (name, path) in font_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                family.insert(prop_idx, name.to_owned());
                prop_idx += 1;
            }
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                family.push(name.to_owned());
            }
        }
    }

    ctx.set_fonts(fonts);
}

fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MindGrid – Tägliches Notizbuch")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([820.0, 540.0])
        // Ermöglicht das Theme "Transparent (Glas)": Bei deckenden Themes ohne
        // sichtbaren Effekt, da alle Flächen voll opak gezeichnet werden.
        .with_transparent(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "MindGrid",
        options,
        Box::new(|cc| {
            configure_windows_fonts(&cc.egui_ctx);
            Ok(Box::new(MindGridApp::new(cc)))
        }),
    )
}
