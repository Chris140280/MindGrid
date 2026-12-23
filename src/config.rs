use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::symbols::SymbolSetId;
use crate::theme::{AccentId, ThemeId};

/// Sortierrichtung der chronologischen Übersicht (Jahr → Monat → Tag).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverviewSort {
    #[default]
    #[serde(rename = "newest_first")]
    NewestFirst,
    #[serde(rename = "oldest_first")]
    OldestFirst,
}

impl OverviewSort {
    pub fn label(&self) -> &'static str {
        match self {
            OverviewSort::NewestFirst => "Neueste zuerst",
            OverviewSort::OldestFirst => "Älteste zuerst",
        }
    }
}

/// Sortierung der Suchtreffer im Übersichtsfenster.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchSort {
    #[default]
    #[serde(rename = "date_desc")]
    DateDesc,
    #[serde(rename = "date_asc")]
    DateAsc,
    #[serde(rename = "content_az")]
    ContentAZ,
    #[serde(rename = "symbol")]
    Symbol,
    #[serde(rename = "author_az")]
    AuthorAZ,
}

impl SearchSort {
    pub const ALL: &'static [SearchSort] = &[
        SearchSort::DateDesc,
        SearchSort::DateAsc,
        SearchSort::ContentAZ,
        SearchSort::Symbol,
        SearchSort::AuthorAZ,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SearchSort::DateDesc => "Datum (neueste zuerst)",
            SearchSort::DateAsc => "Datum (älteste zuerst)",
            SearchSort::ContentAZ => "Inhalt (A–Z)",
            SearchSort::Symbol => "Symbol",
            SearchSort::AuthorAZ => "Autor (A–Z)",
        }
    }
}

fn default_theme() -> ThemeId {
    ThemeId::Dark
}

fn default_accent() -> AccentId {
    AccentId::Indigo
}

fn default_auto_sync_secs() -> u64 {
    5
}

fn default_chat_port() -> u16 {
    crate::chat::DEFAULT_CHAT_PORT
}

fn default_ollama_url() -> String {
    crate::ollama::DEFAULT_OLLAMA_URL.to_string()
}

fn default_show_author() -> bool {
    true
}

fn default_ki_sidebar() -> bool {
    true
}

fn default_backup_time() -> String {
    "12:00".to_string()
}

fn default_backup_weekday() -> u32 {
    1
}

fn default_backup_keep() -> u32 {
    10
}

/// Wann das Programm nach neuen Releases auf GitHub suchen soll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateCheckMode {
    /// Nie automatisch; nur manuell über „Jetzt prüfen“ in den Einstellungen.
    #[default]
    #[serde(rename = "off")]
    Off,
    /// Beim Programmstart im Hintergrund prüfen.
    #[serde(rename = "startup")]
    Startup,
}

impl UpdateCheckMode {
    pub const ALL: &'static [UpdateCheckMode] = &[UpdateCheckMode::Off, UpdateCheckMode::Startup];

    pub fn label(&self) -> &'static str {
        match self {
            UpdateCheckMode::Off => "Aus",
            UpdateCheckMode::Startup => "Beim Start",
        }
    }
}

/// Zeitplan für automatische Backups.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupSchedule {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "daily")]
    Daily,
    #[serde(rename = "weekly")]
    Weekly,
}

impl BackupSchedule {
    pub const ALL: &'static [BackupSchedule] = &[
        BackupSchedule::Off,
        BackupSchedule::Daily,
        BackupSchedule::Weekly,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            BackupSchedule::Off => "Aus",
            BackupSchedule::Daily => "Täglich",
            BackupSchedule::Weekly => "Wöchentlich",
        }
    }
}

