//! Team-Chat für MindGrid über das lokale Netzwerk.
//!
//! Architektur: Ein MindGrid-Client übernimmt die Host-Rolle (TCP-Server) und
//! speichert Benutzer, Kanäle und Nachrichten in einer lokalen SQLite-Datei
//! (`mindgrid-chat.db` im Datenverzeichnis). Andere Clients verbinden sich per
//! TCP (JSON-Zeilenprotokoll); ein UDP-Broadcast hilft beim Finden des Hosts.
//! Die Host-UI verbindet sich über Loopback als ganz normaler Chat-Client.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// TCP-Standardport des Chats (konfigurierbar).
pub const DEFAULT_CHAT_PORT: u16 = 48765;
/// UDP-Port für die Host-Erkennung (Broadcast).
pub const DISCOVERY_PORT: u16 = 48766;
/// Protokollversion (bei inkompatiblen Änderungen erhöhen).
pub const PROTOCOL_VERSION: u32 = 1;
/// Maximale Nachrichtengröße inkl. Anhang (Bytes).
pub const MAX_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;
/// Sicheres Zeilenlimit für Client-Versand und History-Antwort:
/// MAX_PAYLOAD_BYTES minus Sicherheitsabstand für JSON-Rahmen, Kommas und
/// Escaping. So passt eine einzelne Nachricht später auch allein in eine
/// History-Zeile, und kein Reader reißt das Limit und bricht die Verbindung.
pub const MAX_SAFE_LINE_BYTES: usize = MAX_PAYLOAD_BYTES - 4096;

const DISCOVERY_QUERY: &str = "MINDGRID_CHAT_DISCOVER";
const DISCOVERY_REPLY_PREFIX: &str = "MINDGRID_CHAT_HOST";

// ---------------------------------------------------------------------------
// Datentypen
// ---------------------------------------------------------------------------

/// Ein registrierter Chat-Benutzer (wie er Clients angezeigt wird).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatUser {
    pub id: i64,
    pub username: String,
    pub display: String,
    pub online: bool,
}

/// Ein Chat-Kanal für das ganze Team.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatChannel {
    pub id: i64,
    pub name: String,
}

/// Anhang einer Chat-Nachricht (Base64-kodiert im Protokoll).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatAttachment {
    pub name: String,
    pub data_b64: String,
}

impl ChatAttachment {
    pub fn from_bytes(name: String, data: &[u8]) -> Self {
        Self {
            name,
            data_b64: B64.encode(data),
        }
    }

    pub fn data(&self) -> Result<Vec<u8>, String> {
        B64.decode(&self.data_b64)
            .map_err(|e| format!("Anhang ist beschädigt: {e}"))
    }

    /// Exakte Größe der dekodierten Daten aus der Base64-Länge inkl.
    /// Padding berechnen (`=` am Ende steht für fehlende Bytes).
    pub fn size_bytes(&self) -> usize {
        let bytes = self.data_b64.as_bytes();
        let padding = bytes.iter().rev().take_while(|&&b| b == b'=').count();
        (bytes.len() * 3 / 4).saturating_sub(padding)
    }
}

/// Ziel einer Nachricht: Kanal oder Direktnachricht zwischen zwei Benutzern.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ChatTarget {
    /// Nachrichten in einem Team-Kanal.
    Channel(i64),
    /// Direktnachricht; beide Benutzer-IDs aufsteigend sortiert.
    Direct(i64, i64),
}

impl ChatTarget {
    /// Stabiler Schlüssel (z. B. für Unread-Zähler und Maps).
    pub fn key(&self) -> String {
        match self {
            ChatTarget::Channel(id) => format!("c{id}"),
            ChatTarget::Direct(a, b) => format!("d{a}:{b}"),
        }
    }

    /// Direkt-Ziel mit normalisierter (aufsteigender) Reihenfolge.
    pub fn direct(a: i64, b: i64) -> Self {
        if a <= b {
            ChatTarget::Direct(a, b)
        } else {
            ChatTarget::Direct(b, a)
        }
    }

    /// Bei einer Direktnachricht die ID des Gegenübers von `me` bestimmen.
    /// Da das Paar normalisiert (aufsteigend) gespeichert ist, ist das
    /// Gegenüber nicht zwangsläufig das zweite Element — deshalb immer
    /// über diese Funktion auflösen, nie direkt über `Direct(_, b)` matchen.
    pub fn other_user(&self, me: i64) -> Option<i64> {
        match self {
            ChatTarget::Channel(_) => None,
            ChatTarget::Direct(a, b) => Some(if *a == me { *b } else { *a }),
        }
    }
}

/// Eine einzelne Chat-Nachricht (mit optionalem Anhang).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub id: i64,
    pub target: ChatTarget,
    pub sender_id: i64,
    pub body: String,
    pub attachment: Option<ChatAttachment>,
    /// Format "%Y-%m-%d %H:%M:%S" (Lokalzeit des Hosts).
    pub created_at: String,
}

/// Nachricht vom Client an den Host (JSON-Zeilenprotokoll).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMsg {
    /// Protokoll-Handshake vor Login/Register.
    Hello,
    Login {
        username: String,
        password: String,
    },
    Register {
        username: String,
        password: String,
        display: String,
    },
    SendChannel {
        channel_id: i64,
        body: String,
        attachment: Option<ChatAttachment>,
    },
    SendDirect {
        to_user: i64,
        body: String,
        attachment: Option<ChatAttachment>,
    },
    LoadChannel {
        channel_id: i64,
    },
    LoadDirect {
        other_user: i64,
    },
    CreateChannel {
        name: String,
    },
}

/// Nachricht vom Host an den Client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMsg {
    HelloOk {
        protocol: u32,
    },
    AuthOk {
        user_id: i64,
        users: Vec<ChatUser>,
        channels: Vec<ChatChannel>,
    },
    AuthError {
        reason: String,
    },
    Message(ChatMessage),
    History {
        target: ChatTarget,
        messages: Vec<ChatMessage>,
    },
    ChannelCreated(ChatChannel),
    UserOnline {
        user_id: i64,
        online: bool,
    },
    Error {
        reason: String,
    },
}

// ---------------------------------------------------------------------------
// Passwort-Hashing
// ---------------------------------------------------------------------------

/// Iterationen für PBKDF2-HMAC-SHA256 (bewusst hoch, um Brute-Force zu
/// verteuern; das Ergebnis wird im Speicherformat mitversioniert).
const PBKDF2_ITERATIONS: u32 = 100_000;
/// Runden des alten Hashverfahrens (nur noch zur Verifikation von
/// Bestands-Hashes, siehe `legacy_hash`).
const LEGACY_ROUNDS: u32 = 20_000;

/// HMAC-SHA256 nach RFC 2104, von Hand aus dem vorhandenen sha2-Crate
/// gebaut (ipad/opad) — keine zusätzliche Dependency nötig.
fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64; // Blockgröße von SHA-256
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let out = outer.finalize();
    let mut result = [0u8; 32];
    result.copy_from_slice(&out);
    result
}

/// PBKDF2-HMAC-SHA256 mit 32 Byte Ausgabelänge (ein Block genügt,
/// da dkLen == hLen == 32, RFC 2898).
fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut first_msg = Vec::with_capacity(salt.len() + 4);
    first_msg.extend_from_slice(salt);
    first_msg.extend_from_slice(&1u32.to_be_bytes()); // Block-Index 1
    let mut u = hmac_sha256(password, &first_msg);
    let mut result = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            result[i] ^= u[i];
        }
    }
    result
}

/// Altes Hashverfahren (20 000 Runden plain SHA-256) — wird nur noch
/// benötigt, um Bestands-Hashes beim Login zu verifizieren und dann
/// transparent auf PBKDF2 umzustellen.
fn legacy_hash(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(password.as_bytes());
    let mut h = hasher.finalize();
    for _ in 1..LEGACY_ROUNDS {
        h = Sha256::digest(h);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&h);
    out
}

/// Salzt und hasht ein Passwort mit PBKDF2-HMAC-SHA256.
/// Format des Rückgabewerts: `pbkdf2$<iterationen>$<hex(salt)>$<hex(hash)>`.
pub fn hash_password(password: &str, salt: &[u8]) -> String {
    let h = pbkdf2_sha256(password.as_bytes(), salt, PBKDF2_ITERATIONS);
    format!(
        "pbkdf2${PBKDF2_ITERATIONS}${}${}",
        hex_encode(salt),
        hex_encode(&h)
    )
}

