//! Markdown-/Wiki-Darstellung (aus ui.rs ausgelagert).

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_inline_markdown(
    ui: &mut egui::Ui,
    prefix: &str,
    text: &str,
    p: &ThemePalette,
    base_color: Color32,
    font_size: f32,
    strikethrough: bool,
    family: &egui::FontFamily,
) {
    let mut job = egui::text::LayoutJob::default();
    let normal_fmt = make_text_format(
        egui::FontId::new(font_size, family.clone()),
        base_color,
        Color32::TRANSPARENT,
        strikethrough,
        p,
    );
    let bold_color = if p.is_dark {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    let bold_fmt = make_text_format(
        egui::FontId::new(font_size + 0.6, family.clone()),
        bold_color,
        Color32::TRANSPARENT,
        strikethrough,
        p,
    );
    let code_fmt = make_text_format(
        egui::FontId::monospace((font_size - 0.5).max(10.0)),
        p.accent_text,
        p.bg_input,
        strikethrough,
        p,
    );

    if !prefix.is_empty() {
        job.append(prefix, 0.0, normal_fmt.clone());
    }

    let mut rest = text;
    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let next_is_bold = match (next_bold, next_code) {
            (Some(_), None) => Some(true),
            (Some(b), Some(c)) => Some(b < c),
            (None, Some(_)) => Some(false),
            (None, None) => None,
        };

        match next_is_bold {
            Some(true) => {
                let Some(b) = next_bold else { break };
                if b > 0 {
                    job.append(&rest[..b], 0.0, normal_fmt.clone());
                }
                let after = &rest[b + 2..];
                if let Some(end) = after.find("**") {
                    if end > 0 {
                        job.append(&after[..end], 0.0, bold_fmt.clone());
                        rest = &after[end + 2..];
                        continue;
                    }
                }
                job.append("**", 0.0, normal_fmt.clone());
                rest = after;
            }
            Some(false) => {
                let Some(c) = next_code else { break };
                if c > 0 {
                    job.append(&rest[..c], 0.0, normal_fmt.clone());
                }
                let after = &rest[c + 1..];
                if let Some(end) = after.find('`') {
                    if end > 0 {
                        job.append(&after[..end], 0.0, code_fmt.clone());
                        rest = &after[end + 1..];
                        continue;
                    }
                }
                job.append("`", 0.0, normal_fmt.clone());
                rest = after;
            }
            None => {
                job.append(rest, 0.0, normal_fmt.clone());
                break;
            }
        }
    }

    ui.label(job);
}

pub(crate) fn render_code_block(ui: &mut egui::Ui, code: &str, p: &ThemePalette) {
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(code).monospace().color(p.accent_text));
        });
}

/// Markdown-Preview inkl. klickbarer Todo-Checkboxen (`interactive = true`).
/// Gibt die Indizes der angeklickten `[ ]`/`[x]`-Zeilen zurück.
pub(crate) fn render_markdown_preview(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
) -> Vec<usize> {
    render_markdown_preview_impl(
        ui,
        content,
        p,
        interactive,
        p.text_primary,
        p.text_muted,
        p.accent_text,
    )
}

/// Wie `render_markdown_preview`, aber mit eigenen Textfarben — z. B. weißer
/// Text auf gefärbten Mindmap-Knoten.
pub(crate) fn render_markdown_preview_colored(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
    text: Color32,
    muted: Color32,
    accent_text: Color32,
) -> Vec<usize> {
    render_markdown_preview_impl(ui, content, p, interactive, text, muted, accent_text)
}

