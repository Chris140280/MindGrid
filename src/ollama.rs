//! Lokale KI via Ollama (HTTP-API, Standard http://localhost:11434).
//! Alle Netzwerk-Funktionen sind blockierend — nur aus Hintergrund-Threads
//! aufrufen (die UI entkoppelt über Channels, wie Update-Check/gdrive).
//! Es kommt keine neue Dependency hinzu: ureq + serde_json sind vorhanden.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

/// Standard-Basis-URL einer lokalen Ollama-Instanz.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
/// Kurzer Connect-Timeout, damit „Ollama läuft nicht“ schnell meldbar ist.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Lokale LLMs können Minuten brauchen — großzügiges Lese-Timeout.
const READ_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<TagsModel>,
}

#[derive(Debug, Deserialize)]
struct TagsModel {
    name: String,
}

/// Eine Chat-Nachricht für /api/chat (Mehrturn-Konversation).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct VersionResponse {
    version: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        .build()
}

/// Normalisiert die Basis-URL (leer → Standard, trailing Slashes entfernt).
fn base(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        DEFAULT_OLLAMA_URL.to_string()
    } else {
        trimmed.trim_end_matches('/').to_string()
    }
}

fn http_error(context: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, resp) => {
            let mut text = String::new();
            let _ = resp.into_reader().take(500).read_to_string(&mut text);
            format!("{context}: HTTP {code} — {}", text.trim())
        }
        ureq::Error::Transport(t) => {
            format!("{context}: Ollama nicht erreichbar ({t}) — läuft „ollama serve“?")
        }
    }
}

/// Listet die installierten Modelle (GET /api/tags).
pub fn list_models(url: &str) -> Result<Vec<String>, String> {
    let resp = agent()
        .get(&format!("{}/api/tags", base(url)))
        .call()
        .map_err(|e| http_error("Modelle konnten nicht geladen werden", e))?;
    let tags: TagsResponse = resp
        .into_json()
        .map_err(|e| format!("Ollama-Antwort unlesbar: {e}"))?;
    Ok(tags.models.into_iter().map(|m| m.name).collect())
}

/// Fragt die Ollama-Version ab (GET /api/version) — dient als
/// Erreichbarkeits-/Statusprüfung.
pub fn version(url: &str) -> Result<String, String> {
    let resp = agent()
        .get(&format!("{}/api/version", base(url)))
        .call()
        .map_err(|e| http_error("Ollama nicht erreichbar", e))?;
    let out: VersionResponse = resp
        .into_json()
        .map_err(|e| format!("Ollama-Antwort unlesbar: {e}"))?;
    Ok(out.version)
}

/// Sendet einen kompletten Chat-Verlauf an /api/chat (nicht-streamend)
/// und gibt die Assistenten-Antwort zurück.
pub fn chat(url: &str, model: &str, messages: &[ChatMessage]) -> Result<String, String> {
    let resp = agent()
        .post(&format!("{}/api/chat", base(url)))
        .send_json(ChatRequest {
            model,
            messages,
            stream: false,
        })
        .map_err(|e| http_error("Chat-Anfrage fehlgeschlagen", e))?;
    let out: ChatResponse = resp
        .into_json()
        .map_err(|e| format!("Ollama-Antwort unlesbar: {e}"))?;
    Ok(out.message.content)
}

// ---------------------------------------------------------------------------
// Prozess-Steuerung (ollama CLI) — blockierend, nur aus Threads aufrufen
// ---------------------------------------------------------------------------

/// Baut einen Command für die ollama-CLI. GUI-Prozesse haben mitunter einen
/// anderen PATH als das Terminal — daher wird die Exe zusätzlich über die
/// bekannten Installationsorte aufgelöst, bevor auf den nackten Namen
/// zurückgefallen wird (dessen Fehler dann sichtbar bleibt).
fn ollama_command() -> Command {
    for candidate in ollama_candidates() {
        if candidate.is_file() {
            return Command::new(candidate);
        }
    }
    Command::new("ollama")
}

