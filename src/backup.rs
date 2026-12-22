use chrono::{DateTime, Datelike, Local, NaiveDateTime, NaiveTime, TimeZone, Weekday};
use rusqlite::{params, Connection, OpenFlags};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::config::{AppConfig, BackupConfig, BackupSchedule};

/// Dateinamen-Präfix der Backup-Archive (mit Zeitstempel-Suffix sortierbar).
pub const BACKUP_PREFIX: &str = "mindgrid-backup-";
/// Name des Einstellungs-Eintrags im Backup-Archiv.
pub const CONFIG_ENTRY: &str = "config.json";

/// Auswahl, was in ein Backup aufgenommen wird (selektives Sichern).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupSelection {
    pub include_db: bool,
    pub include_settings: bool,
}

/// Ergebnis einer Wiederherstellung.
#[derive(Debug, Clone)]
pub struct RestoreReport {
    /// Pfad der wiederhergestellten Datenbankdatei (falls im Archiv enthalten).
    pub db_path: Option<PathBuf>,
    /// true, wenn die Einstellungen (config.json) wiederhergestellt wurden.
    pub config_restored: bool,
}

/// Erstellt ein Backup-Archiv (ZIP) mit Datenbank-Snapshot und/oder Einstellungen.
///
/// Die Datenbank wird über `VACUUM INTO` in eine konsistente Kopie gesichert
/// (sicher auch bei gleichzeitigen Schreibzugriffen anderer Clients), danach
/// wird der Snapshot zusammen mit der Konfiguration in ein ZIP gepackt.
/// Archive über der Aufbewahrungsanzahl (`keep_count`, 0 = unbegrenzt) werden gelöscht.
pub fn create_backup(
    db_path: Option<&Path>,
    config_path: &Path,
    selection: BackupSelection,
    backup_dir: &Path,
    keep_count: u32,
) -> Result<PathBuf, String> {
    if !selection.include_db && !selection.include_settings {
        return Err("Bitte mindestens Datenbank oder Einstellungen zum Sichern auswählen.".into());
    }
    eprintln!("DIAG C1 create_backup entry backup_dir={:?}", backup_dir);
    fs::create_dir_all(backup_dir)
        .map_err(|e| format!("Backup-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    eprintln!("DIAG C2 backup_dir created");

    // Millisekunden-Auflösung plus create_new (siehe Helper): Zwei Backups in
    // derselben Sekunde überschreiben sich nicht mehr gegenseitig.
    let stamp = Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let (zip_path, file) = create_backup_archive_file(backup_dir, &stamp)?;
    eprintln!("DIAG C3 zip file created: {:?}", zip_path);
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut snapshot: Option<PathBuf> = None;
    let result: Result<(), String> = (|| {
        if selection.include_db {
            let db_path = db_path.ok_or_else(|| {
                "Keine Datenbank verbunden — die Datenbank kann nicht gesichert werden.".to_string()
            })?;
            if !db_path.exists() {
                return Err(format!(
                    "Datenbank-Datei existiert nicht: {}",
                    db_path.display()
                ));
            }
            eprintln!("DIAG C4 snapshot_database start");
            let snap = snapshot_database(db_path, backup_dir, &stamp)?;
            eprintln!("DIAG C5 snapshot done: {:?}", snap);
            snapshot = Some(snap.clone());
            let entry = db_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "mindgrid.db".to_string());
            zip.start_file(&entry, options)
                .map_err(|e| format!("ZIP-Eintrag konnte nicht erstellt werden: {e}"))?;
            let mut src = fs::File::open(&snap)
                .map_err(|e| format!("Datenbank-Snapshot konnte nicht gelesen werden: {e}"))?;
            eprintln!("DIAG C6 zip start_file done, copying");
            std::io::copy(&mut src, &mut zip)
                .map_err(|e| format!("Datenbank-Snapshot konnte nicht gepackt werden: {e}"))?;
            eprintln!("DIAG C7 copy done");
        }
        if selection.include_settings {
            let bytes = fs::read(config_path)
                .map_err(|e| format!("Konfigurationsdatei konnte nicht gelesen werden: {e}"))?;
            zip.start_file(CONFIG_ENTRY, options)
                .map_err(|e| format!("ZIP-Eintrag konnte nicht erstellt werden: {e}"))?;
            zip.write_all(&bytes)
                .map_err(|e| format!("Einstellungen konnten nicht gepackt werden: {e}"))?;
        }
        Ok(())
    })();

    eprintln!("DIAG C8 zip.finish start");
    let finish = zip
        .finish()
        .map(|_| ())
        .map_err(|e| format!("Backup-Archiv konnte nicht abgeschlossen werden: {e}"));
    if let Some(snap) = snapshot {
        let _ = fs::remove_file(snap);
    }
    let outcome = result.and(finish);
    if let Err(e) = outcome {
        // Halb geschriebenes Archiv entfernen — sonst zaehlt es in
        // prune_backups als gueltiges Backup und kann sogar ein intaktes
        // aelteres Archiv verdraengen.
        let _ = fs::remove_file(&zip_path);
        return Err(e);
    }

    eprintln!("DIAG C9 prune_backups start");
    if let Err(e) = prune_backups(backup_dir, keep_count) {
        // Aufräumen ist unkritisch — das Backup selbst ist bereits fertig.
        return Err(format!(
            "Backup erstellt, aber alte Sicherungen konnten nicht aufgeräumt werden: {e}"
        ));
    }
    Ok(zip_path)
}

/// Erstellt die Backup-ZIP-Datei exklusiv (`create_new`): Bei Namenskollision
/// (z. B. zwei Backups in derselben Millisekunde) wird mit Suffix `-2`, `-3` …
/// weiterversucht, statt eine bestehende Sicherung zu überschreiben.
fn create_backup_archive_file(
    backup_dir: &Path,
    stamp: &str,
) -> Result<(PathBuf, fs::File), String> {
    for attempt in 1..1000u32 {
        let suffix = if attempt == 1 {
            String::new()
        } else {
            format!("-{attempt}")
        };
        let zip_path = backup_dir.join(format!("{BACKUP_PREFIX}{stamp}{suffix}.zip"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&zip_path)
        {
            Ok(file) => return Ok((zip_path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!("Backup-Datei konnte nicht erstellt werden: {e}"));
            }
        }
    }
    Err("Backup-Datei konnte nicht erstellt werden: Zu viele Namenskollisionen.".into())
}

/// Erzeugt eine konsistente SQLite-Kopie über `VACUUM INTO` (lies-only-Verbindung).
fn snapshot_database(db_path: &Path, backup_dir: &Path, stamp: &str) -> Result<PathBuf, String> {
    let snapshot = backup_dir.join(format!(".snapshot-{stamp}.db"));
    eprintln!("DIAG S1 snapshot entry db={:?} snap={:?}", db_path, snapshot);
    let _ = fs::remove_file(&snapshot);
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Datenbank konnte nicht (lesend) geöffnet werden: {e}"))?;
    eprintln!("DIAG S2 db opened read-only");
    conn.execute_batch("PRAGMA busy_timeout = 5000;")
        .map_err(|e| format!("SQLite PRAGMA-Konfiguration fehlgeschlagen: {e}"))?;
    eprintln!("DIAG S3 VACUUM INTO start");
    conn.execute(
        "VACUUM INTO ?1",
        params![snapshot.to_string_lossy().as_ref()],
    )
    .map_err(|e| format!("Datenbank-Snapshot fehlgeschlagen: {e}"))?;
    eprintln!("DIAG S4 VACUUM INTO done");
    Ok(snapshot)
}

/// Löscht die ältesten Backup-Archive, bis nur noch `keep_count` übrig sind.
/// `keep_count == 0` bedeutet unbegrenzte Aufbewahrung.
pub fn prune_backups(backup_dir: &Path, keep_count: u32) -> Result<(), String> {
    if keep_count == 0 {
        return Ok(());
    }
    let entries = fs::read_dir(backup_dir)
        .map_err(|e| format!("Backup-Verzeichnis konnte nicht gelesen werden: {e}"))?;
    let mut backups: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) {
            if name.starts_with(BACKUP_PREFIX) && name.to_lowercase().ends_with(".zip") {
                backups.push(path);
            }
        }
    }
    // Zeitstempel im Dateinamen → lexikalische Sortierung entspricht chronologisch.
    backups.sort();
    while backups.len() > keep_count as usize {
        let oldest = backups.remove(0);
        fs::remove_file(&oldest).map_err(|e| {
            format!(
                "Altes Backup konnte nicht gelöscht werden ({}): {e}",
                oldest.display()
            )
        })?;
    }
    Ok(())
}

