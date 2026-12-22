use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use eframe::egui::{
    self, pos2, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense,
    Stroke, Vec2,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::backup::{self, BackupSelection};
use crate::chat::{ChatClient, ChatServerHandle};
use crate::chat_ui::ChatState;
use crate::code_editor::{self, CodeColors};
use crate::command_palette::{CommandPalette, PaletteGroup, PaletteItem, PaletteSelection};
use crate::config::{
    config_file_path, AppConfig, BackupSchedule, OverviewSort, SearchSort, UpdateCheckMode,
};
use crate::db::NoteDb;
use crate::gdrive::{GDriveTokens, RemoteFile};
use crate::gdrive_ui::GDriveTaskMsg;
use crate::icons::{paint_symbol_icon, paint_ui_icon, UiIcon};
use crate::input_parse;
use crate::knowledgegraph::{GraphAction, KnowledgeGraph};
use crate::lansync::{SyncEvent, DEFAULT_SYNC_PORT};
use crate::markdown::{
    export_all_to_markdown, export_day_to_markdown, export_note_to_html, export_note_to_markdown,
    export_notes_to_zip_bytes, import_markdown, import_markdown_zip, ImportedNote,
};
use crate::models::{
    german_month_name, german_weekday_name, Appointment, Article, ArticleSummary, Attachment,
    AttachmentKind, DaySummary, KiMessage, Note, NoteRevision, SYMBOLS,
};
use crate::ollama::ChatMessage;
use crate::symbols::SymbolSetId;
use crate::tag_cloud_ui;
use crate::theme::{
    apply_theme, AccentId, ThemeId, ThemePalette, BTN_MIN_SIZE, FONT_PANEL_HEADING, FONT_TREE_ROW,
    FONT_TREE_ROW_SUB, RADIUS_BTN, RADIUS_BTN_SMALL,
};
use crate::update::{self, ReleaseInfo, UpdateError};

pub struct MindGridApp {
    pub(crate) config: AppConfig,
    pub(crate) db: Option<NoteDb>,
    db_error: Option<String>,

    selected_date: NaiveDate,
    date_jump_input: String,
    day_notes: Vec<Note>,
    date_summaries: Vec<DaySummary>,
    total_notes: usize,

    // Composer state
    new_time_str: String,
    new_symbol: String,
    new_content: String,
    new_code_language: String,

    // Inline edit state
    editing_id: Option<i64>,
    edit_date_str: String,
    edit_time_str: String,
    edit_symbol: String,
    edit_content: String,
    edit_code_language: String,
    // updated_at beim Beginn der Bearbeitung, für die optimistische Sperre
    edit_updated_at: String,

    // Search & filter
    search_query: String,
    symbol_filter: Option<String>,
    search_results: Vec<Note>,

    // „An diesem Tag“: Notizen aus vergangenen Jahren zum ausgewählten Datum
    on_this_day: Vec<Note>,

    // #Hashtag-Filter und Tag-Cloud
    pub(crate) active_tag: Option<String>,
    pub(crate) tag_cloud: Vec<(String, usize)>,
    tags_dirty: bool,

    // Erinnerungen (Windows-Toast)
    new_reminder_str: String,
    edit_reminder_str: String,
    last_reminder_check: Instant,

    // Wissensgraph (eigenes Fenster)
    graph_open: bool,
    graph: KnowledgeGraph,

    // LAN-Sync (P2P, eigenes Fenster)
    lansync_open: bool,
    lansync_log: Vec<String>,
    lansync_events: Option<std::sync::mpsc::Receiver<SyncEvent>>,
    lansync_shutdown: Option<std::sync::Arc<AtomicBool>>,
    lansync_port_str: String,
    lansync_addr_str: String,
    lansync_busy: bool,

    // KI-Chat (lokale Ollama-Instanz, eigene Hauptansicht)
    ki_messages: Vec<KiMessage>,
    ki_input: String,
    ki_status: String,
    ki_busy: bool,
    ki_loaded: bool,
    ki_confirm_clear: bool,
    ki_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    ki_models: Vec<String>,
    ki_models_rx: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,

    // KI-Einstellungen (Tab „KI“ in den Einstellungen)
    ki_settings_loaded: bool,
    ki_settings_status: String,
    ki_settings_models: Vec<(String, String)>,
    ki_settings_rx: Option<std::sync::mpsc::Receiver<KiSettingsEvent>>,
    ki_settings_tx: Option<std::sync::mpsc::Sender<KiSettingsEvent>>,
    ki_pull_input: String,
    ki_pull_log: Vec<String>,
    ki_pending_remove: Option<String>,
    ki_settings_busy: bool,

    // Notiz-Historie (Verlaufs-Fenster)
    history_open: bool,
    history_note: Option<Note>,
    history_revisions: Vec<NoteRevision>,
    history_selected: Option<usize>,

    // Befehlspalette (Strg+K)
    command_palette: CommandPalette,

    // Tree expansion state
    expanded_years: BTreeSet<i32>,
    expanded_months: BTreeSet<(i32, u32)>,

    // Settings modal
    show_settings: bool,
    settings_tab: SettingsTab,
    settings_db_path_input: String,
    settings_backup_dir_input: String,
    settings_error: Option<String>,

    // Help modal (Hilfethemen, Changelog, Lizenz)
    show_help: bool,
    help_tab: HelpTab,

    // Backup
    // Letzter fehlgeschlagener automatischer Backup-Versuch (Retry-Drossel)
    backup_last_attempt: Option<Instant>,
    // Vom Benutzer ausgewähltes Backup-Archiv, das nach Bestätigung wiederhergestellt wird
    pub(crate) backup_restore_path: Option<PathBuf>,

    // Google Drive (Logik und Tab siehe gdrive_ui.rs)
    pub(crate) gdrive_auth_receiver:
        Option<std::sync::mpsc::Receiver<Result<GDriveTokens, String>>>,
    pub(crate) gdrive_task_receiver: Option<std::sync::mpsc::Receiver<GDriveTaskMsg>>,
    pub(crate) gdrive_busy: bool,
    pub(crate) gdrive_remote: Vec<RemoteFile>,
    pub(crate) gdrive_remote_error: Option<String>,

    // Day delete confirmation (from left sidebar context menu)
    pending_day_delete: Option<(NaiveDate, usize)>,

    // Wiki-Artikel-Löschung bestätigen (View und Liste)
    pending_wiki_delete: Option<i64>,

    // Attachments of the notes shown for the selected day (metadata only, data loaded on demand)
    note_attachments: HashMap<i64, Vec<Attachment>>,
    // Letztes Bildschirm-Rechteck jeder Notizkarte (für den vorab registrierten
    // Karten-Klickbereich im nächsten Frame)
    note_card_rects: HashMap<i64, Rect>,
    // Decoded image previews keyed by attachment id
    attachment_textures: HashMap<i64, egui::TextureHandle>,
    // Attachments whose image data could not be decoded (avoid per-frame retry)
    failed_image_attachments: HashSet<i64>,
    // Attachments added in the composer, stored with the note on save
    pending_attachments: Vec<PendingAttachment>,
    // Bild-Dekodierungen, die gerade im Hintergrund-Thread laufen
    background_decodes: Vec<BackgroundDecodeJob>,

    // Suche: Debounce — Eingaben sammeln und nur die Suchtreffer (nicht
    // refresh_all) nach einer kurzen Pause aktualisieren
    search_refresh_pending: bool,
    search_last_input: Instant,
    // Inline-Validierung des Datumssprungs
    date_jump_invalid: bool,
    // Inline-Validierung der Zeit-/Datumsfelder in Composer und Notiz-Editor
    composer_invalid_time: bool,
    edit_invalid_time: bool,
    edit_invalid_date: bool,

    // Ausstehende Einzel-Löschungen mit Bestätigungs-Modal
    pending_note_delete: Option<PendingNoteDelete>,
    pending_appointment_delete: Option<PendingAppointmentDelete>,
    pending_attachment_delete: Option<PendingAttachmentDelete>,

    // Ungespeicherte Änderungen: Abbrechen erfordert Bestätigung
    note_edit_dirty: bool,
    wiki_dirty: bool,
    pending_discard_edit: Option<DiscardEditTarget>,
    /// Discard-Dialog wurde vom Schließen des Notiz-Editor-Fensters (X)
    /// ausgelöst — die Auflösung schließt dann auch das Fenster.
    discard_edit_from_window: bool,

    // „Mehr anzeigen“-Zustand für eingebettete Previews (pro Notiz/Termin)
    expanded_previews: HashMap<i64, bool>,

    // Wissensdatenbank (Wiki)
    wiki_articles: Vec<ArticleSummary>,
    wiki_query: String,
    wiki_current_id: Option<i64>,
    wiki_current: Option<Article>,
    wiki_backlinks: Vec<ArticleSummary>,
    wiki_note_backlinks: Vec<Note>,
    wiki_editing: bool,
    wiki_edit_title: String,
    wiki_edit_category: String,
    wiki_edit_content: String,
    // updated_at des geladenen Artikels, für die optimistische Sperre
    wiki_edit_updated_at: String,
    wiki_pending_new_title: Option<String>,
    // Werkzeugleiste im Wiki-Editor
    wiki_edit_font: String,
    wiki_edit_size: f32,
    wiki_show_symbol_popup: bool,
    // Anhänge des aktuell geöffneten Artikels (Metadaten) + Bild-Texturen
    wiki_attachments: Vec<Attachment>,
    wiki_texture_cache: HashMap<i64, egui::TextureHandle>,

    // Sync & status
    last_sync_check: Instant,
    status_message: Option<(String, bool, Instant)>,
    pub(crate) current_author: String,

    // Kalender-Ansicht
    calendar_month: (i32, u32),
    day_appointments: Vec<Appointment>,
    month_appointments: Vec<Appointment>,

    // Termin-Editor (frei vergrößerbares Fenster)
    appointment_draft: Option<AppointmentDraft>,

    // Notiz-Editor-Fenster (frei vergrößerbar, maximierbar)
    show_editor_window: bool,
    editor_window_target: Option<EditorWindowTarget>,
    editor_window_maximized: bool,

    // Update-Prüfung (GitHub-Releases)
    update_checking: bool,
    update_receiver: Option<std::sync::mpsc::Receiver<Result<ReleaseInfo, UpdateError>>>,
    update_result: Option<Result<ReleaseInfo, UpdateError>>,
    show_update_dialog: bool,
    /// Läuft gerade der automatische Download des Setup-Installers?
    update_downloading: bool,
    update_dl_receiver: Option<std::sync::mpsc::Receiver<update::DownloadEvent>>,
    update_dl_progress: Option<(u64, u64)>,
    update_dl_error: Option<String>,
    update_dl_dest: Option<std::path::PathBuf>,
    /// Fertig heruntergeladenes Setup, das als Nächstes gestartet wird.
    pending_update_setup: Option<std::path::PathBuf>,
    /// true, wenn der Nutzer das automatische Update abgelehnt hat.
    update_dismissed: bool,

    // Team-Chat (LAN-Messenger)
    pub(crate) chat_state: ChatState,
    pub(crate) chat_client: Option<ChatClient>,
    pub(crate) chat_discovery_rx: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    pub(crate) chat_server: Option<ChatServerHandle>,

    // Lokales Terminal (PTY + VT-Emulator)
    pub(crate) terminal: Option<crate::terminal::TerminalBackend>,
    /// Letzter fehlgeschlagener Terminal-Spawn (Drossel gegen Retry pro Frame).
    pub(crate) terminal_last_spawn_fail: Option<std::time::Instant>,
    /// Gebrochener Scroll-Rest aus Trackpad-Deltas < 1 Zeile (Akkumulator).
    pub(crate) terminal_scroll_rest: f32,

    // Projekte / gemeinsame Mindmaps
    pub(crate) mindmap: crate::mindmap::MindmapState,
}

/// Ziel des frei vergrößerbaren Notiz-Editor-Fensters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorWindowTarget {
    Composer,
    EditNote(i64),
}

/// Zur Bestätigung vorgemerkte Einzel-Notiz-Löschung.
#[derive(Debug, Clone)]
struct PendingNoteDelete {
    id: i64,
    date_label: String,
    preview: String,
}

/// Zur Bestätigung vorgemerkte Termin-Löschung.
#[derive(Debug, Clone)]
struct PendingAppointmentDelete {
    id: i64,
    label: String,
}

/// Zur Bestätigung vorgemerkte Anhang-Löschung (Notiz oder Wiki-Artikel).
#[derive(Debug, Clone)]
struct PendingAttachmentDelete {
    attachment_id: i64,
    file_name: String,
    // true = Wiki-Artikel-Anhang, sonst Notiz-Anhang
    is_wiki: bool,
}

/// Editor, dessen Verwerfen bestätigt werden muss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscardEditTarget {
    NoteEdit,
    WikiEdit,
}

/// Formular-Zustand des Termin-Editors.
#[derive(Debug, Clone)]
struct AppointmentDraft {
    id: Option<i64>,
    date_str: String,
    start_str: String,
    end_str: String,
    title: String,
    details: String,
    // updated_at des geladenen Termins, für die optimistische Sperre
    updated_at: String,
}

/// Anhang, der im Editor (Composer) angehängt wurde und beim Speichern mit der
/// neuen Notiz abgelegt wird.
#[derive(Debug, Clone)]
struct PendingAttachment {
    file_name: String,
    kind: AttachmentKind,
    data: Vec<u8>,
}

/// Bild-Dekodierung, die gerade in einem Hintergrund-Thread läuft; das
/// dekodierte Ergebnis kommt per Kanal und wird pro Frame abgeholt. Die
/// Textur wird erst bei Ankunft auf dem UI-Thread hochgeladen.
struct BackgroundDecodeJob {
    attachment_id: i64,
    file_name: String,
    // true = Textur gehört in den Wiki-Cache, sonst in `attachment_textures`
    is_wiki: bool,
    receiver: std::sync::mpsc::Receiver<Option<egui::ColorImage>>,
}

/// Ziel eines Einfügens aus der Zwischenablage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteTarget {
    Composer,
    Edit,
}

/// Format für den Einzelnotiz-Export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteExportFormat {
    Markdown,
    Html,
}

impl MindGridApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        cleanup_stale_attachment_temp_dirs();
        let config = AppConfig::load();
        let today = Local::now().date_naive();
        let now_time = Local::now().time();

        let username = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "Client".to_string());
        let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
        let current_author = if computer.is_empty() {
            username
        } else {
            format!("{username}@{computer}")
        };

        let mut expanded_years = BTreeSet::new();
        expanded_years.insert(today.year());
        let mut expanded_months = BTreeSet::new();
        expanded_months.insert((today.year(), today.month()));

        let settings_db_path_input = config.db_path.to_string_lossy().to_string();
        let settings_backup_dir_input = config
            .backup
            .effective_backup_dir()
            .to_string_lossy()
            .to_string();

        let mut app = Self {
            config,
            db: None,
            db_error: None,
            selected_date: today,
            date_jump_input: today.format("%Y-%m-%d").to_string(),
            day_notes: Vec::new(),
            date_summaries: Vec::new(),
            total_notes: 0,
            new_time_str: now_time.format("%H:%M").to_string(),
            new_symbol: SYMBOLS[0].icon.to_string(),
            new_content: String::new(),
            new_code_language: String::new(),
            editing_id: None,
            edit_date_str: String::new(),
            edit_time_str: String::new(),
            edit_symbol: String::new(),
            edit_content: String::new(),
            edit_code_language: String::new(),
            edit_updated_at: String::new(),
            search_query: String::new(),
            symbol_filter: None,
            search_results: Vec::new(),
            on_this_day: Vec::new(),
            active_tag: None,
            tag_cloud: Vec::new(),
            tags_dirty: true,
            new_reminder_str: String::new(),
            edit_reminder_str: String::new(),
            last_reminder_check: Instant::now(),
            graph_open: false,
            graph: KnowledgeGraph::default(),
            lansync_open: false,
            lansync_log: Vec::new(),
            lansync_events: None,
            lansync_shutdown: None,
            lansync_port_str: DEFAULT_SYNC_PORT.to_string(),
            lansync_addr_str: format!("127.0.0.1:{DEFAULT_SYNC_PORT}"),
            lansync_busy: false,
            ki_messages: Vec::new(),
            ki_input: String::new(),
            ki_status: String::new(),
            ki_busy: false,
            ki_loaded: false,
            ki_confirm_clear: false,
            ki_rx: None,
            ki_models: Vec::new(),
            ki_models_rx: None,
            ki_settings_loaded: false,
            ki_settings_status: String::new(),
            ki_settings_models: Vec::new(),
            ki_settings_rx: None,
            ki_settings_tx: None,
            ki_pull_input: String::new(),
            ki_pull_log: Vec::new(),
            ki_pending_remove: None,
            ki_settings_busy: false,
            history_open: false,
            history_note: None,
            history_revisions: Vec::new(),
            history_selected: None,
            command_palette: CommandPalette::default(),
            expanded_years,
            expanded_months,
            show_settings: false,
            settings_tab: SettingsTab::Database,
            show_help: false,
            help_tab: HelpTab::Topics,
            settings_db_path_input,
            settings_backup_dir_input,
            settings_error: None,
            backup_last_attempt: None,
            backup_restore_path: None,
            gdrive_auth_receiver: None,
            gdrive_task_receiver: None,
            gdrive_busy: false,
            gdrive_remote: Vec::new(),
            gdrive_remote_error: None,
            pending_day_delete: None,
            pending_wiki_delete: None,
            note_attachments: HashMap::new(),
            note_card_rects: HashMap::new(),
            attachment_textures: HashMap::new(),
            failed_image_attachments: HashSet::new(),
            pending_attachments: Vec::new(),
            background_decodes: Vec::new(),
            search_refresh_pending: false,
            search_last_input: Instant::now(),
            date_jump_invalid: false,
            composer_invalid_time: false,
            edit_invalid_time: false,
            edit_invalid_date: false,
            pending_note_delete: None,
            pending_appointment_delete: None,
            pending_attachment_delete: None,
            note_edit_dirty: false,
            wiki_dirty: false,
            pending_discard_edit: None,
            discard_edit_from_window: false,
            expanded_previews: HashMap::new(),
            wiki_articles: Vec::new(),
            wiki_query: String::new(),
            wiki_current_id: None,
            wiki_current: None,
            wiki_backlinks: Vec::new(),
            wiki_note_backlinks: Vec::new(),
            wiki_editing: false,
            wiki_edit_title: String::new(),
            wiki_edit_category: String::new(),
            wiki_edit_content: String::new(),
            wiki_edit_updated_at: String::new(),
            wiki_pending_new_title: None,
            wiki_edit_font: "Segoe UI".to_string(),
            wiki_edit_size: 14.0,
            wiki_show_symbol_popup: false,
            wiki_attachments: Vec::new(),
            wiki_texture_cache: HashMap::new(),
            last_sync_check: Instant::now(),
            status_message: None,
            current_author,
            calendar_month: (today.year(), today.month()),
            day_appointments: Vec::new(),
            month_appointments: Vec::new(),
            appointment_draft: None,
            show_editor_window: false,
            editor_window_target: None,
            editor_window_maximized: false,
            update_checking: false,
            update_receiver: None,
            update_result: None,
            show_update_dialog: false,
            update_downloading: false,
            update_dl_receiver: None,
            update_dl_progress: None,
            update_dl_error: None,
            update_dl_dest: None,
            pending_update_setup: None,
            update_dismissed: false,

            chat_state: ChatState::default(),
            chat_client: None,
            chat_discovery_rx: None,
            chat_server: None,

            terminal: None,
            terminal_last_spawn_fail: None,
            terminal_scroll_rest: 0.0,
            mindmap: crate::mindmap::MindmapState::default(),
        };

        // Zuletzt verwendeten Host als Vorschlag im Chat-Verbindungsdialog.
        app.chat_state.host_addr = app.config.chat_last_host.clone();

        let db_path = app.config.db_path.clone();
        app.connect_db(&db_path);
        if app.config.update_check == UpdateCheckMode::Startup {
            app.start_update_check();
        }
        app
    }

    pub(crate) fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = Some((msg.into(), is_error, Instant::now()));
    }

    /// Startet die Release-Prüfung auf GitHub in einem Hintergrund-Thread.
    /// Ein bereits laufender Check wird nicht erneut gestartet.
    fn start_update_check(&mut self) {
        if self.update_checking {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        self.update_checking = true;
        self.update_receiver = Some(receiver);
        self.update_dismissed = false;
        std::thread::spawn(move || {
            let result = update::fetch_latest_release();
            // Ein fehlgeschlagener Send bedeutet, dass die App inzwischen
            // geschlossen wurde — dann interessiert das Ergebnis nicht mehr.
            let _ = sender.send(result);
        });
    }

    /// Nimmt das Ergebnis eines laufenden Update-Checks ab, falls fertig.
    /// Solange der Check läuft, sorgt ein repaint-timer dafür, dass das
    /// Ergebnis auch bei sonst inaktiver Oberfläche bald erscheint.
    fn poll_update_check(&mut self, ctx: &egui::Context) {
        if !self.update_checking {
            return;
        }
        let result = match self.update_receiver.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(500));
                    None
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(UpdateError::Http(
                    "Update-Prüfung wurde unerwartet abgebrochen.".into(),
                ))),
            },
            None => None,
        };
        if let Some(result) = result {
            self.update_checking = false;
            self.update_receiver = None;
            match &result {
                Ok(release) => {
                    if update::is_newer(&release.version, update::CURRENT_VERSION) {
                        self.show_update_dialog = true;
                        self.set_status(
                            format!(
                                "Update verfügbar: Version {} (aktuell: {})",
                                release.version,
                                update::CURRENT_VERSION
                            ),
                            false,
                        );
                        // Neue Version selbstständig herunterladen, sofern das
                        // Release ein Setup-Installationspaket mitliefert.
                        if !self.update_dismissed && release.setup_download_url.is_some() {
                            self.start_update_download(release);
                        }
                    } else {
                        self.set_status(
                            format!(
                                "MindGrid {} ist aktuell (neuestes Release: {}).",
                                update::CURRENT_VERSION,
                                release.version
                            ),
                            false,
                        );
                    }
                }
                Err(UpdateError::Http(msg)) => {
                    self.set_status(format!("Update-Prüfung fehlgeschlagen: {msg}"), true);
                }
                Err(UpdateError::NoRelease) => {}
            }
            self.update_result = Some(result);
        }
    }

    /// Startet den automatischen Download des Setup-Installers für ein neues
    /// Release in einem Hintergrund-Thread.
    fn start_update_download(&mut self, release: &ReleaseInfo) {
        if self.update_downloading {
            return;
        }
        let Some(url) = release.setup_download_url.clone() else {
            return;
        };
        let dest = std::env::temp_dir().join(format!("mindgrid-setup-{}.exe", release.version));
        let (sender, receiver) = std::sync::mpsc::channel();
        self.update_downloading = true;
        self.update_dl_receiver = Some(receiver);
        self.update_dl_progress = Some((0, release.setup_size.unwrap_or(0)));
        self.update_dl_error = None;
        self.update_dl_dest = Some(dest.clone());
        std::thread::spawn(move || {
            // Das Ergebnis wird über das Kanal-Ende (Finished) gemeldet.
            let _ = update::download_file(&url, &dest, sender);
        });
    }

    /// Nimmt Download-Ereignisse ab; startet nach erfolgreichem Download
    /// automatisch den Upgrade-Prozess.
    fn poll_update_download(&mut self, ctx: &egui::Context) {
        if !self.update_downloading {
            return;
        }
        // Erst alle Events einsammeln (beendet die Borrow), dann State ändern.
        let mut events = Vec::new();
        if let Some(receiver) = &self.update_dl_receiver {
            while let Ok(ev) = receiver.try_recv() {
                events.push(ev);
            }
        }
        let mut finished: Option<Result<u64, String>> = None;
        for ev in events {
            match ev {
                update::DownloadEvent::Progress(d, t) => {
                    self.update_dl_progress = Some((d, t));
                    ctx.request_repaint();
                }
                update::DownloadEvent::Finished(res) => finished = Some(res),
            }
        }
        if let Some(res) = finished {
            self.update_downloading = false;
            self.update_dl_receiver = None;
            match res {
                Ok(_) => {
                    if let Some(dest) = self.update_dl_dest.take() {
                        self.pending_update_setup = Some(dest);
                        // Upgrade direkt starten: alle offenen Eingaben werden
                        // beim Beenden über save_all_on_exit gesichert.
                        self.begin_update_install(ctx);
                    }
                }
                Err(e) => {
                    self.set_status(format!("Update-Download fehlgeschlagen: {e}"), true);
                    self.update_dl_error = Some(e);
                }
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Startet das heruntergeladene Setup still und schließt die App; alle
    /// offenen Fenster/Eingaben werden dabei über on_exit -> save_all_on_exit
    /// gespeichert.
    fn begin_update_install(&mut self, ctx: &egui::Context) {
        let Some(setup) = self.pending_update_setup.take() else {
            return;
        };
        match std::process::Command::new(&setup)
            .args([
                "/VERYSILENT",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
                "/SUPPRESSMSGBOXES",
            ])
            .spawn()
        {
            Ok(_) => {
                self.set_status("Update wird installiert – MindGrid wird beendet.", false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.set_status(format!("Setup konnte nicht gestartet werden: {e}"), true);
            }
        }
    }

    /// Speichert die Konfiguration und zeigt Fehler als Statusmeldung,
    /// statt sie still zu verschlucken.
    pub(crate) fn save_config_with_status(&mut self) {
        if let Err(e) = self.config.save() {
            self.set_status(
                format!("Einstellungen konnten nicht gespeichert werden: {e}"),
                true,
            );
        }
    }

    fn connect_db(&mut self, path: &Path) {
        match NoteDb::open(path) {
            Ok(db) => {
                self.db = Some(db);
                self.db_error = None;
                self.refresh_all();
                self.set_status(format!("Verbunden: {}", path.display()), false);
            }
            Err(e) => {
                self.db = None;
                self.db_error = Some(e.clone());
                self.set_status(e, true);
            }
        }
    }

    fn refresh_all(&mut self) {
        let mut first_err: Option<String> = None;
        if let Some(db) = self.db.as_ref() {
            match db.get_notes_for_date(self.selected_date, self.config.sort_newest_first) {
                Ok(notes) => self.day_notes = notes,
                Err(e) => {
                    // Nichts anzeigen statt Notizen des vorherigen Tages
                    // unter dem neuen Datum.
                    self.day_notes.clear();
                    first_err = Some(e);
                }
            }
            match db.get_all_date_counts() {
                Ok(summaries) => self.date_summaries = summaries,
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
            if let Ok(total) = db.total_note_count() {
                self.total_notes = total;
            }
            // „An diesem Tag“: Notizen zum gleichen Monats-/Tagestag aus
            // vergangenen Jahren.
            self.on_this_day = db
                .get_notes_on_this_day(
                    self.selected_date.month(),
                    self.selected_date.day(),
                    self.selected_date.year(),
                )
                .unwrap_or_default();
            // Tag-Cloud nur bei Bedarf neu aufbauen (alle Inhalte zu
            // parsen wäre bei jedem Datumswechsel zu teuer).
            if self.tags_dirty {
                self.tag_cloud = db.get_all_hashtags().unwrap_or_default();
                self.tags_dirty = false;
            }
            self.note_attachments.clear();
            // Bild-Texturen nur für den aktuell sichtbaren Tag vorhalten;
            // sonst wächst der Speicher mit jedem betrachteten Bild.
            self.attachment_textures.clear();
            self.failed_image_attachments.clear();
            // Alle Anhänge in einem Batch-Query laden (statt einem Query pro
            // Notiz), danach nach note_id gruppieren.
            let note_ids: Vec<i64> = self.day_notes.iter().map(|n| n.id).collect();
            match db.get_attachments_for_notes(&note_ids) {
                Ok(rows) => {
                    for (note_id, attachment) in rows {
                        self.note_attachments
                            .entry(note_id)
                            .or_default()
                            .push(attachment);
                    }
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
            let filtering = !self.search_query.trim().is_empty()
                || self.symbol_filter.is_some()
                || self.active_tag.is_some();
            if filtering {
                let result = if let Some(tag) = self.active_tag.clone() {
                    db.get_notes_with_tag(&tag).map(|hits| (hits, false))
                } else {
                    db.search_notes(&self.search_query, self.symbol_filter.as_deref())
                };
                match result {
                    Ok((mut hits, has_more)) => {
                        sort_search_results(&mut hits, self.config.search_sort);
                        self.search_results = hits;
                        if has_more {
                            self.set_status(
                                "Mehr als 200 Treffer — es werden nur die neuesten 200 angezeigt.",
                                false,
                            );
                        }
                    }
                    Err(e) => {
                        // Alte Treffer wären nach einem Fehler irreführend.
                        self.search_results.clear();
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            } else {
                self.search_results.clear();
            }
        }
        // Fehler der Notiz-Refreshes zuletzt melden, damit sie nicht von den
        // nachgelagerten Meldungen (Termine/Wiki) überschrieben werden.
        self.refresh_appointments();
        self.refresh_wiki();
        // Mindmap-Bereich mitaktualisieren, wenn er geöffnet ist (Änderungen
        // von anderen Clients werden so ohne Extra-Intervall übernommen).
        if self.config.show_mindmap && self.mindmap.projects_loaded {
            self.mindmap_reload_projects();
            self.mindmap_reload_nodes();
        }
        if let Some(err) = first_err {
            self.set_status(err, true);
        }
    }

    fn select_date(&mut self, date: NaiveDate) {
        self.selected_date = date;
        self.date_jump_input = date.format("%Y-%m-%d").to_string();
        self.expanded_years.insert(date.year());
        self.expanded_months.insert((date.year(), date.month()));
        self.calendar_month = (date.year(), date.month());
        // Läuft ein Editor-Fenster auf der gerade bearbeiteten Notiz, gehört die
        // Bearbeitung zum Fenster — editing_id darf dann nicht zurückgesetzt
        // werden, sonst ließe sich aus dem Fenster nicht mehr speichern.
        let window_holds_edit = matches!(
            (self.editor_window_target, self.editing_id),
            (Some(EditorWindowTarget::EditNote(window_id)), Some(edit_id)) if window_id == edit_id
        );
        if !window_holds_edit {
            self.editing_id = None;
        }
        self.refresh_all();
    }

    /// Aktualisiert nur die Suchtreffer (Suchtext/Symbolfilter haben sich
    /// geändert) — im Gegensatz zu `refresh_all` ohne Datumszähler, Batch-
    /// Query und ohne das Verwerfen aller Bild-Texturen.
    fn refresh_search_results(&mut self) {
        if let Some(db) = self.db.as_ref() {
            let filtering = !self.search_query.trim().is_empty()
                || self.symbol_filter.is_some()
                || self.active_tag.is_some();
            if filtering {
                let result = if let Some(tag) = self.active_tag.clone() {
                    db.get_notes_with_tag(&tag).map(|hits| (hits, false))
                } else {
                    db.search_notes(&self.search_query, self.symbol_filter.as_deref())
                };
                match result {
                    Ok((mut hits, has_more)) => {
                        sort_search_results(&mut hits, self.config.search_sort);
                        self.search_results = hits;
                        if has_more {
                            self.set_status(
                                "Mehr als 200 Treffer — es werden nur die neuesten 200 angezeigt.",
                                false,
                            );
                        }
                    }
                    Err(e) => {
                        self.search_results.clear();
                        self.set_status(e, true);
                    }
                }
            } else {
                self.search_results.clear();
            }
        }
    }

    /// Lädt die Termine des ausgewählten Tages und des angezeigten Kalendermonats.
    fn refresh_appointments(&mut self) {
        let mut errors: Vec<String> = Vec::new();
        if let Some(db) = self.db.as_ref() {
            match db.get_appointments_for_date(self.selected_date) {
                Ok(list) => self.day_appointments = list,
                Err(e) => errors.push(e),
            }
            let (year, month) = self.calendar_month;
            if let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) {
                let last = month_end(year, month);
                match db.get_appointments_between(first, last) {
                    Ok(list) => self.month_appointments = list,
                    Err(e) => errors.push(e),
                }
            }
        }
        for e in errors {
            self.set_status(e, true);
        }
    }

    /// Blättert im Kalender einen Monat vor oder zurück (delta = ±1).
    fn shift_calendar_month(&mut self, delta: i32) {
        let (mut year, mut month) = self.calendar_month;
        let total = year * 12 + (month as i32 - 1) + delta;
        year = total.div_euclid(12);
        month = (total.rem_euclid(12) + 1) as u32;
        self.calendar_month = (year, month);
        self.refresh_appointments();
    }

    fn save_new_note(&mut self) {
        self.tags_dirty = true;
        let content = self.new_content.trim().to_string();
        if content.is_empty() {
            self.set_status("Bitte einen Notiztext eingeben.", true);
            return;
        }
        let time = match input_parse::parse_time_input(&self.new_time_str) {
            Ok(t) => t,
            Err(e) => {
                self.composer_invalid_time = true;
                self.set_status(e, true);
                return;
            }
        };
        self.composer_invalid_time = false;
        let reminder = match input_parse::parse_reminder_input(&self.new_reminder_str) {
            Ok(r) => r,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        let symbol = self.new_symbol.clone();
        let author = self.current_author.clone();
        let date = self.selected_date;

        let pending = std::mem::take(&mut self.pending_attachments);
        let mut saved = false;
        let mut failures: Vec<String> = Vec::new();
        {
            let Some(db) = self.db.as_mut() else {
                self.pending_attachments = pending;
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return;
            };
            match db.insert_note(
                date,
                time,
                &symbol,
                &content,
                &author,
                &self.new_code_language,
            ) {
                Ok(note_id) => {
                    if let Some(ts) = &reminder {
                        if let Err(e) = db.set_reminder(note_id, Some(ts)) {
                            failures.push(e);
                        }
                    }
                    // Fehlgeschlagene (und nicht versuchte) Anhänge zurück in die
                    // Eingabe legen, damit sie nicht verloren gehen.
                    let mut unsaved: Vec<PendingAttachment> = Vec::new();
                    for attachment in pending {
                        if let Err(e) = db.add_attachment(
                            note_id,
                            &attachment.file_name,
                            attachment.kind,
                            &attachment.data,
                        ) {
                            failures.push(format!("{}: {}", attachment.file_name, e));
                            unsaved.push(attachment);
                        }
                    }
                    if !unsaved.is_empty() {
                        self.pending_attachments = unsaved;
                    }
                    self.new_content.clear();
                    self.new_reminder_str.clear();
                    self.new_time_str = Local::now().format("%H:%M").to_string();
                    saved = true;
                }
                Err(e) => {
                    self.pending_attachments = pending;
                    failures.push(e);
                }
            }
        }
        if saved {
            self.refresh_all();
        }
        match failures.first() {
            Some(e) => {
                let prefix = if saved {
                    "Notiz gespeichert, aber Anhänge fehlen: "
                } else {
                    ""
                };
                self.set_status(format!("{prefix}{e}"), true);
            }
            None if saved => self.set_status("Notiz gespeichert.", false),
            None => {}
        }
    }

    /// Ist die Preview mit dem Schlüssel (kind, id) aufgeklappt?
    fn preview_is_expanded(&self, kind: &str, id: i64) -> bool {
        self.expanded_previews
            .get(&preview_toggle_key(kind, id))
            .copied()
            .unwrap_or(false)
    }

    /// „Mehr anzeigen“/„Weniger anzeigen“-Button unterhalb einer Preview.
    fn render_preview_toggle(&mut self, ui: &mut egui::Ui, p: &ThemePalette, kind: &str, id: i64) {
        let key = preview_toggle_key(kind, id);
        let expanded = self.preview_is_expanded(kind, id);
        ui.add_space(4.0);
        let resp = ui.add(
            egui::Button::new(
                RichText::new(if expanded {
                    "Weniger anzeigen"
                } else {
                    "Mehr anzeigen"
                })
                .size(11.0)
                .color(p.accent_text),
            )
            .fill(Color32::TRANSPARENT)
            .corner_radius(CornerRadius::same(RADIUS_BTN_SMALL))
            .min_size(BTN_MIN_SIZE),
        );
        if resp.clicked() {
            let entry = self.expanded_previews.entry(key).or_insert(false);
            *entry = !*entry;
        }
    }

    /// Todo-Checkboxen in der Markdown-Preview umschalten und die Notiz
    /// direkt speichern (optimistische Sperre wie im Editor).
    fn toggle_note_todos(&mut self, note: &Note, line_indices: &[usize]) {
        self.tags_dirty = true;
        if line_indices.is_empty() {
            return;
        }
        let mut lines: Vec<String> = note.content.lines().map(|l| l.to_string()).collect();
        for &idx in line_indices {
            if let Some(line) = lines.get_mut(idx) {
                // Nur die Checkbox am Zeilenpräfix umschalten (nach
                // trim_start, exakt wie die Preview sie erkennt) — ein
                // "[ ]" mitten im Fließtext darf nicht verändert werden.
                let indent = line.len() - line.trim_start().len();
                let body = &line[indent..];
                let checkbox_pos = if body.starts_with("- [ ] ")
                    || body.starts_with("- [x] ")
                    || body.starts_with("- [X] ")
                {
                    Some(indent + 2)
                } else if body.starts_with("[ ] ")
                    || body.starts_with("[x] ")
                    || body.starts_with("[X] ")
                {
                    Some(indent)
                } else {
                    None
                };
                if let Some(pos) = checkbox_pos {
                    let new_mark = if line[pos..].starts_with("[ ]") {
                        "[x]"
                    } else {
                        "[ ]"
                    };
                    line.replace_range(pos..pos + 3, new_mark);
                }
            }
        }
        let new_content = lines.join("\n");
        if new_content == note.content {
            return;
        }
        let expected = Some(note.updated_at.as_str()).filter(|s| !s.is_empty());
        if let Some(db) = self.db.as_mut() {
            match db.update_note(
                note.id,
                note.note_date,
                note.note_time,
                &note.symbol,
                &new_content,
                &note.code_language,
                expected,
            ) {
                Ok(_) => {
                    self.refresh_all();
                    self.set_status("Aufgabe aktualisiert.", false);
                }
                Err(e) => {
                    self.refresh_all();
                    self.set_status(e, true);
                }
            }
        }
    }

    /// Speichert die laufende Bearbeitung. Gibt true zurück, wenn die Notiz
    /// tatsächlich gespeichert wurde — Aufrufer (z. B. der Verwerfen-Dialog)
    /// müssen ihren Zustand danach konsistent halten können.
    fn save_edited_note(&mut self, id: i64) -> bool {
        self.tags_dirty = true;
        // Schutz gegen auseinandergelaufene Zustände: Das Editor-Fenster darf
        // nur unter der Notiz speichern, die gerade wirklich bearbeitet wird.
        if self.editing_id != Some(id) {
            self.set_status("Bearbeitung dieser Notiz ist nicht mehr aktiv.", true);
            return false;
        }
        let content = self.edit_content.trim().to_string();
        if content.is_empty() {
            self.set_status("Notiztext darf nicht leer sein.", true);
            return false;
        }
        let time = match input_parse::parse_time_input(&self.edit_time_str) {
            Ok(t) => t,
            Err(e) => {
                self.edit_invalid_time = true;
                self.set_status(e, true);
                return false;
            }
        };
        // Ungültige Datumseingabe: Speichern abbrechen statt still umzubuchen.
        let date = match input_parse::parse_date_input(&self.edit_date_str) {
            Ok(d) => d,
            Err(e) => {
                self.edit_invalid_date = true;
                self.set_status(e, true);
                return false;
            }
        };
        self.edit_invalid_time = false;
        self.edit_invalid_date = false;
        let reminder = match input_parse::parse_reminder_input(&self.edit_reminder_str) {
            Ok(r) => r,
            Err(e) => {
                self.set_status(e, true);
                return false;
            }
        };
        let symbol = self.edit_symbol.clone();
        let code_language = self.edit_code_language.clone();
        let expected = Some(self.edit_updated_at.as_str()).filter(|s| !s.is_empty());

        if let Some(db) = self.db.as_mut() {
            match db.update_note(id, date, time, &symbol, &content, &code_language, expected) {
                Ok(_) => {
                    // Erinnerung speichern bzw. entfernen; ein Fehler überschreibt
                    // die Erfolgsmeldung am Ende des Zweigs.
                    let reminder_err = db.set_reminder(id, reminder.as_deref()).err();
                    // Bleibt das Editor-Fenster für diese Notiz offen, läuft die
                    // Bearbeitung dort weiter — editing_id darf dann nicht
                    // zurückgesetzt werden, sonst scheitert jedes weitere
                    // Speichern im Fenster am Guard oben.
                    if self.editor_window_target != Some(EditorWindowTarget::EditNote(id)) {
                        self.editing_id = None;
                    }
                    self.note_edit_dirty = false;
                    // Neue Versionsmarke übernehmen, sonst schlägt die
                    // optimistische Sperre beim nächsten Speichern mit der
                    // veralteten updated_at fehl.
                    if let Some(note) = self
                        .db
                        .as_ref()
                        .and_then(|db| db.get_notes_for_date(date, false).ok())
                        .and_then(|notes| notes.into_iter().find(|n| n.id == id))
                    {
                        self.edit_updated_at = note.updated_at;
                    }
                    if date != self.selected_date {
                        self.select_date(date);
                        self.set_status(
                            format!(
                                "Notiz aktualisiert und auf {} verschoben.",
                                date.format("%d.%m.%Y")
                            ),
                            false,
                        );
                    } else {
                        self.refresh_all();
                        self.set_status("Notiz aktualisiert.", false);
                    }
                    if let Some(e) = reminder_err {
                        self.set_status(
                            format!("Notiz aktualisiert, aber Erinnerung fehlgeschlagen: {e}"),
                            true,
                        );
                    }
                    true
                }
                Err(e) => {
                    self.refresh_all();
                    self.set_status(e, true);
                    false
                }
            }
        } else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            false
        }
    }

    fn delete_note(&mut self, id: i64) {
        self.tags_dirty = true;
        if let Some(db) = self.db.as_mut() {
            match db.delete_note(id) {
                Ok(_) => {
                    if self.editing_id == Some(id) {
                        self.editing_id = None;
                    }
                    self.refresh_all();
                    self.set_status("Notiz gelöscht.", false);
                }
                Err(e) => {
                    if self.editing_id == Some(id) {
                        self.editing_id = None;
                    }
                    self.refresh_all();
                    self.set_status(e, true);
                }
            }
        }
    }

    fn delete_all_notes_for_date(&mut self, date: NaiveDate) {
        self.tags_dirty = true;
        self.pending_day_delete = None;
        if let Some(db) = self.db.as_mut() {
            match db.delete_notes_for_date(date) {
                Ok(count) => {
                    if self.selected_date == date {
                        self.editing_id = None;
                    }
                    self.refresh_all();
                    self.set_status(
                        format!(
                            "{count} Notiz(en) vom {} gelöscht.",
                            date.format("%d.%m.%Y")
                        ),
                        false,
                    );
                }
                Err(e) => self.set_status(e, true),
            }
        }
    }

    /// Legt einen neuen Termin für das übergebene Datum im Editor-Fenster an.
    fn open_new_appointment(&mut self, date: NaiveDate) {
        self.appointment_draft = Some(AppointmentDraft {
            id: None,
            date_str: date.format("%Y-%m-%d").to_string(),
            start_str: "09:00".to_string(),
            end_str: String::new(),
            title: String::new(),
            details: String::new(),
            updated_at: String::new(),
        });
    }

    /// Öffnet den Termin-Editor mit den Daten eines bestehenden Termins.
    fn open_edit_appointment(&mut self, appointment: &Appointment) {
        self.appointment_draft = Some(AppointmentDraft {
            id: Some(appointment.id),
            date_str: appointment.appt_date.format("%Y-%m-%d").to_string(),
            start_str: appointment.start_time.format("%H:%M").to_string(),
            end_str: appointment
                .end_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_default(),
            title: appointment.title.clone(),
            details: appointment.details.clone(),
            updated_at: appointment.updated_at.clone(),
        });
    }

    /// Speichert den Termin aus dem Editor-Fenster (neu oder aktualisiert).
    fn save_appointment_draft(&mut self) {
        let Some(draft) = self.appointment_draft.clone() else {
            return;
        };
        let title = draft.title.trim().to_string();
        if title.is_empty() {
            self.set_status("Bitte einen Termin-Titel eingeben.", true);
            return;
        }
        let date = match input_parse::parse_date_input(&draft.date_str) {
            Ok(d) => d,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        let start = match input_parse::parse_time_input(&draft.start_str) {
            Ok(t) => t,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        let end = match input_parse::parse_optional_time(&draft.end_str) {
            Ok(t) => t,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        if let Some(end) = end {
            if end <= start {
                self.set_status("Die Endzeit muss nach der Startzeit liegen.", true);
                return;
            }
        }
        let details = draft.details.clone();
        let was_new = draft.id.is_none();
        if let Some(db) = self.db.as_mut() {
            let result = match draft.id {
                Some(id) => db.update_appointment(
                    id,
                    date,
                    start,
                    end,
                    &title,
                    &details,
                    Some(draft.updated_at.as_str()).filter(|s| !s.is_empty()),
                ),
                None => db
                    .insert_appointment(date, start, end, &title, &details)
                    .map(|_| ()),
            };
            match result {
                Ok(_) => {
                    self.appointment_draft = None;
                    if date == self.selected_date {
                        self.select_date(date);
                    } else {
                        self.refresh_all();
                    }
                    self.set_status(
                        if was_new {
                            "Termin gespeichert."
                        } else {
                            "Termin aktualisiert."
                        },
                        false,
                    );
                }
                Err(e) => self.set_status(e, true),
            }
        }
    }

    fn delete_appointment(&mut self, id: i64) {
        if let Some(db) = self.db.as_mut() {
            match db.delete_appointment(id) {
                Ok(_) => {
                    self.refresh_all();
                    self.set_status("Termin gelöscht.", false);
                }
                Err(e) => {
                    self.refresh_all();
                    self.set_status(e, true);
                }
            }
        }
    }

    /// Öffnet das frei vergrößerbare Notiz-Editor-Fenster.
    fn open_editor_window(&mut self, target: EditorWindowTarget) {
        // Erinnerung der betroffenen Notiz nachladen, damit Fenster und
        // Inline-Bearbeitung denselben Stand zeigen.
        if let EditorWindowTarget::EditNote(id) = &target {
            self.edit_reminder_str = self
                .db
                .as_ref()
                .and_then(|db| db.get_reminder(*id).ok().flatten())
                .unwrap_or_default();
        }
        self.editor_window_target = Some(target);
        self.show_editor_window = true;
        self.editor_window_maximized = false;
    }

    // ---------- Wissensdatenbank (Wiki) ----------

    /// Lädt die Artikelliste (gefiltert nach dem Suchbegriff) und den aktuell
    /// geöffneten Artikel inklusive Backlinks neu.
    fn refresh_wiki(&mut self) {
        let Some(db) = self.db.as_ref() else {
            self.wiki_articles.clear();
            self.wiki_current = None;
            self.wiki_backlinks.clear();
            self.wiki_note_backlinks.clear();
            self.wiki_attachments.clear();
            self.wiki_texture_cache.clear();
            return;
        };
        let list = db.search_articles(&self.wiki_query);

        let mut deferred_err: Option<String> = None;
        match list {
            Ok(l) => self.wiki_articles = l,
            Err(e) => deferred_err = Some(e),
        }
        if let Some(id) = self.wiki_current_id {
            match db.get_article(id) {
                Ok(article) => {
                    // DB-Fehler nicht still als leere Listen erscheinen
                    // lassen — als Statusmeldung melden.
                    match db.get_backlinks(&article.title) {
                        Ok(links) => self.wiki_backlinks = links,
                        Err(e) => deferred_err = Some(e),
                    }
                    match db.get_notes_linking_to(&article.title) {
                        Ok(notes) => self.wiki_note_backlinks = notes,
                        Err(e) => deferred_err = Some(e),
                    }
                    match db.get_attachments_for_article(id) {
                        Ok(attachments) => self.wiki_attachments = attachments,
                        Err(e) => deferred_err = Some(e),
                    }
                    // Textur-Cache auf die Bilder des aktuellen Artikels
                    // begrenzen, damit er nicht unbegrenzt wächst (analog
                    // zum Leeren der Notiz-Texturen in refresh_all).
                    let referenced: HashSet<i64> = extract_attachment_ids(&article.content)
                        .into_iter()
                        .collect();
                    self.wiki_texture_cache
                        .retain(|att_id, _| referenced.contains(att_id));
                    self.wiki_current = Some(article);
                }
                Err(e) => {
                    // Nur zurücksetzen, wenn der Artikel wirklich gelöscht
                    // wurde — ein temporärer DB-Fehler (z. B. Netzlaufwerk)
                    // darf einen laufenden Wiki-Edit nicht verwerfen.
                    let deleted = db
                        .get_article_summaries()
                        .map(|l| !l.iter().any(|a| a.id == id))
                        .unwrap_or(false);
                    if deleted {
                        self.wiki_current_id = None;
                        self.wiki_current = None;
                        self.wiki_backlinks.clear();
                        self.wiki_note_backlinks.clear();
                        self.wiki_texture_cache.clear();
                        self.wiki_editing = false;
                    } else {
                        deferred_err = Some(e);
                    }
                }
            }
        } else {
            self.wiki_current = None;
            self.wiki_backlinks.clear();
            self.wiki_note_backlinks.clear();
            self.wiki_attachments.clear();
            self.wiki_texture_cache.clear();
        }
        if let Some(e) = deferred_err {
            self.set_status(e, true);
        }
    }

    /// Öffnet einen Artikel per ID.
    fn wiki_open(&mut self, id: i64) {
        self.wiki_current_id = Some(id);
        self.wiki_editing = false;
        self.wiki_pending_new_title = None;
        self.refresh_wiki();
        // Nur übernehmen, wenn wirklich der angeforderte Artikel geladen
        // wurde: Bei einem Ladefehler steht in wiki_current noch der
        // Vorgänger-Artikel — dessen Felder dürfen nicht unter der neuen
        // ID in die Editor-Felder wandern.
        if let Some(article) = &self.wiki_current {
            if article.id == id {
                self.wiki_edit_title = article.title.clone();
                self.wiki_edit_category = article.category.clone();
                self.wiki_edit_content = article.content.clone();
                self.wiki_edit_updated_at = article.updated_at.clone();
            }
        }
    }

    /// Beginnt einen neuen Artikel, optional mit vorbelegtem Titel (per Wikilink).
    fn wiki_start_new(&mut self, title: Option<String>) {
        self.wiki_current_id = None;
        self.wiki_current = None;
        self.wiki_dirty = false;
        self.wiki_backlinks.clear();
        self.wiki_note_backlinks.clear();
        self.wiki_attachments.clear();
        self.wiki_texture_cache.clear();
        self.wiki_show_symbol_popup = false;
        self.wiki_editing = true;
        self.wiki_edit_title = title.clone().unwrap_or_default();
        self.wiki_edit_category = String::new();
        self.wiki_edit_content = String::new();
        self.wiki_edit_updated_at = String::new();
        self.wiki_pending_new_title = title;
    }

    /// Öffnet den Bearbeiten-Modus für den aktuellen Artikel.
    fn wiki_begin_edit(&mut self) {
        let Some(article) = &self.wiki_current else {
            return;
        };
        self.wiki_editing = true;
        self.wiki_dirty = false;
        self.wiki_edit_title = article.title.clone();
        self.wiki_edit_category = article.category.clone();
        self.wiki_edit_content = article.content.clone();
        self.wiki_edit_updated_at = article.updated_at.clone();
        self.wiki_pending_new_title = None;
    }

    fn wiki_cancel_edit(&mut self) {
        self.wiki_editing = false;
        self.wiki_pending_new_title = None;
        // Felder aus dem geladenen Artikel wiederherstellen.
        if let Some(article) = &self.wiki_current {
            self.wiki_edit_title = article.title.clone();
            self.wiki_edit_category = article.category.clone();
            self.wiki_edit_content = article.content.clone();
            self.wiki_edit_updated_at = article.updated_at.clone();
        }
    }

    /// Speichert den Artikel (neu oder aktualisiert, mit optimistischer Sperre).
    fn wiki_save(&mut self) {
        let title = self.wiki_edit_title.trim().to_string();
        if title.is_empty() {
            self.set_status("Bitte einen Artikeltitel eingeben.", true);
            return;
        }
        let content = self.wiki_edit_content.clone();
        let category = self.wiki_edit_category.trim().to_string();
        let was_new = self.wiki_current_id.is_none();
        let Some(db) = self.db.as_mut() else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        };
        let result = match self.wiki_current_id {
            Some(id) => db
                .update_article(
                    id,
                    &title,
                    &content,
                    &category,
                    Some(self.wiki_edit_updated_at.as_str()).filter(|s| !s.is_empty()),
                )
                .map(|_| id),
            None => db.insert_article(&title, &content, &category),
        };
        match result {
            Ok(id) => {
                // Anhänge, die nicht mehr im Inhalt referenziert sind, entfernen.
                let refs = extract_attachment_ids(&content);
                let cleanup_err = db.delete_unreferenced_article_attachments(id, &refs).err();
                self.wiki_editing = false;
                self.wiki_dirty = false;
                self.wiki_pending_new_title = None;
                self.wiki_current_id = Some(id);
                self.refresh_all();
                match cleanup_err {
                    Some(e) => self.set_status(
                        format!(
                            "Artikel gespeichert, aber unreferenzierte Anhänge konnten nicht aufgeräumt werden: {e}"
                        ),
                        true,
                    ),
                    None => self.set_status(
                        if was_new {
                            "Artikel erstellt."
                        } else {
                            "Artikel gespeichert."
                        },
                        false,
                    ),
                }
            }
            Err(e) => self.set_status(e, true),
        }
    }

    fn wiki_delete_current(&mut self, id: i64) {
        if let Some(db) = self.db.as_mut() {
            match db.delete_article(id) {
                Ok(_) => {
                    // Nur zurücksetzen, wenn genau der offene Artikel gelöscht
                    // wurde — sonst würde ein Löschvorgang aus der Liste die
                    // gerade geöffnete Ansicht verwerfen.
                    if self.wiki_current_id == Some(id) {
                        self.wiki_current_id = None;
                        self.wiki_editing = false;
                    }
                    self.refresh_all();
                    self.set_status("Artikel gelöscht.", false);
                }
                Err(e) => {
                    self.refresh_all();
                    self.set_status(e, true);
                }
            }
        }
    }

    /// Folgt einem Wikilink: existierenden Artikel öffnen oder neu anlegen.
    fn wiki_navigate(&mut self, link: &str) {
        let title = link.trim();
        if title.is_empty() {
            return;
        }
        let Some(db) = self.db.as_ref() else {
            return;
        };
        match db.get_article_by_title(title) {
            Ok(Some(article)) => self.wiki_open(article.id),
            Ok(None) => {
                self.wiki_start_new(Some(title.to_string()));
                self.set_status(
                    format!("Artikel „{title}“ existiert noch nicht — hier anlegen."),
                    false,
                );
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Befüllt den Bearbeitungs-Zustand mit den Daten einer bestehenden Notiz.
    fn begin_note_edit(&mut self, note: &Note) {
        self.editing_id = Some(note.id);
        self.note_edit_dirty = false;
        self.edit_invalid_time = false;
        self.edit_invalid_date = false;
        self.edit_date_str = note.note_date.format("%Y-%m-%d").to_string();
        self.edit_time_str = note.note_time.format("%H:%M").to_string();
        self.edit_symbol = note.symbol.clone();
        self.edit_content = note.content.clone();
        self.edit_code_language = note.code_language.clone();
        self.edit_updated_at = note.updated_at.clone();
        self.edit_reminder_str = self
            .db
            .as_ref()
            .and_then(|db| db.get_reminder(note.id).ok().flatten())
            .unwrap_or_default();
        // Läuft bereits ein Editor-Fenster für eine Notiz, wandert es mit zur
        // neu gewählten Notiz — sonst speichert das Fenster unter der alten
        // Target-ID und überschreibt die falsche Notiz.
        if matches!(
            self.editor_window_target,
            Some(EditorWindowTarget::EditNote(_))
        ) {
            self.editor_window_target = Some(EditorWindowTarget::EditNote(note.id));
        }
    }

    /// Sichert beim Beenden der App alle noch offenen Eingaben: eine angefangene
    /// neue Notiz, eine laufende Notiz-Bearbeitung und einen offenen Termin-Entwurf.
    fn save_all_on_exit(&mut self) {
        self.save_composer_on_exit();
        self.save_editing_note_on_exit();
        self.save_appointment_draft_on_exit();
        let _ = self.config.save();
    }

    fn save_composer_on_exit(&mut self) {
        let content = self.new_content.trim().to_string();
        if content.is_empty() {
            return;
        }
        let time = input_parse::parse_time_input(&self.new_time_str)
            .unwrap_or_else(|_| Local::now().time());
        let symbol = self.new_symbol.clone();
        let code_language = self.new_code_language.clone();
        let author = self.current_author.clone();
        let date = self.selected_date;
        let pending = std::mem::take(&mut self.pending_attachments);
        let mut failures: Vec<String> = Vec::new();
        let mut saved = false;
        let mut insert_err: Option<String> = None;
        if let Some(db) = self.db.as_mut() {
            match db.insert_note(date, time, &symbol, &content, &author, &code_language) {
                Ok(note_id) => {
                    // Anhang-Fehler nicht still verschlucken.
                    for attachment in &pending {
                        if let Err(e) = db.add_attachment(
                            note_id,
                            &attachment.file_name,
                            attachment.kind,
                            &attachment.data,
                        ) {
                            failures.push(format!("{}: {}", attachment.file_name, e));
                        }
                    }
                    saved = true;
                }
                Err(e) => insert_err = Some(e),
            }
        }
        if saved {
            self.new_content.clear();
            if !failures.is_empty() {
                self.set_status(
                    format!(
                        "Notiz gespeichert, aber Anhänge fehlen: {}",
                        failures.join("; ")
                    ),
                    true,
                );
            }
        } else {
            // Beim Beenden ist keine Meldung mehr darstellbar; die Inhalte
            // landen stattdessen in einer Wiederherstellungsdatei (wie beim
            // Notiz-Editor), damit nichts still verloren geht.
            let reason =
                insert_err.unwrap_or_else(|| "Keine Datenbankverbindung aktiv".to_string());
            Self::write_recovery_copy(date, time, &symbol, &content, &code_language, &reason);
            self.pending_attachments = pending;
        }
    }

    fn save_editing_note_on_exit(&mut self) {
        let Some(id) = self.editing_id else {
            return;
        };
        let content = self.edit_content.trim().to_string();
        if content.is_empty() {
            self.editing_id = None;
            return;
        }
        let time = input_parse::parse_time_input(&self.edit_time_str)
            .unwrap_or_else(|_| Local::now().time());
        let symbol = self.edit_symbol.clone();
        let code_language = self.edit_code_language.clone();
        let expected = Some(self.edit_updated_at.as_str()).filter(|s| !s.is_empty());
        if let Some(db) = self.db.as_mut() {
            // Ungültige Datumseingabe: Notiz bleibt auf ihrem bisherigen Tag
            // statt still auf den angezeigten Tag verschoben zu werden.
            let date = match input_parse::parse_date_input(&self.edit_date_str) {
                Ok(d) => Some(d),
                Err(_) => db.get_note_date(id).unwrap_or(None),
            };
            if let Some(date) = date {
                let result =
                    db.update_note(id, date, time, &symbol, &content, &code_language, expected);
                if let Err(e) = result {
                    // Beim Beenden ist keine Meldung mehr darstellbar; die
                    // Inhalte landen stattdessen in einer Wiederherstellungsdatei.
                    Self::write_recovery_copy(date, time, &symbol, &content, &code_language, &e);
                }
            } else {
                let fallback_date = Local::now().date_naive();
                Self::write_recovery_copy(
                    fallback_date,
                    time,
                    &symbol,
                    &content,
                    &code_language,
                    "Datum konnte nicht ermittelt werden",
                );
            }
        }
        self.editing_id = None;
    }

    /// Schreibt nicht speicherbare Inhalte beim Beenden als Markdown-Datei
    /// (im Importformat der App) in den App-Datenordner, damit nichts still
    /// verloren geht.
    fn write_recovery_copy(
        date: NaiveDate,
        time: NaiveTime,
        symbol: &str,
        content: &str,
        code_language: &str,
        reason: &str,
    ) {
        let dir = crate::config::app_data_dir().join("recovered_notes");
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let stamp = Local::now().format("%Y%m%d-%H%M%S%.3f");
        // Format exakt wie export_day_to_markdown, damit die Datei über den
        // Markdown-Import zurückgelesen werden kann.
        let mut out = String::new();
        out.push_str(&format!("# {}\n\n", date.format("%Y-%m-%d")));
        out.push_str(&format!("## {} {}\n\n", time.format("%H:%M"), symbol));
        if !code_language.is_empty() {
            out.push_str(&format!("```{}\n", code_language));
            out.push_str(content.trim_end());
            out.push_str("\n```\n");
        } else {
            out.push_str(content.trim_end());
            out.push('\n');
        }
        out.push_str(&format!("\n<!-- Wiederhergestellt: {reason} -->\n"));
        let _ = fs::write(dir.join(format!("wiederhergestellt-{stamp}.md")), out);
    }

    fn save_appointment_draft_on_exit(&mut self) {
        let Some(draft) = self.appointment_draft.clone() else {
            return;
        };
        self.appointment_draft = None;
        let title = draft.title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Ok(date) = input_parse::parse_date_input(&draft.date_str) else {
            return;
        };
        // Leere/ungültige Startzeit: beim Beenden auf die aktuelle Zeit
        // zurückfallen statt den Entwurf zu verwerfen.
        let start =
            input_parse::parse_time_input(&draft.start_str).unwrap_or_else(|_| Local::now().time());
        let end = input_parse::parse_optional_time(&draft.end_str)
            .ok()
            .flatten()
            .filter(|end| *end > start);
        let details = draft.details.clone();
        if let Some(db) = self.db.as_mut() {
            match draft.id {
                Some(id) => {
                    let _ = db.update_appointment(
                        id,
                        date,
                        start,
                        end,
                        &title,
                        &details,
                        Some(draft.updated_at.as_str()).filter(|s| !s.is_empty()),
                    );
                }
                None => {
                    let _ = db.insert_appointment(date, start, end, &title, &details);
                }
            }
        }
    }

    /// Liest Text aus der System-Zwischenablage (leer gilt als keiner).
    fn read_clipboard_text(&self) -> Option<String> {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        clipboard
            .get_text()
            .ok()
            .filter(|text| !text.trim().is_empty())
    }

    /// Liest ein Bild aus der System-Zwischenablage und kodiert es als PNG
    /// für die Speicherung als Anhang.
    fn read_clipboard_image(&self) -> Option<(String, Vec<u8>)> {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        let img = clipboard.get_image().ok()?;
        let raw = img.bytes.into_owned();
        let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, raw)?;
        let png = image::DynamicImage::ImageRgba8(rgba);
        let mut png_bytes = Vec::new();
        png.write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
        let name = format!("Zwischenablage_{}.png", Local::now().format("%H%M%S"));
        Some((name, png_bytes))
    }

    /// Fügt Text aus der Zwischenablage in den gewählten Editor ein.
    fn paste_clipboard_text(&mut self, target: PasteTarget) {
        if let Some(text) = self.read_clipboard_text() {
            let content = match target {
                PasteTarget::Composer => &mut self.new_content,
                PasteTarget::Edit => &mut self.edit_content,
            };
            if !content.is_empty() && !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&text);
            self.set_status("Text aus der Zwischenablage eingefügt.", false);
        } else if let Some((name, png)) = self.read_clipboard_image() {
            // Im Bearbeiten-Kontext den Anhang sofort an der Notiz speichern:
            // pending_attachments wird nur beim Speichern einer NEUEN Notiz
            // (Composer) verrechnet — dort geparkte Bilder würden an der
            // nächsten fremden Notiz hängen oder verloren gehen.
            if target == PasteTarget::Edit {
                match self.editing_id {
                    Some(editing_id) => {
                        let result = self.db.as_mut().map(|db| {
                            db.add_attachment(editing_id, &name, AttachmentKind::Image, &png)
                        });
                        match result {
                            Some(Ok(_)) => {
                                self.refresh_all();
                                self.set_status(
                                    "Bild aus der Zwischenablage als Anhang gespeichert.",
                                    false,
                                );
                            }
                            Some(Err(e)) => {
                                self.set_status(
                                    format!("Bild konnte nicht gespeichert werden: {e}"),
                                    true,
                                );
                            }
                            None => {
                                self.set_status("Keine Datenbankverbindung aktiv.", true);
                            }
                        }
                    }
                    None => {
                        self.set_status(
                            "Keine Notiz in Bearbeitung — Bild konnte nicht angehängt werden.",
                            true,
                        );
                    }
                }
            } else {
                self.pending_attachments.push(PendingAttachment {
                    file_name: name,
                    kind: AttachmentKind::Image,
                    data: png,
                });
                self.set_status("Bild aus der Zwischenablage als Anhang eingefügt.", false);
            }
        } else {
            self.set_status(
                "Zwischenablage enthält keinen verwertbaren Text oder kein Bild.",
                true,
            );
        }
    }

    /// Liest Dateien über den Systemdialog und legt sie direkt bei einer
    /// gespeicherten Notiz ab.
    fn handle_add_attachments_to_note(&mut self, note_id: i64) {
        let Some(paths) = rfd::FileDialog::new().pick_files() else {
            return;
        };
        let mut added = 0usize;
        let mut failures: Vec<String> = Vec::new();
        {
            let Some(db) = self.db.as_mut() else {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return;
            };
            for path in &paths {
                let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                match fs::read(path) {
                    Ok(data) => {
                        let kind = AttachmentKind::from_file_name(file_name);
                        match db.add_attachment(note_id, file_name, kind, &data) {
                            Ok(_) => added += 1,
                            Err(e) => failures.push(format!("{file_name}: {e}")),
                        }
                    }
                    Err(e) => {
                        failures.push(format!("{file_name} konnte nicht gelesen werden: {e}"));
                    }
                }
            }
        }
        if added > 0 {
            self.refresh_all();
            self.set_status(format!("{added} Anhang/Anhänge hinzugefügt."), false);
        }
        if !failures.is_empty() {
            self.set_status(failures.join("; "), true);
        }
    }

    /// Legt Dateien aus dem Systemdialog als ausstehende Anhänge des
    /// Composer-Editors ab (werden beim Speichern mitgespeichert).
    fn handle_add_pending_attachments(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().pick_files() {
            for path in &paths {
                let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                match fs::read(path) {
                    Ok(data) => {
                        self.pending_attachments.push(PendingAttachment {
                            file_name: file_name.to_string(),
                            kind: AttachmentKind::from_file_name(file_name),
                            data,
                        });
                    }
                    Err(e) => {
                        self.set_status(
                            format!("{file_name} konnte nicht gelesen werden: {e}"),
                            true,
                        );
                    }
                }
            }
        }
    }

    fn find_attachment(&self, attachment_id: i64) -> Option<Attachment> {
        self.note_attachments
            .values()
            .flatten()
            .find(|a| a.id == attachment_id)
            .cloned()
    }

    fn open_attachment(&mut self, attachment_id: i64) {
        let Some(att) = self.find_attachment(attachment_id) else {
            return;
        };
        let data_result = self.db.as_ref().map(|db| db.get_attachment_data(att.id));
        let Some(Ok(data)) = data_result else {
            if data_result.is_none() {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
            } else if let Some(Err(e)) = data_result {
                self.set_status(e, true);
            }
            return;
        };
        match open_bytes_externally(&att.file_name, &data) {
            Ok(_) => self.set_status(format!("Anhang geöffnet: {}", att.file_name), false),
            Err(e) => self.set_status(e, true),
        }
    }

    fn delete_attachment(&mut self, attachment_id: i64) {
        if let Some(db) = self.db.as_mut() {
            match db.delete_attachment(attachment_id) {
                Ok(_) => {
                    self.attachment_textures.remove(&attachment_id);
                    self.refresh_all();
                    self.set_status("Anhang gelöscht.", false);
                }
                Err(e) => self.set_status(e, true),
            }
        }
    }

    /// Nimmt Ergebnisse der Hintergrund-Bild-Dekodierung entgegen und lädt
    /// die Texturen erst hier auf dem UI-Thread hoch.
    fn poll_image_decodes(&mut self, ctx: &egui::Context) {
        if self.background_decodes.is_empty() {
            return;
        }
        let mut pending: Vec<BackgroundDecodeJob> = Vec::new();
        for job in self.background_decodes.drain(..) {
            match job.receiver.try_recv() {
                Ok(Some(image)) => {
                    let texture_name = if job.is_wiki {
                        format!("wiki-att-{}", job.attachment_id)
                    } else {
                        format!("attachment_{}_{}", job.attachment_id, job.file_name)
                    };
                    let texture =
                        ctx.load_texture(texture_name, image, egui::TextureOptions::LINEAR);
                    if job.is_wiki {
                        self.wiki_texture_cache.insert(job.attachment_id, texture);
                    } else {
                        self.attachment_textures.insert(job.attachment_id, texture);
                    }
                }
                Ok(None) => {
                    // Dekodierung fehlgeschlagen: nicht in jedem Frame
                    // erneut versuchen.
                    self.failed_image_attachments.insert(job.attachment_id);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(job),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Thread abgestürzt oder ohne Ergebnis beendet: ebenfalls
                    // als fehlgeschlagen markieren.
                    self.failed_image_attachments.insert(job.attachment_id);
                }
            }
        }
        self.background_decodes = pending;
        if !self.background_decodes.is_empty() {
            // Weitere Frames nur anfordern, solange Dekodierungen laufen.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn render_day_delete_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some((date, count)) = self.pending_day_delete else {
            return;
        };

        let mut confirm = false;
        let mut cancel = false;

        let modal_resp = egui::Modal::new(egui::Id::new("day_delete_confirm")).show(ctx, |ui| {
            ui.set_width(390.0);
            ui.horizontal(|ui| {
                Frame::new()
                    .fill(p.danger_soft)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        draw_ui_icon(ui, 24.0, UiIcon::Delete, Some(p.danger));
                    });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Notizen löschen")
                            .strong()
                            .size(17.0)
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(date.format("%d.%m.%Y").to_string())
                            .size(12.5)
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!(
                    "Sollen alle {count} Notiz(en) vom {} wirklich gelöscht werden? \
                     Dies kann nicht rückgängig gemacht werden.",
                    date.format("%d.%m.%Y")
                ))
                .color(p.text_primary),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if danger_icon_button(ui, p, UiIcon::Delete, 17.5, "Endgültig löschen").clicked()
                {
                    confirm = true;
                }
                if ui
                    .add(
                        egui::Button::new("Abbrechen")
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    cancel = true;
                }
            });
        });

        if confirm {
            self.delete_all_notes_for_date(date);
        } else if cancel || modal_resp.should_close() {
            self.pending_day_delete = None;
        }
    }

    /// Globale Tastaturkürzel: Strg+F (Suche fokussieren), F5 (Aktualisieren).
    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        // Nicht eingreifen, solange ein Bestätigungs- oder Einstellungsdialog offen ist.
        let modal_open = self.pending_day_delete.is_some()
            || self.pending_wiki_delete.is_some()
            || self.pending_note_delete.is_some()
            || self.pending_appointment_delete.is_some()
            || self.pending_attachment_delete.is_some()
            || self.pending_discard_edit.is_some()
            || self.show_settings
            || self.show_help
            || self.backup_restore_path.is_some()
            || self.show_update_dialog;
        if modal_open {
            return;
        }

        let (ctrl_f, ctrl_k, f5, esc) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(egui::Key::F),
                i.modifiers.ctrl && i.key_pressed(egui::Key::K),
                i.key_pressed(egui::Key::F5),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if ctrl_k && !self.config.show_terminal {
            // Im Terminal gehört Strg+K der Shell (Steuerzeichen).
            self.command_palette.toggle();
        }
        if self.command_palette.is_open() {
            // Die Palette hat Tastaturfokus: Esc/Enter/Pfeiltasten
            // verarbeitet sie selbst — andere globale Kürzel sollen
            // nicht mitfeuern (z. B. Esc = Bearbeitung verwerfen).
            return;
        }
        if esc && self.editing_id.is_some() {
            // Esc bricht den Inline-Editor ab (mit Bestätigung bei Änderungen).
            self.request_discard_note_edit();
        } else if esc && self.wiki_editing {
            self.request_discard_wiki_edit();
        }
        if ctrl_f && !self.config.show_terminal {
            // Im Terminal gehoert Strg+F der Shell (Steuerzeichen), nicht der Suche.
            let id = if self.config.show_wiki {
                egui::Id::new("wiki_search_input")
            } else {
                egui::Id::new("left_search_input")
            };
            ctx.memory_mut(|m| m.request_focus(id));
        }
        if f5 {
            if self.db.is_none() {
                let db_path = self.config.db_path.clone();
                self.connect_db(&db_path);
            } else {
                self.refresh_all();
                self.set_status("Datenbank aktualisiert.", false);
            }
        }
    }

    /// Einträge für die Befehlspalette: Aktionen, neueste Notizen, Wiki-Artikel.
    fn build_palette_items(&self) -> Vec<PaletteItem> {
        let mut items = Vec::new();
        for (id, title, subtitle) in [
            (
                "new_note",
                "Neue Notiz",
                "Editor-Fenster für eine neue Tagesnotiz öffnen",
            ),
            (
                "export_day",
                "Tag exportieren (.md)",
                "Notizen des ausgewählten Tages als Markdown",
            ),
            (
                "export_all",
                "Alle Notizen exportieren (.md)",
                "Gesamte Notizsammlung als Markdown",
            ),
            (
                "export_zip",
                "ZIP-Export",
                "Notizen inkl. Anhänge als ZIP-Archiv",
            ),
            (
                "refresh",
                "Datenbank aktualisieren (F5)",
                "Daten vom Datenträger neu laden",
            ),
            (
                "view_notes",
                "Ansicht: Notizen",
                "Zur täglichen Notizansicht wechseln",
            ),
            (
                "view_calendar",
                "Ansicht: Kalender",
                "Zur Kalenderansicht wechseln",
            ),
            (
                "view_wiki",
                "Ansicht: Wiki",
                "Zur Wissensdatenbank wechseln",
            ),
            (
                "view_mindmap",
                "Ansicht: Mindmap",
                "Zu den Projekt-Mindmaps wechseln",
            ),
            ("view_chat", "Ansicht: Chat", "Zum Team-Chat wechseln"),
            (
                "settings",
                "Einstellungen öffnen",
                "Theme, Datenbank, Sync und Backup",
            ),
            ("help", "Hilfe öffnen", "Tastaturkürzel und Bedienhinweise"),
            (
                "history_deleted",
                "Gelöschte Notizen wiederherstellen",
                "Verlauf gelöschter Notizen öffnen",
            ),
            (
                "graph",
                "Wissensgraph anzeigen",
                "[[Verknüpfungen]] zwischen Wiki-Artikeln und Notizen als Graph",
            ),
            (
                "lansync",
                "LAN-Sync öffnen",
                "Notizen mit einer anderen MindGrid-Instanz im LAN abgleichen",
            ),
            (
                "ollama",
                "KI-Chat öffnen",
                "Zur Chat-Ansicht mit lokalem KI-Modell (Ollama) wechseln",
            ),
        ] {
            items.push(PaletteItem {
                group: PaletteGroup::Action,
                id: id.to_string(),
                title: title.to_string(),
                subtitle: subtitle.to_string(),
            });
        }
        if let Some(db) = self.db.as_ref() {
            if let Ok(entries) = db.get_note_palette_entries(200) {
                for e in entries {
                    items.push(PaletteItem {
                        group: PaletteGroup::Note,
                        id: e.id.to_string(),
                        title: if e.preview.trim().is_empty() {
                            "(leere Notiz)".to_string()
                        } else {
                            e.preview.trim().to_string()
                        },
                        subtitle: format!(
                            "{} {} · {}",
                            e.symbol,
                            e.date.format("%d.%m.%Y"),
                            e.time.format("%H:%M")
                        ),
                    });
                }
            }
            if let Ok(articles) = db.get_article_summaries() {
                for a in articles {
                    items.push(PaletteItem {
                        group: PaletteGroup::Article,
                        id: a.id.to_string(),
                        title: a.title.clone(),
                        subtitle: if a.category.is_empty() {
                            "Wiki-Artikel".to_string()
                        } else {
                            format!("Wiki · {}", a.category)
                        },
                    });
                }
            }
        }
        items
    }

    /// Rendert die Befehlspalette und führt die gewählte Aktion aus.
    fn render_command_palette(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.command_palette.is_open() {
            return;
        }
        let items = self.build_palette_items();
        if let Some(sel) = self.command_palette.show(ctx, &items, p) {
            self.handle_palette_selection(sel);
        }
    }

    fn handle_palette_selection(&mut self, sel: PaletteSelection) {
        match sel.group {
            PaletteGroup::Action => self.run_palette_action(&sel.id),
            PaletteGroup::Note => {
                let Ok(id) = sel.id.parse::<i64>() else {
                    return;
                };
                let note = self
                    .db
                    .as_ref()
                    .and_then(|db| db.get_note(id).ok().flatten());
                match note {
                    Some(note) => {
                        self.select_date(note.note_date);
                        self.begin_note_edit(&note);
                        self.open_editor_window(EditorWindowTarget::EditNote(note.id));
                    }
                    None => self.set_status("Notiz konnte nicht geladen werden.", true),
                }
            }
            PaletteGroup::Article => {
                let Ok(id) = sel.id.parse::<i64>() else {
                    return;
                };
                self.set_main_view(false, true, false, false);
                self.wiki_open(id);
            }
        }
    }

    fn run_palette_action(&mut self, id: &str) {
        match id {
            "new_note" => self.open_editor_window(EditorWindowTarget::Composer),
            "export_day" => self.handle_export_day(),
            "export_all" => self.handle_export_all(),
            "export_zip" => self.handle_export_zip(),
            "refresh" => {
                self.refresh_all();
                self.set_status("Datenbank aktualisiert.", false);
            }
            "view_notes" => self.set_main_view(false, false, false, false),
            "view_calendar" => self.set_main_view(true, false, false, false),
            "view_wiki" => self.set_main_view(false, true, false, false),
            "view_mindmap" => self.set_main_view(false, false, true, false),
            "view_chat" => self.set_main_view(false, false, false, true),
            "settings" => self.show_settings = true,
            "help" => self.show_help = true,
            "history_deleted" => self.open_history_deleted(),
            "graph" => self.open_graph_window(),
            "lansync" => self.open_lansync_window(),
            "ollama" => self.open_ki_view(),
            _ => {}
        }
    }

    /// Schaltet die Hauptansicht um (Kalender/Wiki/Mindmap/Chat; alles
    /// false = Notizansicht) und speichert die Konfiguration.
    fn set_main_view(&mut self, calendar: bool, wiki: bool, mindmap: bool, chat: bool) {
        self.config.show_calendar = calendar;
        self.config.show_wiki = wiki;
        self.config.show_mindmap = mindmap;
        self.config.show_chat = chat;
        self.config.show_ki = false;
        self.config.show_terminal = false;
        self.save_config_with_status();
    }

    /// Wechselt in die KI-Chat-Ansicht (Palette-Aktion).
    fn open_ki_view(&mut self) {
        self.config.show_ki = true;
        self.config.show_calendar = false;
        self.config.show_wiki = false;
        self.config.show_chat = false;
        self.config.show_mindmap = false;
        self.config.show_terminal = false;
        self.save_config_with_status();
    }

    /// Verarbeitet per Drag & Drop auf das Fenster gezogene Dateien:
    /// - Läuft eine Notiz-Bearbeitung (Editor-Fenster oder inline), werden die
    ///   Dateien sofort als Anhang gespeichert.
    /// - Sonst öffnet sich der Composer mit den Dateien als ausstehende
    ///   Anhänge — der Nutzer ergänzt Text und speichert.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        if self.config.show_terminal {
            return; // Im Terminal gehören Datei-Drops der Shell.
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }

        let mut loaded: Vec<PendingAttachment> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for file in &dropped {
            let name = file.name.clone();
            let data = if let Some(path) = &file.path {
                match fs::read(path) {
                    Ok(d) => d,
                    Err(e) => {
                        failures.push(format!("{name} konnte nicht gelesen werden: {e}"));
                        continue;
                    }
                }
            } else if let Some(bytes) = &file.bytes {
                bytes.to_vec()
            } else {
                failures.push(format!("{name}: keine Daten empfangen"));
                continue;
            };
            loaded.push(PendingAttachment {
                kind: AttachmentKind::from_file_name(&name),
                file_name: name,
                data,
            });
        }
        if loaded.is_empty() {
            if !failures.is_empty() {
                self.set_status(failures.join("; "), true);
            }
            return;
        }

        // Bearbeitungsziel: Editor-Fenster hat Vorrang vor Inline-Bearbeitung.
        let edit_target = match self.editor_window_target {
            Some(EditorWindowTarget::EditNote(id)) => Some(id),
            _ => self.editing_id,
        };

        let count = loaded.len();
        if let Some(note_id) = edit_target {
            let mut added = 0usize;
            {
                let Some(db) = self.db.as_mut() else {
                    self.set_status("Keine Datenbankverbindung aktiv.", true);
                    return;
                };
                for att in &loaded {
                    match db.add_attachment(note_id, &att.file_name, att.kind, &att.data) {
                        Ok(_) => added += 1,
                        Err(e) => failures.push(format!("{}: {e}", att.file_name)),
                    }
                }
            }
            if added > 0 {
                self.refresh_all();
                self.set_status(
                    format!("{added} Datei(en) per Drag & Drop angehängt."),
                    false,
                );
            }
        } else {
            for att in loaded {
                self.pending_attachments.push(att);
            }
            self.open_editor_window(EditorWindowTarget::Composer);
            self.set_status(
                format!("{count} Datei(en) als Anhang übernommen — Text ergänzen und speichern."),
                false,
            );
        }
        if !failures.is_empty() {
            self.set_status(failures.join("; "), true);
        }
    }

    /// Hinweis-Overlay, während Dateien über dem Fenster gezogen werden.
    fn render_drop_hint(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if self.config.show_terminal {
            return;
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        egui::Area::new(egui::Id::new("drop_hint"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 24.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.accent)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Dateien loslassen, um sie als Anhang hinzuzufügen")
                                .strong()
                                .color(p.text_on_accent),
                        );
                    });
            });
    }

    /// Vorlage-Auswahl über dem Composer (inline und im Editor-Fenster).
    fn render_template_picker(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        if self.config.note_templates.is_empty() {
            return;
        }
        let names: Vec<String> = self
            .config
            .note_templates
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let mut chosen: Option<usize> = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Vorlage:").size(12.0).color(p.text_muted));
            egui::ComboBox::from_id_salt(ui.id().with("note_template_picker"))
                .selected_text(RichText::new("auswählen …").size(12.0))
                .width(140.0)
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        if ui.selectable_label(false, name).clicked() {
                            chosen = Some(i);
                        }
                    }
                });
        });
        if let Some(i) = chosen {
            self.apply_note_template(i);
        }
    }

    /// Fügt eine Vorlage in den Composer ein; {datum} und {zeit} werden
    /// ersetzt. Bei bereits vorhandenem Text wird angehängt.
    fn apply_note_template(&mut self, index: usize) {
        let Some(tpl) = self.config.note_templates.get(index).cloned() else {
            return;
        };
        let body = tpl
            .body
            .replace(
                "{datum}",
                &self.selected_date.format("%d.%m.%Y").to_string(),
            )
            .replace("{zeit}", &Local::now().format("%H:%M").to_string());
        if self.new_content.is_empty() {
            self.new_content = body;
        } else {
            if !self.new_content.ends_with('\n') {
                self.new_content.push('\n');
            }
            self.new_content.push_str(&body);
        }
        self.set_status(format!("Vorlage „{}“ eingefügt.", tpl.name), false);
    }

    /// Tag-Cloud im linken Panel: häufigste #Hashtags mit Anzahl.
    /// Klick toggelt den Tag-Filter.
    /// Aktiviert/deaktiviert den Tag-Filter. Suchtext und Symbolfilter
    /// werden dabei geleert (die Filter schließen sich gegenseitig aus).
    pub(crate) fn toggle_tag_filter(&mut self, tag: &str) {
        if self.active_tag.as_deref() == Some(tag) {
            self.active_tag = None;
        } else {
            self.active_tag = Some(tag.to_string());
            self.search_query.clear();
            self.symbol_filter = None;
        }
        self.refresh_search_results();
    }

    /// Debounce für die Suche: Erst ~300 ms nach der letzten Eingabe werden
    /// nur die Suchtreffer aktualisiert (statt bei jedem Tastendruck ein
    /// vollständiges `refresh_all` mit Texture-Verwerfen).
    fn run_search_debounce(&mut self, ctx: &egui::Context) {
        if !self.search_refresh_pending {
            return;
        }
        if self.search_last_input.elapsed() >= std::time::Duration::from_millis(300) {
            self.search_refresh_pending = false;
            self.refresh_search_results();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Bestätigungs-Modals für Einzel-Notizen, Termine und Anhänge
    /// (dekonsistent gelöschte Objekte waren vorher ohne Rückfrage weg).
    fn render_delete_confirm_modals(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        // --- Einzelne Notiz ---
        if let Some(pending) = self.pending_note_delete.clone() {
            let mut confirm = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("note_delete_confirm")).show(ctx, |ui| {
                ui.set_width(390.0);
                confirm_modal_header(ui, p, "Notiz löschen", &pending.date_label);
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Diese Notiz wirklich endgültig löschen? Dies kann nicht rückgängig gemacht werden.")
                        .color(p.text_primary),
                );
                if !pending.preview.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("„{}“", pending.preview))
                            .size(12.5)
                            .color(p.text_muted),
                    );
                }
                ui.add_space(16.0);
                confirm_modal_buttons(ui, p, &mut confirm, &mut cancel);
            });
            if confirm {
                let id = pending.id;
                self.pending_note_delete = None;
                self.delete_note(id);
            } else if cancel || modal.should_close() {
                self.pending_note_delete = None;
            }
            return;
        }

        // --- Termin ---
        if let Some(pending) = self.pending_appointment_delete.clone() {
            let mut confirm = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("appointment_delete_confirm"))
                .show(ctx, |ui| {
                    ui.set_width(390.0);
                    confirm_modal_header(ui, p, "Termin löschen", &pending.label);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "Dieser Termin wirklich endgültig löschen? Dies kann nicht rückgängig gemacht werden.",
                        )
                        .color(p.text_primary),
                    );
                    ui.add_space(16.0);
                    confirm_modal_buttons(ui, p, &mut confirm, &mut cancel);
                });
            if confirm {
                let id = pending.id;
                self.pending_appointment_delete = None;
                self.delete_appointment(id);
            } else if cancel || modal.should_close() {
                self.pending_appointment_delete = None;
            }
            return;
        }

        // --- Anhang (Notiz oder Wiki-Artikel) ---
        if let Some(pending) = self.pending_attachment_delete.clone() {
            let mut confirm = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("attachment_delete_confirm"))
                .show(ctx, |ui| {
                    ui.set_width(390.0);
                    confirm_modal_header(ui, p, "Anhang löschen", &pending.file_name);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "Dieser Anhang wirklich endgültig löschen? Dies kann nicht rückgängig gemacht werden.",
                        )
                        .color(p.text_primary),
                    );
                    ui.add_space(16.0);
                    confirm_modal_buttons(ui, p, &mut confirm, &mut cancel);
                });
            if confirm {
                let id = pending.attachment_id;
                let is_wiki = pending.is_wiki;
                self.pending_attachment_delete = None;
                if is_wiki {
                    self.delete_article_attachment(id);
                } else {
                    self.delete_attachment(id);
                }
            } else if cancel || modal.should_close() {
                self.pending_attachment_delete = None;
            }
        }
    }

    /// Abbrechen im Notiz-Inline-Editor: Bei ungespeicherten Änderungen
    /// erst nachfragen, sonst direkt verwerfen.
    fn request_discard_note_edit(&mut self) {
        if self.note_edit_dirty {
            self.pending_discard_edit = Some(DiscardEditTarget::NoteEdit);
        } else {
            self.editing_id = None;
        }
    }

    /// Abbrechen im Wiki-Editor: Bei ungespeicherten Änderungen erst
    /// nachfragen, sonst direkt verwerfen.
    fn request_discard_wiki_edit(&mut self) {
        if self.wiki_dirty {
            self.pending_discard_edit = Some(DiscardEditTarget::WikiEdit);
        } else {
            self.wiki_cancel_edit();
        }
    }

    /// „Änderungen verwerfen?“-Dialog beim Abbrechen eines Editors mit
    /// ungespeicherten Änderungen.
    fn render_discard_edit_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(target) = self.pending_discard_edit else {
            return;
        };
        let mut discard = false;
        let mut save = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("discard_edit_confirm")).show(ctx, |ui| {
            ui.set_width(390.0);
            confirm_modal_header(ui, p, "Änderungen verwerfen?", "Ungespeicherte Änderungen");
            ui.add_space(10.0);
            ui.label(
                RichText::new("Der Editor enthält ungespeicherte Änderungen. Was möchtest du tun?")
                    .color(p.text_primary),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Speichern").strong().color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    save = true;
                }
                if danger_icon_button(ui, p, UiIcon::Delete, 16.0, "Verwerfen").clicked() {
                    discard = true;
                }
                if ui
                    .add(
                        egui::Button::new("Weiter bearbeiten")
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
        if save {
            self.pending_discard_edit = None;
            // Nur bei erfolgreichem Speichern gilt der Dialog als aufgelöst:
            // Schlüge das Speichern fehl und das Editor-Fenster würde trotzdem
            // geschlossen, gingen die Eingaben still verloren.
            let mut saved_ok = true;
            match target {
                DiscardEditTarget::NoteEdit => match self.editing_id {
                    Some(id) => saved_ok = self.save_edited_note(id),
                    None => {
                        // Bearbeitung ist bereits beendet (z. B. nach einem
                        // Datumswechsel) — Speichern ist nicht mehr möglich.
                        // Dialog auflösen, aber das Fenster offen lassen,
                        // damit die Eingaben nicht verloren gehen.
                        saved_ok = false;
                        self.set_status(
                            "Diese Notiz wird nicht mehr bearbeitet — bitte erneut öffnen.",
                            true,
                        );
                    }
                },
                DiscardEditTarget::WikiEdit => {
                    if self.wiki_editing {
                        self.wiki_save();
                    }
                }
            }
            if !saved_ok {
                self.discard_edit_from_window = false;
                return;
            }
        } else if discard {
            self.pending_discard_edit = None;
            match target {
                DiscardEditTarget::NoteEdit => {
                    self.editing_id = None;
                    self.note_edit_dirty = false;
                }
                DiscardEditTarget::WikiEdit => {
                    self.wiki_cancel_edit();
                    self.wiki_dirty = false;
                }
            }
        } else if cancel || modal.should_close() {
            self.pending_discard_edit = None;
            // "Weiter bearbeiten": Fenster offen lassen.
            self.discard_edit_from_window = false;
            return;
        }
        // Wurde der Dialog durch das X des Editor-Fensters ausgelöst, schließt
        // die Auflösung (Speichern oder Verwerfen) auch das Fenster.
        if (save || discard) && self.discard_edit_from_window {
            self.discard_edit_from_window = false;
            self.show_editor_window = false;
            self.editor_window_target = None;
        }
    }

    /// Bestätigungsdialog für das Löschen eines Wiki-Artikels.
    fn render_wiki_delete_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(id) = self.pending_wiki_delete else {
            return;
        };
        let title = self
            .wiki_articles
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.title.clone())
            .or_else(|| {
                self.wiki_current
                    .as_ref()
                    .filter(|a| a.id == id)
                    .map(|a| a.title.clone())
            })
            .unwrap_or_else(|| format!("Artikel #{id}"));

        let mut confirm = false;
        let mut cancel = false;

        let modal_resp = egui::Modal::new(egui::Id::new("wiki_delete_confirm")).show(ctx, |ui| {
            ui.set_width(390.0);
            ui.horizontal(|ui| {
                Frame::new()
                    .fill(p.danger_soft)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        draw_ui_icon(ui, 24.0, UiIcon::Delete, Some(p.danger));
                    });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Artikel löschen")
                            .strong()
                            .size(17.0)
                            .color(p.text_primary),
                    );
                    ui.label(RichText::new(&title).size(12.5).color(p.text_muted));
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!(
                    "Soll der Artikel „{title}“ wirklich gelöscht werden? \
                     Dies kann nicht rückgängig gemacht werden."
                ))
                .color(p.text_primary),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if danger_icon_button(ui, p, UiIcon::Delete, 17.5, "Endgültig löschen").clicked()
                {
                    confirm = true;
                }
                if ui
                    .add(
                        egui::Button::new("Abbrechen")
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    cancel = true;
                }
            });
        });

        if confirm {
            self.pending_wiki_delete = None;
            self.wiki_delete_current(id);
        } else if cancel || modal_resp.should_close() {
            self.pending_wiki_delete = None;
        }
    }

    fn handle_export_day(&mut self) {
        let default_name = format!("MindGrid_{}.md", self.selected_date.format("%Y-%m-%d"));
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name(&default_name)
            .save_file()
        {
            let md = export_day_to_markdown(self.selected_date, &self.day_notes);
            match fs::write(&path, md) {
                Ok(_) => self.set_status(format!("Exportiert: {}", path.display()), false),
                Err(e) => self.set_status(format!("Export fehlgeschlagen: {e}"), true),
            }
        }
    }

    /// Exportiert eine einzelne Notiz als Markdown oder HTML über einen
    /// Speichern-Dialog (Kontextmenü der Notizkarte).
    fn handle_export_single_note(&mut self, note: &Note, format: NoteExportFormat) {
        let (ext, filter, data) = match format {
            NoteExportFormat::Markdown => ("md", "Markdown-Datei", export_note_to_markdown(note)),
            NoteExportFormat::Html => ("html", "HTML-Datei", export_note_to_html(note)),
        };
        let default_name = format!(
            "Notiz_{}_{}.{ext}",
            note.note_date.format("%Y-%m-%d"),
            note.note_time.format("%H%M")
        );
        let Some(path) = rfd::FileDialog::new()
            .add_filter(filter, &[ext])
            .set_file_name(&default_name)
            .save_file()
        else {
            return;
        };
        match fs::write(&path, data) {
            Ok(_) => self.set_status(format!("Exportiert: {}", path.display()), false),
            Err(e) => self.set_status(format!("Export fehlgeschlagen: {e}"), true),
        }
    }

    /// Öffnet das Verlaufs-Fenster für eine Notiz.
    fn open_history_for_note(&mut self, note: &Note) {
        self.history_note = Some(note.clone());
        self.history_revisions = match self.db.as_ref() {
            Some(db) => match db.get_note_revisions(note.id) {
                Ok(revs) => revs,
                Err(e) => {
                    self.set_status(format!("Verlauf konnte nicht geladen werden: {e}"), true);
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        self.history_selected = None;
        self.history_open = true;
    }

    /// Öffnet das Verlaufs-Fenster im Modus „gelöschte Notizen“.
    fn open_history_deleted(&mut self) {
        self.history_note = None;
        self.history_revisions = match self.db.as_ref() {
            Some(db) => match db.get_restorable_deletions() {
                Ok(revs) => revs,
                Err(e) => {
                    self.set_status(
                        format!("Gelöschte Notizen konnten nicht geladen werden: {e}"),
                        true,
                    );
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        self.history_selected = None;
        self.history_open = true;
    }

    /// Stellt eine Revision wieder her und springt zum betroffenen Datum.
    fn restore_history_revision(&mut self, revision_id: i64) {
        self.tags_dirty = true;
        let result = match self.db.as_mut() {
            Some(db) => db.restore_note_revision(revision_id),
            None => {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return;
            }
        };
        match result {
            Ok(note) => {
                self.history_open = false;
                self.select_date(note.note_date);
                self.set_status("Revision wiederhergestellt.", false);
            }
            Err(e) => self.set_status(format!("Wiederherstellen fehlgeschlagen: {e}"), true),
        }
    }

    /// Verlaufs-Fenster: Revisionsliste links, Diff zum aktuellen Stand rechts.
    /// Öffnet das Wissensgraph-Fenster und baut den Graphen aus den
    /// aktuellen Wiki-Artikeln und verlinkten Notizen neu auf.
    fn open_graph_window(&mut self) {
        let Some(db) = self.db.as_ref() else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        };
        match db.get_knowledge_graph_data() {
            Ok((articles, notes)) => {
                let center = egui::pos2(400.0, 300.0);
                self.graph = KnowledgeGraph::build(&articles, &notes, center);
                self.graph_open = true;
                if self.graph.nodes.is_empty() {
                    self.set_status(
                        "Keine verknüpften Inhalte — mit [[Titel]]-Verweisen im Wiki verlinken.",
                        false,
                    );
                }
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Rendert das Wissensgraph-Fenster (Force-directed Graph der
    /// [[Wikilink]]-Verknüpfungen zwischen Artikeln und Notizen).
    fn render_graph_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.graph_open {
            return;
        }
        let mut open = true;
        let mut action = GraphAction::None;
        let node_count = self.graph.nodes.len();
        let edge_count = self.graph.edges.len();
        egui::Window::new(RichText::new("Wissensgraph").strong())
            .open(&mut open)
            .collapsible(false)
            .default_size(egui::vec2(860.0, 560.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{node_count} Knoten · {edge_count} Verknüpfungen"))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                    if ui
                        .add(
                            egui::Button::new("Neu aufbauen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        let center = egui::pos2(400.0, 300.0);
                        if let Some(db) = self.db.as_ref() {
                            match db.get_knowledge_graph_data() {
                                Ok((articles, notes)) => {
                                    self.graph = KnowledgeGraph::build(&articles, &notes, center);
                                }
                                Err(e) => self.set_status(e, true),
                            }
                        }
                    }
                });
                ui.label(
                    crate::knowledgegraph::hint_text()
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.add_space(4.0);
                action = self.graph.render(ui, p);
                ui.add_space(4.0);
                if let Some(info) = self.graph.selected_info() {
                    ui.label(RichText::new(info).size(12.0).color(p.text_primary));
                }
            });
        self.graph_open = open;
        match action {
            GraphAction::OpenArticle(id) => {
                self.graph_open = false;
                // In die Wiki-Ansicht wechseln und den Artikel öffnen.
                self.config.show_wiki = true;
                self.config.show_calendar = false;
                self.config.show_chat = false;
                self.config.show_terminal = false;
                self.config.show_mindmap = false;
                self.save_config_with_status();
                self.wiki_open(id);
            }
            GraphAction::OpenNote(_id, date) => {
                self.graph_open = false;
                self.config.show_wiki = false;
                self.config.show_calendar = false;
                self.config.show_chat = false;
                self.config.show_terminal = false;
                self.config.show_mindmap = false;
                self.save_config_with_status();
                self.select_date(date);
                self.set_status(
                    format!("Zur Notiz vom {} gesprungen.", date.format("%d.%m.%Y")),
                    false,
                );
            }
            GraphAction::None => {}
        }
    }

    /// Öffnet das LAN-Sync-Fenster.
    fn open_lansync_window(&mut self) {
        self.lansync_open = true;
    }

    /// Startet den Host-Modus in einem eigenen Thread (lauscht auf dem Port).
    fn start_lansync_host(&mut self) {
        let port: u16 = match self.lansync_port_str.trim().parse() {
            Ok(p) => p,
            Err(_) => {
                self.set_status("Ungültiger Port (Zahl erwartet).", true);
                return;
            }
        };
        if self.db.is_none() {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        }
        self.stop_lansync_host();
        let (tx, rx) = std::sync::mpsc::channel();
        let shutdown = std::sync::Arc::new(AtomicBool::new(false));
        let db_path = self.config.db_path.clone();
        let instance = self.current_author.clone();
        let thread_shutdown = std::sync::Arc::clone(&shutdown);
        let spawn = std::thread::Builder::new()
            .name("lansync-host".into())
            .spawn(move || crate::lansync::run_host(port, db_path, instance, tx, thread_shutdown));
        match spawn {
            Ok(_) => {
                self.lansync_events = Some(rx);
                self.lansync_shutdown = Some(shutdown);
                self.lansync_busy = true;
                self.lansync_log
                    .push(format!("Host auf Port {port} gestartet."));
            }
            Err(e) => self.set_status(
                format!("Host-Thread konnte nicht gestartet werden: {e}"),
                true,
            ),
        }
    }

    /// Beendet den Host-Modus (Shut down-Signal an den Thread).
    fn stop_lansync_host(&mut self) {
        if let Some(flag) = self.lansync_shutdown.take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.lansync_busy = false;
    }

    /// Startet den Client-Modus: einmaliger Abgleich mit einem Host.
    fn start_lansync_client(&mut self) {
        let addr = self.lansync_addr_str.trim().to_string();
        if addr.is_empty() {
            self.set_status("Bitte Host-Adresse angeben (IP:Port).", true);
            return;
        }
        if self.db.is_none() {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let db_path = self.config.db_path.clone();
        let instance = self.current_author.clone();
        let spawn = std::thread::Builder::new()
            .name("lansync-client".into())
            .spawn(move || crate::lansync::run_client(addr, db_path, instance, tx));
        match spawn {
            Ok(_) => {
                self.lansync_events = Some(rx);
                self.lansync_busy = true;
                self.lansync_log.push("Verbinde …".to_string());
            }
            Err(e) => self.set_status(
                format!("Client-Thread konnte nicht gestartet werden: {e}"),
                true,
            ),
        }
    }

    /// Verarbeitet Ereignisse der Sync-Threads (Log-Zeilen + Abschluss).
    /// Der Host läuft nach einem abgeschlossenen Durchlauf weiter und behält
    /// seinen Receiver; der Client ist nach Finished fertig.
    fn poll_lansync(&mut self) {
        let Some(rx) = self.lansync_events.take() else {
            return;
        };
        let mut logs: Vec<String> = Vec::new();
        let mut finished: Option<(usize, Option<String>)> = None;
        let mut disconnected = false;
        loop {
            match rx.try_recv() {
                Ok(SyncEvent::Log(m)) => logs.push(m),
                Ok(SyncEvent::Finished { merged, error }) => {
                    finished = Some((merged, error));
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        let host_mode = self.lansync_shutdown.is_some();
        if !disconnected && !(finished.is_some() && !host_mode) {
            self.lansync_events = Some(rx);
        }
        for m in logs {
            self.lansync_log.push(m);
        }
        if self.lansync_log.len() > 200 {
            let excess = self.lansync_log.len() - 200;
            self.lansync_log.drain(0..excess);
        }
        if let Some((merged, error)) = finished {
            match error {
                Some(e) => {
                    self.lansync_log.push(format!("Fehler: {e}"));
                    self.set_status(format!("LAN-Sync fehlgeschlagen: {e}"), true);
                }
                None => {
                    self.refresh_all();
                    self.set_status(format!("LAN-Sync: {merged} Notiz(en) übernommen."), false);
                }
            }
            if !host_mode {
                self.lansync_busy = false;
            }
        }
        if disconnected {
            self.lansync_busy = false;
        }
    }

    /// Rendert das LAN-Sync-Fenster (Host starten/stoppen, Client-Abgleich,
    /// Log-Ausgabe).
    fn render_lansync_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.lansync_open {
            return;
        }
        let mut open = true;
        let mut start_host = false;
        let mut stop_host = false;
        let mut start_client = false;
        egui::Window::new(RichText::new("LAN-Sync (P2P)").strong())
            .open(&mut open)
            .collapsible(false)
            .default_size(egui::vec2(540.0, 430.0))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Gleicht Notizen zwischen zwei MindGrid-Instanzen im lokalen Netz ab \
                         (Last-Writer-Wins über die Änderungszeit). Anhänge und Wiki-Artikel \
                         sind in dieser Version nicht enthalten.",
                    )
                    .size(11.5)
                    .color(p.text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Port:").size(12.5).color(p.text_muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.lansync_port_str).desired_width(80.0),
                    );
                    if ui
                        .add(
                            egui::Button::new("Host starten")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        start_host = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Host stoppen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        stop_host = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Host-Adresse:")
                            .size(12.5)
                            .color(p.text_muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.lansync_addr_str).desired_width(170.0),
                    );
                    if ui
                        .add(
                            egui::Button::new("Jetzt abgleichen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        start_client = true;
                    }
                });
                if self.lansync_busy {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Sync aktiv …").size(11.5).color(p.accent));
                }
                ui.add_space(6.0);
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(230.0)
                    .show(ui, |ui| {
                        for line in &self.lansync_log {
                            ui.label(RichText::new(line).size(11.5).color(p.text_muted));
                        }
                    });
            });
        if start_host {
            self.start_lansync_host();
        }
        if stop_host {
            self.stop_lansync_host();
        }
        if start_client {
            self.start_lansync_client();
        }
        if !open {
            self.stop_lansync_host();
            self.lansync_open = false;
        }
    }

    // ---------- KI-Chat (lokale Ollama-Instanz, eigene Hauptansicht) ----------

    /// Lädt den persistenten KI-Chat-Verlauf aus der Datenbank.
    fn ki_load_history(&mut self) {
        match self.db.as_ref() {
            Some(db) => match db.get_ki_messages() {
                Ok(msgs) => self.ki_messages = msgs,
                Err(e) => self.ki_status = e,
            },
            None => self.ki_messages.clear(),
        }
    }

    /// Lädt die Modellliste für die Kopfzeile der KI-Ansicht (Thread).
    fn ki_load_models(&mut self) {
        if self.ki_models_rx.is_some() {
            return;
        }
        let url = self.config.ollama_url.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let spawn = std::thread::Builder::new()
            .name("ki-models".into())
            .spawn(move || {
                let _ = tx.send(crate::ollama::list_models(&url));
            });
        match spawn {
            Ok(_) => self.ki_models_rx = Some(rx),
            Err(e) => self.ki_status = format!("Thread-Start fehlgeschlagen: {e}"),
        }
    }

    /// Sendet die aktuelle Eingabe als Chat-Nachricht an das Modell.
    /// Der Verlauf (letzte 20 Nachrichten) geht als Kontext mit.
    fn ki_send(&mut self) {
        let content = self.ki_input.trim().to_string();
        if content.is_empty() {
            return;
        }
        if self.ki_busy {
            self.ki_status = "Das Modell arbeitet noch …".to_string();
            return;
        }
        let model = self.config.ollama_model.clone();
        if model.is_empty() {
            self.ki_status =
                "Bitte in den Einstellungen (Tab „KI“) ein Modell auswählen.".to_string();
            return;
        }
        // Nutzer-Nachricht persistent speichern und anzeigen.
        if let Some(db) = self.db.as_ref() {
            if let Err(e) = db.add_ki_message("user", &content) {
                self.ki_status = e;
                return;
            }
        }
        self.ki_messages.push(KiMessage {
            id: 0,
            role: "user".to_string(),
            content,
            created_at: String::new(),
        });
        self.ki_input.clear();

        // Kontext: letzte 20 Nachrichten in chronologischer Reihenfolge.
        let history: Vec<ChatMessage> = self
            .ki_messages
            .iter()
            .rev()
            .take(20)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| ChatMessage {
                role: m.role.clone(),
                content: m.content.clone(),
            })
            .collect();

        let url = self.config.ollama_url.clone();
        let model_for_thread = model.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let spawn = std::thread::Builder::new()
            .name("ki-chat".into())
            .spawn(move || {
                let _ = tx.send(crate::ollama::chat(&url, &model_for_thread, &history));
            });
        match spawn {
            Ok(_) => {
                self.ki_rx = Some(rx);
                self.ki_busy = true;
                self.ki_status = format!("„{model}“ antwortet …");
            }
            Err(e) => self.ki_status = format!("Thread-Start fehlgeschlagen: {e}"),
        }
    }

    /// Verarbeitet Ereignisse der KI-Threads (Modellliste + Chat-Antwort).
    fn poll_ki(&mut self) {
        if let Some(rx) = self.ki_models_rx.take() {
            match rx.try_recv() {
                Ok(Ok(models)) => {
                    self.ki_models = models;
                    if !self.ki_models.contains(&self.config.ollama_model) {
                        if let Some(first) = self.ki_models.first() {
                            self.config.ollama_model = first.clone();
                        }
                    }
                }
                Ok(Err(e)) => self.ki_status = e,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.ki_models_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if let Some(rx) = self.ki_rx.take() {
            match rx.try_recv() {
                Ok(Ok(text)) => {
                    let mut db_error: Option<String> = None;
                    if let Some(db) = self.db.as_ref() {
                        if let Err(e) = db.add_ki_message("assistant", &text) {
                            db_error = Some(e);
                        }
                    }
                    self.ki_messages.push(KiMessage {
                        id: 0,
                        role: "assistant".to_string(),
                        content: text,
                        created_at: String::new(),
                    });
                    // Ein Speicherfehler darf nicht vom anschließenden
                    // clear() überschrieben werden.
                    match db_error {
                        Some(e) => self.ki_status = e,
                        None => self.ki_status.clear(),
                    }
                    self.ki_busy = false;
                }
                Ok(Err(e)) => {
                    self.ki_status = e;
                    self.ki_busy = false;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.ki_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ki_busy = false;
                }
            }
        }
    }

    /// Löscht den gesamten KI-Chat-Verlauf (UI fragt vorher nach).
    fn ki_clear_history(&mut self) {
        if let Some(db) = self.db.as_ref() {
            match db.clear_ki_messages() {
                Ok(()) => {
                    self.ki_messages.clear();
                    self.ki_status = "Verlauf gelöscht.".to_string();
                }
                Err(e) => self.ki_status = e,
            }
        }
    }

    /// Füllt die Eingabe mit einem Zusammenfassungs-Prompt für den
    /// ausgewählten Tag (Notizen bis 500 Zeichen pro Notiz).
    fn ki_summarize_day(&mut self) {
        if self.day_notes.is_empty() {
            self.ki_status = "Keine Notizen am ausgewählten Tag.".to_string();
            return;
        }
        let date = self.selected_date.format("%d.%m.%Y");
        let mut prompt = format!(
            "Fasse die folgenden Notizen vom {date} kurz und strukturiert auf Deutsch \
             zusammen. Gib die wichtigsten Punkte als kleine Aufzählung aus:\n\n"
        );
        for note in &self.day_notes {
            let content: String = note.content.chars().take(500).collect();
            prompt.push_str(&format!(
                "- [{}] {}\n",
                note.note_time.format("%H:%M"),
                content
            ));
        }
        self.ki_input = prompt;
        self.ki_status.clear();
    }

    /// Speichert eine Assistenten-Antwort als Notiz am ausgewählten Tag.
    fn ki_save_message_as_note(&mut self, content: &str) {
        let content = content.trim().to_string();
        if content.is_empty() {
            return;
        }
        let author = self.current_author.clone();
        let date = self.selected_date;
        let result = {
            let Some(db) = self.db.as_mut() else {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return;
            };
            db.insert_note(date, Local::now().time(), "💡", &content, &author, "")
        };
        match result {
            Ok(_) => {
                self.tags_dirty = true;
                self.refresh_all();
                self.set_status("KI-Antwort als Notiz gespeichert.", false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Rendert die KI-Chat-Ansicht (eigene Hauptansicht wie der Team-Chat):
    /// Kopfzeile mit Modellwahl, Nachrichtenverlauf als Blasen, Eingabe unten.
    fn render_ki_chat_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.ki_loaded {
            self.ki_loaded = true;
            self.ki_load_history();
            self.ki_load_models();
        }
        let mut summarize = false;
        let mut reload_models = false;
        let mut send = false;

        egui::CentralPanel::default().show(ctx, |ui| {
            // Kopfzeile.
            ui.horizontal(|ui| {
                draw_ui_icon(ui, 20.0, UiIcon::MessageCircle, Some(p.accent));
                ui.label(
                    RichText::new("KI-Chat")
                        .size(16.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("lokal via Ollama – Daten verlassen den Rechner nicht")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new("Verlauf löschen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        self.ki_confirm_clear = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Tag zusammenfassen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        summarize = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Modelle neu laden")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        reload_models = true;
                    }
                    let selected = if self.config.ollama_model.is_empty() {
                        "— Modell wählen —".to_string()
                    } else {
                        self.config.ollama_model.clone()
                    };
                    egui::ComboBox::from_id_salt("ki_model_combo")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            for m in &self.ki_models {
                                ui.selectable_value(
                                    &mut self.config.ollama_model,
                                    m.clone(),
                                    m,
                                );
                            }
                        });
                });
            });
            ui.add_space(4.0);
            if !self.ki_status.is_empty() {
                ui.label(
                    RichText::new(&self.ki_status)
                        .size(11.5)
                        .color(if self.ki_busy { p.accent } else { p.danger }),
                );
                ui.add_space(2.0);
            }
            ui.separator();

            // Eingabebereich unten (fest).
            egui::TopBottomPanel::bottom("ki_chat_input")
                .show_inside(ui, |ui| {
                    ui.add_space(4.0);
                    // Senden-Button zuerst in Right-to-left, dann das
                    // TextEdit (gleiche Ueberlauf-Falle wie in der
                    // Seitenleiste: desired_width(INFINITY) wuerde den
                    // Button ueber den Rand schieben). with_layout in
                    // ui.horizontal einbetten, damit das Kind-UI
                    // hoehenbegrenzt bleibt.
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new("Senden")
                                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                                )
                                .clicked()
                            {
                                send = true;
                            }
                            let resp = ui.add(
                                egui::TextEdit::multiline(&mut self.ki_input)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(
                                        "Nachricht an das lokale Modell … (Enter = senden, Shift+Enter = neue Zeile)",
                                    ),
                            );
                            if resp.has_focus()
                                && ui.input(|i| {
                                    i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                                })
                            {
                                send = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                });

            // Nachrichtenverlauf.
            egui::ScrollArea::vertical()
                .id_salt("ki_chat_scroll")
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if self.ki_messages.is_empty() {
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new(
                                "Noch keine Nachrichten. Stelle eine Frage an dein lokales Modell – \
                                 oder nutze „Tag zusammenfassen“ für eine Zusammenfassung der Tagesnotizen.",
                            )
                            .size(12.5)
                            .color(p.text_muted),
                        );
                    }
                    let mut save_idx: Option<usize> = None;
                    for (i, msg) in self.ki_messages.iter().enumerate() {
                        let own = msg.role == "user";
                        ui.horizontal(|ui| {
                            if own {
                                ui.with_layout(
                                    egui::Layout::right_to_left(Align::TOP),
                                    |ui| {
                                        Frame::new()
                                            .fill(p.accent_soft)
                                            .stroke(Stroke::new(1.0_f32, p.accent_border))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(10, 6))
                                            .show(ui, |ui| {
                                                // Frame erbt das horizontale
                                                // Eltern-Layout — explizites
                                                // vertical() fuer Umbruch und
                                                // Stapelung, Max-Breite auf die
                                                // verfuegbare Breite begrenzt.
                                                ui.vertical(|ui| {
                                                    let avail = ui.available_width();
                                                    ui.set_max_width(
                                                        (avail * 0.7).max(260.0).min(avail),
                                                    );
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&msg.content)
                                                                .size(13.5)
                                                                .color(p.text_primary),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                            });
                                    },
                                );
                            } else {
                                Frame::new()
                                    .fill(p.bg_card)
                                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        // Wie oben: explizites vertical(), damit
                                        // Assistent-Label, Text und Button
                                        // untereinander stehen und der Text an
                                        // die verfuegbare Breite angepasst
                                        // umbricht.
                                        ui.vertical(|ui| {
                                            let avail = ui.available_width();
                                            ui.set_max_width(
                                                (avail * 0.7).max(260.0).min(avail),
                                            );
                                            ui.label(
                                                RichText::new("Assistent")
                                                    .size(11.5)
                                                    .strong()
                                                    .color(p.accent_text),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&msg.content)
                                                        .size(13.5)
                                                        .color(p.text_primary),
                                                )
                                                .wrap(),
                                            );
                                            ui.add_space(3.0);
                                            if ui
                                                .small_button("💾 Als Notiz speichern")
                                                .on_hover_text(
                                                    "Antwort als Notiz am ausgewählten Tag ablegen",
                                                )
                                                .clicked()
                                            {
                                                save_idx = Some(i);
                                            }
                                        });
                                    });
                            }
                        });
                        ui.add_space(8.0);
                    }
                    if let Some(i) = save_idx {
                        let content = self.ki_messages[i].content.clone();
                        self.ki_save_message_as_note(&content);
                    }
                });
        });

        if summarize {
            self.ki_summarize_day();
        }
        if reload_models {
            self.ki_load_models();
        }
        if send {
            self.ki_send();
        }
        self.render_ki_clear_confirm_window(ctx);
    }

    /// Bestätigungsdialog zum Löschen des KI-Verlaufs. Wird von der großen
    /// KI-Chat-Ansicht und der Seitenleiste auf der Startseite genutzt.
    fn render_ki_clear_confirm_window(&mut self, ctx: &egui::Context) {
        if !self.ki_confirm_clear {
            return;
        }
        let mut confirmed = false;
        let mut cancelled = false;
        egui::Window::new("Verlauf löschen?")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Der gesamte KI-Chat-Verlauf wird endgültig gelöscht.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Löschen").clicked() {
                        confirmed = true;
                    }
                    if ui.button("Abbrechen").clicked() {
                        cancelled = true;
                    }
                });
            });
        if confirmed {
            self.ki_confirm_clear = false;
            self.ki_clear_history();
        }
        if cancelled {
            self.ki_confirm_clear = false;
        }
    }

    // ---------- KI-Chat als rechte Seitenleiste (Startseite) ----------

    /// Rendert den KI-Chat als kompakte rechte Seitenleiste auf der
    /// Startseite (die Übersichts-Seitenleiste bleibt links). Nutzt
    /// denselben Zustand wie die große KI-Chat-Ansicht (Verlauf, Eingabe,
    /// Modellwahl) — beide Sichten teilen sich das Gespräch und den
    /// Versand über `ki_send`.
    fn render_ki_sidebar(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.ki_loaded {
            self.ki_loaded = true;
            self.ki_load_history();
            self.ki_load_models();
        }
        let mut send = false;
        let mut summarize = false;
        let mut reload_models = false;
        let mut hide = false;

        egui::SidePanel::right("ki_sidebar_panel")
            .default_width(300.0)
            .width_range(230.0..=520.0)
            .resizable(true)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                // Inhalt auf volle Panelbreite spannen: egui persistiert die
                // Panelbreite über den Frame-Rect, der ohne diesen Fix auf
                // Inhaltsbreite schrumpft — dann springt die gezogene Breite
                // im nächsten Frame sofort zurück.
                ui.set_min_width(ui.available_width());

                // Kopfzeile.
                ui.horizontal(|ui| {
                    draw_ui_icon(ui, 18.0, UiIcon::Smile, Some(p.accent));
                    ui.label(
                        RichText::new("KI-Chat")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("Ausblenden")
                            .on_hover_text(
                                "Seitenleiste ausblenden (über den KI-Knopf in der obersten Leiste wieder einblendbar)",
                            )
                            .clicked()
                        {
                            hide = true;
                        }
                    });
                });
                ui.add_space(2.0);

                // Modellwahl + Nachladen. Right-to-left mit Button zuerst:
                // die ComboBox fuellt exakt den Rest der Zeile. Bei fester
                // Breitenreserve (available - 80) war die Zeile konstant ein
                // paar Pixel breiter als das Panel — egui persistiert diese
                // Ueberbreite als Panelbreite, dann springt das Resize zurueck.
                // Wichtig: das with_layout MUSS in ui.horizontal stecken —
                // direkt im vertikalen Kontext bekäme das Kind-UI den vollen
                // verbleibenden Height-Rect und wuerde durch die vertikale
                // Zentrierung die ganze Resthöhe belegen (alle folgenden
                // Inhalte inkl. ScrollArea wuerden aus dem Panel geschoben).
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("Neu laden")
                            .on_hover_text("Modellliste neu laden")
                            .clicked()
                        {
                            reload_models = true;
                        }
                        let selected = if self.config.ollama_model.is_empty() {
                            "— Modell wählen —".to_string()
                        } else {
                            self.config.ollama_model.clone()
                        };
                        egui::ComboBox::from_id_salt("ki_sidebar_model_combo")
                            .selected_text(selected)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for m in &self.ki_models {
                                    ui.selectable_value(
                                        &mut self.config.ollama_model,
                                        m.clone(),
                                        m,
                                    );
                                }
                            });
                    });
                });
                // Umbrechende Zeile: bei schmalem Panel werden die Buttons
                // umgebrochen statt ueber den Panelrand hinauszuwachsen.
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button("Tag zusammenfassen")
                        .on_hover_text("Zusammenfassung der Tagesnotizen erzeugen")
                        .clicked()
                    {
                        summarize = true;
                    }
                    if ui.small_button("Verlauf löschen").clicked() {
                        self.ki_confirm_clear = true;
                    }
                });

                if !self.ki_status.is_empty() {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(&self.ki_status)
                            .size(11.0)
                            .color(if self.ki_busy { p.accent } else { p.danger }),
                    );
                }
                ui.add_space(2.0);
                ui.separator();

                // Eingabebereich unten (fest).
                egui::TopBottomPanel::bottom("ki_sidebar_input")
                    .show_inside(ui, |ui| {
                        ui.add_space(4.0);
                        // Senden-Button zuerst in Right-to-left, dann das
                        // TextEdit: desired_width(INFINITY) nimmt in einer
                        // Links-nach-rechts-Zeile die volle Breite und
                        // schiebt den Button ueber den Panelrand hinaus
                        // (Ueberbreite -> Resize springt zurueck).
                        // with_layout in ui.horizontal einbetten, damit das
                        // Kind-UI hoehenbegrenzt bleibt (sonst belegt es die
                        // volle Resthöhe, siehe Modell-Zeile).
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new("Senden")
                                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                                    )
                                    .clicked()
                                {
                                    send = true;
                                }
                                let resp = ui.add(
                                    egui::TextEdit::multiline(&mut self.ki_input)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("Nachricht … (Enter = senden, Shift+Enter = neue Zeile)"),
                                );
                                if resp.has_focus()
                                    && ui.input(|i| {
                                        i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                                    })
                                {
                                    send = true;
                                }
                            });
                        });
                        ui.add_space(4.0);
                    });

                // Nachrichtenverlauf.
                egui::ScrollArea::vertical()
                    .id_salt("ki_sidebar_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.ki_messages.is_empty() {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(
                                    "Noch keine Nachrichten. Stelle eine Frage an dein lokales Modell.",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        }
                        let mut save_idx: Option<usize> = None;
                        for (i, msg) in self.ki_messages.iter().enumerate() {
                            let own = msg.role == "user";
                            ui.horizontal(|ui| {
                                if own {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::TOP),
                                        |ui| {
                                            Frame::new()
                                                .fill(p.accent_soft)
                                                .stroke(Stroke::new(1.0_f32, p.accent_border))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(8, 5))
                                                .show(ui, |ui| {
                                                    // Frame erbt das Layout des
                                                    // Eltern-Ui (hier horizontal) —
                                                    // ohne explizites vertical()
                                                    // lägen die Inhalte nebeneinander
                                                    // und der Text wuerde nur in der
                                                    // Restbreite umbrechen. Die
                                                    // Max-Breite ist auf die
                                                    // verfuegbare Breite begrenzt,
                                                    // damit die Bubble nie ueber die
                                                    // Panelbreite hinauswächst (egui
                                                    // persistiert die Ueberbreite als
                                                    // Panelbreite -> Resize springt
                                                    // zurueck).
                                                    ui.vertical(|ui| {
                                                        let avail = ui.available_width();
                                                        ui.set_max_width(
                                                            (avail * 0.85).max(140.0).min(avail),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&msg.content)
                                                                    .size(12.5)
                                                                    .color(p.text_primary),
                                                            )
                                                            .wrap(),
                                                        );
                                                    });
                                                });
                                        },
                                    );
                                } else {
                                    Frame::new()
                                        .fill(p.bg_card)
                                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::symmetric(8, 5))
                                        .show(ui, |ui| {
                                            // Wie oben: explizites vertical(),
                                            // damit Assistent-Label, Text und
                                            // Button untereinander stehen und
                                            // der Text an die Panelbreite
                                            // angepasst umbricht.
                                            ui.vertical(|ui| {
                                                let avail = ui.available_width();
                                                ui.set_max_width(
                                                    (avail * 0.85).max(140.0).min(avail),
                                                );
                                                ui.label(
                                                    RichText::new("Assistent")
                                                        .size(10.5)
                                                        .strong()
                                                        .color(p.accent_text),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&msg.content)
                                                            .size(12.5)
                                                            .color(p.text_primary),
                                                    )
                                                    .wrap(),
                                                );
                                                ui.add_space(3.0);
                                                if ui
                                                    .small_button("Als Notiz speichern")
                                                    .on_hover_text(
                                                        "Antwort als Notiz am ausgewählten Tag ablegen",
                                                    )
                                                    .clicked()
                                                {
                                                    save_idx = Some(i);
                                                }
                                            });
                                        });
                                }
                            });
                            ui.add_space(6.0);
                        }
                        if let Some(i) = save_idx {
                            let content = self.ki_messages[i].content.clone();
                            self.ki_save_message_as_note(&content);
                        }
                    });
            });

        if hide {
            self.config.ki_sidebar = false;
            self.save_config_with_status();
        }
        if summarize {
            self.ki_summarize_day();
        }
        if reload_models {
            self.ki_load_models();
        }
        if send {
            self.ki_send();
        }
        self.render_ki_clear_confirm_window(ctx);
    }

    // ---------- KI-Einstellungen (Tab „KI“) ----------

    /// Liefert den Sender des KI-Einstellungs-Channels (legt ihn bei
    /// erster Nutzung an), damit mehrere Threads denselben Channel nutzen.
    fn ki_settings_channel(&mut self) -> std::sync::mpsc::Sender<KiSettingsEvent> {
        if self.ki_settings_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.ki_settings_tx = Some(tx);
            self.ki_settings_rx = Some(rx);
        }
        self.ki_settings_tx
            .as_ref()
            .expect("channel gerade angelegt")
            .clone()
    }

    /// Prüft den Ollama-Status und lädt die Modellliste (beide Thread).
    fn ki_settings_refresh(&mut self) {
        let tx = self.ki_settings_channel();
        let url = self.config.ollama_url.clone();
        let tx2 = tx.clone();
        let _ = std::thread::Builder::new()
            .name("ki-status".into())
            .spawn(move || {
                let _ = tx.send(KiSettingsEvent::Status(crate::ollama::version(&url)));
            });
        let _ = std::thread::Builder::new()
            .name("ki-models-cli".into())
            .spawn(move || {
                let _ = tx2.send(KiSettingsEvent::Models(crate::ollama::list_models_cli()));
            });
    }

    /// Lädt nur die Modellliste neu (nach Pull/Remove).
    fn ki_settings_refresh_models(&mut self) {
        let tx = self.ki_settings_channel();
        let _ = std::thread::Builder::new()
            .name("ki-models-cli".into())
            .spawn(move || {
                let _ = tx.send(KiSettingsEvent::Models(crate::ollama::list_models_cli()));
            });
    }

    /// Startet „ollama serve“ im Hintergrund und prüft nach 3 s den Status.
    fn ki_settings_start_serve(&mut self) {
        if self.ki_settings_busy {
            return;
        }
        self.ki_settings_busy = true;
        let tx = self.ki_settings_channel();
        let spawn = std::thread::Builder::new()
            .name("ki-serve".into())
            .spawn(move || {
                let _ = tx.send(KiSettingsEvent::ServeStarted(crate::ollama::start_serve()));
            });
        if let Err(e) = spawn {
            // Ohne Terminal-Event würde das Busy-Flag dauerhaft hängen.
            self.ki_settings_busy = false;
            self.ki_settings_status = format!("Thread-Start fehlgeschlagen: {e}");
        }
    }

    /// Lädt ein Modell über „ollama pull“ herunter (Fortschritt ins Log).
    fn ki_settings_pull(&mut self) {
        let model = self.ki_pull_input.trim().to_string();
        if model.is_empty() {
            self.ki_pull_log
                .push("Bitte einen Modellnamen eingeben (z. B. llama3.2).".to_string());
            return;
        }
        if self.ki_settings_busy {
            self.ki_pull_log
                .push("Es läuft bereits eine KI-Aktion …".to_string());
            return;
        }
        self.ki_settings_busy = true;
        self.ki_pull_log
            .push(format!("Lade Modell „{model}“ herunter …"));
        let tx = self.ki_settings_channel();
        let log_tx = tx.clone();
        let spawn = std::thread::Builder::new()
            .name("ki-pull".into())
            .spawn(move || {
                // Fortschrittszeilen der CLI weiterreichen.
                let (log_sender, log_receiver) = std::sync::mpsc::channel::<String>();
                let forward = log_tx.clone();
                let fwd = std::thread::Builder::new()
                    .name("ki-pull-log".into())
                    .spawn(move || {
                        while let Ok(line) = log_receiver.recv() {
                            if forward.send(KiSettingsEvent::PullLog(line)).is_err() {
                                break;
                            }
                        }
                    });
                let result = crate::ollama::pull_model(&model, &log_sender);
                drop(log_sender);
                let _ = fwd.map(|h| h.join());
                let _ = log_tx.send(KiSettingsEvent::Pulled(result));
            });
        if let Err(e) = spawn {
            // Ohne Terminal-Event würde das Busy-Flag dauerhaft hängen.
            self.ki_settings_busy = false;
            self.ki_pull_log
                .push(format!("Thread-Start fehlgeschlagen: {e}"));
        }
    }

    /// Löscht ein Modell über „ollama rm“ (nach Bestätigung im UI).
    fn ki_settings_remove(&mut self, model: &str) {
        if self.ki_settings_busy {
            return;
        }
        self.ki_settings_busy = true;
        let tx = self.ki_settings_channel();
        let model = model.to_string();
        let spawn = std::thread::Builder::new()
            .name("ki-remove".into())
            .spawn(move || {
                let _ = tx.send(KiSettingsEvent::Removed(crate::ollama::remove_model(
                    &model,
                )));
            });
        if let Err(e) = spawn {
            // Ohne Terminal-Event würde das Busy-Flag dauerhaft hängen.
            self.ki_settings_busy = false;
            self.ki_pull_log
                .push(format!("Thread-Start fehlgeschlagen: {e}"));
        }
    }

    /// Verarbeitet Ereignisse der KI-Einstellungs-Threads.
    fn poll_ki_settings(&mut self) {
        let Some(rx) = self.ki_settings_rx.take() else {
            return;
        };
        let mut events = Vec::new();
        while let Ok(e) = rx.try_recv() {
            events.push(e);
        }
        self.ki_settings_rx = Some(rx);

        let mut refresh_models = false;
        for e in events {
            match e {
                KiSettingsEvent::Status(Ok(v)) => {
                    self.ki_settings_status = format!("läuft (Version {v})");
                }
                KiSettingsEvent::Status(Err(e)) => {
                    self.ki_settings_status = format!("nicht erreichbar — {e}");
                }
                KiSettingsEvent::Models(Ok(models)) => {
                    self.ki_settings_models = models;
                }
                KiSettingsEvent::Models(Err(e)) => {
                    self.ki_pull_log.push(format!("Modellliste: {e}"));
                }
                KiSettingsEvent::ServeStarted(Ok(())) => {
                    self.ki_settings_busy = false;
                    self.ki_settings_status = "wird gestartet …".to_string();
                    // Verzögerte Statusprüfung, damit „serve“ hochfahren kann.
                    let tx = self.ki_settings_channel();
                    let url = self.config.ollama_url.clone();
                    let _ = std::thread::Builder::new()
                        .name("ki-serve-check".into())
                        .spawn(move || {
                            std::thread::sleep(std::time::Duration::from_secs(3));
                            let _ = tx.send(KiSettingsEvent::Status(crate::ollama::version(&url)));
                        });
                }
                KiSettingsEvent::ServeStarted(Err(e)) => {
                    self.ki_settings_busy = false;
                    self.ki_settings_status = e;
                }
                KiSettingsEvent::PullLog(line) => {
                    self.ki_pull_log.push(line);
                    if self.ki_pull_log.len() > 200 {
                        let excess = self.ki_pull_log.len() - 200;
                        self.ki_pull_log.drain(0..excess);
                    }
                }
                KiSettingsEvent::Pulled(Ok(())) => {
                    self.ki_settings_busy = false;
                    self.ki_pull_log.push("Download abgeschlossen.".to_string());
                    refresh_models = true;
                }
                KiSettingsEvent::Pulled(Err(e)) => {
                    self.ki_settings_busy = false;
                    self.ki_pull_log.push(format!("Fehler: {e}"));
                }
                KiSettingsEvent::Removed(Ok(msg)) => {
                    self.ki_settings_busy = false;
                    self.ki_pull_log.push(msg);
                    refresh_models = true;
                }
                KiSettingsEvent::Removed(Err(e)) => {
                    self.ki_settings_busy = false;
                    self.ki_pull_log.push(format!("Fehler: {e}"));
                }
            }
        }
        if refresh_models {
            self.ki_settings_refresh_models();
        }
    }

    /// Rendert den KI-Tab in den Einstellungen: Ollama-Status und Start,
    /// installierte Modelle (Standard setzen / löschen) und Modell-Download.
    fn render_ki_settings_tab(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        if !self.ki_settings_loaded {
            self.ki_settings_loaded = true;
            self.ki_settings_refresh();
        }
        let mut start_serve = false;
        let mut refresh = false;
        let mut pull = false;
        let mut remove_model: Option<String> = None;
        let mut confirm_remove: Option<String> = None;
        let mut cancel_remove = false;
        let mut set_default: Option<String> = None;

        // Status-Block.
        ui.horizontal(|ui| {
            draw_ui_icon(ui, 22.0, UiIcon::Smile, Some(p.accent));
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Ollama (lokale KI)")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                let running = self.ki_settings_status.starts_with("läuft");
                ui.label(
                    RichText::new(if self.ki_settings_status.is_empty() {
                        "Status wird geprüft …".to_string()
                    } else {
                        format!("Status: {}", self.ki_settings_status)
                    })
                    .size(12.0)
                    .color(if running { p.success } else { p.text_muted }),
                );
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new("Ollama starten")
                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                )
                .on_hover_text(
                    "Startet „ollama serve“ im Hintergrund (Ollama muss installiert sein)",
                )
                .clicked()
            {
                start_serve = true;
            }
            if ui
                .add(
                    egui::Button::new("Erneut prüfen")
                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                )
                .clicked()
            {
                refresh = true;
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Ollama-URL:").size(12.5).color(p.text_muted));
            ui.add(egui::TextEdit::singleline(&mut self.config.ollama_url).desired_width(240.0));
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Installierte Modelle.
        ui.label(
            RichText::new("Installierte Modelle")
                .size(13.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(4.0);
        if self.ki_settings_models.is_empty() {
            ui.label(
                RichText::new("Keine Modelle gefunden — lade unten ein Modell herunter.")
                    .size(12.0)
                    .color(p.text_muted),
            );
        }
        let models_snapshot = self.ki_settings_models.clone();
        for (name, size) in &models_snapshot {
            ui.horizontal(|ui| {
                let is_default = self.config.ollama_model == *name;
                ui.label(RichText::new(format!("{name}  ({size})")).size(12.5).color(
                    if is_default {
                        p.accent_text
                    } else {
                        p.text_primary
                    },
                ));
                if is_default {
                    ui.label(RichText::new("★ Standard").size(11.0).color(p.accent));
                } else if ui.small_button("Als Standard").clicked() {
                    set_default = Some(name.clone());
                }
                if ui.small_button("Löschen").clicked() {
                    remove_model = Some(name.clone());
                }
            });
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Modell-Download.
        ui.label(
            RichText::new("Modell herunterladen")
                .size(13.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Modellname:").size(12.5).color(p.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.ki_pull_input)
                    .desired_width(180.0)
                    .hint_text("z. B. llama3.2, mistral, qwen2.5"),
            );
            if ui
                .add(
                    egui::Button::new("Herunterladen")
                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                )
                .clicked()
            {
                pull = true;
            }
        });
        ui.add_space(4.0);
        if !self.ki_pull_log.is_empty() {
            egui::ScrollArea::vertical()
                .id_salt("ki_pull_log")
                .max_height(140.0)
                .show(ui, |ui| {
                    for line in &self.ki_pull_log {
                        ui.label(RichText::new(line).size(11.0).color(p.text_muted));
                    }
                });
        }

        // Aktionen nach dem UI-Bau ausführen.
        if start_serve {
            self.ki_settings_start_serve();
        }
        if refresh {
            self.ki_settings_refresh();
        }
        if pull {
            self.ki_settings_pull();
        }
        if let Some(name) = set_default {
            self.config.ollama_model = name;
            self.save_config_with_status();
        }
        if let Some(name) = remove_model {
            self.ki_pending_remove = Some(name);
        }
        // Lösch-Bestätigung als eigene Zeile.
        if let Some(name) = self.ki_pending_remove.clone() {
            ui.add_space(6.0);
            Frame::new()
                .fill(p.danger_soft)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Modell „{name}“ wirklich löschen?"))
                                .size(12.0)
                                .color(p.text_primary),
                        );
                        if ui.small_button("Ja, löschen").clicked() {
                            confirm_remove = Some(name.clone());
                        }
                        if ui.small_button("Abbrechen").clicked() {
                            cancel_remove = true;
                        }
                    });
                });
        }
        if let Some(name) = confirm_remove {
            self.ki_pending_remove = None;
            self.ki_settings_remove(&name);
        }
        if cancel_remove {
            self.ki_pending_remove = None;
        }
    }

    fn render_history_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.history_open {
            return;
        }
        let mut open = true;
        let mut restore_id: Option<i64> = None;
        let title = match &self.history_note {
            Some(note) => format!(
                "Verlauf · Notiz vom {} {}",
                note.note_date.format("%d.%m.%Y"),
                note.note_time.format("%H:%M")
            ),
            None => "Gelöschte Notizen wiederherstellen".to_string(),
        };
        egui::Window::new(RichText::new(title).strong())
            .open(&mut open)
            .collapsible(false)
            .default_size(egui::vec2(820.0, 500.0))
            .show(ctx, |ui| {
                if self.history_revisions.is_empty() {
                    ui.label(
                        RichText::new(if self.history_note.is_some() {
                            "Keine Revisionen vorhanden — Änderungen werden ab jetzt versioniert."
                        } else {
                            "Keine wiederherstellbaren gelöschten Notizen."
                        })
                        .size(12.5)
                        .color(p.text_muted),
                    );
                } else {
                    ui.horizontal(|ui| {
                        // Linke Seite: Revisionsliste.
                        egui::ScrollArea::vertical()
                            .id_salt("history_list")
                            .max_height(400.0)
                            .show(ui, |ui| {
                                ui.set_min_width(260.0);
                                for (idx, rev) in self.history_revisions.iter().enumerate() {
                                    let selected = self.history_selected == Some(idx);
                                    let kind = if rev.change_type == "delete" {
                                        "Gelöscht"
                                    } else {
                                        "Stand"
                                    };
                                    let preview: String = rev
                                        .content
                                        .lines()
                                        .next()
                                        .unwrap_or("")
                                        .chars()
                                        .take(36)
                                        .collect();
                                    let label =
                                        format!("{}\n{} · {}", rev.revised_at, kind, preview);
                                    if ui.selectable_label(selected, label).clicked() {
                                        self.history_selected = Some(idx);
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                        ui.separator();
                        // Rechte Seite: Diff der ausgewählten Revision.
                        egui::ScrollArea::vertical()
                            .id_salt("history_diff")
                            .show(ui, |ui| {
                                ui.set_min_width(420.0);
                                if let Some(idx) = self.history_selected {
                                    let rev = &self.history_revisions[idx];
                                    let current = self
                                        .history_note
                                        .as_ref()
                                        .map(|n| n.content.as_str())
                                        .unwrap_or("");
                                    ui.label(
                                        RichText::new(format!(
                                            "Revision vom {} — rot: entfallen, grün: neu",
                                            rev.revised_at
                                        ))
                                        .size(11.5)
                                        .color(p.text_muted),
                                    );
                                    ui.add_space(4.0);
                                    for line in crate::diff::diff_lines(&rev.content, current) {
                                        match line {
                                            crate::diff::DiffLine::Context(text) => {
                                                ui.label(
                                                    RichText::new(text)
                                                        .monospace()
                                                        .size(12.0)
                                                        .color(p.text_primary),
                                                );
                                            }
                                            crate::diff::DiffLine::Removed(text) => {
                                                egui::Frame::new()
                                                    .fill(p.danger_soft)
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .inner_margin(egui::Margin::symmetric(6, 1))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(format!("- {text}"))
                                                                .monospace()
                                                                .size(12.0)
                                                                .color(p.danger),
                                                        );
                                                    });
                                            }
                                            crate::diff::DiffLine::Added(text) => {
                                                egui::Frame::new()
                                                    .fill(p.success_soft)
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .inner_margin(egui::Margin::symmetric(6, 1))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(format!("+ {text}"))
                                                                .monospace()
                                                                .size(12.0)
                                                                .color(p.success),
                                                        );
                                                    });
                                            }
                                        }
                                    }
                                } else {
                                    ui.label(
                                        RichText::new(
                                            "Links eine Revision auswählen, um den Unterschied zum aktuellen Stand zu sehen.",
                                        )
                                        .size(12.0)
                                        .color(p.text_muted),
                                    );
                                }
                            });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if let Some(idx) = self.history_selected {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Wiederherstellen").color(p.text_on_accent),
                                    )
                                    .fill(p.accent)
                                    .corner_radius(egui::CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                restore_id = Some(self.history_revisions[idx].id);
                            }
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(
                                    "Die Wiederherstellung wird selbst als neue Revision versioniert.",
                                )
                                .size(11.0)
                                .color(p.text_muted),
                            );
                        }
                    });
                }
            });
        if let Some(id) = restore_id {
            self.restore_history_revision(id);
        }
        if !open {
            self.history_open = false;
        }
    }

    fn handle_export_all(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let all_notes = match db.get_all_notes() {
            Ok(n) => n,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name("MindGrid_Alle.md")
            .save_file()
        {
            let md = export_all_to_markdown(&all_notes);
            match fs::write(&path, md) {
                Ok(_) => self.set_status(
                    format!("{} Notizen exportiert: {}", all_notes.len(), path.display()),
                    false,
                ),
                Err(e) => self.set_status(format!("Export fehlgeschlagen: {e}"), true),
            }
        }
    }

    fn handle_export_zip(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let all_notes = match db.get_all_notes() {
            Ok(n) => n,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("ZIP-Archiv", &["zip"])
            .set_file_name("MindGrid_Alle.zip")
            .save_file()
        {
            match export_notes_to_zip_bytes(&all_notes).and_then(|bytes| {
                fs::write(&path, bytes).map_err(|e| format!("Export fehlgeschlagen: {e}"))
            }) {
                Ok(_) => self.set_status(
                    format!(
                        "{} Notizen als ZIP exportiert: {}",
                        all_notes.len(),
                        path.display()
                    ),
                    false,
                ),
                Err(e) => self.set_status(e, true),
            }
        }
    }

    fn insert_imported_entries(&mut self, entries: Vec<ImportedNote>) -> Option<usize> {
        self.tags_dirty = true;
        let author = self.current_author.clone();
        let inserted = {
            let Some(db) = self.db.as_mut() else {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return None;
            };
            match db.insert_notes_batch(&entries, &author) {
                Ok(n) => n,
                Err(e) => {
                    self.set_status(e, true);
                    return None;
                }
            }
        };
        self.refresh_all();
        Some(inserted)
    }

    fn handle_import_md_or_zip(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown & ZIP", &["md", "txt", "zip"])
            .add_filter("Markdown", &["md", "txt"])
            .add_filter("ZIP-Archiv", &["zip"])
            .pick_file()
        {
            let now_time = Local::now().time();
            let is_zip = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));

            if is_zip {
                let file = match fs::File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        self.set_status(
                            format!("ZIP-Datei konnte nicht geöffnet werden: {e}"),
                            true,
                        );
                        return;
                    }
                };
                match import_markdown_zip(file, self.selected_date, now_time) {
                    Ok((entries, file_count)) => {
                        if entries.is_empty() {
                            self.set_status("Keine Markdown-Notizen im ZIP-Archiv gefunden.", true);
                            return;
                        }
                        if let Some(count) = self.insert_imported_entries(entries) {
                            self.set_status(
                                format!(
                                    "{count} Notiz(en) aus {file_count} Datei(en) ({}) importiert.",
                                    path.display()
                                ),
                                false,
                            );
                        }
                    }
                    Err(e) => self.set_status(e, true),
                }
            } else {
                match fs::read(&path) {
                    Ok(bytes) => {
                        // Wie bei ZIP-Inhalten dekodieren: UTF-8 mit Vorrang,
                        // sonst Windows-1252 — damit ANSI-Dateien mit
                        // deutschen Umlauten nicht am Encoding scheitern.
                        let raw = crate::markdown::decode_import_bytes(&bytes);
                        let entries = import_markdown(&raw, self.selected_date, now_time);
                        if entries.is_empty() {
                            self.set_status("Keine Notizen in der Datei gefunden.", true);
                            return;
                        }
                        if let Some(count) = self.insert_imported_entries(entries) {
                            self.set_status(
                                format!("{count} Notiz(en) aus {} importiert.", path.display()),
                                false,
                            );
                        }
                    }
                    Err(e) => {
                        self.set_status(format!("Datei konnte nicht gelesen werden: {e}"), true)
                    }
                }
            }
        }
    }

    fn check_periodic_sync(&mut self, ctx: &egui::Context) {
        if let Some((_, _, when)) = &self.status_message {
            let elapsed = when.elapsed();
            if elapsed < Duration::from_secs(8) {
                ctx.request_repaint_after(Duration::from_secs(8).saturating_sub(elapsed));
            }
        }

        if self.config.auto_sync_secs == 0 {
            return;
        }
        let interval = Duration::from_secs(self.config.auto_sync_secs);
        if self.last_sync_check.elapsed() >= interval {
            self.last_sync_check = Instant::now();
            let check_result = self.db.as_mut().map(|db| db.check_external_changes());
            match check_result {
                Some(Ok(true)) => {
                    self.refresh_all();
                    self.set_status("Änderungen von anderem Client synchronisiert.", false);
                }
                Some(Ok(false)) => {}
                Some(Err(e)) => {
                    // Transiente Sperren (z. B. SQLITE_BUSY "database is
                    // locked" durch einen anderen Client) trennen die
                    // Verbindung nicht — sonst gäbe es kein Auto-Reconnect
                    // und die App zeigte bis zum manuellen F5 alte Daten.
                    let lower = e.to_lowercase();
                    if lower.contains("locked") || lower.contains("busy") {
                        self.set_status(
                            format!(
                                "Datenbank ist kurzzeitig gesperrt — neuer Versuch beim nächsten Sync: {e}"
                            ),
                            true,
                        );
                    } else {
                        self.db = None;
                        self.db_error = Some(e.clone());
                        self.set_status(format!("Datenbankverbindung unterbrochen: {e}"), true);
                    }
                }
                None => {}
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    /// Prüft im Update-Loop, ob ein zeitgesteuertes Backup fällig ist.
    /// Prüft alle 30 Sekunden auf fällige Erinnerungen, zeigt Windows-Toasts
    /// und markiert sie als benignachrichtigt (verhindert Doppel-Toasts).
    fn check_due_reminders(&mut self) {
        if self.last_reminder_check.elapsed() < Duration::from_secs(30) {
            return;
        }
        self.last_reminder_check = Instant::now();
        let now = Local::now().format("%Y-%m-%d %H:%M").to_string();
        let due = match self.db.as_ref() {
            Some(db) => match db.get_due_reminders(&now) {
                Ok(d) => d,
                Err(e) => {
                    self.set_status(e, true);
                    return;
                }
            },
            None => return,
        };
        if due.is_empty() {
            return;
        }
        let mut toast_errors: Vec<String> = Vec::new();
        for (note, remind_at) in &due {
            let preview: String = note.content.chars().take(120).collect();
            let display = NaiveDateTime::parse_from_str(remind_at, "%Y-%m-%d %H:%M")
                .map(|dt| dt.format("%d.%m.%Y %H:%M").to_string())
                .unwrap_or_else(|_| remind_at.clone());
            let title = format!("MindGrid-Erinnerung: {display}");
            let line2 = format!(
                "{} Notiz vom {} um {}",
                note.symbol,
                note.note_date.format("%d.%m.%Y"),
                note.note_time.format("%H:%M")
            );
            if let Err(e) = crate::toast::show_toast(&title, &preview, &line2) {
                toast_errors.push(e);
            }
            if let Some(db) = self.db.as_mut() {
                let _ = db.mark_reminded(note.id, &now);
            }
        }
        if let Some(e) = toast_errors.first() {
            self.set_status(
                format!("Erinnerung fällig, aber Toast fehlgeschlagen: {e}"),
                true,
            );
        } else {
            self.set_status(
                format!("{} fällige Erinnerung(en) angezeigt.", due.len()),
                false,
            );
        }
    }

    fn check_scheduled_backup(&mut self) {
        if !self.config.backup.enabled || self.config.backup.schedule == BackupSchedule::Off {
            return;
        }
        // Nur mit verbundener Datenbank automatisch sichern; fehlgeschlagene
        // Versuche werden für 5 Minuten gedrosselt, um Fehler-Spam zu vermeiden.
        if self.db.is_none() {
            return;
        }
        if let Some(attempted) = self.backup_last_attempt {
            if attempted.elapsed() < Duration::from_secs(300) {
                return;
            }
        }
        if backup::is_backup_due(&self.config.backup, Local::now()) {
            let selection = BackupSelection {
                include_db: self.config.backup.include_db,
                include_settings: self.config.backup.include_settings,
            };
            match self.create_backup_now(selection) {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.set_status(format!("Automatisches Backup erstellt: {name}"), false);
                    // Mit Google Drive verbunden? Dann das Archiv direkt mit hochladen.
                    if self.config.gdrive.is_connected() {
                        self.start_gdrive_upload(Some(path));
                    }
                }
                Err(e) => {
                    self.backup_last_attempt = Some(Instant::now());
                    self.set_status(format!("Automatisches Backup fehlgeschlagen: {e}"), true);
                }
            }
        }
    }

    /// Erstellt sofort ein Backup mit der übergebenen Auswahl, aktualisiert
    /// `last_backup` und speichert die Konfiguration.
    fn create_backup_now(&mut self, selection: BackupSelection) -> Result<PathBuf, String> {
        let backup_dir = self.config.backup.effective_backup_dir();
        let path = backup::create_backup(
            Some(&self.config.db_path),
            &config_file_path(),
            selection,
            &backup_dir,
            self.config.backup.keep_count,
        )?;
        self.config.backup.last_backup = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        self.save_config_with_status();
        Ok(path)
    }

    /// Stellt Datenbank und Einstellungen aus dem gewählten Archiv wieder her.
    /// Vorher wird automatisch ein Sicherheits-Backup des aktuellen Zustands erstellt.
    fn perform_restore(&mut self, zip_path: &Path) {
        let safety_selection = BackupSelection {
            include_db: true,
            include_settings: true,
        };
        if let Err(e) = self.create_backup_now(safety_selection) {
            // Nur abbrechen, wenn tatsächlich Daten verloren gehen könnten.
            if self.db.is_some() || self.config.db_path.exists() {
                self.backup_restore_path = None;
                self.set_status(
                    format!(
                        "Wiederherstellung abgebrochen — Sicherheits-Backup fehlgeschlagen: {e}"
                    ),
                    true,
                );
                return;
            }
        }

        // Verbindung trennen, damit die Datenbankdatei unter Windows ersetzt werden kann.
        self.db = None;
        let fallback_db_path = self.config.db_path.clone();
        match backup::restore_backup(zip_path, &fallback_db_path, &config_file_path()) {
            Ok(report) => {
                self.backup_restore_path = None;
                // Wiederhergestellte Einstellungen übernehmen und neu verbinden.
                self.config = AppConfig::load();
                self.settings_db_path_input = self.config.db_path.to_string_lossy().to_string();
                self.settings_backup_dir_input = self
                    .config
                    .backup
                    .effective_backup_dir()
                    .to_string_lossy()
                    .to_string();
                let db_path = self.config.db_path.clone();
                self.connect_db(&db_path);
                let mut summary = Vec::new();
                if report.db_path.is_some() {
                    summary.push("Datenbank");
                }
                if report.config_restored {
                    summary.push("Einstellungen");
                }
                self.set_status(
                    format!("Wiederherstellung abgeschlossen ({}).", summary.join(" & ")),
                    false,
                );
            }
            Err(e) => {
                self.backup_restore_path = None;
                self.set_status(format!("Wiederherstellung fehlgeschlagen: {e}"), true);
                let db_path = self.config.db_path.clone();
                self.connect_db(&db_path);
            }
        }
    }

    /// Bestätigungsdialog für die Wiederherstellung eines Backup-Archivs.
    fn render_backup_restore_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(zip_path) = self.backup_restore_path.clone() else {
            return;
        };
        let mut restore = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("backup_restore_confirm")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                Frame::new()
                    .fill(p.danger_soft)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        draw_ui_icon(ui, 24.0, UiIcon::Database, Some(p.danger));
                    });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Backup wiederherstellen")
                            .strong()
                            .size(17.0)
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("Archiv: {}", zip_path.display()))
                            .size(12.5)
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Achtung: Die aktuelle Datenbank und die Einstellungen werden überschrieben!",
                )
                .strong()
                .color(p.danger),
            );
            ui.add_space(4.0);
            ui.label(
                "Vor der Wiederherstellung wird automatisch ein Sicherheits-Backup \
                 des aktuellen Zustands erstellt.",
            );
            ui.add_space(16.0);
            // Abbrechen zuerst, die destruktive Aktion als Danger-Button rechts.
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Abbrechen").strong())
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    cancel = true;
                }
                if danger_icon_button(ui, p, UiIcon::Refresh, 17.0, "Jetzt wiederherstellen")
                    .clicked()
                {
                    restore = true;
                }
            });
        });
        if restore {
            self.backup_restore_path = None;
            self.perform_restore(&zip_path);
        } else if cancel || modal.should_close() {
            self.backup_restore_path = None;
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                    // Bei schmalen Fenstern nur Icons zeigen, damit die
                    // rechtsbündige Gruppe nicht in eine zweite Zeile bricht.
                    let narrow = ui.available_width() + 8.0 * 6.0 < 560.0;
                    let view_label = |name: &'static str| if narrow { "" } else { name };

                    // Brand pill
                    Frame::new()
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            draw_ui_icon(ui, 20.0, UiIcon::BrandSpark, Some(p.text_on_accent));
                        });
                    ui.label(
                        RichText::new("MindGrid")
                            .size(19.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.separator();

                    if icon_button(ui, p, UiIcon::Today, 18.0, view_label("Heute"), false)
                        .on_hover_text("Zum heutigen Datum springen")
                        .clicked()
                    {
                        self.select_date(Local::now().date_naive());
                    }

                    ui.separator();

                    // Dropdown-Menü für die Ansicht-Umschaltung
                    #[derive(Clone, Copy, PartialEq, Hash)]
                    enum ViewMode {
                        Notes,
                        Calendar,
                        Wiki,
                        Chat,
                        Ki,
                        Projects,
                        Terminal,
                    }
                    let current_view = if self.config.show_calendar {
                        ViewMode::Calendar
                    } else if self.config.show_wiki {
                        ViewMode::Wiki
                    } else if self.config.show_chat {
                        ViewMode::Chat
                    } else if self.config.show_ki {
                        ViewMode::Ki
                    } else if self.config.show_mindmap {
                        ViewMode::Projects
                    } else if self.config.show_terminal {
                        ViewMode::Terminal
                    } else {
                        ViewMode::Notes
                    };
                    let views: &[(ViewMode, UiIcon, &'static str, &'static str)] = &[
                        (
                            ViewMode::Notes,
                            UiIcon::SidebarOverview,
                            "Notizen",
                            "Klassische Notiz-Ansicht mit Tagesliste",
                        ),
                        (
                            ViewMode::Calendar,
                            UiIcon::CalendarDays,
                            "Kalender",
                            "Monatskalender mit Terminen und Notizen",
                        ),
                        (
                            ViewMode::Wiki,
                            UiIcon::Book,
                            "Wissen",
                            "Wissensdatenbank: Artikel mit Markdown und [[Wikilinks]]",
                        ),
                        (
                            ViewMode::Chat,
                            UiIcon::MessageCircle,
                            "Chat",
                            "Team-Chat im lokalen Netzwerk",
                        ),
                        (
                            ViewMode::Ki,
                            UiIcon::Smile,
                            "KI-Chat",
                            "Chat mit lokalem KI-Modell (Ollama)",
                        ),
                        (
                            ViewMode::Projects,
                            UiIcon::Users,
                            "Projekte",
                            "Gemeinsame Mindmap-Projekte",
                        ),
                        (
                            ViewMode::Terminal,
                            UiIcon::Terminal,
                            "Terminal",
                            "Lokales Terminal mit PowerShell",
                        ),
                    ];
                    let (cur_icon, cur_label) = views
                        .iter()
                        .find(|(m, ..)| *m == current_view)
                        .map(|(_, i, l, _)| (*i, *l))
                        .unwrap_or((UiIcon::SidebarOverview, "Notizen"));
                    let mut selected_view: Option<ViewMode> = None;
                    egui::ComboBox::from_id_salt("view_switcher")
                        .selected_text(RichText::new(cur_label).size(13.5).strong())
                        .show_ui(ui, |ui| {
                            ui.set_min_width(200.0);
                            for (mode, icon, label, tooltip) in views {
                                let resp = ui
                                    .horizontal(|ui| {
                                        draw_ui_icon(ui, 16.0, *icon, None);
                                        ui.selectable_label(*mode == current_view, *label)
                                    })
                                    .inner
                                    .on_hover_text(*tooltip);
                                if resp.clicked() {
                                    selected_view = Some(*mode);
                                    ui.close_menu();
                                }
                            }
                        });
                    // Reagiere auf Auswahl (außerhalb des Closures, damit self mutierbar)
                    if let Some(mode) = selected_view {
                        match mode {
                            ViewMode::Notes => {
                                self.config.show_calendar = false;
                                self.config.show_wiki = false;
                                self.config.show_chat = false;
                                self.config.show_terminal = false;
                                self.config.show_mindmap = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                            }
                            ViewMode::Calendar => {
                                self.config.show_calendar = true;
                                self.config.show_wiki = false;
                                self.config.show_chat = false;
                                self.config.show_terminal = false;
                                self.config.show_mindmap = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                                let selected = self.selected_date;
                                self.select_date(selected);
                            }
                            ViewMode::Wiki => {
                                self.config.show_wiki = true;
                                self.config.show_calendar = false;
                                self.config.show_chat = false;
                                self.config.show_terminal = false;
                                self.config.show_mindmap = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                                self.refresh_wiki();
                            }
                            ViewMode::Chat => {
                                self.config.show_chat = true;
                                self.config.show_calendar = false;
                                self.config.show_wiki = false;
                                self.config.show_terminal = false;
                                self.config.show_mindmap = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                            }
                            ViewMode::Projects => {
                                self.config.show_mindmap = true;
                                self.config.show_calendar = false;
                                self.config.show_wiki = false;
                                self.config.show_chat = false;
                                self.config.show_terminal = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                            }
                            ViewMode::Terminal => {
                                self.config.show_terminal = true;
                                self.config.show_calendar = false;
                                self.config.show_wiki = false;
                                self.config.show_chat = false;
                                self.config.show_mindmap = false;
                                self.config.show_ki = false;
                                self.save_config_with_status();
                            }
                            ViewMode::Ki => {
                                self.config.show_ki = true;
                                self.config.show_calendar = false;
                                self.config.show_wiki = false;
                                self.config.show_chat = false;
                                self.config.show_terminal = false;
                                self.config.show_mindmap = false;
                                self.save_config_with_status();
                            }
                        }
                    }
                    // Icon des aktuellen Views neben dem Dropdown anzeigen
                    draw_ui_icon(ui, 16.0, cur_icon, Some(p.text_muted));

                    // Toggle für die KI-Seitenleiste (nur in der Notizen-Ansicht).
                    if current_view == ViewMode::Notes {
                        let tint = if self.config.ki_sidebar {
                            p.accent
                        } else {
                            p.text_muted
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("KI").size(12.0).strong().color(tint),
                                )
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                            )
                            .on_hover_text(if self.config.ki_sidebar {
                                "KI-Seitenleiste ausblenden"
                            } else {
                                "KI-Seitenleiste einblenden"
                            })
                            .clicked()
                        {
                            self.config.ki_sidebar = !self.config.ki_sidebar;
                            self.save_config_with_status();
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        // Suche in der Top-Bar (nur in Notizen-/Kalender-Ansicht)
                        if !self.config.show_wiki
                            && !self.config.show_chat
                            && !self.config.show_ki
                            && !self.config.show_mindmap
                            && !self.config.show_terminal
                        {
                            Frame::new()
                                .fill(p.bg_input)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        draw_ui_icon(ui, 15.0, UiIcon::Search, Some(p.text_muted));
                                        let resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.search_query)
                                                .id(egui::Id::new("left_search_input"))
                                                .frame(false)
                                                .hint_text("Suchen... (Strg+F)")
                                                .desired_width(160.0),
                                        );
                                        if resp.changed() {
                                            // Tippen in der Suche beendet einen aktiven Tag-Filter.
                                            self.active_tag = None;
                                            self.search_refresh_pending = true;
                                            self.search_last_input = Instant::now();
                                            ctx.request_repaint_after(Duration::from_millis(300));
                                        }
                                        if !self.search_query.is_empty()
                                            && icon_only_button(
                                                ui,
                                                p,
                                                UiIcon::Clear,
                                                13.0,
                                                Vec2::splat(22.0),
                                                Some(p.text_muted),
                                                p.bg_hover,
                                                "Suche leeren",
                                            )
                                            .clicked()
                                        {
                                            self.search_query.clear();
                                            self.search_refresh_pending = true;
                                            self.search_last_input = Instant::now();
                                            ctx.request_repaint_after(Duration::from_millis(300));
                                        }
                                    });
                                });
                            ui.add_space(6.0);
                        }
                        if icon_button(ui, p, UiIcon::Help, 18.0, view_label("Hilfe"), false)
                            .on_hover_text("Hilfethemen, Changelog und Lizenz")
                            .clicked()
                        {
                            self.show_help = true;
                        }
                        if icon_button(
                            ui,
                            p,
                            UiIcon::Settings,
                            18.0,
                            view_label("Einstellungen"),
                            false,
                        )
                        .on_hover_text("Einstellungen öffnen")
                        .clicked()
                        {
                            self.settings_db_path_input =
                                self.config.db_path.to_string_lossy().to_string();
                            self.settings_error = None;
                            self.show_settings = true;
                        }
                        if icon_button(
                            ui,
                            p,
                            UiIcon::Refresh,
                            18.0,
                            view_label("Aktualisieren"),
                            false,
                        )
                        .on_hover_text("Daten neu laden (F5)")
                        .clicked()
                        {
                            if self.db.is_none() {
                                let db_path = self.config.db_path.clone();
                                self.connect_db(&db_path);
                            } else {
                                self.refresh_all();
                                self.set_status("Datenbank aktualisiert.", false);
                            }
                        }
                    });
                });
            });
    }

    fn render_left_panel(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::SidePanel::left("date_hierarchy_panel")
            .resizable(true)
            .default_width(310.0)
            .min_width(250.0)
            .max_width(460.0)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_ui_icon(ui, 20.0, UiIcon::SidebarOverview, None);
                    ui.label(
                        RichText::new("Übersicht")
                            .size(FONT_PANEL_HEADING)
                            .strong()
                            .color(p.text_primary),
                    );
                });
                ui.add_space(12.0);

                // Symbolfilter als Dropdown
                let mut filter_changed = false;
                let svg_set = crate::symbols::active_symbol_set().is_svg();
                let current_label = self
                    .symbol_filter
                    .as_deref()
                    .and_then(|icon| SYMBOLS.iter().find(|s| s.icon == icon))
                    .map(|s| {
                        if svg_set {
                            s.label.to_string()
                        } else {
                            format!("{} {}", s.icon, s.label)
                        }
                    })
                    .unwrap_or_else(|| "Alle Symbole".to_string());
                Frame::new()
                    .fill(p.bg_input)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        egui::ComboBox::from_id_salt("symbol_filter_dropdown")
                            .selected_text(RichText::new(&current_label).size(13.5))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(self.symbol_filter.is_none(), "Alle Symbole")
                                    .clicked()
                                {
                                    self.symbol_filter = None;
                                    filter_changed = true;
                                }
                                ui.separator();
                                for sym in SYMBOLS {
                                    let active = self.symbol_filter.as_deref() == Some(sym.icon);
                                    // Zeile mit vertikal zentriertem Symbol + Label:
                                    // Symbol und Text als ein String würden über eine
                                    // gemeinsame Baseline laufen und versetzt wirken.
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 24.0),
                                        Sense::click(),
                                    );
                                    if active {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(6),
                                            p.accent_soft,
                                        );
                                    } else if response.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(6),
                                            p.bg_hover,
                                        );
                                    }
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new()
                                            .max_rect(rect.shrink2(Vec2::new(8.0, 0.0)))
                                            .layout(egui::Layout::left_to_right(
                                                egui::Align::Center,
                                            ))
                                            .sense(Sense::hover()),
                                        |ui| {
                                            draw_inline_symbol(ui, p, sym.icon, 14.0);
                                            ui.add_space(8.0);
                                            let mut label = RichText::new(sym.label).size(13.5);
                                            if active {
                                                label = label.strong().color(p.accent_text);
                                            }
                                            ui.label(label);
                                        },
                                    );
                                    if response.clicked() {
                                        if active {
                                            self.symbol_filter = None;
                                        } else {
                                            self.symbol_filter = Some(sym.icon.to_string());
                                        }
                                        filter_changed = true;
                                    }
                                }
                            });
                    });

                if filter_changed {
                    // Symbol- und Tag-Filter schließen sich gegenseitig aus.
                    self.active_tag = None;
                    self.search_refresh_pending = true;
                    self.search_last_input = Instant::now();
                    ctx.request_repaint_after(std::time::Duration::from_millis(300));
                }

                ui.add_space(12.0);
                ui.separator();

                // Tag-Cloud (#Hashtags aus den Notizinhalten).
                tag_cloud_ui::render_tag_cloud(self, ui, p);

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(10.0);

                let filtering = !self.search_query.trim().is_empty()
                    || self.symbol_filter.is_some()
                    || self.active_tag.is_some();

                if filtering {
                    let active_filter_desc = {
                        let mut parts: Vec<String> = Vec::new();
                        if let Some(sym) = self.symbol_filter.as_deref() {
                            parts.push(sym.to_string());
                        }
                        if let Some(tag) = self.active_tag.as_deref() {
                            parts.push(format!("#{tag}"));
                        }
                        let q = self.search_query.trim();
                        if !q.is_empty() {
                            parts.push(format!("„{q}“"));
                        }
                        if parts.is_empty() {
                            String::new()
                        } else {
                            format!(" — Filter: {}", parts.join(", "))
                        }
                    };
                    let hit_heading = if self.search_results.len() >= 200 {
                        format!("Treffer (200+, Limit erreicht){active_filter_desc}")
                    } else {
                        format!(
                            "Treffer ({}){active_filter_desc}",
                            self.search_results.len()
                        )
                    };
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(hit_heading)
                                    .size(12.5)
                                    .strong()
                                    .color(p.text_muted),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let mut sort_changed = false;
                            egui::ComboBox::from_id_salt("search_sort_combo")
                                .selected_text(self.config.search_sort.label())
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for &s in SearchSort::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut self.config.search_sort,
                                                s,
                                                s.label(),
                                            )
                                            .changed()
                                        {
                                            sort_changed = true;
                                        }
                                    }
                                })
                                .response
                                .on_hover_text("Sortierung der Treffer");
                            if sort_changed {
                                self.save_config_with_status();
                                let mut hits = std::mem::take(&mut self.search_results);
                                sort_search_results(&mut hits, self.config.search_sort);
                                self.search_results = hits;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let mut jump_to: Option<NaiveDate> = None;
                    let mut search_note_delete: Option<PendingNoteDelete> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("search_results_scroll")
                        .show(ui, |ui| {
                            if self.search_results.is_empty() {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Keine passenden Notizen gefunden.")
                                            .color(p.text_muted),
                                    );
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Filter zurücksetzen").size(12.5),
                                            )
                                            .corner_radius(CornerRadius::same(8)),
                                        )
                                        .on_hover_text("Suchtext und Symbolfilter zurücksetzen")
                                        .clicked()
                                    {
                                        self.search_query.clear();
                                        self.symbol_filter = None;
                                        self.refresh_search_results();
                                    }
                                });
                            }
                            for note in &self.search_results {
                                let preview_line = note.content.lines().next().unwrap_or("").trim();
                                let term = self.search_query.trim();
                                let preview = build_search_snippet(preview_line, term, 44);
                                let is_sel = note.note_date == self.selected_date;
                                let bg = if is_sel { p.accent_soft } else { p.bg_card };
                                let border = if is_sel { p.accent } else { p.border_subtle };

                                let resp = Frame::new()
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            draw_symbol_icon(ui, p, 24.0, &note.symbol);
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} • {}",
                                                        note.note_date.format("%d.%m.%Y"),
                                                        note.note_time.format("%H:%M")
                                                    ))
                                                    .size(12.5)
                                                    .strong()
                                                    .color(if is_sel {
                                                        p.accent_text
                                                    } else {
                                                        p.text_primary
                                                    }),
                                                );
                                                render_snippet_with_highlight(
                                                    ui,
                                                    &preview,
                                                    self.search_query.trim(),
                                                    p,
                                                );
                                            });
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("Notiz {}: {}", note.note_date, preview),
                                    )
                                });
                                if resp.clicked() {
                                    jump_to = Some(note.note_date);
                                }
                                resp.context_menu(|ui| {
                                    if custom_icon_button(
                                        ui,
                                        p,
                                        UiIcon::Delete,
                                        16.0,
                                        Some(p.danger),
                                        "Notiz löschen",
                                        Color32::TRANSPARENT,
                                        p.danger_soft,
                                        Stroke::NONE,
                                        Stroke::NONE,
                                        p.danger,
                                        8,
                                    )
                                    .clicked()
                                    {
                                        search_note_delete = Some(PendingNoteDelete {
                                            id: note.id,
                                            date_label: format!(
                                                "{} • {}",
                                                note.note_date.format("%d.%m.%Y"),
                                                note.note_time.format("%H:%M")
                                            ),
                                            preview: preview.clone(),
                                        });
                                        ui.close_menu();
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        });
                    if let Some(d) = jump_to {
                        self.select_date(d);
                    }
                    if let Some(pending) = search_note_delete {
                        self.pending_note_delete = Some(pending);
                    }
                } else {
                    // Date jump bar
                    ui.horizontal(|ui| {
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::PrevDay,
                            18.0,
                            Vec2::splat(32.0),
                            Some(p.accent),
                            p.bg_hover,
                            "Vorheriger Tag",
                        )
                        .clicked()
                        {
                            if let Some(prev) = self.selected_date.pred_opt() {
                                self.select_date(prev);
                            }
                        }
                        // Beide 32px-Buttons und die Abstaende mit einrechnen, sonst
                        // wird die Zeile breiter als das Panel und das Resize springt zurueck.
                        let jump_w = (ui.available_width()
                            - 32.0
                            - 32.0
                            - 2.0 * ui.spacing().item_spacing.x)
                            .max(95.0);
                        // Rote Umrandung bei ungültiger Eingabe (Inline-Feedback
                        // statt nur einer Statusleiste weit unten).
                        let invalid_now = self.date_jump_invalid;
                        let resp = if invalid_now {
                            let prev_stroke = ui.visuals_mut().widgets.inactive.bg_stroke;
                            ui.visuals_mut().widgets.inactive.bg_stroke =
                                Stroke::new(1.3_f32, p.danger);
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.date_jump_input)
                                    .id(egui::Id::new("date_jump_input"))
                                    .desired_width(jump_w)
                                    .hint_text("JJJJ-MM-TT"),
                            );
                            ui.visuals_mut().widgets.inactive.bg_stroke = prev_stroke;
                            r
                        } else {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.date_jump_input)
                                    .id(egui::Id::new("date_jump_input"))
                                    .desired_width(jump_w)
                                    .hint_text("JJJJ-MM-TT"),
                            )
                        };
                        if resp.changed() {
                            self.date_jump_invalid = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            match NaiveDate::parse_from_str(self.date_jump_input.trim(), "%Y-%m-%d")
                            {
                                Ok(d) => self.select_date(d),
                                Err(_) => {
                                    self.date_jump_invalid = true;
                                    self.set_status(
                                        "Ungültiges Datum (Format JJJJ-MM-TT, z. B. 2026-12-02).",
                                        true,
                                    );
                                }
                            }
                        }
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::NextDay,
                            18.0,
                            Vec2::splat(32.0),
                            Some(p.accent),
                            p.bg_hover,
                            "Nächster Tag",
                        )
                        .clicked()
                        {
                            if let Some(next) = self.selected_date.succ_opt() {
                                self.select_date(next);
                            }
                        }
                    });

                    ui.add_space(10.0);
                    let overview_newest_first =
                        self.config.overview_sort == OverviewSort::NewestFirst;
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("Chronologische Übersicht")
                                    .size(12.5)
                                    .strong()
                                    .color(p.text_muted),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let sort_icon = if overview_newest_first {
                                UiIcon::SortDesc
                            } else {
                                UiIcon::SortAsc
                            };
                            let sort_tip = format!(
                                "Sortierung: {} (klicken zum Umschalten)",
                                self.config.overview_sort.label()
                            );
                            if icon_only_button(
                                ui,
                                p,
                                sort_icon,
                                15.0,
                                Vec2::new(28.0, 24.0),
                                None,
                                p.bg_hover,
                                &sort_tip,
                            )
                            .clicked()
                            {
                                self.config.overview_sort = if overview_newest_first {
                                    OverviewSort::OldestFirst
                                } else {
                                    OverviewSort::NewestFirst
                                };
                                self.save_config_with_status();
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Heute").size(12.0).strong())
                                        .fill(p.accent_soft)
                                        .stroke(Stroke::new(1.0_f32, p.accent_border))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(48.0, 24.0)),
                                )
                                .on_hover_text("Zum heutigen Datum springen")
                                .clicked()
                            {
                                let today = Local::now().date_naive();
                                self.select_date(today);
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // Build hierarchy: Year (desc) -> Month (desc) -> Days (desc)
                    let mut tree: BTreeMap<i32, BTreeMap<u32, Vec<DaySummary>>> = BTreeMap::new();
                    let today = Local::now().date_naive();
                    let mut has_selected = false;

                    for s in &self.date_summaries {
                        if s.date == self.selected_date {
                            has_selected = true;
                        }
                        tree.entry(s.date.year())
                            .or_default()
                            .entry(s.date.month())
                            .or_default()
                            .push(s.clone());
                    }

                    // Ensure selected_date appears in the tree even if empty so user sees where they are
                    if !has_selected {
                        tree.entry(self.selected_date.year())
                            .or_default()
                            .entry(self.selected_date.month())
                            .or_default()
                            .push(DaySummary {
                                date: self.selected_date,
                                count: 0,
                            });
                    }

                    let mut clicked_date: Option<NaiveDate> = None;
                    let mut day_delete_request: Option<(NaiveDate, usize)> = None;

                    egui::ScrollArea::vertical()
                        .id_salt("date_tree_scroll")
                        .show(ui, |ui| {
                            let mut year_entries: Vec<(&i32, &BTreeMap<u32, Vec<DaySummary>>)> =
                                tree.iter().collect();
                            if overview_newest_first {
                                year_entries.reverse();
                            }
                            for (&year, months) in year_entries {
                                let year_total: usize = months
                                    .values()
                                    .flat_map(|days| days.iter())
                                    .map(|d| d.count)
                                    .sum();
                                let year_open = self.expanded_years.contains(&year);
                                let year_arrow = if year_open { "▾" } else { "▸" };
                                if sidebar_tree_row(
                                    ui,
                                    p,
                                    &format!("{year_arrow}  {year}"),
                                    year_total,
                                    None,
                                    false,
                                    FONT_TREE_ROW,
                                    true,
                                    30.0,
                                )
                                .clicked()
                                {
                                    if year_open {
                                        self.expanded_years.remove(&year);
                                    } else {
                                        self.expanded_years.insert(year);
                                    }
                                }

                                if year_open {
                                    ui.indent(format!("yr_{year}"), |ui| {
                                        let mut month_entries: Vec<(&u32, &Vec<DaySummary>)> =
                                            months.iter().collect();
                                        if overview_newest_first {
                                            month_entries.reverse();
                                        }
                                        for (&month, days) in month_entries {
                                            let month_total: usize =
                                                days.iter().map(|d| d.count).sum();
                                            let month_open =
                                                self.expanded_months.contains(&(year, month));
                                            let m_arrow = if month_open { "▾" } else { "▸" };
                                            let m_name = german_month_name(month);

                                            if sidebar_tree_row(
                                                ui,
                                                p,
                                                &format!("{m_arrow}  {m_name}"),
                                                month_total,
                                                None,
                                                false,
                                                FONT_TREE_ROW_SUB,
                                                false,
                                                28.0,
                                            )
                                            .clicked()
                                            {
                                                if month_open {
                                                    self.expanded_months.remove(&(year, month));
                                                } else {
                                                    self.expanded_months.insert((year, month));
                                                }
                                            }

                                            if month_open {
                                                let mut sorted_days = days.clone();
                                                if overview_newest_first {
                                                    sorted_days
                                                        .sort_by_key(|a| std::cmp::Reverse(a.date));
                                                } else {
                                                    sorted_days.sort_by_key(|a| a.date);
                                                }
                                                ui.indent(format!("mo_{year}_{month}"), |ui| {
                                                    for day in sorted_days {
                                                        let is_sel = day.date == self.selected_date;
                                                        let is_today = day.date == today;
                                                        let wd =
                                                            german_weekday_name(day.date.weekday());
                                                        let short_wd: String =
                                                            wd.chars().take(2).collect();
                                                        let label = format!(
                                                            "{} ({short_wd})",
                                                            day.date.format("%d.%m."),
                                                        );
                                                        let badge = if is_today {
                                                            Some("Heute")
                                                        } else {
                                                            None
                                                        };
                                                        let day_response = sidebar_tree_row(
                                                            ui,
                                                            p,
                                                            &label,
                                                            day.count,
                                                            badge,
                                                            is_sel,
                                                            FONT_TREE_ROW_SUB,
                                                            is_sel,
                                                            29.0,
                                                        );
                                                        if day_response.clicked() {
                                                            clicked_date = Some(day.date);
                                                        }
                                                        if day.count > 0 {
                                                            day_response.context_menu(|ui| {
                                                                let label = format!(
                                                                    "Alle Notizen ({}) löschen",
                                                                    day.count
                                                                );
                                                                if custom_icon_button(
                                                                    ui,
                                                                    p,
                                                                    UiIcon::Delete,
                                                                    16.0,
                                                                    Some(p.danger),
                                                                    &label,
                                                                    Color32::TRANSPARENT,
                                                                    p.danger_soft,
                                                                    Stroke::NONE,
                                                                    Stroke::NONE,
                                                                    p.danger,
                                                                    8,
                                                                )
                                                                .clicked()
                                                                {
                                                                    day_delete_request =
                                                                        Some((day.date, day.count));
                                                                    ui.close_menu();
                                                                }
                                                            });
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                    });
                                }
                            }
                        });

                    if let Some(d) = clicked_date {
                        self.select_date(d);
                    }
                    if let Some((d, count)) = day_delete_request {
                        self.select_date(d);
                        self.pending_day_delete = Some((d, count));
                    }
                }
            });
    }

    fn render_right_panel(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg_main)
                    .inner_margin(Margin::symmetric(28, 22)),
            )
            .show(ctx, |ui| {
                // Header
                let weekday = german_weekday_name(self.selected_date.weekday());
                let month = german_month_name(self.selected_date.month());
                let date_title = format!(
                    "{weekday}, {}. {month} {}",
                    self.selected_date.day(),
                    self.selected_date.year()
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(date_title)
                            .size(28.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(8.0);
                    let count_text = if self.day_notes.len() == 1 {
                        "1 Eintrag".to_string()
                    } else {
                        format!("{} Einträge", self.day_notes.len())
                    };
                    render_pill(ui, &count_text, 13.0, p.accent_text, p.accent_soft, Some(p.accent_border));

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let (sort_icon, sort_label) = if self.config.sort_newest_first {
                            (UiIcon::SortDesc, "Neueste zuerst")
                        } else {
                            (UiIcon::SortAsc, "Älteste zuerst")
                        };
                        if icon_button(ui, p, sort_icon, 17.5, sort_label, false).clicked() {
                            self.config.sort_newest_first = !self.config.sort_newest_first;
                            self.save_config_with_status();
                            self.refresh_all();
                        }
                    });
                });

                ui.add_space(20.0);

                // Composer Card
                Frame::new()
                    .fill(p.bg_card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(p.shadow)
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            draw_ui_icon(ui, 18.0, UiIcon::Clock, None);
                            if add_invalidable_text_edit(
                                ui,
                                p,
                                self.composer_invalid_time,
                                egui::TextEdit::singleline(&mut self.new_time_str)
                                    .desired_width(62.0),
                            )
                            .changed()
                            {
                                self.composer_invalid_time = false;
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Jetzt").size(13.0))
                                        .corner_radius(CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                self.new_time_str = Local::now().format("%H:%M").to_string();
                            }

                            if icon_button(ui, p, UiIcon::Edit, 17.0, "Editor-Fenster", false)
                                .on_hover_text(
                                    "Notiz im frei vergrößerbaren Editor-Fenster schreiben",
                                )
                                .clicked()
                            {
                                self.open_editor_window(EditorWindowTarget::Composer);
                            }

                            ui.separator();

                            // Active symbol preview pill
                            Frame::new()
                                .fill(p.accent_soft)
                                .stroke(Stroke::new(1.0_f32, p.accent_border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        draw_symbol_icon(ui, p, 21.0, &self.new_symbol);
                                        ui.label(
                                            RichText::new(symbol_label(&self.new_symbol))
                                                .size(13.0)
                                                .strong()
                                                .color(p.accent_text),
                                        );
                                    });
                                });
                        });

                        ui.add_space(14.0);

                        // Large symbol picker row
                        render_symbol_picker(
                            ui,
                            p,
                            &mut self.new_symbol,
                            Vec2::splat(38.0),
                            25.0,
                            p.bg_input,
                        );

                        ui.add_space(14.0);

                        // Code-Sprache wählen (leer = normale Markdown-Notiz)
                        ui.horizontal(|ui| {
                            draw_ui_icon(ui, 16.0, UiIcon::Document, None);
                            ui.label(
                                RichText::new("Sprache:")
                                    .size(13.0)
                                    .color(p.text_muted),
                            );
                            render_code_language_picker(
                                ui,
                                "composer_code_language",
                                &mut self.new_code_language,
                            );
                            if !self.new_code_language.is_empty() {
                                ui.label(
                                    RichText::new("Code-Editor aktiv (Syntax-Hervorhebung)")
                                        .size(12.0)
                                        .color(p.accent_text),
                                );
                            }
                        });

                        ui.add_space(10.0);

                        if self.new_code_language.is_empty() {
                            self.render_template_picker(ui, p);
                            ui.add_space(4.0);
                            Frame::new()
                                .fill(p.bg_input)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    let editor_resp = ui.add(
                                        egui::TextEdit::multiline(&mut self.new_content)
                                            .frame(false)
                                            .desired_rows(3)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("Neue Tagesnotiz schreiben... (Markdown unterstützt, Strg+Enter zum Speichern)"),
                                    );

                                    if editor_resp.has_focus()
                                        && ui.input(|i| {
                                            i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                                        })
                                    {
                                        self.save_new_note();
                                    }
                                });
                        } else {
                            let colors = CodeColors::from_palette(
                                p.is_dark,
                                p.accent,
                                p.success,
                                p.text_muted,
                                p.text_primary,
                            );
                            let code_resp = code_editor::code_edit_box(
                                ui,
                                "composer_code_editor",
                                &self.new_code_language,
                                &mut self.new_content,
                                &colors,
                                8,
                                "Code einfügen... (Strg+Enter zum Speichern)",
                            );
                            if code_resp.has_focus()
                                && ui.input(|i| {
                                    i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                                })
                            {
                                self.save_new_note();
                            }
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if icon_button(ui, p, UiIcon::Paste, 17.0, "Einfügen", false)
                                .on_hover_text(
                                    "Text aus der Zwischenablage einfügen (ein Bild wird als Anhang hinzugefügt)",
                                )
                                .clicked()
                            {
                                self.paste_clipboard_text(PasteTarget::Composer);
                            }
                            if icon_button(ui, p, UiIcon::Paperclip, 17.0, "Anhang", false)
                                .on_hover_text(
                                    "Bilder, PDFs und andere Dokumente anhängen",
                                )
                                .clicked()
                            {
                                self.handle_add_pending_attachments();
                            }
                            ui.label(
                                RichText::new(
                                    "Tipp: # Überschrift, - Liste, [ ] Aufgabe, **Fett**, `Code`",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if primary_icon_button(
                                    ui,
                                    p,
                                    UiIcon::Save,
                                    18.5,
                                    "Notiz speichern",
                                )
                                .clicked()
                                {
                                    self.save_new_note();
                                }
                            });
                        });

                        // Pending composer attachments
                        if !self.pending_attachments.is_empty() {
                            ui.add_space(8.0);
                            let mut remove_idx: Option<usize> = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for (idx, pending) in
                                    self.pending_attachments.iter().enumerate()
                                {
                                    let (icon, kind_label) = match pending.kind {
                                        AttachmentKind::Image => (UiIcon::Picture, "Bild"),
                                        AttachmentKind::Document => (UiIcon::Document, "Dokument"),
                                    };
                                    Frame::new()
                                        .fill(p.bg_input)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(8, 5))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                draw_ui_icon(ui, 16.0, icon, None);
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(&pending.file_name)
                                                            .size(12.0)
                                                            .strong()
                                                            .color(p.text_primary),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{kind_label} • {}",
                                                            format_size(pending.data.len() as i64)
                                                        ))
                                                        .size(10.5)
                                                        .color(p.text_muted),
                                                    );
                                                });
                                                if icon_only_button(
                                                    ui,
                                                    p,
                                                    UiIcon::Clear,
                                                    12.0,
                                                    Vec2::new(22.0, 22.0),
                                                    Some(p.danger),
                                                    p.danger_soft,
                                                    "Anhang entfernen",
                                                )
                                                .clicked()
                                                {
                                                    remove_idx = Some(idx);
                                                }
                                            });
                                        });
                                }
                            });
                            if let Some(idx) = remove_idx {
                                self.pending_attachments.remove(idx);
                            }
                        }
                    });

                ui.add_space(16.0);

                // Notes List
                let notes_snapshot = self.day_notes.clone();
                let mut action_delete: Option<PendingNoteDelete> = None;
                let mut action_save_edit: Option<i64> = None;
                let mut action_copy: Option<String> = None;
                let mut action_attach: Option<i64> = None;
                let mut action_open_attachment: Option<i64> = None;
                let mut action_delete_attachment: Option<i64> = None;
                let mut action_edit_note: Option<Note> = None;
                let mut action_open_editor: Option<Note> = None;
                let mut action_export_note: Option<(Note, NoteExportFormat)> = None;
                let mut action_history_note: Option<Note> = None;

                egui::ScrollArea::vertical()
                    .id_salt("day_notes_scroll")
                    .show(ui, |ui| {
                        if notes_snapshot.is_empty() {
                            ui.add_space(40.0);
                            Frame::new()
                                .fill(p.bg_card)
                                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(40))
                                .show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        Frame::new()
                                            .fill(p.accent_soft)
                                            .corner_radius(CornerRadius::same(20))
                                            .inner_margin(Margin::same(18))
                                            .show(ui, |ui| {
                                                draw_symbol_icon(ui, p, 48.0, "📝");
                                            });
                                        ui.add_space(16.0);
                                        ui.label(
                                            RichText::new("Noch keine Notizen für diesen Tag")
                                                .size(18.0)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(
                                                "Erstelle oben eine neue Notiz mit dem Composer oder importiere eine .md-Datei.",
                                            )
                                            .size(14.0)
                                            .color(p.text_muted),
                                        );
                                    });
                                });
                            return;
                        }

                        for note in &notes_snapshot {
                            let is_editing = self.editing_id == Some(note.id);
                            // Karten-Klickbereich VOR den Kopfzeilen-Buttons
                            // registrieren: egui gibt bei überlappenden Widgets
                            // den Klick an das zuletzt registrierte Widget.
                            // Erst nach dem Frame interagieren würde alle Klicks
                            // auf die Buttons schlucken. Der Rechteckbereich kommt
                            // aus dem vorherigen Frame (Positionen sind stabil).
                            let card_hit_id = ui.id().with(("note_card_hit", note.id));
                            let card_hit_rect = self
                                .note_card_rects
                                .get(&note.id)
                                .copied()
                                .unwrap_or(Rect::NOTHING);
                            let card_resp =
                                ui.interact(card_hit_rect, card_hit_id, Sense::click());
                            let card_frame = Frame::new()
                                .fill(p.bg_card)
                                .stroke(Stroke::new(
                                    if is_editing { 1.6_f32 } else { 1.0_f32 },
                                    if is_editing { p.accent } else { p.border_subtle },
                                ))
                                .corner_radius(CornerRadius::same(12))
                                .shadow(p.shadow)
                                .inner_margin(Margin::symmetric(18, 16));
                            let note_response = card_frame
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_space(10.0);
                                        // Kleineres Symbol-Badge
                                        let (badge_rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(36.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect(
                                            badge_rect,
                                            CornerRadius::same(9),
                                            p.accent_soft,
                                            Stroke::new(1.0_f32, p.accent_border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let icon_rect = Rect::from_center_size(
                                            badge_rect.center(),
                                            Vec2::splat(23.0),
                                        );
                                        paint_symbol_icon(ui.painter(), icon_rect, &note.symbol, p.accent_text);

                                        ui.add_space(6.0);

                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(symbol_label(&note.symbol))
                                                        .size(15.0)
                                                        .strong()
                                                        .color(p.text_primary),
                                                );
                                                Frame::new()
                                                    .fill(p.accent_soft)
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(8, 3))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 5.0;
                                                            draw_ui_icon(
                                                                ui,
                                                                14.0,
                                                                UiIcon::Clock,
                                                                None,
                                                            );
                                                            ui.label(
                                                                RichText::new(
                                                                    note.note_time
                                                                        .format("%H:%M")
                                                                        .to_string(),
                                                                )
                                                                .size(12.5)
                                                                .strong()
                                                                .color(p.accent_text),
                                                            );
                                                        });
                                                    });
                                            });
                                            if self.config.show_author && !note.author.is_empty() {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    draw_ui_icon(ui, 13.0, UiIcon::User, None);
                                                    ui.label(
                                                        RichText::new(&note.author)
                                                            .size(12.0)
                                                            .color(p.text_muted),
                                                    );
                                                });
                                            }
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                // Hover-Reveal: Aktions-Buttons nur bei Hover oder Editing sichtbar
                                                let card_hovered = ui.rect_contains_pointer(card_hit_rect);
                                                let show_actions = card_hovered || is_editing;
                                                if show_actions {
                                                    if icon_only_button(
                                                        ui,
                                                        p,
                                                        UiIcon::Paperclip,
                                                        17.5,
                                                        Vec2::new(34.0, 32.0),
                                                        None,
                                                        p.bg_hover,
                                                        "Bilder/PDFs/Dokumente anhängen",
                                                    )
                                                    .clicked()
                                                    {
                                                        action_attach = Some(note.id);
                                                    }
                                                    if icon_only_button(
                                                        ui,
                                                        p,
                                                        UiIcon::Delete,
                                                        18.5,
                                                        Vec2::new(34.0, 32.0),
                                                        Some(p.danger),
                                                        p.danger_soft,
                                                        "Notiz löschen",
                                                    )
                                                    .clicked()
                                                    {
                                                        action_delete = Some(PendingNoteDelete {
                                                            id: note.id,
                                                            date_label: format!(
                                                                "{} • {}",
                                                                note.note_date.format("%d.%m.%Y"),
                                                                note.note_time.format("%H:%M")
                                                            ),
                                                            preview: note
                                                                .content
                                                                .lines()
                                                                .next()
                                                                .unwrap_or("")
                                                                .chars()
                                                                .take(60)
                                                                .collect(),
                                                        });
                                                    }
                                                    if icon_only_button(
                                                        ui,
                                                        p,
                                                        UiIcon::Copy,
                                                        18.5,
                                                        Vec2::new(34.0, 32.0),
                                                        None,
                                                        p.bg_hover,
                                                        "In Zwischenablage kopieren",
                                                    )
                                                    .clicked()
                                                    {
                                                        action_copy = Some(note.content.clone());
                                                    }
                                                    if is_editing {
                                                        if ui
                                                            .add(
                                                                egui::Button::new("Abbrechen")
                                                                    .corner_radius(CornerRadius::same(RADIUS_BTN)),
                                                            )
                                                            .clicked()
                                                        {
                                                            self.request_discard_note_edit();
                                                        }
                                                    } else if icon_button(
                                                        ui,
                                                        p,
                                                        UiIcon::Edit,
                                                        17.0,
                                                        "Bearbeiten",
                                                        false,
                                                    )
                                                    .clicked()
                                                    {
                                                        self.begin_note_edit(note);
                                                        self.open_editor_window(
                                                            EditorWindowTarget::EditNote(note.id),
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                    });

                                    ui.add_space(10.0);

                                    if is_editing {
                                        ui.horizontal_wrapped(|ui| {
                                            draw_ui_icon(ui, 16.5, UiIcon::Clock, None);
                                            ui.label(
                                                RichText::new("Datum:")
                                                    .size(13.0)
                                                    .color(p.text_muted),
                                            );
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.edit_date_str,
                                                )
                                                .desired_width(96.0)
                                                .hint_text("JJJJ-MM-TT"),
                                            );
                                            ui.label(
                                                RichText::new("Uhrzeit:")
                                                    .size(13.0)
                                                    .color(p.text_muted),
                                            );
                                            if add_invalidable_text_edit(
                                                ui,
                                                p,
                                                self.edit_invalid_time,
                                                egui::TextEdit::singleline(&mut self.edit_time_str)
                                                    .desired_width(62.0),
                                            )
                                            .changed()
                                            {
                                                self.edit_invalid_time = false;
                                            }
                                            if icon_only_button(
                                                ui,
                                                p,
                                                UiIcon::Paste,
                                                15.0,
                                                Vec2::new(28.0, 26.0),
                                                None,
                                                p.bg_hover,
                                                "Text aus der Zwischenablage einfügen",
                                            )
                                            .clicked()
                                            {
                                                self.paste_clipboard_text(PasteTarget::Edit);
                                            }
                                            if icon_only_button(
                                                ui,
                                                p,
                                                UiIcon::Edit,
                                                15.0,
                                                Vec2::new(28.0, 26.0),
                                                None,
                                                p.bg_hover,
                                                "Im frei vergrößerbaren Editor-Fenster bearbeiten",
                                            )
                                            .clicked()
                                            {
                                                self.open_editor_window(
                                                    EditorWindowTarget::EditNote(note.id),
                                                );
                                            }
                                        });
                                        ui.add_space(8.0);
                                        render_symbol_picker(
                                            ui,
                                            p,
                                            &mut self.edit_symbol,
                                            Vec2::splat(36.0),
                                            23.5,
                                            p.bg_input,
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            draw_ui_icon(ui, 16.0, UiIcon::Document, None);
                                            ui.label(
                                                RichText::new("Sprache:")
                                                    .size(13.0)
                                                    .color(p.text_muted),
                                            );
                                            render_code_language_picker(
                                                ui,
                                                "edit_code_language",
                                                &mut self.edit_code_language,
                                            );
                                        });
                                        ui.add_space(6.0);
                                        if self.edit_code_language.is_empty() {
                                            Frame::new()
                                                .fill(p.bg_input)
                                                .stroke(Stroke::new(1.0_f32, p.border))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::symmetric(12, 10))
                                                .show(ui, |ui| {
                                                    let edit_resp = ui.add(
                                                        egui::TextEdit::multiline(
                                                            &mut self.edit_content,
                                                        )
                                                        .frame(false)
                                                        .desired_rows(4)
                                                        .desired_width(f32::INFINITY),
                                                    );
                                                    if edit_resp.changed() {
                                                        self.note_edit_dirty = true;
                                                    }
                                                    if edit_resp.has_focus()
                                                        && ui.input(|i| {
                                                            i.modifiers.ctrl
                                                                && i.key_pressed(egui::Key::Enter)
                                                        })
                                                    {
                                                        action_save_edit = Some(note.id);
                                                    }
                                                });
                                        } else {
                                            let colors = CodeColors::from_palette(
                                                p.is_dark,
                                                p.accent,
                                                p.success,
                                                p.text_muted,
                                                p.text_primary,
                                            );
                                            let code_resp = code_editor::code_edit_box(
                                                ui,
                                                "edit_code_editor",
                                                &self.edit_code_language,
                                                &mut self.edit_content,
                                                &colors,
                                                10,
                                                "Code bearbeiten... (Strg+Enter zum Speichern)",
                                            );
                                            if code_resp.changed() {
                                                self.note_edit_dirty = true;
                                            }
                                            if code_resp.has_focus()
                                                && ui.input(|i| {
                                                    i.modifiers.ctrl
                                                        && i.key_pressed(egui::Key::Enter)
                                                })
                                            {
                                                action_save_edit = Some(note.id);
                                            }
                                        }
                                        ui.add_space(8.0);
                                        if primary_icon_button(
                                            ui,
                                            p,
                                            UiIcon::Check,
                                            17.5,
                                            "Änderungen speichern",
                                        )
                                        .clicked()
                                        {
                                            action_save_edit = Some(note.id);
                                        }
                                    } else if !note.code_language.is_empty() {
                                        ui.horizontal(|ui| {
                                            draw_ui_icon(ui, 15.0, UiIcon::Document, None);
                                            Frame::new()
                                                .fill(p.accent_soft)
                                                .stroke(Stroke::new(1.0_f32, p.accent_border))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(8, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(code_editor::language_label(
                                                            &note.code_language,
                                                        ))
                                                        .size(11.5)
                                                        .strong()
                                                        .color(p.accent_text),
                                                    );
                                                });
                                        });
                                        ui.add_space(4.0);
                                        let colors = CodeColors::from_palette(
                                            p.is_dark,
                                            p.accent,
                                            p.success,
                                            p.text_muted,
                                            p.text_primary,
                                        );
                                        let code_expanded =
                                            self.preview_is_expanded("code", note.id);
                                        egui::ScrollArea::vertical()
                                            .max_height(if code_expanded { 900.0 } else { 320.0 })
                                            .id_salt(("code_preview", note.id))
                                            .show(ui, |ui| {
                                                code_editor::render_code_preview(
                                                    ui,
                                                    &note.code_language,
                                                    &note.content,
                                                    &colors,
                                                );
                                            });
                                        self.render_preview_toggle(ui, p, "code", note.id);
                                    } else {
                                        let clicked_todos =
                                            render_markdown_preview(ui, &note.content, p, true);
                                        if !clicked_todos.is_empty() {
                                            self.toggle_note_todos(note, &clicked_todos);
                                        }
                                    }

                                    if !is_editing {
                                        if let Some(atts) =
                                            self.note_attachments.get(&note.id).cloned()
                                        {
                                            if !atts.is_empty() {
                                                ui.add_space(8.0);
                                                render_attachments(
                                                    ui,
                                                    p,
                                                    &atts,
                                                    &mut self.attachment_textures,
                                                    &mut self.failed_image_attachments,
                                                    self.db.as_ref(),
                                                    &mut self.background_decodes,
                                                    &mut action_open_attachment,
                                                    &mut action_delete_attachment,
                                                );
                                            }
                                        }
                                    }
                                });
                            // Echtes Kartenrechteck für den Klickbereich im
                            // nächsten Frame sichern (ui.interact bootstrappt
                            // nicht selbst).
                            self.note_card_rects
                                .insert(note.id, note_response.response.rect);

                            if !is_editing {
                                if card_resp.double_clicked() {
                                    action_open_editor = Some(note.clone());
                                }
                                card_resp.context_menu(|ui| {
                                    if custom_icon_button(
                                        ui,
                                        p,
                                        UiIcon::Edit,
                                        16.0,
                                        None,
                                        "Bearbeiten",
                                        Color32::TRANSPARENT,
                                        p.bg_hover,
                                        Stroke::NONE,
                                        Stroke::NONE,
                                        p.text_primary,
                                        8,
                                    )
                                    .clicked()
                                    {
                                        action_edit_note = Some(note.clone());
                                        ui.close_menu();
                                    }
                                    if custom_icon_button(
                                            ui,
                                            p,
                                            UiIcon::Copy,
                                            16.0,
                                            None,
                                            "Inhalt kopieren",
                                            Color32::TRANSPARENT,
                                            p.bg_hover,
                                            Stroke::NONE,
                                            Stroke::NONE,
                                            p.text_primary,
                                            8,
                                        )
                                        .clicked()
                                        {
                                            action_copy = Some(note.content.clone());
                                            ui.close_menu();
                                        }
                                    if custom_icon_button(
                                        ui,
                                        p,
                                        UiIcon::ExportDay,
                                        16.0,
                                        None,
                                        "Als Markdown exportieren (.md)",
                                        Color32::TRANSPARENT,
                                        p.bg_hover,
                                        Stroke::NONE,
                                        Stroke::NONE,
                                        p.text_primary,
                                        8,
                                    )
                                    .clicked()
                                    {
                                        action_export_note =
                                            Some((note.clone(), NoteExportFormat::Markdown));
                                        ui.close_menu();
                                    }
                                    if custom_icon_button(
                                        ui,
                                        p,
                                        UiIcon::Document,
                                        16.0,
                                        None,
                                        "Als HTML exportieren (.html)",
                                        Color32::TRANSPARENT,
                                        p.bg_hover,
                                        Stroke::NONE,
                                        Stroke::NONE,
                                        p.text_primary,
                                        8,
                                    )
                                    .clicked()
                                    {
                                        action_export_note =
                                            Some((note.clone(), NoteExportFormat::Html));
                                        ui.close_menu();
                                    }
                                    if custom_icon_button(
                                        ui,
                                        p,
                                        UiIcon::Clock,
                                        16.0,
                                        None,
                                        "Verlauf anzeigen",
                                        Color32::TRANSPARENT,
                                        p.bg_hover,
                                        Stroke::NONE,
                                        Stroke::NONE,
                                        p.text_primary,
                                        8,
                                    )
                                    .clicked()
                                    {
                                        action_history_note = Some(note.clone());
                                        ui.close_menu();
                                    }
                                        if custom_icon_button(
                                            ui,
                                            p,
                                            UiIcon::Paperclip,
                                            16.0,
                                            None,
                                            "Anhang hinzufügen",
                                            Color32::TRANSPARENT,
                                            p.bg_hover,
                                            Stroke::NONE,
                                            Stroke::NONE,
                                            p.text_primary,
                                            8,
                                        )
                                        .clicked()
                                        {
                                            action_attach = Some(note.id);
                                            ui.close_menu();
                                        }
                                        if custom_icon_button(
                                            ui,
                                            p,
                                            UiIcon::Delete,
                                            16.0,
                                            Some(p.danger),
                                            "Notiz löschen",
                                            Color32::TRANSPARENT,
                                            p.danger_soft,
                                            Stroke::NONE,
                                            Stroke::NONE,
                                            p.danger,
                                            8,
                                        )
                                        .clicked()
                                        {
                                            action_delete = Some(PendingNoteDelete {
                                                id: note.id,
                                                date_label: format!(
                                                    "{} • {}",
                                                    note.note_date.format("%d.%m.%Y"),
                                                    note.note_time.format("%H:%M")
                                                ),
                                                preview: note
                                                    .content
                                                    .lines()
                                                    .next()
                                                    .unwrap_or("")
                                                    .chars()
                                                    .take(60)
                                                    .collect(),
                                            });
                                            ui.close_menu();
                                        }
                                    });
                            }
                            ui.add_space(16.0);
                        }
                    });

                // „An diesem Tag“ — Notizen aus vergangenen Jahren.
                if !self.on_this_day.is_empty() {
                    ui.add_space(18.0);
                    ui.separator();
                    ui.add_space(8.0);
                    let month = german_month_name(self.selected_date.month());
                    ui.label(
                        RichText::new(format!(
                            "An diesem Tag · {}. {month}",
                            self.selected_date.day()
                        ))
                        .size(15.0)
                        .strong()
                        .color(p.text_muted),
                    );
                    ui.add_space(6.0);
                    let entries = self.on_this_day.clone();
                    for note in &entries {
                        let years_ago = self.selected_date.year() - note.note_date.year();
                        let preview: String = note
                            .content
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(80)
                            .collect();
                        let label = format!(
                            "{} {} · vor {} {} — {}",
                            note.symbol,
                            note.note_date.format("%d.%m.%Y"),
                            years_ago,
                            if years_ago == 1 { "Jahr" } else { "Jahren" },
                            preview
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).size(12.5).color(p.text_primary),
                                )
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_text("Zu diesem Tag springen")
                            .clicked()
                        {
                            self.select_date(note.note_date);
                        }
                        ui.add_space(4.0);
                    }
                }

                if let Some(pending) = action_delete {
                    self.pending_note_delete = Some(pending);
                }
                if let Some(note) = action_edit_note {
                    self.begin_note_edit(&note);
                }
                if let Some(note) = action_open_editor {
                    self.begin_note_edit(&note);
                    self.open_editor_window(EditorWindowTarget::EditNote(note.id));
                }
                if let Some(id) = action_save_edit {
                    self.save_edited_note(id);
                }
                if let Some(text) = action_copy {
                    ctx.copy_text(text);
                    self.set_status("Notiz in die Zwischenablage kopiert.", false);
                }
                if let Some((note, format)) = action_export_note {
                    self.handle_export_single_note(&note, format);
                }
                if let Some(note) = action_history_note {
                    self.open_history_for_note(&note);
                }
                if let Some(note_id) = action_attach {
                    self.handle_add_attachments_to_note(note_id);
                }
                if let Some(attachment_id) = action_open_attachment {
                    self.open_attachment(attachment_id);
                }
                if let Some(attachment_id) = action_delete_attachment {
                    let file_name = self
                        .note_attachments
                        .values()
                        .flatten()
                        .find(|a| a.id == attachment_id)
                        .map(|a| a.file_name.clone())
                        .unwrap_or_else(|| "Anhang".to_string());
                    self.pending_attachment_delete = Some(PendingAttachmentDelete {
                        attachment_id,
                        file_name,
                        is_wiki: false,
                    });
                }
            });
    }

    /// Monatskalender: Grid mit Termin- und Notiz-Badges pro Tag.
    /// Wissensdatenbank: Artikelliste links, Artikelansicht/Editor rechts.
    fn render_wiki_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::SidePanel::left("wiki_list_panel")
            .resizable(true)
            .default_width(300.0)
            .min_width(220.0)
            .max_width(440.0)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_ui_icon(ui, 20.0, UiIcon::Book, None);
                    ui.label(
                        RichText::new("Wissen")
                            .size(FONT_PANEL_HEADING)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, p, UiIcon::PlusNew, 17.0, "Neuer Artikel", false)
                            .on_hover_text("Neuen Artikel anlegen")
                            .clicked()
                        {
                            self.wiki_start_new(None);
                        }
                    });
                });
                ui.add_space(8.0);

                let mut search_changed = false;
                Frame::new()
                    .fill(p.bg_input)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_ui_icon(ui, 17.0, UiIcon::Search, None);
                            // Platz fuer Icon + Loeschen-Button + Abstaende reservieren,
                            // damit die Zeile nie breiter als das Panel werden kann
                            // (sonst springt das SidePanel auf die alte Breite zurueck).
                            let clear_reserve = if self.wiki_query.is_empty() {
                                0.0
                            } else {
                                17.0 + 24.0 + 2.0 * ui.spacing().item_spacing.x
                            };
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.wiki_query)
                                    .id(egui::Id::new("wiki_search_input"))
                                    .frame(false)
                                    .hint_text("Artikel durchsuchen (Strg+F)...")
                                    .desired_width(ui.available_width() - clear_reserve),
                            );
                            if resp.changed() {
                                search_changed = true;
                            }
                            if !self.wiki_query.is_empty()
                                && icon_only_button(
                                    ui,
                                    p,
                                    UiIcon::Clear,
                                    14.0,
                                    Vec2::splat(24.0),
                                    Some(p.text_muted),
                                    p.bg_hover,
                                    "Suche leeren",
                                )
                                .clicked()
                            {
                                self.wiki_query.clear();
                                search_changed = true;
                            }
                        });
                    });
                if search_changed {
                    self.refresh_wiki();
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{} Artikel", self.wiki_articles.len()))
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.add_space(4.0);

                let mut action_open: Option<i64> = None;
                let mut action_delete: Option<i64> = None;
                let mut action_new = false;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.wiki_articles.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(12.0);
                            draw_ui_icon(ui, 26.0, UiIcon::Book, Some(p.text_muted));
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(if self.wiki_query.trim().is_empty() {
                                    "Noch keine Artikel angelegt."
                                } else {
                                    "Keine Artikel gefunden."
                                })
                                .size(12.5)
                                .color(p.text_muted),
                            );
                            ui.add_space(8.0);
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::PlusNew,
                                13.0,
                                Vec2::splat(26.0),
                                Some(p.text_muted),
                                p.bg_hover,
                                "Neuen Artikel anlegen",
                            )
                            .clicked()
                            {
                                action_new = true;
                            }
                        });
                    }
                    for article in &self.wiki_articles {
                        let selected = self.wiki_current_id == Some(article.id);
                        let label = if article.category.is_empty() {
                            article.title.clone()
                        } else {
                            format!("{}  ·  {}", article.title, article.category)
                        };
                        let row_resp = ui.horizontal(|ui| {
                            let list_width = ui.available_width() - 30.0;
                            let text_resp = ui.add_sized(
                                Vec2::new(list_width, 24.0),
                                egui::SelectableLabel::new(
                                    selected,
                                    RichText::new(label).size(13.0).color(p.text_primary),
                                ),
                            );
                            if text_resp.clicked() {
                                action_open = Some(article.id);
                            }
                            text_resp.context_menu(|ui| {
                                if ui.button("Löschen").clicked() {
                                    action_delete = Some(article.id);
                                    ui.close_menu();
                                }
                            });
                            ui.add_space(2.0);
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Delete,
                                13.0,
                                Vec2::splat(24.0),
                                Some(p.text_muted),
                                p.danger_soft,
                                "Artikel löschen",
                            )
                            .clicked()
                            {
                                action_delete = Some(article.id);
                            }
                        });
                        let _ = row_resp;
                        ui.add_space(2.0);
                    }
                });

                if let Some(id) = action_open {
                    self.wiki_open(id);
                }
                if let Some(id) = action_delete {
                    self.pending_wiki_delete = Some(id);
                }
                if action_new {
                    self.wiki_start_new(None);
                }
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg_main).inner_margin(Margin::same(22)))
            .show(ctx, |ui| {
                if self.wiki_editing {
                    self.render_wiki_edit_form(ui, p);
                } else if let Some(article) = self.wiki_current.clone() {
                    self.render_wiki_article(ui, p, &article);
                } else {
                    self.render_wiki_empty(ui, p);
                }
            });
    }

    /// Bearbeiten-Formular für einen neuen oder bestehenden Artikel.
    fn render_wiki_edit_form(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        if let Some(title) = &self.wiki_pending_new_title {
            ui.label(
                RichText::new(format!("Neuer Artikel: „{title}“"))
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(4.0);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("Titel:").size(13.0).color(p.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.wiki_edit_title)
                    .desired_width(340.0)
                    .hint_text("Artikeltitel, z. B. „Rust (Programmiersprache)“"),
            );
            ui.add_space(12.0);
            ui.label(RichText::new("Kategorie:").size(13.0).color(p.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.wiki_edit_category)
                    .desired_width(200.0)
                    .hint_text("z. B. Programmierung"),
            );
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Markdown erlaubt. [[Doppelklammern]] verlinken Artikel. Schriftart/-größe: {{f:Arial|s:18}}Text{{/f}} · Bilder: ![name](attachment:ID) · Dokumente: [name](attachment:ID)",
            )
            .size(11.5)
            .color(p.text_muted),
        );
        ui.add_space(6.0);

        self.render_wiki_toolbar(ui, p);
        ui.add_space(4.0);

        let mut save_shortcut = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            let editor_resp = ui.add(
                egui::TextEdit::multiline(&mut self.wiki_edit_content)
                    .id(Self::wiki_editor_id())
                    .desired_width(ui.available_width())
                    .desired_rows(20)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Artikelinhalt schreiben..."),
            );
            if editor_resp.changed() {
                self.wiki_dirty = true;
            }
            // Wie in den Notiz-Editoren: Strg+Enter speichert nur, wenn der
            // Body-Editor den Fokus hat.
            save_shortcut = editor_resp.has_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.ctrl);
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let save = ui
                .add(
                    egui::Button::new(
                        RichText::new("Speichern")
                            .size(14.0)
                            .strong()
                            .color(p.text_on_accent),
                    )
                    .fill(p.accent)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(110.0, 30.0)),
                )
                .on_hover_text("Strg+Enter speichert ebenfalls");
            if save.clicked() || save_shortcut {
                self.wiki_save();
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Abbrechen").size(14.0))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(110.0, 30.0)),
                )
                .clicked()
            {
                self.request_discard_wiki_edit();
            }
        });
    }

    // ---------- Wiki-Editor: Werkzeugleiste ----------

    fn wiki_editor_id() -> egui::Id {
        egui::Id::new("wiki_edit_content_box")
    }

    /// Zeichenindex des Primär-Cursors im Wiki-Editor (Stand des letzten Frames).
    fn wiki_cursor_index(&self, ui: &egui::Ui) -> Option<usize> {
        let state =
            egui::widgets::text_edit::TextEditState::load(ui.ctx(), Self::wiki_editor_id())?;
        let range = state.cursor.char_range()?;
        Some(range.primary.index)
    }

    /// Auswahl (Start, Ende) als Zeichenindizes, falls markiert.
    fn wiki_selection(&self, ui: &egui::Ui) -> Option<(usize, usize)> {
        let state =
            egui::widgets::text_edit::TextEditState::load(ui.ctx(), Self::wiki_editor_id())?;
        let range = state.cursor.char_range()?;
        let (a, b) = (range.secondary.index, range.primary.index);
        Some((a.min(b), a.max(b)))
    }

    fn wiki_set_cursor(&self, ui: &egui::Ui, char_index: usize) {
        if let Some(mut state) =
            egui::widgets::text_edit::TextEditState::load(ui.ctx(), Self::wiki_editor_id())
        {
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(char_index),
                )));
            state.store(ui.ctx(), Self::wiki_editor_id());
        }
    }

    /// Wandelt einen Zeichenindex in einen Byte-Offset um (egui zählt Zeichen).
    fn wiki_char_to_byte(text: &str, char_index: usize) -> usize {
        text.char_indices()
            .nth(char_index)
            .map(|(b, _)| b)
            .unwrap_or(text.len())
    }

    /// Fügt Text an der Cursor-Position ein; der Cursor landet `cursor_back`
    /// Zeichen vor dem Ende des eingefügten Texts.
    fn wiki_insert_at_cursor(&mut self, ui: &egui::Ui, snippet: &str, cursor_back: usize) {
        let snippet_chars = snippet.chars().count();
        let idx = self
            .wiki_cursor_index(ui)
            .unwrap_or_else(|| self.wiki_edit_content.chars().count());
        let byte = Self::wiki_char_to_byte(&self.wiki_edit_content, idx);
        self.wiki_edit_content.insert_str(byte, snippet);
        let new_idx = idx + snippet_chars - cursor_back.min(snippet_chars);
        self.wiki_set_cursor(ui, new_idx);
    }

    /// Umschließt die Auswahl mit before/after; ohne Auswahl wird eine
    /// Vorlage eingefügt und der Cursor zwischen die Marker gesetzt.
    fn wiki_wrap_selection(&mut self, ui: &egui::Ui, before: &str, after: &str) {
        let content_chars = self.wiki_edit_content.chars().count();
        let (sel_start, sel_end) = self
            .wiki_selection(ui)
            .unwrap_or((content_chars, content_chars));
        if sel_start == sel_end {
            let snippet = format!("{before}{after}");
            self.wiki_insert_at_cursor(ui, &snippet, after.chars().count());
        } else {
            let start_b = Self::wiki_char_to_byte(&self.wiki_edit_content, sel_start);
            let end_b = Self::wiki_char_to_byte(&self.wiki_edit_content, sel_end);
            let inner = self.wiki_edit_content[start_b..end_b].to_string();
            let wrapped = format!("{before}{inner}{after}");
            self.wiki_edit_content
                .replace_range(start_b..end_b, &wrapped);
            self.wiki_set_cursor(ui, sel_start + wrapped.chars().count());
        }
    }

    /// Setzt das Markdown-Präfix der aktuellen Zeile (Überschrift/Liste);
    /// vorhandene Zeilenpräfixe werden ersetzt, leerer Präfix = Absatz.
    fn wiki_set_line_prefix(&mut self, ui: &egui::Ui, prefix: &str) {
        let Some(idx) = self.wiki_cursor_index(ui) else {
            return;
        };
        let content = self.wiki_edit_content.clone();
        let byte = Self::wiki_char_to_byte(&content, idx);
        let line_start_b = content[..byte].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let line_end_b = content[byte..]
            .find('\n')
            .map(|p| byte + p)
            .unwrap_or(content.len());
        let line = &content[line_start_b..line_end_b];

        let mut rest = line.trim_start();
        let after_hashes = rest.trim_start_matches('#');
        if after_hashes.len() < rest.len() {
            rest = after_hashes.trim_start();
        }
        if let Some(r) = rest.strip_prefix("- ").or_else(|| rest.strip_prefix("* ")) {
            rest = r;
        } else if let Some(dot) = rest.find(". ") {
            if dot > 0 && rest[..dot].chars().all(|c| c.is_ascii_digit()) {
                rest = &rest[dot + 2..];
            }
        }

        let new_line = if prefix.is_empty() {
            rest.to_string()
        } else {
            format!("{prefix}{rest}")
        };
        let mut new_content = String::with_capacity(content.len() + new_line.len());
        new_content.push_str(&content[..line_start_b]);
        new_content.push_str(&new_line);
        new_content.push_str(&content[line_end_b..]);
        let delta = new_line.chars().count() as isize - line.chars().count() as isize;
        self.wiki_edit_content = new_content;
        let max_chars = self.wiki_edit_content.chars().count();
        let new_idx = (idx as isize + delta).clamp(0, max_chars as isize) as usize;
        self.wiki_set_cursor(ui, new_idx);
    }

    /// Werkzeugleiste über dem Wiki-Editor.
    fn render_wiki_toolbar(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        Frame::new()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Absatz & Überschriften
                    for (label, prefix, tip) in [
                        ("Absatz", "", "Normaler Absatz"),
                        ("Ü1", "# ", "Überschrift 1"),
                        ("Ü2", "## ", "Überschrift 2"),
                        ("Ü3", "### ", "Überschrift 3"),
                    ] {
                        if small_toolbar_button(ui, p, label)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.wiki_set_line_prefix(ui, prefix);
                        }
                    }

                    ui.separator();

                    // Aufzählungen
                    if small_toolbar_button(ui, p, "• Liste")
                        .on_hover_text("Aufzählung (Punkte)")
                        .clicked()
                    {
                        self.wiki_set_line_prefix(ui, "- ");
                    }
                    if small_toolbar_button(ui, p, "1. Liste")
                        .on_hover_text("Aufzählung (nummeriert)")
                        .clicked()
                    {
                        self.wiki_set_line_prefix(ui, "1. ");
                    }

                    ui.separator();

                    // Schriftart & -größe
                    egui::ComboBox::from_id_salt("wiki_font_combo")
                        .selected_text(
                            RichText::new(self.wiki_edit_font.clone()).size(12.0),
                        )
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            for &f in WIKI_FONTS {
                                ui.selectable_value(
                                    &mut self.wiki_edit_font,
                                    f.to_string(),
                                    f,
                                );
                            }
                        });
                    egui::ComboBox::from_id_salt("wiki_size_combo")
                        .selected_text(
                            RichText::new(format!("{} pt", self.wiki_edit_size)).size(12.0),
                        )
                        .width(58.0)
                        .show_ui(ui, |ui| {
                            for &s in WIKI_SIZES {
                                ui.selectable_value(
                                    &mut self.wiki_edit_size,
                                    s,
                                    format!("{s} pt"),
                                );
                            }
                        });
                    if small_toolbar_button(ui, p, "Anwenden")
                        .on_hover_text(
                            "Schriftart und -größe auf die Auswahl anwenden \
                             ({{f:Arial|s:18}}Text{{/f}})",
                        )
                        .clicked()
                    {
                        let spec = format!("{{{{f:{}|s:{}}}}}", self.wiki_edit_font, self.wiki_edit_size);
                        self.wiki_wrap_selection(ui, &spec, "{{/f}}");
                    }

                    ui.separator();

                    // Symbol
                    if small_toolbar_button(ui, p, "◘ Symbol")
                        .on_hover_text("Symbol einfügen")
                        .clicked()
                    {
                        self.wiki_show_symbol_popup = !self.wiki_show_symbol_popup;
                    }

                    // Tabelle
                    if small_toolbar_button(ui, p, "▦ Tabelle")
                        .on_hover_text("Tabelle einfügen")
                        .clicked()
                    {
                        self.wiki_insert_at_cursor(
                            ui,
                            "\n| Spalte 1 | Spalte 2 | Spalte 3 |\n|---|---|---|\n| Zelle | Zelle | Zelle |\n| Zelle | Zelle | Zelle |\n",
                            0,
                        );
                    }

                    // Bild / Dokument / PDF
                    if small_toolbar_button(ui, p, "🖼 Bild")
                        .on_hover_text("Bild einfügen (wird in der Vorschau angezeigt)")
                        .clicked()
                    {
                        self.wiki_insert_attachment(ui, true);
                    }
                    if small_toolbar_button(ui, p, "📎 Dokument")
                        .on_hover_text("Dokument oder PDF anhängen und verlinken")
                        .clicked()
                    {
                        self.wiki_insert_attachment(ui, false);
                    }
                });

                if self.wiki_show_symbol_popup {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Symbol einfügen:")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                    let mut insert_symbol: Option<&'static str> = None;
                    egui::Grid::new("wiki_symbol_grid")
                        .num_columns(8)
                        .spacing([4.0, 4.0])
                        .show(ui, |ui| {
                            for sym in SYMBOLS {
                                let set = crate::symbols::active_symbol_set();
                                let tex = if set.is_svg() {
                                    crate::symbols::symbol_texture(
                                        ui.ctx(),
                                        set,
                                        sym.icon,
                                        p.accent_text,
                                        32,
                                    )
                                } else {
                                    None
                                };
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(30.0, 28.0),
                                    Sense::click(),
                                );
                                let fill = if resp.hovered() {
                                    p.bg_hover
                                } else {
                                    p.bg_card
                                };
                                ui.painter().rect(
                                    rect,
                                    CornerRadius::same(6),
                                    fill,
                                    Stroke::new(1.0_f32, p.border_subtle),
                                    egui::StrokeKind::Inside,
                                );
                                let icon_rect =
                                    Rect::from_center_size(rect.center(), Vec2::splat(16.0));
                                match tex {
                                    Some(t) => {
                                        let size = t.size();
                                        ui.painter().image(
                                            t.id(),
                                            icon_rect,
                                            Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            p.accent_text,
                                        );
                                        let _ = size;
                                    }
                                    None => paint_symbol_icon(ui.painter(), icon_rect, sym.icon, p.accent_text),
                                }
                                if resp.on_hover_text(sym.label).clicked() {
                                    insert_symbol = Some(sym.icon);
                                }
                            }
                        });
                    if let Some(icon) = insert_symbol {
                        self.wiki_insert_at_cursor(ui, icon, 0);
                        self.wiki_show_symbol_popup = false;
                    }
                }
            });
    }

    /// Stellt sicher, dass der Artikel gespeichert ist (für Anhänge nötig);
    /// legt neue Artikel bei Bedarf an, ohne den Bearbeiten-Modus zu verlassen.
    fn wiki_ensure_saved_for_attachment(&mut self) -> Option<i64> {
        if let Some(id) = self.wiki_current_id {
            return Some(id);
        }
        let title = self.wiki_edit_title.trim().to_string();
        if title.is_empty() {
            self.set_status(
                "Bitte zuerst einen Titel eingeben – der Artikel wird zum Anhängen gespeichert.",
                true,
            );
            return None;
        }
        let content = self.wiki_edit_content.clone();
        let category = self.wiki_edit_category.trim().to_string();
        let Some(db) = self.db.as_mut() else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return None;
        };
        match db.insert_article(&title, &content, &category) {
            Ok(id) => {
                self.wiki_current_id = Some(id);
                self.refresh_all();
                if let Some(article) = &self.wiki_current {
                    self.wiki_edit_updated_at = article.updated_at.clone();
                }
                self.set_status("Artikel wurde angelegt.", false);
                Some(id)
            }
            Err(e) => {
                self.set_status(e, true);
                None
            }
        }
    }

    /// Wählt eine Datei aus und hängt sie (nach evtl. Anlegen) an den Artikel;
    /// fügt die Markdown-Referenz an der Cursor-Position ein.
    fn wiki_insert_attachment(&mut self, ui: &egui::Ui, image: bool) {
        let Some(article_id) = self.wiki_ensure_saved_for_attachment() else {
            return;
        };
        let mut dialog = rfd::FileDialog::new().set_title(if image {
            "Bild einfügen"
        } else {
            "Dokument/PDF einfügen"
        });
        dialog = if image {
            dialog.add_filter("Bilder", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
        } else {
            dialog.add_filter(
                "Dokumente & PDF",
                &[
                    "pdf", "doc", "docx", "txt", "md", "xls", "xlsx", "pptx", "csv", "zip",
                ],
            )
        };
        let Some(path) = dialog.pick_file() else {
            return;
        };
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        let data = match fs::read(&path) {
            Ok(d) => d,
            Err(e) => {
                self.set_status(
                    format!("{file_name} konnte nicht gelesen werden: {e}"),
                    true,
                );
                return;
            }
        };
        let kind = AttachmentKind::from_file_name(file_name);
        let attach_id = match self
            .db
            .as_mut()
            .map(|db| db.add_article_attachment(article_id, file_name, kind, &data))
        {
            Some(Ok(id)) => id,
            Some(Err(e)) => {
                self.set_status(e, true);
                return;
            }
            None => {
                self.set_status("Keine Datenbankverbindung aktiv.", true);
                return;
            }
        };
        let markup = if image {
            format!("![{file_name}](attachment:{attach_id})\n")
        } else {
            format!("[{file_name}](attachment:{attach_id})\n")
        };
        self.wiki_insert_at_cursor(ui, &markup, 1);
        self.refresh_wiki_attachments(article_id);
        self.set_status(format!("Anhang hinzugefügt: {file_name}"), false);
    }

    fn refresh_wiki_attachments(&mut self, article_id: i64) {
        if let Some(db) = self.db.as_ref() {
            match db.get_attachments_for_article(article_id) {
                Ok(list) => self.wiki_attachments = list,
                Err(_) => self.wiki_attachments.clear(),
            }
        }
    }

    fn open_article_attachment(&mut self, attachment_id: i64) {
        let Some(db) = self.db.as_ref() else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        };
        let meta = match db.get_article_attachment_meta(attachment_id) {
            Ok(m) => m,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        let data = match db.get_article_attachment_data(attachment_id) {
            Ok(d) => d,
            Err(e) => {
                self.set_status(e, true);
                return;
            }
        };
        match open_bytes_externally(&meta.file_name, &data) {
            Ok(_) => self.set_status(format!("Anhang geöffnet: {}", meta.file_name), false),
            Err(e) => self.set_status(e, true),
        }
    }

    /// Löscht einen Artikel-Anhang und entfernt alle Referenzen aus dem Inhalt.
    fn delete_article_attachment(&mut self, attachment_id: i64) {
        let Some(article_id) = self.wiki_current_id else {
            return;
        };
        let title = self.wiki_edit_title.trim().to_string();
        let category = self.wiki_edit_category.trim().to_string();
        let updated_at = self.wiki_edit_updated_at.clone();
        let content = strip_attachment_ref(&self.wiki_edit_content, attachment_id);
        let Some(db) = self.db.as_mut() else {
            self.set_status("Keine Datenbankverbindung aktiv.", true);
            return;
        };
        if let Err(e) = db.update_article(
            article_id,
            &title,
            &content,
            &category,
            Some(updated_at.as_str()).filter(|s| !s.is_empty()),
        ) {
            self.set_status(e, true);
            return;
        }
        if let Err(e) = db.delete_article_attachment(attachment_id) {
            self.set_status(e, true);
            return;
        }
        self.wiki_edit_content = content;
        self.wiki_texture_cache.remove(&attachment_id);
        self.refresh_all();
        self.refresh_wiki_attachments(article_id);
        self.set_status("Anhang gelöscht.", false);
    }

    /// Startet die Dekodierung referenzierter Artikel-Bilder im Hintergrund
    /// (einmalig); die Texturen erscheinen, wenn `poll_image_decodes` das
    /// Ergebnis übernimmt.
    fn ensure_wiki_textures(&mut self, ids: &[i64]) {
        let mut to_decode: Vec<(i64, String, Vec<u8>)> = Vec::new();
        {
            let Some(db) = self.db.as_ref() else {
                return;
            };
            for &id in ids {
                if self.wiki_texture_cache.contains_key(&id)
                    || self.failed_image_attachments.contains(&id)
                    || self
                        .background_decodes
                        .iter()
                        .any(|j| j.attachment_id == id)
                {
                    continue;
                }
                let Ok(meta) = db.get_article_attachment_meta(id) else {
                    continue;
                };
                if meta.kind != AttachmentKind::Image {
                    continue;
                }
                let Ok(data) = db.get_article_attachment_data(id) else {
                    continue;
                };
                to_decode.push((id, meta.file_name.clone(), data));
            }
        }
        for (id, file_name, data) in to_decode {
            self.background_decodes
                .push(spawn_image_decode_job(id, file_name, data, true));
        }
    }

    /// Artikelansicht: Titel, Metadaten, Markdown-Inhalt, Verweise und Backlinks.
    fn render_wiki_article(&mut self, ui: &mut egui::Ui, p: &ThemePalette, article: &Article) {
        ui.horizontal(|ui| {
            if icon_button(ui, p, UiIcon::Edit, 17.0, "Bearbeiten", false)
                .on_hover_text("Artikel bearbeiten")
                .clicked()
            {
                self.wiki_begin_edit();
            }
            if icon_button(ui, p, UiIcon::Delete, 17.0, "Löschen", false)
                .on_hover_text("Artikel löschen")
                .clicked()
            {
                self.pending_wiki_delete = Some(article.id);
            }
        });
        ui.add_space(2.0);

        ui.label(
            RichText::new(&article.title)
                .size(23.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if !article.category.is_empty() {
                Frame::new()
                    .fill(p.bg_input)
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&article.category)
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    });
            }
            ui.label(
                RichText::new(format!("Zuletzt geändert: {}", article.updated_at))
                    .size(11.0)
                    .color(p.text_muted),
            );
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        let attachment_ids = extract_attachment_ids(&article.content);
        self.ensure_wiki_textures(&attachment_ids);

        let mut clicked_links: Vec<String> = Vec::new();
        let mut clicked_note_dates: Vec<NaiveDate> = Vec::new();
        let mut clicked_attachments: Vec<i64> = Vec::new();
        render_wiki_body(
            ui,
            &article.content,
            p,
            &mut clicked_links,
            &mut clicked_attachments,
            &self.wiki_texture_cache,
        );
        ui.add_space(8.0);

        let outgoing = extract_wikilinks(&article.content);
        if !outgoing.is_empty() {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(
                RichText::new("Verweise")
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            for target in outgoing {
                if ui
                    .link(
                        RichText::new(target.clone())
                            .size(13.0)
                            .color(p.accent_text),
                    )
                    .clicked()
                {
                    clicked_links.push(target);
                }
            }
        }

        let backlinks = self.wiki_backlinks.clone();
        if !backlinks.is_empty() {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(
                RichText::new("Wird verlinkt von")
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            for link in backlinks {
                if ui
                    .link(
                        RichText::new(link.title.clone())
                            .size(13.0)
                            .color(p.accent_text),
                    )
                    .clicked()
                {
                    clicked_links.push(link.title);
                }
            }
        }

        // Notizen, die diesen Artikel über [[Titel]] verlinken.
        let note_backlinks = self.wiki_note_backlinks.clone();
        if !note_backlinks.is_empty() {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(
                RichText::new("In Notizen erwähnt")
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            for note in note_backlinks {
                let preview: String = note
                    .content
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(60)
                    .collect();
                let label = format!(
                    "{} {} · {}",
                    note.symbol,
                    note.note_date.format("%d.%m.%Y"),
                    preview
                );
                if ui
                    .link(RichText::new(label).size(13.0).color(p.accent_text))
                    .on_hover_text("Zur Notiz springen")
                    .clicked()
                {
                    clicked_note_dates.push(note.note_date);
                }
            }
        }

        // Anhänge des Artikels (Bilder, Dokumente, PDFs) mit Öffnen/Löschen.
        let mut open_attachment: Option<i64> = None;
        let mut delete_attachment: Option<i64> = None;
        let attachments = self.wiki_attachments.clone();
        if !attachments.is_empty() {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(
                RichText::new("Anhänge")
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            for att in attachments {
                ui.horizontal(|ui| {
                    let kind_label = match att.kind {
                        AttachmentKind::Image => "🖼",
                        AttachmentKind::Document => "📄",
                    };
                    if ui
                        .link(
                            RichText::new(format!("{kind_label} {}", att.file_name))
                                .size(13.0)
                                .color(p.accent_text),
                        )
                        .on_hover_text("Anhang öffnen")
                        .clicked()
                    {
                        open_attachment = Some(att.id);
                    }
                    ui.label(
                        RichText::new(format_size(att.size_bytes))
                            .size(11.0)
                            .color(p.text_muted),
                    );
                    if icon_button(ui, p, UiIcon::Delete, 13.0, "Anhang löschen", false).clicked()
                    {
                        delete_attachment = Some(att.id);
                    }
                });
            }
        }

        for target in clicked_links {
            self.wiki_navigate(&target);
        }
        for date in clicked_note_dates {
            // Notiz-Backlink angeklickt: zur Notizansicht springen.
            self.set_main_view(false, false, false, false);
            self.select_date(date);
        }
        for id in clicked_attachments {
            self.open_article_attachment(id);
        }
        if let Some(id) = open_attachment {
            self.open_article_attachment(id);
        }
        if let Some(id) = delete_attachment {
            let file_name = self
                .wiki_attachments
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.file_name.clone())
                .unwrap_or_else(|| "Anhang".to_string());
            self.pending_attachment_delete = Some(PendingAttachmentDelete {
                attachment_id: id,
                file_name,
                is_wiki: true,
            });
        }
    }

    /// Startseite, wenn kein Artikel geöffnet ist.
    fn render_wiki_empty(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            draw_ui_icon(ui, 48.0, UiIcon::Book, Some(p.accent));
            ui.add_space(12.0);
            ui.label(
                RichText::new("Wissensdatenbank")
                    .size(22.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Lege Artikel zu deinen Themen an, verlinke sie mit [[Doppelklammern]]\nwie in Wikipedia und finde alles über die Suche und Backlinks wieder.",
                )
                .size(13.5)
                .color(p.text_muted),
            );
            ui.add_space(16.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Neuer Artikel")
                            .size(14.0)
                            .strong()
                            .color(p.text_on_accent),
                    )
                    .fill(p.accent)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(150.0, 32.0)),
                )
                .clicked()
            {
                self.wiki_start_new(None);
            }
        });
    }

    fn render_calendar_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let today = Local::now().date_naive();
        let (year, month) = self.calendar_month;
        let selected = self.selected_date;

        let note_counts: HashMap<NaiveDate, usize> = self
            .date_summaries
            .iter()
            .map(|s| (s.date, s.count))
            .collect();
        let mut appts_by_date: HashMap<NaiveDate, Vec<Appointment>> = HashMap::new();
        for appt in &self.month_appointments {
            appts_by_date
                .entry(appt.appt_date)
                .or_default()
                .push(appt.clone());
        }

        let mut nav: i32 = 0;
        let mut action_go_today = false;
        let mut action_select_day: Option<NaiveDate> = None;
        let mut action_new_appt = false;
        let mut action_new_note = false;
        let mut action_new_appt_on: Option<NaiveDate> = None;
        let mut action_new_note_on: Option<NaiveDate> = None;

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg_main)
                    .inner_margin(Margin::symmetric(24, 18)),
            )
            .show(ctx, |ui| {
                // Kopfzeile mit Monatsnavigation
                ui.horizontal(|ui| {
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::PrevDay,
                        16.0,
                        Vec2::new(30.0, 30.0),
                        None,
                        p.bg_hover,
                        "Vorheriger Monat",
                    )
                    .clicked()
                    {
                        nav = -1;
                    }
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::NextDay,
                        16.0,
                        Vec2::new(30.0, 30.0),
                        None,
                        p.bg_hover,
                        "Nächster Monat",
                    )
                    .clicked()
                    {
                        nav = 1;
                    }
                    ui.label(
                        RichText::new(format!("{} {}", german_month_name(month), year))
                            .size(22.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Heute").size(13.0))
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .clicked()
                    {
                        action_go_today = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, p, UiIcon::PlusNew, 16.5, "Notiz", false)
                            .on_hover_text("Neue Notiz für den ausgewählten Tag im Editor-Fenster")
                            .clicked()
                        {
                            action_new_note = true;
                        }
                        if primary_icon_button(ui, p, UiIcon::PlusNew, 16.5, "Termin").clicked() {
                            action_new_appt = true;
                        }
                    });
                });

                ui.add_space(12.0);

                let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
                    return;
                };
                let spacing = 6.0;
                let cell_w = ((ui.available_width() - spacing * 6.0) / 7.0).max(72.0);
                let cell_h = 96.0;
                let offset = first.weekday().num_days_from_monday() as usize;
                let days_in_month = month_end(year, month).day() as usize;
                let rows = (offset + days_in_month).div_ceil(7);

                // Wochentags-Kopfzeile (Woche beginnt Montag)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(spacing, 0.0);
                    for name in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(cell_w, 20.0), Sense::hover());
                        let galley = ui.painter().layout_no_wrap(
                            name.to_string(),
                            FontId::proportional(11.5),
                            p.text_muted,
                        );
                        ui.painter().galley(
                            pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            p.text_muted,
                        );
                    }
                });
                ui.add_space(2.0);

                egui::ScrollArea::vertical()
                    .id_salt("calendar_grid_scroll")
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(spacing, spacing);
                        for row in 0..rows {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(spacing, spacing);
                                for col in 0..7 {
                                    let idx = row * 7 + col;
                                    let day_offset = idx as i64 - offset as i64;
                                    let date = first + chrono::Duration::days(day_offset);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(cell_w, cell_h),
                                        Sense::click(),
                                    );

                                    let is_selected = date == selected;
                                    let is_today = date == today;
                                    let in_month = date.month() == month && date.year() == year;
                                    let (fill, stroke) = if is_selected {
                                        (p.accent_soft, Stroke::new(1.6_f32, p.accent))
                                    } else if is_today {
                                        (p.bg_card, Stroke::new(1.4_f32, p.accent_border))
                                    } else if resp.hovered() {
                                        (p.bg_hover, Stroke::new(1.0_f32, p.border))
                                    } else {
                                        (p.bg_card, Stroke::new(1.0_f32, p.border_subtle))
                                    };
                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(10),
                                        fill,
                                        stroke,
                                        egui::StrokeKind::Inside,
                                    );

                                    // Tageszahl (heute mit Akzent-Badge)
                                    let day_col = if is_selected {
                                        p.accent_text
                                    } else if in_month {
                                        p.text_primary
                                    } else {
                                        p.text_muted
                                    };
                                    let day_galley = ui.painter().layout_no_wrap(
                                        date.day().to_string(),
                                        FontId::proportional(14.0),
                                        if is_today { p.text_on_accent } else { day_col },
                                    );
                                    if is_today {
                                        let badge_w = day_galley.size().x + 12.0;
                                        let badge = Rect::from_min_size(
                                            pos2(rect.left() + 6.0, rect.top() + 6.0),
                                            Vec2::new(badge_w, 20.0),
                                        );
                                        ui.painter().rect_filled(
                                            badge,
                                            CornerRadius::same(7),
                                            p.accent,
                                        );
                                        ui.painter().galley(
                                            pos2(
                                                badge.left() + 6.0,
                                                badge.center().y - day_galley.size().y * 0.5,
                                            ),
                                            day_galley,
                                            p.text_on_accent,
                                        );
                                    } else {
                                        ui.painter().galley(
                                            pos2(rect.left() + 8.0, rect.top() + 8.0),
                                            day_galley,
                                            day_col,
                                        );
                                    }

                                    // Termin-Balken (max. 2 sichtbar)
                                    let appts = appts_by_date.get(&date);
                                    let mut bar_y = rect.top() + 32.0;
                                    if let Some(list) = appts {
                                        for appt in list.iter().take(2) {
                                            if bar_y + 15.0 > rect.bottom() - 22.0 {
                                                break;
                                            }
                                            let bar_rect = Rect::from_min_size(
                                                pos2(rect.left() + 6.0, bar_y),
                                                Vec2::new(rect.width() - 12.0, 15.0),
                                            );
                                            ui.painter().rect_filled(
                                                bar_rect,
                                                CornerRadius::same(4),
                                                p.accent_soft,
                                            );
                                            let label = format!(
                                                "{} {}",
                                                appt.start_time.format("%H:%M"),
                                                appt.title
                                            );
                                            let galley = fit_text(
                                                ui.painter(),
                                                label,
                                                FontId::proportional(10.5),
                                                p.accent_text,
                                                bar_rect.width() - 8.0,
                                            );
                                            ui.painter().galley(
                                                pos2(
                                                    bar_rect.left() + 4.0,
                                                    bar_rect.center().y - galley.size().y * 0.5,
                                                ),
                                                galley,
                                                p.accent_text,
                                            );
                                            bar_y += 18.0;
                                        }
                                        if list.len() > 2 && bar_y + 12.0 <= rect.bottom() - 4.0 {
                                            let more = fit_text(
                                                ui.painter(),
                                                format!("+{} weitere", list.len() - 2),
                                                FontId::proportional(10.0),
                                                p.text_muted,
                                                rect.width() - 16.0,
                                            );
                                            ui.painter().galley(
                                                pos2(rect.left() + 7.0, bar_y),
                                                more,
                                                p.text_muted,
                                            );
                                        }
                                    }

                                    // Notizanzahl unten rechts
                                    let note_count = note_counts.get(&date).copied().unwrap_or(0);
                                    if note_count > 0 {
                                        let pill_col = if is_selected {
                                            p.accent_text
                                        } else {
                                            p.text_muted
                                        };
                                        let galley = ui.painter().layout_no_wrap(
                                            format!("📝 {note_count}"),
                                            FontId::proportional(10.5),
                                            pill_col,
                                        );
                                        let pill_w = galley.size().x + 10.0;
                                        let pill_rect = Rect::from_min_size(
                                            pos2(rect.right() - pill_w - 6.0, rect.bottom() - 22.0),
                                            Vec2::new(pill_w, 16.0),
                                        );
                                        ui.painter().rect_filled(
                                            pill_rect,
                                            CornerRadius::same(8),
                                            p.bg_input,
                                        );
                                        ui.painter().galley(
                                            pos2(
                                                pill_rect.left() + 5.0,
                                                pill_rect.center().y - galley.size().y * 0.5,
                                            ),
                                            galley,
                                            pill_col,
                                        );
                                    }

                                    if resp.clicked() {
                                        action_select_day = Some(date);
                                    }

                                    // Tooltip mit Terminliste und Notizanzahl
                                    let day_appts = appts_by_date.get(&date);
                                    let mut tooltip = match day_appts {
                                        Some(list) if !list.is_empty() => {
                                            let items: Vec<String> = list
                                                .iter()
                                                .take(6)
                                                .map(|a| {
                                                    format!(
                                                        "{} {}",
                                                        a.start_time.format("%H:%M"),
                                                        a.title
                                                    )
                                                })
                                                .collect();
                                            let more = if list.len() > 6 {
                                                format!("\n… und {} weitere", list.len() - 6)
                                            } else {
                                                String::new()
                                            };
                                            format!(
                                                "{} — {} Termin(e)\n{}{}",
                                                date.format("%d.%m.%Y"),
                                                list.len(),
                                                items.join("\n"),
                                                more
                                            )
                                        }
                                        _ => {
                                            format!("{} — Keine Termine", date.format("%d.%m.%Y"))
                                        }
                                    };
                                    let day_notes = note_counts.get(&date).copied().unwrap_or(0);
                                    if day_notes > 0 {
                                        tooltip.push_str(&format!("\n{day_notes} Notiz(en)"));
                                    }
                                    let resp = resp
                                        .on_hover_text(tooltip)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);

                                    // Kontextmenü: direkt an diesem Tag anlegen
                                    resp.context_menu(|ui| {
                                        if custom_icon_button(
                                            ui,
                                            p,
                                            UiIcon::PlusNew,
                                            16.0,
                                            None,
                                            "Termin an diesem Tag anlegen",
                                            Color32::TRANSPARENT,
                                            p.bg_hover,
                                            Stroke::NONE,
                                            Stroke::NONE,
                                            p.text_primary,
                                            8,
                                        )
                                        .clicked()
                                        {
                                            action_new_appt_on = Some(date);
                                            ui.close_menu();
                                        }
                                        if custom_icon_button(
                                            ui,
                                            p,
                                            UiIcon::Edit,
                                            16.0,
                                            None,
                                            "Notiz an diesem Tag anlegen",
                                            Color32::TRANSPARENT,
                                            p.bg_hover,
                                            Stroke::NONE,
                                            Stroke::NONE,
                                            p.text_primary,
                                            8,
                                        )
                                        .clicked()
                                        {
                                            action_new_note_on = Some(date);
                                            ui.close_menu();
                                        }
                                    });
                                }
                            });
                        }
                    });
            });

        if nav != 0 {
            self.shift_calendar_month(nav);
        }
        if action_go_today {
            let today = Local::now().date_naive();
            self.select_date(today);
        }
        if let Some(date) = action_select_day {
            self.select_date(date);
        }
        if action_new_appt {
            let selected = self.selected_date;
            self.open_new_appointment(selected);
        }
        if action_new_note {
            self.open_editor_window(EditorWindowTarget::Composer);
        }
        if let Some(d) = action_new_appt_on {
            self.select_date(d);
            self.open_new_appointment(d);
        }
        if let Some(d) = action_new_note_on {
            self.select_date(d);
            self.open_editor_window(EditorWindowTarget::Composer);
        }
    }

    /// Rechtes Panel des Kalenders: Termine und Notizen des ausgewählten Tages.
    fn render_calendar_day_panel(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let selected = self.selected_date;
        let appointments = self.day_appointments.clone();
        let notes = self.day_notes.clone();
        let show_author = self.config.show_author;

        let mut action_new_appt = false;
        let mut action_new_note = false;
        let mut action_edit_appt: Option<Appointment> = None;
        let mut action_delete_appt: Option<PendingAppointmentDelete> = None;
        let mut action_edit_note: Option<Note> = None;

        egui::SidePanel::right("calendar_day_panel")
            .resizable(true)
            .default_width(360.0)
            .min_width(300.0)
            .max_width(540.0)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let weekday = german_weekday_name(selected.weekday());
                ui.label(
                    RichText::new(format!(
                        "{weekday}, {}. {} {}",
                        selected.day(),
                        german_month_name(selected.month()),
                        selected.year()
                    ))
                    .size(17.0)
                    .strong()
                    .color(p.text_primary),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    render_pill(
                        ui,
                        &format!("{} Termin(e)", appointments.len()),
                        11.5,
                        p.accent_text,
                        p.accent_soft,
                        Some(p.accent_border),
                    );
                    render_pill(
                        ui,
                        &format!("{} Notiz(en)", notes.len()),
                        11.5,
                        p.text_muted,
                        p.bg_input,
                        None,
                    );
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary_icon_button(ui, p, UiIcon::PlusNew, 16.0, "Termin").clicked() {
                        action_new_appt = true;
                    }
                    if icon_button(ui, p, UiIcon::PlusNew, 16.0, "Notiz", false)
                        .on_hover_text("Neue Notiz im frei vergrößerbaren Editor-Fenster")
                        .clicked()
                    {
                        action_new_note = true;
                    }
                });
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_salt("calendar_day_scroll")
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Termine")
                                .size(12.5)
                                .strong()
                                .color(p.text_muted),
                        );
                        if appointments.is_empty() {
                            ui.label(
                                RichText::new("Keine Termine an diesem Tag.")
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                        }
                        for appt in &appointments {
                            ui.add_space(6.0);
                            let time_label = match appt.end_time {
                                Some(end) => format!(
                                    "{} – {}",
                                    appt.start_time.format("%H:%M"),
                                    end.format("%H:%M")
                                ),
                                None => appt.start_time.format("%H:%M").to_string(),
                            };
                            Frame::new()
                                .fill(p.bg_card)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        Frame::new()
                                            .fill(p.accent_soft)
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(8, 3))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(&time_label)
                                                        .size(12.0)
                                                        .strong()
                                                        .color(p.accent_text),
                                                );
                                            });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if icon_only_button(
                                                    ui,
                                                    p,
                                                    UiIcon::Delete,
                                                    15.0,
                                                    Vec2::new(26.0, 24.0),
                                                    Some(p.danger),
                                                    p.danger_soft,
                                                    "Termin löschen",
                                                )
                                                .clicked()
                                                {
                                                    action_delete_appt =
                                                        Some(PendingAppointmentDelete {
                                                            id: appt.id,
                                                            label: format!(
                                                                "{} • {} — {}",
                                                                appt.appt_date.format("%d.%m.%Y"),
                                                                appt.start_time.format("%H:%M"),
                                                                appt.title
                                                            ),
                                                        });
                                                }
                                                if icon_only_button(
                                                    ui,
                                                    p,
                                                    UiIcon::Edit,
                                                    15.0,
                                                    Vec2::new(26.0, 24.0),
                                                    None,
                                                    p.bg_hover,
                                                    "Termin bearbeiten",
                                                )
                                                .clicked()
                                                {
                                                    action_edit_appt = Some(appt.clone());
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(&appt.title)
                                            .size(14.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    if !appt.details.trim().is_empty() {
                                        egui::ScrollArea::vertical()
                                            .max_height(120.0)
                                            .id_salt(("appt_details", appt.id))
                                            .show(ui, |ui| {
                                                render_markdown_preview(
                                                    ui,
                                                    &appt.details,
                                                    p,
                                                    false,
                                                );
                                            });
                                        self.render_preview_toggle(ui, p, "appt", appt.id);
                                    }
                                });
                        }

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(
                            RichText::new("Notizen")
                                .size(12.5)
                                .strong()
                                .color(p.text_muted),
                        );
                        if notes.is_empty() {
                            ui.label(
                                RichText::new("Keine Notizen an diesem Tag.")
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                        }
                        for note in &notes {
                            ui.add_space(6.0);
                            Frame::new()
                                .fill(p.bg_card)
                                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        draw_symbol_icon(ui, p, 18.0, &note.symbol);
                                        ui.label(
                                            RichText::new(
                                                note.note_time.format("%H:%M").to_string(),
                                            )
                                            .size(12.0)
                                            .strong()
                                            .color(p.accent_text),
                                        );
                                        if show_author && !note.author.is_empty() {
                                            ui.label(
                                                RichText::new(&note.author)
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if icon_only_button(
                                                    ui,
                                                    p,
                                                    UiIcon::Edit,
                                                    15.0,
                                                    Vec2::new(26.0, 24.0),
                                                    None,
                                                    p.bg_hover,
                                                    "Im Editor-Fenster bearbeiten",
                                                )
                                                .clicked()
                                                {
                                                    action_edit_note = Some(note.clone());
                                                }
                                            },
                                        );
                                    });
                                    egui::ScrollArea::vertical()
                                        .max_height(110.0)
                                        .id_salt(("day_note_preview", note.id))
                                        .show(ui, |ui| {
                                            let clicked_todos =
                                                render_markdown_preview(ui, &note.content, p, true);
                                            if !clicked_todos.is_empty() {
                                                self.toggle_note_todos(note, &clicked_todos);
                                            }
                                        });
                                    self.render_preview_toggle(ui, p, "daynote", note.id);
                                });
                        }
                    });
            });

        if action_new_appt {
            self.open_new_appointment(selected);
        }
        if action_new_note {
            self.open_editor_window(EditorWindowTarget::Composer);
        }
        if let Some(appt) = action_edit_appt {
            self.open_edit_appointment(&appt);
        }
        if let Some(pending) = action_delete_appt {
            self.pending_appointment_delete = Some(pending);
        }
        if let Some(note) = action_edit_note {
            self.begin_note_edit(&note);
            self.open_editor_window(EditorWindowTarget::EditNote(note.id));
        }
    }

    /// Termin-Editor als frei vergrößerbares Fenster.
    fn render_appointment_editor(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(mut draft) = self.appointment_draft.clone() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        let mut save = false;
        let mut delete = false;
        let is_edit = draft.id.is_some();

        egui::Window::new(
            RichText::new(if is_edit {
                "Termin bearbeiten"
            } else {
                "Neuer Termin"
            })
            .size(FONT_PANEL_HEADING)
            .strong(),
        )
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_size(Vec2::new(520.0, 480.0))
        .min_width(420.0)
        .min_height(320.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Titel")
                    .size(12.5)
                    .strong()
                    .color(p.text_muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut draft.title)
                    .hint_text("z. B. Team-Meeting")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Datum (JJJJ-MM-TT)")
                            .size(12.5)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add(egui::TextEdit::singleline(&mut draft.date_str).desired_width(120.0));
                });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Start (HH:MM)")
                            .size(12.5)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add(egui::TextEdit::singleline(&mut draft.start_str).desired_width(70.0));
                });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Ende (HH:MM, leer = offen)")
                            .size(12.5)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add(egui::TextEdit::singleline(&mut draft.end_str).desired_width(70.0));
                });
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Notizen zum Termin (Markdown)")
                    .size(12.5)
                    .strong()
                    .color(p.text_muted),
            );
            ui.add(
                egui::TextEdit::multiline(&mut draft.details)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .hint_text("Agenda, Ort, Teilnehmer ..."),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_icon_button(ui, p, UiIcon::Save, 17.0, "Termin speichern").clicked() {
                    save = true;
                }
                if is_edit
                    && danger_icon_button(ui, p, UiIcon::Delete, 17.0, "Termin löschen").clicked()
                {
                    delete = true;
                }
                if ui
                    .add(
                        egui::Button::new("Abbrechen")
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                    )
                    .clicked()
                {
                    close = true;
                }
            });
        });

        if save {
            self.appointment_draft = Some(draft.clone());
            self.save_appointment_draft();
            // Bei Validierungsfehlern bleibt der Entwurf (mit Eingaben) offen.
        } else if delete {
            let id = draft.id;
            self.appointment_draft = None;
            if let Some(id) = id {
                self.pending_appointment_delete = Some(PendingAppointmentDelete {
                    id,
                    label: format!("{} • {} — {}", draft.date_str, draft.start_str, draft.title),
                });
            }
        } else if close || !open {
            self.appointment_draft = None;
        } else {
            self.appointment_draft = Some(draft);
        }
    }

    /// Frei vergrößerbares Editor-Fenster für Notizen (Composer und bestehende Notiz).
    fn render_note_editor_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_editor_window {
            return;
        }
        let Some(target) = self.editor_window_target else {
            self.show_editor_window = false;
            return;
        };

        let date_label = self.selected_date.format("%d.%m.%Y").to_string();
        let title = match target {
            EditorWindowTarget::Composer => format!("Neue Notiz – {date_label}"),
            EditorWindowTarget::EditNote(_) => format!("Notiz bearbeiten – {date_label}"),
        };
        let maximized = self.editor_window_maximized;
        let screen = ctx.screen_rect();
        let mut open = true;
        // Flags als Cell: Kopf- und Fußleiste liegen in eigenen Panel-Closures
        // und brauchen neben der ScrollArea jeweils einen mutablen Zugriff.
        let save = std::rc::Rc::new(std::cell::Cell::new(false));
        let done = std::rc::Rc::new(std::cell::Cell::new(false));

        let mut window = egui::Window::new(RichText::new(title).size(15.0).strong())
            .open(&mut open)
            .collapsible(false)
            .min_width(380.0)
            .min_height(280.0);
        window = if maximized {
            window.fixed_size(Vec2::new(
                (screen.width() - 60.0).max(380.0),
                (screen.height() - 100.0).max(280.0),
            ))
        } else {
            window.resizable(true).default_size(Vec2::new(880.0, 620.0))
        };

        window.show(ctx, |ui| {
            // Feste Leisten als Panels IM Fenster (nicht als Geschwister der
            // ScrollArea): egui wächst sonst jede Frame um die Spacing-
            // Überschüsse zwischen höhenfüllender ScrollArea und festen Zeilen,
            // und das Fenster springt nach dem Verkleinern sofort zurück.
            egui::TopBottomPanel::top("note_editor_window_top").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if maximized { "Verkleinern" } else { "Maximieren" })
                                    .size(12.5),
                            )
                            .corner_radius(CornerRadius::same(8)),
                        )
                        .clicked()
                    {
                        self.editor_window_maximized = !self.editor_window_maximized;
                    }
                    if !maximized {
                        ui.label(
                            RichText::new(
                                "Fenster an den Rändern ziehen zum Vergrößern – oder maximieren.",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    }
                });
            });
            egui::TopBottomPanel::bottom("note_editor_window_bottom").show_inside(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if primary_icon_button(ui, p, UiIcon::Save, 17.5, "Speichern").clicked() {
                        save.set(true);
                    }
                    if ui
                        .add(egui::Button::new("Fertig").corner_radius(CornerRadius::same(RADIUS_BTN)))
                        .clicked()
                    {
                        done.set(true);
                    }
                    ui.add_space(10.0);
                    let paste_target = match target {
                        EditorWindowTarget::Composer => PasteTarget::Composer,
                        EditorWindowTarget::EditNote(_) => PasteTarget::Edit,
                    };
                    if icon_button(ui, p, UiIcon::Paste, 17.0, "Einfügen", false)
                        .on_hover_text(
                            "Text aus der Zwischenablage einfügen (ein Bild wird als Anhang hinzugefügt)",
                        )
                        .clicked()
                    {
                        self.paste_clipboard_text(paste_target);
                    }
                });
            });
            egui::CentralPanel::default().show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| match target {
                EditorWindowTarget::Composer => {
                    ui.horizontal_wrapped(|ui| {
                        draw_ui_icon(ui, 15.0, UiIcon::Clock, None);
                        ui.label(
                            RichText::new("Erinnerung:")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_reminder_str)
                                .desired_width(140.0)
                                .hint_text("JJJJ-MM-TT HH:MM (optional)"),
                        );
                        if ui
                            .add(egui::Button::new("Entfernen").corner_radius(CornerRadius::same(RADIUS_BTN)))
                            .clicked()
                        {
                            self.new_reminder_str.clear();
                        }
                    });
                    ui.add_space(6.0);
                    if self.new_code_language.is_empty() {
                        self.render_template_picker(ui, p);
                        ui.add_space(4.0);
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut self.new_content)
                                .frame(false)
                                .desired_rows(16)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    "Neue Tagesnotiz schreiben... (Markdown unterstützt, Strg+Enter zum Speichern)",
                                ),
                        );
                        if resp.has_focus()
                            && ui.input(|i| {
                                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                            })
                        {
                            save.set(true);
                        }
                    } else {
                        let colors = CodeColors::from_palette(
                            p.is_dark,
                            p.accent,
                            p.success,
                            p.text_muted,
                            p.text_primary,
                        );
                        let resp = code_editor::code_edit_box(
                            ui,
                            "window_composer_code",
                            &self.new_code_language,
                            &mut self.new_content,
                            &colors,
                            20,
                            "Code einfügen... (Strg+Enter zum Speichern)",
                        );
                        if resp.has_focus()
                            && ui.input(|i| {
                                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                            })
                        {
                            save.set(true);
                        }
                    }
                }
                EditorWindowTarget::EditNote(id) => {
                    ui.horizontal_wrapped(|ui| {
                        draw_ui_icon(ui, 15.0, UiIcon::Clock, None);
                        ui.label(
                            RichText::new("Datum:")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                        if add_invalidable_text_edit(
                            ui,
                            p,
                            self.edit_invalid_date,
                            egui::TextEdit::singleline(&mut self.edit_date_str)
                                .desired_width(96.0)
                                .hint_text("JJJJ-MM-TT"),
                        )
                        .changed()
                        {
                            self.edit_invalid_date = false;
                        }
                        ui.label(
                            RichText::new("Uhrzeit:")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                        if add_invalidable_text_edit(
                            ui,
                            p,
                            self.edit_invalid_time,
                            egui::TextEdit::singleline(&mut self.edit_time_str)
                                .desired_width(58.0),
                        )
                        .changed()
                        {
                            self.edit_invalid_time = false;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        draw_ui_icon(ui, 15.0, UiIcon::Clock, None);
                        ui.label(
                            RichText::new("Erinnerung:")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_reminder_str)
                                .desired_width(140.0)
                                .hint_text("JJJJ-MM-TT HH:MM (leer = keine)"),
                        );
                        if ui
                            .add(egui::Button::new("Entfernen").corner_radius(CornerRadius::same(RADIUS_BTN)))
                            .clicked()
                        {
                            self.edit_reminder_str.clear();
                        }
                    });
                    ui.add_space(6.0);
                    if self.edit_code_language.is_empty() {
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut self.edit_content)
                                .frame(false)
                                .desired_rows(16)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    "Notiz bearbeiten... (Markdown unterstützt, Strg+Enter zum Speichern)",
                                ),
                        );
                        if resp.has_focus()
                            && ui.input(|i| {
                                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                            })
                        {
                            save.set(true);
                        }
                        if resp.changed() {
                            self.note_edit_dirty = true;
                        }
                    } else {
                        let colors = CodeColors::from_palette(
                            p.is_dark,
                            p.accent,
                            p.success,
                            p.text_muted,
                            p.text_primary,
                        );
                        let resp = code_editor::code_edit_box(
                            ui,
                            "window_edit_code",
                            &self.edit_code_language,
                            &mut self.edit_content,
                            &colors,
                            20,
                            "Code bearbeiten... (Strg+Enter zum Speichern)",
                        );
                        if resp.has_focus()
                            && ui.input(|i| {
                                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                            })
                        {
                            save.set(true);
                        }
                        if resp.changed() {
                            self.note_edit_dirty = true;
                        }
                    }
                    let _ = id;
                }
                    });
            });
        });

        if save.get() {
            match target {
                EditorWindowTarget::Composer => self.save_new_note(),
                EditorWindowTarget::EditNote(id) => {
                    // Rückgabewert hier nicht nötig: Bei Erfolg läuft die
                    // Bearbeitung im Fenster bewusst weiter (upstream),
                    // bei einem Fehler bleibt es mit den Eingaben offen.
                    self.save_edited_note(id);
                }
            }
        }
        // X-Button und „Fertig“ des Fensters: Bei ungespeicherten Änderungen
        // erst den Verwerfen-Dialog zeigen (wie bei Esc/Abbrechen), statt die
        // Bearbeitung still zu verwerfen. Die Dirty-Prüfung gilt unabhängig
        // von editing_id — auch eine schon beendete Bearbeitung (z. B. nach
        // Datumswechsel) darf nicht still verworfen werden.
        if done.get() || !open {
            if let EditorWindowTarget::EditNote(_) = target {
                if self.note_edit_dirty && self.pending_discard_edit.is_none() {
                    self.pending_discard_edit = Some(DiscardEditTarget::NoteEdit);
                    self.discard_edit_from_window = true;
                    open = true;
                }
            }
        }
        if (done.get() || !open) && self.pending_discard_edit.is_none() {
            // Beim Schließen eines Notiz-Editor-Fensters endet auch die
            // Inline-Bearbeitung derselben Notiz (Abbrechen-Semantik).
            if let EditorWindowTarget::EditNote(id) = target {
                if self.editing_id == Some(id) {
                    self.editing_id = None;
                }
            }
            self.show_editor_window = false;
            self.editor_window_target = None;
        }
    }

    fn render_status_bar(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::symmetric(16, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.db.is_some() {
                        render_pill(ui, "● Verbunden", 12.0, p.success, p.success_soft, None);
                    } else {
                        render_pill(ui, "● Getrennt", 12.0, p.danger, p.danger_soft, None);
                    }
                    ui.separator();
                    ui.label(
                        RichText::new(format!("DB: {}", self.config.db_path.display()))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!("Gesamt: {} Notizen", self.total_notes))
                            .size(12.0)
                            .color(p.text_muted),
                    );

                    if let Some((msg, is_err, when)) = self.status_message.clone() {
                        // Erfolgsmeldungen verblassen nach 8 s; Fehler bleiben
                        // stehen (mit ✕ zum Schließen), damit sie nicht
                        // unbemerkt verschwinden.
                        let visible = is_err || when.elapsed() < Duration::from_secs(8);
                        if visible {
                            ui.separator();
                            let (col, bg) = if is_err {
                                (p.danger, p.danger_soft)
                            } else {
                                (p.accent_text, p.accent_soft)
                            };
                            render_pill(ui, &msg, 12.0, col, bg, None);
                            if is_err
                                && icon_only_button(
                                    ui,
                                    p,
                                    UiIcon::Clear,
                                    13.0,
                                    Vec2::splat(22.0),
                                    Some(p.danger),
                                    p.bg_hover,
                                    "Meldung ausblenden",
                                )
                                .clicked()
                            {
                                self.status_message = None;
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(
                                "Erstellt von CHFDev (Christian Franke) • Open Source (MIT) • Windows 11 x64",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                });
            });
    }

    /// Dialog mit dem Ergebnis der Release-Prüfung: zeigt bei einem neueren
    /// Release Version und Link, sonst eine kurze Bestätigung oder einen Fehler.
    fn render_update_dialog(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_update_dialog {
            return;
        }
        let Some(result) = self.update_result.clone() else {
            self.show_update_dialog = false;
            return;
        };
        let mut open = true;
        egui::Window::new(
            RichText::new("Programm-Update")
                .size(15.0)
                .strong()
                .color(p.text_primary),
        )
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(430.0)
        .show(ctx, |ui| {
            match result {
                Ok(release) => {
                    let is_newer = update::is_newer(
                        &release.version,
                        update::CURRENT_VERSION,
                    );
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(if is_newer { p.accent_soft } else { p.success_soft })
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                draw_ui_icon(
                                    ui,
                                    24.0,
                                    if is_newer { UiIcon::Refresh } else { UiIcon::Check },
                                    None,
                                );
                            });
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if is_newer {
                                    format!("Update verfügbar: {}", release.name)
                                } else {
                                    "MindGrid ist aktuell.".to_string()
                                })
                                .size(14.0)
                                .strong()
                                .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(if is_newer {
                                    format!(
                                        "Installierte Version: {}\nNeue Version: {}",
                                        update::CURRENT_VERSION, release.version
                                    )
                                } else {
                                    format!(
                                        "Installierte Version {} entspricht dem neuesten Release ({}).",
                                        update::CURRENT_VERSION, release.version
                                    )
                                })
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        });
                    });
                    if is_newer {
                        ui.add_space(8.0);
                        if self.update_downloading {
                            let (d, t) = self.update_dl_progress.unwrap_or((0, 0));
                            let frac = if t > 0 { d as f32 / t as f32 } else { 0.0 };
                            ui.label(
                                RichText::new(format!(
                                    "Update {} wird heruntergeladen...",
                                    release.version
                                ))
                                .size(12.0)
                                .color(p.text_muted),
                            );
                            ui.add(
                                egui::ProgressBar::new(frac.clamp(0.0, 1.0))
                                    .animate(true)
                                    .text(if t > 0 {
                                        format!("{:.0} %", frac * 100.0)
                                    } else {
                                        "...".to_string()
                                    }),
                            );
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new("Abbrechen")
                                        .corner_radius(CornerRadius::same(RADIUS_BTN)),
                                )
                                .clicked()
                            {
                                self.update_downloading = false;
                                self.update_dl_receiver = None;
                                self.update_dismissed = true;
                                self.show_update_dialog = false;
                            }
                        } else if let Some(err) = self.update_dl_error.clone() {
                            ui.label(
                                RichText::new(format!("Download fehlgeschlagen: {err}"))
                                    .size(12.0)
                                    .color(p.danger),
                            );
                            ui.add_space(6.0);
                            if primary_icon_button(
                                ui,
                                p,
                                UiIcon::Refresh,
                                17.0,
                                "Erneut versuchen",
                            )
                            .clicked()
                            {
                                self.update_dl_error = None;
                                self.start_update_download(&release);
                            }
                        } else if self.pending_update_setup.is_some() {
                            ui.label(
                                RichText::new(
                                    "Update heruntergeladen – Installation startet, MindGrid wird dafür beendet (offene Eingaben werden gespeichert).",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        } else if release.setup_download_url.is_some() {
                            ui.label(
                                RichText::new(
                                    "Die neue Version wird als Inno-Setup-Paket heruntergeladen und danach automatisch installiert.",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if primary_icon_button(
                                    ui,
                                    p,
                                    UiIcon::Import,
                                    17.0,
                                    "Jetzt herunterladen & installieren",
                                )
                                .clicked()
                                {
                                    self.start_update_download(&release);
                                }
                            });
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if icon_button(
                                ui,
                                p,
                                UiIcon::OpenExternal,
                                16.0,
                                "Release-Seite öffnen",
                                false,
                            )
                            .clicked()
                            {
                                if let Err(e) = open::that_detached(&release.url) {
                                    self.set_status(
                                        format!("Browser konnte nicht geöffnet werden: {e}"),
                                        true,
                                    );
                                }
                                self.show_update_dialog = false;
                            }
                        });
                    }
                }
                Err(err) => {
                    ui.label(
                        RichText::new(err.to_string())
                            .size(13.0)
                            .color(p.danger),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Installierte Version: {}",
                            update::CURRENT_VERSION
                        ))
                        .size(12.0)
                        .color(p.text_muted),
                    );
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Schließen").corner_radius(CornerRadius::same(RADIUS_BTN)))
                    .clicked()
                {
                    self.show_update_dialog = false;
                }
                if icon_button(ui, p, UiIcon::Refresh, 16.0, "Erneut prüfen", false).clicked() {
                    self.show_update_dialog = false;
                    self.start_update_check();
                }
            });
        });
        if !open {
            self.show_update_dialog = false;
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut close_requested = false;

        egui::Window::new("Einstellungen")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(600.0)
            .show(ctx, |ui| {
                // Reiterleiste
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    for &(tab, label) in SettingsTab::ALL {
                        let selected = self.settings_tab == tab;
                        if ui
                            .selectable_label(selected, RichText::new(label).size(14.0))
                            .clicked()
                        {
                            self.settings_tab = tab;
                            self.settings_error = None;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                match self.settings_tab {
                    SettingsTab::Database => {
                        ui.horizontal(|ui| {
                            Frame::new()
                                .fill(p.accent_soft)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    draw_ui_icon(ui, 26.0, UiIcon::Database, None);
                                });
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(
                                        "Open-Source SQLite-Datenbank (Lokal oder Netzlaufwerk)",
                                    )
                                    .size(15.0)
                                    .strong()
                                    .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(
                                        "Für mehrere Clients: Netzlaufwerk-Pfad wählen (z. B. Z:\\MindGrid\\mindgrid.db). Nutzt den netzwerksicheren SQLite-Journal-Modus (DELETE) mit 5s Lock-Timeout.",
                                    )
                                    .size(12.0)
                                    .color(p.text_muted),
                                );
                            });
                        });
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_db_path_input)
                                    .desired_width(325.0),
                            );
                            if icon_button(ui, p, UiIcon::FolderOpen, 17.5, "Öffnen...", false)
                                .on_hover_text("Vorhandene Datenbank-Datei auswählen")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("SQLite Datenbank", &["db", "sqlite", "sqlite3"])
                                    .pick_file()
                                {
                                    self.settings_db_path_input =
                                        path.to_string_lossy().to_string();
                                    self.settings_error = None;
                                }
                            }
                            if icon_button(ui, p, UiIcon::PlusNew, 17.0, "Neu...", false)
                                .on_hover_text("Neuen Datenbank-Speicherort festlegen")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("SQLite Datenbank", &["db", "sqlite", "sqlite3"])
                                    .set_file_name("mindgrid.db")
                                    .save_file()
                                {
                                    self.settings_db_path_input = path.to_string_lossy().to_string();
                                    self.settings_error = None;
                                }
                            }
                        });

                        ui.add_space(14.0);
                        if primary_icon_button(ui, p, UiIcon::Save, 18.0, "Speichern & Verbinden")
                            .clicked()
                        {
                            let trimmed_path = self.settings_db_path_input.trim();
                            if trimmed_path.is_empty() {
                                self.settings_error =
                                    Some("Bitte einen gültigen Datenbankpfad angeben.".into());
                            } else {
                                let new_path = PathBuf::from(trimmed_path);
                                match NoteDb::open(&new_path) {
                                    Ok(db) => {
                                        self.db = Some(db);
                                        self.db_error = None;
                                        self.settings_error = None;
                                        self.config.db_path = new_path.clone();
                                        self.config.backup.backup_dir =
                                            PathBuf::from(self.settings_backup_dir_input.trim());
                                        self.save_config_with_status();
                                        self.refresh_all();
                                        self.set_status(
                                            format!("Verbunden: {}", new_path.display()),
                                            false,
                                        );
                                        close_requested = true;
                                    }
                                    Err(e) => {
                                        self.settings_error = Some(e.clone());
                                        self.set_status(e, true);
                                    }
                                }
                            }
                        }
                    }
                    SettingsTab::Sync => {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Auto-Sync Intervall (Sekunden, 0 = Aus):");
                            ui.add(
                                egui::DragValue::new(&mut self.config.auto_sync_secs)
                                    .range(0..=120),
                            );
                        });
                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut self.config.show_author,
                            "Benutzer/PC-Name bei Notizen anzeigen",
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Änderungen werden im eingestellten Intervall automatisch aus der Datenbank nachgeladen — praktisch, wenn mehrere Clients auf dieselbe Datei zugreifen.",
                            )
                            .size(12.0)
                            .color(p.text_muted),
                        );
                    }
                    SettingsTab::Backup => {

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Backup").size(15.0).strong().color(p.text_primary));
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.config.backup.enabled,
                    "Backup automatisch nach Zeitplan erstellen",
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Inhalt:").size(12.5).color(p.text_muted));
                    ui.checkbox(&mut self.config.backup.include_db, "Datenbank");
                    ui.checkbox(
                        &mut self.config.backup.include_settings,
                        "Einstellungen",
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Zeitplan:");
                    egui::ComboBox::from_id_salt("backup_schedule_combo")
                        .selected_text(self.config.backup.schedule.label())
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for schedule in BackupSchedule::ALL {
                                ui.selectable_value(
                                    &mut self.config.backup.schedule,
                                    *schedule,
                                    schedule.label(),
                                );
                            }
                        });
                    if self.config.backup.schedule == BackupSchedule::Weekly {
                        ui.label("am");
                        egui::ComboBox::from_id_salt("backup_weekday_combo")
                            .selected_text(backup::weekday_label(
                                self.config.backup.backup_weekday,
                            ))
                            .width(110.0)
                            .show_ui(ui, |ui| {
                                for weekday in 1..=7u32 {
                                    ui.selectable_value(
                                        &mut self.config.backup.backup_weekday,
                                        weekday,
                                        backup::weekday_label(weekday),
                                    );
                                }
                            });
                    }
                    if self.config.backup.schedule != BackupSchedule::Off {
                        ui.label("um");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.config.backup.backup_time)
                                .desired_width(52.0)
                                .hint_text("HH:MM"),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Aufbewahrung (Anzahl, 0 = unbegrenzt):");
                    ui.add(
                        egui::DragValue::new(&mut self.config.backup.keep_count).range(0..=100),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Backup-Ordner:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_backup_dir_input)
                            .desired_width(330.0),
                    );
                    if icon_button(ui, p, UiIcon::FolderOpen, 17.0, "Ordner...", false)
                        .on_hover_text("Backup-Ordner auswählen")
                        .clicked()
                    {
                        if let Some(dir) = rfd::FileDialog::new()
                            .set_directory(self.config.backup.effective_backup_dir())
                            .pick_folder()
                        {
                            self.settings_backup_dir_input = dir.to_string_lossy().to_string();
                            self.config.backup.backup_dir = dir;
                        }
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "Letztes Backup: {}",
                        self.config
                            .backup
                            .last_backup
                            .clone()
                            .unwrap_or_else(|| "—".into())
                    ))
                    .size(12.0)
                    .color(p.text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_icon_button(ui, p, UiIcon::Save, 17.0, "Jetzt sichern").clicked() {
                        let selection = BackupSelection {
                            include_db: self.config.backup.include_db,
                            include_settings: self.config.backup.include_settings,
                        };
                        match self.create_backup_now(selection) {
                            Ok(path) => {
                                self.settings_error = None;
                                self.set_status(
                                    format!("Backup erstellt: {}", path.display()),
                                    false,
                                );
                            }
                            Err(e) => {
                                self.settings_error = Some(e.clone());
                                self.set_status(e, true);
                            }
                        }
                    }
                    if icon_button(ui, p, UiIcon::OpenExternal, 17.0, "Backup-Ordner öffnen", false)
                        .clicked()
                    {
                        let dir = self.config.backup.effective_backup_dir();
                        if let Err(e) = open::that_detached(&dir) {
                            self.set_status(
                                format!("Backup-Ordner konnte nicht geöffnet werden: {e}"),
                                true,
                            );
                        }
                    }
                    if icon_button(ui, p, UiIcon::Refresh, 17.0, "Wiederherstellen…", false)
                        .on_hover_text("Datenbank und Einstellungen aus einem Backup-Archiv wiederherstellen")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("MindGrid Backup", &["zip"])
                            .pick_file()
                        {
                            self.backup_restore_path = Some(path);
                        }
                    }
                });

                    }
                    SettingsTab::Drive => self.render_drive_tab(ui, p),
                    SettingsTab::Ki => self.render_ki_settings_tab(ui, p),
                    SettingsTab::ImportExport => {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Import")
                                .size(15.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(4.0);
                        if icon_button(
                            ui,
                            p,
                            UiIcon::Import,
                            17.0,
                            "Markdown importieren...",
                            false,
                        )
                        .on_hover_text(
                            "Markdown-Dateien (.md, .txt) oder ZIP-Archive mit .md-Dateien importieren",
                        )
                        .clicked()
                        {
                            self.handle_import_md_or_zip();
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Export")
                                .size(15.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if icon_button(ui, p, UiIcon::ExportDay, 17.0, "Tag .md", false)
                                .on_hover_text(
                                    "Notizen des ausgewählten Tages als Markdown-Datei exportieren",
                                )
                                .clicked()
                            {
                                self.handle_export_day();
                            }
                            if icon_button(ui, p, UiIcon::ExportAll, 17.0, "Alle .md", false)
                                .on_hover_text(
                                    "Alle Notizen als einzelne Markdown-Dateien exportieren",
                                )
                                .clicked()
                            {
                                self.handle_export_all();
                            }
                            if icon_button(ui, p, UiIcon::ExportZip, 17.0, "Alle .zip", false)
                                .on_hover_text(
                                    "Alle Notizen als einzelne .md-Dateien in einem ZIP-Archiv exportieren",
                                )
                                .clicked()
                            {
                                self.handle_export_zip();
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "\u{201e}Tag .md\u{201c} exportiert die Notizen des ausgewählten Tages, \u{201e}Alle\u{201c} exportiert sämtliche Notizen.",
                            )
                            .size(12.0)
                            .color(p.text_muted),
                        );
                    }
                    SettingsTab::Design => {
                        ui.add_space(4.0);
                        let mut design_changed = false;
                        ui.horizontal(|ui| {
                            ui.label("Farbschema:");
                            egui::ComboBox::from_id_salt("settings_theme_combo")
                                .selected_text(self.config.theme.label())
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    for &t in ThemeId::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut self.config.theme,
                                                t,
                                                t.label(),
                                            )
                                            .changed()
                                        {
                                            design_changed = true;
                                        }
                                    }
                                });
                        });
                        ui.add_space(10.0);
                        ui.label("Akzentfarbe:");
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            for &acc in AccentId::ALL {
                                let selected = self.config.accent == acc;
                                let diameter = if selected { 18.0 } else { 14.5 };
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                                if resp.hovered() && !selected {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        diameter * 0.5 + 2.5,
                                        Stroke::new(1.5_f32, p.border),
                                    );
                                }
                                ui.painter()
                                    .circle_filled(rect.center(), diameter * 0.5, acc.color());
                                if selected {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        diameter * 0.5 + 2.5,
                                        Stroke::new(1.8_f32, p.text_primary),
                                    );
                                }
                                if resp.on_hover_text(acc.label()).clicked() {
                                    self.config.accent = acc;
                                    design_changed = true;
                                }
                            }
                        });
                        ui.add_space(10.0);
                        ui.label("Symbol-Set:");
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("settings_symbol_set_combo")
                                .selected_text(self.config.symbol_set.label())
                                .width(180.0)
                                .show_ui(ui, |ui| {
                                    for &s in SymbolSetId::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut self.config.symbol_set,
                                                s,
                                                s.label(),
                                            )
                                            .changed()
                                        {
                                            crate::symbols::set_active_symbol_set(s);
                                            design_changed = true;
                                        }
                                    }
                                });
                            ui.add_space(10.0);
                            for sym in SYMBOLS.iter().take(3) {
                                draw_symbol_icon(ui, p, 18.0, sym.icon);
                            }
                        });
                        if design_changed {
                            self.save_config_with_status();
                        }
                    }
                    SettingsTab::Updates => {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Nach neuen Releases suchen:");
                            egui::ComboBox::from_id_salt("update_check_combo")
                                .selected_text(self.config.update_check.label())
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for mode in UpdateCheckMode::ALL {
                                        ui.selectable_value(
                                            &mut self.config.update_check,
                                            *mode,
                                            mode.label(),
                                        );
                                    }
                                });
                            if icon_button(ui, p, UiIcon::Refresh, 16.0, "Jetzt prüfen", false)
                                .on_hover_text("Jetzt auf GitHub nach einem neuen Release suchen")
                                .clicked()
                            {
                                self.start_update_check();
                            }
                            if self.update_checking {
                                ui.label(
                                    RichText::new("Prüfe...")
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Installierte Version: {}",
                                update::CURRENT_VERSION
                            ))
                            .size(12.0)
                            .color(p.text_muted),
                        );
                        ui.add_space(6.0);
                        match self.update_result.clone() {
                            Some(Ok(release)) => {
                                if update::is_newer(&release.version, update::CURRENT_VERSION) {
                                    render_pill(
                                        ui,
                                        &format!(
                                            "Update verfügbar: {} ({})",
                                            release.name, release.version
                                        ),
                                        12.0,
                                        p.accent_text,
                                        p.accent_soft,
                                        None,
                                    );
                                    ui.add_space(6.0);
                                    if icon_button(
                                        ui,
                                        p,
                                        UiIcon::OpenExternal,
                                        16.0,
                                        "Release-Seite öffnen",
                                        false,
                                    )
                                    .clicked()
                                    {
                                        if let Err(e) = open::that_detached(&release.url) {
                                            self.set_status(
                                                format!(
                                                    "Release-Seite konnte nicht geöffnet werden: {e}"
                                                ),
                                                true,
                                            );
                                        }
                                    }
                                } else {
                                    render_pill(
                                        ui,
                                        &format!(
                                            "MindGrid ist aktuell (neuestes Release: v{})",
                                            release.version
                                        ),
                                        12.0,
                                        p.success,
                                        p.success_soft,
                                        None,
                                    );
                                }
                            }
                            Some(Err(err)) => {
                                render_pill(ui, &err.to_string(), 12.0, p.danger, p.danger_soft, None);
                            }
                            None => {
                                ui.label(
                                    RichText::new(
                                        "Noch nicht geprüft — die Prüfung fragt das neueste stabile Release auf GitHub ab.",
                                    )
                                    .size(12.0)
                                    .color(p.text_muted),
                                );
                            }
                        }
                    }
                }

                if let Some(err) = &self.settings_error {
                    ui.add_space(8.0);
                    render_pill(ui, err, 12.0, p.danger, p.danger_soft, None);
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "MindGrid v{} • Ersteller: CHFDev (Christian Franke) • MIT-Lizenz",
                        update::CURRENT_VERSION
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new("Schließen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        self.config.backup.backup_dir =
                            PathBuf::from(self.settings_backup_dir_input.trim());
                        self.save_config_with_status();
                        close_requested = true;
                    }
                });
            });

        if close_requested || !open {
            if !open {
                self.config.backup.backup_dir =
                    PathBuf::from(self.settings_backup_dir_input.trim());
                self.save_config_with_status();
            }
            self.show_settings = false;
            self.settings_error = None;
        }
    }
}

/// Reiter des Einstellungs-Modals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Database,
    Sync,
    Backup,
    Drive,
    ImportExport,
    Design,
    Updates,
    Ki,
}

/// Ereignisse der KI-Einstellungs-Threads (Status, Modelle, Pull, Remove).
enum KiSettingsEvent {
    Status(Result<String, String>),
    Models(Result<Vec<(String, String)>, String>),
    ServeStarted(Result<(), String>),
    PullLog(String),
    Pulled(Result<(), String>),
    Removed(Result<String, String>),
}

impl SettingsTab {
    const ALL: &'static [(SettingsTab, &'static str)] = &[
        (SettingsTab::Database, "Datenbank"),
        (SettingsTab::Sync, "Sync"),
        (SettingsTab::Backup, "Backup"),
        (SettingsTab::Drive, "Google Drive"),
        (SettingsTab::ImportExport, "Import/Export"),
        (SettingsTab::Design, "Design"),
        (SettingsTab::Updates, "Updates"),
        (SettingsTab::Ki, "KI"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HelpTab {
    Topics,
    Changelog,
    License,
}

impl HelpTab {
    const ALL: &'static [(HelpTab, &'static str)] = &[
        (HelpTab::Topics, "Hilfethemen"),
        (HelpTab::Changelog, "Changelog"),
        (HelpTab::License, "Lizenz"),
    ];
}

impl MindGridApp {
    /// Hilfe-Modal: Hilfethemen, Changelog und Lizenzinformationen.
    fn render_help_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_help {
            return;
        }
        let mut open = self.show_help;

        egui::Window::new("Hilfe")
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_size(egui::vec2(680.0, 560.0))
            .show(ctx, |ui| {
                // Kein CentralPanel innerhalb des Fensters: egui Bug #901 —
                // CentralPanel in einem Window läuft unten über und schneidet
                // den Inhalt ab. Stattdessen normale Widgets plus eine
                // ScrollArea mit explizit begrenzter Höhe (der Inhalt wird
                // damit scrollbar, statt das Fenster wachsen zu lassen).
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    for &(tab, label) in HelpTab::ALL {
                        let selected = self.help_tab == tab;
                        if ui
                            .selectable_label(selected, RichText::new(label).size(14.0))
                            .clicked()
                        {
                            self.help_tab = tab;
                        }
                    }
                });
                ui.separator();

                let max_content_height =
                    (ui.ctx().screen_rect().height() - 140.0).clamp(240.0, 640.0);
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .max_height(max_content_height)
                    .show(ui, |ui| match self.help_tab {
                        HelpTab::Topics => Self::render_help_topics(ui, p),
                        HelpTab::Changelog => Self::render_help_changelog(ui, p),
                        HelpTab::License => Self::render_help_license(ui, p),
                    });
            });

        self.show_help = open;
    }

    fn render_help_topics(ui: &mut egui::Ui, p: &ThemePalette) {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Hilfethemen")
                .size(17.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new("Kurzanleitung zu den wichtigsten Funktionen von MindGrid.")
                .size(12.5)
                .color(p.text_muted),
        );
        ui.add_space(6.0);

        for (title, body) in [
            (
                "Notizen erstellen und bearbeiten",
                "Oben im Composer Uhrzeit, Symbol und Sprache wählen, Text eingeben und mit \
                 \u{201e}Notiz speichern\u{201c} oder Strg+Enter sichern. Eine bestehende Notiz \
                 lässt sich über den \u{201e}Bearbeiten\u{201c}-Button auf der Karte, per \
                 Doppelklick auf die Karte oder über das Kontextmenü (Rechtsklick) öffnen — \
                 wahlweise im Editor-Fenster.",
            ),
            (
                "Markdown und Code",
                "Der Editor unterstützt Markdown: # Überschrift, - Liste, [] Aufgabe, **Fett**, \
                 `Code`. Über die Sprachauswahl (z. B. Rust, Python, SQL) wird der Text als Code \
                 mit Syntaxhervorhebung dargestellt; der Editor zeigt Zeilennummern und \
                 Markdown-Vorschau.",
            ),
            (
                "Anhänge",
                "Über \u{201e}Anhang\u{201c} im Composer oder \u{201e}Anhang hinzufügen\u{201c} im \
                 Kontextmenü einer Notiz lassen sich Dateien anhängen. Bilder zeigen eine \
                 Vorschau; über die Symbole auf der Karte öffnet man Anhänge extern oder \
                 entfernt sie.",
            ),
            (
                "Kalender und Termine",
                "Über \u{201e}Kalender\u{201c} in der oberen Leiste erreicht man die \
                 Monatsansicht mit Termin- und Notiz-Badges pro Tag. Termine werden im \
                 Termin-Editor angelegt und bearbeitet; das Kontextmenü eines Tages löscht \
                 alle Notizen des Tages (mit Bestätigung).",
            ),
            (
                "Wissensdatenbank",
                "\u{201e}Wissen\u{201c} öffnet die Wiki-Ansicht: Artikel mit Kategorien, \
                 Markdown, [[Wikilinks]] zwischen Artikeln und automatischen Backlinks. Die \
                 Suche greift auf Titel und Inhalt zu.",
            ),
            (
                "Import und Export",
                "Import: Markdown-/Textdateien (.md, .txt) und ZIP-Archive mit .md-Dateien. \
                 Export: einzelner Tag \
                 (Tag .md), alle Notizen (Alle .md) oder alle Notizen als ZIP-Archiv \
                 (Alle .zip).",
            ),
            (
                "Backup und Wiederherstellung",
                "In \u{201e}Datenbank & Sync\u{201c} unter Backup: Inhalt (Datenbank und/oder \
                 Einstellungen), Zeitplan (Aus, Täglich, Wöchentlich) und Zielordner wählen, \
                 dann \u{201e}Jetzt sichern\u{201c} für ein manuelles Backup. Beim Start \
                 erkannte Backups lassen sich über das Wiederherstellen-Fenster zurückspielen.",
            ),
            (
                "Designs",
                "Über das Design-Dropdown stehen helle, dunkle und farbige Designs bereit — \
                 darunter die Glas-Themes \u{201e}Transparent (Dunkel)\u{201c} und \
                 \u{201e}Transparent (Hell)\u{201c} mit milchglasartigen, durchscheinenden \
                 Flächen. Die Akzentfarbe (Farbpunkte) färbt Buttons, Auswahl und Markierungen.",
            ),
            (
                "Datenbank und Multi-Client-Sync",
                "Standardmäßig liegt die SQLite-Datenbank im Anwendungsprofil \
                 (AppData\\Roaming\\MindGrid). Über \u{201e}Datenbank & Sync\u{201c} lässt sich \
                 ein anderer Speicherort (z. B. Netzlaufwerk) wählen; mit \
                 Auto-Sync-Intervall > 0 erkennt MindGrid Änderungen anderer Clients und \
                 lädt sie automatisch nach.",
            ),
        ] {
            egui::CollapsingHeader::new(
                RichText::new(title).size(14.5).strong().color(p.text_primary),
            )
            .default_open(false)
            .show(ui, |ui| {
                ui.label(RichText::new(body).size(13.0).color(p.text_primary));
            });
        }
        ui.add_space(8.0);
    }

    fn render_help_changelog(ui: &mut egui::Ui, p: &ThemePalette) {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Changelog")
                .size(17.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new("Wichtige Änderungen pro Version.")
                .size(12.5)
                .color(p.text_muted),
        );
        ui.add_space(6.0);

        for (version, entries) in [
            (
                "1.3.3",
                &[
                    "Neu: Ansicht-Umschaltung als Dropdown-Menü in der Top-Bar statt Segmented Control — kompakter, mit Icons und Tooltips pro Eintrag.",
                ][..],
            ),
            (
                "1.3.2",
                &[
                    "Fix: Segmented-Control-Buttons sind jetzt über die gesamte Fläche klickbar (Hit-Test nach den Inhalten registriert) und stehen weiter auseinander (6px Abstand).",
                    "Fix: Blauer Akzentbalken am linken Rand der Notizkarten entfernt.",
                ][..],
            ),
            (
                "1.3.1",
                &[
                    "Fix: Segmented-Control-Buttons in der Kopfzeile reagierten nicht auf Klicks (doppeltes allocate_exact_size mit Breite 0).",
                ][..],
            ),
            (
                "1.3.0",
                &[
                    "Neu: Moderneres UI — Segmented Control in der Kopfzeile für die Ansicht-Umschaltung (gleitendes Akzent-Highlight), Suche direkt in der Top-Bar (Strg+F), Symbolfilter als Dropdown in der Seitenleiste.",
                    "Neu: Notizkarten mit farbigem Akzentbalken am linken Rand, Aktions-Buttons per Hover-Reveal (erst bei Mouseover sichtbar), mehr Abstand zwischen den Karten (16px).",
                    "Fix: Einheitliches Corner-Radius (12px), größere Typografie im Tages-Header (28px), verbesserte Leer-Zustände für leere Tage.",
                ][..],
            ),
            (
                "1.2.5",
                &[
                    "Neu: Backups lassen sich in Google Drive speichern (Einstellungen → Google Drive, OAuth2 mit Scope „drive.file“). Inkl. Hochladen, Liste, Herunterladen/Wiederherstellen und automatischem Upload nach dem zeitgesteuerten Backup.",
                    "Fix: Das Panel „Übersicht & Suche“ (und die Wiki-Liste) ließ sich per Maus nicht schmaler ziehen und sprang auf die alte Breite zurück — die Datums-Jump-Leiste und die Suchbox forderten mehr Mindestbreite als das Panel hergab.",
                ][..],
            ),
            (
                "1.2.3",
                &[
                    "Neu: Installer auf Inno Setup umgestellt (mindgrid-setup.exe, Per-User-Installation, Silent-Modus).",
                    "Neu: Automatisches Update — nach der Prüfung wird die neue Version selbstständig heruntergeladen und der Upgradeprozess automatisch gestartet; offene Eingaben werden dabei gespeichert und MindGrid beendet.",
                    "Fix: Notiz-Editor-Fenster speichert wieder zuverlässig (erneutes Speichern, Tageswechsel, optimistische Sperre).",
                ][..],
            ),
            (
                "1.1.11",
                &[
                    "Neu: Eingebautes Terminal mit echter PowerShell-Sitzung, VT-Emulation, 256 Farben und 10.000 Zeilen Scrollback.",
                    "Neu: Terminal-Eingabe mit Steuerzeichen (Strg+C, Strg+L, Pfeiltasten), Maus-Scroll und Zwischenablage (Strg+V).",
                    "Neu: Die Terminal-Ansicht passt Gitter und PTY automatisch an die Fenstergröße an und bietet neue Sitzungen nach Prozessende.",
                ][..],
            ),
            (
                "1.1.10",
                &[
                    "Behoben: Ansichts-Buttons (Notizen, Kalender, Wissen) funktionieren wieder, während der Chat geöffnet ist.",
                    "Behoben: Die Eingabezeile des Chats (Text, Anhänge, Emojis, Senden) bleibt unten sichtbar, statt hinter den Panelrand zu rutschen.",
                    "Behoben: Der Installer schreibt die korrekte App-Version in die Uninstall-Metadaten; der Release-Workflow prüft App- und Installer-Version gegen den Tag.",
                ][..],
            ),
            (
                "1.1.9",
                &[
                    "Neu: Team-Chat im lokalen Netzwerk — Kanäle und Direktnachrichten, Emojis und Anhänge (bis 8 MB), lokale Benutzerverwaltung mit Passwort-Hashing. Ein Client übernimmt per Klick die Host-Rolle, andere Instanzen finden den Host per Netzwerksuche.",
                    "Neu: Chat-Einstellungen — eigener TCP-Port konfigurierbar, zuletzt verwendete Host-Adresse wird gemerkt; Online-Status und Unread-Zähler in der Kanalliste.",
                ][..],
            ),
            (
                "1.1.8",
                &[
                    "Neu: Todo-Checkboxen ([ ]/[x]) sind in der Markdown-Vorschau direkt anklickbar und speichern die Notiz sofort.",
                    "Neu: „Mehr anzeigen“-Toggles für lange Code-Vorschauen, Termin-Details und Notiz-Vorschauen im Kalender; Lösch-Button in der Wiki-Artikelliste und Clear-Button im Wiki-Suchfeld.",
                    "Neu: Bestätigungs-Dialoge vor jedem Löschen (Notiz, Termin, Anhang) und Rückfrage beim Verwerfen ungespeicherter Änderungen; Esc bricht Editoren ab, Strg+F springt in die Suche, F5 aktualisiert.",
                    "Geändert: Kontrast optimiert — Akzentfarbe als Textfarbe jetzt WCAG-geprüft (accent_text), gedämpfte Sekundärtexte in hellen Designs dunkler, Validierungsfehler bei Zeit/Datum mit roter Umrandung.",
                    "Geändert: Barrierefreiheit — Tastaturfokus-Ringe, Zeiger-Cursor und Screenreader-Infos für eigene Buttons; Suchtreffer mit Textausschnitt und Hervorhebung, Suche mit Debounce statt Vollaktualisierung.",
                ][..],
            ),
            (
                "1.1.7",
                &[
                    "Neu: Der Installer legt den Abhängigkeits-Lizenzbericht (THIRD_PARTY_LICENSES.md) neben LICENSE.txt und README.md im Programmordner ab.",
                    "Geändert: Copyright-Jahr in der Lizenz korrigiert; .gitignore schützt künftig vor versehentlich committeten Nutzerdaten.",
                ][..],
            ),
            (
                "1.1.6",
                &[
                    "Neu: UI- und Notiz-Symbole stammen jetzt aus dem Open-Source-Icon-Set Lucide (ISC-Lizenz) — als eingebetteter Icon-Font bleiben sie bei jeder Auflösung und Skalierung scharf.",
                    "Geändert: Symbole sind jetzt einfarbig im Lucide-Stil; die bisherigen Icon-Farben (blau, rot, bernstein, grün, indigo) bleiben als Grundfarben erhalten.",
                ][..],
            ),
            (
                "1.1.5",
                &[
                    "Geändert: Import und Export sind jetzt im Reiter \\u{201e}Import/Export\\u{201c} des Einstellungs-Fensters statt in der Kopfzeile.",
                    "Aufgeräumt: Die obere Leiste zeigt nur noch Heute, Ansicht-Umschalter sowie Hilfe und Einstellungen — die Design-Auswahl gibt es im Reiter \\u{201e}Design\\u{201c}.",
                ][..],
            ),
            (
                "1.1.4",
                &[
                    "Neu: zentrales Einstellungs-Fenster mit Reitern (Datenbank, Sync, Backup, Design, Updates) — ersetzt das bisherige \\u{201e}Datenbank & Sync\\u{201c}-Modal.",
                    "Neu: Update-Ergebnis wird im Reiter \\u{201e}Updates\\u{201c} angezeigt, inkl. \\u{201e}Release-Seite öffnen\\u{201c}-Button bei verfügbarem Update.",
                    "Design-Auswahl zusätzlich im Reiter \\u{201e}Design\\u{201c} (Schnellauswahl bleibt in der Kopfzeile).",
                ][..],
            ),
            (
                "1.1.3",
                &[
                    "Neu: Einfügen-Button im Notiz-Editor-Fenster (Text aus der Zwischenablage, Bilder werden als Anhang übernommen).",
                    "Neu: Update-Prüfung — sucht manuell über \\u{201e}Jetzt prüfen\\u{201c} oder wahlweise beim Start nach neuen Releases auf GitHub und verlinkt die Release-Seite.",
                    "Entfernt: Import von SiYuan-Exporten (.sy.zip) — der Markdown-Import (.md/.txt/.zip) bleibt unverändert.",
                ][..],
            ),
            (
                "1.1.2",
                &[
                    "Fix: Hilfe-Modal ist wieder scrollbar (egui-Fix #901, Text wurde unten abgeschnitten).",
                    "Fix: mehrere Datenverlust-Befunde beseitigt (Paste-Bild beim Bearbeiten, Markdown-Preamble, Thematic Break, leere Uhrzeit, Attachment-Refs, Wiki-Löschen).",
                    "Fix: Datenbank verbessert (title_lower-Migration, Batch-Anhang-Query, einheitliche updated_at-Formate, Umlaut-Suche) und Parser erweitert (HTML-Entitäten, h1–h6, Blockzustände über Zeilengrenzen).",
                ][..],
            ),
            (
                "1.1.1",
                &[
                    "Neu: Hilfe-Dialog mit Hilfethemen, Changelog und Lizenzinformationen (über den \u{201e}?\u{201c}-Button oben rechts).",
                ][..],
            ),
            (
                "1.1.0",
                &[
                    "Neu: Backup-Funktion — Datenbank und/oder Einstellungen, selektiv wählbar, zeitgesteuert (täglich/wöchentlich) oder manuell über \u{201e}Jetzt sichern\u{201c}.",
                    "Neu: Wiederherstellen-Fenster zum Zurückspielen von Backup-Archiven.",
                    "Fix: \u{201e}Bearbeiten\u{201c}-Button auf Notizkarten reagiert wieder (Klickbereich der Karte wird jetzt vor den Buttons registriert).",
                    "Fix: Das Editor-Fenster behält nach dem manuellen Verkleinern seine Größe (keine automatische Vergrößerung mehr).",
                ][..],
            ),
            (
                "1.0.2",
                &[
                    "Wiki: erweiterte Bearbeitung mit Toolbar und Anhängen.",
                    "Neu: transparente Designs (dunkel/hell) mit Glas-Optik.",
                ][..],
            ),
            (
                "1.0.1",
                &[
                    "Windows-Installer (mindgrid-setup.exe) für die Installation unter Windows x64.",
                    "CI-Release-Workflow: automatische Builds und GitHub Releases pro Tag.",
                ][..],
            ),
            (
                "1.0.0",
                &[
                    "Erste Version: tägliches Notizbuch mit Markdown, Code-Editor und Syntaxhervorhebung.",
                    "Monatskalender mit Terminen, Wissensdatenbank mit [[Wikilinks]].",
                    "Open-Source-SQLite-Datenbank mit Multi-Client-Sync über Netzlaufwerke.",
                    "Import/Export (Markdown, ZIP, SiYuan) sowie Themen und Akzentfarben.",
                ][..],
            ),
        ] {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Version {version}"))
                    .size(14.5)
                    .strong()
                    .color(p.accent_text),
            );
            for entry in entries {
                ui.label(
                    RichText::new(format!("  •  {entry}"))
                        .size(13.0)
                        .color(p.text_primary),
                );
            }
        }
        ui.add_space(8.0);
    }

    fn render_help_license(ui: &mut egui::Ui, p: &ThemePalette) {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Lizenz")
                .size(17.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("MindGrid wird unter der MIT-Lizenz veröffentlicht.")
                .size(13.0)
                .color(p.text_primary),
        );
        ui.add_space(6.0);

        Frame::new()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "MIT License\n\nCopyright (c) 2026 CHFDev (Christian Franke)\n\n\
Permission is hereby granted, free of charge, to any person obtaining a copy \
of this software and associated documentation files (the \u{201c}Software\u{201d}), to deal \
in the Software without restriction, including without limitation the rights \
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:\n\n\
The above copyright notice and this permission notice shall be included in all \
copies or substantial portions of the Software.\n\n\
THE SOFTWARE IS PROVIDED \u{201c}AS IS\u{201d}, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.",
                    )
                    .size(12.5)
                    .color(p.text_primary),
                );
            });

        ui.add_space(8.0);
        ui.label(
            RichText::new("Projekt und Quellcode")
                .size(14.5)
                .strong()
                .color(p.text_primary),
        );
        ui.hyperlink_to(
            "https://github.com/Chris140280/MindGrid",
            "https://github.com/Chris140280/MindGrid",
        );
        ui.label(
            RichText::new(
                "Den vollständigen Lizenztext findest du in der Datei LICENSE im \
Projektverzeichnis.",
            )
            .size(12.5)
            .color(p.text_muted),
        );

        ui.add_space(8.0);
        ui.label(
            RichText::new("Verwendete Open-Source-Bibliotheken")
                .size(14.5)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(
                "eframe/egui (MIT/Apache-2.0), rusqlite + SQLite (MIT, SQLite Public Domain), \
chrono (MIT/Apache-2.0), serde & serde_json (MIT/Apache-2.0), rfd (MIT), open (MIT), \
directories (MIT/Apache-2.0), arboard (MIT/Apache-2.0), image (MIT), zip (MIT). \
Die jeweiligen Lizenztexte liegen den Bibliotheken in den CRATE-Ordnern von Cargo bei.",
            )
            .size(12.5)
            .color(p.text_muted),
        );
        ui.add_space(8.0);
    }
}

impl eframe::App for MindGridApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.check_periodic_sync(ctx);
        self.check_scheduled_backup();
        self.check_due_reminders();
        self.poll_image_decodes(ctx);
        self.poll_update_check(ctx);
        self.poll_gdrive(ctx);
        self.poll_lansync();
        self.poll_ki();
        self.poll_ki_settings();
        self.poll_update_download(ctx);
        self.handle_global_shortcuts(ctx);
        self.handle_dropped_files(ctx);
        self.run_search_debounce(ctx);
        let p = apply_theme(ctx, self.config.theme, self.config.accent);
        crate::symbols::set_active_symbol_set(self.config.symbol_set);

        self.render_top_bar(ctx, &p);
        self.render_status_bar(ctx, &p);
        self.chat_poll(ctx);
        if self.config.show_mindmap {
            self.mindmap_tick();
            self.render_mindmap_view(ctx, &p);
        } else if self.config.show_chat {
            self.render_chat_view(ctx, &p);
        } else if self.config.show_ki {
            self.render_ki_chat_view(ctx, &p);
        } else if self.config.show_terminal {
            // Terminal laeuft im eigenen Fenster; das Hauptfenster zeigt die
            // klassische Notiz-Ansicht.
            if self.config.ki_sidebar {
                self.render_ki_sidebar(ctx, &p);
            }
            self.render_left_panel(ctx, &p);
            self.render_right_panel(ctx, &p);
        } else if self.config.show_wiki {
            self.render_wiki_view(ctx, &p);
        } else if self.config.show_calendar {
            self.render_calendar_day_panel(ctx, &p);
            self.render_calendar_view(ctx, &p);
        } else {
            if self.config.ki_sidebar {
                self.render_ki_sidebar(ctx, &p);
            }
            self.render_left_panel(ctx, &p);
            self.render_right_panel(ctx, &p);
        }
        if self.config.show_terminal {
            self.render_terminal_view(ctx, &p);
        } else if self.terminal.is_some() {
            // Terminal-Ansicht wurde verlassen (z. B. über die Ansichts-
            // Auswahl in der Top-Bar): Sitzung beenden, damit Reader-Thread
            // und PTY-Channel aufgeräumt werden — sonst läuft die Shell
            // unbemerkt weiter und der ungebundene Channel füllt sich
            // ungebremst. Zentrale Stelle statt einzelner Klick-Handler.
            self.terminal_shutdown();
        }
        self.render_settings_modal(ctx, &p);
        self.render_help_modal(ctx, &p);
        self.render_backup_restore_modal(ctx, &p);
        self.render_day_delete_modal(ctx, &p);
        self.render_wiki_delete_modal(ctx, &p);
        self.render_delete_confirm_modals(ctx, &p);
        self.render_discard_edit_modal(ctx, &p);
        self.render_appointment_editor(ctx, &p);
        self.render_note_editor_window(ctx, &p);
        self.render_update_dialog(ctx, &p);
        self.render_command_palette(ctx, &p);
        self.render_history_window(ctx, &p);
        self.render_graph_window(ctx, &p);
        self.render_lansync_window(ctx, &p);
        self.render_drop_hint(ctx, &p);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Chat-Verbindung und ggf. Chat-Host sauber beenden.
        self.chat_disconnect();
        // Eigenen Mindmap-Präsenz-Heartbeat entfernen.
        self.mindmap_on_exit();
        // Terminal-Sitzung beenden.
        self.terminal_shutdown();
        self.save_all_on_exit();
        // Entpackte Anhänge aufräumen; offene Dateien in externen Programmen
        // lassen sich auf Windows evtl. nicht löschen — Fehler ignorieren.
        let _ = fs::remove_dir_all(attachment_temp_dir());
    }
}

/// Letzter Tag des Monats.
fn month_end(year: i32, month: u32) -> NaiveDate {
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    first_next
        .and_then(|d| d.pred_opt())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 28).unwrap_or(NaiveDate::MIN))
}

/// Layoutet Text und kürzt ihn mit Auslassungspunkten, bis er in `max_width` passt.
fn fit_text(
    painter: &egui::Painter,
    text: String,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut galley = painter.layout_no_wrap(text.clone(), font.clone(), color);
    if galley.size().x > max_width {
        let mut shortened = text;
        // Grob sprunghaft kürzen statt zeichenweise, damit sehr lange Texte
        // nicht pro Zelle und Frame hunderte Layout-Durchläufe kosten.
        while shortened.chars().count() > 1 {
            let step = (shortened.chars().count() / 4).max(1);
            for _ in 0..step {
                shortened.pop();
            }
            galley = painter.layout_no_wrap(format!("{shortened}…"), font.clone(), color);
            if galley.size().x <= max_width {
                break;
            }
        }
    }
    galley
}

fn symbol_label(icon: &str) -> &'static str {
    SYMBOLS
        .iter()
        .find(|s| s.icon == icon)
        .map(|s| s.label)
        .unwrap_or("Notiz")
}

pub(crate) fn draw_ui_icon(ui: &mut egui::Ui, size: f32, icon: UiIcon, tint: Option<Color32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_ui_icon(ui.painter(), rect, icon, tint);
}

fn draw_symbol_icon(ui: &mut egui::Ui, p: &ThemePalette, size: f32, symbol: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_symbol_icon(ui.painter(), rect, symbol, p.accent_text);
}

/// Zeichnet ein Notiz-Symbol inline in einer Zeile, passend zum aktiven
/// Symbol-Set (Modern = Lucide-Glyph, Emoji = Text, Outline/Filled = SVG).
fn draw_inline_symbol(ui: &mut egui::Ui, p: &ThemePalette, symbol: &str, size: f32) {
    let set = crate::symbols::active_symbol_set();
    if set.is_svg() {
        let px = (size * 2.0).round().max(8.0) as u32;
        if let Some(tex) = crate::symbols::symbol_texture(ui.ctx(), set, symbol, p.accent_text, px)
        {
            let tsize = tex.size();
            ui.add(
                egui::Image::new(egui::load::SizedTexture::new(
                    tex.id(),
                    egui::vec2(tsize[0] as f32, tsize[1] as f32),
                ))
                .fit_to_exact_size(Vec2::splat(size)),
            );
            return;
        }
    }
    if set == crate::symbols::SymbolSetId::Modern {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        paint_symbol_icon(ui.painter(), r, symbol, p.accent_text);
    } else {
        ui.label(RichText::new(symbol).size(size));
    }
}

fn with_alpha_color(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Rendert ein TextEdit; bei `invalid` mit roter Umrandung (Inline-Feedback
/// für Parse-Fehler statt nur einer Meldung in der Statusleiste).
fn add_invalidable_text_edit<'a>(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    invalid: bool,
    edit: egui::TextEdit<'a>,
) -> egui::Response {
    if invalid {
        let prev = ui.visuals_mut().widgets.inactive.bg_stroke;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.3_f32, p.danger);
        let r = ui.add(edit);
        ui.visuals_mut().widgets.inactive.bg_stroke = prev;
        r
    } else {
        ui.add(edit)
    }
}

/// Kopfbereich eines Bestätigungs-Modals (Warn-Icon, Titel, Untertitel).
fn confirm_modal_header(ui: &mut egui::Ui, p: &ThemePalette, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        Frame::new()
            .fill(p.danger_soft)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                draw_ui_icon(ui, 24.0, UiIcon::Delete, Some(p.danger));
            });
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .strong()
                    .size(17.0)
                    .color(p.text_primary),
            );
            ui.label(RichText::new(subtitle).size(12.5).color(p.text_muted));
        });
    });
}

/// Button-Zeile eines Bestätigungs-Modals: Danger-Aktion, dann Abbrechen.
fn confirm_modal_buttons(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    confirm: &mut bool,
    cancel: &mut bool,
) {
    if danger_icon_button(ui, p, UiIcon::Delete, 17.5, "Endgültig löschen").clicked() {
        *confirm = true;
    }
    if ui
        .add(egui::Button::new("Abbrechen").corner_radius(CornerRadius::same(RADIUS_BTN)))
        .clicked()
    {
        *cancel = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn custom_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    icon_tint: Option<Color32>,
    label: &str,
    fill: Color32,
    hover_fill: Color32,
    stroke: Stroke,
    hover_stroke: Stroke,
    text_color: Color32,
    corner_radius: u8,
) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color);
    let pad_x = 11.0;
    let pad_y = 6.0;
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let w = pad_x * 2.0 + icon_size + gap + galley.size().x;
    let h = (icon_size.max(galley.size().y) + pad_y * 2.0).max(32.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            if label.is_empty() {
                "Schaltfläche"
            } else {
                label
            },
        )
    });

    let (bg, bd) = if resp.is_pointer_button_down_on() {
        (p.accent_soft, Stroke::new(1.3_f32, p.accent))
    } else if resp.hovered() {
        (hover_fill, hover_stroke)
    } else {
        (fill, stroke)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(corner_radius),
        bg,
        bd,
        egui::StrokeKind::Inside,
    );

    if resp.has_focus() {
        ui.painter().rect(
            rect.expand(2.5),
            CornerRadius::same(corner_radius + 2),
            Color32::TRANSPARENT,
            Stroke::new(1.5_f32, p.accent),
            egui::StrokeKind::Outside,
        );
    }

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
        Vec2::splat(icon_size),
    );
    paint_ui_icon(ui.painter(), icon_rect, icon, icon_tint);

    if !label.is_empty() {
        let text_pos = pos2(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, text_color);
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
    active: bool,
) -> egui::Response {
    let fill = if active { p.accent_soft } else { p.bg_card };
    let stroke = if active {
        Stroke::new(1.3_f32, p.accent)
    } else {
        Stroke::new(1.0_f32, p.border)
    };
    let color = if active {
        p.accent_text
    } else {
        p.text_primary
    };
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        None,
        label,
        fill,
        p.bg_hover,
        stroke,
        Stroke::new(1.2_f32, p.accent_border),
        color,
        9,
    )
}

pub(crate) fn primary_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
) -> egui::Response {
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        Some(p.text_on_accent),
        label,
        p.accent,
        p.accent,
        Stroke::NONE,
        Stroke::new(1.2_f32, p.text_on_accent),
        p.text_on_accent,
        10,
    )
}

fn danger_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
) -> egui::Response {
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        Some(p.text_on_danger),
        label,
        p.danger,
        p.danger,
        Stroke::NONE,
        Stroke::new(1.2_f32, p.text_on_danger),
        p.text_on_danger,
        9,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_only_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    box_size: Vec2,
    tint: Option<Color32>,
    hover_fill: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(box_size, Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip.to_owned())
    });
    let fill = if resp.is_pointer_button_down_on() {
        p.accent_soft
    } else if resp.hovered() {
        hover_fill
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if resp.has_focus() {
        Stroke::new(1.5_f32, p.accent)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, p.border)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    paint_ui_icon(ui.painter(), icon_rect, icon, tint);
    resp.on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[allow(clippy::too_many_arguments)]
fn symbol_tile(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: &str,
    tooltip: &str,
    selected: bool,
    tile_size: Vec2,
    icon_size: f32,
    idle_fill: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(tile_size, Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip.to_owned())
    });
    let (fill, stroke) = if resp.has_focus() || selected {
        (p.accent_soft, Stroke::new(1.8_f32, p.accent))
    } else if resp.hovered() {
        (p.bg_hover, Stroke::new(1.2_f32, p.accent_border))
    } else {
        (idle_fill, Stroke::new(1.0_f32, p.border_subtle))
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    paint_symbol_icon(ui.painter(), icon_rect, icon, p.accent_text);
    resp.on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn render_code_language_picker(ui: &mut egui::Ui, id_salt: &str, selected: &mut String) {
    let selected_label = if selected.is_empty() {
        "Text (Markdown)".to_string()
    } else {
        code_editor::language_label(selected).to_string()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(RichText::new(selected_label).size(13.0))
        .width(160.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, String::new(), "Text (Markdown)");
            for lang in code_editor::CODE_LANGUAGES {
                ui.selectable_value(selected, lang.id.to_string(), lang.label);
            }
        });
}

pub(crate) fn render_symbol_picker(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    selected_symbol: &mut String,
    tile_size: Vec2,
    icon_size: f32,
    idle_fill: Color32,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for sym in SYMBOLS {
            let selected = *selected_symbol == sym.icon;
            if symbol_tile(
                ui, p, sym.icon, sym.label, selected, tile_size, icon_size, idle_fill,
            )
            .clicked()
            {
                *selected_symbol = sym.icon.to_string();
            }
        }
    });
}

fn render_pill(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    text_color: Color32,
    bg: Color32,
    border: Option<Color32>,
) {
    let mut frame = Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 3));
    if let Some(b) = border {
        frame = frame.stroke(Stroke::new(1.0_f32, b));
    }
    frame.show(ui, |ui| {
        ui.label(RichText::new(text).size(size).strong().color(text_color));
    });
}

#[allow(clippy::too_many_arguments)]
fn sidebar_tree_row(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    count: usize,
    badge: Option<&str>,
    selected: bool,
    font_size: f32,
    bold: bool,
    height: f32,
) -> egui::Response {
    let width = ui.available_width().max(100.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.to_owned())
    });
    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if selected || resp.has_focus() {
        Stroke::new(1.0_f32, p.accent_border)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        border,
        egui::StrokeKind::Inside,
    );

    if selected {
        let indicator = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, rect.top() + 5.0),
            Vec2::new(3.0, rect.height() - 10.0),
        );
        ui.painter()
            .rect_filled(indicator, CornerRadius::same(2), p.accent);
    }

    let text_color = if selected {
        p.accent_text
    } else {
        p.text_primary
    };
    let font = if bold {
        FontId::proportional(font_size + 0.3)
    } else {
        FontId::proportional(font_size)
    };
    let text_galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, text_color);
    let label_pos = egui::pos2(
        rect.left() + 10.0,
        rect.center().y - text_galley.size().y * 0.5,
    );
    ui.painter().galley(label_pos, text_galley, text_color);

    // Count pill on the right (bei 0 abgedimmt, damit leere Zeilen nicht wie
    // Inhalte wirken)
    let count_is_zero = count == 0;
    let count_text_color = if selected {
        p.accent_text
    } else if count_is_zero {
        with_alpha_color(p.text_muted, 100)
    } else {
        p.text_muted
    };
    let count_str = count.to_string();
    let count_galley =
        ui.painter()
            .layout_no_wrap(count_str, FontId::proportional(11.5), count_text_color);
    let pill_w = (count_galley.size().x + 12.0).max(22.0);
    let pill_h = 18.0;
    let pill_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - pill_w - 6.0, rect.center().y - pill_h * 0.5),
        Vec2::new(pill_w, pill_h),
    );
    if !count_is_zero || selected {
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(9),
            if selected { p.bg_card } else { p.bg_input },
        );
    }
    ui.painter().galley(
        egui::pos2(
            pill_rect.center().x - count_galley.size().x * 0.5,
            pill_rect.center().y - count_galley.size().y * 0.5,
        ),
        count_galley,
        count_text_color,
    );

    if let Some(badge_text) = badge {
        let b_galley = ui.painter().layout_no_wrap(
            badge_text.to_string(),
            FontId::proportional(11.0),
            p.text_on_accent,
        );
        let b_w = b_galley.size().x + 10.0;
        let b_rect = egui::Rect::from_min_size(
            egui::pos2(pill_rect.left() - b_w - 6.0, rect.center().y - 9.0),
            Vec2::new(b_w, 18.0),
        );
        ui.painter()
            .rect_filled(b_rect, CornerRadius::same(9), p.accent);
        ui.painter().galley(
            egui::pos2(
                b_rect.center().x - b_galley.size().x * 0.5,
                b_rect.center().y - b_galley.size().y * 0.5,
            ),
            b_galley,
            p.text_on_accent,
        );
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn make_text_format(
    font_id: egui::FontId,
    color: Color32,
    background: Color32,
    strikethrough: bool,
    p: &ThemePalette,
) -> egui::TextFormat {
    egui::TextFormat {
        font_id,
        color,
        background,
        strikethrough: if strikethrough {
            Stroke::new(1.0_f32, p.text_muted)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_inline_markdown(
    ui: &mut egui::Ui,
    prefix: &str,
    text: &str,
    p: &ThemePalette,
    base_color: Color32,
    font_size: f32,
    strikethrough: bool,
    family: &egui::FontFamily,
) {
    let mut job = egui::text::LayoutJob::default();
    let normal_fmt = make_text_format(
        egui::FontId::new(font_size, family.clone()),
        base_color,
        Color32::TRANSPARENT,
        strikethrough,
        p,
    );
    let bold_color = if p.is_dark {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    let bold_fmt = make_text_format(
        egui::FontId::new(font_size + 0.6, family.clone()),
        bold_color,
        Color32::TRANSPARENT,
        strikethrough,
        p,
    );
    let code_fmt = make_text_format(
        egui::FontId::monospace((font_size - 0.5).max(10.0)),
        p.accent_text,
        p.bg_input,
        strikethrough,
        p,
    );

    if !prefix.is_empty() {
        job.append(prefix, 0.0, normal_fmt.clone());
    }

    let mut rest = text;
    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let next_is_bold = match (next_bold, next_code) {
            (Some(_), None) => Some(true),
            (Some(b), Some(c)) => Some(b < c),
            (None, Some(_)) => Some(false),
            (None, None) => None,
        };

        match next_is_bold {
            Some(true) => {
                let Some(b) = next_bold else { break };
                if b > 0 {
                    job.append(&rest[..b], 0.0, normal_fmt.clone());
                }
                let after = &rest[b + 2..];
                if let Some(end) = after.find("**") {
                    if end > 0 {
                        job.append(&after[..end], 0.0, bold_fmt.clone());
                        rest = &after[end + 2..];
                        continue;
                    }
                }
                job.append("**", 0.0, normal_fmt.clone());
                rest = after;
            }
            Some(false) => {
                let Some(c) = next_code else { break };
                if c > 0 {
                    job.append(&rest[..c], 0.0, normal_fmt.clone());
                }
                let after = &rest[c + 1..];
                if let Some(end) = after.find('`') {
                    if end > 0 {
                        job.append(&after[..end], 0.0, code_fmt.clone());
                        rest = &after[end + 1..];
                        continue;
                    }
                }
                job.append("`", 0.0, normal_fmt.clone());
                rest = after;
            }
            None => {
                job.append(rest, 0.0, normal_fmt.clone());
                break;
            }
        }
    }

    ui.label(job);
}

fn render_code_block(ui: &mut egui::Ui, code: &str, p: &ThemePalette) {
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(code).monospace().color(p.accent_text));
        });
}

/// Markdown-Preview inkl. klickbarer Todo-Checkboxen (`interactive = true`).
/// Gibt die Indizes der angeklickten `[ ]`/`[x]`-Zeilen zurück.
pub(crate) fn render_markdown_preview(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
) -> Vec<usize> {
    render_markdown_preview_impl(
        ui,
        content,
        p,
        interactive,
        p.text_primary,
        p.text_muted,
        p.accent_text,
    )
}

/// Wie `render_markdown_preview`, aber mit eigenen Textfarben — z. B. weißer
/// Text auf gefärbten Mindmap-Knoten.
pub(crate) fn render_markdown_preview_colored(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
    text: Color32,
    muted: Color32,
    accent_text: Color32,
) -> Vec<usize> {
    render_markdown_preview_impl(ui, content, p, interactive, text, muted, accent_text)
}

fn render_markdown_preview_impl(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    interactive: bool,
    text: Color32,
    muted: Color32,
    accent_text: Color32,
) -> Vec<usize> {
    let body_size = ui.style().text_styles[&egui::TextStyle::Body].size;
    let mut in_code_block = false;
    let mut code_lines: Vec<&str> = Vec::new();
    let mut clicked_todos: Vec<usize> = Vec::new();

    for (line_idx, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code_lines.join("\n"), p);
                code_lines.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            code_lines.push(line);
            continue;
        }

        if trimmed.trim() == "---" {
            ui.separator();
        } else if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h1).size(18.5).strong().color(text));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h2).size(16.0).strong().color(text));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h3).size(14.5).strong().color(accent_text));
        } else if let Some(todo) = trimmed
            .strip_prefix("- [ ] ")
            .or_else(|| trimmed.strip_prefix("[ ] "))
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let sense = if interactive {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (box_rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), sense);
                ui.painter().rect(
                    box_rect,
                    CornerRadius::same(4),
                    if interactive && resp.hovered() {
                        p.bg_hover
                    } else {
                        p.bg_input
                    },
                    Stroke::new(1.4_f32, p.accent),
                    egui::StrokeKind::Inside,
                );
                if interactive {
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Checkbox,
                            true,
                            "Aufgabe als erledigt markieren".to_owned(),
                        )
                    });
                    if resp.clicked() {
                        clicked_todos.push(line_idx);
                    }
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                render_inline_markdown(
                    ui,
                    "",
                    todo,
                    p,
                    text,
                    body_size,
                    false,
                    &egui::FontFamily::Proportional,
                );
            });
        } else if let Some(done) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
            .or_else(|| trimmed.strip_prefix("[x] "))
            .or_else(|| trimmed.strip_prefix("[X] "))
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let sense = if interactive {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (box_rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), sense);
                ui.painter()
                    .rect_filled(box_rect, CornerRadius::same(4), p.success);
                paint_ui_icon(
                    ui.painter(),
                    box_rect.shrink(2.0),
                    UiIcon::Check,
                    Some(p.text_on_success),
                );
                if interactive {
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Checkbox,
                            true,
                            "Aufgabe wieder öffnen".to_owned(),
                        )
                    });
                    if resp.clicked() {
                        clicked_todos.push(line_idx);
                    }
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                render_inline_markdown(
                    ui,
                    "",
                    done,
                    p,
                    muted,
                    body_size,
                    true,
                    &egui::FontFamily::Proportional,
                );
            });
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            render_inline_markdown(
                ui,
                "•  ",
                item,
                p,
                text,
                body_size,
                false,
                &egui::FontFamily::Proportional,
            );
        } else {
            render_inline_markdown(
                ui,
                "",
                line,
                p,
                text,
                body_size,
                false,
                &egui::FontFamily::Proportional,
            );
        }
    }

    if in_code_block && !code_lines.is_empty() {
        render_code_block(ui, &code_lines.join("\n"), p);
    }

    clicked_todos
}

/// Stabiler Schlüssel für „Mehr anzeigen“-Toggles über alle Previews.
fn preview_toggle_key(kind: &str, id: i64) -> i64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut hasher);
    id.hash(&mut hasher);
    hasher.finish() as i64
}

/// Extrahiert alle eindeutigen `[[Wikilink]]`-Ziele aus einem Text (in Reihenfolge).
pub(crate) fn extract_wikilinks(content: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        match after.find("]]") {
            Some(end) => {
                let target = after[..end].trim();
                if !target.is_empty() && !out.iter().any(|t| t == target) {
                    out.push(target.to_string());
                }
                rest = &after[end + 2..];
            }
            None => break,
        }
    }
    out
}

/// Rendert eine Textzeile mit klickbaren `[[Wikilinks]]`; normaler Text
/// durchläuft die übliche Inline-Markdown-Formatierung (fett, Code).
/// Rendert eine Fließtext-Zeile inkl. `[[Wikilinks]]`, Anhang-Referenzen
/// (`![bild](attachment:N)`, `[dokument](attachment:N)`) und Schrift-Spans.
fn render_wiki_line(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
    clicked_attachments: &mut Vec<i64>,
    textures: &HashMap<i64, egui::TextureHandle>,
) {
    let mut rest = text;
    while !rest.is_empty() {
        match find_attachment_ref(rest) {
            Some((start, end, name, id, is_image)) => {
                if start > 0 {
                    render_wiki_line_plain(ui, &rest[..start], p, size, clicked);
                }
                if is_image {
                    render_wiki_image(ui, p, textures, id, &name, clicked_attachments);
                } else if ui
                    .link(
                        RichText::new(format!("📄 {name}"))
                            .size(size)
                            .color(p.accent_text),
                    )
                    .on_hover_text("Anhang öffnen")
                    .clicked()
                {
                    clicked_attachments.push(id);
                }
                rest = &rest[end..];
            }
            None => {
                render_wiki_line_plain(ui, rest, p, size, clicked);
                break;
            }
        }
    }
}

/// Wikilinks und Schrift-Spans ohne Anhang-Referenzen.
fn render_wiki_line_plain(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
) {
    match find_font_span(text) {
        Some((start, spec, open_end, close_start, end)) => {
            if start > 0 {
                render_wiki_links(ui, &text[..start], p, size, clicked);
            }
            let (family, span_size) = font_span_format(&spec, size);
            render_wiki_links_family(
                ui,
                &text[open_end..close_start],
                p,
                span_size,
                clicked,
                &family,
            );
            render_wiki_line_plain(ui, &text[end..], p, size, clicked);
        }
        None => render_wiki_links(ui, text, p, size, clicked),
    }
}

/// `[[Wikilinks]]` im Fließtext sind klickbar.
fn render_wiki_links(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
) {
    render_wiki_links_family(ui, text, p, size, clicked, &egui::FontFamily::Proportional);
}

fn render_wiki_links_family(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    size: f32,
    clicked: &mut Vec<String>,
    family: &egui::FontFamily,
) {
    if !text.contains("[[") {
        render_inline_markdown(ui, "", text, p, p.text_primary, size, false, family);
        return;
    }
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find("[[") {
            Some(start) => {
                if start > 0 {
                    render_inline_markdown(
                        ui,
                        "",
                        &rest[..start],
                        p,
                        p.text_primary,
                        size,
                        false,
                        family,
                    );
                }
                let after = &rest[start + 2..];
                if let Some(end) = after.find("]]") {
                    let target = after[..end].trim();
                    if !target.is_empty() {
                        if ui
                            .link(RichText::new(target).size(size).color(p.accent_text))
                            .on_hover_text(format!("Artikel „{target}“ öffnen"))
                            .clicked()
                        {
                            clicked.push(target.to_string());
                        }
                    } else {
                        ui.label(RichText::new("[[]]").size(size).color(p.text_muted));
                    }
                    rest = &after[end + 2..];
                } else {
                    // Unvollständiger Link ohne schließende Klammer.
                    ui.label(
                        RichText::new(&rest[start..])
                            .size(size)
                            .color(p.text_primary),
                    );
                    break;
                }
            }
            None => {
                render_inline_markdown(ui, "", rest, p, p.text_primary, size, false, family);
                break;
            }
        }
    }
}

/// Bild in der Wiki-Vorschau (Textur vorab per `ensure_wiki_textures` laden).
fn render_wiki_image(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    textures: &HashMap<i64, egui::TextureHandle>,
    id: i64,
    name: &str,
    clicked_open: &mut Vec<i64>,
) {
    match textures.get(&id) {
        Some(tex) => {
            let resp = ui
                .add(
                    egui::Image::new(tex)
                        .max_size(egui::vec2(480.0, 360.0))
                        .corner_radius(CornerRadius::same(8)),
                )
                .on_hover_text(format!("{name} – Klick zum Öffnen"));
            if resp.clicked() {
                clicked_open.push(id);
            }
        }
        None => {
            ui.label(
                RichText::new(format!("🖼 {name}"))
                    .size(13.0)
                    .color(p.text_muted),
            );
        }
    }
}

/// Sucht die nächste `![name](attachment:N)`- bzw. `[name](attachment:N)`-Referenz.
/// Gibt (start, end_exclusive, name, id, ist_bild) zurück.
fn find_attachment_ref(text: &str) -> Option<(usize, usize, String, i64, bool)> {
    // Marker OHNE öffnende Klammer: `abs` zeigt auf den Start von
    // "attachment:", damit `text[..abs].ends_with("](")` (Offsets der
    // Link-Klammer) und `text[..abs - 2]` stimmen.
    const MARKER: &str = "attachment:";
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find(MARKER) {
        let abs = search_from + rel;
        let after = &text[abs + MARKER.len()..];
        // Nur akzeptieren, wenn unmittelbar nach der Ziffern-ID die
        // schließende Klammer folgt; fehlt sie, weiter suchen statt die
        // gesamte Suche per `?` abzubrechen — dahinter kann ein korrekter
        // Ref stehen.
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(id) = digits.parse::<i64>() else {
            search_from = abs + MARKER.len();
            continue;
        };
        if !after[digits.len()..].starts_with(')') {
            search_from = abs + MARKER.len();
            continue;
        }
        if !text[..abs].ends_with("](") {
            search_from = abs + MARKER.len();
            continue;
        }
        let before = &text[..abs - 2];
        // Gleiches Muster-Kriterium wie in strip_attachment_ref: die gefundene
        // Klammer darf kein weiteres `[`/`]` bis zum Link einschliessen.
        let Some(open) = before
            .rfind('[')
            .filter(|&o| !before[o + 1..].contains('[') && !before[o + 1..].contains(']'))
        else {
            search_from = abs + MARKER.len();
            continue;
        };
        let bytes = text.as_bytes();
        let is_image = open > 0 && bytes[open - 1] == b'!';
        let name = &text[open + 1..abs - 2];
        let start = if is_image { open - 1 } else { open };
        let end = abs + MARKER.len() + digits.len() + 1;
        return Some((start, end, name.to_string(), id, is_image));
    }
    None
}

/// Prüft, ob eine Zeile ausschließlich eine Bild-Referenz ist.
fn parse_attachment_image(trimmed: &str) -> Option<(String, i64)> {
    if !trimmed.starts_with("![") {
        return None;
    }
    let (start, end, name, id, is_image) = find_attachment_ref(trimmed)?;
    if is_image && start == 0 && end == trimmed.len() {
        Some((name, id))
    } else {
        None
    }
}

/// Sucht den nächsten Schrift-Span `{{f:Name|s:Größe}}Text{{/f}}`.
/// Gibt (start, spec, open_end, close_start, end_exclusive) zurück.
fn find_font_span(text: &str) -> Option<(usize, String, usize, usize, usize)> {
    let open = text.find("{{")?;
    let close_rel = text[open..].find("}}")?;
    let spec = text[open + 2..open + close_rel].to_string();
    let spec_clean = spec.replace(' ', "");
    if !(spec_clean.starts_with("f:") || spec_clean.starts_with("s:")) {
        return None;
    }
    let open_end = open + close_rel + 2;
    const CLOSE: &str = "{{/f}}";
    let close_rel = text[open_end..].find(CLOSE)?;
    let close_start = open_end + close_rel;
    Some((
        open,
        spec_clean,
        open_end,
        close_start,
        close_start + CLOSE.len(),
    ))
}

/// Löst einen Span-Spec (`f:Name|s:18`) in FontFamily + Größe auf;
/// nicht angegebene Werte werden vom Basiswert übernommen.
fn font_span_format(spec: &str, base_size: f32) -> (egui::FontFamily, f32) {
    let mut family = egui::FontFamily::Proportional;
    let mut size = base_size;
    for part in spec.split('|') {
        if let Some(name) = part.strip_prefix("f:") {
            if !name.is_empty() {
                // Nur erlaubte Schriftarten übernehmen (WIKI_FONTS, in
                // main.rs als FontFamily registriert): Ein unbekannter Name
                // würde beim Layout in epaint paniken ("FontFamily ... is
                // not bound to any fonts") und die ganze App reißen.
                // Groß-/Kleinschreibung wird auf die registrierte Schreibweise
                // angeglichen; unbekannte Namen fallen auf die Standard-Family
                // zurück.
                let canonical = WIKI_FONTS.iter().find(|f| f.eq_ignore_ascii_case(name));
                if let Some(&canonical) = canonical {
                    family = egui::FontFamily::Name(canonical.into());
                }
            }
        } else if let Some(sz) = part.strip_prefix("s:") {
            if let Ok(v) = sz.parse::<f32>() {
                if (6.0..=96.0).contains(&v) {
                    size = v;
                }
            }
        }
    }
    (family, size)
}

/// Parst eine Markdown-Tabellenzeile in Zellen.
fn parse_table_row(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !(t.len() >= 2 && t.starts_with('|') && t.ends_with('|')) {
        return None;
    }
    Some(
        t[1..t.len() - 1]
            .split('|')
            .map(|c| c.trim().to_string())
            .collect(),
    )
}

/// Erkennung der Trennzeile `|---|:---:|`.
fn is_table_separator(row: &[String]) -> bool {
    !row.is_empty()
        && row.iter().all(|c| {
            let c = c.trim().trim_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

fn render_markdown_table(ui: &mut egui::Ui, rows: &[Vec<String>], p: &ThemePalette) {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 || rows.is_empty() {
        return;
    }
    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            egui::Grid::new(ui.id().with("md_table"))
                .striped(true)
                .min_col_width(56.0)
                .show(ui, |ui| {
                    for (ri, row) in rows.iter().enumerate() {
                        for ci in 0..cols {
                            let cell = row.get(ci).cloned().unwrap_or_default();
                            let mut text = RichText::new(cell).size(13.0);
                            text = if ri == 0 {
                                text.strong().color(p.text_primary)
                            } else {
                                text.color(p.text_primary)
                            };
                            ui.label(text);
                        }
                        ui.end_row();
                    }
                });
        });
}

/// Entfernt alle Referenzen auf einen Anhang aus dem Markdown (inkl. Zeile).
fn strip_attachment_ref(content: &str, attachment_id: i64) -> String {
    let needle = format!("(attachment:{attachment_id})");
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(pos) = rest.find(&needle) {
        let before = &rest[..pos];
        // Nur die Klammer entfernen, die tatsaechlich zum Muster
        // `[name](attachment:N)` gehoert: zwischen `[` und `(attachment:`
        // darf kein weiteres `[` oder `]` liegen. Andernfalls wuerde ein
        // Freitext-Klammer-Paar wie `Siehe [Kapitel 1] ... (attachment:5)`
        // den gesamten Artikelinhalt dazwischen abschneiden.
        match before
            .rfind('[')
            .filter(|&o| !before[o + 1..].contains('[') && !before[o + 1..].contains(']'))
        {
            Some(open) => {
                // "!"-Präfix von Bildern mitsamt Klammer entfernen.
                let cut = if open > 0 && before.as_bytes()[open - 1] == b'!' {
                    open - 1
                } else {
                    open
                };
                out.push_str(&before[..cut]);
            }
            None => out.push_str(before),
        }
        rest = &rest[pos + needle.len()..];
        if let Some(stripped) = rest.strip_prefix(')') {
            rest = stripped;
        }
        if let Some(stripped) = rest.strip_prefix("\r\n") {
            rest = stripped;
        } else if let Some(stripped) = rest.strip_prefix('\n') {
            rest = stripped;
        }
    }
    out.push_str(rest);
    out
}

/// Sammelt alle im Markdown referenzierten Anhang-IDs als echte
/// Markdown-Links `](attachment:N)`; Freitext wie „(attachment:5)“ wird
/// ignoriert, damit er das Aufräumen nicht blockiert.
fn extract_attachment_ids(content: &str) -> Vec<i64> {
    const MARKER: &str = "](attachment:";
    let mut ids = Vec::new();
    let mut rest = content;
    while let Some(pos) = rest.find(MARKER) {
        let after = &rest[pos + MARKER.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        // Ziffern-ID plus unmittelbar folgende schließende Klammer verlangen.
        if !digits.is_empty() && after[digits.len()..].starts_with(')') {
            if let Ok(id) = digits.parse::<i64>() {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        rest = after;
    }
    ids
}

/// Markdown-Vorschau für Wiki-Artikel: Überschriften, Listen, Tabellen,
/// Bilder/Anhänge und klickbare `[[Wikilinks]]`.
fn render_wiki_body(
    ui: &mut egui::Ui,
    content: &str,
    p: &ThemePalette,
    clicked: &mut Vec<String>,
    clicked_attachments: &mut Vec<i64>,
    textures: &HashMap<i64, egui::TextureHandle>,
) {
    let body_size = ui.style().text_styles[&egui::TextStyle::Body].size;
    let mut in_code_block = false;
    let mut code_lines: Vec<&str> = Vec::new();

    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code_lines.join("\n"), p);
                code_lines.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            i += 1;
            continue;
        }
        if in_code_block {
            code_lines.push(line);
            i += 1;
            continue;
        }

        // Allein stehende Bild-Referenz als Bildblock rendern.
        if let Some((name, id)) = parse_attachment_image(trimmed) {
            render_wiki_image(ui, p, textures, id, &name, clicked_attachments);
            i += 1;
            continue;
        }

        // Tabellenblock sammeln und rendern — nur wenn die Zeile tatsächlich
        // eine gültige Tabellenzeile ist. Beginnt sie zwar mit "|", ist aber
        // keine gültige Zeile (z. B. "| Notiz" ohne abschließendes "|"), fällt
        // sie durch zur normalen Text-Darstellung; so schreitet die Schleife in
        // jedem Pfad fort (sonst Endlosschleife, weil i unverändert bliebe und
        // das äußere continue das i += 1 überspringen würde).
        if trimmed.starts_with('|') && parse_table_row(lines[i]).is_some() {
            let mut rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() {
                match parse_table_row(lines[i]) {
                    Some(r) => {
                        rows.push(r);
                        i += 1;
                    }
                    None => break,
                }
            }
            rows.retain(|r| !is_table_separator(r));
            render_markdown_table(ui, &rows, p);
            continue;
        }

        if trimmed.trim() == "---" {
            ui.separator();
        } else if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h1).size(18.5).strong().color(p.text_primary));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h2).size(16.0).strong().color(p.text_primary));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h3).size(14.5).strong().color(p.accent_text));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(RichText::new("•  ").size(body_size).color(p.text_primary));
                render_wiki_line(
                    ui,
                    item,
                    p,
                    body_size,
                    clicked,
                    clicked_attachments,
                    textures,
                );
            });
        } else if let Some(dot) = trimmed.find(". ") {
            let num = &trimmed[..dot];
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        RichText::new(format!("{num}.  "))
                            .size(body_size)
                            .color(p.text_primary),
                    );
                    render_wiki_line(
                        ui,
                        &trimmed[dot + 2..],
                        p,
                        body_size,
                        clicked,
                        clicked_attachments,
                        textures,
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    render_wiki_line(
                        ui,
                        line,
                        p,
                        body_size,
                        clicked,
                        clicked_attachments,
                        textures,
                    );
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                render_wiki_line(
                    ui,
                    line,
                    p,
                    body_size,
                    clicked,
                    clicked_attachments,
                    textures,
                );
            });
        }
        i += 1;
    }

    if in_code_block && !code_lines.is_empty() {
        render_code_block(ui, &code_lines.join("\n"), p);
    }
}

/// Verfügbare Schriftarten für die Wiki-Textgestaltung (in main.rs registriert).
const WIKI_FONTS: &[&str] = &[
    "Arial",
    "Calibri",
    "Candara",
    "Corbel",
    "Georgia",
    "Impact",
    "Segoe UI",
    "Tahoma",
    "Times New Roman",
    "Trebuchet MS",
    "Verdana",
    "Courier New",
    "Consolas",
];

const WIKI_SIZES: &[f32] = &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0];

/// Kleine Schaltfläche der Wiki-Werkzeugleiste.
fn small_toolbar_button(ui: &mut egui::Ui, p: &ThemePalette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(p.text_primary))
            .fill(p.bg_card)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .corner_radius(CornerRadius::same(6)),
    )
}

/// Zähler für eindeutige Temp-Dateinamen (verhindert überschriebene Dateien,
/// wenn gleichnamige Anhänge mehrfach geöffnet werden).
static OPEN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Ordner für zum Öffnen entpackte Anhänge; wird beim Beenden der App geleert.
/// Pro App-Instanz (PID) eindeutig, damit mehrere Instanzen sich nicht
/// gegenseitig ihre Temp-Dateien löschen.
fn attachment_temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("MindGrid-{}", std::process::id()))
}

/// Entfernt verwaiste Anhang-Temp-Verzeichnisse von beendeten/crashed
/// Instanzen (älter als 24 Stunden). Fehler werden ignoriert.
fn cleanup_stale_attachment_temp_dirs() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let max_age = Duration::from_secs(24 * 60 * 60);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !(name.starts_with("MindGrid-") || name.starts_with("T2Notes-")) {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|age| age > max_age);
        if stale {
            let _ = fs::remove_dir_all(path);
        }
    }
}

/// Schreibt Daten in eine temporäre Datei und öffnet sie mit dem
/// im System verknüpften Programm (z. B. Bildbetrachter oder PDF-Reader).
/// Das Öffnen läuft bewusst ohne Shell (`cmd /C start`), damit Metazeichen in
/// importierten Dateinamen nicht als Befehl interpretiert werden können.
fn open_bytes_externally(file_name: &str, data: &[u8]) -> Result<(), String> {
    let safe_name = Path::new(file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| "Ungültiger Anhangsname.".to_string())?;
    let dir = attachment_temp_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Temp-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    let unique = format!(
        "{}-{:x}-{}",
        Local::now().timestamp_nanos_opt().unwrap_or_default(),
        OPEN_COUNTER.fetch_add(1, Ordering::Relaxed),
        safe_name
    );
    let path = dir.join(unique);
    fs::write(&path, data)
        .map_err(|e| format!("Temporäre Datei konnte nicht geschrieben werden: {e}"))?;

    open::that_detached(&path).map_err(|e| format!("Anhang konnte nicht geöffnet werden: {e}"))
}

/// Sortiert die Suchtreffer des Übersichtsfensters nach der gewählten Regel.
/// Baut einen Suchtreffer-Snippet: Bei vorhandenem Suchbegriff um dessen
/// erstes Vorkommen herum, sonst den Zeilenanfang; immer mit „…“-Ellipse.
fn build_search_snippet(line: &str, term: &str, max_chars: usize) -> String {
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
fn find_case_insensitive_range(hay: &str, needle: &str) -> Option<(usize, usize)> {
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
fn render_snippet_with_highlight(ui: &mut egui::Ui, preview: &str, term: &str, p: &ThemePalette) {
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

fn sort_search_results(notes: &mut [Note], sort: SearchSort) {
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

fn symbol_order(symbol: &str) -> usize {
    SYMBOLS
        .iter()
        .position(|s| s.icon == symbol)
        .unwrap_or(usize::MAX)
}

fn format_size(size_bytes: i64) -> String {
    let bytes = size_bytes.max(0) as f64;
    if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{size_bytes} B")
    }
}

/// Dekodiert Bilddaten in ein `ColorImage` (ohne Textur-Upload, damit dieser
/// auf dem UI-Thread erst bei Ankunft des Ergebnisses erfolgt).
fn decode_image_data(data: &[u8]) -> Option<egui::ColorImage> {
    let rgba = image::load_from_memory(data).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

/// Startet die Bild-Dekodierung in einem Hintergrund-Thread (inkl.
/// `catch_unwind`, damit ein Panik in der Dekodierung die App nicht reißt);
/// das Ergebnis wird per Kanal geliefert und pro Frame gepollt.
fn spawn_image_decode_job(
    attachment_id: i64,
    file_name: String,
    data: Vec<u8>,
    is_wiki: bool,
) -> BackgroundDecodeJob {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode_image_data(&data)));
        let _ = tx.send(result.unwrap_or(None));
    });
    BackgroundDecodeJob {
        attachment_id,
        file_name,
        is_wiki,
        receiver: rx,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_attachments(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    attachments: &[Attachment],
    textures: &mut HashMap<i64, egui::TextureHandle>,
    failed: &mut HashSet<i64>,
    db: Option<&NoteDb>,
    jobs: &mut Vec<BackgroundDecodeJob>,
    open_request: &mut Option<i64>,
    delete_request: &mut Option<i64>,
) {
    ui.separator();
    ui.horizontal(|ui| {
        draw_ui_icon(ui, 14.0, UiIcon::Paperclip, Some(p.text_muted));
        ui.label(
            RichText::new("Anhänge")
                .size(12.0)
                .strong()
                .color(p.text_muted),
        );
    });

    for att in attachments {
        match att.kind {
            AttachmentKind::Image => {
                let in_flight = jobs.iter().any(|j| j.attachment_id == att.id);
                if !textures.contains_key(&att.id) && !failed.contains(&att.id) && !in_flight {
                    if let Some(db) = db {
                        match db.get_attachment_data(att.id) {
                            Ok(data) => {
                                // Dekodierung + Textur-Upload laufen im
                                // Hintergrund; das Ergebnis wird pro Frame
                                // gepollt.
                                jobs.push(spawn_image_decode_job(
                                    att.id,
                                    att.file_name.clone(),
                                    data,
                                    false,
                                ));
                            }
                            Err(_) => {
                                // Anhang nicht (mehr) lesbar: ebenfalls nicht
                                // bei jedem Frame erneut laden.
                                failed.insert(att.id);
                            }
                        }
                    }
                }

                if let Some(texture) = textures.get(&att.id) {
                    let native = texture.size_vec2();
                    let max_w = (ui.available_width() - 96.0).max(140.0);
                    let max_h = 320.0;
                    let scale = (max_w / native.x).min(max_h / native.y).min(1.0);
                    let display = Vec2::new(native.x * scale, native.y * scale);
                    let image_resp = ui
                        .add(
                            egui::Image::new(egui::load::SizedTexture::new(texture.id(), display))
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .interact(Sense::click());
                    if image_resp.clicked() {
                        *open_request = Some(att.id);
                    }
                    image_resp.on_hover_text(format!("{} öffnen", att.file_name));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} • {} • {}",
                                att.file_name,
                                format_size(att.size_bytes),
                                image_size_label(&native)
                            ))
                            .size(11.5)
                            .color(p.text_muted),
                        );
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::OpenExternal,
                            14.0,
                            Vec2::new(26.0, 22.0),
                            None,
                            p.bg_hover,
                            "Bild öffnen",
                        )
                        .clicked()
                        {
                            *open_request = Some(att.id);
                        }
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::Delete,
                            14.0,
                            Vec2::new(26.0, 22.0),
                            Some(p.danger),
                            p.danger_soft,
                            "Anhang löschen",
                        )
                        .clicked()
                        {
                            *delete_request = Some(att.id);
                        }
                    });
                } else if in_flight {
                    // Platzhalter in Zielgröße, damit das Layout nicht springt,
                    // während das Bild noch dekodiert wird.
                    let frame = Frame::new()
                        .fill(p.bg_input)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(14));
                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0));
                            ui.label(
                                RichText::new(format!("{} wird geladen…", att.file_name))
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                    });
                } else if failed.contains(&att.id) {
                    // Dekodierung fehlgeschlagen: klar kennzeichnen statt
                    // stumm als Dokument-Chip zu erscheinen.
                    let frame = Frame::new()
                        .fill(p.danger_soft)
                        .stroke(Stroke::new(1.0_f32, p.danger))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10));
                    let mut open_failed = false;
                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_ui_icon(ui, 16.0, UiIcon::Picture, Some(p.danger));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&att.file_name)
                                        .size(11.5)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(
                                        "Bild konnte nicht geladen werden — zum Öffnen extern klicken",
                                    )
                                    .size(11.0)
                                    .color(p.danger),
                                );
                            });
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::OpenExternal,
                                14.0,
                                Vec2::new(26.0, 22.0),
                                Some(p.danger),
                                Color32::TRANSPARENT,
                                "Extern öffnen",
                            )
                            .clicked()
                            {
                                open_failed = true;
                            }
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Delete,
                                14.0,
                                Vec2::new(26.0, 22.0),
                                Some(p.danger),
                                Color32::TRANSPARENT,
                                "Anhang löschen",
                            )
                            .clicked()
                            {
                                *delete_request = Some(att.id);
                            }
                        });
                    });
                    if open_failed {
                        *open_request = Some(att.id);
                    }
                } else {
                    // Bild konnte nicht dekodiert werden -> als Dokument-Chip zeigen
                    render_document_chip(ui, p, att, open_request, delete_request);
                }
            }
            AttachmentKind::Document => {
                render_document_chip(ui, p, att, open_request, delete_request);
            }
        }
        ui.add_space(4.0);
    }
}

fn image_size_label(size: &egui::Vec2) -> String {
    format!("{}×{} px", size.x.round() as i64, size.y.round() as i64)
}

fn render_document_chip(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    att: &Attachment,
    open_request: &mut Option<i64>,
    delete_request: &mut Option<i64>,
) {
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_ui_icon(ui, 20.0, UiIcon::Document, None);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&att.file_name)
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Dokument • {} • {}",
                            format_size(att.size_bytes),
                            att.created_at
                        ))
                        .size(11.0)
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Delete,
                        14.0,
                        Vec2::new(26.0, 24.0),
                        Some(p.danger),
                        p.danger_soft,
                        "Anhang löschen",
                    )
                    .clicked()
                    {
                        *delete_request = Some(att.id);
                    }
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::OpenExternal,
                        14.0,
                        Vec2::new(26.0, 24.0),
                        None,
                        p.bg_hover,
                        "Anhang öffnen (mit Standardprogramm)",
                    )
                    .clicked()
                    {
                        *open_request = Some(att.id);
                    }
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::{extract_attachment_ids, find_attachment_ref};
    use chrono::NaiveTime;

    #[test]
    fn test_parse_time_input_validation() {
        assert_eq!(
            crate::input_parse::parse_time_input("09:30").unwrap(),
            NaiveTime::from_hms_opt(9, 30, 0).unwrap()
        );
        assert_eq!(
            crate::input_parse::parse_time_input("14:05:45").unwrap(),
            NaiveTime::from_hms_opt(14, 5, 45).unwrap()
        );
        assert!(crate::input_parse::parse_time_input("25:00").is_err());
        assert!(crate::input_parse::parse_time_input("14.30").is_err());
        // Leere/Whitespace-Eingabe im Pflichtfeld ist ein Validierungsfehler.
        assert!(crate::input_parse::parse_time_input("").is_err());
        assert!(crate::input_parse::parse_time_input("   ").is_err());
    }

    #[test]
    fn test_find_attachment_ref_continues_after_broken_ref() {
        // Ref ohne schließende Klammer darf die Suche nicht abbrechen —
        // der korrekte Ref dahinter muss gefunden werden.
        let text = "![kaputt](attachment:12 ohne Klammer und [dok](attachment:7)";
        let (start, end, name, id, is_image) = find_attachment_ref(text).unwrap();
        assert_eq!(id, 7);
        assert_eq!(name, "dok");
        assert!(!is_image);
        assert_eq!(&text[start..end], "[dok](attachment:7)");
    }

    #[test]
    fn test_find_attachment_ref_valid_image() {
        let text = "Vorher ![bild](attachment:5) Nachher";
        let (start, end, name, id, is_image) = find_attachment_ref(text).unwrap();
        assert_eq!(id, 5);
        assert_eq!(name, "bild");
        assert!(is_image);
        assert_eq!(&text[start..end], "![bild](attachment:5)");
    }

    #[test]
    fn test_extract_attachment_ids_rejects_free_text() {
        // Echte Markdown-Links werden erkannt …
        assert_eq!(
            extract_attachment_ids("Text [a](attachment:3) und ![b](attachment:8)"),
            vec![3, 8]
        );
        // … Freitext mit Marker nicht (blockiert sonst das Aufräumen).
        assert!(extract_attachment_ids(
            "Siehe (attachment:5) im Handbuch und attachment:7 ohne Klammern"
        )
        .is_empty());
        // Unvollständige Links ohne schließende Klammer zählen ebenfalls nicht.
        assert!(extract_attachment_ids("[a](attachment:9").is_empty());
    }
}
