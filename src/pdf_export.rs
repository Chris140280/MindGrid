//! PDF-Export von Notizen (A4, Builtin-Fonts Helvetica via printpdf).
//!
//! Die Builtin-Fonts verwenden WinAnsiEncoding: Lateinische Zeichen
//! (inkl. deutscher Umlaute) werden korrekt dargestellt; nicht
//! darstellbare Zeichen (z. B. Emoji-Symbole) werden vor dem Export
//! entfernt (`sanitize`).

use printpdf::{
    BuiltinFont, Color, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt,
    Rgb, TextItem,
};

use crate::models::Note;

const PAGE_W_MM: f32 = 210.0;
const PAGE_H_MM: f32 = 297.0;
const MARGIN_MM: f32 = 15.0;
/// Geschätzte maximale Zeichen pro Zeile (Helvetica 10 pt auf 180 mm Textbreite).
const WRAP_BODY: usize = 95;
const WRAP_HEADING: usize = 80;
const WRAP_TITLE: usize = 55;

/// True, wenn das Zeichen in WinAnsiEncoding darstellbar ist.
fn win_ansi_ok(c: char) -> bool {
    let cp = c as u32;
    matches!(cp, 0x20..=0x7E | 0xA0..=0xFF)
        || matches!(
            c,
            '€' | '‚'
                | 'ƒ'
                | '„'
                | '…'
                | '†'
                | '‡'
                | 'ˆ'
                | '‰'
                | 'Š'
                | '‹'
                | 'Œ'
                | 'Ž'
                | '‘'
                | '’'
                | '“'
                | '”'
                | '•'
                | '–'
                | '—'
                | '˜'
                | '™'
                | 'š'
                | '›'
                | 'œ'
                | 'ž'
                | 'Ÿ'
        )
}

/// Entfernt Zeichen, die die Builtin-Fonts nicht darstellen können.
fn sanitize(text: &str) -> String {
    text.chars().filter(|&c| win_ansi_ok(c)).collect()
}

/// Bricht eine Zeile an Wortgrenzen auf max. `max_chars` Zeichen um.
/// Sehr lange Wörter werden hart umgebrochen.
fn wrap_line(line: &str, max_chars: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let word_len = word.chars().count();
        let cur_len = current.chars().count();
        if cur_len > 0 && cur_len + 1 + word_len > max_chars {
            out.push(std::mem::take(&mut current));
        }
        if word_len > max_chars {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            let mut rest = word;
            while rest.chars().count() > max_chars {
                let cut: String = rest.chars().take(max_chars).collect();
                out.push(cut.clone());
                rest = &rest[cut.len()..];
            }
            current = rest.to_string();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Eine fertig umgebrochene Zeile mit Layout-Informationen.
struct LayoutLine {
    text: String,
    size_pt: f32,
    bold: bool,
    gray: bool,
    gap_before_mm: f32,
}

/// Erzeugt die Layout-Zeilen für Titel + Notizen.
fn build_lines(title: &str, notes: &[Note]) -> Vec<LayoutLine> {
    let mut lines = Vec::new();
    for part in wrap_line(&sanitize(title), WRAP_TITLE) {
        lines.push(LayoutLine {
            text: part,
            size_pt: 16.0,
            bold: true,
            gray: false,
            gap_before_mm: 0.0,
        });
    }
    for note in notes {
        let heading = format!(
            "{} {}{}",
            note.note_date.format("%d.%m.%Y"),
            note.note_time.format("%H:%M"),
            if note.author.is_empty() {
                String::new()
            } else {
                format!(" · {}", note.author)
            }
        );
        for part in wrap_line(&sanitize(&heading), WRAP_HEADING) {
            lines.push(LayoutLine {
                text: part,
                size_pt: 11.0,
                bold: true,
                gray: false,
                gap_before_mm: 6.0,
            });
        }
        for raw in note.content.trim().lines() {
            for part in wrap_line(&sanitize(raw), WRAP_BODY) {
                lines.push(LayoutLine {
                    text: part,
                    size_pt: 10.0,
                    bold: false,
                    gray: false,
                    gap_before_mm: 0.0,
                });
            }
        }
    }
    lines
}

/// Zeilenhöhe in mm (1 pt = 0,3528 mm, plus 35 % Zeilenabstand).
fn line_height_mm(size_pt: f32) -> f32 {
    size_pt * 0.3528 * 1.35
}

/// Verteilt die Layout-Zeilen auf Seiten; liefert die Zeilenzahl pro Seite.
/// Eine einzelne Zeile, die nicht auf eine leere Seite passt, wird trotzdem
/// platziert (verhindert Endlosschleifen bei extremen Werten).
fn paginate(lines: &[LayoutLine]) -> Vec<usize> {
    let bottom = MARGIN_MM;
    let mut pages: Vec<usize> = Vec::new();
    let mut count = 0usize;
    let mut y = PAGE_H_MM - MARGIN_MM;
    for line in lines {
        let lh = line_height_mm(line.size_pt);
        if count > 0 && y - line.gap_before_mm - lh < bottom {
            pages.push(count);
            count = 0;
            y = PAGE_H_MM - MARGIN_MM;
        }
        y -= line.gap_before_mm + lh;
        count += 1;
    }
    pages.push(count);
    pages
}

/// Baut die Content-Operationen einer Seite aus ihren Layout-Zeilen.
fn render_page_ops(lines: &[LayoutLine]) -> Vec<Op> {
    let mut ops: Vec<Op> = vec![Op::StartTextSection];
    let mut y = PAGE_H_MM - MARGIN_MM;
    for line in lines {
        let lh = line_height_mm(line.size_pt);
        y -= line.gap_before_mm;
        let baseline = y - lh * 0.8;
        ops.push(Op::SetTextCursor {
            pos: Point::new(Mm(MARGIN_MM), Mm(baseline)),
        });
        ops.push(Op::SetFont {
            font: PdfFontHandle::Builtin(if line.bold {
                BuiltinFont::HelveticaBold
            } else {
                BuiltinFont::Helvetica
            }),
            size: Pt(line.size_pt),
        });
        let (r, g, b) = if line.gray {
            (0.45, 0.45, 0.45)
        } else {
            (0.1, 0.1, 0.1)
        };
        ops.push(Op::SetFillColor {
            col: Color::Rgb(Rgb {
                r,
                g,
                b,
                icc_profile: None,
            }),
        });
        if !line.text.is_empty() {
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(line.text.clone())],
            });
        }
        y -= lh;
    }
    ops.push(Op::EndTextSection);
    ops
}

