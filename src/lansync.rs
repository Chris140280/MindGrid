//! LAN-Sync (P2P): Notizen zwischen zwei MindGrid-Instanzen im lokalen Netz
//! abgleichen — im Stil des Team-Chats (newline-delimited JSON über TCP),
//! aber als schlankes v1-Protokoll ohne Login/Mehrbenutzer-Verwaltung.
//!
//! Ablauf: Beide Seiten tauschen ihre VOLLSTÄNDIGEN Notizstände aus
//! (SyncMsg::Hello) und merge'n last-writer-wins über `updated_at`
//! (uniformes ISO-Format, lexikografisch vergleichbarer String).
//! Anhänge und Wiki-Artikel sind in v1 bewusst NICHT enthalten.
//! Löschungen werden über Tombstones (Tabelle `sync_tombstones`) propagiert:
//! Eine gelöschte Notiz ersteht nicht wieder auf — es sei denn, die
//! Gegenstelle hat einen NEUEREN Stand; dann gewinnt dieser per LWW.
//! Tombstones wirken nur auf Notizen mit passender `created_at`
//! (Identitätsmerkmal), sodass ID-Kollisionen keine fremden Notizen
//! löschen.
//! Bekannte Grenze: kollidierende Notiz-IDs zweier Instanzen werden per
//! LWW aufgelöst (der neuere Stand gewinnt) — eine Instanz-IDs-Namespace
//! wäre eine Erweiterung für eine spätere Version.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::db::NoteDb;

/// Standard-Port des LAN-Sync (bewusst Abstand zum Team-Chat 48765/48766).
pub const DEFAULT_SYNC_PORT: u16 = 47833;
/// Lese-Limit pro Nachricht (Notiz-Dumps können groß sein).
const MAX_SYNC_BYTES: usize = 64 * 1024 * 1024;

/// Eine Notiz im Sync-Austauschformat (Strings statt chrono-Typen,
/// damit das JSON stabil und versionsunabhängig bleibt).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncNote {
    pub id: i64,
    pub note_date: String,
    pub note_time: String,
    pub symbol: String,
    pub content: String,
    pub author: String,
    pub code_language: String,
    /// Erstellungszeitpunkt — dient zusammen mit der ID als
    /// Identitätsmerkmal, damit Tombstones bei ID-Kollisionen nicht
    /// fremde Notizen treffen. `#[serde(default)]` hält das Format zu
    /// älteren Peers kompatibel (dort leer).
    #[serde(default)]
    pub created_at: String,
    pub updated_at: String,
}

/// Eine Lösch-Marke (Tombstone) im Sync-Austauschformat: Verhindert, dass
/// eine gelöschte Notiz durch einen alten Stand der Gegenstelle
/// wiederaufersteht. Wirkt nur auf Notizen mit passender `created_at`
/// (Identität), nicht auf fremde Notizen mit kollidierender ID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncTombstone {
    pub note_id: i64,
    pub deleted_at: String,
    #[serde(default)]
    pub created_at: String,
}

/// Protokoll-Nachrichten (eine JSON-Zeile pro Nachricht).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMsg {
    /// Vollständiger Notizstand der sendenden Instanz.
    Hello {
        instance: String,
        notes: Vec<SyncNote>,
        /// Lösch-Marken; `#[serde(default)]` hält das Protokoll zu älteren
        /// Peer-Versionen ohne dieses Feld kompatibel.
        #[serde(default)]
        deleted: Vec<SyncTombstone>,
    },
    /// Abschluss-Meldung des Hosts an den Client.
    Done { received: usize, merged: usize },
}

/// Ereignisse, die der Sync-Thread an die UI meldet.
#[derive(Debug, Clone)]
pub enum SyncEvent {
    Log(String),
    Finished {
        merged: usize,
        error: Option<String>,
    },
}

fn log(events: &Sender<SyncEvent>, msg: String) {
    let _ = events.send(SyncEvent::Log(msg));
}

