//! Tag-Cloud-Komponente (linke Seitenleiste).
//! Als erstes Render-Modul aus ui.rs ausgelagert — demonstriert das Muster
//! für die weitere inkrementelle Modularisierung: Die Komponente bekommt
//! `&mut MindGridApp` und greift über pub(crate)-Felder/-Methoden zu.

use crate::icons::UiIcon;
use crate::theme::ThemePalette;
use crate::ui::{draw_ui_icon, MindGridApp};
use eframe::egui::{self, RichText};

/// Rendert die Tag-Cloud mit aktivem Filter (✕ zum Abschalten).
pub fn render_tag_cloud(app: &mut MindGridApp, ui: &mut egui::Ui, p: &ThemePalette) {
    if app.tag_cloud.is_empty() && app.active_tag.is_none() {
        return;
    }
    ui.horizontal(|ui| {
        draw_ui_icon(ui, 15.0, UiIcon::Hash, Some(p.text_muted));
        ui.label(
            RichText::new("Tags")
                .size(13.0)
                .strong()
                .color(p.text_primary),
        );
    });
    ui.add_space(4.0);
    let mut clicked_tag: Option<String> = None;
    let active = app.active_tag.clone();
    let cloud = app.tag_cloud.clone();
    egui::ScrollArea::vertical()
        .id_salt("tag_cloud_scroll")
        .max_height(160.0)
        .show(ui, |ui| {
            // Aktiver Tag zuerst — mit ✕ zum Abschalten.
            if let Some(tag) = &active {
                if ui
                    .selectable_label(true, format!("#{tag}  ✕"))
                    .on_hover_text("Tag-Filter entfernen")
                    .clicked()
                {
                    clicked_tag = Some(tag.clone());
                }
            }
            for (tag, count) in &cloud {
                if active.as_deref() == Some(tag.as_str()) {
                    continue;
                }
                if ui
                    .selectable_label(false, format!("#{tag}  ({count})"))
                    .clicked()
                {
                    clicked_tag = Some(tag.clone());
                }
            }
        });
    if let Some(tag) = clicked_tag {
        app.toggle_tag_filter(&tag);
    }
}
