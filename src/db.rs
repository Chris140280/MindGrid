use chrono::{Local, NaiveDate, NaiveTime};
use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;

use crate::markdown::ImportedNote;
use crate::models::{Appointment, Article, ArticleSummary, Attachment, AttachmentKind, DaySummary, Note};

pub struct NoteDb {
    conn: Connection,
    last_data_version: i64,
}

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
             PRAGMA journal_mode = DELETE;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| format!("SQLite PRAGMA-Konfiguration fehlgeschlagen: {e}"))?;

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
            CREATE INDEX IF NOT EXISTS idx_article_attachments_article ON article_attachments(article_id);",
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
            conn.execute_batch("ALTER TABLE notes ADD COLUMN code_language TEXT NOT NULL DEFAULT '';")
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

        let data_version = Self::query_data_version(&conn).unwrap_or(0);

        Ok(Self {
            conn,
            last_data_version: data_version,
        })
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
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let date_str = date.format("%Y-%m-%d").to_string();
        let time_str = time.format("%H:%M:%S").to_string();

        self.conn
            .execute(
                "INSERT INTO notes (note_date, note_time, symbol, content, author, code_language, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![date_str, time_str, symbol, content, author, code_language, now_str, now_str],
            )
            .map_err(|e| format!("Notiz konnte nicht gespeichert werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(self.conn.last_insert_rowid())
    }

    pub fn insert_notes_batch(
        &mut self,
        entries: &[ImportedNote],
        author: &str,
    ) -> Result<usize, String> {
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| format!("Import-Transaktion konnte nicht gestartet werden: {e}"))?;

        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO notes (note_date, note_time, symbol, content, author, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )
                .map_err(|e| format!("Import-Statement konnte nicht vorbereitet werden: {e}"))?;

            for (date, time, symbol, content) in entries {
                let date_str = date.format("%Y-%m-%d").to_string();
                let time_str = time.format("%H:%M:%S").to_string();
                stmt.execute(params![
                    date_str,
                    time_str,
                    symbol,
                    content,
                    author,
                    now_str,
                    now_str
                ])
                .map_err(|e| format!("Notiz konnte nicht importiert werden: {e}"))?;
            }
        }

        tx.commit()
            .map_err(|e| format!("Import-Transaktion konnte nicht abgeschlossen werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(entries.len())
    }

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
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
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

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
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

    pub fn delete_note(&mut self, id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])
            .map_err(|e| format!("Notiz konnte nicht gelöscht werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            return Err("Notiz wurde bereits von einem anderen Client gelöscht.".into());
        }
        Ok(())
    }

    pub fn delete_notes_for_date(&mut self, date: NaiveDate) -> Result<usize, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        let deleted = self
            .conn
            .execute("DELETE FROM notes WHERE note_date = ?1", params![date_str])
            .map_err(|e| format!("Notizen des Tages konnten nicht gelöscht werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(deleted)
    }

    pub fn get_notes_for_date(
        &self,
        date: NaiveDate,
        newest_first: bool,
    ) -> Result<Vec<Note>, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        let order = if newest_first { "DESC" } else { "ASC" };
        let sql = format!(
            "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
             FROM notes WHERE note_date = ?1 ORDER BY note_time {order}, id {order}"
        );

        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("Abfrage-Vorbereitung fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![date_str], Self::map_note_row)
            .map_err(|e| format!("Notizen konnten nicht geladen werden: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        Ok(result)
    }

    pub fn get_all_date_counts(&self) -> Result<Vec<DaySummary>, String> {
        let mut stmt = self
            .conn
            .prepare(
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
        for r in rows {
            let (d_str, cnt) = r.map_err(|e| format!("Zeilenfehler: {e}"))?;
            let date = NaiveDate::parse_from_str(&d_str, "%Y-%m-%d").map_err(|e| {
                format!("Ungültiges Datum in der Datenbank: '{d_str}' ({e})")
            })?;
            result.push(DaySummary {
                date,
                count: cnt.max(0) as usize,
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
        let pattern = Self::escape_like_pattern(trimmed_query);
        let mut sql = String::from(
            "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
             FROM notes WHERE 1=1",
        );
        if has_query {
            sql.push_str(
                " AND (content LIKE ?1 ESCAPE '\\' OR note_date LIKE ?1 ESCAPE '\\' OR author LIKE ?1 ESCAPE '\\')",
            );
        }
        if symbol_filter.is_some() {
            if has_query {
                sql.push_str(" AND symbol = ?2");
            } else {
                sql.push_str(" AND symbol = ?1");
            }
        }
        sql.push_str(&format!(
            " ORDER BY note_date DESC, note_time DESC LIMIT {}",
            SEARCH_LIMIT + 1
        ));

        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("Suche fehlgeschlagen: {e}"))?;

        let rows = match (has_query, symbol_filter) {
            (true, Some(sym)) => stmt.query_map(params![pattern, sym], Self::map_note_row),
            (true, None) => stmt.query_map(params![pattern], Self::map_note_row),
            (false, Some(sym)) => stmt.query_map(params![sym], Self::map_note_row),
            (false, None) => stmt.query_map([], Self::map_note_row),
        }
        .map_err(|e| format!("Suchausführung fehlgeschlagen: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        let has_more = result.len() as i64 > SEARCH_LIMIT;
        result.truncate(SEARCH_LIMIT as usize);
        Ok((result, has_more))
    }

    pub fn get_all_notes(&self) -> Result<Vec<Note>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, note_date, note_time, symbol, content, author, code_language, created_at, updated_at
                 FROM notes ORDER BY note_date ASC, note_time ASC, id ASC",
            )
            .map_err(|e| format!("Export-Abfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map([], Self::map_note_row)
            .map_err(|e| format!("Export-Laden fehlgeschlagen: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        Ok(result)
    }

    pub fn total_note_count(&self) -> Result<usize, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))
            .map_err(|e| format!("Zählung fehlgeschlagen: {e}"))?;
        Ok(count.max(0) as usize)
    }

    pub fn insert_appointment(
        &mut self,
        date: NaiveDate,
        start_time: NaiveTime,
        end_time: Option<NaiveTime>,
        title: &str,
        details: &str,
    ) -> Result<i64, String> {
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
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

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(self.conn.last_insert_rowid())
    }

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
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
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

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            let exists = self
                .conn
                .query_row("SELECT 1 FROM appointments WHERE id = ?1", params![id], |_| Ok(()))
                .is_ok();
            return Err(Self::update_conflict_error(exists, "Termin"));
        }
        Ok(())
    }

    /// Liest das Datum einer Notiz per ID (für still gesicherte Updates beim Beenden).
    pub fn get_note_date(&self, id: i64) -> Option<NaiveDate> {
        let date_str: String = self
            .conn
            .query_row(
                "SELECT note_date FROM notes WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .ok()?;
        NaiveDate::parse_from_str(&date_str, "%Y-%m-%d").ok()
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
        Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string()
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
            return Err(format!("Es gibt bereits einen Artikel mit dem Titel „{title}“."));
        }
        let now_str = Self::now_str();
        self.conn
            .execute(
                "INSERT INTO articles (title, content, category, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![title, content, category.trim(), now_str, now_str],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    format!("Es gibt bereits einen Artikel mit dem Titel „{title}“.")
                } else {
                    format!("Artikel konnte nicht erstellt werden: {e}")
                }
            })?;
        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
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
            return Err(format!("Es gibt bereits einen Artikel mit dem Titel „{title}“."));
        }
        let now_str = Self::now_str();
        let affected = self
            .conn
            .execute(
                "UPDATE articles SET title = ?1, content = ?2, category = ?3, updated_at = ?4
                 WHERE id = ?5 AND (?6 IS NULL OR updated_at = ?6)",
                params![title, content, category.trim(), now_str, id, expected_updated_at],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    format!("Es gibt bereits einen Artikel mit dem Titel „{title}“.")
                } else {
                    format!("Artikel konnte nicht aktualisiert werden: {e}")
                }
            })?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            let exists = self
                .conn
                .query_row("SELECT 1 FROM articles WHERE id = ?1", params![id], |_| Ok(()))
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
        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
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
            .prepare(
                "SELECT id, title, category, updated_at
                 FROM articles ORDER BY lower_de(title)",
            )
            .map_err(|e| format!("Artikel-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map([], Self::map_article_summary_row)
            .map_err(|e| format!("Artikel konnten nicht geladen werden: {e}"))?;
        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))?);
        }
        Ok(result)
    }

    /// Volltextsuche über Titel, Kategorie und Inhalt.
    pub fn search_articles(&self, query: &str) -> Result<Vec<ArticleSummary>, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.get_article_summaries();
        }
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, category, updated_at
                 FROM articles
                 WHERE title LIKE ?1 ESCAPE '\\'
                    OR category LIKE ?1 ESCAPE '\\'
                    OR content LIKE ?1 ESCAPE '\\'
                 ORDER BY title COLLATE NOCASE",
            )
            .map_err(|e| format!("Artikel-Suche fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_article_summary_row)
            .map_err(|e| format!("Artikel-Suche fehlgeschlagen: {e}"))?;
        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))?);
        }
        Ok(result)
    }

    /// Artikel, die `[[title]]` verlinken (Backlinks); case-insensitiv per lower_de().
    pub fn get_backlinks(&self, title: &str) -> Result<Vec<ArticleSummary>, String> {
        let pattern = format!("[[{}]]", title.trim());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, category, updated_at
                 FROM articles
                 WHERE instr(lower_de(content), lower_de(?1)) > 0
                 ORDER BY lower_de(title)",
            )
            .map_err(|e| format!("Backlink-Abfrage fehlgeschlagen: {e}"))?;
        let rows = stmt
            .query_map(params![pattern], Self::map_article_summary_row)
            .map_err(|e| format!("Backlink-Abfrage fehlgeschlagen: {e}"))?;
        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Artikel-Zeile konnte nicht gelesen werden: {e}"))?);
        }
        Ok(result)
    }

    pub fn delete_appointment(&mut self, id: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute("DELETE FROM appointments WHERE id = ?1", params![id])
            .map_err(|e| format!("Termin konnte nicht gelöscht werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            return Err("Termin wurde bereits von einem anderen Client gelöscht.".into());
        }
        Ok(())
    }

    pub fn get_appointments_for_date(&self, date: NaiveDate) -> Result<Vec<Appointment>, String> {
        let date_str = date.format("%Y-%m-%d").to_string();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, appt_date, start_time, end_time, title, details, created_at, updated_at
                 FROM appointments WHERE appt_date = ?1 ORDER BY start_time ASC, id ASC",
            )
            .map_err(|e| format!("Termin-Abfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![date_str], Self::map_appointment_row)
            .map_err(|e| format!("Termine konnten nicht geladen werden: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        Ok(result)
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
            .prepare(
                "SELECT id, appt_date, start_time, end_time, title, details, created_at, updated_at
                 FROM appointments WHERE appt_date BETWEEN ?1 AND ?2
                 ORDER BY appt_date ASC, start_time ASC, id ASC",
            )
            .map_err(|e| format!("Termin-Bereichsabfrage fehlgeschlagen: {e}"))?;

        let rows = stmt
            .query_map(params![start_str, end_str], Self::map_appointment_row)
            .map_err(|e| format!("Termine konnten nicht geladen werden: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        Ok(result)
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
                rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
            })?;
        let end_time = e_str
            .and_then(|t| {
                NaiveTime::parse_from_str(&t, "%H:%M:%S")
                    .or_else(|_| NaiveTime::parse_from_str(&t, "%H:%M"))
                    .ok()
            });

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
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        self.conn
            .execute(
                "INSERT INTO attachments (note_id, file_name, kind, data, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![note_id, file_name, kind.as_str(), data, data.len() as i64, now_str],
            )
            .map_err(|e| format!("Anhang konnte nicht gespeichert werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_attachments_for_note(&self, note_id: i64) -> Result<Vec<Attachment>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, file_name, kind, size_bytes, created_at
                 FROM attachments WHERE note_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| format!("Anhänge konnten nicht geladen werden: {e}"))?;

        let rows = stmt
            .query_map(params![note_id], Self::map_attachment_row)
            .map_err(|e| format!("Anhänge Abfrage fehlgeschlagen: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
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
            .execute("DELETE FROM attachments WHERE id = ?1", params![attachment_id])
            .map_err(|e| format!("Anhang konnte nicht gelöscht werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            return Err("Anhang wurde bereits gelöscht und existiert nicht mehr.".into());
        }
        Ok(())
    }

    fn map_attachment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Attachment> {
        let kind_str: String = row.get(2)?;
        Ok(Attachment {
            id: row.get(0)?,
            file_name: row.get(1)?,
            kind: AttachmentKind::from_str(&kind_str),
            size_bytes: row.get(3)?,
            created_at: row.get(4)?,
        })
    }

    pub fn add_article_attachment(
        &mut self,
        article_id: i64,
        file_name: &str,
        kind: AttachmentKind,
        data: &[u8],
    ) -> Result<i64, String> {
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        self.conn
            .execute(
                "INSERT INTO article_attachments (article_id, file_name, kind, data, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![article_id, file_name, kind.as_str(), data, data.len() as i64, now_str],
            )
            .map_err(|e| format!("Anhang konnte nicht gespeichert werden: {e}"))?;

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_attachments_for_article(&self, article_id: i64) -> Result<Vec<Attachment>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, file_name, kind, size_bytes, created_at
                 FROM article_attachments WHERE article_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| format!("Anhänge konnten nicht geladen werden: {e}"))?;

        let rows = stmt
            .query_map(params![article_id], Self::map_attachment_row)
            .map_err(|e| format!("Anhänge Abfrage fehlgeschlagen: {e}"))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(|e| format!("Zeilenfehler: {e}"))?);
        }
        Ok(result)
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

        self.last_data_version = Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        if affected == 0 {
            return Err("Anhang wurde bereits gelöscht und existiert nicht mehr.".into());
        }
        Ok(())
    }

    /// Entfernt Artikel-Anhänge, die im Artikelinhalt nicht mehr referenziert
    /// werden (z. B. nach dem Löschen einer Einfügung im Editor).
    pub fn delete_unreferenced_article_attachments(
        &mut self,
        article_id: i64,
        keep_ids: &[i64],
    ) -> Result<usize, String> {
        let placeholders = keep_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 2))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = if keep_ids.is_empty() {
            "DELETE FROM article_attachments WHERE article_id = ?1".to_string()
        } else {
            format!(
                "DELETE FROM article_attachments
                 WHERE article_id = ?1 AND id NOT IN ({placeholders})"
            )
        };
        let mut param_refs: Vec<&dyn rusqlite::ToSql> = vec![&article_id];
        for id in keep_ids {
            param_refs.push(id);
        }
        let affected = self
            .conn
            .execute(&sql, param_refs.as_slice())
            .map_err(|e| format!("Bereinigung der Anhänge fehlgeschlagen: {e}"))?;
        if affected > 0 {
            self.last_data_version =
                Self::query_data_version(&self.conn).unwrap_or(self.last_data_version);
        }
        Ok(affected)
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
                rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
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

        db.update_note(id1, d1, t1, "✅", "Erledigt", "", None).expect("update");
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

        let attachments = db.get_attachments_for_note(note_id).expect("list");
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
        assert!(db.get_attachments_for_note(note_id).expect("list").is_empty());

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

        db.update_note(id, d2, t, "📝", "Richtiger Tag", "", None).expect("update");

        assert!(db.get_notes_for_date(d1, false).expect("old day").is_empty());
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
            (d, t1, "📝".to_string(), "Fortschritt 100% erreicht".to_string()),
            (d, t2, "💡".to_string(), "Variable foo_bar getestet".to_string()),
            (d, t2, "🐛".to_string(), "Normaler Text".to_string()),
        ];

        let inserted = db.insert_notes_batch(&entries, "tester").expect("batch insert");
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
            .insert_article(
                "Rust",
                "Systemsprache. Siehe [[C++]].",
                "Programmierung",
            )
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
            .insert_article("Programmiersprachen", "Vergleich mit [[rust]] lohnt sich.", "")
            .expect("insert article 4");
        let backlinks = db.get_backlinks("Rust").expect("backlinks");
        assert_eq!(backlinks.len(), 1);
        assert_eq!(backlinks[0].id, id2);

        // Update mit optimistischer Sperre
        let loaded = db.get_article(id1).expect("load");
        db.update_article(id1, "Rust", "Aktualisiert", "Prog", Some(&loaded.updated_at))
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
        assert!(db.get_article_by_title("Programmiersprachen").unwrap().is_none());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_article_title_umlauts_and_case_insensitive_duplicates() {
        let path = temp_db_path("umlauts");
        let mut db = NoteDb::open(&path).expect("open db");

        db.insert_article("Ärger", "Zorn.", "").expect("insert Ärger");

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
        db.insert_article("Rust", "Systemsprache.", "").expect("insert Rust");
        db.insert_article("alpha", "Erster.", "").expect("insert alpha");
        let summaries = db.get_article_summaries().expect("summaries");
        assert_eq!(summaries[0].title, "alpha");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_invalid_dates_return_errors() {
        let path = temp_db_path("invalid_dates");
        let mut db = NoteDb::open(&path).expect("open db");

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
}