/// Liest genau eine Protokoll-Zeile (mit Größenlimit gegen DoS).
fn read_msg(reader: &mut BufReader<TcpStream>) -> Result<SyncMsg, String> {
    let mut line = String::new();
    // +2: Zeileninhalt bis MAX_SYNC_BYTES plus Newline ist noch zulässig;
    // erst wenn das Limit ohne Zeilenende erreicht wird, ist die
    // Nachricht zu groß (vermeidet einen Off-by-one am Limit).
    let mut limited = reader.by_ref().take(MAX_SYNC_BYTES as u64 + 2);
    match limited.read_line(&mut line) {
        Ok(0) => Err("Verbindung wurde geschlossen.".to_string()),
        Ok(n) if n > MAX_SYNC_BYTES + 1 => {
            Err("Nachricht überschreitet das Größenlimit.".to_string())
        }
        Ok(_) => {
            serde_json::from_str(line.trim()).map_err(|e| format!("Ungültige Sync-Nachricht: {e}"))
        }
        Err(e) => Err(format!("Lesen fehlgeschlagen: {e}")),
    }
}

fn write_msg(stream: &mut TcpStream, msg: &SyncMsg) -> Result<(), String> {
    let line = serde_json::to_string(msg).map_err(|e| format!("JSON failed: {e}"))?;
    stream
        .write_all(format!("{line}\n").as_bytes())
        .map_err(|e| format!("Senden fehlgeschlagen: {e}"))
}

/// Host-Modus: Lauscht auf `port` und bedient eingehende Sync-Verbindungen
/// nacheinander, bis `shutdown` gesetzt wird. Läuft in einem eigenen Thread.
pub fn run_host(
    port: u16,
    db_path: PathBuf,
    instance: String,
    events: Sender<SyncEvent>,
    shutdown: Arc<AtomicBool>,
) {
    let result = run_host_inner(port, db_path, instance, &events, &shutdown);
    if let Err(e) = result {
        let _ = events.send(SyncEvent::Finished {
            merged: 0,
            error: Some(e),
        });
    }
}