pub(crate) fn render_markdown_preview_impl(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
    text: Color32,
    muted: Color32,
    accent_text: Color32,
) -> Vec<usize> {
    let body_size = ui.style().text_styles[&egui::TextStyle::Body].size;
    let mut in_code_block = false;
    let mut code_lines: Vec<&str> = Vec::new();
    let mut clicked_todos: Vec<usize> = Vec::new();

    for (line_idx, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code_lines.join("\n"), p);
                code_lines.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            code_lines.push(line);
            continue;
        }

        if trimmed.trim() == "---" {
            ui.separator();
        } else if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h1).size(18.5).strong().color(text));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h2).size(16.0).strong().color(text));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h3).size(14.5).strong().color(accent_text));
        } else if let Some(todo) = trimmed
            .strip_prefix("- [ ] ")
            .or_else(|| trimmed.strip_prefix("[ ] "))
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let sense = if interactive {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (box_rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), sense);
                ui.painter().rect(
                    box_rect,
                    CornerRadius::same(4),
                    if interactive && resp.hovered() {
                        p.bg_hover
                    } else {
                        p.bg_input
                    },
                    Stroke::new(1.4_f32, p.accent),
                    egui::StrokeKind::Inside,
                );
                if interactive {
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Checkbox,
                            true,
                            "Aufgabe als erledigt markieren".to_owned(),
                        )
                    });
                    if resp.clicked() {
                        clicked_todos.push(line_idx);
                    }
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                render_inline_markdown(
                    ui,
                    "",
                    todo,
                    p,
                    text,
                    body_size,
                    false,
                    &egui::FontFamily::Proportional,
                );
            });
        } else if let Some(done) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
            .or_else(|| trimmed.strip_prefix("[x] "))
            .or_else(|| trimmed.strip_prefix("[X] "))
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let sense = if interactive {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (box_rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), sense);
                ui.painter()
                    .rect_filled(box_rect, CornerRadius::same(4), p.success);
                paint_ui_icon(
                    ui.painter(),
                    box_rect.shrink(2.0),
                    UiIcon::Check,
                    Some(p.text_on_success),
                );
                if interactive {
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Checkbox,
                            true,
                            "Aufgabe wieder öffnen".to_owned(),
                        )
                    });
                    if resp.clicked() {
                        clicked_todos.push(line_idx);
                    }
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                render_inline_markdown(
                    ui,
                    "",
                    done,
                    p,
                    muted,
                    body_size,
                    true,
                    &egui::FontFamily::Proportional,
                );
            });
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            render_inline_markdown(
                ui,
                "•  ",
                item,
                p,
                text,
                body_size,
                false,
                &egui::FontFamily::Proportional,
            );
        } else {
            render_inline_markdown(
                ui,
                "",
                line,
                p,
                text,
                body_size,
                false,
                &egui::FontFamily::Proportional,
            );
        }
    }

    if in_code_block && !code_lines.is_empty() {
        render_code_block(ui, &code_lines.join("\n"), p);
    }

    clicked_todos
}

/// Stabiler Schlüssel für „Mehr anzeigen“-Toggles über alle Previews.
pub(crate) fn preview_toggle_key(kind: &str, id: i64) -> i64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut hasher);
    id.hash(&mut hasher);
    hasher.finish() as i64
}

/// Extrahiert alle eindeutigen `[[Wikilink]]`-Ziele aus einem Text (in Reihenfolge).
pub(crate) fn extract_wikilinks(content: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        match after.find("]]") {
            Some(end) => {
                let target = after[..end].trim();
                if !target.is_empty() && !out.iter().any(|t| t == target) {
                    out.push(target.to_string());
                }
                rest = &after[end + 2..];
            }
            None => break,
        }
    }
    out
}

/// Rendert eine Textzeile mit klickbaren `[[Wikilinks]]`; normaler Text
/// durchläuft die übliche Inline-Markdown-Formatierung (fett, Code).
/// Rendert eine Fließtext-Zeile inkl. `[[Wikilinks]]`, Anhang-Referenzen
/// (`![bild](attachment:N)`, `[dokument](attachment:N)`) und Schrift-Spans.
pub(crate) fn render_wiki_line(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
    clicked_attachments: &mut Vec<i64>,
    textures: &HashMap<i64, egui::TextureHandle>,
) {
    let mut rest = text;
    while !rest.is_empty() {
        match find_attachment_ref(rest) {
            Some((start, end, name, id, is_image)) => {
                if start > 0 {
                    render_wiki_line_plain(ui, &rest[..start], p, size, clicked);
                }
                if is_image {
                    render_wiki_image(ui, p, textures, id, &name, clicked_attachments);
                } else if ui
                    .link(
                        RichText::new(format!("📄 {name}"))
                            .size(size)
                            .color(p.accent_text),
                    )
                    .on_hover_text("Anhang öffnen")
                    .clicked()
                {
                    clicked_attachments.push(id);
                }
                rest = &rest[end..];
            }
            None => {
                render_wiki_line_plain(ui, rest, p, size, clicked);
                break;
            }
        }
    }
}