/// Kandidaten für die ollama-Executable: erst PATH-Einträge, dann bekannte
/// Installationsorte (Windows: LOCALAPPDATA/PROGRAMFILES; macOS: Homebrew und
/// Ollama-App). GUI-Prozesse haben unter macOS typischerweise keinen
/// Homebrew-PATH, daher sind die expliziten Pfade dort entscheidend.
fn ollama_candidates() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let exe_name = format!("ollama{}", std::env::consts::EXE_SUFFIX);
    if let Ok(path_var) = std::env::var("PATH") {
        // split_paths ist portabel („；“ unter Windows, „:“ unter Unix).
        for dir in std::env::split_paths(&path_var) {
            out.push(dir.join(&exe_name));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let local = std::path::Path::new(&local);
        out.push(local.join("Programs").join("Ollama").join(&exe_name));
        out.push(local.join("Microsoft").join("WindowsApps").join(&exe_name));
    }
    if let Ok(pf) = std::env::var("PROGRAMFILES") {
        out.push(std::path::Path::new(&pf).join("Ollama").join(&exe_name));
    }
    #[cfg(target_os = "macos")]
    {
        // Homebrew auf Apple Silicon bzw. Intel sowie die Ollama-App
        // (legt einen Symlink nach /usr/local/bin).
        out.push(std::path::PathBuf::from("/opt/homebrew/bin/ollama"));
        out.push(std::path::PathBuf::from("/usr/local/bin/ollama"));
    }
    out
}

/// Startet „ollama serve“ als losgelösten Hintergrundprozess.
/// Gibt sofort zurück; der Dienst läuft unabhängig von der App weiter.
pub fn start_serve() -> Result<(), String> {
    ollama_command()
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("„ollama serve“ konnte nicht gestartet werden: {e} (ist Ollama installiert und im PATH?)"))
}

/// Listet installierte Modelle über die CLI („ollama list“).
/// Funktioniert auch ohne laufenden Server. Rückgabe: (Name, Größe)-Paare.
pub fn list_models_cli() -> Result<Vec<(String, String)>, String> {
    let out = ollama_command()
        .arg("list")
        .output()
        .map_err(|e| format!("„ollama list“ fehlgeschlagen: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!(
            "„ollama list“ fehlgeschlagen: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(parse_ollama_list(&text))
}

/// Parst die Ausgabe von „ollama list“ (Header + eine Zeile pro Modell:
/// NAME  ID  SIZE  MODIFIED). Rein und testbar.
fn parse_ollama_list(text: &str) -> Vec<(String, String)> {
    text.lines()
        .skip(1) // Header
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?;
            // Spalten: NAME ID SIZE MODIFIED… — Größe ist die Spalte mit
            // Ziffer+Einheit (z. B. „4.9GB“); wir nehmen die erste Spalte,
            // die eine Einheit enthält.
            let cols: Vec<&str> = parts.collect();
            let size = cols
                .iter()
                .find(|c| {
                    c.chars()
                        .next()
                        .map(|ch| ch.is_ascii_digit())
                        .unwrap_or(false)
                        && c.chars().any(|ch| ch.is_ascii_alphabetic())
                })
                .map(|s| s.to_string())
                .unwrap_or_default();
            Some((name.to_string(), size))
        })
        .collect()
}

/// Lädt ein Modell herunter („ollama pull“). Fortschrittszeilen der CLI
/// werden zeilenweise an `log` gesendet. Blockiert bis zum Abschluss.
pub fn pull_model(model: &str, log: &Sender<String>) -> Result<(), String> {
    let mut child = ollama_command()
        .arg("pull")
        .arg(model)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("„ollama pull“ konnte nicht gestartet werden: {e}"))?;

    // stderr parallel in einem eigenen Thread lesen: Würden wir erst
    // stdout bis EOF lesen und stderr danach, könnte ein Kindprozess,
    // dessen stderr-Pipe-Puffer voll läuft, beim Schreiben blockieren —
    // während wir beim Lesen von stdout blockieren. Klassischer
    // Pipe-Deadlock.
    let stderr_log = log.clone();
    let stderr_thread = child.stderr.take().map(|stderr| {
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(l) => {
                        let _ = stderr_log.send(l);
                    }
                    Err(_) => break,
                }
            }
        })
    });

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines() {
            match line {
                Ok(l) => {
                    let _ = log.send(l);
                }
                Err(_) => break,
            }
        }
    }
    if let Some(handle) = stderr_thread {
        let _ = handle.join();
    }
    let status = child
        .wait()
        .map_err(|e| format!("Warten auf „ollama pull“ fehlgeschlagen: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "„ollama pull {model}“ endete mit Fehler (Code {:?}).",
            status.code()
        ))
    }
}