fn run_host_inner(
    port: u16,
    db_path: PathBuf,
    instance: String,
    events: &Sender<SyncEvent>,
    shutdown: &Arc<AtomicBool>,
) -> Result<(), String> {
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("Sync-Port {port} konnte nicht geöffnet werden: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Sync-Port konnte nicht konfiguriert werden: {e}"))?;
    log(events, format!("Host lauscht auf Port {port} …"));

    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, addr)) => {
                log(events, format!("Verbindung von {addr} …"));
                if let Err(e) = serve_connection(stream, &db_path, &instance, events, true) {
                    log(events, format!("Sync mit {addr} fehlgeschlagen: {e}"));
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                if shutdown.load(Ordering::SeqCst) {
                    break;
                }
                log(events, format!("Accept-Fehler: {e}"));
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    log(events, "Host beendet.".to_string());
    Ok(())
}

/// Bedient EINE Sync-Verbindung. Im Host-Modus (`is_host = true`) wird nach
/// dem Merge der eigene Stand zurückgeschickt; im Client-Modus läuft die
/// Gegenstelle unter `run_client`.
fn serve_connection(
    mut stream: TcpStream,
    db_path: &Path,
    instance: &str,
    events: &Sender<SyncEvent>,
    is_host: bool,
) -> Result<(), String> {
    // WICHTIG (Windows): Sockets, die von einem non-blocking Listener
    // akzeptiert werden, erben unter Windows den Non-Blocking-Modus —
    // reads würden dann sofort mit WSAEWOULDBLOCK (10035) fehlschlagen.
    // Explizit auf blocking schalten.
    stream
        .set_nonblocking(false)
        .map_err(|e| format!("Socket-Konfiguration fehlgeschlagen: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    // Write-Timeout, damit ein hängender Peer den (sequenziellen) Host
    // nicht dauerhaft blockiert.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(120)));
    let mut reader = BufReader::new(
        stream
            .try_clone()
            .map_err(|e| format!("Stream-Klonen fehlgeschlagen: {e}"))?,
    );

    let db = NoteDb::open(db_path)?;
    // Eigener Stand VOR dem Merge (saubere Tausch-Semantik).
    let own_notes = db.get_all_notes_for_sync()?;
    let own_tombstones = db.get_sync_tombstones()?;

    // 1) Hello der Gegenstelle empfangen und merge'n.
    let (peer_instance, peer_notes, peer_tombstones) = match read_msg(&mut reader)? {
        SyncMsg::Hello {
            instance,
            notes,
            deleted,
        } => (instance, notes, deleted),
        SyncMsg::Done { .. } => return Err("Unerwartete Done-Nachricht.".to_string()),
    };
    log(
        events,
        format!(
            "{peer_instance}: {} Notiz(en) empfangen …",
            peer_notes.len()
        ),
    );
    let outcome = db.merge_sync_batch(&peer_notes, &peer_tombstones)?;
    for warning in &outcome.errors {
        log(events, format!("Sync-Warnung: {warning}"));
    }
    let merged = outcome.merged + outcome.deleted;
    log(
        events,
        format!(
            "{} Notiz(en) übernommen/aktualisiert, {} gelöscht.",
            outcome.merged, outcome.deleted
        ),
    );

    // 2) Eigener Stand zurückschicken (Host) bzw. Done erwarten (Client).
    if is_host {
        write_msg(
            &mut stream,
            &SyncMsg::Hello {
                instance: instance.to_string(),
                notes: own_notes,
                deleted: own_tombstones,
            },
        )?;
        write_msg(
            &mut stream,
            &SyncMsg::Done {
                received: peer_notes.len(),
                merged,
            },
        )?;
        let _ = events.send(SyncEvent::Finished {
            merged,
            error: None,
        });
    }
    Ok(())
}

/// Client-Modus: Verbindet sich zu einem Host, tauscht die Notizstände aus
/// und meldet das Ergebnis als SyncEvent::Finished. Läuft in einem eigenen
/// Thread.
pub fn run_client(addr: String, db_path: PathBuf, instance: String, events: Sender<SyncEvent>) {
    let result = run_client_inner(&addr, &db_path, &instance, &events);
    match result {
        Ok(merged) => {
            let _ = events.send(SyncEvent::Finished {
                merged,
                error: None,
            });
        }
        Err(e) => {
            let _ = events.send(SyncEvent::Finished {
                merged: 0,
                error: Some(e),
            });
        }
    }
}

fn run_client_inner(
    addr: &str,
    db_path: &Path,
    instance: &str,
    events: &Sender<SyncEvent>,
) -> Result<usize, String> {
    let mut stream = TcpStream::connect(addr)
        .map_err(|e| format!("Verbindung zu {addr} fehlgeschlagen: {e}"))?;
    stream
        .set_nonblocking(false)
        .map_err(|e| format!("Socket-Konfiguration fehlgeschlagen: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    // Write-Timeout, damit ein hängender Peer den (sequenziellen) Host
    // nicht dauerhaft blockiert.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(120)));
    let mut reader = BufReader::new(
        stream
            .try_clone()
            .map_err(|e| format!("Stream-Klonen fehlgeschlagen: {e}"))?,
    );
    log(events, format!("Verbunden mit {addr} …"));

    let db = NoteDb::open(db_path)?;
    let own_notes = db.get_all_notes_for_sync()?;
    let own_tombstones = db.get_sync_tombstones()?;
    write_msg(
        &mut stream,
        &SyncMsg::Hello {
            instance: instance.to_string(),
            notes: own_notes,
            deleted: own_tombstones,
        },
    )?;

    // Hello des Hosts empfangen und merge'n.
    let (peer_instance, peer_notes, peer_tombstones) = match read_msg(&mut reader)? {
        SyncMsg::Hello {
            instance,
            notes,
            deleted,
        } => (instance, notes, deleted),
        SyncMsg::Done { .. } => return Err("Unerwartete Done-Nachricht.".to_string()),
    };
    log(
        events,
        format!(
            "{peer_instance}: {} Notiz(en) empfangen …",
            peer_notes.len()
        ),
    );
    let outcome = db.merge_sync_batch(&peer_notes, &peer_tombstones)?;
    for warning in &outcome.errors {
        log(events, format!("Sync-Warnung: {warning}"));
    }
    let merged = outcome.merged + outcome.deleted;

    // Done des Hosts abwarten (mit dessen Merge-Statistik).
    match read_msg(&mut reader)? {
        SyncMsg::Done {
            received,
            merged: host_merged,
        } => {
            log(
                events,
                format!("Host meldet: {received} empfangen, {host_merged} übernommen."),
            );
        }
        SyncMsg::Hello { .. } => return Err("Unerwartete zweite Hello-Nachricht.".to_string()),
    }
    log(
        events,
        format!("Sync abgeschlossen: {merged} eigene Übernahmen."),
    );
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "mindgrid_lansync_test_{}_{}_{}.db",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0)
        ))
    }

    #[test]
    fn sync_note_json_roundtrip() {
        let note = SyncNote {
            id: 42,
            note_date: "2026-12-06".to_string(),
            note_time: "08:15:00".to_string(),
            symbol: "📝".to_string(),
            content: "Test mit Umlauten: äöü".to_string(),
            author: "tester".to_string(),
            code_language: String::new(),
            created_at: "2026-12-06 08:00:00.000".to_string(),
            updated_at: "2026-12-06 08:15:00.000".to_string(),
        };
        let json = serde_json::to_string(&note).expect("serialize");
        let back: SyncNote = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(note, back);
    }

    #[test]
    fn sync_msg_roundtrip() {
        let msg = SyncMsg::Hello {
            instance: "PC-A".to_string(),
            notes: vec![],
            deleted: vec![SyncTombstone {
                note_id: 7,
                deleted_at: "2026-12-06 08:15:00.000".to_string(),
                created_at: "2026-12-06 08:00:00.000".to_string(),
            }],
        };
        let json = serde_json::to_string(&msg).expect("serialize");
        let back: SyncMsg = serde_json::from_str(&json).expect("deserialize");
        match back {
            SyncMsg::Hello {
                instance,
                notes,
                deleted,
            } => {
                assert_eq!(instance, "PC-A");
                assert!(notes.is_empty());
                assert_eq!(deleted.len(), 1);
                assert_eq!(deleted[0].note_id, 7);
            }
            _ => panic!("falsche Variante"),
        }
    }

    /// Abwärtskompatibilität: Ein Hello OHNE `deleted`-Feld (ältere
    /// Peer-Version) muss noch lesbar sein.
    #[test]
    fn sync_msg_hello_without_deleted_field_is_accepted() {
        let json = r#"{"Hello":{"instance":"PC-alt","notes":[]}}"#;
        let back: SyncMsg = serde_json::from_str(json).expect("deserialize");
        match back {
            SyncMsg::Hello { deleted, .. } => assert!(deleted.is_empty()),
            _ => panic!("falsche Variante"),
        }
    }

    /// End-to-End: Host (DB A) und Client (DB B) tauschen über echtes TCP
    /// ihre Notizstände aus — danach müssen BEIDE Datenbanken beide Notizen
    /// enthalten (Konvergenz).
    #[test]
    fn host_client_end_to_end_converges() {
        let path_a = temp_path("a");
        let path_b = temp_path("b");

        // A erhält Notiz 1, B erhält Notiz 2 (unterschiedliche Inhalte).
        // WICHTIG: disjunkte IDs — frisch angelegte DBs vergeben sonst beide
        // id=1, und die (dokumentierte) ID-Kollision würde per LWW eine
        // Notiz überschreiben statt beide zu vereinen.
        {
            let mut db_a = NoteDb::open(&path_a).expect("open a");
            let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
            let t = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
            db_a.insert_note(d, t, "📝", "Notiz von A", "a", "")
                .expect("insert a");
        }
        {
            let mut db_b = NoteDb::open(&path_b).expect("open b");
            let d = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
            let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
            // Zwei Dummy-Notizen anlegen und löschen: AUTOINCREMENT zählt
            // weiter, die echte Notiz bekommt dadurch id=3 (disjunkt zu A).
            let dummy1 = db_b
                .insert_note(d, t, "📝", "dummy", "b", "")
                .expect("dummy1");
            let dummy2 = db_b
                .insert_note(d, t, "📝", "dummy", "b", "")
                .expect("dummy2");
            db_b.delete_note(dummy1).expect("del1");
            db_b.delete_note(dummy2).expect("del2");
            db_b.insert_note(d, t, "📌", "Notiz von B", "b", "")
                .expect("insert b");
        }

        // Freien Port finden (kurz binden und wieder freigeben).
        let port = {
            let l = TcpListener::bind(("127.0.0.1", 0)).expect("bind 0");
            l.local_addr().expect("addr").port()
        };

        // Host auf DB A starten.
        let shutdown = Arc::new(AtomicBool::new(false));
        let (host_tx, host_rx) = std::sync::mpsc::channel();
        let host_shutdown = Arc::clone(&shutdown);
        let host_path = path_a.clone();
        let host = thread::spawn(move || {
            run_host(port, host_path, "PC-A".to_string(), host_tx, host_shutdown);
        });
        thread::sleep(Duration::from_millis(400));

        // Client von DB B aus abgleichen (blockierend).
        let (client_tx, client_rx) = std::sync::mpsc::channel();
        run_client(
            format!("127.0.0.1:{port}"),
            path_b.clone(),
            "PC-B".to_string(),
            client_tx,
        );

        // Host stoppen und aufräumen.
        shutdown.store(true, Ordering::SeqCst);
        let _ = host.join();

        // Debug-Ausgabe der Event-Logs bei Fehlschlag.
        let host_logs: Vec<String> = host_rx.try_iter().map(|e| format!("{e:?}")).collect();
        let client_logs: Vec<String> = client_rx.try_iter().map(|e| format!("{e:?}")).collect();
        eprintln!("HOST: {:?}", host_logs);
        eprintln!("CLIENT: {:?}", client_logs);

        // Konvergenz: beide DBs enthalten jetzt beide Notizinhalte.
        let db_a = NoteDb::open(&path_a).expect("reopen a");
        let db_b = NoteDb::open(&path_b).expect("reopen b");
        let notes_a = db_a.get_all_notes_for_sync().expect("export a");
        let notes_b = db_b.get_all_notes_for_sync().expect("export b");
        let contents_a: Vec<&str> = notes_a.iter().map(|n| n.content.as_str()).collect();
        let contents_b: Vec<&str> = notes_b.iter().map(|n| n.content.as_str()).collect();
        assert!(
            contents_a.contains(&"Notiz von A"),
            "A hat eigene Notiz: {contents_a:?}"
        );
        assert!(
            contents_a.contains(&"Notiz von B"),
            "A hat B's Notiz: {contents_a:?}"
        );
        assert!(
            contents_b.contains(&"Notiz von A"),
            "B hat A's Notiz: {contents_b:?}"
        );
        assert!(
            contents_b.contains(&"Notiz von B"),
            "B hat eigene Notiz: {contents_b:?}"
        );

        let _ = std::fs::remove_file(&path_a);
        let _ = std::fs::remove_file(&path_b);
    }

    /// Führt einen vollständigen Host/Client-Sync zwischen zwei DB-Dateien
    /// aus (Host = erste Datei, Client = zweite).
    fn sync_round(path_host: &Path, path_client: &Path) {
        // Freien Port finden (kurz binden und wieder freigeben).
        let port = {
            let l = TcpListener::bind(("127.0.0.1", 0)).expect("bind 0");
            l.local_addr().expect("addr").port()
        };
        let shutdown = Arc::new(AtomicBool::new(false));
        let (host_tx, _host_rx) = std::sync::mpsc::channel();
        let host_shutdown = Arc::clone(&shutdown);
        let host_path = path_host.to_path_buf();
        let host = thread::spawn(move || {
            run_host(port, host_path, "PC-A".to_string(), host_tx, host_shutdown);
        });
        thread::sleep(Duration::from_millis(400));

        let (client_tx, _client_rx) = std::sync::mpsc::channel();
        run_client(
            format!("127.0.0.1:{port}"),
            path_client.to_path_buf(),
            "PC-B".to_string(),
            client_tx,
        );

        shutdown.store(true, Ordering::SeqCst);
        let _ = host.join();
    }

    /// End-to-End: Eine auf dem Host gelöschte Notiz muss nach dem nächsten
    /// Sync auch auf dem Client verschwunden sein — und auf dem Host nicht
    /// durch den (noch alten) Stand des Clients wiederauferstehen.
    #[test]
    fn deletion_propagates_and_does_not_resurrect() {
        let path_a = temp_path("del_a");
        let path_b = temp_path("del_b");

        // Notiz auf A anlegen.
        let note_id = {
            let mut db_a = NoteDb::open(&path_a).expect("open a");
            let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
            let t = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
            db_a.insert_note(d, t, "📝", "flüchtige Notiz", "a", "")
                .expect("insert")
        };

        // Runde 1: Sync → B bekommt die Notiz.
        sync_round(&path_a, &path_b);
        {
            let db_b = NoteDb::open(&path_b).expect("open b");
            assert_eq!(db_b.get_all_notes_for_sync().expect("export b").len(), 1);
        }

        // A löscht die Notiz.
        {
            let mut db_a = NoteDb::open(&path_a).expect("reopen a");
            db_a.delete_note(note_id).expect("delete");
        }

        // Runde 2: Sync → B muss die Notiz verlieren, A sie nicht
        // zurückbekommen (B schickt seinen alten Stand noch mit).
        sync_round(&path_a, &path_b);
        let db_a = NoteDb::open(&path_a).expect("reopen a");
        let db_b = NoteDb::open(&path_b).expect("reopen b");
        assert!(
            db_a.get_all_notes_for_sync().expect("export a").is_empty(),
            "A darf die gelöschte Notiz nicht wiederbekommen"
        );
        assert!(
            db_b.get_all_notes_for_sync().expect("export b").is_empty(),
            "B muss die Löschung übernehmen"
        );

        let _ = std::fs::remove_file(&path_a);
        let _ = std::fs::remove_file(&path_b);
    }
}
