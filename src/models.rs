use chrono::{NaiveDate, NaiveTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: i64,
    pub note_date: NaiveDate,
    pub note_time: NaiveTime,
    pub symbol: String,
    pub content: String,
    /// ID der Syntax-Hervorhebung (z. B. "rust"), leer = normale Textnotiz.
    pub code_language: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Eine gespeicherte Revision einer Notiz (Verlauf/Historie).
/// Revisionen überleben das Löschen der Notiz (kein FK), damit gelöschte
/// Notizen wiederhergestellt werden können.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRevision {
    pub id: i64,
    pub note_id: i64,
    /// "update" (alter Stand vor einer Änderung) oder "delete".
    pub change_type: String,
    pub note_date: NaiveDate,
    pub note_time: NaiveTime,
    pub symbol: String,
    pub content: String,
    pub author: String,
    pub code_language: String,
    /// Zeitpunkt der Revision (lokale Zeit, "YYYY-MM-DD HH:MM:SS").
    pub revised_at: String,
}

/// Eine Nachricht im KI-Chat-Verlauf (persistiert in ki_messages).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KiMessage {
    pub id: i64,
    /// "user" oder "assistant".
    pub role: String,
    pub content: String,
    pub created_at: String,
}

/// Ein Termin im Kalender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appointment {
    pub id: i64,
    pub appt_date: NaiveDate,
    pub start_time: NaiveTime,
    /// Optionale Endzeit; `None` = nur Startzeit angegeben.
    pub end_time: Option<NaiveTime>,
    pub title: String,
    pub details: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Ein Artikel der Wissensdatenbank (Wiki).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub id: i64,
    /// Eindeutiger Artikelname (wie ein Wikipedia-Artikeltitel).
    pub title: String,
    /// Markdown-Inhalt inklusive `[[Wikilinks]]` auf andere Artikel.
    pub content: String,
    /// Optionale Kategorie zum Gruppieren (leer = ohne Kategorie).
    pub category: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Kurzinfo eines Artikels (ohne Inhalt) für Listen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSummary {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolDef {
    pub icon: &'static str,
    pub label: &'static str,
}

/// Art eines Anhangs einer Notiz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Image,
    Document,
}

impl AttachmentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AttachmentKind::Image => "image",
            AttachmentKind::Document => "document",
        }
    }

    pub fn from_str(raw: &str) -> Self {
        if raw == "image" {
            AttachmentKind::Image
        } else {
            AttachmentKind::Document
        }
    }

    /// Leitet die Anhangsart aus der Dateiendung her.
    pub fn from_file_name(file_name: &str) -> Self {
        let ext = file_name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => AttachmentKind::Image,
            _ => AttachmentKind::Document,
        }
    }
}

/// Metadaten eines Anhangs (Bilddaten/Dokumentdaten werden nur bei Bedarf geladen).
#[derive(Debug, Clone)]
pub struct Attachment {
    pub id: i64,
    pub file_name: String,
    pub kind: AttachmentKind,
    pub size_bytes: i64,
    pub created_at: String,
}

pub const SYMBOLS: &[SymbolDef] = &[
    SymbolDef {
        icon: "📝",
        label: "Notiz",
    },
    SymbolDef {
        icon: "💡",
        label: "Idee",
    },
    SymbolDef {
        icon: "✅",
        label: "Aufgabe",
    },
    SymbolDef {
        icon: "⚠️",
        label: "Wichtig",
    },
    SymbolDef {
        icon: "🔥",
        label: "Dringend",
    },
    SymbolDef {
        icon: "📌",
        label: "Angepinnt",
    },
    SymbolDef {
        icon: "📅",
        label: "Termin",
    },
    SymbolDef {
        icon: "💬",
        label: "Meeting",
    },
    SymbolDef {
        icon: "🐛",
        label: "Bug",
    },
    SymbolDef {
        icon: "🔍",
        label: "Recherche",
    },
    SymbolDef {
        icon: "⭐",
        label: "Highlight",
    },
    SymbolDef {
        icon: "🎯",
        label: "Ziel",
    },
    SymbolDef {
        icon: "🚀",
        label: "Start",
    },
    SymbolDef {
        icon: "📚",
        label: "Lernen",
    },
    SymbolDef {
        icon: "📁",
        label: "Projekt",
    },
    SymbolDef {
        icon: "⏰",
        label: "Erinnerung",
    },
    SymbolDef {
        icon: "👥",
        label: "Team",
    },
    SymbolDef {
        icon: "💻",
        label: "Code",
    },
    SymbolDef {
        icon: "📎",
        label: "Anhang",
    },
    SymbolDef {
        icon: "😊",
        label: "Stimmung",
    },
];

