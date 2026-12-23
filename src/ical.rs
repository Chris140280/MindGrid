//! iCal-Export und -Import für Termine (.ics, RFC 5545).
//!
//! Unterstützt werden VEVENTs mit DTSTART/DTEND (floating local time,
//! UTC mit `Z` wird in lokale Zeit umgerechnet, ganztägige `VALUE=DATE`-
//! Einträge starten um 00:00), SUMMARY und DESCRIPTION. Mehrätige Termine,
//! Wiederholungen (RRULE) und Zeitzonen-Definitionen (VTIMEZONE) werden
//! nicht interpretiert.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime, Utc};

use crate::models::Appointment;

/// Ein aus einer iCal-Datei gelesener Termin (noch ohne DB-ID).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAppointment {
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: Option<NaiveTime>,
    pub title: String,
    pub details: String,
}

/// Escaped einen TEXT-Wert nach RFC 5545 Abschnitt 3.3.11.
fn escape_text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Macht das Escaping aus `escape_text` rückgängig.
fn unescape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(';') => out.push(';'),
                Some(',') => out.push(','),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Faltet eine Content-Line auf max. 75 Oktette pro Zeile
/// (RFC 5545 Abschnitt 3.1); Fortsetzungszeilen beginnen mit einem Leerzeichen.
fn fold_line(line: &str) -> String {
    const LIMIT: usize = 75;
    if line.len() <= LIMIT {
        return line.to_string();
    }
    let mut out = String::new();
    let mut rest = line;
    // LIMIT >= 4, damit das Kürzen auf eine UTF-8-Grenze nie bei 0 landet.
    let mut limit = LIMIT;
    loop {
        if rest.len() <= limit {
            out.push_str(rest);
            break;
        }
        let mut cut = limit;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        out.push_str(&rest[..cut]);
        out.push_str("\r\n ");
        rest = &rest[cut..];
        limit = LIMIT - 1; // führendes Leerzeichen der Fortsetzungszeile
    }
    out
}

/// Exportiert Termine als iCal-Datei (Floating Local Time).
pub fn export_appointments_ical(appointments: &[Appointment]) -> String {
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let mut lines: Vec<String> = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//MindGrid//MindGrid Termine//DE".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
    ];
    for a in appointments {
        let date = a.appt_date.format("%Y%m%d");
        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!("UID:mindgrid-appt-{}@mindgrid", a.id));
        lines.push(format!("DTSTAMP:{stamp}"));
        lines.push(format!(
            "DTSTART:{}T{}",
            date,
            a.start_time.format("%H%M%S")
        ));
        if let Some(end) = a.end_time {
            lines.push(format!("DTEND:{}T{}", date, end.format("%H%M%S")));
        }
        lines.push(format!("SUMMARY:{}", escape_text(&a.title)));
        if !a.details.is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape_text(&a.details)));
        }
        lines.push("END:VEVENT".to_string());
    }
    lines.push("END:VCALENDAR".to_string());

    let mut out = String::new();
    for line in &lines {
        out.push_str(&fold_line(line));
        out.push_str("\r\n");
    }
    out
}

/// Parst einen DTSTART/DTEND-Wert: `YYYYMMDDTHHMMSS` (lokal), mit `Z`
/// (UTC, wird in lokale Zeit umgerechnet) oder `YYYYMMDD` (ganztägig).
fn parse_dt(value: &str) -> Option<(NaiveDate, NaiveTime)> {
    let v = value.trim();
    if v.len() == 8 && v.bytes().all(|b| b.is_ascii_digit()) {
        let date = NaiveDate::parse_from_str(v, "%Y%m%d").ok()?;
        return Some((date, NaiveTime::from_hms_opt(0, 0, 0)?));
    }
    let (naive, is_utc) = match v.strip_suffix('Z') {
        Some(stripped) => (
            NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S").ok()?,
            true,
        ),
        None => (
            NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?,
            false,
        ),
    };
    if is_utc {
        let utc = DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc);
        let local = utc.with_timezone(&Local).naive_local();
        Some((local.date(), local.time()))
    } else {
        Some((naive.date(), naive.time()))
    }
}

