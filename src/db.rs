use chrono::{Local, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::markdown::ImportedNote;
use crate::models::{
    Appointment, Article, ArticleSummary, Attachment, AttachmentKind, DaySummary, KiMessage,
    MindmapNode, MindmapPresence, Note, NoteRevision, Project,
};

pub struct NoteDb {
    conn: Connection,
    last_data_version: i64,
    /// true, wenn der FTS5-Volltextindex notes_fts angelegt werden konnte.
    /// Bei false fällt die Suche auf den LIKE-Pfad zurück.
    fts_available: bool,
}

/// Ergebnis eines Sync-Batch-Merges: Anzahl geänderter Notizen,
/// Anzahl durch Tombstones gelöschter Notizen und übersprungene
/// fehlerhafte Datensätze.
#[derive(Debug, Default)]
pub struct SyncMergeOutcome {
    pub merged: usize,
    pub deleted: usize,
    pub errors: Vec<String>,
}

/// Schema-Version (gespeichert in PRAGMA user_version). Stufe 1: FTS5-Index,
/// Stufe 2: Notiz-Historie. Bei weiteren Schema-Änderungen erhöhen, damit
/// Bestandsdatenbanken einmalig migrieren.
const SCHEMA_VERSION: i64 = 4;

/// Kurzinfo einer Notiz für die Befehlspalette (ohne Volltext).
#[derive(Debug, Clone)]
pub struct NotePaletteEntry {
    pub id: i64,
    pub date: NaiveDate,
    pub time: NaiveTime,
    pub symbol: String,
    pub preview: String,
}

/// Rohdaten für den Wissensgraphen: Artikel als (id, titel, content) und
/// Notizen als (id, datum, content).
pub type GraphData = (Vec<(i64, String, String)>, Vec<(i64, NaiveDate, String)>);

impl NoteDb {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!("Datenbank-Verzeichnis konnte nicht erstellt werden: {e}")
                })?;
            }
        }

        let conn = Connection::open(path)
            .map_err(|e| format!("SQLite-Verbindung fehlgeschlagen ({}): {e}", path.display()))?;

        // Network-drive-safe SQLite configuration for multi-client SMB/UNC access:
        // Set busy_timeout before journal_mode so initial locking respects the 5s wait.
        // DELETE journal mode avoids -shm shared-memory files that break across hosts.
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| format!("SQLite PRAGMA-Konfiguration fehlgeschlagen: {e}"))?;

        // Journal-Modus einzeln setzen und Rückgabewert prüfen: PRAGMA
        // journal_mode liefert den tatsächlich aktiven Modus zurück. Fällt er
        // still auf etwas anderes zurück (z. B. weil eine andere Verbindung
        // die Datei hält), wäre das ein späteres locking-desaster.
        let journal_mode: String = conn
            .query_row("PRAGMA journal_mode = DELETE;", [], |row| row.get(0))
            .map_err(|e| format!("Journal-Modus konnte nicht gesetzt werden: {e}"))?;
        if !journal_mode.eq_ignore_ascii_case("delete") {
            return Err(format!(
                "Journal-Modus DELETE konnte nicht gesetzt werden (aktiv: '{journal_mode}'). \
                 Prüfen, ob eine andere Anwendung die Datenbank sperrt."
            ));
        }

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                note_date TEXT NOT NULL,
                note_time TEXT NOT NULL,
                symbol TEXT NOT NULL DEFAULT '📝',
                content TEXT NOT NULL,
                author TEXT NOT NULL DEFAULT '',
                code_language TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_notes_date_time ON notes(note_date, note_time);
            CREATE TABLE IF NOT EXISTS sync_tombstones (
                note_id INTEGER PRIMARY KEY,
                deleted_at TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS attachments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                file_name TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT 'document',
                data BLOB NOT NULL,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_attachments_note ON attachments(note_id);
            CREATE TABLE IF NOT EXISTS appointments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                appt_date TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT,
                title TEXT NOT NULL,
                details TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_appointments_date ON appointments(appt_date);
            CREATE TABLE IF NOT EXISTS articles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL UNIQUE,
                content TEXT NOT NULL DEFAULT '',
                category TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_articles_title ON articles(title);
            CREATE TABLE IF NOT EXISTS article_attachments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                article_id INTEGER NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
                file_name TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT 'document',
                data BLOB NOT NULL,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_article_attachments_article ON article_attachments(article_id);
            CREATE TABLE IF NOT EXISTS projects (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_by TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_projects_name ON projects(name);
            CREATE TABLE IF NOT EXISTS mindmap_nodes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                parent_id INTEGER REFERENCES mindmap_nodes(id) ON DELETE CASCADE,
                text TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT '',
                pos_x REAL NOT NULL DEFAULT 0.0,
                pos_y REAL NOT NULL DEFAULT 0.0,
                created_by TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_mindmap_nodes_project ON mindmap_nodes(project_id);
            CREATE TABLE IF NOT EXISTS project_presence (
                project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                client_id TEXT NOT NULL,
                user_name TEXT NOT NULL DEFAULT '',
                node_id INTEGER,
                last_seen TEXT NOT NULL,
                PRIMARY KEY (project_id, client_id)
            );",
        )
        .map_err(|e| format!("Datenbank-Schema konnte nicht erstellt werden: {e}"))?;

        // Migration für bestehende Datenbanken: Spalte code_language nachziehen.
        let column_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('notes') WHERE name = 'code_language'",
                [],
                |row| row.get(0usize),
            )
            .map_err(|e| format!("Schema-Prüfung code_language fehlgeschlagen: {e}"))?;
        if column_count == 0 {
            conn.execute_batch(
                "ALTER TABLE notes ADD COLUMN code_language TEXT NOT NULL DEFAULT '';",
            )
            .map_err(|e| format!("Migration code_language fehlgeschlagen: {e}"))?;
        }

        // Deutsche Umlaute: SQLite lower()/COLLATE NOCASE folden nur ASCII.
        // lower_de() nutzt Rusts to_lowercase() mit voller Unicode-Faltung
        // (Ä/Ö/Ü/ß) für Titel-Lookup, Backlinks und Sortierung.
        conn.create_scalar_function(
            "lower_de",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |ctx| {
                let text: String = ctx.get(0)?;
                Ok(text.to_lowercase())
            },
        )
        .map_err(|e| format!("SQL-Funktion lower_de konnte nicht registriert werden: {e}"))?;

        // Migration für bestehende Datenbanken: Spalte title_lower nachziehen
        // und einen UNIQUE-Index darauf setzen, damit Titel-Eindeutigkeit
        // unabhängig von Groß-/Kleinschreibung und Umlauten DB-seitig gilt.
        // Spalte und Index werden einzeln geprüft (idempotent): Bricht die
        // Migration z. B. nach dem ALTER TABLE ab, bevor der UNIQUE-Index
        // erstellt wurde, holt der nächste Start genau den fehlenden Schritt
        // nach, statt die ganze Migration zu überspringen.
        // (Frische Datenbanken laufen über denselben Pfad.)
        let title_lower_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('articles') WHERE name = 'title_lower'",
                [],
                |row| row.get(0usize),
            )
            .map_err(|e| format!("Schema-Prüfung title_lower fehlgeschlagen: {e}"))?;
        let index_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_articles_title_lower'",
                [],
                |row| row.get(0usize),
            )
            .map_err(|e| format!("Schema-Prüfung title_lower-Index fehlgeschlagen: {e}"))?;
        if title_lower_count == 0 {
            conn.execute_batch(
                "ALTER TABLE articles ADD COLUMN title_lower TEXT NOT NULL DEFAULT '';",
            )
            .map_err(|e| format!("Migration title_lower fehlgeschlagen: {e}"))?;
        }
        if title_lower_count == 0 || index_count == 0 {
            Self::resolve_article_title_duplicates(&conn)?;
            conn.execute_batch(
                "UPDATE articles SET title_lower = lower_de(title);
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_articles_title_lower
                     ON articles(title_lower);",
            )
            .map_err(|e| format!("Migration title_lower-Index fehlgeschlagen: {e}"))?;
        }

        let data_version = Self::query_data_version(&conn).unwrap_or(0);

        // Versionierte Schema-Erweiterungen (FTS5-Index, Notiz-Historie).
        // Rückgabewert: true, wenn FTS5 verfügbar ist (sonst LIKE-Fallback).
        let fts_available = match Self::setup_schema(&conn) {
            Ok(available) => available,
            Err(e) => {
                eprintln!("Schema-Setup fehlgeschlagen: {e}");
                false
            }
        };

        Ok(Self {
            conn,
            last_data_version: data_version,
            fts_available,
        })
    }

    /// Richtet die versionierten Schema-Erweiterungen ein
    /// (Stufe 1: FTS5-Index, Stufe 2: Notiz-Historie).
    /// Rückgabewert: true, wenn FTS5 verfügbar ist (sonst LIKE-Fallback).
    ///
    /// Versionsgesteuert über PRAGMA user_version: Solange die gespeicherte
    /// Version aktuell ist UND alle Tabellen existieren, ist dieser Aufruf
    /// rein lesend. Das ist wichtig für den Multi-Client-Betrieb — ein
    /// schreibender Setup-Lauf beim Öffnen würde bei allen anderen Clients
    /// eine scheinbare externe Änderung (PRAGMA data_version) auslösen.
    /// Fehler in optionalen Erweiterungen werden toleriert (Protokollierung
    /// auf stderr), damit die App startbar bleibt.
    fn setup_schema(conn: &Connection) -> Result<bool, String> {
        let version: i64 = conn
            .query_row("PRAGMA user_version;", [], |row| row.get(0))
            .map_err(|e| format!("user_version konnte nicht gelesen werden: {e}"))?;
        let table_exists = |name: &str| -> Result<bool, String> {
            conn.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![name],
                |row| row.get::<_, i64>(0).map(|c| c > 0),
            )
            .map_err(|e| format!("Tabellenprüfung {name} fehlgeschlagen: {e}"))
        };
        let fts_exists = table_exists("notes_fts")?;
        let history_exists = table_exists("note_revisions")?;
        let reminders_exists = table_exists("note_reminders")?;
        let ki_exists = table_exists("ki_messages")?;
        if version >= SCHEMA_VERSION
            && fts_exists
            && history_exists
            && reminders_exists
            && ki_exists
        {
            return Ok(true);
        }

        // Stufe 1: FTS5-Volltextindex (Fehler → LIKE-Fallback).
        let mut fts_available = fts_exists;
        if version < 1 || !fts_exists {
            match Self::setup_fts_tables(conn) {
                Ok(()) => fts_available = true,
                Err(e) => {
                    eprintln!("FTS5-Index nicht verfügbar, Suche nutzt LIKE-Fallback: {e}");
                    let _ = conn.execute_batch("DROP TABLE IF EXISTS notes_fts;");
                    fts_available = false;
                }
            }
        }

        // Stufe 2: Notiz-Historie (Fehler → ohne Historie weiterarbeiten).
        if version < 2 || !history_exists {
            if let Err(e) = Self::setup_history_tables(conn) {
                eprintln!("Notiz-Historie nicht verfügbar: {e}");
            }
        }

        // Stufe 3: Erinnerungen (Fehler → ohne Erinnerungsfunktion weiterarbeiten).
        if version < 3 || !reminders_exists {
            if let Err(e) = Self::setup_reminder_table(conn) {
                eprintln!("Erinnerungen nicht verfügbar: {e}");
            }
        }

        // Stufe 4: KI-Chat-Verlauf (Fehler → ohne KI-Persistenz weiterarbeiten).
        if version < 4 || !ki_exists {
            if let Err(e) = Self::setup_ki_table(conn) {
                eprintln!("KI-Chat-Verlauf nicht verfügbar: {e}");
            }
        }

        if version < SCHEMA_VERSION {
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
                .map_err(|e| format!("user_version konnte nicht gesetzt werden: {e}"))?;
        }
        Ok(fts_available)
    }

    /// FTS5-Tabelle samt Synchronisations-Triggern und Nachindexierung.
    /// Die Trigger liegen in der Datenbankdatei und feuern daher für JEDEN
    /// Client, der auf notes schreibt — auch für ältere App-Versionen.
    fn setup_fts_tables(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts
                 USING fts5(content, author, note_date);
             DROP TRIGGER IF EXISTS notes_fts_ai;
             DROP TRIGGER IF EXISTS notes_fts_ad;
             DROP TRIGGER IF EXISTS notes_fts_au;
             CREATE TRIGGER notes_fts_ai AFTER INSERT ON notes BEGIN
                 INSERT INTO notes_fts(rowid, content, author, note_date)
                 VALUES (new.id, new.content, new.author, new.note_date);
             END;
             CREATE TRIGGER notes_fts_ad AFTER DELETE ON notes BEGIN
                 DELETE FROM notes_fts WHERE rowid = old.id;
             END;
             CREATE TRIGGER notes_fts_au AFTER UPDATE ON notes BEGIN
                 DELETE FROM notes_fts WHERE rowid = old.id;
                 INSERT INTO notes_fts(rowid, content, author, note_date)
                 VALUES (new.id, new.content, new.author, new.note_date);
             END;",
        )
        .map_err(|e| format!("FTS5-Index konnte nicht angelegt werden: {e}"))?;

        // Bestandsdaten nachindexieren (idempotent).
        conn.execute(
            "INSERT INTO notes_fts(rowid, content, author, note_date)
             SELECT id, content, author, note_date FROM notes
             WHERE id NOT IN (SELECT rowid FROM notes_fts)",
            [],
        )
        .map_err(|e| format!("FTS5-Nachindexierung fehlgeschlagen: {e}"))?;
        Ok(())
    }

    /// Revisions-Tabelle für die Notiz-Historie samt Triggern. Die Trigger
    /// sichern bei JEDEM Update/Delete den alten Stand — client-übergreifend,
    /// auch von älteren App-Versionen ohne Historie-UI. Pro Notiz bleiben
    /// die letzten 50 Revisionen erhalten (Cleanup-Trigger).
    /// Hinweis: note_revisions hat absichtlich KEINEN Foreign Key auf notes,
    /// damit Revisionen gelöschter Notizen erhalten bleiben.
    fn setup_history_tables(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS note_revisions (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 note_id INTEGER NOT NULL,
                 change_type TEXT NOT NULL DEFAULT 'update',
                 note_date TEXT NOT NULL,
                 note_time TEXT NOT NULL,
                 symbol TEXT NOT NULL,
                 content TEXT NOT NULL,
                 author TEXT NOT NULL DEFAULT '',
                 code_language TEXT NOT NULL DEFAULT '',
                 revised_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_note_revisions_note
                 ON note_revisions(note_id, id DESC);
             DROP TRIGGER IF EXISTS notes_rev_bu;
             DROP TRIGGER IF EXISTS notes_rev_bd;
             DROP TRIGGER IF EXISTS notes_rev_cleanup;
             CREATE TRIGGER notes_rev_bu BEFORE UPDATE ON notes BEGIN
                 INSERT INTO note_revisions
                     (note_id, change_type, note_date, note_time, symbol, content, author, code_language, revised_at)
                 VALUES
                     (old.id, 'update', old.note_date, old.note_time, old.symbol, old.content, old.author, old.code_language,
                      strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'));
             END;
             CREATE TRIGGER notes_rev_bd BEFORE DELETE ON notes BEGIN
                 INSERT INTO note_revisions
                     (note_id, change_type, note_date, note_time, symbol, content, author, code_language, revised_at)
                 VALUES
                     (old.id, 'delete', old.note_date, old.note_time, old.symbol, old.content, old.author, old.code_language,
                      strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'));
             END;
             CREATE TRIGGER notes_rev_cleanup AFTER INSERT ON note_revisions BEGIN
                 DELETE FROM note_revisions
                 WHERE note_id = new.note_id AND id NOT IN (
                     SELECT id FROM note_revisions
                     WHERE note_id = new.note_id ORDER BY id DESC LIMIT 50
                 );
             END;",
        )
        .map_err(|e| format!("Historie-Schema konnte nicht angelegt werden: {e}"))
    }

    /// Erinnerungs-Tabelle. Bewusst als EIGENE Tabelle statt Spalten auf
    /// notes: so bleiben alle bestehenden SELECT-Listen und map_note_row
    /// unverändert. remind_at im Format „JJJJ-MM-TT HH:MM“ (lokal), das
    /// lexikografische Vergleiche ermöglicht. reminded_at verhindert
    /// Doppel-benachrichtigungen; wird die Erinnerung in die Zukunft
    /// verschoben, kann sie erneut feuern.
    fn setup_reminder_table(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS note_reminders (
                 note_id INTEGER PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE,
                 remind_at TEXT NOT NULL,
                 reminded_at TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_note_reminders_due
                 ON note_reminders(remind_at);",
        )
        .map_err(|e| format!("Erinnerungs-Schema konnte nicht angelegt werden: {e}"))
    }

    /// KI-Chat-Verlauf: persistente Speicherung der Konversation mit dem
    /// lokalen Modell (eine fortlaufende Konversation pro Installation).
    fn setup_ki_table(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS ki_messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 role TEXT NOT NULL,
                 content TEXT NOT NULL,
                 created_at TEXT NOT NULL
             );",
        )
        .map_err(|e| format!("KI-Schema konnte nicht angelegt werden: {e}"))
    }

    /// Baut eine sichere FTS5-MATCH-Anfrage aus Nutzereingabe: Jeder Term
    /// wird als quotierter Präfix-Begriff („wort“*) übernommen und mit AND
    /// verknüpft — so sind Suche-beim-Tippen und Umlaute abgedeckt, und
    /// Sonderzeichen der FTS5-Syntax (Anführungszeichen, *, AND, OR, NEAR,
    /// Klammern) können keine Fehler mehr auslösen. None, wenn kein Term
    /// Wortzeichen enthält (dann übernimmt der LIKE-Fallback).
    fn build_fts_query(query: &str) -> Option<String> {
        let terms: Vec<String> = query
            .split_whitespace()
            .filter_map(|term| {
                let cleaned: String = term
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if cleaned.is_empty() {
                    None
                } else {
                    Some(format!("\"{cleaned}\"*"))
                }
            })
            .collect();
        if terms.is_empty() {
            None
        } else {
            Some(terms.join(" AND "))
        }
    }

    fn query_data_version(conn: &Connection) -> Result<i64, String> {
        conn.query_row("PRAGMA data_version;", [], |row| row.get(0))
            .map_err(|e| format!("data_version Abfrage fehlgeschlagen: {e}"))
    }

    /// Checks whether another client modified the database on disk/network share.
    pub fn check_external_changes(&mut self) -> Result<bool, String> {
        let current = Self::query_data_version(&self.conn)?;
        if current != self.last_data_version {
            self.last_data_version = current;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn insert_note(
        &mut self,
        date: NaiveDate,
        time: NaiveTime,
        symbol: &str,
        content: &str,
        author: &str,
        code_language: &str,
    ) -> Result<i64, String> {
        let now_str = Self::now_str();
        let date_str = date.format("%Y-%m-%d").to_string();
        let time_str = time.format("%H:%M:%S").to_string();

        self.conn
            .execute(
                "INSERT INTO notes (note_date, note_time, symbol, content, author, code_language, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![date_str, time_str, symbol, content, author, code_language, now_str, now_str],
            )
            .map_err(|e| format!("Notiz konnte nicht gespeichert werden: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn insert_notes_batch(
        &mut self,
        entries: &[ImportedNote],
        author: &str,
    ) -> Result<usize, String> {
        let now_str = Self::now_str();
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| format!("Import-Transaktion konnte nicht gestartet werden: {e}"))?;

        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO notes (note_date, note_time, symbol, content, author, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )
                .map_err(|e| format!("Import-Statement konnte nicht vorbereitet werden: {e}"))?;

            for note in entries {
                let date_str = note.date.format("%Y-%m-%d").to_string();
                let time_str = note.time.format("%H:%M:%S").to_string();
                // Pro Notiz mitgegebener Autor hat Vorrang vor dem Sammel-Autor.
                let note_author = if note.author.is_empty() {
                    author
                } else {
                    note.author.as_str()
                };
                stmt.execute(params![
                    date_str,
                    time_str,
                    note.symbol,
                    note.body,
                    note_author,
                    now_str,
                    now_str
                ])
                .map_err(|e| format!("Notiz konnte nicht importiert werden: {e}"))?;
            }
        }

        tx.commit()
            .map_err(|e| format!("Import-Transaktion konnte nicht abgeschlossen werden: {e}"))?;
        Ok(entries.len())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_note(
        &mut self,
        id: i64,
        date: NaiveDate,
        time: NaiveTime,
        symbol: &str,
        content: &str,
        code_language: &str,
        expected_updated_at: Option<&str>,
    ) -> Result<(), String> {
        // Millisekunden-Prazision, damit mehrere Clients in derselben Sekunde
        // nicht dieselbe updated_at-Version erzeugen (optimistische Sperre).
        let now_str = Self::now_str();
        let date_str = date.format("%Y-%m-%d").to_string();
        let time_str = time.format("%H:%M:%S").to_string();

        // Optimistische Sperre: Mit ?8 = Some(updated_at) schlägt das Update fehl,
        // wenn ein anderer Client die Notiz zwischenzeitlich geändert hat.
        let affected = self
            .conn
            .execute(
                "UPDATE notes SET note_date = ?1, note_time = ?2, symbol = ?3, content = ?4, code_language = ?5, updated_at = ?6
                 WHERE id = ?7 AND (?8 IS NULL OR updated_at = ?8)",
                params![date_str, time_str, symbol, content, code_language, now_str, id, expected_updated_at],
            )
            .map_err(|e| format!("Notiz konnte nicht aktualisiert werden: {e}"))?;
        if affected == 0 {
            return Err(Self::update_conflict_error(
                self.note_row_exists(id),
                "Notiz",
            ));
        }
        Ok(())
    }

    /// Prüft, ob eine Notiz mit dieser ID existiert (für Konflikt-Fehlermeldungen).
    fn note_row_exists(&self, id: i64) -> bool {
        self.conn
            .query_row("SELECT 1 FROM notes WHERE id = ?1", params![id], |_| Ok(()))
            .is_ok()
    }

    /// Unterscheidet „gelöscht" und „von anderem Client geändert" bei fehlgeschlagenen Updates.
    fn update_conflict_error(exists: bool, what: &str) -> String {
        if exists {
            format!(
                "{what} wurde zwischenzeitlich von einem anderen Client geändert. \
                 Bitte neu laden und erneut speichern."
            )
        } else {
            format!("{what} wurde zwischenzeitlich gelöscht und existiert nicht mehr.")
        }
    }

    /// Löst vor dem UNIQUE-Index auf title_lower bestehende, case-insensitive
    /// Duplikattitel auf: Aufeinanderfolgende Duplikate erhalten Suffixe
    /// „ (2)", „ (3)" … (geprüft mit lower_de-Semantik, also to_lowercase).
    /// Läuft in einer eigenen Transaktion. Jede Umbenennung wird per eprintln!
    /// geloggt, damit sie in Logs nachvollziehbar ist — bestehende
    /// [[Wikilinks]] auf den alten Titel zeigen danach auf den Erstartikel.
    fn resolve_article_title_duplicates(conn: &Connection) -> Result<(), String> {
        let rows: Vec<(i64, String)> = {
            let mut stmt = conn
                .prepare_cached("SELECT id, title FROM articles ORDER BY id ASC")
                .map_err(|e| format!("Duplikatprüfung der Artikeltitel fehlgeschlagen: {e}"))?;
            let mapped = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .map_err(|e| format!("Duplikatprüfung der Artikeltitel fehlgeschlagen: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Duplikatprüfung der Artikeltitel fehlgeschlagen: {e}"))?;
            mapped
        };

        let mut used: HashSet<String> = HashSet::with_capacity(rows.len());
        let mut renames: Vec<(i64, String, String)> = Vec::new();
        for (id, title) in rows {
            let mut candidate = title.clone();
            let mut suffix = 2;
            while !used.insert(candidate.to_lowercase()) {
                candidate = format!("{title} ({suffix})");
                suffix += 1;
            }
            if candidate != title {
                renames.push((id, title, candidate));
            }
        }

        if renames.is_empty() {
            return Ok(());
        }
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| format!("Duplikat-Migration konnte nicht gestartet werden: {e}"))?;
        {
            let mut stmt = tx
                .prepare_cached("UPDATE articles SET title = ?1 WHERE id = ?2")
                .map_err(|e| format!("Duplikat-Migration fehlgeschlagen: {e}"))?;
            for (id, old_title, new_title) in &renames {
                stmt.execute(params![new_title, id]).map_err(|e| {
                    format!("Duplikat-Titel „{new_title}“ konnte nicht umbenannt werden: {e}")
                })?;
                eprintln!(
                    "Migration title_lower: Artikeltitel „{old_title}“ (ID {id}) wurde als Duplikat in „{new_title}“ umbenannt — bestehende [[Wikilinks]] auf „{old_title}“ zeigen danach auf den anderen Artikel."
                );
            }
        }
        tx.commit()
            .map_err(|e| format!("Duplikat-Migration konnte nicht abgeschlossen werden: {e}"))?;
        Ok(())
    }

    /// Erkennt UNIQUE-Verletzungen zuverlässig über den SQLite-Fehlercode
    /// statt über fragiles Matching auf den Fehlertext. Extended Code 2067
    /// = SQLITE_CONSTRAINT_UNIQUE.
    fn is_unique_violation(err: &rusqlite::Error) -> bool {
        match err {
            rusqlite::Error::SqliteFailure(ffi, _) => {
                ffi.code == rusqlite::ErrorCode::ConstraintViolation && ffi.extended_code == 2067
            }
            _ => false,
        }
    }

    pub fn delete_note(&mut self, id: i64) -> Result<(), String> {
        // created_at vor dem Löschen sichern: Es ist das Identitätsmerkmal
        // des Tombstones (schützt fremde Notizen bei ID-Kollisionen).
        let created_at: Option<String> = self
            .conn
            .query_row(
                "SELECT created_at FROM notes WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Notiz konnte nicht geladen werden: {e}"))?;
        let affected = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])
            .map_err(|e| format!("Notiz konnte nicht gelöscht werden: {e}"))?;
        if affected == 0 {
            return Err("Notiz wurde bereits von einem anderen Client gelöscht.".into());
        }
        if let Some(created_at) = created_at {
            self.record_tombstone(id, &created_at);
        }
        Ok(())
    }

    pub fn delete_notes_for_date(&mut self, date: NaiveDate) -> Result<usize, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        // IDs und created_at vor dem Löschen sichern (für Tombstones).
        let ids: Vec<(i64, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, created_at FROM notes WHERE note_date = ?1")
                .map_err(|e| format!("Notiz-IDs konnten nicht geladen werden: {e}"))?;
            let rows = stmt
                .query_map(params![date_str], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| format!("Notiz-IDs konnten nicht geladen werden: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Notiz-ID-Zeile fehlerhaft: {e}"))?
        };
        let deleted = self
            .conn
            .execute("DELETE FROM notes WHERE note_date = ?1", params![date_str])
            .map_err(|e| format!("Notizen des Tages konnten nicht gelöscht werden: {e}"))?;
        for (id, created_at) in ids {
            self.record_tombstone(id, &created_at);
        }
        Ok(deleted)
    }

    /// Zeichnet eine Löschung als Tombstone für den LAN-Sync auf, damit
    /// gelöschte Notizen nicht durch einen späteren Sync wiederauferstehen.
    /// Fehler werden nur protokolliert: Das Löschen selbst ist bereits
    /// erfolgt und darf nicht nachträglich als fehlgeschlagen gemeldet werden.
    fn record_tombstone(&self, id: i64, created_at: &str) {
        if let Err(e) = self.upsert_tombstone(id, &Self::now_str(), created_at) {
            eprintln!("Sync-Tombstone für Notiz {id} konnte nicht geschrieben werden: {e}");
        }
    }

    /// Schreibt eine Lösch-Marke; ein vorhandener neuerer Eintrag bleibt
    /// erhalten (MAX über die uniformen ISO-Strings).
    fn upsert_tombstone(
        &self,
        note_id: i64,
        deleted_at: &str,
        created_at: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO sync_tombstones (note_id, deleted_at, created_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(note_id) DO UPDATE SET
                     deleted_at = MAX(deleted_at, excluded.deleted_at),
                     created_at = excluded.created_at",
                params![note_id, deleted_at, created_at],
            )
            .map_err(|e| format!("Sync-Tombstone konnte nicht geschrieben werden: {e}"))?;
        Ok(())
    }

    pub fn get_notes_for_date(
        &self,
        date: NaiveDate,
        newest_first: bool,
    ) -> Result<Vec<Note>, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        // Zwei konstante SQL-Varianten statt format! – so kann prepare_cached
        // beide Sortierungen wiederverwenden.
        const SQL_OLDEST_FIRST: &str = "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
             FROM notes WHERE note_date = ?1 ORDER BY note_time ASC, id ASC";
        const SQL_NEWEST_FIRST: &str = "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
             FROM notes WHERE note_date = ?1 ORDER BY note_time DESC, id DESC";
        let sql = if newest_first {
            SQL_NEWEST_FIRST
        } else {
            SQL_OLDEST_FIRST
        };

        let mut stmt = self
            .conn
            .prepare_cached(sql)
            .map_err(|e| format!("Abfrage-Vorbereitung fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![date_str], Self::map_note_row)
            .map_err(|e| format!("Notizen konnten nicht geladen werden: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    pub fn get_all_date_counts(&self) -> Result<Vec<DaySummary>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT note_date, COUNT(*) as cnt
                 FROM notes
                 GROUP BY note_date
                 ORDER BY note_date DESC",
            )
            .map_err(|e| format!("Datumsübersicht fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                let d_str: String = row.get(0)?;
                let cnt: i64 = row.get(1)?;
                Ok((d_str, cnt))
            })
            .map_err(|e| format!("Datumsübersicht Abfrage fehlgeschlagen: {e}"))?;

        let mut result = Vec::new();
        for (d_str, cnt) in rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))?
        {
            let date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d")
                .map_err(|e| format!("Ungültiges Datum in der Datenbank: '{d_str}' ({e})"))?;
            result.push(DaySummary {
                date,
                count: cnt as usize,
            });
        }
        Ok(result)
    }

    fn escape_like_pattern(raw: &str) -> String {
        let mut escaped = String::with_capacity(raw.len() + 4);
        for ch in raw.chars() {
            match ch {
                '\\' | '%' | '_' => {
                    escaped.push('\\');
                    escaped.push(ch);
                }
                _ => escaped.push(ch),
            }
        }
        format!("%{escaped}%")
    }

    /// Sucht Notizen; liefert `(Treffer, weitere_vorhanden)`. `weitere_vorhanden`
    /// ist `true`, wenn es wegen des Limits von 200 mehr Treffer gäbe.
    pub fn search_notes(
        &self,
        query: &str,
        symbol_filter: Option<&str>,
    ) -> Result<(Vec<Note>, bool), String> {
        const SEARCH_LIMIT: i64 = 200;
        let trimmed_query = query.trim();
        let has_query = !trimmed_query.is_empty();

        // FTS5-Pfad: ranked Volltextsuche mit Präfix-Matching. Fallback auf
        // den LIKE-Pfad, wenn FTS5 nicht verfügbar ist oder die Anfrage
        // keine auswertbaren Wortzeichen enthält.
        if self.fts_available && has_query {
            if let Some(fts_query) = Self::build_fts_query(trimmed_query) {
                return self.search_notes_fts(&fts_query, symbol_filter);
            }
        }

        let pattern = Self::escape_like_pattern(trimmed_query);
        let mut sql = String::from(
            "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
             FROM notes WHERE 1=1",
        );
        if has_query {
            sql.push_str(
                " AND (lower_de(content) LIKE lower_de(?1) ESCAPE '\\' OR lower_de(note_date) LIKE lower_de(?1) ESCAPE '\\' OR lower_de(author) LIKE lower_de(?1) ESCAPE '\\')",
            );
        }
        if symbol_filter.is_some() {
            if has_query {
                sql.push_str(" AND symbol = ?2");
            } else {
                sql.push_str(" AND symbol = ?1");
            }
        }
        sql.push_str(" ORDER BY note_date DESC, note_time DESC LIMIT 201");

        let mut stmt = self
            .conn
            .prepare_cached(&sql)
            .map_err(|e| format!("Suche fehlgeschlagen: {e}"))?;

        let rows = match (has_query, symbol_filter) {
            (true, Some(sym)) => stmt.query_map(params![pattern, sym], Self::map_note_row),
            (true, None) => stmt.query_map(params![pattern], Self::map_note_row),
            (false, Some(sym)) => stmt.query_map(params![sym], Self::map_note_row),
            (false, None) => stmt.query_map([], Self::map_note_row),
        }
        .map_err(|e| format!("Suchausführung fehlgeschlagen: {e}"))?;

        let mut result = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))?;
        let has_more = result.len() as i64 > SEARCH_LIMIT;
        result.truncate(SEARCH_LIMIT as usize);
        Ok((result, has_more))
    }

    /// FTS5-Volltextsuche über den Index notes_fts (vom Aufrufer mit einer
    /// bereits aufbereiteten MATCH-Anfrage aus build_fts_query).
    fn search_notes_fts(
        &self,
        fts_query: &str,
        symbol_filter: Option<&str>,
    ) -> Result<(Vec<Note>, bool), String> {
        const SEARCH_LIMIT: i64 = 200;
        let mut sql = String::from(
            "SELECT n.id, n.note_date, n.note_time, n.symbol, n.content, n.author, n.code_language, n.created_at, n.updated_at
             FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
             WHERE notes_fts MATCH ?1",
        );
        if symbol_filter.is_some() {
            sql.push_str(" AND n.symbol = ?2");
        }
        sql.push_str(" ORDER BY rank LIMIT 201");

        let mut stmt = self
            .conn
            .prepare_cached(&sql)
            .map_err(|e| format!("FTS-Suche fehlgeschlagen: {e}"))?;

        let rows = match symbol_filter {
            Some(sym) => stmt.query_map(params![fts_query, sym], Self::map_note_row),
            None => stmt.query_map(params![fts_query], Self::map_note_row),
        }
        .map_err(|e| format!("FTS-Suchausführung fehlgeschlagen: {e}"))?;

        let mut result = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))?;
        let has_more = result.len() as i64 > SEARCH_LIMIT;
        result.truncate(SEARCH_LIMIT as usize);
        Ok((result, has_more))
    }

    /// Notizen am gleichen Monats-/Tagestag in vergangenen Jahren
    /// („An diesem Tag“), neueste zuerst.
    pub fn get_notes_on_this_day(
        &self,
        month: u32,
        day: u32,
        before_year: i32,
    ) -> Result<Vec<Note>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes
                 WHERE substr(note_date, 6, 2) = ?1 AND substr(note_date, 9, 2) = ?2
                   AND CAST(substr(note_date, 1, 4) AS INTEGER) < ?3
                 ORDER BY note_date DESC, note_time DESC LIMIT 50",
            )
            .map_err(|e| format!("An-diesem-Tag-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(
                params![format!("{month:02}"), format!("{day:02}"), before_year],
                Self::map_note_row,
            )
            .map_err(|e| format!("An-diesem-Tag-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    /// Revisionen einer Notiz (neueste zuerst, max. 50).
    pub fn get_note_revisions(&self, note_id: i64) -> Result<Vec<NoteRevision>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_id, change_type, note_date, note_time, symbol, content, author, code_language, revised_at
                 FROM note_revisions WHERE note_id = ?1 ORDER BY id DESC LIMIT 50",
            )
            .map_err(|e| format!("Revisions-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![note_id], Self::map_revision_row)
            .map_err(|e| format!("Revisions-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    /// Lösch-Revisionen, deren Notiz nicht mehr existiert — also
    /// wiederherstellbare gelöschte Notizen (neueste zuerst, je Notiz die
    /// neueste Lösch-Revision).
    pub fn get_restorable_deletions(&self) -> Result<Vec<NoteRevision>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_id, change_type, note_date, note_time, symbol, content, author, code_language, revised_at
                 FROM note_revisions r
                 WHERE r.change_type = 'delete'
                   AND NOT EXISTS (SELECT 1 FROM notes n WHERE n.id = r.note_id)
                   AND r.id IN (
                       SELECT MAX(id) FROM note_revisions WHERE change_type = 'delete' GROUP BY note_id
                   )
                 ORDER BY r.id DESC LIMIT 50",
            )
            .map_err(|e| format!("Lösch-Revisions-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map([], Self::map_revision_row)
            .map_err(|e| format!("Lösch-Revisions-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    /// Stellt eine Revision wieder her. Existiert die Notiz nicht mehr
    /// (z. B. gelöscht), wird sie mit ihrer ursprünglichen ID neu angelegt.
    /// Die Wiederherstellung selbst wird durch den Update-Trigger als neue
    /// Revision versioniert. Gibt den wiederhergestellten Stand zurück.
    pub fn restore_note_revision(&mut self, revision_id: i64) -> Result<Note, String> {
        let rev = self
            .conn
            .query_row(
                "SELECT note_id, note_date, note_time, symbol, content, author, code_language
                 FROM note_revisions WHERE id = ?1",
                params![revision_id],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .map_err(|e| format!("Revision konnte nicht geladen werden: {e}"))?;

        // Datum/Zeit validieren, bevor wir schreiben.
        NaiveDate::parse_from_str(&rev.1, "%Y-%m-%d")
            .map_err(|e| format!("Ungültiges Revisionsdatum: {e}"))?;
        NaiveTime::parse_from_str(&rev.2, "%H:%M:%S")
            .or_else(|_| NaiveTime::parse_from_str(&rev.2, "%H:%M"))
            .map_err(|e| format!("Ungültige Revisionszeit: {e}"))?;

        let exists: bool = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM notes WHERE id = ?1",
                params![rev.0],
                |row| row.get::<_, i64>(0).map(|c| c > 0),
            )
            .map_err(|e| format!("Notizprüfung fehlgeschlagen: {e}"))?;

        let now = Self::now_str();
        if exists {
            self.conn
                .execute(
                    "UPDATE notes SET note_date = ?2, note_time = ?3, symbol = ?4,
                        content = ?5, author = ?6, code_language = ?7, updated_at = ?8
                     WHERE id = ?1",
                    params![rev.0, rev.1, rev.2, rev.3, rev.4, rev.5, rev.6, now],
                )
                .map_err(|e| format!("Wiederherstellen fehlgeschlagen: {e}"))?;
        } else {
            self.conn
                .execute(
                    "INSERT INTO notes
                         (id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                    params![rev.0, rev.1, rev.2, rev.3, rev.4, rev.5, rev.6, now],
                )
                .map_err(|e| format!("Wiederherstellen fehlgeschlagen: {e}"))?;
        }

        // Die Wiederherstellung hebt eine evt. vorhandene Lösch-Marke auf.
        if let Err(e) = self.conn.execute(
            "DELETE FROM sync_tombstones WHERE note_id = ?1",
            params![rev.0],
        ) {
            eprintln!("Sync-Tombstone konnte nicht entfernt werden: {e}");
        }

        self.get_note(rev.0)?
            .ok_or_else(|| "Notiz nach Wiederherstellung nicht gefunden.".to_string())
    }

    /// Setzt oder ersetzt die Erinnerung einer Notiz. `remind_at` im Format
    /// „JJJJ-MM-TT HH:MM“ (lokal). None entfernt die Erinnerung.
    pub fn set_reminder(&self, note_id: i64, remind_at: Option<&str>) -> Result<(), String> {
        match remind_at {
            Some(ts) => {
                NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M").map_err(|e| {
                    format!("Ungültiger Erinnerungszeitpunkt („JJJJ-MM-TT HH:MM“ erwartet): {e}")
                })?;
                self.conn
                    .execute(
                        "INSERT INTO note_reminders (note_id, remind_at, reminded_at)
                         VALUES (?1, ?2, NULL)
                         ON CONFLICT(note_id) DO UPDATE SET remind_at = ?2, reminded_at = NULL",
                        params![note_id, ts],
                    )
                    .map_err(|e| format!("Erinnerung konnte nicht gespeichert werden: {e}"))?;
            }
            None => {
                self.conn
                    .execute(
                        "DELETE FROM note_reminders WHERE note_id = ?1",
                        params![note_id],
                    )
                    .map_err(|e| format!("Erinnerung konnte nicht entfernt werden: {e}"))?;
            }
        }
        Ok(())
    }

    /// Liefert den Erinnerungszeitpunkt einer Notiz („JJJJ-MM-TT HH:MM“), falls gesetzt.
    pub fn get_reminder(&self, note_id: i64) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT remind_at FROM note_reminders WHERE note_id = ?1",
                params![note_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Erinnerung konnte nicht geladen werden: {e}"))
    }

    /// Alle fälligen, noch nicht benignachrichtigten Erinnerungen bis `now`
    /// („JJJJ-MM-TT HH:MM“, lexikografisch vergleichbar) mit der zugehörigen Notiz.
    pub fn get_due_reminders(&self, now: &str) -> Result<Vec<(Note, String)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT n.id, n.note_date, n.note_time, n.symbol, n.content, n.author,
                        n.code_language, n.created_at, n.updated_at, r.remind_at
                 FROM note_reminders r JOIN notes n ON n.id = r.note_id
                 WHERE r.remind_at <= ?1
                   AND (r.reminded_at IS NULL OR r.reminded_at < r.remind_at)
                 ORDER BY r.remind_at",
            )
            .map_err(|e| format!("Fällige Erinnerungen konnten nicht geladen werden: {e}"))?;
        let rows = stmt
            .query_map(params![now], |row| {
                Ok((Self::map_note_row(row)?, row.get::<_, String>(9)?))
            })
            .map_err(|e| format!("Fällige Erinnerungen konnten nicht geladen werden: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Erinnerungszeile fehlerhaft: {e}"))?);
        }
        Ok(out)
    }

    /// Markiert eine Erinnerung als benignachrichtigt (verhindert Doppel-Toasts).
    pub fn mark_reminded(&self, note_id: i64, now: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE note_reminders SET reminded_at = ?2 WHERE note_id = ?1",
                params![note_id, now],
            )
            .map_err(|e| format!("Erinnerung konnte nicht markiert werden: {e}"))?;
        Ok(())
    }

    /// Mappt eine Zeile aus note_revisions.
    fn map_revision_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<NoteRevision> {
        let d_str: String = row.get(3)?;
        let t_str: String = row.get(4)?;
        let note_date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e))
        })?;
        let note_time = NaiveTime::parse_from_str(&t_str, "%H:%M:%S")
            .or_else(|_| NaiveTime::parse_from_str(&t_str, "%H:%M"))
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
        Ok(NoteRevision {
            id: row.get(0)?,
            note_id: row.get(1)?,
            change_type: row.get(2)?,
            note_date,
            note_time,
            symbol: row.get(5)?,
            content: row.get(6)?,
            author: row.get(7)?,
            code_language: row.get(8)?,
            revised_at: row.get(9)?,
        })
    }

    /// Alle #Hashtags über alle Notizen mit Häufigkeit (Top 50, absteigend
    /// nach Anzahl). Die Erkennung läuft in Rust (crate::tags), da SQL
    /// keine Hashtags parsen kann.
    pub fn get_all_hashtags(&self) -> Result<Vec<(String, usize)>, String> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT content FROM notes")
            .map_err(|e| format!("Tag-Abfrage fehlgeschlagen: {e}"))?;
        let contents = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| format!("Tag-Abfrage fehlgeschlagen: {e}"))?;
        let mut counts: std::collections::HashMap<String, (String, usize)> =
            std::collections::HashMap::new();
        for content in contents {
            let content = content.map_err(|e| format!("Zeilenfehler: {e}"))?;
            for tag in crate::tags::extract_hashtags(&content) {
                let key = tag.to_lowercase();
                counts
                    .entry(key)
                    .and_modify(|(_, c)| *c += 1)
                    .or_insert((tag, 1));
            }
        }
        let mut tags: Vec<(String, usize)> = counts.into_values().collect();
        tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        tags.truncate(50);
        Ok(tags)
    }

    /// Notizen, die einen bestimmten #Hashtag enthalten (neueste zuerst,
    /// max. 200). LIKE-Vorfilter, dann exakte Prüfung mit dem Hashtag-Parser.
    pub fn get_notes_with_tag(&self, tag: &str) -> Result<Vec<Note>, String> {
        let pattern = Self::escape_like_pattern(&format!("#{tag}"));
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes WHERE content LIKE ?1 ESCAPE '\\'
                 ORDER BY note_date DESC, note_time DESC LIMIT 200",
            )
            .map_err(|e| format!("Tag-Suche fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_note_row)
            .map_err(|e| format!("Tag-Suche fehlgeschlagen: {e}"))?;
        let candidates = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))?;
        Ok(candidates
            .into_iter()
            .filter(|note| {
                crate::tags::extract_hashtags(&note.content)
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(tag))
            })
            .collect())
    }

    /// Lädt eine einzelne Notiz anhand ihrer ID.
    pub fn get_note(&self, id: i64) -> Result<Option<Note>, String> {
        self.conn
            .query_row(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes WHERE id = ?1",
                params![id],
                Self::map_note_row,
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(format!("Notiz konnte nicht geladen werden: {other}")),
            })
    }

    /// Kurzinfo der neuesten Notizen für die Befehlspalette — ohne den
    /// vollständigen Inhalt zu laden (Vorschau auf eine Zeile gekürzt).
    pub fn get_note_palette_entries(&self, limit: i64) -> Result<Vec<NotePaletteEntry>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_date, note_time, symbol,
                        substr(replace(content, char(10), ' '), 1, 80)
                 FROM notes ORDER BY note_date DESC, note_time DESC, id DESC LIMIT ?1",
            )
            .map_err(|e| format!("Paletten-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![limit], |row| {
                let d_str: String = row.get(1)?;
                let t_str: String = row.get(2)?;
                let date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        1,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?;
                let time = NaiveTime::parse_from_str(&t_str, "%H:%M:%S")
                    .or_else(|_| NaiveTime::parse_from_str(&t_str, "%H:%M"))
                    .map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            2,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;
                Ok(NotePaletteEntry {
                    id: row.get(0)?,
                    date,
                    time,
                    symbol: row.get(3)?,
                    preview: row.get(4)?,
                })
            })
            .map_err(|e| format!("Paletten-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    pub fn get_all_notes(&self) -> Result<Vec<Note>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes ORDER BY note_date ASC, note_time ASC, id ASC",
            )
            .map_err(|e| format!("Export-Abfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map([], Self::map_note_row)
            .map_err(|e| format!("Export-Laden fehlgeschlagen: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    pub fn total_note_count(&self) -> Result<usize, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))
            .map_err(|e| format!("Zählung fehlgeschlagen: {e}"))?;
        Ok(count as usize)
    }

    pub fn insert_appointment(
        &mut self,
        date: NaiveDate,
        start_time: NaiveTime,
        end_time: Option<NaiveTime>,
        title: &str,
        details: &str,
    ) -> Result<i64, String> {
        let now_str = Self::now_str();
        let date_str = date.format("%Y-%m-%d").to_string();
        let start_str = start_time.format("%H:%M:%S").to_string();
        let end_str = end_time.map(|t| t.format("%H:%M:%S").to_string());

        self.conn
            .execute(
                "INSERT INTO appointments (appt_date, start_time, end_time, title, details, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![date_str, start_str, end_str, title, details, now_str, now_str],
            )
            .map_err(|e| format!("Termin konnte nicht gespeichert werden: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_appointment(
        &mut self,
        id: i64,
        date: NaiveDate,
        start_time: NaiveTime,
        end_time: Option<NaiveTime>,
        title: &str,
        details: &str,
        expected_updated_at: Option<&str>,
    ) -> Result<(), String> {
        // Millisekunden-Prazision, analog zu update_note.
        let now_str = Self::now_str();
        let date_str = date.format("%Y-%m-%d").to_string();
        let start_str = start_time.format("%H:%M:%S").to_string();
        let end_str = end_time.map(|t| t.format("%H:%M:%S").to_string());

        // Optimistische Sperre, analog zu update_note.
        let affected = self
            .conn
            .execute(
                "UPDATE appointments SET appt_date = ?1, start_time = ?2, end_time = ?3, title = ?4, details = ?5, updated_at = ?6
                 WHERE id = ?7 AND (?8 IS NULL OR updated_at = ?8)",
                params![date_str, start_str, end_str, title, details, now_str, id, expected_updated_at],
            )
            .map_err(|e| format!("Termin konnte nicht aktualisiert werden: {e}"))?;
        if affected == 0 {
            let exists = self
                .conn
                .query_row(
                    "SELECT 1 FROM appointments WHERE id = ?1",
                    params![id],
                    |_| Ok(()),
                )
                .is_ok();
            return Err(Self::update_conflict_error(exists, "Termin"));
        }
        Ok(())
    }

    /// Liest das Datum einer Notiz per ID (für still gesicherte Updates beim Beenden).
    /// Liefert `Ok(None)` für fehlende Notizen; alle anderen Fehler werden
    /// als `Err` weitergereicht statt still verschluckt zu werden.
    pub fn get_note_date(&self, id: i64) -> Result<Option<NaiveDate>, String> {
        let date_str: String = match self.conn.query_row(
            "SELECT note_date FROM notes WHERE id = ?1",
            params![id],
            |row| row.get(0),
        ) {
            Ok(v) => v,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
            Err(e) => return Err(format!("Notiz-Datum konnte nicht gelesen werden: {e}")),
        };
        NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
            .map(Some)
            .map_err(|e| format!("Ungültiges Notiz-Datum in der Datenbank: '{date_str}' ({e})"))
    }

    // ---------- Wissensdatenbank (Artikel) ----------

    fn map_article_row(row: &rusqlite::Row) -> rusqlite::Result<Article> {
        Ok(Article {
            id: row.get(0)?,
            title: row.get(1)?,
            content: row.get(2)?,
            category: row.get(3)?,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    }

    fn map_article_summary_row(row: &rusqlite::Row) -> rusqlite::Result<ArticleSummary> {
        Ok(ArticleSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            category: row.get(2)?,
            updated_at: row.get(3)?,
        })
    }

    fn now_str() -> String {
        // Mikrosekunden-Auflösung: Bei Millisekunden können zwei schnelle
        // aufeinanderfolgende Updates denselben Zeitstempel erzeugen, wodurch
        // die optimistische Sperre (updated_at als Lock-Token) einen Konflikt
        // nicht erkennt.
        Local::now().format("%Y-%m-%d %H:%M:%S%.6f").to_string()
    }

    /// Legt einen neuen Artikel an. Der Titel ist eindeutig (wie in Wikipedia).
    pub fn insert_article(
        &mut self,
        title: &str,
        content: &str,
        category: &str,
    ) -> Result<i64, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Der Artikeltitel darf nicht leer sein.".into());
        }
        // Case-insensitive Duplikatprüfung über lower_de() (UNIQUE ist BINARY
        // und würde „Rust"/„rust" bzw. Umlaut-Varianten durchlassen).
        let dup = self
            .conn
            .query_row(
                "SELECT 1 FROM articles WHERE lower_de(title) = lower_de(?1)",
                params![title],
                |_| Ok(()),
            )
            .is_ok();
        if dup {
            return Err(format!(
                "Es gibt bereits einen Artikel mit dem Titel „{title}“."
            ));
        }
        let now_str = Self::now_str();
        self.conn
            .execute(
                "INSERT INTO articles (title, title_lower, content, category, created_at, updated_at)
                 VALUES (?1, lower_de(?1), ?2, ?3, ?4, ?5)",
                params![title, content, category.trim(), now_str, now_str],
            )
            .map_err(|e| {
                if Self::is_unique_violation(&e) {
                    format!("Es gibt bereits einen Artikel mit dem Titel „{title}“.")
                } else {
                    format!("Artikel konnte nicht erstellt werden: {e}")
                }
            })?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Aktualisiert einen Artikel mit optimistischer Sperre (analog zu update_note).
    pub fn update_article(
        &mut self,
        id: i64,
        title: &str,
        content: &str,
        category: &str,
        expected_updated_at: Option<&str>,
    ) -> Result<(), String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Der Artikeltitel darf nicht leer sein.".into());
        }
        // Case-insensitive Duplikatprüfung über lower_de() (UNIQUE ist BINARY);
        // der eigene Datensatz ist ausgenommen, damit ein Re-Save klappt.
        let dup = self
            .conn
            .query_row(
                "SELECT 1 FROM articles WHERE id != ?1 AND lower_de(title) = lower_de(?2)",
                params![id, title],
                |_| Ok(()),
            )
            .is_ok();
        if dup {
            return Err(format!(
                "Es gibt bereits einen Artikel mit dem Titel „{title}“."
            ));
        }
        let now_str = Self::now_str();
        let affected = self
            .conn
            .execute(
                "UPDATE articles SET title = ?1, title_lower = lower_de(?1), content = ?2, category = ?3, updated_at = ?4
                 WHERE id = ?5 AND (?6 IS NULL OR updated_at = ?6)",
                params![
                    title,
                    content,
                    category.trim(),
                    now_str,
                    id,
                    expected_updated_at
                ],
            )
            .map_err(|e| {
                if Self::is_unique_violation(&e) {
                    format!("Es gibt bereits einen Artikel mit dem Titel „{title}“.")
                } else {
                    format!("Artikel konnte nicht aktualisiert werden: {e}")
                }
            })?;
        if affected == 0 {
            let exists = self
                .conn
                .query_row("SELECT 1 FROM articles WHERE id = ?1", params![id], |_| {
                    Ok(())
                })
                .is_ok();
            return Err(Self::update_conflict_error(exists, "Artikel"));
        }
        Ok(())
    }

    pub fn delete_article(&mut self, id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute("DELETE FROM articles WHERE id = ?1", params![id])
            .map_err(|e| format!("Artikel konnte nicht gelöscht werden: {e}"))?;
        if affected == 0 {
            return Err("Artikel wurde bereits von einem anderen Client gelöscht.".into());
        }
        Ok(())
    }

    /// Lädt einen Artikel vollständig per ID.
    pub fn get_article(&self, id: i64) -> Result<Article, String> {
        self.conn
            .query_row(
                "SELECT id, title, content, category, created_at, updated_at
                 FROM articles WHERE id = ?1",
                params![id],
                Self::map_article_row,
            )
            .map_err(|e| format!("Artikel konnte nicht geladen werden: {e}"))
    }

    /// Findet einen Artikel anhand seines exakten Titels (Groß-/Kleinschreibung egal).
    pub fn get_article_by_title(&self, title: &str) -> Result<Option<Article>, String> {
        self.conn
            .query_row(
                "SELECT id, title, content, category, created_at, updated_at
                 FROM articles WHERE lower_de(title) = lower_de(?1)",
                params![title.trim()],
                Self::map_article_row,
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(format!("Artikel-Suche fehlgeschlagen: {other}")),
            })
    }

    /// Alle Artikel als Kurzinfo, alphabetisch sortiert.
    pub fn get_article_summaries(&self) -> Result<Vec<ArticleSummary>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, title, category, updated_at
                 FROM articles ORDER BY lower_de(title)",
            )
            .map_err(|e| format!("Artikel-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map([], Self::map_article_summary_row)
            .map_err(|e| format!("Artikel konnten nicht geladen werden: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))
    }

    /// Liefert die Daten für den Wissensgraphen: alle Artikel als
    /// (id, titel, content) sowie die neuesten Notizen mit mindestens einem
    /// „[[“-Verweis als (id, note_date, content) — auf 80 begrenzt, damit
    /// der Graph nicht überflutet wird. Die eigentliche Knoten-/Kanten-
    /// Logik liegt in knowledgegraph.rs.
    pub fn get_knowledge_graph_data(&self) -> Result<GraphData, String> {
        let mut article_stmt = self
            .conn
            .prepare("SELECT id, title, content FROM articles ORDER BY lower_de(title)")
            .map_err(|e| format!("Graph-Artikel konnten nicht geladen werden: {e}"))?;
        let articles = article_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| format!("Graph-Artikel konnten nicht geladen werden: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Graph-Artikel-Zeile fehlerhaft: {e}"))?;

        let mut note_stmt = self
            .conn
            .prepare(
                "SELECT id, note_date, content FROM notes
                 WHERE content LIKE '%[[%'
                 ORDER BY note_date DESC, note_time DESC LIMIT 80",
            )
            .map_err(|e| format!("Graph-Notizen konnten nicht geladen werden: {e}"))?;
        let notes = note_stmt
            .query_map([], |row| {
                let d_str: String = row.get(1)?;
                let date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        1,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?;
                Ok((row.get::<_, i64>(0)?, date, row.get::<_, String>(2)?))
            })
            .map_err(|e| format!("Graph-Notizen konnten nicht geladen werden: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Graph-Notiz-Zeile fehlerhaft: {e}"))?;

        Ok((articles, notes))
    }

    /// Vollständiger Notizstand im Sync-Austauschformat (für lansync.rs).
    /// Strings statt chrono-Typen, damit das JSON-Protokoll stabil bleibt.
    pub fn get_all_notes_for_sync(&self) -> Result<Vec<crate::lansync::SyncNote>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes ORDER BY id",
            )
            .map_err(|e| format!("Sync-Export konnte nicht vorbereitet werden: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(crate::lansync::SyncNote {
                    id: row.get(0)?,
                    note_date: row.get(1)?,
                    note_time: row.get(2)?,
                    symbol: row.get(3)?,
                    content: row.get(4)?,
                    author: row.get(5)?,
                    code_language: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .map_err(|e| format!("Sync-Export fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Sync-Export-Zeile fehlerhaft: {e}"))
    }

    /// Merge't eine empfangene Sync-Notiz last-writer-wins über `updated_at`
    /// (uniformes ISO-Format → lexikografischer Vergleich). Fehlende Notizen
    /// werden mit ihrer Original-ID eingefügt, neuere Stände überschreiben
    /// ältere. Gibt true zurück, wenn die lokale DB verändert wurde.
    /// Die normalen Trigger (Historie, FTS) feuern dabei mit.
    pub fn merge_sync_note(&self, note: &crate::lansync::SyncNote) -> Result<bool, String> {
        // Datum/Zeit validieren, bevor geschrieben wird.
        NaiveDate::parse_from_str(&note.note_date, "%Y-%m-%d")
            .map_err(|e| format!("Ungültiges Sync-Datum: {e}"))?;
        NaiveTime::parse_from_str(&note.note_time, "%H:%M:%S")
            .or_else(|_| NaiveTime::parse_from_str(&note.note_time, "%H:%M"))
            .map_err(|e| format!("Ungültige Sync-Zeit: {e}"))?;

        // Tombstone-Schutz: Eine lokal gelöschte Notiz nicht wiederbeleben,
        // es sei denn, der eingehende Stand ist neuer als die Löschung.
        // Identität wird über created_at geprüft, damit der Tombstone bei
        // ID-Kollisionen keine fremde Notiz trifft (oder blockiert).
        let tombstone: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT deleted_at, created_at FROM sync_tombstones WHERE note_id = ?1",
                params![note.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Sync-Tombstone-Prüfung fehlgeschlagen: {e}"))?;
        if let Some((deleted_at, tomb_created_at)) = tombstone {
            if note.created_at == tomb_created_at {
                if note.updated_at <= deleted_at {
                    return Ok(false);
                }
                // Neuerer Stand derselben Notiz → Marke obsolet.
                self.conn
                    .execute(
                        "DELETE FROM sync_tombstones WHERE note_id = ?1",
                        params![note.id],
                    )
                    .map_err(|e| format!("Sync-Tombstone konnte nicht entfernt werden: {e}"))?;
            }
        }

        let local_updated: Option<String> = self
            .conn
            .query_row(
                "SELECT updated_at FROM notes WHERE id = ?1",
                params![note.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Sync-Prüfung fehlgeschlagen: {e}"))?;

        match local_updated {
            None => {
                self.conn
                    .execute(
                        "INSERT INTO notes
                             (id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![
                            note.id,
                            note.note_date,
                            note.note_time,
                            note.symbol,
                            note.content,
                            note.author,
                            note.code_language,
                            note.created_at,
                            note.updated_at
                        ],
                    )
                    .map_err(|e| format!("Sync-Einfügen fehlgeschlagen: {e}"))?;
                Ok(true)
            }
            Some(local) if note.updated_at > local => {
                self.conn
                    .execute(
                        "UPDATE notes SET note_date = ?2, note_time = ?3, symbol = ?4,
                            content = ?5, author = ?6, code_language = ?7, updated_at = ?8
                         WHERE id = ?1",
                        params![
                            note.id,
                            note.note_date,
                            note.note_time,
                            note.symbol,
                            note.content,
                            note.author,
                            note.code_language,
                            note.updated_at
                        ],
                    )
                    .map_err(|e| format!("Sync-Update fehlgeschlagen: {e}"))?;
                Ok(true)
            }
            Some(_) => Ok(false),
        }
    }

    /// Exportiert die lokalen Lösch-Marken (Tombstones) für den LAN-Sync.
    pub fn get_sync_tombstones(&self) -> Result<Vec<crate::lansync::SyncTombstone>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT note_id, deleted_at, created_at FROM sync_tombstones ORDER BY note_id")
            .map_err(|e| format!("Tombstone-Export konnte nicht vorbereitet werden: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(crate::lansync::SyncTombstone {
                    note_id: row.get(0)?,
                    deleted_at: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })
            .map_err(|e| format!("Tombstone-Export fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Tombstone-Export-Zeile fehlerhaft: {e}"))
    }

    /// Wendet eine empfangene Lösch-Marke an (Last-Writer-Wins inklusive
    /// Löschungen). Gibt true zurück, wenn eine lokale Notiz gelöscht wurde.
    /// Greift nur, wenn die `created_at` übereinstimmt (Identität) — bei
    /// ID-Kollisionen bleibt eine fremde Notiz unangetastet. Ist die lokale
    /// Notiz neuer als die Löschung, gewinnt die Notiz; fehlt sie lokal,
    /// wird die Marke nur aufgezeichnet, damit kein alter Stand später
    /// wiederaufersteht.
    pub fn merge_sync_tombstone(
        &self,
        tombstone: &crate::lansync::SyncTombstone,
    ) -> Result<bool, String> {
        let local: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT updated_at, created_at FROM notes WHERE id = ?1",
                params![tombstone.note_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Sync-Prüfung fehlgeschlagen: {e}"))?;
        match local {
            Some((updated_at, created_at))
                if created_at == tombstone.created_at && updated_at <= tombstone.deleted_at =>
            {
                self.conn
                    .execute(
                        "DELETE FROM notes WHERE id = ?1",
                        params![tombstone.note_id],
                    )
                    .map_err(|e| format!("Sync-Löschung fehlgeschlagen: {e}"))?;
                self.upsert_tombstone(
                    tombstone.note_id,
                    &tombstone.deleted_at,
                    &tombstone.created_at,
                )?;
                Ok(true)
            }
            Some(_) => Ok(false),
            None => {
                self.upsert_tombstone(
                    tombstone.note_id,
                    &tombstone.deleted_at,
                    &tombstone.created_at,
                )?;
                Ok(false)
            }
        }
    }

    /// Merge't einen kompletten empfangenen Sync-Stand in EINER Transaktion.
    /// Einzelne fehlerhafte Datensätze werden übersprungen und in
    /// `errors` gemeldet, statt den ganzen Sync abzubrechen. Zuerst werden
    /// die Tombstones angewendet, dann die Notizen.
    pub fn merge_sync_batch(
        &self,
        notes: &[crate::lansync::SyncNote],
        tombstones: &[crate::lansync::SyncTombstone],
    ) -> Result<SyncMergeOutcome, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Sync-Transaktion konnte nicht gestartet werden: {e}"))?;
        let mut outcome = SyncMergeOutcome {
            merged: 0,
            deleted: 0,
            errors: Vec::new(),
        };
        for tombstone in tombstones {
            match self.merge_sync_tombstone(tombstone) {
                Ok(true) => outcome.deleted += 1,
                Ok(false) => {}
                Err(e) => outcome.errors.push(format!(
                    "Lösch-Marke {} übersprungen: {e}",
                    tombstone.note_id
                )),
            }
        }
        for note in notes {
            match self.merge_sync_note(note) {
                Ok(true) => outcome.merged += 1,
                Ok(false) => {}
                Err(e) => outcome
                    .errors
                    .push(format!("Notiz {} übersprungen: {e}", note.id)),
            }
        }
        tx.commit()
            .map_err(|e| format!("Sync-Transaktion konnte nicht abgeschlossen werden: {e}"))?;
        Ok(outcome)
    }

    /// Hängt eine KI-Chat-Nachricht an den persistenten Verlauf an.
    pub fn add_ki_message(&self, role: &str, content: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO ki_messages (role, content, created_at) VALUES (?1, ?2, ?3)",
                params![role, content, Self::now_str()],
            )
            .map_err(|e| format!("KI-Nachricht konnte nicht gespeichert werden: {e}"))?;
        Ok(())
    }

    /// Lädt den KI-Chat-Verlauf (älteste zuerst).
    pub fn get_ki_messages(&self) -> Result<Vec<KiMessage>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, role, content, created_at FROM ki_messages ORDER BY id")
            .map_err(|e| format!("KI-Verlauf konnte nicht geladen werden: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(KiMessage {
                    id: row.get(0)?,
                    role: row.get(1)?,
                    content: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|e| format!("KI-Verlauf konnte nicht geladen werden: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("KI-Verlaufszeile fehlerhaft: {e}"))
    }

    /// Löscht den gesamten KI-Chat-Verlauf.
    pub fn clear_ki_messages(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM ki_messages", [])
            .map_err(|e| format!("KI-Verlauf konnte nicht gelöscht werden: {e}"))?;
        Ok(())
    }

    /// Volltextsuche über Titel, Kategorie und Inhalt.
    pub fn search_articles(&self, query: &str) -> Result<Vec<ArticleSummary>, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.get_article_summaries();
        }
        let pattern = Self::escape_like_pattern(trimmed);
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, title, category, updated_at
                 FROM articles
                 WHERE lower_de(title) LIKE lower_de(?1) ESCAPE '\\'
                    OR lower_de(category) LIKE lower_de(?1) ESCAPE '\\'
                    OR lower_de(content) LIKE lower_de(?1) ESCAPE '\\'
                 ORDER BY lower_de(title)",
            )
            .map_err(|e| format!("Artikel-Suche fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_article_summary_row)
            .map_err(|e| format!("Artikel-Suche fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))
    }

    /// Artikel, die `[[title]]` verlinken (Backlinks); case-insensitiv per lower_de().
    pub fn get_backlinks(&self, title: &str) -> Result<Vec<ArticleSummary>, String> {
        let pattern = format!("[[{}]]", title.trim());
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, title, category, updated_at
                 FROM articles
                 WHERE instr(lower_de(content), lower_de(?1)) > 0
                 ORDER BY lower_de(title)",
            )
            .map_err(|e| format!("Backlink-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_article_summary_row)
            .map_err(|e| format!("Backlink-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))
    }

    /// Notizen, die einen Wiki-Artikel über [[Titel]] verlinken
    /// (neueste zuerst, max. 50). Gleiches Matching wie get_backlinks.
    pub fn get_notes_linking_to(&self, title: &str) -> Result<Vec<Note>, String> {
        let pattern = format!("[[{}]]", title.trim());
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes
                 WHERE instr(lower_de(content), lower_de(?1)) > 0
                 ORDER BY note_date DESC, note_time DESC LIMIT 50",
            )
            .map_err(|e| format!("Notiz-Backlink-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_note_row)
            .map_err(|e| format!("Notiz-Backlink-Abfrage fehlgeschlagen: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    pub fn delete_appointment(&mut self, id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute("DELETE FROM appointments WHERE id = ?1", params![id])
            .map_err(|e| format!("Termin konnte nicht gelöscht werden: {e}"))?;
        if affected == 0 {
            return Err("Termin wurde bereits von einem anderen Client gelöscht.".into());
        }
        Ok(())
    }

    pub fn get_appointments_for_date(&self, date: NaiveDate) -> Result<Vec<Appointment>, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, appt_date, start_time, end_time, title, details, created_at, updated_at
                 FROM appointments WHERE appt_date = ?1 ORDER BY start_time ASC, id ASC",
            )
            .map_err(|e| format!("Termin-Abfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![date_str], Self::map_appointment_row)
            .map_err(|e| format!("Termine konnten nicht geladen werden: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    /// Alle Termine im geschlossenen Datumsintervall (für die Monatsansicht).
    pub fn get_appointments_between(
        &self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Appointment>, String> {
        let start_str = start.format("%Y-%m-%d").to_string();
        let end_str = end.format("%Y-%m-%d").to_string();
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, appt_date, start_time, end_time, title, details, created_at, updated_at
                 FROM appointments WHERE appt_date BETWEEN ?1 AND ?2
                 ORDER BY appt_date ASC, start_time ASC, id ASC",
            )
            .map_err(|e| format!("Termin-Bereichsabfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![start_str, end_str], Self::map_appointment_row)
            .map_err(|e| format!("Termine konnten nicht geladen werden: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    fn map_appointment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Appointment> {
        let d_str: String = row.get(1)?;
        let s_str: String = row.get(2)?;
        let e_str: Option<String> = row.get(3)?;
        let appt_date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
        })?;
        let start_time = NaiveTime::parse_from_str(&s_str, "%H:%M:%S")
            .or_else(|_| NaiveTime::parse_from_str(&s_str, "%H:%M"))
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
        // Parse-Fehler genauso propagieren wie bei start_time — stillschweigend
        // zu None zu werden würde den Datenfehler verbergen und beim nächsten
        // update_appointment mit NULL überschrieben.
        let end_time = e_str
            .map(|t| {
                NaiveTime::parse_from_str(&t, "%H:%M:%S")
                    .or_else(|_| NaiveTime::parse_from_str(&t, "%H:%M"))
                    .map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            3,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })
            })
            .transpose()?;

        Ok(Appointment {
            id: row.get(0)?,
            appt_date,
            start_time,
            end_time,
            title: row.get(4)?,
            details: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    }

    pub fn add_attachment(
        &mut self,
        note_id: i64,
        file_name: &str,
        kind: AttachmentKind,
        data: &[u8],
    ) -> Result<i64, String> {
        let now_str = Self::now_str();

        self.conn
            .execute(
                "INSERT INTO attachments (note_id, file_name, kind, data, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    note_id,
                    file_name,
                    kind.as_str(),
                    data,
                    data.len() as i64,
                    now_str
                ],
            )
            .map_err(|e| format!("Anhang konnte nicht gespeichert werden: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Lädt die Anhänge mehrerer Notizen mit EINEM Batch-Query pro Chunk
    /// (`WHERE note_id IN (...)` statt Einzelabfragen). IDs werden dedupliziert
    /// und ungültige IDs (≤ 0) gefiltert; liefert `(note_id, Anhang)`-Paare,
    /// sortiert nach note_id und Anhang-ID.
    pub fn get_attachments_for_notes(
        &self,
        note_ids: &[i64],
    ) -> Result<Vec<(i64, Attachment)>, String> {
        let mut unique_ids: Vec<i64> = Vec::with_capacity(note_ids.len());
        for &id in note_ids {
            if id > 0 && !unique_ids.contains(&id) {
                unique_ids.push(id);
            }
        }

        let mut result = Vec::new();
        for chunk in unique_ids.chunks(500) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "SELECT note_id, id, file_name, kind, size_bytes, created_at
                 FROM attachments WHERE note_id IN ({placeholders})
                 ORDER BY note_id ASC, id ASC"
            );
            let mut stmt = self
                .conn
                .prepare_cached(&sql)
                .map_err(|e| format!("Anhänge konnten nicht geladen werden: {e}"))?;
            let rows = stmt
                .query_map(params_from_iter(chunk.iter().copied()), |row| {
                    let note_id: i64 = row.get(0)?;
                    let attachment = Self::map_attachment_row_at(row, 1)?;
                    Ok((note_id, attachment))
                })
                .map_err(|e| format!("Anhänge Abfrage fehlgeschlagen: {e}"))?;
            result.extend(
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("Zeilenfehler: {e}"))?,
            );
        }
        Ok(result)
    }

    pub fn get_attachment_data(&self, attachment_id: i64) -> Result<Vec<u8>, String> {
        self.conn
            .query_row(
                "SELECT data FROM attachments WHERE id = ?1",
                params![attachment_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("Anhang konnte nicht geladen werden: {e}"))
    }

    pub fn delete_attachment(&mut self, attachment_id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM attachments WHERE id = ?1",
                params![attachment_id],
            )
            .map_err(|e| format!("Anhang konnte nicht gelöscht werden: {e}"))?;
        if affected == 0 {
            return Err("Anhang wurde bereits gelöscht und existiert nicht mehr.".into());
        }
        Ok(())
    }

    fn map_attachment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Attachment> {
        Self::map_attachment_row_at(row, 0)
    }

    /// Mappt eine Anhangszeile ab Spalten-Offset `offset` (Standard 0), damit
    /// auch Batch-Queries mit vorangestellter note_id-Spalte dieselbe
    /// Mapping-Logik verwenden können.
    fn map_attachment_row_at(
        row: &rusqlite::Row<'_>,
        offset: usize,
    ) -> rusqlite::Result<Attachment> {
        let kind_str: String = row.get(offset + 2)?;
        Ok(Attachment {
            id: row.get(offset)?,
            file_name: row.get(offset + 1)?,
            kind: AttachmentKind::from_str(&kind_str),
            size_bytes: row.get(offset + 3)?,
            created_at: row.get(offset + 4)?,
        })
    }

    pub fn add_article_attachment(
        &mut self,
        article_id: i64,
        file_name: &str,
        kind: AttachmentKind,
        data: &[u8],
    ) -> Result<i64, String> {
        let now_str = Self::now_str();

        self.conn
            .execute(
                "INSERT INTO article_attachments (article_id, file_name, kind, data, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![article_id, file_name, kind.as_str(), data, data.len() as i64, now_str],
            )
            .map_err(|e| format!("Anhang konnte nicht gespeichert werden: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_attachments_for_article(&self, article_id: i64) -> Result<Vec<Attachment>, String> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, file_name, kind, size_bytes, created_at
                 FROM article_attachments WHERE article_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| format!("Anhänge konnten nicht geladen werden: {e}"))?;

        let rows = stmt
            .query_map(params![article_id], Self::map_attachment_row)
            .map_err(|e| format!("Anhänge Abfrage fehlgeschlagen: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Zeilenfehler: {e}"))
    }

    pub fn get_article_attachment_meta(&self, attachment_id: i64) -> Result<Attachment, String> {
        self.conn
            .query_row(
                "SELECT id, file_name, kind, size_bytes, created_at
                 FROM article_attachments WHERE id = ?1",
                params![attachment_id],
                Self::map_attachment_row,
            )
            .map_err(|e| format!("Anhang konnte nicht geladen werden: {e}"))
    }

    pub fn get_article_attachment_data(&self, attachment_id: i64) -> Result<Vec<u8>, String> {
        self.conn
            .query_row(
                "SELECT data FROM article_attachments WHERE id = ?1",
                params![attachment_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("Anhang konnte nicht geladen werden: {e}"))
    }

    pub fn delete_article_attachment(&mut self, attachment_id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM article_attachments WHERE id = ?1",
                params![attachment_id],
            )
            .map_err(|e| format!("Anhang konnte nicht gelöscht werden: {e}"))?;
        if affected == 0 {
            return Err("Anhang wurde bereits gelöscht und existiert nicht mehr.".into());
        }
        Ok(())
    }

    /// Entfernt Artikel-Anhänge, die im Artikelinhalt nicht mehr referenziert
    /// werden (z. B. nach dem Löschen einer Einfügung im Editor). `keep_ids`
    /// wird dedupliziert; gelöscht wird in Chunks von 500 IDs, damit die
    /// Parameteranzahl unabhängig von der Referenzanzahl begrenzt bleibt.
    pub fn delete_unreferenced_article_attachments(
        &mut self,
        article_id: i64,
        keep_ids: &[i64],
    ) -> Result<usize, String> {
        let keep: HashSet<i64> = keep_ids.iter().copied().collect();
        let existing: Vec<i64> = {
            let mut stmt = self
                .conn
                .prepare_cached("SELECT id FROM article_attachments WHERE article_id = ?1")
                .map_err(|e| format!("Bereinigung der Anhänge fehlgeschlagen: {e}"))?;
            let mapped = stmt
                .query_map(params![article_id], |row| row.get(0))
                .map_err(|e| format!("Bereinigung der Anhänge fehlgeschlagen: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Bereinigung der Anhänge fehlgeschlagen: {e}"))?;
            mapped
        };
        let to_delete: Vec<i64> = existing
            .into_iter()
            .filter(|id| !keep.contains(id))
            .collect();

        let mut deleted = 0usize;
        for chunk in to_delete.chunks(500) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "DELETE FROM article_attachments
                 WHERE id IN ({placeholders}) AND article_id = ?{}",
                chunk.len() + 1
            );
            let affected = self
                .conn
                .execute(
                    &sql,
                    params_from_iter(chunk.iter().copied().chain(std::iter::once(article_id))),
                )
                .map_err(|e| format!("Bereinigung der Anhänge fehlgeschlagen: {e}"))?;
            deleted += affected;
        }
        Ok(deleted)
    }

    // ------------------------------------------------------------------
    // Projekte / Mindmaps (gemeinsame Bearbeitung über die geteilte DB)
    // ------------------------------------------------------------------

    /// Legt ein neues Projekt mit Wurzelknoten an und liefert die Projekt-ID.
    pub fn insert_project(
        &mut self,
        name: &str,
        description: &str,
        created_by: &str,
        root_text: &str,
    ) -> Result<i64, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Der Projektname darf nicht leer sein.".into());
        }
        if name.chars().count() > 80 {
            return Err("Der Projektname darf höchstens 80 Zeichen lang sein.".into());
        }
        let now_str = Self::now_str();
        // Transaktion: Projekt und Wurzelknoten müssen gemeinsam entstehen —
        // sonst bliebe bei einem Fehler zwischendrin ein Projekt ohne
        // benutzbare Mindmap zurück.
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Projekt konnte nicht erstellt werden: {e}"))?;
        tx.execute(
            "INSERT INTO projects (name, description, created_by, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, description.trim(), created_by, now_str, now_str],
        )
        .map_err(|e| format!("Projekt konnte nicht erstellt werden: {e}"))?;
        let project_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO mindmap_nodes
                (project_id, parent_id, text, color, pos_x, pos_y, created_by, created_at, updated_at)
             VALUES (?1, NULL, ?2, '', 0.0, 0.0, ?3, ?4, ?4)",
            params![project_id, root_text, created_by, now_str],
        )
        .map_err(|e| format!("Wurzelknoten konnte nicht erstellt werden: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Projekt konnte nicht erstellt werden: {e}"))?;
        Ok(project_id)
    }

    /// Listet alle Projekte (Metadaten) alphabetisch nach Name.
    pub fn get_projects(&self) -> Result<Vec<Project>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, created_by, created_at, updated_at
                 FROM projects ORDER BY lower_de(name), name",
            )
            .map_err(|e| format!("Projekte konnten nicht geladen werden: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_by: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| format!("Projekte konnten nicht geladen werden: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Projekte konnten nicht geladen werden: {e}"))?;
        Ok(rows)
    }

    /// Aktualisiert Name/Beschreibung eines Projekts mit optimistischer Sperre.
    pub fn update_project(
        &mut self,
        id: i64,
        name: &str,
        description: &str,
        expected_updated_at: Option<&str>,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Der Projektname darf nicht leer sein.".into());
        }
        let now_str = Self::now_str();
        let affected = self
            .conn
            .execute(
                "UPDATE projects SET name = ?1, description = ?2, updated_at = ?3
                 WHERE id = ?4 AND (?5 IS NULL OR updated_at = ?5)",
                params![name, description.trim(), now_str, id, expected_updated_at],
            )
            .map_err(|e| format!("Projekt konnte nicht aktualisiert werden: {e}"))?;
        if affected == 0 {
            let exists = self
                .conn
                .query_row("SELECT 1 FROM projects WHERE id = ?1", params![id], |_| {
                    Ok(())
                })
                .is_ok();
            return Err(Self::update_conflict_error(exists, "Projekt"));
        }
        Ok(())
    }

    /// Löscht ein Projekt inklusive aller Knoten und Präsenz-Einträge.
    pub fn delete_project(&mut self, id: i64) -> Result<usize, String> {
        let affected = self
            .conn
            .execute("DELETE FROM projects WHERE id = ?1", params![id])
            .map_err(|e| format!("Projekt konnte nicht gelöscht werden: {e}"))?;
        Ok(affected)
    }

    /// Liefert alle Knoten eines Projekts (unsortiert, Aufbau über parent_id).
    pub fn get_nodes_for_project(&self, project_id: i64) -> Result<Vec<MindmapNode>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, parent_id, text, color, pos_x, pos_y,
                        created_by, created_at, updated_at
                 FROM mindmap_nodes WHERE project_id = ?1 ORDER BY id",
            )
            .map_err(|e| format!("Mindmap konnte nicht geladen werden: {e}"))?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                Ok(MindmapNode {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    parent_id: row.get(2)?,
                    text: row.get(3)?,
                    color: row.get(4)?,
                    pos_x: row.get(5)?,
                    pos_y: row.get(6)?,
                    created_by: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })
            .map_err(|e| format!("Mindmap konnte nicht geladen werden: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Mindmap konnte nicht geladen werden: {e}"))?;
        Ok(rows)
    }

    /// Fügt einen Knoten hinzu und liefert die neue ID.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_node(
        &mut self,
        project_id: i64,
        parent_id: Option<i64>,
        text: &str,
        color: &str,
        pos_x: f64,
        pos_y: f64,
        created_by: &str,
    ) -> Result<i64, String> {
        let now_str = Self::now_str();
        self.conn
            .execute(
                "INSERT INTO mindmap_nodes
                    (project_id, parent_id, text, color, pos_x, pos_y, created_by, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![project_id, parent_id, text, color, pos_x, pos_y, created_by, now_str],
            )
            .map_err(|e| format!("Knoten konnte nicht erstellt werden: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Aktualisiert Text/Farbe eines Knotens mit optimistischer Sperre.
    pub fn update_node(
        &mut self,
        id: i64,
        text: &str,
        color: &str,
        expected_updated_at: Option<&str>,
    ) -> Result<(), String> {
        let now_str = Self::now_str();
        let affected = self
            .conn
            .execute(
                "UPDATE mindmap_nodes SET text = ?1, color = ?2, updated_at = ?3
                 WHERE id = ?4 AND (?5 IS NULL OR updated_at = ?5)",
                params![text, color, now_str, id, expected_updated_at],
            )
            .map_err(|e| format!("Knoten konnte nicht aktualisiert werden: {e}"))?;
        if affected == 0 {
            let exists = self
                .conn
                .query_row(
                    "SELECT 1 FROM mindmap_nodes WHERE id = ?1",
                    params![id],
                    |_| Ok(()),
                )
                .is_ok();
            return Err(Self::update_conflict_error(exists, "Knoten"));
        }
        Ok(())
    }

    /// Speichert die Knotenposition (letzte Änderung gewinnt, kein Lock:
    /// Positionen sind kontinuierlich und kollisionsarm). `updated_at` wird
    /// bewusst NICHT angefasst — es dient update_node als Optimistic-Lock-Token,
    /// eine blosse Positionsänderung darf Text-Updates anderer Clients nicht
    /// invalide machen.
    pub fn update_node_position(&mut self, id: i64, pos_x: f64, pos_y: f64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE mindmap_nodes SET pos_x = ?1, pos_y = ?2 WHERE id = ?3",
                params![pos_x, pos_y, id],
            )
            .map_err(|e| format!("Position konnte nicht gespeichert werden: {e}"))?;
        Ok(())
    }

    /// Löscht einen Knoten samt Unterknoten (FK-Kaskade) und liefert die Anzahl.
    pub fn delete_node(&mut self, id: i64) -> Result<usize, String> {
        let affected = self
            .conn
            .execute("DELETE FROM mindmap_nodes WHERE id = ?1", params![id])
            .map_err(|e| format!("Knoten konnte nicht gelöscht werden: {e}"))?;
        Ok(affected)
    }

    /// Aktualisiert den Heartbeat eines Clients im Projekt (Präsenz).
    pub fn heartbeat_presence(
        &mut self,
        project_id: i64,
        client_id: &str,
        user_name: &str,
        node_id: Option<i64>,
    ) -> Result<(), String> {
        // UTC: last_seen wird über die geteilte Datenbank mit anderen
        // Maschinen verglichen — lokale Zeitzonen/Uhrzeiten wären nicht
        // vergleichbar.
        let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
        self.conn
            .execute(
                "INSERT INTO project_presence (project_id, client_id, user_name, node_id, last_seen)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(project_id, client_id)
                 DO UPDATE SET user_name = ?3, node_id = ?4, last_seen = ?5",
                params![project_id, client_id, user_name, node_id, now_str],
            )
            .map_err(|e| format!("Präsenz konnte nicht gespeichert werden: {e}"))?;
        // Veraltete Einträge (älter als 30 Sekunden) aufräumen — gegen UTC.
        self.conn
            .execute(
                "DELETE FROM project_presence WHERE last_seen < datetime('now', '-30 seconds')",
                [],
            )
            .map_err(|e| format!("Präsenz konnte nicht aufgeräumt werden: {e}"))?;
        Ok(())
    }

    /// Aktive Nutzer eines Projekts (Heartbeat innerhalb von `within_secs`).
    pub fn get_active_presence(
        &self,
        project_id: i64,
        within_secs: i64,
    ) -> Result<Vec<MindmapPresence>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT client_id, user_name, node_id, last_seen
                 FROM project_presence
                 WHERE project_id = ?1
                   AND last_seen >= datetime('now', printf('-%d seconds', ?2))
                 ORDER BY last_seen DESC",
            )
            .map_err(|e| format!("Präsenz konnte nicht geladen werden: {e}"))?;
        let rows = stmt
            .query_map(params![project_id, within_secs], |row| {
                Ok(MindmapPresence {
                    client_id: row.get(0)?,
                    user_name: row.get(1)?,
                    node_id: row.get(2)?,
                    last_seen: row.get(3)?,
                })
            })
            .map_err(|e| format!("Präsenz konnte nicht geladen werden: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Präsenz konnte nicht geladen werden: {e}"))?;
        Ok(rows)
    }

    /// Entfernt alle Präsenz-Einträge dieses Clients (beim Beenden/Wechsel).
    pub fn clear_presence(&mut self, client_id: &str) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM project_presence WHERE client_id = ?1",
                params![client_id],
            )
            .map_err(|e| format!("Präsenz konnte nicht entfernt werden: {e}"))?;
        Ok(())
    }

    fn map_note_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
        let d_str: String = row.get(1)?;
        let t_str: String = row.get(2)?;
        let note_date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
        })?;
        let note_time = NaiveTime::parse_from_str(&t_str, "%H:%M:%S")
            .or_else(|_| NaiveTime::parse_from_str(&t_str, "%H:%M"))
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;

        Ok(Note {
            id: row.get(0)?,
            note_date,
            note_time,
            symbol: row.get(3)?,
            content: row.get(4)?,
            author: row.get(5)?,
            code_language: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_fts_search_prefix_umlaut_and_sync() {
        let path = temp_db_path("fts");
        let mut db = NoteDb::open(&path).expect("open db");
        assert!(
            db.fts_available,
            "FTS5 sollte in bundled SQLite verfügbar sein"
        );

        let d = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let id1 = db
            .insert_note(d, t, "📝", "Über das Projekt gesprochen", "tester", "")
            .expect("insert 1");
        let id2 = db
            .insert_note(d, t, "💡", "Fortschritt im Plan", "tester", "")
            .expect("insert 2");

        // Umlaut + Groß-/Kleinschreibung: „über“ findet „Über“.
        let (hits, _) = db.search_notes("über", None).expect("search über");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, id1);

        // Präfix-Suche: „Fort“ findet „Fortschritt“.
        let (hits, _) = db.search_notes("Fort", None).expect("search Fort");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, id2);

        // Mehrere Terme werden mit AND verknüpft.
        let (hits, _) = db.search_notes("Über Projekt", None).expect("search AND");
        assert_eq!(hits.len(), 1);
        let (hits, _) = db
            .search_notes("Über Fortschritt", None)
            .expect("search AND miss");
        assert_eq!(hits.len(), 0);

        // Update synchronisiert den Index: alter Term verschwindet, neuer erscheint.
        db.update_note(id1, d, t, "📝", "Neuer Inhalt ohne Bezug", "", None)
            .expect("update");
        let (hits, _) = db.search_notes("über", None).expect("search after update");
        assert_eq!(hits.len(), 0);
        let (hits, _) = db.search_notes("Neuer", None).expect("search new term");
        assert_eq!(hits.len(), 1);

        // Delete synchronisiert den Index ebenfalls.
        db.delete_note(id2).expect("delete");
        let (hits, _) = db.search_notes("Fort", None).expect("search after delete");
        assert_eq!(hits.len(), 0);

        // Symbolfilter funktioniert im FTS-Pfad.
        let (hits, _) = db.search_notes("Neuer", Some("💡")).expect("search symbol");
        assert_eq!(hits.len(), 0);
        let (hits, _) = db
            .search_notes("Neuer", Some("📝"))
            .expect("search symbol 2");
        assert_eq!(hits.len(), 1);

        // Sonderzeichen der FTS5-Syntax lösen keine Fehler aus.
        let _ = db.search_notes("\" OR NEAR/0", None).expect("syntax-safe");
        let _ = db.search_notes("(((", None).expect("parens-safe");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_notes_on_this_day() {
        let path = temp_db_path("onthisday");
        let mut db = NoteDb::open(&path).expect("open db");
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        db.insert_note(
            NaiveDate::from_ymd_opt(2024, 3, 15).unwrap(),
            t,
            "📝",
            "Vor zwei Jahren",
            "tester",
            "",
        )
        .expect("insert");
        db.insert_note(
            NaiveDate::from_ymd_opt(2025, 3, 15).unwrap(),
            t,
            "📝",
            "Vor einem Jahr",
            "tester",
            "",
        )
        .expect("insert");
        // Anderer Tag und das eigene Jahr sollen nicht erscheinen.
        db.insert_note(
            NaiveDate::from_ymd_opt(2024, 3, 16).unwrap(),
            t,
            "📝",
            "Anderer Tag",
            "tester",
            "",
        )
        .expect("insert");
        db.insert_note(
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            t,
            "📝",
            "Heute",
            "tester",
            "",
        )
        .expect("insert");

        let hits = db.get_notes_on_this_day(3, 15, 2026).expect("query");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].content, "Vor einem Jahr"); // neueste zuerst
        assert_eq!(hits[1].content, "Vor zwei Jahren");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_note_history_revisions_and_restore() {
        let path = temp_db_path("history");
        let mut db = NoteDb::open(&path).expect("open db");
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        let t = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let id = db
            .insert_note(d, t, "📝", "Version 1", "tester", "")
            .expect("insert");

        // Updates erzeugen Revisionen des jeweiligen alten Stands.
        db.update_note(id, d, t, "📝", "Version 2", "", None)
            .expect("update");
        db.update_note(id, d, t, "📝", "Version 3", "", None)
            .expect("update");

        let revs = db.get_note_revisions(id).expect("revisions");
        assert_eq!(revs.len(), 2);
        assert_eq!(revs[0].content, "Version 2"); // neueste zuerst
        assert_eq!(revs[1].content, "Version 1");
        assert_eq!(revs[0].change_type, "update");

        // Restore der ältesten Revision; der Restore selbst wird versioniert.
        let restored = db.restore_note_revision(revs[1].id).expect("restore");
        assert_eq!(restored.content, "Version 1");
        let revs2 = db.get_note_revisions(id).expect("revisions nach restore");
        assert_eq!(revs2.len(), 3);
        assert_eq!(revs2[0].content, "Version 3");

        // Löschen erzeugt eine Delete-Revision; die Notiz ist restorable.
        db.delete_note(id).expect("delete");
        let deleted = db.get_restorable_deletions().expect("deletions");
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].note_id, id);
        assert_eq!(deleted[0].change_type, "delete");

        // Restore einer gelöschten Notiz legt sie mit gleicher ID neu an.
        let restored2 = db
            .restore_note_revision(deleted[0].id)
            .expect("restore deleted");
        assert_eq!(restored2.id, id);
        assert_eq!(restored2.content, "Version 1");
        assert!(db
            .get_restorable_deletions()
            .expect("deletions2")
            .is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_hashtags_cloud_and_filter() {
        let path = temp_db_path("tags");
        let mut db = NoteDb::open(&path).expect("open db");
        let d = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        db.insert_note(
            d,
            t,
            "📝",
            "Arbeit am #Projekt und #Projekt-Update",
            "tester",
            "",
        )
        .expect("insert");
        db.insert_note(d, t, "📝", "Noch ein #projekt Eintrag", "tester", "")
            .expect("insert");
        db.insert_note(d, t, "📝", "Ganz ohne Tag", "tester", "")
            .expect("insert");

        let cloud = db.get_all_hashtags().expect("cloud");
        // #Projekt und #projekt werden case-insensitiv gruppiert.
        assert_eq!(cloud.len(), 2);
        assert_eq!(cloud[0].0.to_lowercase(), "projekt");
        assert_eq!(cloud[0].1, 2);
        assert_eq!(cloud[1].0, "Projekt-Update");
        assert_eq!(cloud[1].1, 1);

        let hits = db.get_notes_with_tag("projekt").expect("tag search");
        assert_eq!(hits.len(), 2);
        let hits = db
            .get_notes_with_tag("Projekt-Update")
            .expect("tag search 2");
        assert_eq!(hits.len(), 1);
        // Ein Tag, den keine Notiz hat, liefert keine Treffer.
        assert!(db
            .get_notes_with_tag("gibtsnicht")
            .expect("tag search 3")
            .is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_notes_linking_to_article() {
        let path = temp_db_path("notebacklinks");
        let mut db = NoteDb::open(&path).expect("open db");
        let d = NaiveDate::from_ymd_opt(2026, 8, 1).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        db.insert_note(
            d,
            t,
            "📝",
            "Siehe [[Rust (Programmiersprache)]] für Details",
            "tester",
            "",
        )
        .expect("insert");
        db.insert_note(d, t, "📝", "Ohne Verweis", "tester", "")
            .expect("insert");

        let hits = db
            .get_notes_linking_to("Rust (Programmiersprache)")
            .expect("backlinks");
        assert_eq!(hits.len(), 1);
        // Case-insensitiv wie bei Artikel-Backlinks.
        let hits = db
            .get_notes_linking_to("rust (programmiersprache)")
            .expect("backlinks case");
        assert_eq!(hits.len(), 1);
        assert!(db
            .get_notes_linking_to("Gibts nicht")
            .expect("backlinks none")
            .is_empty());

        let _ = fs::remove_file(&path);
    }

    fn temp_db_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("mindgrid_test_{name}_{nanos}.db"))
    }

    #[test]
    fn test_crud_and_date_counts() {
        let path = temp_db_path("crud");
        let mut db = NoteDb::open(&path).expect("open db");

        let d1 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t1 = NaiveTime::from_hms_opt(9, 30, 0).unwrap();
        let t2 = NaiveTime::from_hms_opt(14, 15, 0).unwrap();

        let id1 = db
            .insert_note(d1, t1, "📝", "Erste Tagesnotiz", "tester", "")
            .expect("insert 1");
        let _id2 = db
            .insert_note(d1, t2, "💡", "Zweite Idee", "tester", "")
            .expect("insert 2");

        let notes = db.get_notes_for_date(d1, false).expect("get notes");
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].content, "Erste Tagesnotiz");
        assert_eq!(notes[1].symbol, "💡");

        db.update_note(id1, d1, t1, "✅", "Erledigt", "", None)
            .expect("update");
        let updated = db.get_notes_for_date(d1, false).expect("get updated");
        assert_eq!(updated[0].symbol, "✅");
        assert_eq!(updated[0].content, "Erledigt");

        let counts = db.get_all_date_counts().expect("counts");
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].count, 2);

        let hits = db.search_notes("Idee", None).expect("search").0;
        assert_eq!(hits.len(), 1);

        db.delete_note(id1).expect("delete");
        assert_eq!(db.total_note_count().expect("total"), 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_delete_notes_for_date() {
        let path = temp_db_path("delete_day");
        let mut db = NoteDb::open(&path).expect("open db");

        let d1 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

        db.insert_note(d1, t, "📝", "Tag 1, Notiz 1", "tester", "")
            .expect("insert 1");
        db.insert_note(d1, t, "💡", "Tag 1, Notiz 2", "tester", "")
            .expect("insert 2");
        db.insert_note(d2, t, "✅", "Tag 2", "tester", "")
            .expect("insert 3");

        let deleted = db.delete_notes_for_date(d1).expect("delete day");
        assert_eq!(deleted, 2);
        assert_eq!(db.total_note_count().expect("total"), 1);

        let remaining = db.get_notes_for_date(d2, false).expect("get remaining");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].content, "Tag 2");

        let deleted_again = db.delete_notes_for_date(d1).expect("delete again");
        assert_eq!(deleted_again, 0);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_attachments_crud_and_cascade() {
        let path = temp_db_path("attachments");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let note_id = db
            .insert_note(d, t, "📝", "Notiz mit Anhang", "tester", "")
            .expect("insert");

        let img_id = db
            .add_attachment(note_id, "bild.png", AttachmentKind::Image, &[1, 2, 3, 4])
            .expect("add image");
        let _doc_id = db
            .add_attachment(note_id, "bericht.pdf", AttachmentKind::Document, &[9, 9])
            .expect("add doc");

        let attachments = db
            .get_attachments_for_notes(&[note_id])
            .expect("list")
            .into_iter()
            .map(|(_, a)| a)
            .collect::<Vec<_>>();
        assert_eq!(attachments.len(), 2);
        assert_eq!(attachments[0].file_name, "bild.png");
        assert_eq!(attachments[0].kind, AttachmentKind::Image);
        assert_eq!(attachments[1].kind, AttachmentKind::Document);
        assert_eq!(attachments[1].size_bytes, 2);

        let data = db.get_attachment_data(img_id).expect("data");
        assert_eq!(data, vec![1, 2, 3, 4]);

        db.delete_attachment(img_id).expect("delete attachment");
        assert!(db.get_attachment_data(img_id).is_err());
        assert!(db.delete_attachment(img_id).is_err());

        // Deleting the note cascades to remaining attachments
        db.delete_note(note_id).expect("delete note");
        assert!(db
            .get_attachments_for_notes(&[note_id])
            .expect("list")
            .is_empty());

        // Kind detection from file names
        assert_eq!(
            AttachmentKind::from_file_name("FOTO.JPG"),
            AttachmentKind::Image
        );
        assert_eq!(
            AttachmentKind::from_file_name("protokoll.pdf"),
            AttachmentKind::Document
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_code_language_roundtrip_and_migration() {
        let path = temp_db_path("code_language");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let t = NaiveTime::from_hms_opt(11, 0, 0).unwrap();
        let id = db
            .insert_note(d, t, "🐛", "fn main() {}", "tester", "rust")
            .expect("insert");
        let plain_id = db
            .insert_note(d, t, "📝", "Normaler Text", "tester", "")
            .expect("insert plain");

        let notes = db.get_notes_for_date(d, false).expect("notes");
        let rust_note = notes.iter().find(|n| n.id == id).unwrap();
        assert_eq!(rust_note.code_language, "rust");
        let plain_note = notes.iter().find(|n| n.id == plain_id).unwrap();
        assert_eq!(plain_note.code_language, "");

        db.update_note(id, d, t, "🐛", "fn main() {}", "python", None)
            .expect("update");
        let notes = db.get_notes_for_date(d, false).expect("notes");
        assert_eq!(
            notes.iter().find(|n| n.id == id).unwrap().code_language,
            "python"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_migration_adds_code_language_to_old_database() {
        use rusqlite::Connection;

        let path = temp_db_path("migration_old");
        {
            let conn = Connection::open(&path).expect("create old db");
            conn.execute_batch(
                "CREATE TABLE notes (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    note_date TEXT NOT NULL,
                    note_time TEXT NOT NULL,
                    symbol TEXT NOT NULL DEFAULT '📝',
                    content TEXT NOT NULL,
                    author TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                INSERT INTO notes (note_date, note_time, symbol, content, author, created_at, updated_at)
                VALUES ('2026-12-02', '10:00:00', '📝', 'Alte Notiz', 'alt', '2026-12-02 10:00:00', '2026-12-02 10:00:00');",
            )
            .expect("seed old schema");
        }

        let db = NoteDb::open(&path).expect("open migrated db");
        let d = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let notes = db.get_notes_for_date(d, false).expect("notes");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].content, "Alte Notiz");
        assert_eq!(notes[0].code_language, "");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_appointments_crud_and_range() {
        let path = temp_db_path("appointments");
        let mut db = NoteDb::open(&path).expect("open db");

        let d1 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let s1 = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let s2 = NaiveTime::from_hms_opt(14, 30, 0).unwrap();
        let e1 = NaiveTime::from_hms_opt(10, 30, 0).unwrap();

        let id1 = db
            .insert_appointment(d1, s1, Some(e1), "Team-Meeting", "Wöchentlich")
            .expect("insert 1");
        let _id2 = db
            .insert_appointment(d1, s2, None, "Zahnarzt", "")
            .expect("insert 2");
        let id3 = db
            .insert_appointment(d2, s1, None, "Jahresabschluss", "Raum 4")
            .expect("insert 3");

        let day = db.get_appointments_for_date(d1).expect("day");
        assert_eq!(day.len(), 2);
        assert_eq!(day[0].title, "Team-Meeting");
        assert_eq!(day[0].end_time, Some(e1));
        assert_eq!(day[1].end_time, None);

        let range = db
            .get_appointments_between(
                NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
            )
            .expect("range");
        assert_eq!(range.len(), 2);

        db.update_appointment(id1, d2, s2, None, "Verschoben", "Neuer Raum", None)
            .expect("update");
        let moved = db.get_appointments_for_date(d2).expect("moved day");
        assert_eq!(moved.len(), 2);
        assert_eq!(moved[0].title, "Jahresabschluss");
        assert_eq!(moved[1].title, "Verschoben");
        assert_eq!(moved[1].details, "Neuer Raum");

        db.delete_appointment(id3).expect("delete");
        assert!(db.delete_appointment(id3).is_err());
        assert_eq!(db.get_appointments_for_date(d2).expect("after").len(), 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_update_note_moves_date() {
        let path = temp_db_path("update_date");
        let mut db = NoteDb::open(&path).expect("open db");

        let d1 = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

        let id = db
            .insert_note(d1, t, "📝", "Falscher Tag", "tester", "")
            .expect("insert");

        db.update_note(id, d2, t, "📝", "Richtiger Tag", "", None)
            .expect("update");

        assert!(db
            .get_notes_for_date(d1, false)
            .expect("old day")
            .is_empty());
        let moved = db.get_notes_for_date(d2, false).expect("new day");
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].content, "Richtiger Tag");
        assert_eq!(moved[0].note_date, d2);

        let counts = db.get_all_date_counts().expect("counts");
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].date, d2);
        assert_eq!(counts[0].count, 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_multi_client_data_version() {
        let path = temp_db_path("sync");
        let mut client_a = NoteDb::open(&path).expect("client A");
        let mut client_b = NoteDb::open(&path).expect("client B");

        assert!(!client_a.check_external_changes().unwrap());
        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        client_b
            .insert_note(d, t, "🔥", "Von Client B", "pc2", "")
            .expect("insert B");

        assert!(client_a.check_external_changes().unwrap());
        let notes_a = client_a.get_notes_for_date(d, false).unwrap();
        assert_eq!(notes_a.len(), 1);
        assert_eq!(notes_a[0].content, "Von Client B");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_batch_insert_missing_row_errors_and_like_escaping() {
        let path = temp_db_path("batch_and_search");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let t1 = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let t2 = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

        let entries = vec![
            ImportedNote {
                date: d,
                time: t1,
                symbol: "📝".to_string(),
                author: String::new(),
                body: "Fortschritt 100% erreicht".to_string(),
            },
            ImportedNote {
                date: d,
                time: t2,
                symbol: "💡".to_string(),
                author: String::new(),
                body: "Variable foo_bar getestet".to_string(),
            },
            ImportedNote {
                date: d,
                time: t2,
                symbol: "🐛".to_string(),
                author: "eigener Autor".to_string(),
                body: "Normaler Text".to_string(),
            },
        ];

        let inserted = db
            .insert_notes_batch(&entries, "tester")
            .expect("batch insert");
        assert_eq!(inserted, 3);
        assert_eq!(db.total_note_count().unwrap(), 3);

        let (pct_hits, more_pct) = db.search_notes("100%", None).expect("search %");
        assert_eq!(pct_hits.len(), 1);
        assert!(!more_pct);
        assert_eq!(pct_hits[0].content, "Fortschritt 100% erreicht");

        let (underscore_hits, _) = db.search_notes("foo_bar", None).expect("search _");
        assert_eq!(underscore_hits.len(), 1);
        assert_eq!(underscore_hits[0].content, "Variable foo_bar getestet");

        // Deleting or updating a non-existent note returns an error instead of silent success
        assert!(db
            .update_note(999_999, d, t1, "📝", "Fehlt", "", None)
            .is_err());
        assert!(db.delete_note(999_999).is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_update_note_optimistic_lock() {
        let path = temp_db_path("optimistic_lock");
        let mut client_a = NoteDb::open(&path).expect("client A");
        let mut client_b = NoteDb::open(&path).expect("client B");

        let d = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let id = client_a
            .insert_note(d, t, "📝", "Original", "tester", "")
            .expect("insert");

        // Beide Clients lesen dieselbe Version.
        let loaded_a = client_a
            .get_notes_for_date(d, false)
            .expect("load A")
            .remove(0);
        let loaded_b = client_b
            .get_notes_for_date(d, false)
            .expect("load B")
            .remove(0);
        assert_eq!(loaded_a.updated_at, loaded_b.updated_at);

        // Client A speichert erfolgreich, Client B hat noch die alte Version.
        client_a
            .update_note(
                id,
                d,
                t,
                "📝",
                "Änderung von A",
                "",
                Some(&loaded_a.updated_at),
            )
            .expect("update A");

        let err = client_b
            .update_note(
                id,
                d,
                t,
                "📝",
                "Änderung von B",
                "",
                Some(&loaded_b.updated_at),
            )
            .expect_err("stale update must fail");
        assert!(err.contains("anderen Client"), "unexpected error: {err}");

        // Inhalt von A ist nicht überschrieben worden.
        let notes = client_a.get_notes_for_date(d, false).expect("reload");
        assert_eq!(notes[0].content, "Änderung von A");

        // Ohne erwartete Version (bewusste Übernahme) klappt das Update.
        client_b
            .update_note(id, d, t, "📝", "Änderung von B", "", None)
            .expect("forced update");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_articles_crud_search_and_backlinks() {
        let path = temp_db_path("articles");
        let mut db = NoteDb::open(&path).expect("open db");

        // Anlegen, Duplikat-Titel und leerer Titel abweisen
        let id1 = db
            .insert_article("Rust", "Systemsprache. Siehe [[C++]].", "Programmierung")
            .expect("insert article 1");
        assert!(db.insert_article("Rust", "Duplikat", "").is_err());
        assert!(db.insert_article("   ", "Leer", "").is_err());

        let article = db.get_article(id1).expect("get article");
        assert_eq!(article.title, "Rust");
        assert_eq!(article.category, "Programmierung");

        // Titel-Lookup case-insensitiv
        assert!(db.get_article_by_title("rust").unwrap().is_some());
        assert!(db.get_article_by_title("Fehlt").unwrap().is_none());

        // Liste alphabetisch sortiert
        db.insert_article("C++", "Ältere Sprache.", "Programmierung")
            .expect("insert article 2");
        db.insert_article("Ahorn", "Laubbaum.", "Natur")
            .expect("insert article 3");
        let summaries = db.get_article_summaries().expect("summaries");
        assert_eq!(summaries.len(), 3);
        assert_eq!(summaries[0].title, "Ahorn");

        // Volltextsuche; LIKE-Sonderzeichen werden escaped
        assert_eq!(db.search_articles("systemsprache").unwrap().len(), 1);
        assert_eq!(db.search_articles("Natur").unwrap().len(), 1);
        assert!(db.search_articles("%").unwrap().is_empty());
        assert!(db.search_articles("").unwrap().len() >= 3);

        // Backlinks über [[Wikilinks]] (case-insensitiv)
        let id2 = db
            .insert_article(
                "Programmiersprachen",
                "Vergleich mit [[rust]] lohnt sich.",
                "",
            )
            .expect("insert article 4");
        let backlinks = db.get_backlinks("Rust").expect("backlinks");
        assert_eq!(backlinks.len(), 1);
        assert_eq!(backlinks[0].id, id2);

        // Update mit optimistischer Sperre
        let loaded = db.get_article(id1).expect("load");
        db.update_article(
            id1,
            "Rust",
            "Aktualisiert",
            "Prog",
            Some(&loaded.updated_at),
        )
        .expect("update");
        let err = db
            .update_article(id1, "Rust", "Konflikt", "", Some(&loaded.updated_at))
            .expect_err("stale update must fail");
        assert!(err.contains("anderen Client"), "unexpected error: {err}");
        db.update_article(id1, "Rust (Programmiersprache)", "Neu", "", None)
            .expect("forced update");

        // Umbenennen auf vorhandenen Titel wird abgewiesen
        assert!(db
            .update_article(id2, "Rust (Programmiersprache)", "x", "", None)
            .is_err());

        // Löschen
        db.delete_article(id2).expect("delete");
        assert!(db.delete_article(id2).is_err());
        assert!(db
            .get_article_by_title("Programmiersprachen")
            .unwrap()
            .is_none());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_article_title_umlauts_and_case_insensitive_duplicates() {
        let path = temp_db_path("umlauts");
        let mut db = NoteDb::open(&path).expect("open db");

        db.insert_article("Ärger", "Zorn.", "")
            .expect("insert Ärger");

        // Titel-Lookup mit Umlauten unabhängig von Groß-/Kleinschreibung
        assert!(db.get_article_by_title("ärger").unwrap().is_some());
        assert!(db.get_article_by_title("ÄRGER").unwrap().is_some());

        // Duplikatprüfung über Umlaut-/Groß-/Kleinschreibvarianten (UNIQUE ist
        // BINARY und würde diese allein NICHT abweisen)
        assert!(db.insert_article("ärger", "Duplikat", "").is_err());
        assert!(db.insert_article("ÄRGER", "Duplikat", "").is_err());

        // Umbenennen auf case-variante Form eines anderen Titels wird abgewiesen
        let id_other = db.insert_article("Test", "x", "").expect("insert Test");
        assert!(db
            .update_article(id_other, "ärger", "Duplikat", "", None)
            .is_err());

        // Backlinks über Umlaute hinweg case-insensitiv
        db.insert_article("Meta", "Siehe [[ärger]] und [[ÄRGER]].", "")
            .expect("insert Meta");
        let backlinks = db.get_backlinks("Ärger").expect("backlinks");
        assert_eq!(backlinks.len(), 1);

        // Sortierung case-insensitiv per lower_de(): „Rust" sortiert unter „R",
        // nicht hinter „Z". (Volle deutsche Collation ä-a wäre nur per ICU.)
        db.insert_article("Rust", "Systemsprache.", "")
            .expect("insert Rust");
        db.insert_article("alpha", "Erster.", "")
            .expect("insert alpha");
        let summaries = db.get_article_summaries().expect("summaries");
        assert_eq!(summaries[0].title, "alpha");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_invalid_dates_return_errors() {
        let path = temp_db_path("invalid_dates");
        let db = NoteDb::open(&path).expect("open db");

        // Zeile mit ungültigem Datum direkt per SQL einschleusen
        db.conn
            .execute(
                "INSERT INTO notes (note_date, note_time, symbol, content, author, created_at, updated_at)
                 VALUES ('31.02.2026', '25:99', '📝', 'Kaputt', 'tester', 'x', 'x')",
                [],
            )
            .expect("seed invalid row");

        // Keine stille Ersetzung durch „heute"/„00:00:00" mehr, sondern Fehler
        assert!(db.get_all_notes().is_err());
        assert!(db.get_all_date_counts().is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_get_attachments_for_notes_batch() {
        let path = temp_db_path("attachments_batch");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let note_a = db
            .insert_note(d, t, "📝", "Notiz A", "tester", "")
            .expect("insert A");
        let note_b = db
            .insert_note(d, t, "💡", "Notiz B", "tester", "")
            .expect("insert B");

        db.add_attachment(note_a, "a1.png", AttachmentKind::Image, &[1])
            .expect("att A1");
        db.add_attachment(note_a, "a2.pdf", AttachmentKind::Document, &[2, 2])
            .expect("att A2");
        db.add_attachment(note_b, "b1.txt", AttachmentKind::Document, &[3])
            .expect("att B1");

        // Doppelte IDs werden dedupliziert, ungültige/leere gefiltert.
        let pairs = db
            .get_attachments_for_notes(&[note_a, note_b, note_a, 0, -1])
            .expect("batch");
        assert_eq!(
            pairs.len(),
            3,
            "duplicates and invalid ids must be filtered"
        );
        assert_eq!(pairs[0].0, note_a);
        assert_eq!(pairs[0].1.file_name, "a1.png");
        assert_eq!(pairs[0].1.kind, AttachmentKind::Image);
        assert_eq!(pairs[1].0, note_a);
        assert_eq!(pairs[1].1.file_name, "a2.pdf");
        assert_eq!(pairs[1].1.size_bytes, 2);
        assert_eq!(pairs[2].0, note_b);
        assert_eq!(pairs[2].1.file_name, "b1.txt");

        // Unbekannte IDs liefern schlicht keine Paare.
        assert!(db
            .get_attachments_for_notes(&[999_999])
            .expect("batch unknown")
            .is_empty());
        assert!(db.get_attachments_for_notes(&[]).expect("empty").is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_title_lower_unique_index_enforced() {
        let path = temp_db_path("title_unique");
        let mut db = NoteDb::open(&path).expect("open db");

        db.insert_article("Rust", "Erster.", "").expect("insert");
        // App-Level-Check (case-insensitive) greift weiterhin:
        assert!(db.insert_article("rust", "Duplikat", "").is_err());

        // DB-seitige Garantie: direkter INSERT unter Umgehung des App-Checks
        // scheitert am UNIQUE-Index auf title_lower.
        let direct = db.conn.execute(
            "INSERT INTO articles (title, title_lower, content, category, created_at, updated_at)
             VALUES ('RUST', lower_de('RUST'), 'Direkt', '', 'x', 'x')",
            [],
        );
        assert!(
            direct.is_err(),
            "UNIQUE index on title_lower must reject this"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_title_lower_migration_resolves_duplicates() {
        use rusqlite::Connection;

        let path = temp_db_path("title_migration");
        {
            let conn = Connection::open(&path).expect("create old db");
            conn.execute_batch(
                "CREATE TABLE articles (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL UNIQUE,
                    content TEXT NOT NULL DEFAULT '',
                    category TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                INSERT INTO articles (title, content, category, created_at, updated_at)
                VALUES ('Rust', 'a', '', 'x', 'x'),
                       ('RUST', 'b', '', 'x', 'x');",
            )
            .expect("seed old schema");
        }

        let mut db = NoteDb::open(&path).expect("open migrated db");
        // Case-Duplikat wurde vor dem Index mit Suffix „ (2)" aufgelöst.
        let renamed = db.get_article_by_title("RUST (2)").expect("lookup");
        assert!(renamed.is_some(), "duplicate must be renamed with suffix");
        assert_eq!(renamed.as_ref().unwrap().title, "RUST (2)");
        assert!(db.get_article_by_title("Rust").unwrap().is_some());

        // UNIQUE-Index erzwingt Eindeutigkeit auch über Umlaut-/Schreibvarianten.
        assert!(db.insert_article("rUsT", "Duplikat", "").is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_now_str_format_is_uniform() {
        let path = temp_db_path("now_str_format");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let t = NaiveTime::from_hms_opt(8, 15, 0).unwrap();

        let note_id = db
            .insert_note(d, t, "📝", "Format-Test", "tester", "")
            .expect("insert note");
        db.insert_appointment(d, t, None, "Termin", "")
            .expect("insert appointment");
        db.add_attachment(note_id, "a.txt", AttachmentKind::Document, &[1])
            .expect("add attachment");
        db.insert_article("Formatartikel", "Inhalt", "")
            .expect("insert article");

        let mut stamps: Vec<String> = Vec::new();
        let notes = db.get_notes_for_date(d, false).expect("notes");
        stamps.push(notes[0].created_at.clone());
        stamps.push(notes[0].updated_at.clone());

        let appts = db.get_appointments_for_date(d).expect("appointments");
        stamps.push(appts[0].created_at.clone());
        stamps.push(appts[0].updated_at.clone());

        let attachments = db
            .get_attachments_for_notes(&[note_id])
            .expect("attachments")
            .into_iter()
            .map(|(_, a)| a)
            .collect::<Vec<_>>();
        stamps.push(attachments[0].created_at.clone());

        let article = db.get_article_by_title("Formatartikel").unwrap().unwrap();
        stamps.push(article.created_at.clone());
        stamps.push(article.updated_at.clone());

        for stamp in &stamps {
            chrono::NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M:%S%.6f")
                .unwrap_or_else(|e| panic!("Zeitstempel nicht im %.6f-Format: '{stamp}' ({e})"));
        }

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_reminders_due_and_marking() {
        let path = temp_db_path("reminders");
        let mut db = NoteDb::open(&path).expect("open db");

        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let t = NaiveTime::from_hms_opt(8, 15, 0).unwrap();
        let note_id = db
            .insert_note(d, t, "📝", "Erinnerungs-Test", "tester", "")
            .expect("insert note");

        // Anfangs keine Erinnerung.
        assert_eq!(db.get_reminder(note_id).expect("get"), None);
        assert!(db
            .get_due_reminders("2099-01-01 00:00")
            .expect("due")
            .is_empty());

        // Erinnerung setzen und abrufen.
        db.set_reminder(note_id, Some("2026-12-06 09:30"))
            .expect("set");
        assert_eq!(
            db.get_reminder(note_id).expect("get"),
            Some("2026-12-06 09:30".to_string())
        );

        // Vor Fälligkeit: nichts fällig.
        assert!(db
            .get_due_reminders("2026-12-06 09:29")
            .expect("due")
            .is_empty());

        // Bei Fälligkeit: genau diese Notiz.
        let due = db.get_due_reminders("2026-12-06 09:30").expect("due");
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].0.id, note_id);
        assert_eq!(due[0].1, "2026-12-06 09:30");

        // Nach Markierung nicht mehr fällig (kein Doppel-Toast).
        db.mark_reminded(note_id, "2026-12-06 09:30").expect("mark");
        assert!(db
            .get_due_reminders("2026-12-06 09:31")
            .expect("due")
            .is_empty());

        // Verschieben in die Zukunft re-armed die Erinnerung (reminded_at wird zurückgesetzt).
        db.set_reminder(note_id, Some("2026-12-07 10:00"))
            .expect("re-set");
        assert!(db
            .get_due_reminders("2026-12-06 23:59")
            .expect("due")
            .is_empty());
        assert_eq!(
            db.get_due_reminders("2026-12-07 10:00").expect("due").len(),
            1
        );

        // Ungültiges Format wird abgelehnt.
        assert!(db.set_reminder(note_id, Some("06.12.2026 10:00")).is_err());

        // Entfernen löscht die Erinnerung.
        db.set_reminder(note_id, None).expect("clear");
        assert_eq!(db.get_reminder(note_id).expect("get"), None);
        assert!(db
            .get_due_reminders("2099-01-01 00:00")
            .expect("due")
            .is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_knowledge_graph_data() {
        let path = temp_db_path("graph_data");
        let mut db = NoteDb::open(&path).expect("open db");

        db.insert_article("Rust", "Siehe [[Ownership]]", "")
            .expect("article 1");
        db.insert_article("Ownership", "Gehört zu [[Rust]]", "")
            .expect("article 2");

        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let t = NaiveTime::from_hms_opt(8, 15, 0).unwrap();
        db.insert_note(d, t, "📝", "Lernt [[Rust]]", "tester", "")
            .expect("note with link");
        db.insert_note(d, t, "📝", "Ganz ohne Verweis", "tester", "")
            .expect("note without link");

        let (articles, notes) = db.get_knowledge_graph_data().expect("graph data");
        assert_eq!(articles.len(), 2);
        assert_eq!(articles[0].1, "Ownership"); // alphabetisch (lower_de)
                                                // Nur die Notiz mit [[[...] wird geliefert.
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].2, "Lernt [[Rust]]");
        assert_eq!(notes[0].1, d);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_sync_merge_last_writer_wins() {
        let path_a = temp_db_path("sync_a");
        let path_b = temp_db_path("sync_b");
        let mut db_a = NoteDb::open(&path_a).expect("open a");
        let db_b = NoteDb::open(&path_b).expect("open b");

        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let t = NaiveTime::from_hms_opt(8, 15, 0).unwrap();
        let id = db_a
            .insert_note(d, t, "📝", "Version 1", "tester", "")
            .expect("insert");

        // Export von A → Merge in B fügt die Notiz mit Original-ID ein.
        let snapshot1 = db_a.get_all_notes_for_sync().expect("export");
        assert_eq!(snapshot1.len(), 1);
        assert!(db_b.merge_sync_note(&snapshot1[0]).expect("merge"));
        let in_b = db_b.get_note(id).expect("get").expect("exists");
        assert_eq!(in_b.content, "Version 1");

        // Idempotenz: gleicher Stand ändert nichts.
        assert!(!db_b.merge_sync_note(&snapshot1[0]).expect("merge"));

        // Neuere Version in A → Merge aktualisiert B.
        // Kurze Pause, damit updated_at (Millisekunden-Auflösung) sicher
        // jünger ist als beim Insert.
        std::thread::sleep(std::time::Duration::from_millis(5));
        db_a.update_note(id, d, t, "📝", "Version 2", "", None)
            .expect("update");
        let snapshot2 = db_a.get_all_notes_for_sync().expect("export");
        assert!(db_b.merge_sync_note(&snapshot2[0]).expect("merge"));
        let in_b2 = db_b.get_note(id).expect("get").expect("exists");
        assert_eq!(in_b2.content, "Version 2");

        // Älterer Stand überschreibt nicht (last-writer-wins).
        assert!(!db_b.merge_sync_note(&snapshot1[0]).expect("merge"));
        let in_b3 = db_b.get_note(id).expect("get").expect("exists");
        assert_eq!(in_b3.content, "Version 2");

        let _ = fs::remove_file(&path_a);
        let _ = fs::remove_file(&path_b);
    }

    #[test]
    fn test_sync_tombstones_propagate_deletes_and_prevent_resurrection() {
        let path_a = temp_db_path("tomb_a");
        let path_b = temp_db_path("tomb_b");
        let mut db_a = NoteDb::open(&path_a).expect("open a");
        let db_b = NoteDb::open(&path_b).expect("open b");

        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let t = NaiveTime::from_hms_opt(8, 15, 0).unwrap();
        let id = db_a
            .insert_note(d, t, "📝", "flüchtig", "tester", "")
            .expect("insert");

        // Stand von A nach B syncen.
        let snapshot = db_a.get_all_notes_for_sync().expect("export");
        let outcome = db_b.merge_sync_batch(&snapshot, &[]).expect("batch merge");
        assert_eq!(outcome.merged, 1);
        assert!(outcome.errors.is_empty());
        assert!(db_b.get_note(id).expect("get").is_some());

        // A löscht die Notiz → Tombstone entsteht.
        db_a.delete_note(id).expect("delete");
        let tombstones = db_a.get_sync_tombstones().expect("tombstones");
        assert_eq!(tombstones.len(), 1);
        assert_eq!(tombstones[0].note_id, id);

        // B übernimmt die Löschung per Batch-Merge.
        let outcome = db_b
            .merge_sync_batch(&[], &tombstones)
            .expect("tombstone merge");
        assert_eq!(outcome.deleted, 1);
        assert!(db_b.get_note(id).expect("get").is_none());

        // Resurrection-Schutz: B schickt seinen alten Stand (von vor der
        // Löschung) an A — A darf die Notiz NICHT wieder einfügen.
        let outcome = db_a
            .merge_sync_batch(&snapshot, &[])
            .expect("resurrection attempt");
        assert_eq!(outcome.merged, 0);
        assert!(db_a.get_note(id).expect("get").is_none());

        // Umgekehrt: Ein NEUERER Stand als die Löschung gewinnt (LWW) und
        // räumt den Tombstone ab.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let mut newer = snapshot[0].clone();
        newer.updated_at = NoteDb::now_str();
        newer.content = "neuere Version".to_string();
        assert!(db_a.merge_sync_note(&newer).expect("newer merge"));
        assert_eq!(
            db_a.get_note(id).expect("get").expect("exists").content,
            "neuere Version"
        );
        assert!(db_a.get_sync_tombstones().expect("tombstones").is_empty());

        let _ = fs::remove_file(&path_a);
        let _ = fs::remove_file(&path_b);
    }

    #[test]
    fn test_ki_messages_roundtrip_and_clear() {
        let path = temp_db_path("ki_messages");
        let db = NoteDb::open(&path).expect("open db");

        assert!(db.get_ki_messages().expect("load").is_empty());

        db.add_ki_message("user", "Hallo KI").expect("add user");
        db.add_ki_message("assistant", "Hallo Mensch!")
            .expect("add assistant");

        let msgs = db.get_ki_messages().expect("load");
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "user");
        assert_eq!(msgs[0].content, "Hallo KI");
        assert_eq!(msgs[1].role, "assistant");
        assert!(msgs[0].id < msgs[1].id, "Reihenfolge muss stabil sein");

        db.clear_ki_messages().expect("clear");
        assert!(db.get_ki_messages().expect("load").is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_projects_mindmap_and_presence() {
        let path = temp_db_path("mindmap");
        let mut db = NoteDb::open(&path).expect("open db");

        // Projekt mit Wurzelknoten anlegen
        let project_id = db
            .insert_project("Projekt A", "Beschreibung", "tester", "Projekt A")
            .expect("insert project");
        let nodes = db.get_nodes_for_project(project_id).expect("nodes");
        assert_eq!(nodes.len(), 1, "Wurzelknoten erwartet");
        let root = &nodes[0];
        assert_eq!(root.parent_id, None);
        assert_eq!(root.text, "Projekt A");
        assert_eq!(root.created_by, "tester");

        // Leerer Projektname abweisen
        assert!(db.insert_project("   ", "", "tester", "x").is_err());

        // Kindknoten anlegen, Text mit optimistischer Sperre ändern
        let child_id = db
            .insert_node(
                project_id,
                Some(root.id),
                "Kind",
                "#059669",
                10.0,
                20.0,
                "user2",
            )
            .expect("insert node");
        let child = &db.get_nodes_for_project(project_id).unwrap()[1];
        assert_eq!(child.parent_id, Some(root.id));
        assert_eq!(child.color, "#059669");

        let stale = child.updated_at.clone();
        db.update_node(child_id, "Umbenannt", "#059669", Some(&stale))
            .expect("update with lock");
        // Erneuter Versuch mit altem Zeitstempel → Konflikt
        assert!(db
            .update_node(child_id, "Nochmal", "", Some(&stale))
            .is_err());

        // Position speichern
        db.update_node_position(child_id, -5.5, 42.25)
            .expect("position");
        let nodes = db.get_nodes_for_project(project_id).unwrap();
        let child = nodes.iter().find(|n| n.id == child_id).unwrap();
        assert!((child.pos_x - (-5.5)).abs() < f64::EPSILON);
        assert!((child.pos_y - 42.25).abs() < f64::EPSILON);

        // Kindknoten löschen (kein Kaskadeneffekt auf andere Knoten)
        assert_eq!(db.delete_node(child_id).unwrap(), 1);
        let nodes = db.get_nodes_for_project(project_id).unwrap();
        assert_eq!(nodes.len(), 1);

        // Präsenz: Heartbeat setzen, aktive Nutzer lesen, aufräumen
        db.heartbeat_presence(project_id, "client-1", "anna@PC1", Some(root.id))
            .expect("heartbeat");
        db.heartbeat_presence(project_id, "client-2", "ben@PC2", None)
            .expect("heartbeat");
        // Gleichzeitiger Upsert überschreibt (kein Constraint-Fehler)
        db.heartbeat_presence(project_id, "client-1", "anna@PC1", None)
            .expect("heartbeat upsert");
        let active = db.get_active_presence(project_id, 15).expect("presence");
        assert_eq!(active.len(), 2);
        assert!(db.clear_presence("client-1").is_ok());
        let active = db.get_active_presence(project_id, 15).expect("presence");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].client_id, "client-2");

        // Projekt-Update mit Sperre + Löschen (kaskadiert Knoten & Präsenz)
        let projects = db.get_projects().expect("projects");
        assert_eq!(projects.len(), 1);
        let stamp = projects[0].updated_at.clone();
        db.update_project(project_id, "Projekt A (neu)", "", Some(&stamp))
            .expect("update project");
        assert!(db
            .update_project(project_id, "Nochmal", "", Some(&stamp))
            .is_err());
        assert_eq!(db.delete_project(project_id).unwrap(), 1);
        assert!(db.get_nodes_for_project(project_id).unwrap().is_empty());
        assert!(db.get_active_presence(project_id, 15).unwrap().is_empty());

        let _ = fs::remove_file(&path);
    }
}
