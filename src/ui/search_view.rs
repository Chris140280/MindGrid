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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};

    fn note(id: i64, date: &str, time: &str, symbol: &str, content: &str, author: &str) -> Note {
        Note {
            id,
            note_date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
            note_time: NaiveTime::parse_from_str(time, "%H:%M").unwrap(),
            symbol: symbol.to_string(),
            content: content.to_string(),
            code_language: String::new(),
            author: author.to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn snippet_short_line_returned_unchanged() {
        assert_eq!(
            build_search_snippet("kurze Zeile", "such", 100),
            "kurze Zeile"
        );
    }

    #[test]
    fn snippet_long_line_without_term_truncates_from_start() {
        let line = "a".repeat(50);
        let s = build_search_snippet(&line, "", 10);
        assert_eq!(s, format!("{}…", "a".repeat(10)));
    }

    #[test]
    fn snippet_centers_around_first_term_occurrence() {
        let line = format!("{}TREFFER{}", "a".repeat(30), "b".repeat(30));
        let s = build_search_snippet(&line, "treffer", 10);
        // 10 Zeichen Kontext vor dem Treffer, mit Ellipsen an beiden Enden.
        assert_eq!(s, format!("…{}…", "a".repeat(10)));
    }

    #[test]
    fn snippet_term_not_found_truncates_from_start() {
        let line = "x".repeat(50);
        let s = build_search_snippet(&line, "nix", 10);
        assert_eq!(s, format!("{}…", "x".repeat(10)));
    }

    #[test]
    fn case_insensitive_range_basic_match() {
        let (s, e) = find_case_insensitive_range("Hallo Welt", "welt").unwrap();
        assert_eq!(&"Hallo Welt"[s..e], "Welt");
    }

    #[test]
    fn case_insensitive_range_umlauts() {
        let hay = "Äpfel und Birnen";
        let (s, e) = find_case_insensitive_range(hay, "ÄPFEL").unwrap();
        assert_eq!(&hay[s..e], "Äpfel");
    }

    #[test]
    fn case_insensitive_range_no_match_and_empty_needle() {
        assert!(find_case_insensitive_range("Hallo", "xyz").is_none());
        assert!(find_case_insensitive_range("Hallo", "").is_none());
    }

    #[test]
    fn case_insensitive_range_offsets_stay_on_char_boundaries() {
        // 'İ' expandiert beim Lowercasing zu zwei Zeichen; die Offsets
        // muessen trotzdem auf UTF-8-Grenzen des Originals liegen.
        let hay = "İstanbul";
        let (s, e) = find_case_insensitive_range(hay, "i").unwrap();
        assert_eq!(&hay[s..e], "İ");
    }

    #[test]
    fn sort_date_desc_and_asc() {
        let mut notes = vec![
            note(1, "2024-01-01", "09:00", "", "a", "x"),
            note(2, "2024-03-01", "09:00", "", "b", "x"),
            note(3, "2024-02-01", "09:00", "", "c", "x"),
        ];
        sort_search_results(&mut notes, SearchSort::DateDesc);
        assert_eq!(
            notes.iter().map(|n| n.id).collect::<Vec<_>>(),
            vec![2, 3, 1]
        );
        sort_search_results(&mut notes, SearchSort::DateAsc);
        assert_eq!(
            notes.iter().map(|n| n.id).collect::<Vec<_>>(),
            vec![1, 3, 2]
        );
    }

    #[test]
    fn sort_content_az_ignores_case() {
        let mut notes = vec![
            note(1, "2024-01-01", "09:00", "", "banana", "x"),
            note(2, "2024-01-01", "09:00", "", "Apple", "x"),
            note(3, "2024-01-01", "09:00", "", "cherry", "x"),
        ];
        sort_search_results(&mut notes, SearchSort::ContentAZ);
        assert_eq!(
            notes.iter().map(|n| n.id).collect::<Vec<_>>(),
            vec![2, 1, 3]
        );
    }

    #[test]
    fn sort_symbol_uses_symbol_order_and_unknown_last() {
        let first = SYMBOLS[0].icon;
        let second = SYMBOLS[1].icon;
        let mut notes = vec![
            note(1, "2024-01-01", "09:00", second, "a", "x"),
            note(2, "2024-01-01", "09:00", "unbekannt", "b", "x"),
            note(3, "2024-01-01", "09:00", first, "c", "x"),
        ];
        sort_search_results(&mut notes, SearchSort::Symbol);
        assert_eq!(
            notes.iter().map(|n| n.id).collect::<Vec<_>>(),
            vec![3, 1, 2]
        );
    }

    #[test]
    fn sort_author_az_ignores_case() {
        let mut notes = vec![
            note(1, "2024-01-01", "09:00", "", "a", "zeta"),
            note(2, "2024-01-01", "09:00", "", "b", "Alpha"),
        ];
        sort_search_results(&mut notes, SearchSort::AuthorAZ);
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![2, 1]);
    }

    #[test]
    fn symbol_order_known_and_unknown() {
        assert_eq!(symbol_order(SYMBOLS[0].icon), 0);
        assert_eq!(symbol_order("gibt-es-nicht"), usize::MAX);
    }
}
