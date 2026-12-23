#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

    // Benannte Schriftarten für die Wiki-Textgestaltung (Schriftart-Auswahl).
    // Jede Familie enthält die Windows-Schrift + Segoe-Fallbacks, damit
    // Umlaute und Symbole in jeder Schriftart darstellbar bleiben.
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
    let fallbacks: Vec<String> = vec!["segoe_emoji".to_string(), "segoe_symbol".to_string()];
    for (family_name, path) in named_fonts {
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        let data_name = format!("font_{}", family_name.to_lowercase().replace(' ', "_"));
        fonts
            .font_data
            .insert(data_name.clone(), egui::FontData::from_owned(bytes).into());
        let family = egui::FontFamily::Name(family_name.into());
        let mut chain = vec![data_name, "segoe_ui".into()];
        chain.extend(fallbacks.iter().cloned());
        chain.retain(|n| fonts.font_data.contains_key(n));
        // Leere Familien niemals registrieren (egui panikiert sonst), wenn
        // keine der Windows-Schriften lesbar war.
        if chain.is_empty() {
            continue;
        }
        fonts.families.insert(family, chain);
    }

    // Familen ohne Datei (z. B. nicht installierte Schrift) auf Segoe UI
    // zurückführen, damit die Auswahl trotzdem rendert.
    let base_chain: Vec<String> = {
        let mut c = vec!["segoe_ui".to_string()];
        c.extend(fallbacks.iter().cloned());
        c
    };
    // Nur tatsächlich registrierte Schriften referenzieren.
    let base_chain: Vec<String> = base_chain
        .into_iter()
        .filter(|n| fonts.font_data.contains_key(n))
        .collect();
    // Leere Fallback-Kette nicht registrieren (sonst Panik in egui).
    if !base_chain.is_empty() {
        for name in ["Arial", "Calibri", "Segoe UI"] {
            fonts
                .families
                .entry(egui::FontFamily::Name(name.into()))
                .or_insert(base_chain.clone());
        }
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
            configure_windows_fonts(&cc.egui_ctx);
            Ok(Box::new(MindGridApp::new(cc)))
        }),
    )
}
