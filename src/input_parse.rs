//! Reine Eingabe-Validierung für Datums-, Zeit- und Erinnerungsfelder.
//! Aus ui.rs ausgelagert, damit die Parser unabhängig von der UI testbar
//! und von weiteren Modulen wiederverwendbar sind.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

/// Parst eine Pflicht-Zeit-Eingabe (HH:MM oder HH:MM:SS).
pub fn parse_time_input(raw: &str) -> Result<NaiveTime, String> {
    let trimmed = raw.trim();
    // Leere Eingabe im Pflichtfeld ist ein Validierungsfehler; die
    // Exit-Pfade fallen beim Speichern beim Beenden selbst auf die
    // aktuelle Zeit zurück.
    if trimmed.is_empty() {
        return Err("Bitte eine Uhrzeit angeben (Format HH:MM, z. B. 09:30).".to_string());
    }
    NaiveTime::parse_from_str(trimmed, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M"))
        .map_err(|_| "Ungültige Uhrzeit (Format HH:MM, z. B. 09:30).".to_string())
}

/// Parst eine optionale Zeit-Eingabe; leer = None (für Endzeiten).
pub fn parse_optional_time(raw: &str) -> Result<Option<NaiveTime>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_time_input(trimmed).map(Some)
}

/// Parst eine Datums-Eingabe (JJJJ-MM-TT oder TT.MM.JJJJ).
pub fn parse_date_input(raw: &str) -> Result<NaiveDate, String> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(trimmed, "%d.%m.%Y"))
        .map_err(|_| "Ungültiges Datum (Format JJJJ-MM-TT, z. B. 2026-03-15).".to_string())
}

/// Validiert eine Erinnerungs-Eingabe („JJJJ-MM-TT HH:MM“, lokal).
/// Leer bedeutet „keine Erinnerung“ (Ok(None)).
pub fn parse_reminder_input(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M")
        .map(|dt| Some(dt.format("%Y-%m-%d %H:%M").to_string()))
        .map_err(|_| {
            "Erinnerung: Format „JJJJ-MM-TT HH:MM“ erwartet (z. B. 2026-12-24 18:00).".to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_input_accepts_common_formats() {
        assert!(parse_time_input("09:30").is_ok());
        assert!(parse_time_input("09:30:15").is_ok());
        assert!(parse_time_input("").is_err());
        assert!(parse_time_input("25:00").is_err());
    }

    #[test]
    fn optional_time_empty_is_none() {
        assert_eq!(parse_optional_time("").ok(), Some(None));
        assert!(parse_optional_time("18:45").ok().unwrap().is_some());
    }

    #[test]
    fn date_input_accepts_iso_and_german() {
        assert!(parse_date_input("2026-03-15").is_ok());
        assert!(parse_date_input("15.03.2026").is_ok());
        assert!(parse_date_input("15/03/2026").is_err());
    }

    #[test]
    fn reminder_input_normalizes_and_validates() {
        assert_eq!(parse_reminder_input("").ok(), Some(None));
        assert_eq!(
            parse_reminder_input("2026-12-24 18:00").ok(),
            Some(Some("2026-12-24 18:00".to_string()))
        );
        assert!(parse_reminder_input("24.12.2026 18:00").is_err());
    }
}