/// Konstante-Zeit-Vergleich (XOR-Akkumulation über alle Bytes), damit die
/// Beobachtungszeit keinen Hinweis auf Trefferposition/-länge gibt.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Prüft ein Passwort gegen einen gespeicherten Hash. Unterstützt das neue
/// Format (`pbkdf2$...`) sowie das alte Format (`salt$hash`) für
/// Abwärtskompatibilität; der Vergleich läuft in konstanter Zeit.
pub fn verify_password(password: &str, stored: &str) -> bool {
    if let Some(rest) = stored.strip_prefix("pbkdf2$") {
        // Format: pbkdf2$<iterationen>$<salt_hex>$<hash_hex>
        let mut parts = rest.splitn(3, '$');
        let (Some(iter_str), Some(salt_hex), Some(hash_hex)) =
            (parts.next(), parts.next(), parts.next())
        else {
            return false;
        };
        let Ok(iterations) = iter_str.parse::<u32>() else {
            return false;
        };
        // Obergrenze gegen DoS über manipulierte DB-Einträge.
        if iterations == 0 || iterations > 10_000_000 {
            return false;
        }
        let (Ok(salt), Ok(expected)) = (hex_decode(salt_hex), hex_decode(hash_hex)) else {
            return false;
        };
        if expected.len() != 32 {
            return false;
        }
        let actual = pbkdf2_sha256(password.as_bytes(), &salt, iterations);
        ct_eq(&actual, &expected)
    } else {
        // Legacy-Format: <salt_hex>$<hash_hex>
        let Some((salt_hex, hash_hex)) = stored.split_once('$') else {
            return false;
        };
        let (Ok(salt), Ok(expected)) = (hex_decode(salt_hex), hex_decode(hash_hex)) else {
            return false;
        };
        let actual = legacy_hash(password, &salt);
        ct_eq(&actual, &expected)
    }
}

/// True, wenn der gespeicherte Hash noch im alten Format vorliegt und bei
/// Gelegenheit auf PBKDF2 umgestellt werden sollte.
fn is_legacy_hash(stored: &str) -> bool {
    !stored.starts_with("pbkdf2$")
}

/// Erzeugt 16 zufällige Salt-Bytes aus dem Betriebssystem-Generator.
/// Liefert einen Fehler statt zu panicen — ein Panic unter dem globalen
/// Server-Mutex würde diesen vergiften und den ganzen Server lahmlegen.
pub fn random_salt() -> Result<[u8; 16], String> {
    let mut salt = [0u8; 16];
    getrandom::getrandom(&mut salt)
        .map_err(|e| format!("OS-Zufallsquelle nicht verfügbar: {e}"))?;
    Ok(salt)
}

