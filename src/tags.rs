//! #Hashtag-Erkennung für Notizinhalte.
//! Eigenständiges Modul ohne UI-/DB-Abhängigkeiten, daher direkt testbar.

/// Extrahiert #Hashtags aus einem Text in Reihenfolge des Auftretens
/// (Duplikate werden entfernt, Groß-/Kleinschreibung bleibt erhalten).
///
/// Regeln:
/// - `#` muss unmittelbar von einem Buchstaben oder `_` gefolgt sein
///   (Markdown-Überschriften „# Text“ und Zahlen wie „#1“ zählen nicht).
/// - Der Tag besteht aus Buchstaben, Ziffern, `_` und `-`.
/// - Ein `#` mitten im Wort (z. B. „C#“) zählt nicht.
pub fn extract_hashtags(content: &str) -> Vec<String> {
    let chars: Vec<char> = content.chars().collect();
    let mut tags: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '#'
            && i + 1 < chars.len()
            && (chars[i + 1].is_alphabetic() || chars[i + 1] == '_')
            && (i == 0 || !chars[i - 1].is_alphanumeric())
        {
            let start = i + 1;
            let mut end = start;
            while end < chars.len()
                && (chars[end].is_alphanumeric() || chars[end] == '_' || chars[end] == '-')
            {
                end += 1;
            }
            let tag: String = chars[start..end].iter().collect();
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                tags.push(tag);
            }
            i = end;
        } else {
            i += 1;
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_simple_tags() {
        assert_eq!(
            extract_hashtags("Heute #projekt und #idee notiert"),
            vec!["projekt".to_string(), "idee".to_string()]
        );
    }

    #[test]
    fn ignores_headings_numbers_and_mid_word_hash() {
        assert!(extract_hashtags("# Überschrift").is_empty());
        assert!(extract_hashtags("Kapitel #1").is_empty());
        assert!(extract_hashtags("Sprache C# gelernt").is_empty());
        // Bekannte Grenze: Hex-Farben wie #fff werden als Tag erkannt.
        assert_eq!(extract_hashtags("Farbe #fff"), vec!["fff".to_string()]);
    }

    #[test]
    fn supports_umlauts_underscore_hyphen() {
        assert_eq!(
            extract_hashtags("#überblick #projekt-2026 #mein_tag"),
            vec![
                "überblick".to_string(),
                "projekt-2026".to_string(),
                "mein_tag".to_string()
            ]
        );
    }

    #[test]
    fn deduplicates_case_insensitively() {
        assert_eq!(
            extract_hashtags("#Projekt #projekt #PROJEKT"),
            vec!["Projekt".to_string()]
        );
    }

    #[test]
    fn tag_at_line_start_after_newline() {
        assert_eq!(
            extract_hashtags("Zeile eins\n#tag am Anfang"),
            vec!["tag".to_string()]
        );
    }
}
