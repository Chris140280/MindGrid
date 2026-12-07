use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::theme::{AccentId, ThemeId};

/// Sortierrichtung der chronologischen Übersicht (Jahr → Monat → Tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverviewSort {
    #[serde(rename = "newest_first")]
    NewestFirst,
    #[serde(rename = "oldest_first")]
    OldestFirst,
}

impl Default for OverviewSort {
    fn default() -> Self {
        Self::NewestFirst
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchSort {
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

impl Default for SearchSort {
    fn default() -> Self {
        Self::DateDesc
    }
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

fn default_show_author() -> bool {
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

/// Zeitplan für automatische Backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupSchedule {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "daily")]
    Daily,
    #[serde(rename = "weekly")]
    Weekly,
}

impl Default for BackupSchedule {
    fn default() -> Self {
        Self::Off
    }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_db_path")]
    pub db_path: PathBuf,
    #[serde(default = "default_theme")]
    pub theme: ThemeId,
    #[serde(default = "default_accent")]
    pub accent: AccentId,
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
    #[serde(default)]
    pub backup: BackupConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            db_path: default_db_path(),
            theme: ThemeId::Dark,
            accent: AccentId::Indigo,
            sort_newest_first: false,
            overview_sort: OverviewSort::default(),
            search_sort: SearchSort::default(),
            auto_sync_secs: 5,
            show_author: true,
            show_calendar: false,
            show_wiki: false,
            backup: BackupConfig::default(),
        }
    }
}

pub fn app_data_dir() -> PathBuf {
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
    } else {
        PathBuf::from(".")
    }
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

impl AppConfig {
    pub fn load() -> Self {
        let path = config_file_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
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
        fs::write(&tmp_path, json)
            .map_err(|e| format!("Konfig konnte nicht gespeichert werden: {e}"))?;
        if let Err(e) = fs::rename(&tmp_path, &path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Konfig konnte nicht gespeichert werden: {e}"));
        }
        Ok(())
    }
}