/// Stellt Datenbank und/oder Einstellungen aus einem Backup-Archiv wieder her.
///
/// Die Datenbank wird bevorzugt an den in der gesicherten Konfiguration
/// hinterlegten Pfad geschrieben, sonst an `fallback_db_target` — das Ziel
/// muss dabei im Verzeichnis der aktuell konfigurierten Datenbank liegen
/// (Schutz vor präparierten Archiven). Bestehende Dateien werden vor dem
/// Tausch mit eindeutigem Zeitstempel-Namen (`*.pre-restore.<stempel>.bak`)
/// gesichert und erst nach erfolgreichem Restore aufgeräumt.
pub fn restore_backup(
    zip_path: &Path,
    fallback_db_target: &Path,
    config_path: &Path,
) -> Result<RestoreReport, String> {
    eprintln!("DIAG R1 restore_backup entry zip={:?}", zip_path);
    let file = fs::File::open(zip_path)
        .map_err(|e| format!("Backup-Archiv konnte nicht geöffnet werden: {e}"))?;
    eprintln!("DIAG R2 zip opened");
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Backup-Archiv konnte nicht gelesen werden: {e}"))?;

    let mut names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("ZIP-Eintrag konnte nicht gelesen werden: {e}"))?;
        if !entry.is_dir() {
            if let Ok(name) = entry.name() {
                names.push(name.into_owned());
            }
        }
    }
    eprintln!("DIAG R3 names collected: {:?}", names);
    let db_entry = names.iter().find(|n| {
        let lower = n.to_lowercase();
        lower.ends_with(".db") || lower.ends_with(".sqlite") || lower.ends_with(".sqlite3")
    });
    let config_entry = names.iter().find(|n| n.eq_ignore_ascii_case(CONFIG_ENTRY));

    let mut config_bytes: Option<Vec<u8>> = None;
    if let Some(name) = config_entry {
        let mut entry = archive
            .by_name(name.as_str())
            .map_err(|e| format!("Einstellungs-Eintrag konnte nicht gelesen werden: {e}"))?;
        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .map_err(|e| format!("Einstellungs-Eintrag konnte nicht gelesen werden: {e}"))?;
        config_bytes = Some(buf);
    }

    // Ziel der Datenbank: db_path aus der gesicherten Konfiguration, sonst der
    // aktuell konfigurierte Pfad.
    let db_target: PathBuf = config_bytes
        .as_deref()
        .and_then(|b| serde_json::from_slice::<AppConfig>(b).ok())
        .filter(|c| !c.db_path.as_os_str().is_empty())
        .map(|c| c.db_path)
        .unwrap_or_else(|| fallback_db_target.to_path_buf());

    let mut report = RestoreReport {
        db_path: None,
        config_restored: false,
    };
    if let Some(name) = db_entry {
        eprintln!("DIAG R4 ensure_plausible start target={:?}", db_target);
        ensure_plausible_db_target(&db_target, fallback_db_target)?;
        eprintln!("DIAG R5 restore_db_entry start name={:?}", name);
        restore_db_entry(&mut archive, name, &db_target)?;
        eprintln!("DIAG R6 restore_db_entry done");
        report.db_path = Some(db_target);
    }
    if let Some(bytes) = config_bytes {
        write_config_atomic(config_path, &bytes)?;
        report.config_restored = true;
    }
    if report.db_path.is_none() && !report.config_restored {
        return Err("Das Archiv enthält weder eine Datenbank noch Einstellungen.".into());
    }
    Ok(report)
}