fn hex_encode(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    // is_ascii() ist nötig: len() zählt Bytes, und das Slicing unten würde
    // bei Multibyte-Zeichen (z. B. "üü") mitten im UTF-8-Zeichen pangen.
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return Err("Ungültige Hex-Zeichenkette".to_owned());
    }
    (0..s.len() / 2)
        .map(|i| {
            u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|e| format!("Ungültiges Hex: {e}"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// ChatStore: SQLite-Persistenz auf der Host-Seite
// ---------------------------------------------------------------------------

/// Persistenz aller Chat-Daten (nur vom Host-Server verwendet).
pub struct ChatStore {
    conn: Connection,
}

impl ChatStore {
    /// Öffnet oder erzeugt die Chat-Datenbank.
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path)
            .map_err(|e| format!("Chat-Datenbank konnte nicht geöffnet werden: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS chat_users (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 username TEXT NOT NULL UNIQUE COLLATE NOCASE,
                 display TEXT NOT NULL,
                 pass_stored TEXT NOT NULL,
                 created_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS chat_channels (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE COLLATE NOCASE
             );
             CREATE TABLE IF NOT EXISTS chat_messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 channel_id INTEGER,
                 dm_pair TEXT,
                 sender_id INTEGER NOT NULL,
                 body TEXT NOT NULL,
                 att_name TEXT,
                 att_data BLOB,
                 created_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_chat_messages_channel
                 ON chat_messages(channel_id, id);
             CREATE INDEX IF NOT EXISTS idx_chat_messages_dm
                 ON chat_messages(dm_pair, id);",
        )
        .map_err(|e| format!("Chat-Schema konnte nicht erstellt werden: {e}"))?;
        Ok(Self { conn })
    }

    /// Legt Standardkanäle an (idempotent), z. B. beim ersten Host-Start.
    pub fn ensure_default_channels(&self) -> Result<(), String> {
        for name in ["Allgemein", "Projekte"] {
            self.create_channel(name)?;
        }
        Ok(())
    }

    /// Registriert einen neuen Benutzer; schlägt bei doppeltem Namen fehl.
    pub fn register_user(
        &self,
        username: &str,
        password: &str,
        display: &str,
    ) -> Result<i64, String> {
        let username = username.trim();
        let display = display.trim();
        if username.is_empty() || username.len() > 32 {
            return Err("Benutzername muss 1–32 Zeichen lang sein.".to_owned());
        }
        if password.len() < 4 {
            return Err("Passwort muss mindestens 4 Zeichen lang sein.".to_owned());
        }
        let display = if display.is_empty() {
            username
        } else {
            display
        };
        if display.len() > 48 {
            return Err("Anzeigename darf höchstens 48 Zeichen lang sein.".to_owned());
        }
        let salt = random_salt()?;
        let stored = hash_password(password, &salt);
        let now = local_now_string();
        self.conn
            .execute(
                "INSERT INTO chat_users (username, display, pass_stored, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![username, display, stored, now],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    format!("Benutzername „{username}“ ist bereits vergeben.")
                } else {
                    format!("Benutzer konnte nicht angelegt werden: {e}")
                }
            })?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Prüft Anmeldedaten und liefert die Benutzer-ID.
    pub fn verify_login(&self, username: &str, password: &str) -> Result<i64, String> {
        let row = self.conn.query_row(
            "SELECT id, pass_stored FROM chat_users WHERE username = ?1 COLLATE NOCASE",
            rusqlite::params![username.trim()],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        );
        let (id, pass_stored) = match row {
            Ok(v) => v,
            // Nur "kein solcher Benutzer" ist ein Auth-Fehler; echte
            // Datenbankfehler dürfen nicht als "falsches Passwort"
            // durchgehen (sonst würden z. B. DB-Probleme verschleiert).
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err("Unbekannter Benutzername oder falsches Passwort.".to_owned());
            }
            Err(e) => {
                eprintln!("Chat-Login: Datenbankfehler bei der Benutzersuche: {e}");
                return Err("Interner Fehler bei der Anmeldung.".to_owned());
            }
        };
        if !verify_password(password, &pass_stored) {
            return Err("Unbekannter Benutzername oder falsches Passwort.".to_owned());
        }
        // Abwärtskompatibilität: alte Hashes nach erfolgreichem Login
        // transparent auf das PBKDF2-Format umstellen. Schlägt das
        // Umhashen fehl, ist das kein Login-Fehler — nur loggen.
        if is_legacy_hash(&pass_stored) {
            if let Ok(salt) = random_salt() {
                let new_stored = hash_password(password, &salt);
                if let Err(e) = self.conn.execute(
                    "UPDATE chat_users SET pass_stored = ?1 WHERE id = ?2",
                    rusqlite::params![new_stored, id],
                ) {
                    eprintln!("Chat-Login: Passwort-Hash konnte nicht aktualisiert werden: {e}");
                }
            }
        }
        Ok(id)
    }

    /// Alle Benutzer (für die Mitgliederliste).
    pub fn list_users(&self) -> Result<Vec<ChatUser>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, username, display FROM chat_users ORDER BY username COLLATE NOCASE",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ChatUser {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display: r.get(2)?,
                    online: false,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Neuen Kanal anlegen (idempotent bei gleichem Namen).
    pub fn create_channel(&self, name: &str) -> Result<ChatChannel, String> {
        let name = name.trim();
        if name.is_empty() || name.len() > 40 {
            return Err("Kanalname muss 1–40 Zeichen lang sein.".to_owned());
        }
        if let Some(existing) = self
            .list_channels()?
            .into_iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
        {
            return Ok(existing);
        }
        self.conn
            .execute(
                "INSERT INTO chat_channels (name) VALUES (?1)",
                rusqlite::params![name],
            )
            .map_err(|e| format!("Kanal konnte nicht angelegt werden: {e}"))?;
        Ok(ChatChannel {
            id: self.conn.last_insert_rowid(),
            name: name.to_owned(),
        })
    }

    /// Alle Kanäle.
    pub fn list_channels(&self) -> Result<Vec<ChatChannel>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM chat_channels ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ChatChannel {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Nachricht speichern (Anhang als BLOB); liefert (ID, Zeitstempel) zurück.
    pub fn insert_message(
        &self,
        target: ChatTarget,
        sender_id: i64,
        body: &str,
        attachment: Option<&ChatAttachment>,
    ) -> Result<(i64, String), String> {
        if body.trim().is_empty() && attachment.is_none() {
            return Err("Leere Nachricht (ohne Text und Anhang) ist nicht erlaubt.".to_owned());
        }
        let (channel_id, dm_pair): (Option<i64>, Option<String>) = match target {
            ChatTarget::Channel(id) => (Some(id), None),
            ChatTarget::Direct(a, b) => (None, Some(format!("{a}:{b}"))),
        };
        let (att_name, att_data): (Option<String>, Option<Vec<u8>>) = match attachment {
            Some(att) => {
                if att.size_bytes() > MAX_PAYLOAD_BYTES {
                    return Err("Anhang ist zu groß (Maximum 8 MB).".to_owned());
                }
                let data = att.data()?;
                (Some(att.name.clone()), Some(data))
            }
            None => (None, None),
        };
        let now = local_now_string();
        self.conn
            .execute(
                "INSERT INTO chat_messages (channel_id, dm_pair, sender_id, body, att_name, att_data, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    channel_id,
                    dm_pair,
                    sender_id,
                    body,
                    att_name,
                    att_data,
                    now
                ],
            )
            .map_err(|e| format!("Nachricht konnte nicht gespeichert werden: {e}"))?;
        Ok((self.conn.last_insert_rowid(), now))
    }

    /// Nachrichten eines Ziels laden (aufsteigend nach ID).
    ///
    /// Liefert die NEUESTEN 500 Nachrichten (ORDER BY id DESC, danach im
    /// Code umgedreht) — sonst blieben bei mehr als 500 Nachrichten die
    /// aktuellen hinter einem alten Block unsichtbar.
    ///
    /// Die History wird als EINE JSON-Zeile übertragen und darf
    /// MAX_PAYLOAD_BYTES nicht überschreiten (sonst bricht der Reader die
    /// Verbindung ab). Deshalb wird die serialisierte Größe mitgezählt:
    /// Anhang-Daten werden nur mitgeliefert, solange das Budget reicht;
    /// ältere Anhänge kommen nur noch als Metadaten (Name ohne Daten) an.
    pub fn list_messages(
        &self,
        target: ChatTarget,
        since_id: i64,
    ) -> Result<Vec<ChatMessage>, String> {
        let sql = "SELECT id, sender_id, body, att_name, att_data, created_at
                   FROM chat_messages WHERE key_match AND id > ?2 ORDER BY id DESC LIMIT 500"
            .replace(
                "key_match",
                match target {
                    ChatTarget::Channel(_) => "channel_id = ?1",
                    ChatTarget::Direct(_, _) => "dm_pair = ?1",
                },
            );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let query: Vec<Box<dyn rusqlite::types::ToSql>> = match target {
            ChatTarget::Channel(id) => vec![Box::new(id), Box::new(since_id)],
            ChatTarget::Direct(a, b) => {
                vec![Box::new(format!("{a}:{b}")), Box::new(since_id)]
            }
        };
        let rows = stmt
            .query_map(
                rusqlite::params_from_iter(query.iter().map(|b| b.as_ref())),
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<Vec<u8>>>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .map_err(|e| e.to_string())?;
        let mut out: Vec<ChatMessage> = Vec::new();
        // Byte-Budget für die EINE History-Zeile (siehe Doku oben). Die
        // Nachrichten kommen newest-first aus der Query, d. h. neuere
        // Nachrichten behalten ihre Anhang-Daten länger.
        let mut used: usize = 0;
        for row in rows {
            let (id, sender_id, body, att_name, att_data, created_at) =
                row.map_err(|e| e.to_string())?;
            let attachment = match (att_name, att_data) {
                (Some(name), Some(data)) => Some(ChatAttachment {
                    name,
                    data_b64: B64.encode(&data),
                }),
                _ => None,
            };
            let mut msg = ChatMessage {
                id,
                target,
                sender_id,
                body,
                attachment,
                created_at,
            };
            let mut msg_len = serde_json::to_string(&msg).map(|s| s.len()).unwrap_or(0);
            if used + msg_len > MAX_SAFE_LINE_BYTES {
                // Budget reicht nicht für die Anhang-Daten: nur noch die
                // Metadaten (Name) mitschicken, die Nachricht bleibt sichtbar.
                let strip_data = matches!(&msg.attachment, Some(att) if !att.data_b64.is_empty());
                if strip_data {
                    if let Some(att) = msg.attachment.take() {
                        msg.attachment = Some(ChatAttachment {
                            name: att.name,
                            data_b64: String::new(),
                        });
                        msg_len = serde_json::to_string(&msg).map(|s| s.len()).unwrap_or(0);
                    }
                }
            }
            if used + msg_len > MAX_SAFE_LINE_BYTES {
                // Selbst ohne Anhang zu groß (pathologischer Einzelfall,
                // z. B. Altbestand mit Riesentext): lieber auslassen, als
                // die Verbindung durch eine überlange Zeile zu sprengen.
                eprintln!(
                    "Chat-History: Nachricht {id} übersteigt das Größenlimit und wird ausgelassen."
                );
                continue;
            }
            used += msg_len;
            out.push(msg);
        }
        // Wieder aufsteigend sortieren (älteste zuerst) für die Anzeige.
        out.reverse();
        Ok(out)
    }

    /// Anzahl gespeicherter Nachrichten (für Tests und Statusanzeige).
    /// Anzahl aller gespeicherten Nachrichten (Diagnose/Tests).
    #[allow(dead_code)]
    pub fn message_count(&self) -> Result<i64, String> {
        self.conn
            .query_row("SELECT COUNT(*) FROM chat_messages", [], |r| r.get(0))
            .map_err(|e| e.to_string())
    }
}

/// Lokale Zeit als "YYYY-MM-DD HH:MM:SS".
fn local_now_string() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

/// Ein laufender Chat-Host-Server.
pub struct ChatServerHandle {
    pub port: u16,
    shutdown: Arc<AtomicBool>,
    /// Antworten des UDP-Discovery-Responders (Host-Name, TCP-Port).
    discovery: Option<thread::JoinHandle<()>>,
    accept: Option<thread::JoinHandle<()>>,
}

impl ChatServerHandle {
    /// Stoppt Server und Discovery-Responder.
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        // Akzeptor mit kurzem Connect aufheben, damit er aus accept() zurückkehrt.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
        if let Some(h) = self.discovery.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ChatServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct ServerShared {
    store: ChatStore,
    /// user_id -> Ausgangskanal (serialisierte ServerMsg-Zeilen) + SocketAddr
    /// der Verbindung, die die Session besitzt. Die Addr ist nötig, damit beim
    /// Trennen EINER mehrerer Verbindungen desselben Benutzers nicht die
    /// Session einer anderen (neueren) Verbindung entfernt wird.
    sessions: HashMap<i64, (Sender<String>, SocketAddr)>,
    /// IP -> temporäre Session vor dem Login (für Hello/Login-Antworten).
    pending: HashMap<SocketAddr, Sender<String>>,
}

/// Startet den Chat-Host (TCP-Server + Discovery-Responder).
pub fn start_server(port: u16, db_path: &Path) -> Result<ChatServerHandle, String> {
    let store = ChatStore::open(db_path)?;
    store.ensure_default_channels()?;
    let shared = Arc::new(Mutex::new(ServerShared {
        store,
        sessions: HashMap::new(),
        pending: HashMap::new(),
    }));
    let shutdown = Arc::new(AtomicBool::new(false));

    let discovery = start_discovery_responder(port, Arc::clone(&shutdown))
        .map_err(|e| format!("UDP-Discovery konnte nicht gestartet werden: {e}"))?;

    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            // Discovery-Responder stoppen — sonst läuft er ohne Server weiter
            // und blockiert einen erneuten Startversuch in derselben Sitzung.
            shutdown.store(true, Ordering::SeqCst);
            return Err(format!(
                "Chat-Port {port} konnte nicht geöffnet werden: {e}"
            ));
        }
    };
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Chat-Port konnte nicht konfiguriert werden: {e}"))?;

    let accept_shared = Arc::clone(&shared);
    let accept_shutdown = Arc::clone(&shutdown);
    let accept = thread::Builder::new()
        .name("chat-server-accept".into())
        .spawn(move || {
            while !accept_shutdown.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, addr)) => {
                        if let Err(e) = spawn_client(accept_shared.clone(), stream, addr) {
                            eprintln!("Chat-Client konnte nicht angenommen werden: {e}");
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(250)),
                }
            }
        })
        .map_err(|e| format!("Server-Thread konnte nicht gestartet werden: {e}"))?;

    Ok(ChatServerHandle {
        port,
        shutdown,
        discovery: Some(discovery),
        accept: Some(accept),
    })
}

/// Maximale Zahl unauthentifizierter (pending) Verbindungen pro Server.
const MAX_PENDING_CONNECTIONS: usize = 64;
/// Fehlversuche bei Login/Register, nach denen eine Verbindung getrennt wird.
const MAX_AUTH_FAILURES: u32 = 5;