/// Wikilinks und Schrift-Spans ohne Anhang-Referenzen.
pub(crate) fn render_wiki_line_plain(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
) {
    match find_font_span(text) {
        Some((start, spec, open_end, close_start, end)) => {
            if start > 0 {
                render_wiki_links(ui, &text[..start], p, size, clicked);
            }
            let (family, span_size) = font_span_format(&spec, size);
            render_wiki_links_family(
                ui,
                &text[open_end..close_start],
                p,
                span_size,
                clicked,
                &family,
            );
            render_wiki_line_plain(ui, &text[end..], p, size, clicked);
        }
        None => render_wiki_links(ui, text, p, size, clicked),
    }
}

/// `[[Wikilinks]]` im Fließtext sind klickbar.
pub(crate) fn render_wiki_links(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
) {
    render_wiki_links_family(ui, text, p, size, clicked, &egui::FontFamily::Proportional);
}

pub(crate) fn render_wiki_links_family(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
    family: &egui::FontFamily,
) {
    if !text.contains("[[") {
        render_inline_markdown(ui, "", text, p, p.text_primary, size, false, family);
        return;
    }
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find("[[") {
            Some(start) => {
                if start > 0 {
                    render_inline_markdown(
                        ui,
                        "",
                        &rest[..start],
                        p,
                        p.text_primary,
                        size,
                        false,
                        family,
                    );
                }
                let after = &rest[start + 2..];
                if let Some(end) = after.find("]]") {
                    let target = after[..end].trim();
                    if !target.is_empty() {
                        if ui
                            .link(RichText::new(target).size(size).color(p.accent_text))
                            .on_hover_text(format!("Artikel „{target}“ öffnen"))
                            .clicked()
                        {
                            clicked.push(target.to_string());
                        }
                    } else {
                        ui.label(RichText::new("[[]]").size(size).color(p.text_muted));
                    }
                    rest = &after[end + 2..];
                } else {
                    // Unvollständiger Link ohne schließende Klammer.
                    ui.label(
                        RichText::new(&rest[start..])
                            .size(size)
                            .color(p.text_primary),
                    );
                    break;
                }
            }
            None => {
                render_inline_markdown(ui, "", rest, p, p.text_primary, size, false, family);
                break;
            }
        }
    }
}

/// Bild in der Wiki-Vorschau (Textur vorab per `ensure_wiki_textures` laden).
pub(crate) fn render_wiki_image(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    textures: &HashMap<i64, egui::TextureHandle>,
    id: i64,
    name: &str,
    clicked_open: &mut Vec<i64>,
) {
    match textures.get(&id) {
        Some(tex) => {
            let resp = ui
                .add(
                    egui::Image::new(tex)
                        .max_size(egui::vec2(480.0, 360.0))
                        .corner_radius(CornerRadius::same(8)),
                )
                .on_hover_text(format!("{name} – Klick zum Öffnen"));
            if resp.clicked() {
                clicked_open.push(id);
            }
        }
        None => {
            ui.label(
                RichText::new(format!("🖼 {name}"))
                    .size(13.0)
                    .color(p.text_muted),
            );
        }
    }
}