/// Sicherheitsprüfung für das Restore-Ziel: Ein präpariertes Archiv darf über
/// `db_path` in der mitgeführten config.json keine beliebige Datei
/// überschreiben. Das kanonisierte Zielverzeichnis muss dem Verzeichnis der
/// aktuell konfigurierten Datenbank (`fallback_db_target`) entsprechen.
/// UNC/SMB-Pfade werden über `fs::canonicalize` ebenfalls aufgelöst, solange
/// das Verzeichnis existiert.
fn ensure_plausible_db_target(db_target: &Path, fallback_db_target: &Path) -> Result<(), String> {
    let dir_of = |p: &Path| p.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
    let target_dir = dir_of(db_target);
    let fallback_dir = dir_of(fallback_db_target);
    // canonicalize schlägt fehl, wenn das Verzeichnis (noch) nicht existiert —
    // dann wird der rohe Pfad verglichen (konservativ: im Zweifel ablehnen).
    let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if canon(&target_dir) != canon(&fallback_dir) {
        return Err(format!(
            "Wiederherstellung abgebrochen: Das Archiv will die Datenbank nach „{}“ schreiben. Erlaubt ist nur das Verzeichnis der aktuell konfigurierten Datenbank („{}“).",
            target_dir.display(),
            fallback_dir.display()
        ));
    }
    Ok(())
}