/// Startet Reader/Writer-Threads für einen neu verbundenen Client.
fn spawn_client(
    shared: Arc<Mutex<ServerShared>>,
    stream: TcpStream,
    addr: SocketAddr,
) -> Result<(), String> {
    let writer_stream = stream
        .try_clone()
        .map_err(|e| format!("Stream-Klonen fehlgeschlagen: {e}"))?;
    // Akzeptierte Sockets erben auf Windows den Non-Blocking-Status des
    // Listeners — für die blockierenden Lese-/Schreibthreads zurücksetzen.
    stream
        .set_nonblocking(false)
        .map_err(|e| format!("Socket-Modus konnte nicht gesetzt werden: {e}"))?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    {
        let mut sh = shared.lock().map_err(lock_err)?;
        // DoS-Schutz: unbegrenzt viele unauthentifizierte Verbindungen
        // würden sonst Speicher und Threads binden. Über dem Limit wird die
        // neue Verbindung sofort wieder geschlossen.
        if sh.pending.len() >= MAX_PENDING_CONNECTIONS {
            return Err(format!(
                "Zu viele offene Verbindungen (Limit {MAX_PENDING_CONNECTIONS}) – bitte später erneut versuchen."
            ));
        }
        sh.pending.insert(addr, tx);
    }

    // Writer-Thread: sends serialisierte Nachrichten aus der Queue.
    thread::Builder::new()
        .name("chat-client-writer".into())
        .spawn(move || {
            let mut stream = writer_stream;
            for line in rx {
                if stream.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| format!("Writer-Thread konnte nicht gestartet werden: {e}"))?;

    // Reader-Thread im Hintergrund; bei Disconnect wird die Session entfernt.
    let reader_shared = Arc::clone(&shared);
    thread::Builder::new()
        .name("chat-client-reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                // Lese-Limit: ohne `take` würde eine Zeile ohne Newline
                // beliebig viel RAM binden (DoS).
                let mut limited = reader.by_ref().take(MAX_PAYLOAD_BYTES as u64 + 1);
                match limited.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if n > MAX_PAYLOAD_BYTES {
                            // Dem Client noch sagen, warum die Verbindung
                            // endet, statt kommentarlos abzubrechen.
                            if let Ok(sh) = reader_shared.lock() {
                                let note = ServerMsg::Error {
                                    reason: "Nachricht zu groß – Verbindung wird getrennt."
                                        .to_owned(),
                                };
                                if let Some(uid) = CURRENT_USER.with(|c| c.get()) {
                                    send_to(&sh.sessions, uid, &note);
                                } else {
                                    send_pending(&sh, addr, &note);
                                }
                            }
                            break;
                        }
                        let session_user = {
                            let mut sh = match reader_shared.lock() {
                                Ok(s) => s,
                                Err(_) => break,
                            };
                            match handle_client_line(&mut sh, addr, &line) {
                                Ok(uid) => uid,
                                Err(reason) => {
                                    // Vor dem Trennen noch eine Fehlermeldung
                                    // schicken — sonst geht die Nachricht
                                    // still verloren.
                                    let note = ServerMsg::Error { reason };
                                    if let Some(uid) = CURRENT_USER.with(|c| c.get()) {
                                        send_to(&sh.sessions, uid, &note);
                                    } else {
                                        send_pending(&sh, addr, &note);
                                    }
                                    break;
                                }
                            }
                        };
                        // Nach erfolgreichem Login merken wir die user_id,
                        // damit der Disconnect die richtige Session räumt.
                        if let Some(uid) = session_user {
                            CURRENT_USER.with(|c| c.set(Some(uid)));
                        }
                    }
                }
            }
            cleanup_session(&reader_shared, addr, CURRENT_USER.with(|c| c.get()));
        })
        .map_err(|e| format!("Reader-Thread konnte nicht gestartet werden: {e}"))?;
    Ok(())
}