/// Exportiert Notizen als PDF-Dokument (A4, mit Seitenumbruch).
pub fn export_notes_to_pdf(title: &str, notes: &[Note]) -> Vec<u8> {
    let lines = build_lines(title, notes);
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut idx = 0usize;
    for size in paginate(&lines) {
        let chunk = &lines[idx..idx + size];
        idx += size;
        pages.push(PdfPage::new(
            Mm(PAGE_W_MM),
            Mm(PAGE_H_MM),
            render_page_ops(chunk),
        ));
    }

    PdfDocument::new(title)
        .with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut Vec::new())
}

/// Exportiert eine einzelne Notiz als PDF.
pub fn export_note_to_pdf(note: &Note) -> Vec<u8> {
    let title = format!(
        "Notiz vom {} {}",
        note.note_date.format("%d.%m.%Y"),
        note.note_time.format("%H:%M")
    );
    export_notes_to_pdf(&title, std::slice::from_ref(note))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};

    fn note(id: i64, content: &str) -> Note {
        Note {
            id,
            note_date: NaiveDate::from_ymd_opt(2024, 3, 15).unwrap(),
            note_time: NaiveTime::from_hms_opt(9, 30, 0).unwrap(),
            symbol: String::new(),
            content: content.to_string(),
            code_language: String::new(),
            author: "Tester".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn sanitize_removes_emoji_keeps_umlauts() {
        assert_eq!(sanitize("Ärger 📝 mit Ünicalä"), "Ärger  mit Ünicalä");
        assert_eq!(sanitize("Normaler Text 123"), "Normaler Text 123");
    }

    #[test]
    fn wrap_line_breaks_at_word_boundaries() {
        let line = "aaaa bbbb cccc dddd";
        assert_eq!(wrap_line(line, 9), vec!["aaaa bbbb", "cccc dddd"]);
    }

    #[test]
    fn wrap_line_hard_breaks_long_words() {
        let long = "x".repeat(25);
        let parts = wrap_line(&long, 10);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().count() <= 10));
        assert_eq!(parts.concat(), long);
    }

    #[test]
    fn wrap_line_empty_yields_one_empty_line() {
        assert_eq!(wrap_line("", 10), vec![String::new()]);
    }

    #[test]
    fn pdf_export_produces_valid_pdf_structure() {
        let bytes = export_notes_to_pdf(
            "Tagesnotizen 15.03.2024",
            &[note(1, "Erste Zeile\nZweite Zeile mit Umlauten: äöüß")],
        );
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"));
        assert!(bytes.len() > 500);
    }

    #[test]
    fn paginate_distributes_long_content_over_multiple_pages() {
        let big = note(1, &"Viel Text\n".repeat(500));
        let lines = build_lines("Lang", &[big]);
        let pages = paginate(&lines);
        assert!(
            pages.len() >= 2,
            "erwartete mehrere Seiten, got {}",
            pages.len()
        );
        // Alle Zeilen werden genau einmal verteilt.
        assert_eq!(pages.iter().sum::<usize>(), lines.len());
    }

    #[test]
    fn paginate_short_content_fits_one_page() {
        let lines = build_lines("Kurz", &[note(1, "eine Zeile")]);
        assert_eq!(paginate(&lines), vec![lines.len()]);
    }

    #[test]
    fn single_note_pdf_export_works() {
        let bytes = export_note_to_pdf(&note(7, "Inhalt"));
        assert!(bytes.starts_with(b"%PDF-"));
    }
}