/// Schreibt die wiederhergestellte config.json atomar (Temp-Datei + sync_all +
/// Rename), analog zu AppConfig::save in config.rs — ein Absturz während des
/// Schreibens soll keine korrupte/leere config.json hinterlassen.
fn write_config_atomic(config_path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = config_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Konfig-Verzeichnis konnte nicht erstellt werden: {e}"))?;
        }
    }
    let tmp_path = config_path.with_extension("json.tmp");
    let mut tmp_file = fs::File::create(&tmp_path)
        .map_err(|e| format!("Einstellungen konnten nicht wiederhergestellt werden: {e}"))?;
    tmp_file
        .write_all(bytes)
        .map_err(|e| format!("Einstellungen konnten nicht wiederhergestellt werden: {e}"))?;
    tmp_file
        .sync_all()
        .map_err(|e| format!("Einstellungen konnten nicht wiederhergestellt werden: {e}"))?;
    drop(tmp_file);
    if let Err(e) = fs::rename(&tmp_path, config_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Einstellungen konnten nicht wiederhergestellt werden: {e}"
        ));
    }
    Ok(())
}

/// Prüft die extrahierte Datenbankdatei vor dem produktiven Tausch per
/// `PRAGMA quick_check` (read-only). Bei Fehler wird der Restore abgebrochen
/// und das Original bleibt unangetastet.
fn check_database_integrity(path: &Path) -> Result<(), String> {
    eprintln!("DIAG K1 integrity entry path={:?}", path);
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Wiederhergestellte Datenbank konnte nicht geöffnet werden: {e}"))?;
    eprintln!("DIAG K2 integrity db opened");
    let result: String = conn
        .query_row("PRAGMA quick_check;", [], |row| row.get(0))
        .map_err(|e| {
            format!("Integritätsprüfung der wiederhergestellten Datenbank fehlgeschlagen: {e}")
        })?;
    eprintln!("DIAG K3 quick_check result={:?}", result);
    if result != "ok" {
        return Err(format!(
            "Die Datenbank im Archiv ist beschädigt (quick_check: „{result}“) — Wiederherstellung abgebrochen, die bestehende Datenbank bleibt unverändert."
        ));
    }
    Ok(())
}