/// Gibt den deutschen Monatsnamen zurück.
/// Hinweis: Chrono bietet mit dem Feature `unstable-locales` eine Alternative,
/// die aber als experimentell gilt. Diese Implementierung ist stabil und wartbar.
pub fn german_month_name(month: u32) -> &'static str {
    match month {
        1 => "Januar",
        2 => "Februar",
        3 => "März",
        4 => "April",
        5 => "Mai",
        6 => "Juni",
        7 => "Juli",
        8 => "August",
        9 => "September",
        10 => "Oktober",
        11 => "November",
        12 => "Dezember",
        _ => "Unbekannt",
    }
}

pub fn german_weekday_name(weekday: chrono::Weekday) -> &'static str {
    match weekday {
        chrono::Weekday::Mon => "Montag",
        chrono::Weekday::Tue => "Dienstag",
        chrono::Weekday::Wed => "Mittwoch",
        chrono::Weekday::Thu => "Donnerstag",
        chrono::Weekday::Fri => "Freitag",
        chrono::Weekday::Sat => "Samstag",
        chrono::Weekday::Sun => "Sonntag",
    }
}

/// Ein gemeinsames Projekt mit Mindmap, an dem mehrere Nutzer arbeiten können.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Ein Knoten einer Projekt-Mindmap. Positionen werden geteilt gespeichert,
/// damit alle Clients dasselbe Layout sehen.
#[derive(Debug, Clone, PartialEq)]
pub struct MindmapNode {
    pub id: i64,
    pub project_id: i64,
    /// `None` = Wurzelknoten.
    pub parent_id: Option<i64>,
    pub text: String,
    /// Hex-Farbe wie `#4f46e5`; leer = Theme-Akzentfarbe.
    pub color: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Aktive Präsenz eines Nutzers in einem Projekt (Heartbeat-basiert).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MindmapPresence {
    pub client_id: String,
    pub user_name: String,
    /// Knoten, den dieser Nutzer gerade ausgewählt/bearbeitet hat.
    pub node_id: Option<i64>,
    pub last_seen: String,
}

#[derive(Debug, Clone)]
pub struct DaySummary {
    pub date: NaiveDate,
    pub count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_unique_and_nonempty() {
        assert_eq!(SYMBOLS.len(), 20);
        let mut icons: Vec<_> = SYMBOLS.iter().map(|s| s.icon).collect();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), SYMBOLS.len(), "Symbole müssen eindeutig sein");
        for s in SYMBOLS {
            assert!(!s.icon.is_empty());
            assert!(!s.label.is_empty());
        }
    }

    #[test]
    fn german_names_cover_ranges() {
        assert_eq!(german_month_name(1), "Januar");
        assert_eq!(german_month_name(12), "Dezember");
        assert_eq!(german_month_name(13), "Unbekannt");
        assert_eq!(german_weekday_name(chrono::Weekday::Mon), "Montag");
        assert_eq!(german_weekday_name(chrono::Weekday::Sun), "Sonntag");
    }

    #[test]
    fn attachment_kind_helpers() {
        assert_eq!(AttachmentKind::from_str("image"), AttachmentKind::Image);
        assert_eq!(
            AttachmentKind::from_str("sonstwas"),
            AttachmentKind::Document
        );
        assert_eq!(
            AttachmentKind::from_file_name("foto.PNG"),
            AttachmentKind::Image
        );
        assert_eq!(
            AttachmentKind::from_file_name("doc.pdf"),
            AttachmentKind::Document
        );
    }
}