/// Sucht die nächste `![name](attachment:N)`- bzw. `[name](attachment:N)`-Referenz.
/// Gibt (start, end_exclusive, name, id, ist_bild) zurück.
pub(crate) fn find_attachment_ref(text: &str) -> Option<(usize, usize, String, i64, bool)> {
    // Marker OHNE öffnende Klammer: `abs` zeigt auf den Start von
    // "attachment:", damit `text[..abs].ends_with("](")` (Offsets der
    // Link-Klammer) und `text[..abs - 2]` stimmen.
    const MARKER: &str = "attachment:";
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find(MARKER) {
        let abs = search_from + rel;
        let after = &text[abs + MARKER.len()..];
        // Nur akzeptieren, wenn unmittelbar nach der Ziffern-ID die
        // schließende Klammer folgt; fehlt sie, weiter suchen statt die
        // gesamte Suche per `?` abzubrechen — dahinter kann ein korrekter
        // Ref stehen.
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(id) = digits.parse::<i64>() else {
            search_from = abs + MARKER.len();
            continue;
        };
        if !after[digits.len()..].starts_with(')') {
            search_from = abs + MARKER.len();
            continue;
        }
        if !text[..abs].ends_with("](") {
            search_from = abs + MARKER.len();
            continue;
        }
        let before = &text[..abs - 2];
        // Gleiches Muster-Kriterium wie in strip_attachment_ref: die gefundene
        // Klammer darf kein weiteres `[`/`]` bis zum Link einschliessen.
        let Some(open) = before
            .rfind('[')
            .filter(|&o| !before[o + 1..].contains('[') && !before[o + 1..].contains(']'))
        else {
            search_from = abs + MARKER.len();
            continue;
        };
        let bytes = text.as_bytes();
        let is_image = open > 0 && bytes[open - 1] == b'!';
        let name = &text[open + 1..abs - 2];
        let start = if is_image { open - 1 } else { open };
        let end = abs + MARKER.len() + digits.len() + 1;
        return Some((start, end, name.to_string(), id, is_image));
    }
    None
}

/// Prüft, ob eine Zeile ausschließlich eine Bild-Referenz ist.
pub(crate) fn parse_attachment_image(trimmed: &str) -> Option<(String, i64)> {
    if !trimmed.starts_with("![") {
        return None;
    }
    let (start, end, name, id, is_image) = find_attachment_ref(trimmed)?;
    if is_image && start == 0 && end == trimmed.len() {
        Some((name, id))
    } else {
        None
    }
}

/// Sucht den nächsten Schrift-Span `{{f:Name|s:Größe}}Text{{/f}}`.
/// Gibt (start, spec, open_end, close_start, end_exclusive) zurück.
pub(crate) fn find_font_span(text: &str) -> Option<(usize, String, usize, usize, usize)> {
    let open = text.find("{{")?;
    let close_rel = text[open..].find("}}")?;
    let spec = text[open + 2..open + close_rel].to_string();
    let spec_clean = spec.replace(' ', "");
    if !(spec_clean.starts_with("f:") || spec_clean.starts_with("s:")) {
        return None;
    }
    let open_end = open + close_rel + 2;
    const CLOSE: &str = "{{/f}}";
    let close_rel = text[open_end..].find(CLOSE)?;
    let close_start = open_end + close_rel;
    Some((
        open,
        spec_clean,
        open_end,
        close_start,
        close_start + CLOSE.len(),
    ))
}

/// Löst einen Span-Spec (`f:Name|s:18`) in FontFamily + Größe auf;
/// nicht angegebene Werte werden vom Basiswert übernommen.
pub(crate) fn font_span_format(spec: &str, base_size: f32) -> (egui::FontFamily, f32) {
    let mut family = egui::FontFamily::Proportional;
    let mut size = base_size;
    for part in spec.split('|') {
        if let Some(name) = part.strip_prefix("f:") {
            if !name.is_empty() {
                // Nur erlaubte Schriftarten übernehmen (WIKI_FONTS, in
                // main.rs als FontFamily registriert): Ein unbekannter Name
                // würde beim Layout in epaint paniken ("FontFamily ... is
                // not bound to any fonts") und die ganze App reißen.
                // Groß-/Kleinschreibung wird auf die registrierte Schreibweise
                // angeglichen; unbekannte Namen fallen auf die Standard-Family
                // zurück.
                let canonical = WIKI_FONTS.iter().find(|f| f.eq_ignore_ascii_case(name));
                if let Some(&canonical) = canonical {
                    family = egui::FontFamily::Name(canonical.into());
                }
            }
        } else if let Some(sz) = part.strip_prefix("s:") {
            if let Ok(v) = sz.parse::<f32>() {
                if (6.0..=96.0).contains(&v) {
                    size = v;
                }
            }
        }
    }
    (family, size)
}