/// Importiert alle VEVENTs einer iCal-Datei. Events ohne gültigen
/// DTSTART werden übersprungen.
pub fn parse_ical(content: &str) -> Result<Vec<ParsedAppointment>, String> {
    // Zeilen entfalten: Fortsetzungszeilen beginnen mit Leerzeichen/Tabulator.
    let mut lines: Vec<String> = Vec::new();
    for raw in content.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(cont) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(cont);
                continue;
            }
        }
        lines.push(line.to_string());
    }

    let mut appointments = Vec::new();
    let mut in_event = false;
    let mut dtstart: Option<String> = None;
    let mut dtend: Option<String> = None;
    let mut summary = String::new();
    let mut description = String::new();

    for line in &lines {
        let upper = line.to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            dtstart = None;
            dtend = None;
            summary = String::new();
            description = String::new();
            continue;
        }
        if upper == "END:VEVENT" {
            if in_event {
                if let Some(start_raw) = dtstart.take() {
                    if let Some((date, start_time)) = parse_dt(&start_raw) {
                        // Endzeit nur übernehmen, wenn sie am selben Tag liegt
                        // (mehrtägige Termine werden nicht abgebildet).
                        let end_time = dtend
                            .as_deref()
                            .and_then(parse_dt)
                            .and_then(|(d, t)| (d == date).then_some(t));
                        let title = unescape_text(summary.trim());
                        appointments.push(ParsedAppointment {
                            date,
                            start_time,
                            end_time,
                            title: if title.is_empty() {
                                "(ohne Titel)".to_string()
                            } else {
                                title
                            },
                            details: unescape_text(&description),
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        // Property zeilen: NAME;PARAMETER:VALUE — Name bis zum ersten ';' oder ':'.
        let Some(colon) = line.find(':') else {
            continue;
        };
        let head = &line[..colon];
        let value = &line[colon + 1..];
        let name = head.split(';').next().unwrap_or("").to_ascii_uppercase();
        match name.as_str() {
            "DTSTART" => dtstart = Some(value.to_string()),
            "DTEND" => dtend = Some(value.to_string()),
            "SUMMARY" => summary = value.to_string(),
            "DESCRIPTION" => description = value.to_string(),
            _ => {}
        }
    }

    Ok(appointments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appt(
        id: i64,
        date: &str,
        start: &str,
        end: Option<&str>,
        title: &str,
        details: &str,
    ) -> Appointment {
        Appointment {
            id,
            appt_date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
            start_time: NaiveTime::parse_from_str(start, "%H:%M").unwrap(),
            end_time: end.map(|e| NaiveTime::parse_from_str(e, "%H:%M").unwrap()),
            title: title.to_string(),
            details: details.to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn escape_unescape_roundtrip() {
        let raw = "Linie 1\nLinie 2; mit Komma, und \\ Backslash";
        assert_eq!(unescape_text(&escape_text(raw)), raw);
    }

    #[test]
    fn fold_line_breaks_at_75_octets_on_char_boundaries() {
        let long = format!("SUMMARY:{}", "ä".repeat(100)); // 2 Byte pro Zeichen
        let folded = fold_line(&long);
        for line in folded.split("\r\n") {
            assert!(line.len() <= 75, "Zeile zu lang: {} Bytes", line.len());
        }
        // Entfalten stellt den Original-String wieder her.
        let unfolded = folded.replace("\r\n ", "");
        assert_eq!(unfolded, long);
    }

    #[test]
    fn export_contains_calendar_and_event_structure() {
        let ics = export_appointments_ical(&[appt(
            7,
            "2024-03-15",
            "09:30",
            Some("10:45"),
            "Team-Meeting",
            "Raum 1",
        )]);
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(ics.contains("VERSION:2.0\r\n"));
        assert!(ics.contains("BEGIN:VEVENT\r\n"));
        assert!(ics.contains("DTSTART:20240315T093000\r\n"));
        assert!(ics.contains("DTEND:20240315T104500\r\n"));
        assert!(ics.contains("SUMMARY:Team-Meeting\r\n"));
        assert!(ics.contains("DESCRIPTION:Raum 1\r\n"));
        assert!(ics.contains("UID:mindgrid-appt-7@mindgrid\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
    }

    #[test]
    fn export_omits_dtend_without_end_time() {
        let ics = export_appointments_ical(&[appt(1, "2024-03-15", "09:30", None, "T", "")]);
        assert!(!ics.contains("DTEND"));
        assert!(!ics.contains("DESCRIPTION"));
    }

    #[test]
    fn parse_simple_event() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nDTSTART:20240315T093000\r\nDTEND:20240315T104500\r\nSUMMARY:Meeting\r\nDESCRIPTION:Raum 1\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let parsed = parse_ical(ics).unwrap();
        assert_eq!(parsed.len(), 1);
        let a = &parsed[0];
        assert_eq!(a.date, NaiveDate::from_ymd_opt(2024, 3, 15).unwrap());
        assert_eq!(a.start_time, NaiveTime::from_hms_opt(9, 30, 0).unwrap());
        assert_eq!(
            a.end_time,
            Some(NaiveTime::from_hms_opt(10, 45, 0).unwrap())
        );
        assert_eq!(a.title, "Meeting");
        assert_eq!(a.details, "Raum 1");
    }

    #[test]
    fn parse_all_day_event_starts_at_midnight() {
        let ics =
            "BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20240315\r\nSUMMARY:Ganztägig\r\nEND:VEVENT\r\n";
        let parsed = parse_ical(ics).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].start_time,
            NaiveTime::from_hms_opt(0, 0, 0).unwrap()
        );
        assert_eq!(parsed[0].end_time, None);
    }

    #[test]
    fn parse_unfolds_continuation_lines() {
        // Lange DESCRIPTION über zwei Zeilen gefaltet.
        let ics = "BEGIN:VEVENT\r\nDTSTART:20240315T093000\r\nSUMMARY:Lang\r\nDESCRIPTION:Das ist ein sehr langer Beschreibungstext der umgebrochen \r\n wurde und beim Import wieder zusammengesetzt werden muss\r\nEND:VEVENT\r\n";
        let parsed = parse_ical(ics).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].details.contains("umgebrochen wurde"));
    }

    #[test]
    fn parse_skips_events_without_valid_dtstart() {
        let ics = "BEGIN:VEVENT\r\nSUMMARY:Ohne Datum\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:kaputt\r\nSUMMARY:Kaputt\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20240315T093000\r\nSUMMARY:OK\r\nEND:VEVENT\r\n";
        let parsed = parse_ical(ics).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "OK");
    }

    #[test]
    fn parse_unescapes_text_values() {
        let ics = "BEGIN:VEVENT\r\nDTSTART:20240315T093000\r\nSUMMARY:Mit\\, Komma und\\; Semikolon\r\nEND:VEVENT\r\n";
        let parsed = parse_ical(ics).unwrap();
        assert_eq!(parsed[0].title, "Mit, Komma und; Semikolon");
    }

    #[test]
    fn export_parse_roundtrip_preserves_appointments() {
        let original = vec![
            appt(
                1,
                "2024-03-15",
                "09:30",
                Some("10:45"),
                "Meeting",
                "Zeile 1\nZeile 2",
            ),
            appt(2, "2024-12-31", "23:00", None, "Jahreswechsel", ""),
        ];
        let ics = export_appointments_ical(&original);
        let parsed = parse_ical(&ics).unwrap();
        assert_eq!(parsed.len(), 2);
        for (p, o) in parsed.iter().zip(original.iter()) {
            assert_eq!(p.date, o.appt_date);
            assert_eq!(p.start_time, o.start_time);
            assert_eq!(p.end_time, o.end_time);
            assert_eq!(p.title, o.title);
            assert_eq!(p.details, o.details);
        }
    }

    #[test]
    fn parse_empty_calendar_yields_no_appointments() {
        let parsed = parse_ical("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
        assert!(parsed.is_empty());
    }
}