/// Löscht ein Modell („ollama rm“). Gibt die CLI-Ausgabe zurück.
pub fn remove_model(model: &str) -> Result<String, String> {
    let out = ollama_command()
        .arg("rm")
        .arg(model)
        .output()
        .map_err(|e| format!("„ollama rm“ fehlgeschlagen: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Ok(if text.is_empty() {
            format!("Modell „{model}“ gelöscht.")
        } else {
            text
        })
    } else {
        Err(format!(
            "„ollama rm {model}“ fehlgeschlagen: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_normalization() {
        assert_eq!(base(""), DEFAULT_OLLAMA_URL);
        assert_eq!(base("  "), DEFAULT_OLLAMA_URL);
        assert_eq!(base("http://localhost:11434/"), "http://localhost:11434");
        assert_eq!(
            base("http://192.168.1.10:11434"),
            "http://192.168.1.10:11434"
        );
    }

    #[test]
    fn tags_response_parses_model_names() {
        let json = r#"{"models":[{"name":"llama3.2:latest","model":"llama3.2:latest","modified_at":"2026-01-01T00:00:00Z","size":1},{"name":"mistral:latest"}]}"#;
        let tags: TagsResponse = serde_json::from_str(json).expect("parse tags");
        let names: Vec<String> = tags.models.into_iter().map(|m| m.name).collect();
        assert_eq!(names, vec!["llama3.2:latest", "mistral:latest"]);
    }

    #[test]
    fn chat_response_parses_message() {
        let json = r#"{"model":"mistral:latest","message":{"role":"assistant","content":"Hallo!"},"done":true}"#;
        let out: ChatResponse = serde_json::from_str(json).expect("parse chat");
        assert_eq!(out.message.role, "assistant");
        assert_eq!(out.message.content, "Hallo!");
    }

    #[test]
    fn chat_message_serializes_for_request() {
        let msgs = vec![
            ChatMessage {
                role: "user".to_string(),
                content: "Hi".to_string(),
            },
            ChatMessage {
                role: "assistant".to_string(),
                content: "Hallo".to_string(),
            },
        ];
        let req = ChatRequest {
            model: "mistral",
            messages: &msgs,
            stream: false,
        };
        let json = serde_json::to_string(&req).expect("serialize");
        assert!(json.contains("\"stream\":false"));
        assert!(json.contains("\"role\":\"user\""));
    }

    #[test]
    fn ollama_list_output_parses_name_and_size() {
        let text = "NAME              ID              SIZE      MODIFIED\n\
                    llama3.2:latest   abc123          4.9GB     2 hours ago\n\
                    mistral:latest    def456          4.1GB     3 days ago\n";
        let models = parse_ollama_list(text);
        assert_eq!(models.len(), 2);
        assert_eq!(
            models[0],
            ("llama3.2:latest".to_string(), "4.9GB".to_string())
        );
        assert_eq!(
            models[1],
            ("mistral:latest".to_string(), "4.1GB".to_string())
        );
    }

    #[test]
    fn ollama_list_empty_output_is_empty() {
        assert!(parse_ollama_list("NAME   ID   SIZE   MODIFIED\n").is_empty());
        assert!(parse_ollama_list("").is_empty());
    }

    #[test]
    fn ollama_candidates_include_known_install_locations() {
        let candidates = ollama_candidates();
        // Auf Windows mit gesetztem LOCALAPPDATA muss der Standard-
        // Installationsort unter den Kandidaten sein.
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let expected = std::path::Path::new(&local)
                .join("Programs")
                .join("Ollama")
                .join("ollama.exe");
            assert!(
                candidates.contains(&expected),
                "Standard-Installationsort fehlt in den Kandidaten"
            );
        }
        // Und die Funktion darf niemals paniken.
        let _ = ollama_command();
    }
}