/// Parst eine Markdown-Tabellenzeile in Zellen.
pub(crate) fn parse_table_row(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !(t.len() >= 2 && t.starts_with('|') && t.ends_with('|')) {
        return None;
    }
    Some(
        t[1..t.len() - 1]
            .split('|')
            .map(|c| c.trim().to_string())
            .collect(),
    )
}

/// Erkennung der Trennzeile `|---|:---:|`.
pub(crate) fn is_table_separator(row: &[String]) -> bool {
    !row.is_empty()
        && row.iter().all(|c| {
            let c = c.trim().trim_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

pub(crate) fn render_markdown_table(ui: &mut egui::Ui, rows: &[Vec<String>], p: &ThemePalette) {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 || rows.is_empty() {
        return;
    }
    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            egui::Grid::new(ui.id().with("md_table"))
                .striped(true)
                .min_col_width(56.0)
                .show(ui, |ui| {
                    for (ri, row) in rows.iter().enumerate() {
                        for ci in 0..cols {
                            let cell = row.get(ci).cloned().unwrap_or_default();
                            let mut text = RichText::new(cell).size(13.0);
                            text = if ri == 0 {
                                text.strong().color(p.text_primary)
                            } else {
                                text.color(p.text_primary)
                            };
                            ui.label(text);
                        }
                        ui.end_row();
                    }
                });
        });
}

/// Entfernt alle Referenzen auf einen Anhang aus dem Markdown (inkl. Zeile).
pub(crate) fn strip_attachment_ref(content: &str, attachment_id: i64) -> String {
    let needle = format!("(attachment:{attachment_id})");
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(pos) = rest.find(&needle) {
        let before = &rest[..pos];
        // Nur die Klammer entfernen, die tatsaechlich zum Muster
        // `[name](attachment:N)` gehoert: `before` muss mit `]` enden und
        // zwischen `[` und diesem abschließenden `]` darf kein weiteres
        // `[` oder `]` liegen (analog zu find_attachment_ref, das die `](`
        // bereits abschneidet). Andernfalls wuerde ein Freitext-Klammer-Paar
        // wie `Siehe [Kapitel 1] ... (attachment:5)` den gesamten
        // Artikelinhalt dazwischen abschneiden.
        match before.rfind('[').filter(|&o| {
            before.ends_with(']')
                && !before[o + 1..before.len() - 1].contains('[')
                && !before[o + 1..before.len() - 1].contains(']')
        }) {
            Some(open) => {
                // "!"-Präfix von Bildern mitsamt Klammer entfernen.
                let cut = if open > 0 && before.as_bytes()[open - 1] == b'!' {
                    open - 1
                } else {
                    open
                };
                out.push_str(&before[..cut]);
            }
            None => out.push_str(before),
        }
        rest = &rest[pos + needle.len()..];
        if let Some(stripped) = rest.strip_prefix(')') {
            rest = stripped;
        }
        if let Some(stripped) = rest.strip_prefix("\r\n") {
            rest = stripped;
        } else if let Some(stripped) = rest.strip_prefix('\n') {
            rest = stripped;
        }
    }
    out.push_str(rest);
    out
}

/// Sammelt alle im Markdown referenzierten Anhang-IDs als echte
/// Markdown-Links `](attachment:N)`; Freitext wie „(attachment:5)“ wird
/// ignoriert, damit er das Aufräumen nicht blockiert.
pub(crate) fn extract_attachment_ids(content: &str) -> Vec<i64> {
    const MARKER: &str = "](attachment:";
    let mut ids = Vec::new();
    let mut rest = content;
    while let Some(pos) = rest.find(MARKER) {
        let after = &rest[pos + MARKER.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        // Ziffern-ID plus unmittelbar folgende schließende Klammer verlangen.
        if !digits.is_empty() && after[digits.len()..].starts_with(')') {
            if let Ok(id) = digits.parse::<i64>() {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        rest = after;
    }
    ids
}

/// Markdown-Vorschau für Wiki-Artikel: Überschriften, Listen, Tabellen,
/// Bilder/Anhänge und klickbare `[[Wikilinks]]`.
pub(crate) fn render_wiki_body(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    clicked: &mut Vec<String>,
    clicked_attachments: &mut Vec<i64>,
    textures: &HashMap<i64, egui::TextureHandle>,
) {
    let body_size = ui.style().text_styles[&egui::TextStyle::Body].size;
    let mut in_code_block = false;
    let mut code_lines: Vec<&str> = Vec::new();

    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code_lines.join("\n"), p);
                code_lines.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            i += 1;
            continue;
        }
        if in_code_block {
            code_lines.push(line);
            i += 1;
            continue;
        }

        // Allein stehende Bild-Referenz als Bildblock rendern.
        if let Some((name, id)) = parse_attachment_image(trimmed) {
            render_wiki_image(ui, p, textures, id, &name, clicked_attachments);
            i += 1;
            continue;
        }

        // Tabellenblock sammeln und rendern — nur wenn die Zeile tatsächlich
        // eine gültige Tabellenzeile ist. Beginnt sie zwar mit "|", ist aber
        // keine gültige Zeile (z. B. "| Notiz" ohne abschließendes "|"), fällt
        // sie durch zur normalen Text-Darstellung; so schreitet die Schleife in
        // jedem Pfad fort (sonst Endlosschleife, weil i unverändert bliebe und
        // das äußere continue das i += 1 überspringen würde).
        if trimmed.starts_with('|') && parse_table_row(lines[i]).is_some() {
            let mut rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() {
                match parse_table_row(lines[i]) {
                    Some(r) => {
                        rows.push(r);
                        i += 1;
                    }
                    None => break,
                }
            }
            rows.retain(|r| !is_table_separator(r));
            render_markdown_table(ui, &rows, p);
            continue;
        }

        if trimmed.trim() == "---" {
            ui.separator();
        } else if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h1).size(18.5).strong().color(p.text_primary));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h2).size(16.0).strong().color(p.text_primary));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h3).size(14.5).strong().color(p.accent_text));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(RichText::new("•  ").size(body_size).color(p.text_primary));
                render_wiki_line(
                    ui,
                    item,
                    p,
                    body_size,
                    clicked,
                    clicked_attachments,
                    textures,
                );
            });
        } else if let Some(dot) = trimmed.find(". ") {
            let num = &trimmed[..dot];
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        RichText::new(format!("{num}.  "))
                            .size(body_size)
                            .color(p.text_primary),
                    );
                    render_wiki_line(
                        ui,
                        &trimmed[dot + 2..],
                        p,
                        body_size,
                        clicked,
                        clicked_attachments,
                        textures,
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    render_wiki_line(
                        ui,
                        line,
                        p,
                        body_size,
                        clicked,
                        clicked_attachments,
                        textures,
                    );
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                render_wiki_line(
                    ui,
                    line,
                    p,
                    body_size,
                    clicked,
                    clicked_attachments,
                    textures,
                );
            });
        }
        i += 1;
    }

    if in_code_block && !code_lines.is_empty() {
        render_code_block(ui, &code_lines.join("\n"), p);
    }
}