/// Einstellungen der Backup-Funktion (selektiv, manuell oder zeitgesteuert).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub include_db: bool,
    #[serde(default = "default_true")]
    pub include_settings: bool,
    /// Leer = Standardordner (`app_data_dir()/backups`).
    #[serde(default)]
    pub backup_dir: PathBuf,
    #[serde(default)]
    pub schedule: BackupSchedule,
    /// Uhrzeit des geplanten Backups im Format `HH:MM`.
    #[serde(default = "default_backup_time")]
    pub backup_time: String,
    /// Wochentag bei wöchentlichem Zeitplan (1 = Montag … 7 = Sonntag).
    #[serde(default = "default_backup_weekday")]
    pub backup_weekday: u32,
    /// Anzahl aufbewahrter Backup-Archive (0 = unbegrenzt).
    #[serde(default = "default_backup_keep")]
    pub keep_count: u32,
    /// Zeitpunkt des letzten Backups (`%Y-%m-%d %H:%M:%S`, lokale Zeit).
    #[serde(default)]
    pub last_backup: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            include_db: true,
            include_settings: true,
            backup_dir: PathBuf::new(),
            schedule: BackupSchedule::Off,
            backup_time: default_backup_time(),
            backup_weekday: default_backup_weekday(),
            keep_count: default_backup_keep(),
            last_backup: None,
        }
    }
}

impl BackupConfig {
    /// Tatsächlich genutztes Backup-Verzeichnis (Standard, wenn leer).
    pub fn effective_backup_dir(&self) -> PathBuf {
        if self.backup_dir.as_os_str().is_empty() {
            app_data_dir().join("backups")
        } else {
            self.backup_dir.clone()
        }
    }
}

/// Einstellungen für das Sichern von Backups in Google Drive (OAuth2, Scope
/// `drive.file` — es werden nur Dateien verwendet, die MindGrid selbst erstellt).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GDriveConfig {
    /// OAuth-Client-ID aus der Google Cloud Console (Anwendungstyp "Desktop-App").
    #[serde(default)]
    pub client_id: String,
    /// OAuth-Client-Secret aus der Google Cloud Console.
    #[serde(default)]
    pub client_secret: String,
    /// Refresh-Token nach erfolgreicher Anmeldung (leer = nicht verbunden).
    #[serde(default)]
    pub refresh_token: String,
    /// Zwischengespeicherter Access-Token.
    #[serde(default)]
    pub access_token: String,
    /// Ablaufzeitpunkt des Access-Tokens (Unix-Sekunden, 0 = ungültig).
    #[serde(default)]
    pub access_token_expires_at: u64,
    /// Zeitpunkt des letzten erfolgreichen Drive-Backups (lokale Zeit, lesbar).
    #[serde(default)]
    pub last_backup: Option<String>,
}

impl GDriveConfig {
    /// true, wenn eine Anmeldung vorliegt (Refresh-Token vorhanden).
    pub fn is_connected(&self) -> bool {
        !self.refresh_token.is_empty()
    }