/// Eindeutiger Name für die .bak-Sicherung vor einem Restore (Zeitstempel mit
/// Millisekunden, bei Kollision mit Zähler) — eine ältere Sicherung, ggf. die
/// einzige verbleibende Original-Kopie nach einem Fehlschlag, wird so nie
/// überschrieben oder gelöscht.
fn unique_backup_path(target: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let mut candidate = target.with_extension(format!("pre-restore.{stamp}.bak"));
    let mut counter = 2u32;
    while candidate.exists() {
        candidate = target.with_extension(format!("pre-restore.{stamp}-{counter}.bak"));
        counter += 1;
    }
    candidate
}

/// Schreibt den Datenbank-Eintrag des Archivs atomar an das Ziel
/// (Temp-Datei → Integritätsprüfung → bestehende Datei als .bak sichern →
/// umbenennen). Im Fehlerfall wird die .bak-Sicherung zurückbenannt
/// (Rollback), nach erfolgreichem Restore aufgeräumt.
fn restore_db_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    target: &Path,
) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Datenbank-Verzeichnis konnte nicht erstellt werden: {e}"))?;
        }
    }
    eprintln!("DIAG D1 restore_db_entry entry target={:?}", target);
    let tmp = target.with_extension("restore.tmp");
    let _ = fs::remove_file(&tmp);
    {
        let mut src = archive
            .by_name(name)
            .map_err(|e| format!("Datenbank-Eintrag '{name}' fehlt im Archiv: {e}"))?;
        let mut dst = fs::File::create(&tmp).map_err(|e| {
            format!("Temporäre Wiederherstellungsdatei konnte nicht erstellt werden: {e}")
        })?;
        eprintln!("DIAG D2 extracting to {:?}", tmp);
        std::io::copy(&mut src, &mut dst)
            .map_err(|e| format!("Datenbank konnte aus dem Archiv extrahiert werden: {e}"))?;
        eprintln!("DIAG D3 extract done");
    }

    // Vor dem Tausch die extrahierte Datei prüfen — ein beschädigtes oder
    // präpariertes Archiv darf die produktive Datenbank nicht ersetzen.
    eprintln!("DIAG D4 integrity check start");
    if let Err(e) = check_database_integrity(&tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }

    // Bestehende Datei sichern — mit eindeutigem Namen, damit eine ältere
    // .bak (einzige verbleibende Original-Kopie nach einem Fehlschlag) nie
    // kommentarlos überschrieben oder gelöscht wird.
    eprintln!("DIAG D5 integrity ok");
    let bak = unique_backup_path(target);
    let had_original = target.exists();
    eprintln!("DIAG D6 bak={:?} had_original={}", bak, had_original);
    if had_original {
        fs::rename(target, &bak).map_err(|e| {
            format!(
                "Bestehende Datenbank konnte nicht gesichert werden ({}): {e}",
                bak.display()
            )
        })?;
    }
    eprintln!("DIAG D7 rename tmp->target start");
    if let Err(e) = fs::rename(&tmp, target) {
        // Rollback: die gesicherte Original-Datei zurückholen — ohne sie würde
        // `Connection::open` beim nächsten Verbindungsversuch eine LEERE
        // Datenbank anlegen. Geprüft wird auf bak.exists() (target existiert
        // zu diesem Zeitpunkt gerade nicht, es wurde eben wegverschoben).
        if had_original && bak.exists() {
            if let Err(rb) = fs::rename(&bak, target) {
                return Err(format!(
                    "Datenbank konnte nicht wiederhergestellt werden: {e}. Rollback fehlgeschlagen: {rb} — die Original-Datei liegt unter „{}“.",
                    bak.display()
                ));
            }
        }
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Datenbank konnte nicht wiederhergestellt werden: {e}"
        ));
    }
    eprintln!("DIAG D8 rename done");
    // Restore erfolgreich — die .bak-Sicherung aufräumen.
    if had_original {
        let _ = fs::remove_file(&bak);
    }
    eprintln!("DIAG D9 restore_db_entry END");
    Ok(())
}

