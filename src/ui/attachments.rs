//! Anhang-Darstellung und Temp-Dateien (aus ui.rs ausgelagert).

use super::*;

/// Zähler für eindeutige Temp-Dateinamen (verhindert überschriebene Dateien,
/// wenn gleichnamige Anhänge mehrfach geöffnet werden).
pub(crate) static OPEN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Ordner für zum Öffnen entpackte Anhänge; wird beim Beenden der App geleert.
/// Pro App-Instanz (PID) eindeutig, damit mehrere Instanzen sich nicht
/// gegenseitig ihre Temp-Dateien löschen.
pub(crate) fn attachment_temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("MindGrid-{}", std::process::id()))
}

/// Entfernt verwaiste Anhang-Temp-Verzeichnisse von beendeten/crashed
/// Instanzen (älter als 24 Stunden). Fehler werden ignoriert.
pub(crate) fn cleanup_stale_attachment_temp_dirs() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let max_age = Duration::from_secs(24 * 60 * 60);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !(name.starts_with("MindGrid-") || name.starts_with("T2Notes-")) {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|age| age > max_age);
        if stale {
            let _ = fs::remove_dir_all(path);
        }
    }
}

/// Schreibt Daten in eine temporäre Datei und öffnet sie mit dem
/// im System verknüpften Programm (z. B. Bildbetrachter oder PDF-Reader).
/// Das Öffnen läuft bewusst ohne Shell (`cmd /C start`), damit Metazeichen in
/// importierten Dateinamen nicht als Befehl interpretiert werden können.
pub(crate) fn open_bytes_externally(file_name: &str, data: &[u8]) -> Result<(), String> {
    let safe_name = Path::new(file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| "Ungültiger Anhangsname.".to_string())?;
    let dir = attachment_temp_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Temp-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    let unique = format!(
        "{}-{:x}-{}",
        Local::now().timestamp_nanos_opt().unwrap_or_default(),
        OPEN_COUNTER.fetch_add(1, Ordering::Relaxed),
        safe_name
    );
    let path = dir.join(unique);
    fs::write(&path, data)
        .map_err(|e| format!("Temporäre Datei konnte nicht geschrieben werden: {e}"))?;

    open::that_detached(&path).map_err(|e| format!("Anhang konnte nicht geöffnet werden: {e}"))
}

pub(crate) fn format_size(size_bytes: i64) -> String {
    let bytes = size_bytes.max(0) as f64;
    if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{size_bytes} B")
    }
}

