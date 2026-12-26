#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod backup;
mod chat;
mod chat_ui;
mod code_editor;
mod command_palette;
mod config;
mod db;
mod diff;
mod gdrive;
mod gdrive_ui;
mod hotkey;
mod ical;
mod icons;
mod input_parse;
mod knowledgegraph;
mod lansync;
mod markdown;
mod mindmap;
mod models;
mod ollama;
mod pdf_export;
#[cfg(test)]
mod repro_tests;
mod symbols;
mod tag_cloud_ui;
mod tags;
mod terminal;
mod terminal_ui;
mod theme;
mod toast;
mod ui;
mod update;

use eframe::egui;
use std::fs;
use ui::MindGridApp;

/// Name der Basis-UI-Schrift (plattformabhängig).
#[cfg(windows)]
const BASE_FONT: &str = "segoe_ui";
#[cfg(target_os = "macos")]
const BASE_FONT: &str = "arial";
#[cfg(all(not(windows), not(target_os = "macos")))]
const BASE_FONT: &str = "dejavu_sans";

/// Fallback-Schriften für Umlaute/Symbole (plattformabhängig).
#[cfg(windows)]
const FALLBACK_FONTS: [&str; 2] = ["segoe_emoji", "segoe_symbol"];
#[cfg(target_os = "macos")]
const FALLBACK_FONTS: [&str; 2] = ["verdana", "georgia"];
#[cfg(all(not(windows), not(target_os = "macos")))]
const FALLBACK_FONTS: [&str; 2] = ["liberation_sans", "dejavu_sans_mono"];

fn configure_platform_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Native System-Schriften laden, damit deutsche Umlaute und Notiz-Symbole
    // sauber rendern. Unter Linux gängige DejaVu/Liberation-Pfade; fehlende
    // Dateien werden still übersprungen (egui-Defaults greifen dann).
    #[cfg(windows)]
    let font_candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_emoji", r"C:\Windows\Fonts\seguiemj.ttf"),
        ("segoe_symbol", r"C:\Windows\Fonts\seguisym.ttf"),
    ];
    #[cfg(target_os = "macos")]
    let font_candidates = [
        ("arial", "/System/Library/Fonts/Supplemental/Arial.ttf"),
        ("verdana", "/System/Library/Fonts/Supplemental/Verdana.ttf"),
        ("georgia", "/System/Library/Fonts/Supplemental/Georgia.ttf"),
    ];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let font_candidates = [
        (
            "dejavu_sans",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ),
        (
            "dejavu_sans_mono",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ),
        (
            "liberation_sans",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ),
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

    // Benannte Schriftarten für die Wiki-Textgestaltung (Schriftart-Auswahl).
    // Jede Familie enthält die System-Schrift + Fallbacks, damit Umlaute und
    // Symbole in jeder Schriftart darstellbar bleiben. Unter Linux werden
    // metrisch kompatible bzw. gängige Ersatzschriften verwendet.
    #[cfg(windows)]
    let named_fonts = [
        ("Arial", r"C:\Windows\Fonts\arial.ttf"),
        ("Calibri", r"C:\Windows\Fonts\calibri.ttf"),
        ("Candara", r"C:\Windows\Fonts\candara.ttf"),
        ("Corbel", r"C:\Windows\Fonts\corbel.ttf"),
        ("Georgia", r"C:\Windows\Fonts\georgia.ttf"),
        ("Impact", r"C:\Windows\Fonts\impact.ttf"),
        ("Segoe UI", r"C:\Windows\Fonts\segoeui.ttf"),
        ("Tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
        ("Times New Roman", r"C:\Windows\Fonts\times.ttf"),
        ("Trebuchet MS", r"C:\Windows\Fonts\trebuc.ttf"),
        ("Verdana", r"C:\Windows\Fonts\verdana.ttf"),
        ("Courier New", r"C:\Windows\Fonts\cour.ttf"),
        ("Consolas", r"C:\Windows\Fonts\consola.ttf"),
    ];
    #[cfg(target_os = "macos")]
    let named_fonts = [
        ("Arial", "/System/Library/Fonts/Supplemental/Arial.ttf"),
        ("Calibri", "/Library/Fonts/Microsoft/Calibri.ttf"),
        ("Candara", "/Library/Fonts/Microsoft/Candara.ttf"),
        ("Corbel", "/Library/Fonts/Microsoft/Corbel.ttf"),
        ("Georgia", "/System/Library/Fonts/Supplemental/Georgia.ttf"),
        ("Impact", "/System/Library/Fonts/Supplemental/Impact.ttf"),
        ("Segoe UI", "/Library/Fonts/Microsoft/Segoe UI.ttf"),
        ("Tahoma", "/System/Library/Fonts/Supplemental/Tahoma.ttf"),
        (
            "Times New Roman",
            "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
        ),
        (
            "Trebuchet MS",
            "/System/Library/Fonts/Supplemental/Trebuchet MS.ttf",
        ),
        ("Verdana", "/System/Library/Fonts/Supplemental/Verdana.ttf"),
        (
            "Courier New",
            "/System/Library/Fonts/Supplemental/Courier New.ttf",
        ),
        ("Consolas", "/Library/Fonts/Microsoft/Consolas.ttf"),
    ];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let named_fonts = [
        (
            "Arial",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ),
        (
            "Calibri",
            "/usr/share/fonts/truetype/crosextra/Carlito-Regular.ttf",
        ),
        ("Candara", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ("Corbel", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        (
            "Georgia",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        ),
        (
            "Impact",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ),
        (
            "Segoe UI",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ),
        ("Tahoma", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        (
            "Times New Roman",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        ),
        (
            "Trebuchet MS",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ),
        ("Verdana", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        (
            "Courier New",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        ),
        (
            "Consolas",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ),
    ];
    let fallbacks: Vec<String> = FALLBACK_FONTS.iter().map(|s| s.to_string()).collect();
    for (family_name, path) in named_fonts {
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        let data_name = format!("font_{}", family_name.to_lowercase().replace(' ', "_"));
        fonts
            .font_data
            .insert(data_name.clone(), egui::FontData::from_owned(bytes).into());
        let family = egui::FontFamily::Name(family_name.into());
        let mut chain = vec![data_name, BASE_FONT.into()];
        chain.extend(fallbacks.iter().cloned());
        chain.retain(|n| fonts.font_data.contains_key(n));
        // Leere Familien niemals registrieren (egui panikiert sonst), wenn
        // keine der System-Schriften lesbar war.
        if chain.is_empty() {
            continue;
        }
        fonts.families.insert(family, chain);
    }

    // Sicherheitnetz: Jede in WIKI_FONTS angebotene Schriftart muss in
    // `families` registriert sein — epaint panikt sonst beim Layout
    // ("FontFamily ... is not bound to any fonts") und reißt die ganze App.
    // Fehlt die Zieldatei auf der Plattform (z. B. Microsoft-Schriften unter
    // macOS ohne Office), wird die Standard-Schriftkette eingetragen.
    let default_chain: Vec<String> = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for name in crate::ui::markdown_view::WIKI_FONTS {
        fonts
            .families
            .entry(egui::FontFamily::Name((*name).into()))
            .or_insert_with(|| default_chain.clone());
    }

    // Icon-Font (Lucide-Subset) für die UI-Symbole registrieren.
    icons::add_icon_font(&mut fonts);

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
            configure_platform_fonts(&cc.egui_ctx);
            Ok(Box::new(MindGridApp::new(cc)))
        }),
    )
}
