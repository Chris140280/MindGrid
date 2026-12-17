//! Google-Drive-Anbindung: Settings-Tab und Hintergrund-Tasks.
//!
//! Aus ui.rs ausgelagert, damit die Drive-Logik (OAuth-Verbindung, Upload,
//! Liste, Download, Löschen) kompakt an einer Stelle liegt.

use chrono::Local;
use eframe::egui::{self, Align, RichText, Vec2};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::backup::{self, BackupSelection};
use crate::config::config_file_path;
use crate::gdrive::{self, RemoteFile};
use crate::icons::UiIcon;
use crate::theme::ThemePalette;
use crate::ui::{icon_button, icon_only_button, primary_icon_button, MindGridApp};

/// Ergebnis eines Google-Drive-Hintergrundtasks.
pub(crate) enum GDriveTaskOutcome {
    Uploaded {
        name: String,
    },
    Listed(Vec<RemoteFile>),
    Downloaded {
        name: String,
        path: PathBuf,
    },
    Deleted(String),
    /// Zwischenstand (Phasenmeldung) — der Task läuft noch weiter.
    Progress(&'static str),
}

/// Nachricht eines Google-Drive-Hintergrundthreads an den UI-Loop.
pub(crate) struct GDriveTaskMsg {
    /// Vom Task ggf. erneuerter Access-Token mit Ablauf (Unix-Sekunden).
    pub token: Option<(String, u64)>,
    pub result: Result<GDriveTaskOutcome, String>,
}

impl MindGridApp {
    /// Startet den OAuth2-Loopback-Flow gegen Google Drive im Hintergrund.
    pub(crate) fn start_gdrive_connect(&mut self) {
        if self.gdrive_busy {
            self.set_status("Es läuft bereits eine Google-Drive-Aktion.", true);
            return;
        }
        if !self.config.gdrive.has_credentials() {
            self.set_status(
                "Bitte zuerst Client-ID und Client-Secret aus der Google Cloud Console eintragen.",
                true,
            );
            return;
        }
        self.save_config_with_status();
        let (tx, rx) = std::sync::mpsc::channel();
        self.gdrive_auth_receiver = Some(rx);
        self.gdrive_busy = true;
        let client_id = self.config.gdrive.client_id.clone();
        let client_secret = self.config.gdrive.client_secret.clone();
        std::thread::spawn(move || {
            let _ = tx.send(gdrive::authorize(&client_id, &client_secret));
        });
        self.set_status("Browser-Fenster für die Google-Anmeldung geöffnet …", false);
    }

    /// Lädt ein Backup-Archiv nach Google Drive hoch. Ohne `local_zip` wird
    /// vorher ein frisches Backup in einem Temp-Verzeichnis erstellt.
    pub(crate) fn start_gdrive_upload(&mut self, local_zip: Option<PathBuf>) {
        if self.gdrive_busy {
            self.set_status("Es läuft bereits eine Google-Drive-Aktion.", true);
            return;
        }
        if !self.config.gdrive.is_connected() {
            self.set_status(
                "Nicht mit Google Drive verbunden — bitte zuerst verbinden.",
                true,
            );
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.gdrive_task_receiver = Some(rx);
        self.gdrive_busy = true;
        let cfg = self.config.gdrive.clone();
        let db_path = self.config.db_path.clone();
        let selection = BackupSelection {
            include_db: self.config.backup.include_db,
            include_settings: self.config.backup.include_settings,
        };
        let keep = self.config.backup.keep_count;
        std::thread::spawn(move || {
            let mut token_update = None;
            let progress = |msg: &'static str| {
                let _ = tx.send(GDriveTaskMsg {
                    token: None,
                    result: Ok(GDriveTaskOutcome::Progress(msg)),
                });
            };
            let result = (|| -> Result<GDriveTaskOutcome, String> {
                progress("Access-Token wird geprüft …");
                let (token, expires_at) = gdrive::valid_access_token(&cfg)?;
                token_update = Some((token.clone(), expires_at));
                let (path, is_temp) = match &local_zip {
                    Some(p) => (p.clone(), false),
                    None => {
                        progress("Backup-Archiv wird erstellt …");
                        let dir = std::env::temp_dir().join("mindgrid-gdrive");
                        let p = backup::create_backup(
                            Some(&db_path),
                            &config_file_path(),
                            selection,
                            &dir,
                            0,
                        )?;
                        (p, true)
                    }
                };
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "mindgrid-backup.zip".to_string());
                let bytes = fs::read(&path)
                    .map_err(|e| format!("Backup-Archiv konnte nicht gelesen werden: {e}"))?;
                if is_temp {
                    let _ = fs::remove_file(&path);
                }
                progress("Upload zu Google Drive läuft …");
                gdrive::upload_file(&token, &name, &bytes)?;
                // Aufbewahrung in Drive durchsetzen (neueste `keep` behalten).
                if keep > 0 {
                    progress("Alte Drive-Backups werden aufgeräumt …");
                    if let Ok(files) = gdrive::list_backups(&token) {
                        for f in files.iter().skip(keep as usize) {
                            let _ = gdrive::delete_file(&token, &f.id);
                        }
                    }
                }
                Ok(GDriveTaskOutcome::Uploaded { name })
            })();
            let _ = tx.send(GDriveTaskMsg {
                token: token_update,
                result,
            });
        });
        self.set_status("Backup wird zu Google Drive hochgeladen …", false);
    }