    /// true, wenn Client-ID und Secret konfiguriert sind.
    pub fn has_credentials(&self) -> bool {
        !self.client_id.trim().is_empty() && !self.client_secret.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_db_path")]
    pub db_path: PathBuf,
    #[serde(default = "default_theme")]
    pub theme: ThemeId,
    #[serde(default = "default_accent")]
    pub accent: AccentId,
    /// Darstellung der Notiz-Symbole (Emoji oder Vektor-Set).
    #[serde(default)]
    pub symbol_set: SymbolSetId,
    #[serde(default)]
    pub sort_newest_first: bool,
    #[serde(default)]
    pub overview_sort: OverviewSort,
    #[serde(default)]
    pub search_sort: SearchSort,
    #[serde(default = "default_auto_sync_secs")]
    pub auto_sync_secs: u64,
    #[serde(default = "default_show_author")]
    pub show_author: bool,
    /// true = Monatskalender-Ansicht, false = klassische Notiz-Ansicht.
    #[serde(default)]
    pub show_calendar: bool,
    /// true = Wissensdatenbank-Ansicht (hat Vorrang vor Kalender/Notizen).
    #[serde(default)]
    pub show_wiki: bool,
    /// true = Team-Chat-Ansicht (hat Vorrang vor Wiki/Kalender/Notizen).
    #[serde(default)]
    pub show_chat: bool,
    /// true = Terminal-Ansicht (hat Vorrang vor Chat/Wiki/Kalender/Notizen).
    #[serde(default)]
    pub show_terminal: bool,
    /// true = Projekt-/Mindmap-Ansicht (hat Vorrang vor Terminal/Chat/Wiki/Kalender/Notizen).
    #[serde(default)]
    pub show_mindmap: bool,
    /// true = KI-Chat-Ansicht (lokales Ollama-Modell).
    #[serde(default)]
    pub show_ki: bool,
    /// true = KI-Chat zusätzlich als rechte Seitenleiste auf der Startseite
    /// (die Übersichts-Seitenleiste bleibt links).
    #[serde(default = "default_ki_sidebar")]
    pub ki_sidebar: bool,
    /// TCP-Port des Team-Chats (Host und Client-Verbindungen).
    #[serde(default = "default_chat_port")]
    pub chat_port: u16,
    /// Zuletzt verbundener Chat-Host (IP:Port) als Verbindungsvorschlag.
    #[serde(default)]
    pub chat_last_host: String,
    /// Basis-URL der lokalen Ollama-Instanz (KI-Assistent).
    #[serde(default = "default_ollama_url")]
    pub ollama_url: String,
    /// Zuletzt verwendetes Ollama-Modell.
    #[serde(default)]
    pub ollama_model: String,
    #[serde(default)]
    pub backup: BackupConfig,
    /// Sicherung von Backups in Google Drive.
    #[serde(default)]
    pub gdrive: GDriveConfig,
    /// Automatische Suche nach neuen Programm-Releases auf GitHub.
    #[serde(default)]
    pub update_check: UpdateCheckMode,
    /// Notiz-Vorlagen für den Composer (Platzhalter: {datum}, {zeit}).
    #[serde(default = "default_note_templates")]
    pub note_templates: Vec<NoteTemplate>,
    /// Gespeicherte Suchen für die Volltextsuche.
    #[serde(default)]
    pub saved_searches: Vec<SavedSearch>,
}

/// Eine gespeicherte Suche (Anzeigename + Suchbegriff).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedSearch {
    pub name: String,
    pub query: String,
}

/// Eine Notiz-Vorlage (Name + Markdown-Text mit Platzhaltern).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteTemplate {
    pub name: String,
    pub body: String,
}

fn default_note_templates() -> Vec<NoteTemplate> {
    vec![
        NoteTemplate {
            name: "Tagesplanung".to_string(),
            body: "# Tagesplanung {datum}\n\n- [ ] \n- [ ] \n- [ ] \n\n## Notizen\n\n".to_string(),
        },
        NoteTemplate {
            name: "Meeting".to_string(),
            body: "# Meeting {datum} · {zeit}\n\n**Teilnehmer:** \n\n**Themen:**\n- \n\n**Ergebnisse / Aufgaben:**\n- [ ] \n".to_string(),
        },
        NoteTemplate {
            name: "Ideen-Sammlung".to_string(),
            body: "# Ideen {datum}\n\n- \n- \n- \n".to_string(),
        },
        NoteTemplate {
            name: "Projekt-Status".to_string(),
            body: "# Projekt-Status {datum}\n\n**Fortschritt:** \n\n**Offen:**\n- [ ] \n\n**Nächste Schritte:**\n- [ ] \n".to_string(),
        },
    ]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            db_path: default_db_path(),
            theme: default_theme(),
            accent: default_accent(),
            symbol_set: SymbolSetId::default(),
            sort_newest_first: false,
            overview_sort: OverviewSort::default(),
            search_sort: SearchSort::default(),
            auto_sync_secs: default_auto_sync_secs(),
            show_author: default_show_author(),
            show_calendar: false,
            show_wiki: false,
            show_chat: false,
            show_terminal: false,
            show_mindmap: false,
            show_ki: false,
            ki_sidebar: default_ki_sidebar(),
            chat_port: default_chat_port(),
            chat_last_host: String::new(),
            ollama_url: default_ollama_url(),
            ollama_model: String::new(),
            backup: BackupConfig::default(),
            gdrive: GDriveConfig::default(),
            update_check: UpdateCheckMode::default(),
            note_templates: default_note_templates(),
            saved_searches: Vec::new(),
        }
    }
}

