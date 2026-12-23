//! Suchtreffer-Aufbereitung (aus ui.rs ausgelagert).

use super::*;

/// Sortiert die Suchtreffer des Übersichtsfensters nach der gewählten Regel.
/// Baut einen Suchtreffer-Snippet: Bei vorhandenem Suchbegriff um dessen
/// erstes Vorkommen herum, sonst den Zeilenanfang; immer mit „…“-Ellipse.
pub(crate) fn build_search_snippet(line: &str, term: &str, max_chars: usize) -> String {
    let chars: Vec<char> = line.chars().collect();
    let truncate_from_start = |start: usize| -> String {
        let mut s = String::new();
        if start > 0 {
            s.push('…');
        }
        for &c in chars.iter().skip(start).take(max_chars) {
            s.push(c);
        }
        if chars.len() > start + max_chars {
            s.push('…');
        }
        s
    };
    if chars.len() <= max_chars {
        return line.to_string();
    }
    if term.is_empty() {
        return truncate_from_start(0);
    }
    match find_case_insensitive_range(line, term) {
        Some((byte_start, _)) => {
            let char_pos = line[..byte_start].chars().count();
            truncate_from_start(char_pos.saturating_sub(10))
        }
        None => truncate_from_start(0),
    }
}

/// Findet `needle` case-insensitive in `hay` und liefert (Start, Ende) als
/// Byte-Offsets auf CHAR-GRENZEN des Originals. Ein einfaches
/// `hay.to_lowercase().find(..)` genuegt nicht, weil das Lowercasing die
/// Bytelaenge veraendern kann (z. B. 'İ' -> "i̇") und der Offset dann mitten
/// in ein UTF-8-Zeichen des Originals zeigen wuerde (Panic beim Slicing).
pub(crate) fn find_case_insensitive_range(hay: &str, needle: &str) -> Option<(usize, usize)> {
    let needle_chars: Vec<char> = needle.to_lowercase().chars().collect();
    if needle_chars.is_empty() {
        return None;
    }
    let hay_lower: Vec<char> = hay.to_lowercase().chars().collect();
    let start_flat = hay_lower
        .windows(needle_chars.len())
        .position(|w| w == needle_chars)?;

    // Flachierten Index auf den Original-Char-Index zurueckmappen. Liegt der
    // Treffer mitten in der Kleinschreibungs-Expansion eines Zeichens (z. B.
    // 'İ' -> "i̇"), wird naeherungsweise das umschliessende Zeichen als
    // Trefferbeginn genommen, statt den Treffer ganz zu verlieren.
    let mut start_char = None;
    let mut flat = 0usize;
    for (i, c) in hay.chars().enumerate() {
        let next = flat + c.to_lowercase().count();
        if start_flat < next {
            start_char = Some(i);
            break;
        }
        flat = next;
    }
    let start_char = start_char?;

    // Laenge des Treffers in Original-Chars bestimmen. Bei einer Expansion
    // darf die gematchte Laenge ueberschiessen — dann wird das umschliessende
    // Zeichen komplett markiert (naeherungsweise).
    let mut end_char = start_char;
    let mut matched = 0usize;
    for c in hay.chars().skip(start_char) {
        if matched >= needle_chars.len() {
            break;
        }
        matched += c.to_lowercase().count();
        end_char += 1;
    }
    if matched < needle_chars.len() {
        return None;
    }

    let start = hay
        .char_indices()
        .nth(start_char)
        .map(|(b, _)| b)
        .unwrap_or(hay.len());
    let end = hay
        .char_indices()
        .nth(end_char)
        .map(|(b, _)| b)
        .unwrap_or(hay.len());
    Some((start, end))
}

/// Rendert den Snippet und hebt Vorkommen des Suchbegriffs akzentuiert hervor.
pub(crate) fn render_snippet_with_highlight(
    ui: &mut egui::Ui,
    preview: &str,
    term: &str,
    p: &ThemePalette,
) {
    let font = FontId::proportional(12.5);
    let mut job = egui::text::LayoutJob::default();
    let mut rest = preview;
    loop {
        let found = if term.is_empty() {
            None
        } else {
            find_case_insensitive_range(rest, term)
        };
        match found {
            Some((byte_start, byte_end)) => {
                let before = &rest[..byte_start];
                let matched = &rest[byte_start..byte_end];
                if !before.is_empty() {
                    job.append(
                        before,
                        0.0,
                        egui::TextFormat::simple(font.clone(), p.text_muted),
                    );
                }
                job.append(
                    matched,
                    0.0,
                    egui::TextFormat::simple(font.clone(), p.accent_text),
                );
                rest = &rest[byte_end..];
            }
            None => {
                if !rest.is_empty() {
                    job.append(rest, 0.0, egui::TextFormat::simple(font, p.text_muted));
                }
                break;
            }
        }
        if job.sections.len() > 20 {
            job.append(rest, 0.0, egui::TextFormat::simple(font, p.text_muted));
            break;
        }
    }
    ui.label(job);
}

pub(crate) fn sort_search_results(notes: &mut [Note], sort: SearchSort) {
    match sort {
        SearchSort::DateDesc => notes.sort_by(|a, b| {
            (b.note_date, b.note_time, b.id).cmp(&(a.note_date, a.note_time, a.id))
        }),
        SearchSort::DateAsc => notes.sort_by(|a, b| {
            (a.note_date, a.note_time, a.id).cmp(&(b.note_date, b.note_time, b.id))
        }),
        SearchSort::ContentAZ => notes.sort_by(|a, b| {
            a.content
                .to_lowercase()
                .cmp(&b.content.to_lowercase())
                .then_with(|| (a.note_date, a.note_time).cmp(&(b.note_date, b.note_time)))
        }),
        SearchSort::Symbol => notes.sort_by(|a, b| {
            symbol_order(&a.symbol)
                .cmp(&symbol_order(&b.symbol))
                .then_with(|| (b.note_date, b.note_time).cmp(&(a.note_date, a.note_time)))
        }),
        SearchSort::AuthorAZ => notes.sort_by(|a, b| {
            a.author
                .to_lowercase()
                .cmp(&b.author.to_lowercase())
                .then_with(|| (b.note_date, b.note_time).cmp(&(a.note_date, a.note_time)))
        }),
    }
}

pub(crate) fn symbol_order(symbol: &str) -> usize {
    SYMBOLS
        .iter()
        .position(|s| s.icon == symbol)
        .unwrap_or(usize::MAX)
}
