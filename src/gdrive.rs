//! Sicherung von MindGrid-Backups in Google Drive.
//!
//! OAuth2-Loopback-Flow (Anwendungstyp "Desktop-App" in der Google Cloud
//! Console, Redirect-URI `http://127.0.0.1:<port>/`): Beim Verbinden wird ein
//! lokaler TCP-Listener gestartet, der Browser geöffnet und der Authorization
//! Code über die Loopback-URI empfangen. Danach steht ein Refresh-Token in der
//! Konfiguration und Access-Tokens werden bei Bedarf automatisch erneuert.
//!
//! Verwendet wird nur der Scope `drive.file` — MindGrid sieht damit ausschließlich
//! Dateien, die es selbst erstellt hat.

use serde::Deserialize;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config::GDriveConfig;

/// OAuth2-Autorisierungs-Endpunkt.
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
/// OAuth2-Token-Endpunkt.
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// Drive-Upload-Endpunkt (multipart).
const UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
/// Drive-Datei-Endpunkt (Liste/Meta/ownload/Delete).
const FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
/// Scope: nur Dateien, die MindGrid selbst erstellt.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
/// Prefix der in Drive abgelegten Backup-Archive (siehe backup::BACKUP_PREFIX).
const BACKUP_NAME_PREFIX: &str = "mindgrid-backup-";

/// HTTP-Timeout für API-Aufrufe.
const HTTP_TIMEOUT: Duration = Duration::from_secs(60);
/// Maximale Wartezeit auf den OAuth-Callback im Browser (5 Minuten).
const AUTH_WAIT: Duration = Duration::from_secs(300);

/// Ergebnis der OAuth-Anmeldung.
#[derive(Debug, Clone)]
pub struct GDriveTokens {
    pub access_token: String,
    pub refresh_token: String,
    /// Gültigkeitsdauer des Access-Tokens in Sekunden.
    pub expires_in: u64,
}

/// Ein in Drive liegendes Backup-Archiv.
#[derive(Debug, Clone)]
pub struct RemoteFile {
    pub id: String,
    pub name: String,
    pub created_time: String,
    pub size: u64,
}

/// Aktuelles Unix-Sekunden-Zeitstempel.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Percent-Encoding für Query-Parameter und Form-Felder (RFC 3986, minimal).
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(HTTP_TIMEOUT).build()
}

/// Wandelt einen ureq-Fehler inkl. Response-Body in eine lesbare Meldung um.
fn http_error(context: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, resp) => {
            let mut text = String::new();
            let _ = resp.into_reader().take(500).read_to_string(&mut text);
            let detail = extract_error_message(&text).unwrap_or_else(|| text.trim().to_string());
            format!("{context}: HTTP {code} — {detail}")
        }
        ureq::Error::Transport(t) => format!("{context}: Netzwerkfehler — {}", t.kind()),
    }
}

/// Extrahiert `error.message` aus einer Google-JSON-Fehlerantwort.
fn extract_error_message(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("error")?
        .get("message")?
        .as_str()
        .map(|s| s.to_string())
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: u64,
}

/// Parst die Token-Antwort des OAuth-Endpunkts.
fn parse_token_response(body: &str, want_refresh_token: bool) -> Result<GDriveTokens, String> {
    let parsed: Result<TokenResponse, _> = serde_json::from_str(body);
    match parsed {
        Ok(t) => {
            if want_refresh_token && t.refresh_token.is_none() {
                return Err(
                    "Google hat kein Refresh-Token geliefert (access_type=offline vergessen?)."
                        .into(),
                );
            }
            Ok(GDriveTokens {
                access_token: t.access_token,
                refresh_token: t.refresh_token.unwrap_or_default(),
                expires_in: t.expires_in,
            })
        }
        Err(_) => Err(format!(
            "Token-Antwort konnte nicht gelesen werden: {}",
            body.chars().take(300).collect::<String>()
        )),
    }
}