/// Löst das Datenverzeichnis einmalig auf (Legacy-Check nur beim ersten Aufruf).
fn resolve_app_data_dir() -> PathBuf {
    if let Some(proj_dirs) = ProjectDirs::from("org", "MindGrid", "MindGrid") {
        let new_dir = proj_dirs.data_dir().to_path_buf();
        // Bestehende Installationen (vor der Umbenennung in MindGrid, ehemals
        // T2Notes) behalten ihr Datenverzeichnis, damit Datenbank und Konfig
        // erhalten bleiben.
        if !new_dir.exists() {
            if let Some(old_dirs) = ProjectDirs::from("org", "T2Notes", "T2Notes") {
                let old_dir = old_dirs.data_dir();
                if old_dir.exists() {
                    return old_dir.to_path_buf();
                }
            }
        }
        new_dir
    } else if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        // Fallback, wenn `directories` keinen Pfad liefern kann.
        PathBuf::from(local_app_data).join("MindGrid")
    } else {
        panic!("MindGrid: Datenverzeichnis konnte nicht ermittelt werden (weder 'directories' noch LOCALAPPDATA verfügbar).");
    }
}

pub fn app_data_dir() -> PathBuf {
    static RESOLVED: OnceLock<PathBuf> = OnceLock::new();
    RESOLVED.get_or_init(resolve_app_data_dir).clone()
}

pub fn default_db_path() -> PathBuf {
    let dir = app_data_dir();
    let new_db = dir.join("mindgrid.db");
    // Bestehende Datenbank unter dem alten Dateinamen weiternutzen.
    if !new_db.exists() && dir.join("t2notes.db").exists() {
        return dir.join("t2notes.db");
    }
    new_db
}

pub fn config_file_path() -> PathBuf {
    app_data_dir().join("config.json")
}