/// Parst eine Uhrzeit im Format `HH:MM` (oder `H:M`).
pub fn parse_backup_time(raw: &str) -> Option<NaiveTime> {
    let raw = raw.trim();
    let (h, m) = raw.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    NaiveTime::from_hms_opt(h, m, 0)
}

/// Chrono-Wochentag für die Nummer 1 = Montag … 7 = Sonntag.
fn weekday_from_number(n: u32) -> Option<Weekday> {
    match n {
        1 => Some(Weekday::Mon),
        2 => Some(Weekday::Tue),
        3 => Some(Weekday::Wed),
        4 => Some(Weekday::Thu),
        5 => Some(Weekday::Fri),
        6 => Some(Weekday::Sat),
        7 => Some(Weekday::Sun),
        _ => None,
    }
}

/// Deutsches Label für die Wochentag-Nummer (1 = Montag … 7 = Sonntag).
pub fn weekday_label(n: u32) -> &'static str {
    match n {
        1 => "Montag",
        2 => "Dienstag",
        3 => "Mittwoch",
        4 => "Donnerstag",
        5 => "Freitag",
        6 => "Samstag",
        7 => "Sonntag",
        _ => "Montag",
    }
}

/// true, wenn zum Zeitpunkt `now` ein geplantes Backup fällig ist:
/// der geplante Termin (täglich/wöchentlich zur konfigurierten Uhrzeit) liegt
/// in der Vergangenheit und das letzte Backup ist älter als dieser Termin.
pub fn is_backup_due(cfg: &BackupConfig, now: DateTime<Local>) -> bool {
    if !cfg.enabled || cfg.schedule == BackupSchedule::Off {
        return false;
    }
    let Some(time) = parse_backup_time(&cfg.backup_time) else {
        return false;
    };
    let naive_scheduled = match cfg.schedule {
        BackupSchedule::Daily => now.date_naive().and_time(time),
        BackupSchedule::Weekly => {
            let Some(target) = weekday_from_number(cfg.backup_weekday) else {
                return false;
            };
            let days_since =
                (now.weekday().num_days_from_monday() + 7 - target.num_days_from_monday()) % 7;
            (now.date_naive() - chrono::Duration::days(days_since as i64)).and_time(time)
        }
        BackupSchedule::Off => return false,
    };
    let step_back_days: i64 = match cfg.schedule {
        BackupSchedule::Weekly => 7,
        _ => 1,
    };
    // Liegt der kandidierende Termin noch in der Zukunft, den VORHERIGEN
    // Termin pruefen — sonst wird ein verpasster Termin (App nur vor der
    // Backup-Uhrzeit geoeffnet) nie nachgeholt.
    let naive_scheduled = if now.naive_local() < naive_scheduled {
        naive_scheduled - chrono::Duration::days(step_back_days)
    } else {
        naive_scheduled
    };
    let scheduled = Local
        .from_local_datetime(&naive_scheduled)
        .single()
        .unwrap_or(now);
    if now < scheduled {
        return false;
    }
    let last = cfg
        .last_backup
        .as_deref()
        .and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok())
        .and_then(|n| Local.from_local_datetime(&n).single());
    match last {
        Some(last) => last < scheduled,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BackupSchedule;
    use chrono::NaiveDate;

    fn cfg(
        enabled: bool,
        schedule: BackupSchedule,
        time: &str,
        weekday: u32,
        last: Option<&str>,
    ) -> BackupConfig {
        BackupConfig {
            enabled,
            include_db: true,
            include_settings: true,
            backup_dir: PathBuf::new(),
            schedule,
            backup_time: time.to_string(),
            backup_weekday: weekday,
            keep_count: 10,
            last_backup: last.map(|s| s.to_string()),
        }
    }

    fn at(h: u32, m: u32) -> DateTime<Local> {
        let naive = NaiveDate::from_ymd_opt(2025, 7, 16)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap();
        Local.from_local_datetime(&naive).single().unwrap()
    }

    #[test]
    fn parse_backup_time_accepts_valid_and_rejects_invalid() {
        assert_eq!(
            parse_backup_time(" 09:30 "),
            NaiveTime::from_hms_opt(9, 30, 0)
        );
        assert_eq!(parse_backup_time("7:5"), NaiveTime::from_hms_opt(7, 5, 0));
        assert_eq!(parse_backup_time(""), None);
        assert_eq!(parse_backup_time("25:00"), None);
        assert_eq!(parse_backup_time("9:60"), None);
        assert_eq!(parse_backup_time("abc"), None);
    }

    #[test]
    fn disabled_or_off_schedule_is_never_due() {
        assert!(!is_backup_due(
            &cfg(false, BackupSchedule::Daily, "08:00", 1, None),
            at(23, 0)
        ));
        assert!(!is_backup_due(
            &cfg(true, BackupSchedule::Off, "08:00", 1, None),
            at(23, 0)
        ));
    }

    #[test]
    fn daily_backup_fires_after_scheduled_time() {
        let c = cfg(true, BackupSchedule::Daily, "12:00", 1, None);
        // Verpasster Vortagstermin wird nachgeholt (auch vor der heutigen Uhrzeit).
        assert!(is_backup_due(&c, at(11, 59)));
        assert!(is_backup_due(&c, at(12, 0)));
        // Bereits heute gesichert → nicht erneut fällig.
        let done = cfg(
            true,
            BackupSchedule::Daily,
            "12:00",
            1,
            Some("2025-07-16 12:00:00"),
        );
        assert!(!is_backup_due(&done, at(23, 0)));
        // Gestern zur geplanten Zeit gesichert → vor der heutigen Uhrzeit
        // NICHT erneut fällig (kein Doppelpendant zum verpassten Termin).
        let done_yesterday_slot = cfg(
            true,
            BackupSchedule::Daily,
            "12:00",
            1,
            Some("2025-07-15 12:00:00"),
        );
        assert!(!is_backup_due(&done_yesterday_slot, at(11, 59)));
        // Gestern gesichert → heute wieder fällig.
        let yesterday = cfg(
            true,
            BackupSchedule::Daily,
            "12:00",
            1,
            Some("2025-07-15 18:00:00"),
        );
        assert!(is_backup_due(&yesterday, at(12, 30)));
    }

    #[test]
    fn weekly_backup_fires_on_configured_weekday() {
        // 2025-07-16 ist ein Mittwoch. Geplant: Montag 08:00.
        let c = cfg(true, BackupSchedule::Weekly, "08:00", 1, None);
        assert!(is_backup_due(&c, at(9, 0)));
        // Geplant: Freitag 08:00 — letzter Freitag (2025-07-11) liegt in der
        // Vergangenheit, ohne Backup dorthin wird nachgeholt.
        let friday = cfg(true, BackupSchedule::Weekly, "08:00", 5, None);
        assert!(is_backup_due(&friday, at(9, 0)));
        // Geplant: Freitag 08:00 — letzter Freitag bereits gesichert → nicht fällig.
        let friday_done = cfg(
            true,
            BackupSchedule::Weekly,
            "08:00",
            5,
            Some("2025-07-11 08:00:00"),
        );
        assert!(!is_backup_due(&friday_done, at(9, 0)));
        // Geplant: Freitag 08:00, Backup stammt von vor dem letzten Freitag → fällig.
        let friday_older = cfg(
            true,
            BackupSchedule::Weekly,
            "08:00",
            5,
            Some("2025-07-10 08:00:00"),
        );
        assert!(is_backup_due(&friday_older, at(9, 0)));
        // Letzten Montag gesichert → nicht erneut fällig.
        let done = cfg(
            true,
            BackupSchedule::Weekly,
            "08:00",
            1,
            Some("2025-07-14 08:00:00"),
        );
        assert!(!is_backup_due(&done, at(9, 0)));
    }

    #[test]
    fn invalid_time_is_never_due() {
        let c = cfg(true, BackupSchedule::Daily, "keine Uhrzeit", 1, None);
        assert!(!is_backup_due(&c, at(23, 0)));
    }

    #[test]
    fn backup_roundtrip_restores_database_and_config() {
        let dir = std::env::temp_dir().join(format!("mindgrid-backup-test-{}", std::process::id()));
        eprintln!("DIAG T0 temp_dir={:?}", std::env::temp_dir());
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        eprintln!("DIAG T1 dir created: {:?}", dir);
        let db_path = dir.join("mindgrid.db");
        let config_path = dir.join("config.json");
        let backup_dir = dir.join("backups");

        let setup = Connection::open(&db_path).unwrap();
        setup
            .execute_batch(
                "CREATE TABLE notes (id INTEGER PRIMARY KEY, content TEXT NOT NULL);
                 INSERT INTO notes (content) VALUES ('vor dem Backup');",
            )
            .unwrap();
        eprintln!("DIAG T2 db created+filled");
        fs::write(&config_path, r#"{"db_path": "X"}"#).unwrap();
        eprintln!("DIAG T3 config written");

        // Backup mit Auswahl "nur Datenbank" — Einstellungen dürfen fehlen.
        eprintln!("DIAG T4 create_backup start");
        let zip_path = create_backup(
            Some(&db_path),
            &config_path,
            BackupSelection {
                include_db: true,
                include_settings: false,
            },
            &backup_dir,
            5,
        )
        .unwrap();
        eprintln!("DIAG T5 create_backup done: {:?}", zip_path);
        assert!(zip_path.exists());

        // Nach dem Backup geänderte Daten — Restore muss den alten Stand zurückbringen.
        // (In der App wird die Verbindung vor der Wiederherstellung getrennt,
        // damit die Datei unter Windows ersetzt werden kann.)
        setup
            .execute(
                "INSERT INTO notes (content) VALUES ('nach dem Backup');",
                [],
            )
            .unwrap();
        drop(setup);
        eprintln!("DIAG T6 setup dropped");

        eprintln!("DIAG T7 restore_backup start");
        let report = restore_backup(&zip_path, &db_path, &config_path).unwrap();
        eprintln!("DIAG T8 restore_backup done");
        assert_eq!(report.db_path, Some(db_path.clone()));
        assert!(!report.config_restored);

        eprintln!("DIAG T9 reopen db");
        let conn = Connection::open(&db_path).unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM notes WHERE content = 'vor dem Backup'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!((count, total), (1, 1));
        // Bestehende Datei wurde während des Restores mit eindeutigem
        // Zeitstempel-Namen als .bak gesichert und nach erfolgreichem
        // Restore aufgeräumt — es bleibt kein .pre-restore-File zurück.
        assert!(fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .all(|e| { !e.file_name().to_string_lossy().contains("pre-restore") }));

        // Aufbewahrung: nur ein Archiv vorhanden, nichts zu löschen.
        eprintln!("DIAG T10 queries done");
        prune_backups(&backup_dir, 1).unwrap();
        eprintln!("DIAG T11 prune done");
        let _ = fs::remove_dir_all(&dir);
        eprintln!("DIAG T12 TEST END");
    }
}