/// Startet den OAuth2-Loopback-Flow: lokaler Listener, Browser öffnen, Code
/// empfangen und gegen Tokens tauschen. Blockiert, bis der Nutzer im Browser
/// autorisiert (max. 5 Minuten) — im Hintergrund-Thread aufrufen.
pub fn authorize(client_id: &str, client_secret: &str) -> Result<GDriveTokens, String> {
    let client_id = client_id.trim();
    let client_secret = client_secret.trim();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err(
            "Bitte zuerst Client-ID und Client-Secret in den Einstellungen hinterlegen.".into(),
        );
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Lokaler OAuth-Listener konnte nicht gestartet werden: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Lokale Adresse unbekannt: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/");

    let auth_url = format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent",
        url_encode(client_id),
        url_encode(&redirect_uri),
        url_encode(SCOPE),
    );
    if let Err(e) = open::that(&auth_url) {
        return Err(format!(
            "Browser konnte nicht geöffnet werden ({e}). Bitte diese URL manuell öffnen:\n{auth_url}"
        ));
    }

    // Auf den Callback warten (max. AUTH_WAIT, damit der Thread nicht ewig hängt).
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("OAuth-Listener-Modus konnte nicht gesetzt werden: {e}"))?;
    let deadline = std::time::Instant::now() + AUTH_WAIT;
    let code = loop {
        if std::time::Instant::now() >= deadline {
            return Err(
                "Zeitüberschreitung: Anmeldung in Google wurde nicht abgeschlossen (5 Min.)."
                    .into(),
            );
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut buf = [0u8; 8192];
                let n = stream
                    .read(&mut buf)
                    .map_err(|e| format!("OAuth-Callback konnte nicht gelesen werden: {e}"))?;
                let request = String::from_utf8_lossy(&buf[..n]);
                let code = parse_auth_code(&request)
                    .ok_or_else(|| "OAuth-Callback ohne Authorization Code.".to_string())?;
                let html = "<html><body><h3>MindGrid ist mit Google Drive verbunden.</h3>\
                            <p>Dieses Fenster kann geschlossen werden.</p></body></html>";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                break code;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(format!("OAuth-Listener-Fehler: {e}")),
        }
    };

    // Authorization Code gegen Tokens tauschen.
    let agent = http_agent();
    let resp = agent
        .post(TOKEN_URL)
        .send_form(&[
            ("code", code.as_str()),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .map_err(|e| http_error("Token-Austausch fehlgeschlagen", e))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Token-Antwort konnte nicht gelesen werden: {e}"))?;
    parse_token_response(&body, true)
}

/// Extrahiert den `code`-Parameter aus der HTTP-Request-Zeile des Callbacks.
fn parse_auth_code(request: &str) -> Option<String> {
    let line = request.lines().next()?;
    let path = line.split_whitespace().nth(1)?;
    let query = path.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "code" {
                return url_decode(v);
            }
        }
    }
    None
}

/// Dekodiert percent-encodierte Werte (nur für den OAuth-Code nötig).
fn url_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            let v = u8::from_str_radix(hex, 16).ok()?;
            out.push(v);
            i += 3;
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// Marker-Präfix, wenn Google das Refresh-Token abgelehnt hat (z. B. Zugriff
/// entzogen). Die UI trennt dann automatisch die Verbindung.
pub const ERR_INVALID_GRANT: &str = "invalid_grant";

/// Baut die Fehlermeldung für eine fehlgeschlagene Token-Erneuerung.
fn refresh_error_message(code: u16, body: &str) -> String {
    if body.contains(ERR_INVALID_GRANT) {
        format!(
            "{ERR_INVALID_GRANT}: Refresh-Token wurde von Google abgelehnt (Zugriff entzogen oder Secret geändert) — bitte neu verbinden."
        )
    } else {
        let detail = extract_error_message(body).unwrap_or_else(|| body.trim().to_string());
        format!("Token-Erneuerung fehlgeschlagen: HTTP {code} — {detail}")
    }
}