// thread_local merkt sich den eingeloggten Benutzer des Reader-Threads.
thread_local! {
    static CURRENT_USER: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
    /// Auth-Fehlversuche auf dieser Verbindung (Rate-Limiting).
    static AUTH_FAILURES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Zählt einen Auth-Fehlversuch auf dieser Verbindung; liefert true, wenn
/// das Limit erreicht ist und die Verbindung getrennt werden soll.
fn count_auth_failure() -> bool {
    AUTH_FAILURES.with(|f| {
        let n = f.get() + 1;
        f.set(n);
        n >= MAX_AUTH_FAILURES
    })
}

fn lock_err(_: std::sync::PoisonError<std::sync::MutexGuard<'_, ServerShared>>) -> String {
    "Server-Zustand gesperrt".to_owned()
}

/// Entfernt die Session und meldet allen anderen den Benutzer offline.
fn cleanup_session(shared: &Arc<Mutex<ServerShared>>, addr: SocketAddr, user_id: Option<i64>) {
    if let Ok(mut sh) = shared.lock() {
        sh.pending.remove(&addr);
        if let Some(uid) = user_id {
            // Nur die eigene Verbindung räumt die Session ab — hat eine neuere
            // Verbindung dieselbe Session übernommen, bleibt sie bestehen.
            let owns_session = matches!(sh.sessions.get(&uid), Some((_, owner)) if *owner == addr);
            if owns_session && sh.sessions.remove(&uid).is_some() {
                let note = ServerMsg::UserOnline {
                    user_id: uid,
                    online: false,
                };
                broadcast(&sh.sessions, &note);
            }
        }
    }
}

/// Versendet eine ServerMsg an alle aktiven Sessions.
fn broadcast(sessions: &HashMap<i64, (Sender<String>, SocketAddr)>, msg: &ServerMsg) {
    if let Ok(line) = serde_json::to_string(msg) {
        let line = format!("{line}\n");
        for (tx, _) in sessions.values() {
            let _ = tx.send(line.clone());
        }
    }
}

/// Versendet eine ServerMsg an eine bestimmte Session.
fn send_to(sessions: &HashMap<i64, (Sender<String>, SocketAddr)>, user_id: i64, msg: &ServerMsg) {
    if let Some((tx, _)) = sessions.get(&user_id) {
        if let Ok(line) = serde_json::to_string(msg) {
            let _ = tx.send(format!("{line}\n"));
        }
    }
}

/// Bearbeitet eine Client-Zeile; liefert nach Login die user_id.
fn handle_client_line(
    sh: &mut ServerShared,
    addr: SocketAddr,
    line: &str,
) -> Result<Option<i64>, String> {
    let msg: ClientMsg = match serde_json::from_str(line) {
        Ok(m) => m,
        Err(_) => return Err("Ungültige Nachricht".to_owned()),
    };
    // Wer bereits authentifiziert ist, wird an seiner user_id erkannt.
    let authenticated = CURRENT_USER.with(|c| c.get());

    match msg {
        ClientMsg::Hello => {
            if let Some(tx) = sh.pending.get(&addr) {
                let _ = tx.send(
                    serde_json::to_string(&ServerMsg::HelloOk {
                        protocol: PROTOCOL_VERSION,
                    })
                    .unwrap_or_default()
                        + "\n",
                );
            }
            Ok(None)
        }
        ClientMsg::Login { username, password } => {
            // Login auf bereits authentifizierter Verbindung ablehnen —
            // finish_auth fände die Session nicht mehr in pending und
            // CURRENT_USER würde still ohne AuthOk wechseln.
            if let Some(uid) = authenticated {
                send_to(
                    &sh.sessions,
                    uid,
                    &ServerMsg::Error {
                        reason: "Du bist bereits angemeldet.".to_owned(),
                    },
                );
                return Ok(Some(uid));
            }
            let result = sh
                .store
                .verify_login(&username, &password)
                .and_then(|uid| finish_auth(sh, addr, uid));
            match result {
                Ok(uid) => {
                    CURRENT_USER.with(|c| c.set(Some(uid)));
                    Ok(Some(uid))
                }
                Err(reason) => {
                    send_pending(sh, addr, &ServerMsg::AuthError { reason });
                    // Rate-Limiting: nach zu vielen Fehlversuchen trennen.
                    if count_auth_failure() {
                        return Err("Zu viele Fehlversuche – Verbindung wird getrennt.".to_owned());
                    }
                    Ok(None)
                }
            }
        }
        ClientMsg::Register {
            username,
            password,
            display,
        } => {
            if let Some(uid) = authenticated {
                send_to(
                    &sh.sessions,
                    uid,
                    &ServerMsg::Error {
                        reason: "Du bist bereits angemeldet.".to_owned(),
                    },
                );
                return Ok(Some(uid));
            }
            let result = sh
                .store
                .register_user(&username, &password, &display)
                .and_then(|uid| finish_auth(sh, addr, uid));
            match result {
                Ok(uid) => {
                    CURRENT_USER.with(|c| c.set(Some(uid)));
                    Ok(Some(uid))
                }
                Err(reason) => {
                    send_pending(sh, addr, &ServerMsg::AuthError { reason });
                    if count_auth_failure() {
                        return Err("Zu viele Fehlversuche – Verbindung wird getrennt.".to_owned());
                    }
                    Ok(None)
                }
            }
        }
        ClientMsg::SendChannel {
            channel_id,
            body,
            attachment,
        } => {
            let Some(uid) = authenticated else {
                return Err("Nicht angemeldet".to_owned());
            };
            // Serverseitige Größenkontrolle: Was hier reinkommt, wird an
            // andere Clients weiterverteilt — die Zeile muss ins sichere
            // Limit passen, sonst würde deren Reader die Verbindung trennen.
            if line.len() > MAX_SAFE_LINE_BYTES {
                send_to(
                    &sh.sessions,
                    uid,
                    &ServerMsg::Error {
                        reason: "Nachricht zu groß (Limit 8 MB inkl. Anhang).".to_owned(),
                    },
                );
                return Ok(Some(uid));
            }
            // Kanal muss existieren — sonst landen Nachrichten mit beliebigem
            // channel_id als Leichen in der Datenbank.
            if !sh
                .store
                .list_channels()
                .unwrap_or_default()
                .iter()
                .any(|c| c.id == channel_id)
            {
                send_to(
                    &sh.sessions,
                    uid,
                    &ServerMsg::Error {
                        reason: format!("Kanal {channel_id} existiert nicht."),
                    },
                );
                return Ok(Some(uid));
            }
            store_and_push(sh, ChatTarget::Channel(channel_id), uid, body, attachment)?;
            Ok(Some(uid))
        }
        ClientMsg::SendDirect {
            to_user,
            body,
            attachment,
        } => {
            let Some(uid) = authenticated else {
                return Err("Nicht angemeldet".to_owned());
            };
            if line.len() > MAX_SAFE_LINE_BYTES {
                send_to(
                    &sh.sessions,
                    uid,
                    &ServerMsg::Error {
                        reason: "Nachricht zu groß (Limit 8 MB inkl. Anhang).".to_owned(),
                    },
                );
                return Ok(Some(uid));
            }
            let target = ChatTarget::direct(uid, to_user);
            store_and_push(sh, target, uid, body, attachment)?;
            Ok(Some(uid))
        }
        ClientMsg::LoadChannel { channel_id } => {
            let Some(uid) = authenticated else {
                return Err("Nicht angemeldet".to_owned());
            };
            let messages = sh
                .store
                .list_messages(ChatTarget::Channel(channel_id), 0)
                .unwrap_or_default();
            send_to(
                &sh.sessions,
                uid,
                &ServerMsg::History {
                    target: ChatTarget::Channel(channel_id),
                    messages,
                },
            );
            Ok(Some(uid))
        }
        ClientMsg::LoadDirect { other_user } => {
            let Some(uid) = authenticated else {
                return Err("Nicht angemeldet".to_owned());
            };
            let target = ChatTarget::direct(uid, other_user);
            let messages = sh.store.list_messages(target, 0).unwrap_or_default();
            send_to(&sh.sessions, uid, &ServerMsg::History { target, messages });
            Ok(Some(uid))
        }
        ClientMsg::CreateChannel { name } => {
            let Some(uid) = authenticated else {
                return Err("Nicht angemeldet".to_owned());
            };
            match sh.store.create_channel(&name) {
                Ok(channel) => {
                    broadcast(&sh.sessions, &ServerMsg::ChannelCreated(channel));
                    Ok(Some(uid))
                }
                Err(reason) => {
                    send_to(&sh.sessions, uid, &ServerMsg::Error { reason });
                    Ok(Some(uid))
                }
            }
        }
    }
}

fn send_pending(sh: &ServerShared, addr: SocketAddr, msg: &ServerMsg) {
    if let Some(tx) = sh.pending.get(&addr) {
        if let Ok(line) = serde_json::to_string(msg) {
            let _ = tx.send(format!("{line}\n"));
        }
    }
}

/// Nach erfolgreichem Login/Register: Session eintragen, AuthOk + Online-Status senden.
fn finish_auth(sh: &mut ServerShared, addr: SocketAddr, uid: i64) -> Result<i64, String> {
    let users = sh.store.list_users()?;
    let channels = sh.store.list_channels()?;
    let auth = ServerMsg::AuthOk {
        user_id: uid,
        users,
        channels,
    };
    // Pending-Session in die echte Session überführen.
    if let Some(tx) = sh.pending.remove(&addr) {
        if let Ok(line) = serde_json::to_string(&auth) {
            let _ = tx.send(format!("{line}\n"));
        }
        // Bestand bereits eine Session für denselben Benutzer (z. B. zweiter
        // Gerät oder App-Neustart ohne Logout), übernimmt die neue Verbindung
        // die Session — die alte wird informiert und erhält keine Broadcasts
        // mehr. Ihr späterer Disconnect entfernt NICHT die neue Session
        // (Prüfung über die SocketAddr in cleanup_session).
        if let Some((old_tx, old_addr)) = sh.sessions.insert(uid, (tx, addr)) {
            if old_addr != addr {
                let note = ServerMsg::Error {
                    reason: "Diese Anmeldung wurde von einer anderen Verbindung übernommen."
                        .to_owned(),
                };
                if let Ok(line) = serde_json::to_string(&note) {
                    let _ = old_tx.send(format!("{line}\n"));
                }
            }
        }
    }
    // Andere über den neuen Online-Status informieren.
    broadcast(
        &sh.sessions,
        &ServerMsg::UserOnline {
            user_id: uid,
            online: true,
        },
    );
    Ok(uid)
}

/// Speichert die Nachricht und verteilt sie: Kanäle an alle, Direktnachrichten
/// ausschließlich an die beiden Beteiligten.
fn store_and_push(
    sh: &mut ServerShared,
    target: ChatTarget,
    uid: i64,
    body: String,
    attachment: Option<ChatAttachment>,
) -> Result<(), String> {
    let (id, created_at) = sh
        .store
        .insert_message(target, uid, &body, attachment.as_ref())?;
    let message = ChatMessage {
        id,
        target,
        sender_id: uid,
        body,
        attachment,
        created_at,
    };
    match &message.target {
        ChatTarget::Channel(_) => broadcast(&sh.sessions, &ServerMsg::Message(message)),
        ChatTarget::Direct(a, b) => {
            send_to(&sh.sessions, *a, &ServerMsg::Message(message.clone()));
            if b != a {
                send_to(&sh.sessions, *b, &ServerMsg::Message(message));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

/// Ereignis, das der Client-Reader-Thread an die UI meldet.
#[derive(Debug, Clone)]
pub enum ClientEvent {
    Connected,
    AuthOk {
        user_id: i64,
        users: Vec<ChatUser>,
        channels: Vec<ChatChannel>,
    },
    AuthError(String),
    Message(ChatMessage),
    History {
        target: ChatTarget,
        messages: Vec<ChatMessage>,
    },
    ChannelCreated(ChatChannel),
    UserOnline {
        user_id: i64,
        online: bool,
    },
    Disconnected(String),
    Error(String),
}

/// Verbindung zum Chat-Host aus Client-Sicht.
pub struct ChatClient {
    pub events: Receiver<ClientEvent>,
    outgoing: Sender<ClientMsg>,
    shutdown: Arc<AtomicBool>,
    pub server_addr: SocketAddr,
}

impl ChatClient {
    /// Verbindet zum Host und startet Reader-/Writer-Threads.
    pub fn connect(addr: SocketAddr) -> Result<Self, String> {
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
            .map_err(|e| format!("Verbindung zu {addr} fehlgeschlagen: {e}"))?;
        let _ = stream.set_nodelay(true);
        let reader_stream = stream
            .try_clone()
            .map_err(|e| format!("Stream-Klonen fehlgeschlagen: {e}"))?;

        let shutdown = Arc::new(AtomicBool::new(false));
        let (event_tx, event_rx) = std::sync::mpsc::channel::<ClientEvent>();
        let (out_tx, out_rx) = std::sync::mpsc::channel::<ClientMsg>();

        // Writer-Thread.
        let writer_shutdown = Arc::clone(&shutdown);
        thread::Builder::new()
            .name("chat-client-writer".into())
            .spawn(move || {
                let mut stream = stream;
                loop {
                    if writer_shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                    match out_rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(msg) => {
                            if let Ok(line) = serde_json::to_string(&msg) {
                                if stream.write_all(format!("{line}\n").as_bytes()).is_err() {
                                    break;
                                }
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Err(_) => break,
                    }
                }
                let _ = stream.shutdown(std::net::Shutdown::Both);
            })
            .map_err(|e| format!("Writer-Thread konnte nicht gestartet werden: {e}"))?;

        // Reader-Thread.
        let reader_shutdown = Arc::clone(&shutdown);
        let reader_event_tx = event_tx.clone();
        thread::Builder::new()
            .name("chat-client-reader".into())
            .spawn(move || {
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                loop {
                    if reader_shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                    line.clear();
                    // Lese-Limit gegen überlange Zeilen ohne Newline (DoS).
                    let mut limited = reader.by_ref().take(MAX_PAYLOAD_BYTES as u64 + 1);
                    match limited.read_line(&mut line) {
                        Ok(0) => {
                            let _ = reader_event_tx.send(ClientEvent::Disconnected(
                                "Verbindung vom Host geschlossen.".to_owned(),
                            ));
                            break;
                        }
                        Err(e) => {
                            let _ = reader_event_tx
                                .send(ClientEvent::Disconnected(format!("Verbindungsfehler: {e}")));
                            break;
                        }
                        Ok(n) => {
                            if n > MAX_PAYLOAD_BYTES {
                                let _ = reader_event_tx.send(ClientEvent::Error(
                                    "Nachricht zu groß – Verbindung wird getrennt.".to_owned(),
                                ));
                                break;
                            }
                            match serde_json::from_str::<ServerMsg>(line.trim()) {
                                Ok(server_msg) => {
                                    if let Some(event) = server_msg_to_event(server_msg) {
                                        let _ = reader_event_tx.send(event);
                                    }
                                }
                                Err(_) => {
                                    let _ = reader_event_tx.send(ClientEvent::Error(
                                        "Ungültige Serverantwort.".to_owned(),
                                    ));
                                }
                            }
                        }
                    }
                }
            })
            .map_err(|e| format!("Reader-Thread konnte nicht gestartet werden: {e}"))?;

        let client = Self {
            events: event_rx,
            outgoing: out_tx,
            shutdown,
            server_addr: addr,
        };
        let _ = client.send(&ClientMsg::Hello);
        Ok(client)
    }

    /// Sendet eine Nachricht an den Host (nicht-blockierend, gepuffert).
    pub fn send(&self, msg: &ClientMsg) -> Result<(), String> {
        self.outgoing
            .send(msg.clone())
            .map_err(|_| "Chat-Verbindung ist geschlossen.".to_owned())
    }

    /// Beendet die Verbindung.
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }
}

impl Drop for ChatClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn server_msg_to_event(msg: ServerMsg) -> Option<ClientEvent> {
    Some(match msg {
        ServerMsg::HelloOk { .. } => ClientEvent::Connected,
        ServerMsg::AuthOk {
            user_id,
            users,
            channels,
        } => ClientEvent::AuthOk {
            user_id,
            users,
            channels,
        },
        ServerMsg::AuthError { reason } => ClientEvent::AuthError(reason),
        ServerMsg::Message(m) => ClientEvent::Message(m),
        ServerMsg::History { target, messages } => ClientEvent::History { target, messages },
        ServerMsg::ChannelCreated(c) => ClientEvent::ChannelCreated(c),
        ServerMsg::UserOnline { user_id, online } => ClientEvent::UserOnline { user_id, online },
        ServerMsg::Error { reason } => ClientEvent::Error(reason),
    })
}

// ---------------------------------------------------------------------------
// UDP-Discovery
// ---------------------------------------------------------------------------

/// Beantwortet Broadcast-Anfragen mit dem eigenen TCP-Port.
fn start_discovery_responder(
    tcp_port: u16,
    shutdown: Arc<AtomicBool>,
) -> Result<thread::JoinHandle<()>, std::io::Error> {
    let socket = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    Ok(thread::Builder::new()
        .name("chat-discovery".into())
        .spawn(move || {
            let mut buf = [0u8; 64];
            while !shutdown.load(Ordering::SeqCst) {
                match socket.recv_from(&mut buf) {
                    Ok((n, src)) => {
                        if &buf[..n.min(DISCOVERY_QUERY.len())] == DISCOVERY_QUERY.as_bytes() {
                            let reply = format!("{DISCOVERY_REPLY_PREFIX}:{tcp_port}");
                            let _ = socket.send_to(reply.as_bytes(), src);
                        }
                    }
                    Err(_) => continue,
                }
            }
        })
        .expect("Discovery-Thread"))
}

/// Sucht per UDP-Broadcast nach Chat-Hosts im lokalen Netz (bis ~1 s).
/// Liefert eine Liste von "IP:Port"-Strings ohne Duplikate.
pub fn discover_hosts(timeout: Duration) -> Vec<String> {
    let socket = match UdpSocket::bind(("0.0.0.0", 0)) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(150)));
    let addrs = ["255.255.255.255", "127.0.0.255"];
    for a in addrs {
        let _ = socket.send_to(DISCOVERY_QUERY.as_bytes(), (a, DISCOVERY_PORT));
    }
    let mut found: Vec<String> = Vec::new();
    let deadline = std::time::Instant::now() + timeout;
    let mut buf = [0u8; 128];
    while std::time::Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((n, src)) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(port_str) = text
                    .strip_prefix(DISCOVERY_REPLY_PREFIX)
                    .and_then(|s| s.strip_prefix(':'))
                {
                    if let Ok(port) = port_str.trim().parse::<u16>() {
                        let ip: IpAddr = src.ip();
                        let entry = format!("{}:{}", ip, port);
                        if !found.contains(&entry) {
                            found.push(entry);
                        }
                    }
                }
            }
            Err(_) => continue,
        }
    }
    found
}