/// Dekodiert Bilddaten in ein `ColorImage` (ohne Textur-Upload, damit dieser
/// auf dem UI-Thread erst bei Ankunft des Ergebnisses erfolgt).
pub(crate) fn decode_image_data(data: &[u8]) -> Option<egui::ColorImage> {
    let rgba = image::load_from_memory(data).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

/// Startet die Bild-Dekodierung in einem Hintergrund-Thread (inkl.
/// `catch_unwind`, damit ein Panik in der Dekodierung die App nicht reißt);
/// das Ergebnis wird per Kanal geliefert und pro Frame gepollt.
pub(crate) fn spawn_image_decode_job(
    attachment_id: i64,
    file_name: String,
    data: Vec<u8>,
    is_wiki: bool,
) -> BackgroundDecodeJob {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode_image_data(&data)));
        let _ = tx.send(result.unwrap_or(None));
    });
    BackgroundDecodeJob {
        attachment_id,
        file_name,
        is_wiki,
        receiver: rx,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_attachments(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    attachments: &[Attachment],
    textures: &mut HashMap<i64, egui::TextureHandle>,
    failed: &mut HashSet<i64>,
    db: Option<&NoteDb>,
    jobs: &mut Vec<BackgroundDecodeJob>,
    open_request: &mut Option<i64>,
    delete_request: &mut Option<i64>,
) {
    ui.separator();
    ui.horizontal(|ui| {
        draw_ui_icon(ui, 14.0, UiIcon::Paperclip, Some(p.text_muted));
        ui.label(
            RichText::new("Anhänge")
                .size(12.0)
                .strong()
                .color(p.text_muted),
        );
    });

    for att in attachments {
        match att.kind {
            AttachmentKind::Image => {
                let in_flight = jobs.iter().any(|j| j.attachment_id == att.id);
                if !textures.contains_key(&att.id) && !failed.contains(&att.id) && !in_flight {
                    if let Some(db) = db {
                        match db.get_attachment_data(att.id) {
                            Ok(data) => {
                                // Dekodierung + Textur-Upload laufen im
                                // Hintergrund; das Ergebnis wird pro Frame
                                // gepollt.
                                jobs.push(spawn_image_decode_job(
                                    att.id,
                                    att.file_name.clone(),
                                    data,
                                    false,
                                ));
                            }
                            Err(_) => {
                                // Anhang nicht (mehr) lesbar: ebenfalls nicht
                                // bei jedem Frame erneut laden.
                                failed.insert(att.id);
                            }
                        }
                    }
                }

                if let Some(texture) = textures.get(&att.id) {
                    let native = texture.size_vec2();
                    let max_w = (ui.available_width() - 96.0).max(140.0);
                    let max_h = 320.0;
                    let scale = (max_w / native.x).min(max_h / native.y).min(1.0);
                    let display = Vec2::new(native.x * scale, native.y * scale);
                    let image_resp = ui
                        .add(
                            egui::Image::new(egui::load::SizedTexture::new(texture.id(), display))
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .interact(Sense::click());
                    if image_resp.clicked() {
                        *open_request = Some(att.id);
                    }
                    image_resp.on_hover_text(format!("{} öffnen", att.file_name));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} • {} • {}",
                                att.file_name,
                                format_size(att.size_bytes),
                                image_size_label(&native)
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::OpenExternal,
                            14.0,
                            Vec2::new(26.0, 22.0),
                            None,
                            p.bg_hover,
                            "Bild öffnen",
                        )
                        .clicked()
                        {
                            *open_request = Some(att.id);
                        }
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::Delete,
                            14.0,
                            Vec2::new(26.0, 22.0),
                            Some(p.danger),
                            p.danger_soft,
                            "Anhang löschen",
                        )
                        .clicked()
                        {
                            *delete_request = Some(att.id);
                        }
                    });
                } else if in_flight {
                    // Platzhalter in Zielgröße, damit das Layout nicht springt,
                    // während das Bild noch dekodiert wird.
                    let frame = Frame::new()
                        .fill(p.bg_input)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(14));
                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0));
                            ui.label(
                                RichText::new(format!("{} wird geladen…", att.file_name))
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                    });
                } else if failed.contains(&att.id) {
                    // Dekodierung fehlgeschlagen: klar kennzeichnen statt
                    // stumm als Dokument-Chip zu erscheinen.
                    let frame = Frame::new()
                        .fill(p.danger_soft)
                        .stroke(Stroke::new(1.0_f32, p.danger))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10));
                    let mut open_failed = false;
                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_ui_icon(ui, 16.0, UiIcon::Picture, Some(p.danger));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&att.file_name)
                                        .size(11.5)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(
                                        "Bild konnte nicht geladen werden — zum Öffnen extern klicken",
                                    )
                                    .size(11.0)
                                    .color(p.danger),
                                );
                            });
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::OpenExternal,
                                14.0,
                                Vec2::new(26.0, 22.0),
                                Some(p.danger),
                                Color32::TRANSPARENT,
                                "Extern öffnen",
                            )
                            .clicked()
                            {
                                open_failed = true;
                            }
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Delete,
                                14.0,
                                Vec2::new(26.0, 22.0),
                                Some(p.danger),
                                Color32::TRANSPARENT,
                                "Anhang löschen",
                            )
                            .clicked()
                            {
                                *delete_request = Some(att.id);
                            }
                        });
                    });
                    if open_failed {
                        *open_request = Some(att.id);
                    }
                } else {
                    // Bild konnte nicht dekodiert werden -> als Dokument-Chip zeigen
                    render_document_chip(ui, p, att, open_request, delete_request);
                }
            }
            AttachmentKind::Document => {
                render_document_chip(ui, p, att, open_request, delete_request);
            }
        }
        ui.add_space(4.0);
    }
}

pub(crate) fn image_size_label(size: &egui::Vec2) -> String {
    format!("{}×{} px", size.x.round() as i64, size.y.round() as i64)
}

pub(crate) fn render_document_chip(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    att: &Attachment,
    open_request: &mut Option<i64>,
    delete_request: &mut Option<i64>,
) {
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_ui_icon(ui, 20.0, UiIcon::Document, None);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&att.file_name)
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Dokument • {} • {}",
                            format_size(att.size_bytes),
                            att.created_at
                        ))
                        .size(11.0)
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Delete,
                        14.0,
                        Vec2::new(26.0, 24.0),
                        Some(p.danger),
                        p.danger_soft,
                        "Anhang löschen",
                    )
                    .clicked()
                    {
                        *delete_request = Some(att.id);
                    }
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::OpenExternal,
                        14.0,
                        Vec2::new(26.0, 24.0),
                        None,
                        p.bg_hover,
                        "Anhang öffnen (mit Standardprogramm)",
                    )
                    .clicked()
                    {
                        *open_request = Some(att.id);
                    }
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_size_uses_bytes_kb_and_mb() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1_048_576), "1.0 MB");
        assert_eq!(format_size(2_621_440), "2.5 MB");
    }

    #[test]
    fn image_size_label_rounds_dimensions() {
        assert_eq!(image_size_label(&egui::Vec2::new(100.4, 50.6)), "100×51 px");
        assert_eq!(image_size_label(&egui::Vec2::new(0.0, 0.0)), "0×0 px");
    }
}