/// Benennt eine korrupte config.json um (config.json.bak mit Zeitstempel),
/// damit sie nicht beim nächsten Speichern überschrieben wird.
fn quarantine_corrupt_config(path: &Path) {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let bak_path = path.with_extension(format!("json.bak.{stamp}"));
    if let Err(e) = fs::rename(path, &bak_path) {
        eprintln!(
            "WARNUNG: beschädigte Konfig {} konnte nicht gesichert werden: {e}",
            path.display()
        );
    } else {
        eprintln!(
            "WARNUNG: beschädigte Konfig gesichert unter {}",
            bak_path.display()
        );
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_file_path();
        match fs::read(&path) {
            Ok(bytes) => {
                // BOM entfernen (UTF-8/UTF-16), dann als UTF-8 dekodieren;
                // UTF-16-Kodierung (z. B. von fremden Editoren) wird als
                // Fallback gelesen, statt die Konfig als „fehlt“ zu behandeln.
                let stripped = bytes
                    .strip_prefix(&[0xEF, 0xBB, 0xBF])
                    .map(<[u8]>::to_vec)
                    .unwrap_or(bytes);
                let text = if stripped.len() >= 2 && stripped[0] == 0xFF && stripped[1] == 0xFE {
                    let utf16: Vec<u16> = stripped[2..]
                        .chunks(2)
                        .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                        .collect();
                    String::from_utf16(&utf16).ok()
                } else if stripped.len() >= 2 && stripped[0] == 0xFE && stripped[1] == 0xFF {
                    let utf16: Vec<u16> = stripped[2..]
                        .chunks(2)
                        .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                        .collect();
                    String::from_utf16(&utf16).ok()
                } else {
                    String::from_utf8(stripped).ok()
                };
                match text
                    .map(|t| t.trim_start_matches('\u{feff}').to_string())
                    .map(|t| serde_json::from_str::<AppConfig>(&t))
                {
                    Some(Ok(cfg)) => return cfg,
                    other => {
                        let reason = match other {
                            Some(Err(e)) => format!("{e}"),
                            _ => "kein gültiges UTF-8/UTF-16".to_string(),
                        };
                        eprintln!(
                            "WARNUNG: Konfig {} ist beschädigt oder unparsebar ({reason}); Standardwerte werden geladen.",
                            path.display()
                        );
                        quarantine_corrupt_config(&path);
                    }
                }
            }
            // Fehlende Datei ist der Erststart-Pfad — still Defaultwerte laden.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!(
                    "WARNUNG: Konfig {} konnte nicht gelesen werden ({e}); Standardwerte werden geladen.",
                    path.display()
                );
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Konfig-Verzeichnis konnte nicht erstellt werden: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Konfig-Serialisierung fehlgeschlagen: {e}"))?;
        // Atomar schreiben (Temp-Datei + Rename), damit ein Absturz während des
        // Schreibens keine korrupte/leere config.json hinterlässt.
        let tmp_path = path.with_extension("json.tmp");
        let mut tmp_file = fs::File::create(&tmp_path)
            .map_err(|e| format!("Konfig konnte nicht gespeichert werden: {e}"))?;
        tmp_file
            .write_all(json.as_bytes())
            .map_err(|e| format!("Konfig konnte nicht gespeichert werden: {e}"))?;
        tmp_file
            .sync_all()
            .map_err(|e| format!("Konfig konnte nicht gespeichert werden: {e}"))?;
        drop(tmp_file);
        if let Err(e) = fs::rename(&tmp_path, &path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Konfig konnte nicht gespeichert werden: {e}"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_come_from_default_fns() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.theme, default_theme());
        assert_eq!(cfg.accent, default_accent());
        assert_eq!(cfg.auto_sync_secs, default_auto_sync_secs());
        assert_eq!(cfg.show_author, default_show_author());
        assert!(!cfg.sort_newest_first);
        assert!(!cfg.show_calendar);
        assert!(!cfg.show_wiki);
    }

    #[test]
    fn enums_default_variants() {
        assert_eq!(OverviewSort::default(), OverviewSort::NewestFirst);
        assert_eq!(SearchSort::default(), SearchSort::DateDesc);
        assert_eq!(BackupSchedule::default(), BackupSchedule::Off);
    }

    #[test]
    fn serde_roundtrip_preserves_backup_config() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).expect("Serialisierung fehlgeschlagen");
        let back: AppConfig = serde_json::from_str(&json).expect("Deserialisierung fehlgeschlagen");
        assert_eq!(back.backup.keep_count, cfg.backup.keep_count);
        assert_eq!(back.backup.schedule, cfg.backup.schedule);
        assert_eq!(back.backup.include_db, cfg.backup.include_db);
        assert_eq!(back.backup.include_settings, cfg.backup.include_settings);
    }

    #[test]
    fn saved_searches_serde_roundtrip_and_default() {
        // Alte Configs ohne das Feld müssen weiterhin ladbar sein.
        let legacy: AppConfig = serde_json::from_str("{}").expect("Legacy-Config ladbar");
        assert!(legacy.saved_searches.is_empty());

        let mut cfg = AppConfig::default();
        cfg.saved_searches.push(SavedSearch {
            name: "Offene Projekte".to_string(),
            query: "projekt".to_string(),
        });
        let json = serde_json::to_string(&cfg).expect("Serialisierung fehlgeschlagen");
        let back: AppConfig = serde_json::from_str(&json).expect("Deserialisierung fehlgeschlagen");
        assert_eq!(back.saved_searches, cfg.saved_searches);
    }

    #[test]
    fn corrupt_config_is_quarantined() {
        let dir = std::env::temp_dir().join(format!("mindgrid_cfg_test_{}", line!()));
        fs::create_dir_all(&dir).expect("Temp-Verzeichnis fehlgeschlagen");
        let path = dir.join("config.json");
        fs::write(&path, "{ \"defekt\": ").expect("Schreiben fehlgeschlagen");

        quarantine_corrupt_config(&path);

        assert!(!path.exists(), "defekte Datei sollte umbenannt sein");
        let baks: Vec<_> = fs::read_dir(&dir)
            .expect("Lesen fehlgeschlagen")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("config.json.bak")
            })
            .collect();
        assert_eq!(baks.len(), 1, "genau eine Backup-Kopie erwartet");
        assert!(baks[0]
            .file_name()
            .to_string_lossy()
            .starts_with("config.json.bak.2"));

        // Aufräumen
        let _ = fs::remove_dir_all(&dir);
    }
}