// ---------------------------------------------------------------------------
// Emoji-Katalog für den Picker
// ---------------------------------------------------------------------------

/// Eine Emoji-Kategorie im Picker.
pub struct EmojiCategory {
    pub name: &'static str,
    pub tab: &'static str,
    pub emojis: &'static [&'static str],
}

/// Kuratierte Emoji-Auswahl (Segoe UI Emoji, Unicode 15); bewusst schlank
/// gehalten, damit der Picker ohne Scroll-Marathon bedienbar bleibt.
pub const EMOJI_CATEGORIES: &[EmojiCategory] = &[
    EmojiCategory {
        name: "Smileys",
        tab: "\u{1f600}",
        emojis: &[
            "\u{1f600}",
            "\u{1f602}",
            "\u{1f604}",
            "\u{1f60a}",
            "\u{1f60d}",
            "\u{1f618}",
            "\u{1f62d}",
            "\u{1f621}",
            "\u{1f631}",
            "\u{1f633}",
            "\u{1f60f}",
            "\u{1f612}",
            "\u{1f634}",
            "\u{1f971}",
            "\u{1f914}",
            "\u{1f910}",
            "\u{1f92d}",
            "\u{1f92a}",
            "\u{1f920}",
            "\u{1f973}",
            "\u{1f976}",
            "\u{1f60e}",
            "\u{1f929}",
            "\u{1f641}",
            "\u{1f62c}",
            "\u{1f615}",
            "\u{1f62a}",
            "\u{1f635}",
            "\u{1f922}",
            "\u{1f975}",
            "\u{1f605}",
            "\u{1f623}",
            "\u{1f62b}",
            "\u{1f97a}",
            "\u{1f636}",
            "\u{1f610}",
        ],
    },
    EmojiCategory {
        name: "Gesten",
        tab: "\u{1f44d}",
        emojis: &[
            "\u{1f44d}",
            "\u{1f44e}",
            "\u{1f44b}",
            "\u{1f44f}",
            "\u{1f64c}",
            "\u{1f64f}",
            "\u{1f44c}",
            "\u{1f91d}",
            "\u{1f4aa}",
            "\u{1f91e}",
            "\u{1f446}",
            "\u{1f448}",
            "\u{1f449}",
            "\u{1f447}",
            "\u{261d}",
            "\u{270c}",
            "\u{1f918}",
            "\u{1f919}",
            "\u{1f444}",
            "\u{1f445}",
            "\u{1f9be}",
            "\u{1f9b5}",
            "\u{1f9b6}",
            "\u{1f440}",
        ],
    },
    EmojiCategory {
        name: "Tiere",
        tab: "\u{1f436}",
        emojis: &[
            "\u{1f436}",
            "\u{1f431}",
            "\u{1f43c}",
            "\u{1f98a}",
            "\u{1f984}",
            "\u{1f42f}",
            "\u{1f43b}",
            "\u{1f437}",
            "\u{1f430}",
            "\u{1f43f}",
            "\u{1f427}",
            "\u{1f981}",
            "\u{1f42d}",
            "\u{1f438}",
            "\u{1f419}",
            "\u{1f41d}",
            "\u{1f98b}",
            "\u{1f42c}",
            "\u{1f433}",
            "\u{1f40d}",
            "\u{1f426}",
            "\u{1f423}",
            "\u{1f42e}",
            "\u{1f98c}",
        ],
    },
    EmojiCategory {
        name: "Essen",
        tab: "\u{1f354}",
        emojis: &[
            "\u{1f354}",
            "\u{1f355}",
            "\u{1f32d}",
            "\u{1f35f}",
            "\u{1f37f}",
            "\u{1f95b}",
            "\u{1f95f}",
            "\u{1f35c}",
            "\u{1f35d}",
            "\u{1f37d}",
            "\u{2615}",
            "\u{1f37a}",
            "\u{1f942}",
            "\u{1f95a}",
            "\u{1f953}",
            "\u{1f35e}",
            "\u{1f950}",
            "\u{1f955}",
            "\u{1f34e}",
            "\u{1f34c}",
            "\u{1f34a}",
            "\u{1f345}",
            "\u{1f951}",
            "\u{1f353}",
            "\u{1f382}",
            "\u{1f36b}",
            "\u{1f366}",
            "\u{1f369}",
            "\u{1f9c1}",
            "\u{1f36d}",
        ],
    },
    EmojiCategory {
        name: "Aktivität",
        tab: "\u{26bd}",
        emojis: &[
            "\u{26bd}",
            "\u{1f3c0}",
            "\u{1f3c8}",
            "\u{1f3be}",
            "\u{1f3af}",
            "\u{1f3ae}",
            "\u{1f3a8}",
            "\u{1f3b5}",
            "\u{1f3b6}",
            "\u{1f3a7}",
            "\u{1f3bb}",
            "\u{1f3b8}",
            "\u{1f3a5}",
            "\u{1f3a9}",
            "\u{1f3c6}",
            "\u{1f3cb}",
            "\u{1f6b4}",
            "\u{26f8}",
            "\u{1f3ca}",
            "\u{26f9}",
            "\u{1f938}",
            "\u{1f939}",
            "\u{1f9d8}",
            "\u{1f6b5}",
        ],
    },
    EmojiCategory {
        name: "Reisen",
        tab: "\u{1f680}",
        emojis: &[
            "\u{1f680}",
            "\u{2708}",
            "\u{1f697}",
            "\u{1f68c}",
            "\u{1f682}",
            "\u{26f5}",
            "\u{1f3d4}",
            "\u{1f5fa}",
            "\u{1f5fc}",
            "\u{1f30d}",
            "\u{1f31e}",
            "\u{1f319}",
            "\u{2b50}",
            "\u{1f320}",
            "\u{26c5}",
            "\u{1f327}",
            "\u{2744}",
            "\u{1f326}",
            "\u{1f3dd}",
            "\u{1f3d6}",
            "\u{1f307}",
            "\u{1f304}",
            "\u{1f3d3}",
            "\u{1f3d9}",
        ],
    },
    EmojiCategory {
        name: "Objekte",
        tab: "\u{1f4bb}",
        emojis: &[
            "\u{1f4bb}",
            "\u{1f4a1}",
            "\u{1f4bc}",
            "\u{1f4da}",
            "\u{1f4d6}",
            "\u{270f}",
            "\u{1f4cb}",
            "\u{1f4c5}",
            "\u{23f0}",
            "\u{1f511}",
            "\u{1f512}",
            "\u{1f527}",
            "\u{1f6e0}",
            "\u{1f529}",
            "\u{1f48a}",
            "\u{1f489}",
            "\u{1f4b0}",
            "\u{1f4b8}",
            "\u{1f3e0}",
            "\u{1f3e2}",
            "\u{1f6bf}",
            "\u{1f6cb}",
            "\u{1f5a8}",
            "\u{1f4de}",
        ],
    },
    EmojiCategory {
        name: "Symbole",
        tab: "\u{2764}",
        emojis: &[
            "\u{2764}",
            "\u{1f9e1}",
            "\u{1f49b}",
            "\u{1f49a}",
            "\u{1f499}",
            "\u{1f49c}",
            "\u{1f5a4}",
            "\u{1f494}",
            "\u{1f4af}",
            "\u{1f525}",
            "\u{2728}",
            "\u{1f31f}",
            "\u{26a1}",
            "\u{1f4a5}",
            "\u{1f4a8}",
            "\u{1f4a2}",
            "\u{1f4a9}",
            "\u{1f6d1}",
            "\u{26a0}",
            "\u{2705}",
            "\u{274c}",
            "\u{2753}",
            "\u{1f51d}",
            "\u{1f504}",
        ],
    },
];

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> (tempdir::TempDir, ChatStore) {
        let dir = tempdir::new(name);
        let path = dir.path().join("chat.db");
        (dir, ChatStore::open(&path).unwrap())
    }

    #[test]
    fn test_password_hash_roundtrip() {
        let salt = random_salt().expect("OS-Zufallsquelle");
        let stored = hash_password("geheim", &salt);
        assert!(verify_password("geheim", &stored));
        assert!(!verify_password("falsch", &stored));
        // Ein anderes Salt (neuer Benutzer) muss einen anderen Hash ergeben.
        let salt2 = random_salt().expect("OS-Zufallsquelle");
        assert_ne!(
            salt.as_slice(),
            salt2.as_slice(),
            "Salte dürfen nicht identisch sein"
        );
        assert_ne!(hash_password("geheim", &salt2), stored);
    }

    #[test]
    fn test_pbkdf2_sha256_testvektoren() {
        // Bekannt Testvektoren für PBKDF2-HMAC-SHA256 (P="password",
        // S="salt", dkLen=32) — sichern die Hand-Implementierung ab.
        let h1 = pbkdf2_sha256(b"password", b"salt", 1);
        assert_eq!(
            hex_encode(&h1),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        let h2 = pbkdf2_sha256(b"password", b"salt", 2);
        assert_eq!(
            hex_encode(&h2),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn test_legacy_hash_noch_verifizierbar() {
        // Abwärtskompatibilität: Hashes im alten Format (salt$hash) müssen
        // weiter verifiziert werden können und als Legacy erkannt werden.
        let salt = [7u8; 16];
        let stored = format!(
            "{}${}",
            hex_encode(&salt),
            hex_encode(&legacy_hash("geheim", &salt))
        );
        assert!(is_legacy_hash(&stored));
        assert!(verify_password("geheim", &stored));
        assert!(!verify_password("falsch", &stored));
        // Das neue Format wird nicht als Legacy erkannt.
        let new_stored = hash_password("geheim", &salt);
        assert!(!is_legacy_hash(&new_stored));
        assert!(verify_password("geheim", &new_stored));
        assert!(!verify_password("falsch", &new_stored));
    }

    #[test]
    fn test_target_key_and_normalization() {
        assert_eq!(ChatTarget::Channel(3).key(), "c3");
        assert_eq!(ChatTarget::direct(7, 2), ChatTarget::Direct(2, 7));
        assert_eq!(ChatTarget::direct(7, 2).key(), "d2:7");
    }

    #[test]
    fn test_store_users_channels_messages() {
        let (_dir, store) = temp_store("chat_store");
        assert!(store.ensure_default_channels().is_ok());
        let channels = store.list_channels().unwrap();
        assert_eq!(channels.len(), 2);
        assert!(store.create_channel("Allgemein").is_ok(), "idempotent");
        assert_eq!(store.list_channels().unwrap().len(), 2);

        assert!(store.register_user("  anna  ", "pass", "Anna M.").is_ok());
        assert!(store.register_user("anna", "pass", "Doppelt").is_err());
        assert!(
            store.register_user("bob", "abc", "").is_err(),
            "Passwort zu kurz"
        );
        assert!(store.register_user("bob", "passwort", "").is_ok());

        let anna_id = store.verify_login("ANNA", "pass").unwrap();
        assert!(store.verify_login("anna", "falsch").is_err());
        assert!(store.verify_login("nobody", "pass").is_err());

        let users = store.list_users().unwrap();
        assert_eq!(users.len(), 2);
        assert_eq!(users[0].username, "anna");

        let ch_id = channels[0].id;
        let att = ChatAttachment::from_bytes("daten.txt".into(), b"Hallo".as_slice());
        store
            .insert_message(
                ChatTarget::Channel(ch_id),
                anna_id,
                "Hallo Team",
                Some(&att),
            )
            .unwrap();
        store
            .insert_message(ChatTarget::Channel(ch_id), anna_id, "Zweite", None)
            .unwrap();
        store
            .insert_message(ChatTarget::direct(anna_id, 2), anna_id, "Psst", None)
            .unwrap();
        assert_eq!(store.message_count().unwrap(), 3);

        let history = store.list_messages(ChatTarget::Channel(ch_id), 0).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].body, "Hallo Team");
        let att = history[0].attachment.as_ref().unwrap();
        assert_eq!(att.name, "daten.txt");
        assert_eq!(att.data().unwrap(), b"Hallo".to_vec());

        let since = history[0].id;
        assert_eq!(
            store
                .list_messages(ChatTarget::Channel(ch_id), since)
                .unwrap()
                .len(),
            1
        );

        let dm = store
            .list_messages(ChatTarget::direct(anna_id, 2), 0)
            .unwrap();
        assert_eq!(dm.len(), 1);
        assert_eq!(dm[0].body, "Psst");

        assert!(store
            .insert_message(ChatTarget::Channel(ch_id), anna_id, "   ", None)
            .is_err());
    }

    #[test]
    fn test_attachment_roundtrip_and_size() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let att = ChatAttachment::from_bytes("bild.png".into(), &data);
        assert_eq!(att.data().unwrap(), data);
        assert!(att.size_bytes() > 0);
    }

    #[test]
    fn test_attachment_size_bytes_exact_mit_padding() {
        // "QQ==" = 1 Byte, "QUI=" = 2 Bytes, "QUJD" = 3 Bytes — die alte
        // Schätzung len*3/4 hätte bei Padding zu groß geschätzt.
        let att = ChatAttachment {
            name: "a".into(),
            data_b64: "QQ==".into(),
        };
        assert_eq!(att.size_bytes(), 1);
        let att = ChatAttachment {
            name: "a".into(),
            data_b64: "QUI=".into(),
        };
        assert_eq!(att.size_bytes(), 2);
        let att = ChatAttachment {
            name: "a".into(),
            data_b64: "QUJD".into(),
        };
        assert_eq!(att.size_bytes(), 3);
    }

    #[test]
    fn test_list_messages_liefert_neueste_500() {
        let (_dir, store) = temp_store("chat_latest");
        let uid = store.register_user("anna", "pass", "").unwrap();
        let ch = store.create_channel("Testkanal").unwrap();
        for i in 0..505 {
            store
                .insert_message(ChatTarget::Channel(ch.id), uid, &format!("msg{i}"), None)
                .unwrap();
        }
        let history = store.list_messages(ChatTarget::Channel(ch.id), 0).unwrap();
        assert_eq!(history.len(), 500);
        // Aufsteigend sortiert, aber die NEUESTEN 500 (msg5..msg504).
        assert_eq!(history[0].body, "msg5");
        assert_eq!(history[499].body, "msg504");
        // since_id-Filter greift weiterhin.
        let first_id = history[0].id;
        let since = store
            .list_messages(ChatTarget::Channel(ch.id), first_id)
            .unwrap();
        assert_eq!(since.len(), 499);
        assert_eq!(since[0].body, "msg6");
    }

    #[test]
    fn test_protocol_serialization_roundtrip() {
        let msgs = vec![
            ClientMsg::Login {
                username: "anna".into(),
                password: "pass".into(),
            },
            ClientMsg::Register {
                username: "anna".into(),
                password: "pass".into(),
                display: "Anna".into(),
            },
            ClientMsg::SendChannel {
                channel_id: 1,
                body: "Hi".into(),
                attachment: None,
            },
            ClientMsg::SendDirect {
                to_user: 2,
                body: "Hey".into(),
                attachment: Some(ChatAttachment::from_bytes("a.txt".into(), b"x")),
            },
            ClientMsg::LoadChannel { channel_id: 1 },
            ClientMsg::LoadDirect { other_user: 2 },
            ClientMsg::CreateChannel { name: "Neu".into() },
        ];
        for msg in msgs {
            let line = serde_json::to_string(&msg).unwrap();
            assert!(!line.contains('\n'));
            let back: ClientMsg = serde_json::from_str(&line).unwrap();
            let line2 = serde_json::to_string(&back).unwrap();
            assert_eq!(line, line2, "Roundtrip stabil für {line}");
        }
        let server = ServerMsg::Message(ChatMessage {
            id: 5,
            target: ChatTarget::Direct(1, 2),
            sender_id: 1,
            body: "mit emoji \u{1f600}".into(),
            attachment: None,
            created_at: "2026-12-10 12:00:00".into(),
        });
        let line = serde_json::to_string(&server).unwrap();
        assert!(!line.contains('\n'));
        let back: ServerMsg = serde_json::from_str(&line).unwrap();
        match back {
            ServerMsg::Message(m) => assert_eq!(m.body, "mit emoji \u{1f600}"),
            other => panic!("Falscher Typ: {other:?}"),
        }
    }

    #[test]
    fn test_emoji_catalog_wellformed() {
        assert!(EMOJI_CATEGORIES.len() >= 5);
        let mut seen = std::collections::HashSet::new();
        for cat in EMOJI_CATEGORIES {
            assert!(!cat.emojis.is_empty());
            assert!(!cat.tab.is_empty());
            for e in cat.emojis {
                assert!(seen.insert(*e), "Duplikat {e} in {}", cat.name);
                assert!(e.chars().count() >= 1);
            }
        }
        assert!(EMOJI_CATEGORIES[0].emojis.contains(&"\u{1f600}"));
    }

    /// Wartet mit Timeout auf das erste Event, das das Praedikat erfuellt.
    fn wait_event(
        client: &ChatClient,
        pred: impl Fn(&ClientEvent) -> bool,
        timeout: std::time::Duration,
    ) -> ClientEvent {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if std::time::Instant::now() > deadline {
                panic!("Erwartetes Chat-Event nicht empfangen (Timeout)");
            }
            match client
                .events
                .recv_timeout(std::time::Duration::from_millis(50))
            {
                Ok(ev) => {
                    if pred(&ev) {
                        return ev;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    panic!("Event-Kanal des Clients wurde geschlossen");
                }
            }
        }
    }

    #[test]
    fn test_host_and_client_loopback_roundtrip() {
        // Freien Port finden (Probedienst kurz oeffnen und wieder schliessen).
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);

        let dir = tempdir::new("loopback");
        let db_path = dir.path().join("chat.db");
        let mut server = start_server(port, &db_path).expect("Server startet");
        assert_eq!(server.port, port);

        let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
        let client = ChatClient::connect(addr).expect("Client verbindet");

        // Registrierung -> AuthOk mit Default-Kanaelen.
        client
            .send(&ClientMsg::Register {
                username: "anna".into(),
                password: "geheim".into(),
                display: "Anna".into(),
            })
            .unwrap();
        let ev = wait_event(
            &client,
            |e| matches!(e, ClientEvent::AuthOk { .. }),
            std::time::Duration::from_secs(5),
        );
        let ClientEvent::AuthOk {
            user_id, channels, ..
        } = ev
        else {
            panic!("AuthOk erwartet");
        };
        assert_eq!(user_id, 1);
        assert!(channels.len() >= 2);

        let channel_id = channels[0].id;

        // Kanalnachricht senden -> als Broadcast selbst empfangen.
        client
            .send(&ClientMsg::SendChannel {
                channel_id,
                body: "Hallo Welt".into(),
                attachment: None,
            })
            .unwrap();
        match wait_event(
            &client,
            |e| matches!(e, ClientEvent::Message(_)),
            std::time::Duration::from_secs(5),
        ) {
            ClientEvent::Message(m) => {
                assert_eq!(m.body, "Hallo Welt");
                assert_eq!(m.sender_id, user_id);
                assert_eq!(m.target, ChatTarget::Channel(channel_id));
            }
            _ => panic!("Message erwartet"),
        }

        // Verlauf laden.
        client.send(&ClientMsg::LoadChannel { channel_id }).unwrap();
        match wait_event(
            &client,
            |e| matches!(e, ClientEvent::History { .. }),
            std::time::Duration::from_secs(5),
        ) {
            ClientEvent::History { target, messages } => {
                assert_eq!(target, ChatTarget::Channel(channel_id));
                assert_eq!(messages.len(), 1);
                assert_eq!(messages[0].body, "Hallo Welt");
            }
            _ => panic!("History erwartet"),
        }

        // Zweiter Client registriert sich; erster Client sieht Online-Status.
        let client2 = ChatClient::connect(addr).expect("Zweiter Client verbindet");
        client2
            .send(&ClientMsg::Register {
                username: "zoe".into(),
                password: "pw1234".into(),
                display: "Zoe".into(),
            })
            .unwrap();
        let _ = wait_event(
            &client2,
            |e| matches!(e, ClientEvent::AuthOk { .. }),
            std::time::Duration::from_secs(5),
        );
        match wait_event(
            &client,
            |e| matches!(e, ClientEvent::UserOnline { online: true, .. }),
            std::time::Duration::from_secs(5),
        ) {
            ClientEvent::UserOnline { user_id, online } => {
                assert_eq!(user_id, 2);
                assert!(online);
            }
            _ => panic!("UserOnline erwartet"),
        }

        // Direktnachricht von Zoe an Anna.
        client2
            .send(&ClientMsg::SendDirect {
                to_user: user_id,
                body: "Hi Anna".into(),
                attachment: None,
            })
            .unwrap();
        match wait_event(
            &client,
            |e| matches!(e, ClientEvent::Message(_)),
            std::time::Duration::from_secs(5),
        ) {
            ClientEvent::Message(m) => {
                assert_eq!(m.body, "Hi Anna");
                assert_eq!(m.target, ChatTarget::direct(user_id, 2));
            }
            _ => panic!("Direktnachricht erwartet"),
        }

        client.shutdown();
        client2.shutdown();
        server.shutdown();
    }
}

/// Minimaler Temp-Dir-Helfer für Tests (kein externes Crate nötig).
#[cfg(test)]
mod tempdir {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    pub struct TempDir(PathBuf);

    impl TempDir {
        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub fn new(name: &str) -> TempDir {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "mindgrid-chat-test-{}-{id}",
            name.replace(['/', '\\', ' '], "_")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("Temp-Verzeichnis erstellbar");
        TempDir(dir)
    }
}