    /// Aktualisiert die Liste der in Drive liegenden Backups.
    pub(crate) fn start_gdrive_refresh_list(&mut self) {
        if self.gdrive_busy {
            return;
        }
        if !self.config.gdrive.is_connected() {
            self.gdrive_remote_error = Some("Nicht mit Google Drive verbunden.".to_string());
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.gdrive_task_receiver = Some(rx);
        self.gdrive_busy = true;
        let cfg = self.config.gdrive.clone();
        std::thread::spawn(move || {
            let mut token_update = None;
            let _ = tx.send(GDriveTaskMsg {
                token: None,
                result: Ok(GDriveTaskOutcome::Progress("Backup-Liste wird geladen …")),
            });
            let result = (|| -> Result<GDriveTaskOutcome, String> {
                let (token, expires_at) = gdrive::valid_access_token(&cfg)?;
                token_update = Some((token.clone(), expires_at));
                let files = gdrive::list_backups(&token)?;
                Ok(GDriveTaskOutcome::Listed(files))
            })();
            let _ = tx.send(GDriveTaskMsg {
                token: token_update,
                result,
            });
        });
    }

    /// Lädt ein Drive-Backup herunter und öffnet den bestehenden
    /// Wiederherstellungs-Dialog dafür.
    pub(crate) fn start_gdrive_download(&mut self, id: &str, name: &str) {
        if self.gdrive_busy {
            self.set_status("Es läuft bereits eine Google-Drive-Aktion.", true);
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.gdrive_task_receiver = Some(rx);
        self.gdrive_busy = true;
        let cfg = self.config.gdrive.clone();
        let id = id.to_string();
        let name = name.to_string();
        std::thread::spawn(move || {
            let mut token_update = None;
            let _ = tx.send(GDriveTaskMsg {
                token: None,
                result: Ok(GDriveTaskOutcome::Progress(
                    "Download aus Google Drive läuft …",
                )),
            });
            let result = (|| -> Result<GDriveTaskOutcome, String> {
                let (token, expires_at) = gdrive::valid_access_token(&cfg)?;
                token_update = Some((token.clone(), expires_at));
                let bytes = gdrive::download_file(&token, &id)?;
                let dir = std::env::temp_dir().join("mindgrid-gdrive");
                fs::create_dir_all(&dir)
                    .map_err(|e| format!("Temp-Verzeichnis konnte nicht erstellt werden: {e}"))?;
                let path = dir.join(&name);
                fs::write(&path, &bytes)
                    .map_err(|e| format!("Download konnte nicht gespeichert werden: {e}"))?;
                Ok(GDriveTaskOutcome::Downloaded { name, path })
            })();
            let _ = tx.send(GDriveTaskMsg {
                token: token_update,
                result,
            });
        });
    }

    /// Löscht ein Backup aus Google Drive.
    pub(crate) fn start_gdrive_delete(&mut self, id: &str) {
        if self.gdrive_busy {
            self.set_status("Es läuft bereits eine Google-Drive-Aktion.", true);
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.gdrive_task_receiver = Some(rx);
        self.gdrive_busy = true;
        let cfg = self.config.gdrive.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            let mut token_update = None;
            let result = (|| -> Result<GDriveTaskOutcome, String> {
                let (token, expires_at) = gdrive::valid_access_token(&cfg)?;
                token_update = Some((token.clone(), expires_at));
                gdrive::delete_file(&token, &id)?;
                Ok(GDriveTaskOutcome::Deleted(id))
            })();
            let _ = tx.send(GDriveTaskMsg {
                token: token_update,
                result,
            });
        });
    }

    /// Verarbeitet die Ergebnisse der Google-Drive-Hintergrundthreads.
    pub(crate) fn poll_gdrive(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;

        if let Some(rx) = self.gdrive_auth_receiver.take() {
            match rx.try_recv() {
                Ok(Ok(tokens)) => {
                    self.config.gdrive.access_token = tokens.access_token;
                    self.config.gdrive.access_token_expires_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() + tokens.expires_in)
                        .unwrap_or(0);
                    if !tokens.refresh_token.is_empty() {
                        self.config.gdrive.refresh_token = tokens.refresh_token;
                    }
                    self.save_config_with_status();
                    self.set_status("Mit Google Drive verbunden.", false);
                }
                Ok(Err(e)) => {
                    self.set_status(format!("Google-Drive-Anmeldung fehlgeschlagen: {e}"), true);
                }
                Err(TryRecvError::Empty) => {
                    self.gdrive_auth_receiver = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {}
            }
        }

        if let Some(rx) = self.gdrive_task_receiver.take() {
            match rx.try_recv() {
                Ok(msg) => {
                    if let Some((token, expires_at)) = msg.token {
                        self.config.gdrive.access_token = token;
                        self.config.gdrive.access_token_expires_at = expires_at;
                        self.save_config_with_status();
                    }
                    match msg.result {
                        Ok(GDriveTaskOutcome::Uploaded { name }) => {
                            self.config.gdrive.last_backup =
                                Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
                            self.save_config_with_status();
                            self.set_status(
                                format!("Backup „{name}“ zu Google Drive hochgeladen."),
                                false,
                            );
                        }
                        Ok(GDriveTaskOutcome::Listed(files)) => {
                            self.gdrive_remote = files;
                            self.gdrive_remote_error = None;
                        }
                        Ok(GDriveTaskOutcome::Downloaded { name, path }) => {
                            self.set_status(
                                format!("Backup „{name}“ heruntergeladen — Wiederherstellung bestätigen."),
                                false,
                            );
                            self.backup_restore_path = Some(path);
                        }
                        Ok(GDriveTaskOutcome::Deleted(id)) => {
                            self.gdrive_remote.retain(|f| f.id != id);
                            self.set_status("Backup aus Google Drive gelöscht.", false);
                        }
                        Ok(GDriveTaskOutcome::Progress(msg)) => {
                            self.set_status(format!("Google Drive: {msg}"), false);
                            // Task läuft noch — weiter auf das Endergebnis warten.
                            self.gdrive_task_receiver = Some(rx);
                        }
                        Err(e) => {
                            self.gdrive_remote_error = Some(e.clone());
                            self.set_status(format!("Google Drive: {e}"), true);
                            // Refresh-Token von Google abgelehnt (Zugriff entzogen):
                            // Verbindung automatisch trennen.
                            if e.starts_with(gdrive::ERR_INVALID_GRANT) {
                                self.config.gdrive.refresh_token.clear();
                                self.config.gdrive.access_token.clear();
                                self.config.gdrive.access_token_expires_at = 0;
                                self.save_config_with_status();
                                self.set_status(
                                    "Google-Drive-Verbindung abgelaufen — bitte neu verbinden.",
                                    true,
                                );
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => {
                    self.gdrive_task_receiver = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {}
            }
        }

        let busy = self.gdrive_auth_receiver.is_some() || self.gdrive_task_receiver.is_some();
        self.gdrive_busy = busy;
        if busy {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    /// Rendert den Settings-Tab „Google Drive“.
    pub(crate) fn render_drive_tab(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Google Drive")
                .size(15.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(4.0);
        ui.label(
                            RichText::new(
                                "Sichert Backups (ZIP mit Datenbank & Einstellungen) in deinem Google Drive. \
                                 Einrichtung: Google Cloud Console → „APIs & Dienste“ → Drive API aktivieren → \
                                 OAuth-Client-ID vom Typ „Desktop-App“ anlegen (Redirect-URI http://127.0.0.1 ist \
                                 dabei automatisch erlaubt) → Client-ID und Secret hier eintragen. \
                                 Es wird nur der Scope „drive.file“ verwendet (nur Dateien, die MindGrid selbst erstellt).",
                            )
                            .size(12.0)
                            .color(p.text_muted),
                        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Client-ID:").size(12.5).color(p.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.config.gdrive.client_id).desired_width(400.0),
            );
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Client-Secret:")
                    .size(12.5)
                    .color(p.text_muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.config.gdrive.client_secret)
                    .password(true)
                    .desired_width(400.0),
            );
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary_icon_button(ui, p, UiIcon::OpenExternal, 17.0, "Mit Google verbinden")
                .clicked()
            {
                self.start_gdrive_connect();
            }
            if self.config.gdrive.is_connected()
                && icon_button(ui, p, UiIcon::Clear, 16.0, "Verbindung trennen", false).clicked()
            {
                self.config.gdrive.refresh_token.clear();
                self.config.gdrive.access_token.clear();
                self.config.gdrive.access_token_expires_at = 0;
                self.save_config_with_status();
                self.gdrive_remote.clear();
                self.set_status("Google-Drive-Verbindung getrennt.", false);
            }
            if self.gdrive_busy {
                ui.label(
                    RichText::new("Google-Drive-Aktion läuft …")
                        .size(12.0)
                        .color(p.text_muted),
                );
            }
        });
        ui.add_space(4.0);
        let connected = self.config.gdrive.is_connected();
        ui.label(
            RichText::new(format!(
                "Status: {} — Letztes lokales Backup: {} — Letztes Drive-Backup: {}",
                if connected {
                    "verbunden"
                } else {
                    "nicht verbunden"
                },
                self.config
                    .backup
                    .last_backup
                    .clone()
                    .unwrap_or_else(|| "—".into()),
                self.config
                    .gdrive
                    .last_backup
                    .clone()
                    .unwrap_or_else(|| "—".into())
            ))
            .size(12.0)
            .color(if connected {
                p.text_primary
            } else {
                p.text_muted
            }),
        );
        ui.add_space(8.0);
        if primary_icon_button(
            ui,
            p,
            UiIcon::ExportDay,
            17.0,
            "Backup jetzt zu Drive hochladen",
        )
        .on_hover_text("Aktuelles Backup-Archiv in Google Drive speichern")
        .clicked()
        {
            self.start_gdrive_upload(None);
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("In Drive gespeicherte Backups")
                    .size(13.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, p, UiIcon::Refresh, 16.0, "Liste aktualisieren", false).clicked()
                {
                    self.start_gdrive_refresh_list();
                }
            });
        });
        ui.add_space(4.0);
        if let Some(err) = &self.gdrive_remote_error {
            ui.label(
                RichText::new(format!("Fehler: {err}"))
                    .size(12.0)
                    .color(p.danger),
            );
        }
        let remote: Vec<RemoteFile> = self.gdrive_remote.clone();
        if remote.is_empty() && self.gdrive_remote_error.is_none() {
            ui.label(
                                RichText::new("Noch keine Backups in Drive — „Liste aktualisieren“ lädt die vorhandenen Archive.")
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
        }
        egui::ScrollArea::vertical()
            .id_salt("gdrive_remote_list")
            .max_height(170.0)
            .show(ui, |ui| {
                for f in remote {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{}  ({:.0} KB, {})",
                                    f.name,
                                    f.size as f32 / 1024.0,
                                    f.created_time.split('T').next().unwrap_or(&f.created_time)
                                ))
                                .size(12.0)
                                .color(p.text_primary),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Delete,
                                14.0,
                                Vec2::splat(24.0),
                                Some(p.danger),
                                p.danger_soft,
                                "Aus Google Drive löschen",
                            )
                            .clicked()
                            {
                                self.start_gdrive_delete(&f.id);
                            }
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Import,
                                14.0,
                                Vec2::splat(24.0),
                                None,
                                p.bg_hover,
                                "Herunterladen & wiederherstellen",
                            )
                            .clicked()
                            {
                                self.start_gdrive_download(&f.id, &f.name);
                            }
                        });
                    });
                }
            });
    }
}
