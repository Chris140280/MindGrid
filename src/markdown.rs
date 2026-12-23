use chrono::{Datelike, NaiveDate, NaiveTime};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::models::{german_weekday_name, Note, SYMBOLS};

pub fn export_day_to_markdown(date: NaiveDate, notes: &[Note]) -> String {
    let refs: Vec<&Note> = notes.iter().collect();
    write_day_markdown(date, &refs)
}

/// Exportiert eine einzelne Notiz als Markdown-Dokument
/// (gleicher Kopf-Aufbau wie der Tagesexport).
pub fn export_note_to_markdown(note: &Note) -> String {
    let weekday = german_weekday_name(note.note_date.weekday());
    let mut out = String::new();
    out.push_str(&format!(
        "# {} ({})\n\n",
        note.note_date.format("%Y-%m-%d"),
        weekday
    ));
    let time_str = note.note_time.format("%H:%M");
    if note.author.is_empty() {
        out.push_str(&format!("## {} {}\n\n", time_str, note.symbol));
    } else {
        out.push_str(&format!(
            "## {} {} ({})\n\n",
            time_str, note.symbol, note.author
        ));
    }
    out.push_str(note.content.trim());
    out.push('\n');
    out
}

/// Exportiert eine einzelne Notiz als eigenständiges HTML-Dokument.
/// Der Inhalt wird HTML-escaped und mit erhaltenen Zeilenumbrüchen
/// (white-space: pre-wrap) dargestellt.
pub fn export_note_to_html(note: &Note) -> String {
    fn esc(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }
    let weekday = german_weekday_name(note.note_date.weekday());
    let date_de = note.note_date.format("%d.%m.%Y").to_string();
    let time = note.note_time.format("%H:%M").to_string();
    let symbol = esc(&note.symbol);
    let author = if note.author.is_empty() {
        String::new()
    } else {
        format!(" · {}", esc(&note.author))
    };
    let content = esc(note.content.trim());
    format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n<title>Notiz {date_de} {symbol}</title>\n<style>\nbody {{ font-family: 'Segoe UI', sans-serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #1a1a1a; line-height: 1.6; }}\nh1 {{ font-size: 20px; color: #555; }}\n.meta {{ color: #777; font-size: 14px; margin-bottom: 24px; }}\n.content {{ white-space: pre-wrap; }}\n</style>\n</head>\n<body>\n<h1>Notiz vom {date_de} ({weekday})</h1>\n<div class=\"meta\">{time} {symbol}{author}</div>\n<div class=\"content\">{content}</div>\n</body>\n</html>\n"
    )
}

/// Exportiert alle Notizen eines Tages als HTML-Seite.
pub fn export_day_to_html(date: NaiveDate, notes: &[Note]) -> String {
    fn esc(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }
    let weekday = german_weekday_name(date.weekday());
    let date_de = date.format("%d.%m.%Y").to_string();
    let mut body = String::new();
    for note in notes {
        let author = if note.author.is_empty() {
            String::new()
        } else {
            format!(" · {}", esc(&note.author))
        };
        body.push_str(&format!(
            "<div class=\"note\">\n<div class=\"meta\">{} {}{}</div>\n<div class=\"content\">{}</div>\n</div>\n",
            note.note_time.format("%H:%M"),
            esc(&note.symbol),
            author,
            esc(note.content.trim())
        ));
    }
    if body.is_empty() {
        body.push_str("<p><em>Keine Notizen an diesem Tag.</em></p>\n");
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n<title>MindGrid – {date_de}</title>\n<style>\nbody {{ font-family: 'Segoe UI', sans-serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #1a1a1a; line-height: 1.6; }}\nh1 {{ font-size: 20px; color: #555; }}\n.note {{ margin-bottom: 28px; }}\n.meta {{ color: #777; font-size: 14px; margin-bottom: 6px; }}\n.content {{ white-space: pre-wrap; }}\n</style>\n</head>\n<body>\n<h1>Notizen vom {date_de} ({weekday})</h1>\n{body}</body>\n</html>\n"
    )
}

/// Kern der Tagesexport-Formatierung, funktioniert mit geliehenen Notizen.
fn write_day_markdown(date: NaiveDate, notes: &[&Note]) -> String {
    let mut out = String::new();
    let weekday = german_weekday_name(date.weekday());
    out.push_str(&format!("# {} ({})\n\n", date.format("%Y-%m-%d"), weekday));

    for note in notes {
        let time_str = note.note_time.format("%H:%M");
        if note.author.is_empty() {
            out.push_str(&format!("## {} {}\n\n", time_str, note.symbol));
        } else {
            out.push_str(&format!(
                "## {} {} ({})\n\n",
                time_str, note.symbol, note.author
            ));
        }
        out.push_str(note.content.trim());
        out.push_str("\n\n---\n\n");
    }

    out
}

pub fn export_all_to_markdown(notes: &[Note]) -> String {
    let mut grouped: BTreeMap<NaiveDate, Vec<&Note>> = BTreeMap::new();
    for note in notes {
        grouped.entry(note.note_date).or_default().push(note);
    }

    let mut out = String::from("# MindGrid – Gesamtexport\n\n");
    for (date, day_notes) in grouped {
        out.push_str(&write_day_markdown(date, &day_notes));
    }
    out
}

/// Eine importierte Notiz: Datum, Uhrzeit, Symbol, Autor und Inhalt.
pub struct ImportedNote {
    pub date: NaiveDate,
    pub time: NaiveTime,
    pub symbol: String,
    pub author: String,
    pub body: String,
}

fn clean_note_body(raw_buf: &str) -> String {
    // Der eigene Export hängt an jede Notiz den Trenner `\n\n---\n\n` an;
    // genau diese Form wird hier wieder entfernt. Ein inhaltlicher Thematic
    // Break am Notizende (z. B. `Text\n\n---` am Dateiende ohne nachfolgende
    // Leerzeile, oder `---` direkt hinter Text) hat diese Form nicht und
    // bleibt dadurch erhalten.
    if let Some(without_sep) = raw_buf.strip_suffix("\n\n---\n\n") {
        return without_sep.trim().to_string();
    }
    raw_buf.trim().to_string()
}

/// Parses a Markdown file into [`ImportedNote`] entries.
/// Supports `# YYYY-MM-DD` date sections and `## HH:MM [symbol]` note sections.
/// If no `## HH:MM` sections are found, imports the whole file as one note.
/// Entries are returned chronologically sorted, oldest note first.
pub fn import_markdown(
    raw: &str,
    default_date: NaiveDate,
    default_time: NaiveTime,
) -> Vec<ImportedNote> {
    // UTF-8-BOM entfernen, damit die erste Kopfzeile (`# …` / `## …`) auch
    // bei „UTF-8 mit BOM“ erkannt wird; `trim()` entfernt U+FEFF nicht.
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    // Titelzeile des eigenen Gesamtexports ist kein Notizinhalt.
    let raw = raw.strip_prefix("# MindGrid – Gesamtexport").unwrap_or(raw);
    let mut entries: Vec<ImportedNote> = Vec::new();
    let mut current_date = default_date;
    let mut current_time: Option<NaiveTime> = None;
    let mut current_symbol = String::from("📝");
    let mut current_author = String::new();
    let mut buffer = String::new();
    let mut saw_date_header = false;

    // Schreibt den gepufferten Text als Notiz weg. Ohne Zeitsektion gilt die
    // Default-Zeit, damit Text zwischen Headern nicht verloren geht.
    let flush = |entries: &mut Vec<ImportedNote>,
                 date: NaiveDate,
                 time: Option<NaiveTime>,
                 symbol: &str,
                 author: &str,
                 buffer: &str| {
        let body = clean_note_body(buffer);
        if !body.is_empty() {
            entries.push(ImportedNote {
                date,
                time: time.unwrap_or(default_time),
                symbol: symbol.to_string(),
                author: author.to_string(),
                body,
            });
        }
    };

    for line in raw.lines() {
        let trimmed = line.trim();

        if let Some(rest) = trimmed.strip_prefix("# ") {
            let date_candidate = rest.split_whitespace().next().unwrap_or("");
            if let Ok(parsed_date) = NaiveDate::parse_from_str(date_candidate, "%Y-%m-%d") {
                // Auch Text VOR dem ersten Datums-Header wird weggeschrieben
                // (mit Default-Datum/-Zeit), statt still verworfen zu werden;
                // bei leeren Puffern ist der flush ein No-op.
                flush(
                    &mut entries,
                    current_date,
                    current_time.take(),
                    &current_symbol,
                    &current_author,
                    &buffer,
                );
                buffer.clear();
                current_date = parsed_date;
                // Symbol/Autor des Vortags nicht in die neue Notiz hinüberreichen.
                current_symbol = String::from("📝");
                current_author = String::new();
                saw_date_header = true;
                continue;
            }
        }

        if let Some(rest) = trimmed.strip_prefix("## ") {
            let mut parts = rest.split_whitespace();
            let time_token = parts.next().unwrap_or("");
            if let Ok(parsed_time) = NaiveTime::parse_from_str(time_token, "%H:%M:%S")
                .or_else(|_| NaiveTime::parse_from_str(time_token, "%H:%M"))
            {
                flush(
                    &mut entries,
                    current_date,
                    current_time.take(),
                    &current_symbol,
                    &current_author,
                    &buffer,
                );
                buffer.clear();
                current_time = Some(parsed_time);

                // Rest der Headerzeile auswerten: erst das optionale Symbol,
                // dann optional `(autor)`; alles darüber hinausgehende Text
                // bleibt als erste Inhaltszeile erhalten, statt still
                // verworfen zu werden.
                // NB: `time_token` stammt aus split_whitespace und ist nicht
                // zwingend ein Präfix von `rest` (z. B. doppeltes Leerzeichen
                // nach `## `) — daher den Offset suchen statt zu addieren.
                let token_end = rest
                    .find(time_token)
                    .map(|i| i + time_token.len())
                    .unwrap_or(0);
                let mut remainder = rest[token_end..].trim();
                let token = remainder.split_whitespace().next().unwrap_or("");
                if SYMBOLS.iter().any(|s| s.icon == token) {
                    current_symbol = token.to_string();
                    remainder = remainder[token.len()..].trim();
                } else {
                    current_symbol = String::from("📝");
                }
                // `(autor)` erkennen — auch mehrteilig („Vorname Nachname“) —
                // und ins author-Feld übernehmen, statt ihn im Text zu lassen
                // oder still zu verwerfen.
                current_author = String::new();
                if remainder.starts_with('(') {
                    if let Some(close) = remainder.find(')') {
                        current_author = remainder[1..close].trim().to_string();
                        remainder = remainder[close + 1..].trim();
                    }
                }
                if !remainder.is_empty() {
                    buffer.push_str(remainder);
                    buffer.push('\n');
                }
                continue;
            }
        }

        buffer.push_str(line);
        buffer.push('\n');
    }

    if let Some(t) = current_time {
        flush(
            &mut entries,
            current_date,
            Some(t),
            &current_symbol,
            &current_author,
            &buffer,
        );
    } else if saw_date_header {
        flush(
            &mut entries,
            current_date,
            None,
            &current_symbol,
            &current_author,
            &buffer,
        );
    } else if entries.is_empty() {
        let body = raw.trim();
        if !body.is_empty() {
            entries.push(ImportedNote {
                date: current_date,
                time: default_time,
                symbol: String::from("📝"),
                author: String::new(),
                body: body.to_string(),
            });
        }
    }

    sort_chronologically(&mut entries);

    entries
}

/// Sorts entries ascending by date and time (oldest note first), keeping the
/// original order for entries with identical date and time.
fn sort_chronologically(entries: &mut [ImportedNote]) {
    entries.sort_by(|a, b| a.date.cmp(&b.date).then(a.time.cmp(&b.time)));
}

/// Exports all notes grouped by date into a ZIP archive containing one `.md` file per day
/// (`YYYY/MM/YYYY-MM-DD.md`).
pub fn export_notes_to_zip_bytes(notes: &[Note]) -> Result<Vec<u8>, String> {
    let mut grouped: BTreeMap<NaiveDate, Vec<&Note>> = BTreeMap::new();
    for note in notes {
        grouped.entry(note.note_date).or_default().push(note);
    }

    let cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (date, day_notes) in grouped {
        let entry_path = format!(
            "{}/{:02}/{}.md",
            date.year(),
            date.month(),
            date.format("%Y-%m-%d")
        );
        let md = write_day_markdown(date, &day_notes);
        zip.start_file(&entry_path, options)
            .map_err(|e| format!("ZIP-Eintrag konnte nicht erstellt werden: {e}"))?;
        zip.write_all(md.as_bytes())
            .map_err(|e| format!("ZIP-Daten konnten nicht geschrieben werden: {e}"))?;
    }

    let cursor = zip
        .finish()
        .map_err(|e| format!("ZIP-Archiv konnte nicht abgeschlossen werden: {e}"))?;
    Ok(cursor.into_inner())
}

fn extract_date_from_zip_entry_name(name: &str) -> Option<NaiveDate> {
    let stem = Path::new(name).file_stem()?.to_str()?;
    let candidate = stem
        .strip_prefix("T2Notes_")
        .or_else(|| stem.strip_prefix("MindGrid_"))
        .or_else(|| stem.strip_prefix("SynapseNotes_"))
        .unwrap_or(stem);
    NaiveDate::parse_from_str(candidate, "%Y-%m-%d").ok()
}

// ---------------------------------------------------------------------------
// Datum aus Ordnerstrukturen (z. B. `2024/03/15-Notizen.md`, `2024-03/15/foo.md`,
// `Journal/2024-03-15/tagebuch.md`, `2024/März/Notizen.md`)
// ---------------------------------------------------------------------------

const MIN_PATH_YEAR: i32 = 1900;
const MAX_PATH_YEAR: i32 = 2100;

/// Führende Ziffern eines Segments als Zahl, plus Anzahl der Ziffern.
fn leading_digits(seg: &str) -> Option<(u32, usize)> {
    let n = seg.chars().take_while(|c| c.is_ascii_digit()).count();
    if n == 0 {
        return None;
    }
    let v = seg[..n].parse::<u32>().ok()?;
    Some((v, n))
}

/// Nach den erkannten Ziffern darf keine weitere Ziffer folgen,
/// sonst ist das Muster etwas anderes (z. B. `20240102` statt `2024`).
fn digit_boundary_ok(seg: &str, digits: usize) -> bool {
    seg.as_bytes()
        .get(digits)
        .is_none_or(|&b| !b.is_ascii_digit())
}

/// `JJJJ-MM-TT` oder `JJJJ_MM_TT` am Anfang eines Segments (z. B. Ordner
/// `2024-03-15` oder Datei `2024-03-15-foo.md`).
pub(crate) fn full_date_prefix(seg: &str) -> Option<NaiveDate> {
    let b = seg.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let sep1 = b[4];
    let sep2 = b[7];
    let is_sep = |c: u8| c == b'-' || c == b'_';
    let all_digits = |r: &[u8]| r.iter().all(|c| c.is_ascii_digit());
    if !(all_digits(&b[0..4])
        && is_sep(sep1)
        && all_digits(&b[5..7])
        && all_digits(&b[8..10])
        && sep1 == sep2
        && is_sep(sep2))
    {
        return None;
    }
    let date = NaiveDate::parse_from_str(
        &format!("{}-{}-{}", &seg[0..4], &seg[5..7], &seg[8..10]),
        "%Y-%m-%d",
    )
    .ok()?;
    ((MIN_PATH_YEAR..=MAX_PATH_YEAR).contains(&date.year())).then_some(date)
}

/// `JJJJ` am Anfang eines Segments (Ordner wie `2024` oder `2024- Archiv`).
fn year_from_segment(seg: &str) -> Option<i32> {
    let (v, n) = leading_digits(seg)?;
    if n != 4 || !digit_boundary_ok(seg, n) {
        return None;
    }
    let y = v as i32;
    (MIN_PATH_YEAR..=MAX_PATH_YEAR).contains(&y).then_some(y)
}

/// `JJJJ-MM` am Anfang eines Segments (Ordner wie `2024-03`).
fn year_month_from_segment(seg: &str) -> Option<(i32, u32)> {
    let (y, n) = leading_digits(seg)?;
    if n != 4 {
        return None;
    }
    let rest = &seg[4..];
    if !(rest.len() >= 2 && (rest.starts_with('-') || rest.starts_with('_'))) {
        return None;
    }
    let mpart = &rest[1..];
    let (m, mn) = leading_digits(mpart)?;
    if mn > 2 || !digit_boundary_ok(mpart, mn) || !(1..=12).contains(&m) {
        return None;
    }
    Some((y as i32, m))
}

/// Monat aus einem Segmente Anfang: 1–2 Ziffern (`03`, `3`) oder
/// Monatsname (deutsch/englisch, z. B. `März`, `Maerz`, `Mar`).
fn month_from_segment(seg: &str) -> Option<u32> {
    let s = seg.trim();
    if let Some((v, n)) = leading_digits(s) {
        if n <= 2 && digit_boundary_ok(s, n) && (1..=12).contains(&v) {
            return Some(v);
        }
        return None;
    }
    let word: String = s
        .chars()
        .take_while(|c| c.is_alphabetic())
        .collect::<String>()
        .to_lowercase();
    month_from_name(&word)
}

fn month_from_name(name: &str) -> Option<u32> {
    const NAMES: &[(&str, u32)] = &[
        ("januar", 1),
        ("january", 1),
        ("jan", 1),
        ("februar", 2),
        ("february", 2),
        ("feb", 2),
        ("märz", 3),
        ("maerz", 3),
        ("mär", 3),
        ("march", 3),
        ("mar", 3),
        ("april", 4),
        ("apr", 4),
        ("mai", 5),
        ("may", 5),
        ("juni", 6),
        ("june", 6),
        ("jun", 6),
        ("juli", 7),
        ("july", 7),
        ("jul", 7),
        ("august", 8),
        ("aug", 8),
        ("september", 9),
        ("sep", 9),
        ("oktober", 10),
        ("october", 10),
        ("okt", 10),
        ("oct", 10),
        ("november", 11),
        ("nov", 11),
        ("dezember", 12),
        ("december", 12),
        ("dez", 12),
        ("dec", 12),
    ];
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
}

/// Tag aus dem Anfang eines Segments (`15`, `15-Notizen.md`, `15 foo`).
fn day_from_segment(seg: &str) -> Option<u32> {
    let s = seg.trim();
    let (v, n) = leading_digits(s)?;
    if n > 2 || !digit_boundary_ok(s, n) || !(1..=31).contains(&v) {
        return None;
    }
    Some(v)
}

/// Liest ein Datum aus der Ordnerstruktur eines ZIP-Eintrags, damit Notizen
/// auch dann dem richtigen Jahr/Monat/Tag zugeordnet werden, wenn der
/// Dateiname selbst kein vollständiges Datum trägt.
///
/// Erkannt werden (von links nach rechts im Pfad):
/// - Ordner/Dateien mit vollständigem Datum (`2024-03-15`)
/// - Kombinierte Ordner (`2024-03`) mit optionalem Tagesordner/-datei (`15`)
/// - Jahres-, Monats- und Tagesordner (`2024/03/15`), auch mit Monatsnamen
///   (`2024/März`) und Tagespräfix im Dateinamen (`2024/03/15-Notizen.md`)
///
/// Fehlt der Tag, wird der 1. des Monats angenommen; ein bloßer Jahresordner
/// liefert kein Datum (zu ungenau für die chronologische Sortierung).
fn extract_date_from_folder_path(name: &str) -> Option<NaiveDate> {
    let segments: Vec<&str> = name.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let mut i = 0usize;
    while i < segments.len() {
        let seg = segments[i].trim();
        if let Some(date) = full_date_prefix(seg) {
            return Some(date);
        }
        if let Some((y, m)) = year_month_from_segment(seg) {
            let day = segments.get(i + 1).and_then(|s| day_from_segment(s.trim()));
            return NaiveDate::from_ymd_opt(y, m, day.unwrap_or(1));
        }
        if let Some(y) = year_from_segment(seg) {
            if let Some(next) = segments.get(i + 1) {
                if let Some(m) = month_from_segment(next.trim()) {
                    let day = segments.get(i + 2).and_then(|s| day_from_segment(s.trim()));
                    return NaiveDate::from_ymd_opt(y, m, day.unwrap_or(1));
                }
            }
            // Nur ein Jahresordner: kein verlässliches Datum, weitersuchen.
        }
        i += 1;
    }
    None
}

/// Dekodiert importierte Datei-Bytes: Gültiges UTF-8 (mit oder ohne BOM)
/// hat Vorrang; andernfalls wird als Windows-1252 gelesen, damit deutsche
/// Umlaute aus ANSI-Dateien lesbar bleiben statt zu U+FFFD zu werden.
pub(crate) fn decode_import_bytes(bytes: &[u8]) -> String {
    // UTF-8-BOM entfernen, bevor dekodiert wird.
    let bytes = bytes
        .strip_prefix([0xEF, 0xBB, 0xBF].as_slice())
        .unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    // Kein gültiges UTF-8: als Windows-1252 dekodieren.
    bytes.iter().map(|&b| cp1252_to_char(b)).collect()
}

/// Ein CP1252-Byte als Zeichen: 0x80–0x9F gemäß CP1252-Tabelle (die fünf
/// undefinierten Positionen als U+FFFD), alle anderen Bytes als Latin-1.
fn cp1252_to_char(b: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}',
        '\u{017D}', '\u{FFFD}', '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
    ];
    if (0x80..=0x9F).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// Imports all `.md` and `.txt` files from a ZIP archive.
/// Returns `(entries, imported_file_count)`. Entries are chronologically
/// sorted, oldest note first.
pub fn import_markdown_zip<R: Read + Seek>(
    reader: R,
    default_date: NaiveDate,
    default_time: NaiveTime,
) -> Result<(Vec<ImportedNote>, usize), String> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| format!("ZIP-Archiv konnte nicht geöffnet werden: {e}"))?;

    // Zusätzlich zum Limit pro Eintrag: Anzahl gelesener Dateien und
    // kumulierte Gesamtgröße begrenzen. Ohne diese Limits könnte ein
    // präpariertes ZIP mit vielen Einträgen die akkumulierten Import-Texte
    // beliebig wachsen lassen (OOM).
    const MAX_IMPORT_FILES: usize = 2000;
    const MAX_IMPORT_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

    let mut all_entries = Vec::new();
    let mut file_count = 0usize;
    let mut read_file_count = 0usize;
    let mut total_bytes: u64 = 0;

    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|e| format!("ZIP-Eintrag konnte nicht gelesen werden: {e}"))?;

        if file.is_dir() {
            continue;
        }

        let name = file
            .name()
            .map_err(|e| format!("Ungültiger Dateiname im ZIP: {e}"))?
            .into_owned();
        if name.starts_with("__MACOSX/") {
            continue;
        }
        let file_name = Path::new(&name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if file_name.starts_with("._") {
            continue;
        }

        let is_markdown = Path::new(&name)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("txt"));
        if !is_markdown {
            continue;
        }

        // Eintragszahl-Limit: zählt die Dateien, die tatsächlich zum
        // Import gelesen werden (übersprungene wie Verzeichnisse,
        // __MACOSX/ oder Nicht-Markdown-Dateien zählen nicht mit).
        read_file_count += 1;
        if read_file_count > MAX_IMPORT_FILES {
            return Err("ZIP-Archiv enthält zu viele Dateien (Maximum: 2000).".to_string());
        }

        // Größenlimit pro Eintrag (100 MB): schützt vor Zip-Bomben und
        // versehentlichen Riesen-Dateien; ohne Limit würde read_to_end das
        // Archiv vollständig in den Speicher laden. Das Limit wird doppelt
        // geprüft: am Header und beim tatsächlichen Lesen (`take`), da der
        // Header gelogen sein kann.
        const MAX_IMPORT_ENTRY_BYTES: u64 = 100 * 1024 * 1024;
        if file.size() > MAX_IMPORT_ENTRY_BYTES {
            return Err(format!(
                "Datei '{name}' im ZIP ist zu groß (Maximum: 100 MB)."
            ));
        }

        // Kumulierte Gesamtgröße über alle gelesenen Einträge — wie das
        // Einzel-Limit doppelt prüfen: am Header (kann gelogen sein) und
        // nach dem tatsächlichen Lesen. `saturating_add`, damit ein
        // manipulierter Header mit riesiger Größenangabe nicht überläuft.
        if total_bytes.saturating_add(file.size()) > MAX_IMPORT_TOTAL_BYTES {
            return Err("ZIP-Archiv ist insgesamt zu groß (Maximum: 256 MB).".to_string());
        }

        let mut bytes = Vec::new();
        file.take(MAX_IMPORT_ENTRY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Datei '{name}' im ZIP konnte nicht gelesen werden: {e}"))?;
        if bytes.len() as u64 > MAX_IMPORT_ENTRY_BYTES {
            return Err(format!(
                "Datei '{name}' im ZIP ist zu groß (Maximum: 100 MB)."
            ));
        }
        total_bytes += bytes.len() as u64;
        if total_bytes > MAX_IMPORT_TOTAL_BYTES {
            return Err("ZIP-Archiv ist insgesamt zu groß (Maximum: 256 MB).".to_string());
        }
        let raw = decode_import_bytes(&bytes);

        // Datumshierarchie: Dateiname → Ordnerstruktur → Standarddatum.
        // Datumsüberschriften im Dateiinhalt (`# JJJJ-MM-TT`) überschreiben
        // das Standarddatum weiterhin.
        let file_default_date = extract_date_from_zip_entry_name(&name)
            .or_else(|| extract_date_from_folder_path(&name))
            .unwrap_or(default_date);
        let parsed = import_markdown(&raw, file_default_date, default_time);
        if !parsed.is_empty() {
            file_count += 1;
            all_entries.extend(parsed);
        }
    }

    sort_chronologically(&mut all_entries);

    Ok((all_entries, file_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_note_export_markdown_and_html() {
        let note = Note {
            id: 1,
            note_date: NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            note_time: NaiveTime::from_hms_opt(10, 30, 0).unwrap(),
            symbol: "💡".to_string(),
            content: "Zeile 1\nZeile <2> & \"3\"".to_string(),
            code_language: String::new(),
            author: "tester".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        };

        let md = export_note_to_markdown(&note);
        assert!(md.contains("# 2026-03-15"));
        assert!(md.contains("## 10:30 💡 (tester)"));
        assert!(md.contains("Zeile 1\nZeile <2> & \"3\""));

        let html = export_note_to_html(&note);
        assert!(html.contains("<html lang=\"de\">"));
        assert!(html.contains("Notiz vom 15.03.2026"));
        // HTML-Escaping: keine rohen Tags aus dem Inhalt.
        assert!(html.contains("Zeile &lt;2&gt; &amp; &quot;3&quot;"));
        assert!(!html.contains("Zeile <2>"));
    }

    #[test]
    fn test_markdown_roundtrip() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t1 = NaiveTime::from_hms_opt(9, 15, 0).unwrap();
        let t2 = NaiveTime::from_hms_opt(14, 45, 0).unwrap();
        let notes = vec![
            Note {
                id: 1,
                note_date: d,
                note_time: t1,
                symbol: "💡".into(),
                content: "Projektidee aufgeschrieben".into(),
                author: "alice".into(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
            Note {
                id: 2,
                note_date: d,
                note_time: t2,
                symbol: "✅".into(),
                content: "Meeting abgeschlossen".into(),
                author: String::new(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
        ];

        let md = export_day_to_markdown(d, &notes);
        let parsed = import_markdown(&md, d, t1);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].date, d);
        assert_eq!(parsed[0].time, t1);
        assert_eq!(parsed[0].symbol, "💡");
        assert_eq!(parsed[0].body, "Projektidee aufgeschrieben");
        assert_eq!(parsed[1].symbol, "✅");
        assert_eq!(parsed[1].body, "Meeting abgeschlossen");
    }

    #[test]
    fn test_plain_markdown_import() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let raw = "# Meine Notiz\n\nEinfacher Text ohne Zeitstempel.";
        let parsed = import_markdown(raw, d, t);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].date, d);
        assert_eq!(parsed[0].time, t);
        assert_eq!(parsed[0].symbol, "📝");
        assert!(parsed[0].body.contains("Einfacher Text"));
    }

    #[test]
    fn test_bom_date_header_is_recognized() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "\u{feff}# 2026-08-15\n\nText nach BOM.";
        let parsed = import_markdown(raw, d, t);
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].date, d,
            "BOM darf die Datums-Kopfzeile nicht blockieren"
        );
        assert_eq!(parsed[0].body, "Text nach BOM.");
    }

    #[test]
    fn test_cp1252_umlauts_survive_decode() {
        // "März über" in Windows-1252: ä = 0xE4, ü = 0xFC.
        let decoded = decode_import_bytes(&[0x4D, 0xE4, 0x72, 0x7A, 0x20, 0xFC, 0x62, 0x65, 0x72]);
        assert_eq!(decoded, "März über");
        // CP1252-Sonderzeichen: € = 0x80, „ = 0x84; undefiniert 0x81 → U+FFFD.
        assert_eq!(decode_import_bytes(&[0x80, 0x84]), "\u{20AC}\u{201E}");
        assert_eq!(decode_import_bytes(&[0x81]), "\u{FFFD}");
        // Gültiges UTF-8 hat Vorrang, auch mit BOM.
        assert_eq!(
            decode_import_bytes(&[0xEF, 0xBB, 0xBF, 0x6D, 0xC3, 0xA4]),
            "m\u{00E4}"
        );
    }

    #[test]
    fn test_header_rest_text_is_kept_as_content() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "## 09:00 Meeting Notizen\n\nHaupttext.";
        let parsed = import_markdown(raw, d, t);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].time, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        assert!(
            parsed[0].body.contains("Meeting Notizen"),
            "{}",
            parsed[0].body
        );
        assert!(parsed[0].body.contains("Haupttext."), "{}", parsed[0].body);
        // Autor in Klammern wird erkannt und aus dem Inhalt entfernt.
        let raw_author = "## 10:00 💡 (alice)\n\nIdee.";
        let parsed_author = import_markdown(raw_author, d, t);
        assert_eq!(parsed_author[0].symbol, "💡");
        assert_eq!(parsed_author[0].body, "Idee.");
    }

    #[test]
    fn test_roundtrip_content_with_time_subheading_keeps_text() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let note = Note {
            id: 1,
            note_date: d,
            note_time: t,
            symbol: "📝".into(),
            content: "Standup\n\n## 12:00 Treffen\n\nAgenda besprechen".into(),
            author: String::new(),
            code_language: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };

        let exported = export_day_to_markdown(d, &[note]);
        let imported = import_markdown(&exported, d, t);

        // Der Unterabschnitt `## 12:00 Treffen` wird als Zeitsektion
        // gedeutet (Semantik des Formats), aber kein Text geht verloren:
        // alle Inhaltsteile müssen im Import wieder auftauchen.
        let combined = imported
            .iter()
            .map(|e| e.body.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(combined.contains("Standup"), "{}", combined);
        assert!(combined.contains("Treffen"), "{}", combined);
        assert!(combined.contains("Agenda besprechen"), "{}", combined);
    }

    #[test]
    fn test_zip_roundtrip_and_non_md_skip() {
        let d1 = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t1 = NaiveTime::from_hms_opt(8, 30, 0).unwrap();
        let t2 = NaiveTime::from_hms_opt(16, 0, 0).unwrap();
        let notes = vec![
            Note {
                id: 1,
                note_date: d1,
                note_time: t1,
                symbol: "📌".into(),
                content: "Erster Tag".into(),
                author: String::new(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
            Note {
                id: 2,
                note_date: d2,
                note_time: t2,
                symbol: "🔥".into(),
                content: "Zweiter Tag".into(),
                author: "bob".into(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
        ];

        let zip_bytes = export_notes_to_zip_bytes(&notes).expect("zip export");
        let (imported, file_count) =
            import_markdown_zip(Cursor::new(zip_bytes), d1, t1).expect("zip import");

        assert_eq!(file_count, 2);
        assert_eq!(imported.len(), 2);
        assert_eq!(imported[0].date, d1);
        assert_eq!(imported[0].time, t1);
        assert_eq!(imported[0].symbol, "📌");
        assert_eq!(imported[0].body, "Erster Tag");
        assert_eq!(imported[1].date, d2);
        assert_eq!(imported[1].time, t2);
        assert_eq!(imported[1].symbol, "🔥");
        assert_eq!(imported[1].body, "Zweiter Tag");
    }

    #[test]
    fn test_import_sorts_chronologically_oldest_first() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let raw = "\
# 2026-11-27

## 08:00 Notiz am Folgetag

Text 2.

# 2026-11-25

## 22:30 Späte Notiz

Text 3.

# 2026-11-26

## 07:15 Frühe Notiz

Text 1.
";
        let parsed = import_markdown(raw, fallback_date, t);
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            parsed[0].date,
            NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
        );
        assert_eq!(parsed[0].time, NaiveTime::from_hms_opt(22, 30, 0).unwrap());
        // Der Rest der Headerzeile ("Späte Notiz") bleibt als Inhaltszeile
        // erhalten und geht nicht mehr verloren.
        assert!(parsed[0].body.contains("Text 3."), "{}", parsed[0].body);
        assert!(parsed[0].body.contains("Späte Notiz"), "{}", parsed[0].body);
        assert_eq!(
            parsed[1].date,
            NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()
        );
        assert_eq!(
            parsed[2].date,
            NaiveDate::from_ymd_opt(2026, 11, 27).unwrap()
        );

        let raw_same_day = "\
## 15:45 Nachmittag

Zweiter Text.

## 09:00 Vormittag

Erster Text.
";
        let parsed_same_day = import_markdown(raw_same_day, fallback_date, t);
        assert_eq!(parsed_same_day.len(), 2);
        assert_eq!(
            parsed_same_day[0].time,
            NaiveTime::from_hms_opt(9, 0, 0).unwrap()
        );
        assert_eq!(
            parsed_same_day[1].time,
            NaiveTime::from_hms_opt(15, 45, 0).unwrap()
        );
    }

    #[test]
    fn test_zip_import_sorts_files_chronologically() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        let cursor = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default();

        zip.start_file("2026/03/2026-03-02.md", opts).unwrap();
        zip.write_all(b"Zweiter Tag").unwrap();
        zip.start_file("2026/03/2026-03-01.md", opts).unwrap();
        zip.write_all(b"Erster Tag").unwrap();

        let bytes = zip.finish().unwrap().into_inner();
        let (imported, _) =
            import_markdown_zip(Cursor::new(bytes), fallback_date, default_time).unwrap();

        assert_eq!(imported.len(), 2);
        assert_eq!(
            imported[0].date,
            NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
        );
        assert_eq!(imported[0].body, "Erster Tag");
        assert_eq!(
            imported[1].date,
            NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()
        );
        assert_eq!(imported[1].body, "Zweiter Tag");
    }

    #[test]
    fn test_zip_import_rejects_too_many_files() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        let cursor = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default();

        // 2001 Markdown-Dateien: eine über dem Limit von 2000.
        for i in 0..2001 {
            zip.start_file(format!("2026/01/{i:04}.md"), opts).unwrap();
            zip.write_all(b"x").unwrap();
        }

        let bytes = zip.finish().unwrap().into_inner();
        let result = import_markdown_zip(Cursor::new(bytes), fallback_date, default_time);
        let Err(e) = result else {
            panic!("ZIP mit zu vielen Dateien wurde nicht abgelehnt");
        };
        assert!(e.contains("zu viele Dateien"), "{e}");
    }

    #[test]
    fn test_zip_import_uses_filename_date_fallback_and_ignores_non_md() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        let cursor = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default();

        zip.start_file("2026/05/2026-05-14.md", opts).unwrap();
        zip.write_all(b"Notiz ohne Ueberschrift").unwrap();

        zip.start_file("image.png", opts).unwrap();
        zip.write_all(b"not markdown").unwrap();

        zip.start_file("__MACOSX/2026-05-14.md", opts).unwrap();
        zip.write_all(b"ignored").unwrap();

        let bytes = zip.finish().unwrap().into_inner();
        let (imported, file_count) =
            import_markdown_zip(Cursor::new(bytes), fallback_date, default_time).unwrap();

        assert_eq!(file_count, 1);
        assert_eq!(imported.len(), 1);
        assert_eq!(
            imported[0].date,
            NaiveDate::from_ymd_opt(2026, 5, 14).unwrap()
        );
        assert_eq!(imported[0].body, "Notiz ohne Ueberschrift");
    }

    #[test]
    fn test_export_all_roundtrip_drops_preamble_and_preserves_subheadings_and_hr() {
        let d1 = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t1 = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let t2 = NaiveTime::from_hms_opt(15, 30, 0).unwrap();
        let notes = vec![
            Note {
                id: 1,
                note_date: d1,
                note_time: t1,
                symbol: "📝".into(),
                content: "Einleitung\n\n## Details\n\nPunkt 1\n\n---\n\nPunkt 2".into(),
                author: "alice".into(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
            Note {
                id: 2,
                note_date: d2,
                note_time: t2,
                symbol: "🎯".into(),
                content: "Zweite Notiz".into(),
                author: String::new(),
                code_language: String::new(),
                created_at: String::new(),
                updated_at: String::new(),
            },
        ];

        let exported = export_all_to_markdown(&notes);
        let imported = import_markdown(&exported, d1, t1);

        assert_eq!(imported.len(), 2);
        assert_eq!(imported[0].date, d1);
        assert_eq!(imported[0].time, t1);
        assert_eq!(imported[0].symbol, "📝");
        assert_eq!(
            imported[0].body,
            "Einleitung\n\n## Details\n\nPunkt 1\n\n---\n\nPunkt 2"
        );
        assert_eq!(imported[1].date, d2);
        assert_eq!(imported[1].time, t2);
        assert_eq!(imported[1].symbol, "🎯");
        assert_eq!(imported[1].body, "Zweite Notiz");
    }

    #[test]
    fn test_import_date_header_without_time_uses_header_date() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "# 2026-08-15\n\nTageszusammenfassung ohne Uhrzeit.";
        let parsed = import_markdown(raw, fallback_date, default_time);

        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].date,
            NaiveDate::from_ymd_opt(2026, 8, 15).unwrap()
        );
        assert_eq!(parsed[0].time, default_time);
        assert_eq!(parsed[0].body, "Tageszusammenfassung ohne Uhrzeit.");
    }

    #[test]
    fn test_import_timeless_text_between_date_headers_is_kept() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "# 2026-08-15\n\nNotiz ohne Uhrzeit an Tag 1.\n\n# 2026-08-16\n\n## 09:00\nMit Uhrzeit.";
        let parsed = import_markdown(raw, fallback_date, default_time);

        // Vorher ging "Notiz ohne Uhrzeit an Tag 1." still verloren.
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0].date,
            NaiveDate::from_ymd_opt(2026, 8, 15).unwrap()
        );
        assert_eq!(parsed[0].time, default_time);
        assert_eq!(parsed[0].body, "Notiz ohne Uhrzeit an Tag 1.");
        assert_eq!(
            parsed[1].date,
            NaiveDate::from_ymd_opt(2026, 8, 16).unwrap()
        );
        assert_eq!(parsed[1].time, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        assert_eq!(parsed[1].body, "Mit Uhrzeit.");
    }

    #[test]
    fn test_import_text_between_date_and_time_header_is_kept() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "# 2026-08-15\nTageseinstieg.\n\n## 09:00\nErste Notiz.";
        let parsed = import_markdown(raw, fallback_date, default_time);

        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].body, "Erste Notiz.");
        assert_eq!(parsed[0].time, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        assert_eq!(parsed[1].body, "Tageseinstieg.");
        assert_eq!(parsed[1].time, default_time);
    }

    #[test]
    fn test_extract_date_from_folder_path() {
        let d = |y: i32, m: u32, day: u32| NaiveDate::from_ymd_opt(y, m, day).unwrap();

        // Jahres-/Monats-/Tagesordner
        assert_eq!(
            extract_date_from_folder_path("2024/03/15/Notizen.md"),
            Some(d(2024, 3, 15))
        );
        // Tag im Dateinamen
        assert_eq!(
            extract_date_from_folder_path("2024/03/15-Notizen.md"),
            Some(d(2024, 3, 15))
        );
        // Kombinierter Jahres-Monats-Ordner
        assert_eq!(
            extract_date_from_folder_path("Backup/2024-03/15/foo.md"),
            Some(d(2024, 3, 15))
        );
        assert_eq!(
            extract_date_from_folder_path("2024_03/Notizen.md"),
            Some(d(2024, 3, 1))
        );
        // Datumsordner
        assert_eq!(
            extract_date_from_folder_path("Journal/2024-03-15/tagebuch.md"),
            Some(d(2024, 3, 15))
        );
        // Monatsname (deutsch/englisch)
        assert_eq!(
            extract_date_from_folder_path("2024/März/Notizen.md"),
            Some(d(2024, 3, 1))
        );
        assert_eq!(
            extract_date_from_folder_path("2024/March 2024/foo.txt"),
            Some(d(2024, 3, 1))
        );
        // Tag fehlt → 1. des Monats
        assert_eq!(
            extract_date_from_folder_path("2024/03/Notizen.md"),
            Some(d(2024, 3, 1))
        );
        // Nur Jahresordner → kein Datum
        assert_eq!(extract_date_from_folder_path("2024/Notizen.md"), None);
        // Gar keine Datumsstruktur → kein Datum
        assert_eq!(
            extract_date_from_folder_path("Notizen/Allgemein/foo.md"),
            None
        );
    }

    #[test]
    fn test_zip_import_uses_folder_structure_for_dates() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        let cursor = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default();

        zip.start_file("2024/03/15-Projekt Notizen.md", opts)
            .unwrap();
        zip.write_all(b"Inhalt mit Ordnerdatum").unwrap();
        zip.start_file("2024/06/Tagebuch.md", opts).unwrap();
        zip.write_all(b"# 2024-06-20\n\nKopfzeile gewinnt ueber Ordner")
            .unwrap();
        zip.start_file("Sonstiges/ohne-datum.md", opts).unwrap();
        zip.write_all(b"Ohne jede Datumsstruktur").unwrap();

        let bytes = zip.finish().unwrap().into_inner();
        let (imported, file_count) =
            import_markdown_zip(Cursor::new(bytes), fallback_date, default_time).unwrap();

        assert_eq!(file_count, 3);
        assert_eq!(imported.len(), 3);
        // chronologisch sortiert nach Jahr/Monat/Tag
        assert_eq!(
            imported[0].date,
            NaiveDate::from_ymd_opt(2024, 3, 15).unwrap()
        );
        assert_eq!(imported[0].body, "Inhalt mit Ordnerdatum");
        assert_eq!(
            imported[1].date,
            NaiveDate::from_ymd_opt(2024, 6, 20).unwrap()
        );
        assert_eq!(
            imported[2].date, fallback_date,
            "ohne Datumsstruktur gilt das ausgewählte Datum"
        );
    }

    #[test]
    fn test_text_before_first_date_header_is_kept() {
        let fallback_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let default_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let raw = "\
Einleitung vor allem.

# 2026-08-15

## 09:00
Tagesnotiz.
";
        let parsed = import_markdown(raw, fallback_date, default_time);

        assert_eq!(parsed.len(), 2);
        // Der Text vor dem ersten Datums-Header wird wie der Fallback-Fall
        // (gar kein Datums-Header) zugeordnet: Default-Datum und -Zeit.
        assert_eq!(parsed[0].date, fallback_date);
        assert_eq!(parsed[0].time, default_time);
        assert_eq!(parsed[0].symbol, "📝");
        assert_eq!(parsed[0].body, "Einleitung vor allem.");
        assert_eq!(
            parsed[1].date,
            NaiveDate::from_ymd_opt(2026, 8, 15).unwrap()
        );
        assert_eq!(parsed[1].body, "Tagesnotiz.");
    }

    #[test]
    fn test_import_preserves_trailing_thematic_break() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        // Inhaltliches `---` am Notizende (ohne nachfolgende Leerzeile) bleibt.
        let parsed = import_markdown("## 09:00 Notiz\n\nText\n\n---", d, t);
        assert_eq!(parsed[0].body, "Notiz\n\nText\n\n---");

        // Auch ohne Leerzeile vor dem Strich.
        let parsed = import_markdown("## 09:00 Notiz\n\nText\n---", d, t);
        assert_eq!(parsed[0].body, "Notiz\n\nText\n---");
    }

    #[test]
    fn test_roundtrip_keeps_content_trailing_thematic_break() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let note = Note {
            id: 1,
            note_date: d,
            note_time: t,
            symbol: "📝".into(),
            content: "Abschluss\n\n---".into(),
            author: String::new(),
            code_language: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };

        // Der Export hängt den Format-Trenner hinter den inhaltlichen Strich;
        // beim Import wird genau ein Trenner entfernt, der Inhalt bleibt.
        let exported = export_day_to_markdown(d, &[note]);
        let imported = import_markdown(&exported, d, t);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].body, "Abschluss\n\n---");

        // Der eigene Format-Trenner wird weiterhin erkannt und entfernt.
        let note_plain = Note {
            id: 2,
            note_date: d,
            note_time: t,
            symbol: "📝".into(),
            content: "Ohne Strich".into(),
            author: String::new(),
            code_language: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        let exported = export_day_to_markdown(d, &[note_plain]);
        let imported = import_markdown(&exported, d, t);
        assert_eq!(imported[0].body, "Ohne Strich");
    }

    #[test]
    fn test_import_author_detection() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

        // Mehrteiliger Autor in Klammern wird erkannt und ins author-Feld
        // übernommen, statt im Notiztext zu bleiben.
        let parsed = import_markdown("## 09:00 💡 (Ada Lovelace)\n\nIdee notiert.", d, t);
        assert_eq!(parsed[0].symbol, "💡");
        assert_eq!(parsed[0].author, "Ada Lovelace");
        assert_eq!(parsed[0].body, "Idee notiert.");

        // Einzeiliger Autor verhält sich wie bisher (erkannt, aus dem Text).
        let parsed_single = import_markdown("## 11:00 ✅ (alice)\n\nErledigt.", d, t);
        assert_eq!(parsed_single[0].author, "alice");
        assert_eq!(parsed_single[0].body, "Erledigt.");

        // Autor zusammen mit restlichem Headertext.
        let parsed_mixed = import_markdown("## 12:00 (Bob Marley) Meeting\n\nProtokoll.", d, t);
        assert_eq!(parsed_mixed[0].author, "Bob Marley");
        assert_eq!(parsed_mixed[0].body, "Meeting\n\nProtokoll.");

        // Ohne Autor bleibt das Feld leer.
        let parsed_none = import_markdown("## 13:00 📌\n\nOhne Autor.", d, t);
        assert_eq!(parsed_none[0].author, "");
        assert_eq!(parsed_none[0].body, "Ohne Autor.");
    }

    #[test]
    fn test_export_day_to_html_escapes_and_lists_notes() {
        let d = NaiveDate::from_ymd_opt(2024, 3, 15).unwrap();
        let t = NaiveTime::from_hms_opt(9, 30, 0).unwrap();
        let note = Note {
            id: 1,
            note_date: d,
            note_time: t,
            symbol: "📝".into(),
            content: "Text mit <b>HTML</b> & \"Quotes\"".into(),
            author: "Ada".into(),
            code_language: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        let html = export_day_to_html(d, &[note]);
        assert!(html.contains("<html lang=\"de\">"));
        assert!(html.contains("15.03.2024"));
        assert!(html.contains("09:30"));
        assert!(html.contains("Ada"));
        // HTML-Sonderzeichen müssen escaped sein.
        assert!(html.contains("&lt;b&gt;HTML&lt;/b&gt; &amp; &quot;Quotes&quot;"));
        assert!(!html.contains("<b>HTML</b>"));

        // Leerer Tag bekommt einen Hinweis statt leerer Seite.
        let empty = export_day_to_html(d, &[]);
        assert!(empty.contains("Keine Notizen"));
    }
}