/// Verfügbare Schriftarten für die Wiki-Textgestaltung (in main.rs registriert).
pub(crate) const WIKI_FONTS: &[&str] = &[
    "Arial",
    "Calibri",
    "Candara",
    "Corbel",
    "Georgia",
    "Impact",
    "Segoe UI",
    "Tahoma",
    "Times New Roman",
    "Trebuchet MS",
    "Verdana",
    "Courier New",
    "Consolas",
];

pub(crate) const WIKI_SIZES: &[f32] = &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikilinks_extracted_deduplicated_and_trimmed() {
        assert_eq!(
            extract_wikilinks(" Siehe [[Artikel A]] und [[Artikel B]] sowie [[Artikel A]] "),
            vec!["Artikel A".to_string(), "Artikel B".to_string()]
        );
    }

    #[test]
    fn wikilinks_skip_empty_and_unclosed() {
        assert!(extract_wikilinks("[[]] und [[offen").is_empty());
        assert!(extract_wikilinks("kein Link").is_empty());
    }

    #[test]
    fn table_row_parsing() {
        assert_eq!(
            parse_table_row("| a | b |"),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!(
            parse_table_row("|a|b|"),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        assert!(parse_table_row("keine Tabelle").is_none());
        assert!(parse_table_row("| offen").is_none());
    }

    #[test]
    fn table_separator_detection() {
        assert!(is_table_separator(&["---".to_string(), ":--".to_string()]));
        assert!(is_table_separator(&["-".to_string()]));
        assert!(!is_table_separator(&["abc".to_string()]));
        assert!(!is_table_separator(&[]));
        assert!(!is_table_separator(&["".to_string()]));
    }

    #[test]
    fn strip_attachment_ref_removes_image_ref() {
        // Regression: Der Filter pruefte frueher inkl. der schließenden `]`,
        // wodurch kanonische Refs nie entfernt wurden.
        let content = "Artikeltext\n![bild.png](attachment:5)\nAbsatz";
        assert_eq!(strip_attachment_ref(content, 5), "Artikeltext\nAbsatz");
    }

    #[test]
    fn strip_attachment_ref_removes_document_ref() {
        let content = "Siehe [dok.pdf](attachment:7) für Details";
        assert_eq!(strip_attachment_ref(content, 7), "Siehe  für Details");
    }

    #[test]
    fn strip_attachment_ref_keeps_free_text() {
        // Freitext mit Marker: Der Text zwischen den Klammern darf nicht
        // abgeschnitten werden; nur der Marker selbst wird entfernt.
        let content = "Siehe [Kapitel 1] im Handbuch (attachment:5) nachlesen";
        assert_eq!(
            strip_attachment_ref(content, 5),
            "Siehe [Kapitel 1] im Handbuch  nachlesen"
        );
    }

    #[test]
    fn strip_attachment_ref_ignores_other_ids() {
        let content = "![a](attachment:5) und ![b](attachment:6)";
        assert_eq!(strip_attachment_ref(content, 5), " und ![b](attachment:6)");
    }

    #[test]
    fn font_span_found_with_positions() {
        let text = "A {{f:Arial|s:20}}B{{/f}} C";
        let (open, spec, open_end, close_start, close_end) = find_font_span(text).unwrap();
        assert_eq!(&text[open..open_end], "{{f:Arial|s:20}}");
        assert_eq!(spec, "f:Arial|s:20");
        assert_eq!(&text[close_start..close_end], "{{/f}}");
        assert_eq!(&text[open_end..close_start], "B");
    }

    #[test]
    fn font_span_rejects_invalid_specs() {
        assert!(find_font_span("{{x:1}}B{{/f}}").is_none());
        assert!(find_font_span("{{f:Arial}}B ohne Ende").is_none());
        assert!(find_font_span("normaler Text").is_none());
    }

    #[test]
    fn font_span_format_applies_known_font_and_size() {
        let (family, size) = font_span_format("f:arial|s:20", 14.0);
        assert_eq!(family, egui::FontFamily::Name("Arial".into()));
        assert_eq!(size, 20.0);
    }

    #[test]
    fn font_span_format_falls_back_for_unknown_font_and_bad_size() {
        let (family, size) = font_span_format("f:GibtEsNicht|s:5000", 14.0);
        assert_eq!(family, egui::FontFamily::Proportional);
        assert_eq!(size, 14.0);
        // Size außerhalb 6..=96 wird ignoriert.
        let (_, size) = font_span_format("s:5", 14.0);
        assert_eq!(size, 14.0);
    }

    #[test]
    fn parse_attachment_image_accepts_only_pure_image_ref() {
        assert_eq!(
            parse_attachment_image("![bild](attachment:5)"),
            Some(("bild".to_string(), 5))
        );
        // Dokument-Ref ist kein Bild.
        assert!(parse_attachment_image("[dok](attachment:7)").is_none());
        // Ref mitten im Text ist kein reines Bild-Ref.
        assert!(parse_attachment_image("vor ![bild](attachment:5)").is_none());
        assert!(parse_attachment_image("normaler Text").is_none());
    }

    #[test]
    fn preview_toggle_key_is_deterministic_and_distinct() {
        assert_eq!(
            preview_toggle_key("note", 42),
            preview_toggle_key("note", 42)
        );
        assert_ne!(
            preview_toggle_key("note", 42),
            preview_toggle_key("note", 43)
        );
        assert_ne!(
            preview_toggle_key("note", 42),
            preview_toggle_key("article", 42)
        );
    }
}