/// Erneuert den Access-Token per Refresh-Token. Liefert (access_token, expires_in).
pub fn refresh_access_token(
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
) -> Result<(String, u64), String> {
    let agent = http_agent();
    let resp = agent
        .post(TOKEN_URL)
        .send_form(&[
            ("client_id", client_id.trim()),
            ("client_secret", client_secret.trim()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .map_err(|e| match e {
            ureq::Error::Status(code, resp) => {
                let mut body = String::new();
                let _ = resp.into_reader().take(1000).read_to_string(&mut body);
                refresh_error_message(code, &body)
            }
            other => http_error("Token-Erneuerung fehlgeschlagen", other),
        })?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Token-Antwort konnte nicht gelesen werden: {e}"))?;
    let tokens = parse_token_response(&body, false)?;
    Ok((tokens.access_token, tokens.expires_in))
}

/// Liefert einen gültigen Access-Token; erneuert ihn bei Bedarf.
/// Rückgabe: (Access-Token, Ablaufzeitpunkt als Unix-Sekunden).
pub fn valid_access_token(cfg: &GDriveConfig) -> Result<(String, u64), String> {
    if !cfg.access_token.is_empty() && now_secs() + 60 < cfg.access_token_expires_at {
        return Ok((cfg.access_token.clone(), cfg.access_token_expires_at));
    }
    if !cfg.is_connected() {
        return Err("Nicht mit Google Drive verbunden — bitte zuerst verbinden.".into());
    }
    if !cfg.has_credentials() {
        return Err("Client-ID/Client-Secret fehlen in den Einstellungen.".into());
    }
    let (token, expires_in) =
        refresh_access_token(&cfg.client_id, &cfg.client_secret, &cfg.refresh_token)?;
    Ok((token, now_secs() + expires_in))
}

/// Baut den Body einer multipart/related-Upload-Anfrage.
pub fn build_multipart_body(boundary: &str, name: &str, mime: &str, content: &[u8]) -> Vec<u8> {
    let meta = format!(
        "{{\"name\":\"{}\",\"mimeType\":\"{}\"}}",
        name.replace('\\', "\\\\").replace('"', "\\\""),
        mime
    );
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Lädt eine Datei (z. B. ein Backup-ZIP) nach Google Drive hoch.
/// Liefert die Drive-File-ID.
pub fn upload_file(token: &str, name: &str, content: &[u8]) -> Result<String, String> {
    let boundary = format!("mindgrid{}", now_secs());
    let body = build_multipart_body(&boundary, name, "application/zip", content);
    let url = format!("{UPLOAD_URL}?uploadType=multipart");
    let agent = http_agent();
    let resp = agent
        .post(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set(
            "Content-Type",
            &format!("multipart/related; boundary={boundary}"),
        )
        .send_bytes(&body)
        .map_err(|e| http_error("Drive-Upload fehlgeschlagen", e))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Upload-Antwort konnte nicht gelesen werden: {e}"))?;
    parse_file_id(&text).ok_or_else(|| {
        format!(
            "Upload-Antwort ohne Datei-ID: {}",
            &text[..text.len().min(300)]
        )
    })
}

/// Extrahiert die Datei-ID aus einer Drive-API-Antwort.
fn parse_file_id(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("id")?.as_str().map(|s| s.to_string())
}

#[derive(Deserialize)]
struct FileListResponse {
    #[serde(default)]
    files: Vec<FileEntry>,
}

#[derive(Deserialize)]
struct FileEntry {
    id: String,
    name: String,
    #[serde(default, rename = "createdTime")]
    created_time: Option<String>,
    #[serde(default)]
    size: Option<String>,
}

/// Parst die Antwort der Datei-Liste.
fn parse_file_list(json: &str) -> Result<Vec<RemoteFile>, String> {
    let parsed: FileListResponse =
        serde_json::from_str(json).map_err(|e| format!("Drive-Antwort unlesbar: {e}"))?;
    Ok(parsed
        .files
        .into_iter()
        .map(|f| RemoteFile {
            id: f.id,
            name: f.name,
            created_time: f.created_time.unwrap_or_default(),
            size: f.size.and_then(|s| s.parse().ok()).unwrap_or(0),
        })
        .collect())
}

/// Listet alle von MindGrid in Drive abgelegten Backup-Archive (neueste zuerst).
pub fn list_backups(token: &str) -> Result<Vec<RemoteFile>, String> {
    let q = format!(
        "name contains '{BACKUP_NAME_PREFIX}' and mimeType = 'application/zip' and trashed = false"
    );
    let url = format!(
        "{FILES_URL}?q={}&fields=files(id,name,createdTime,size)&orderBy=createdTime%20desc&pageSize=100",
        url_encode(&q)
    );
    let agent = http_agent();
    let resp = agent
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| http_error("Drive-Liste konnte nicht geladen werden", e))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Drive-Antwort konnte nicht gelesen werden: {e}"))?;
    parse_file_list(&text)
}

/// Lädt eine Datei aus Drive herunter.
pub fn download_file(token: &str, id: &str) -> Result<Vec<u8>, String> {
    let url = format!("{FILES_URL}/{}?alt=media", url_encode(id));
    let agent = http_agent();
    let resp = agent
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| http_error("Drive-Download fehlgeschlagen", e))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Drive-Download konnte nicht gelesen werden: {e}"))?;
    Ok(bytes)
}

/// Löscht eine Datei aus Drive (verschiebt sie in den Papierkorb).
pub fn delete_file(token: &str, id: &str) -> Result<(), String> {
    let url = format!("{FILES_URL}/{}", url_encode(id));
    let agent = http_agent();
    agent
        .delete(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| http_error("Drive-Löschung fehlgeschlagen", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode_sonderzeichen() {
        assert_eq!(url_encode("a b&c=d?"), "a%20b%26c%3Dd%3F");
        assert_eq!(url_encode("plain-Text_1.0~"), "plain-Text_1.0~");
    }

    #[test]
    fn parse_auth_code_aus_request() {
        let req =
            "GET /?code=4/0AX4XfW-abc123&scope=drive.file HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(parse_auth_code(req), Some("4/0AX4XfW-abc123".to_string()));
        assert_eq!(
            parse_auth_code("GET /?error=access_denied HTTP/1.1\r\n"),
            None
        );
    }

    #[test]
    fn parse_token_response_mit_refresh() {
        let body = r#"{"access_token":"ya29.token","refresh_token":"1//ref","expires_in":3600,"token_type":"Bearer"}"#;
        let t = parse_token_response(body, true).unwrap();
        assert_eq!(t.access_token, "ya29.token");
        assert_eq!(t.refresh_token, "1//ref");
        assert_eq!(t.expires_in, 3600);
    }

    #[test]
    fn parse_token_response_ohne_refresh_schlaegt_beim_login_fehl() {
        let body = r#"{"access_token":"ya29.token","expires_in":3600}"#;
        assert!(parse_token_response(body, true).is_err());
        // Beim Refresh ist ein fehlendes Refresh-Token dagegen ok.
        assert!(parse_token_response(body, false).is_ok());
    }

    #[test]
    fn multipart_body_enthaelt_metadaten_und_inhalt() {
        let body = build_multipart_body(
            "BOUND",
            "mindgrid-backup-1.zip",
            "application/zip",
            b"ZIPDATA",
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--BOUND\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{\"name\":\"mindgrid-backup-1.zip\",\"mimeType\":\"application/zip\"}"));
        assert!(text.contains("Content-Type: application/zip\r\n\r\nZIPDATA\r\n--BOUND--\r\n"));
    }

    #[test]
    fn multipart_escaped_name() {
        let body = build_multipart_body("B", "a\"b\\c.zip", "application/zip", b"x");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("\"name\":\"a\\\"b\\\\c.zip\""));
    }

    #[test]
    fn parse_file_list_sortiert_vom_server() {
        let json = r#"{"files":[{"id":"1","name":"mindgrid-backup-20260101-120000.zip","createdTime":"2026-01-01T12:00:00.000Z","size":"12345"},{"id":"2","name":"mindgrid-backup-20260102-120000.zip","createdTime":"2026-01-02T12:00:00.000Z","size":"23456"}]}"#;
        let files = parse_file_list(json).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].id, "1");
        assert_eq!(files[0].size, 12345);
        assert_eq!(files[1].created_time, "2026-01-02T12:00:00.000Z");
    }

    #[test]
    fn parse_file_id_aus_json() {
        assert_eq!(
            parse_file_id(r#"{"id":"abc123"}"#),
            Some("abc123".to_string())
        );
        assert_eq!(parse_file_id(r#"{"error":{"message":"x"}}"#), None);
    }

    #[test]
    fn refresh_error_erkennt_invalid_grant() {
        let body = r#"{"error":"invalid_grant","error_description":"Token has been revoked."}"#;
        let msg = refresh_error_message(400, body);
        assert!(msg.starts_with(ERR_INVALID_GRANT), "msg war: {msg}");
        let other = refresh_error_message(400, r#"{"error":{"message":"bad client"}}"#);
        assert!(other.contains("bad client"), "msg war: {other}");
    }

    #[test]
    fn gdrive_config_helpers() {
        let mut cfg = GDriveConfig::default();
        assert!(!cfg.is_connected());
        assert!(!cfg.has_credentials());
        cfg.refresh_token = "r".into();
        assert!(cfg.is_connected());
        cfg.client_id = "id".into();
        cfg.client_secret = "secret".into();
        assert!(cfg.has_credentials());
    }
}
