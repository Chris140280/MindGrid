//! Lokale KI via Ollama (HTTP-API, Standard http://localhost:11434).
//! Alle Netzwerk-Funktionen sind blockierend — nur aus Hintergrund-Threads
//! aufrufen (die UI entkoppelt über Channels, wie Update-Check/gdrive).
//! Es kommt keine neue Dependency hinzu: ureq + serde_json sind vorhanden.

use serde::Deserialize;
use std::io::Read;
use std::time::Duration;

/// Standard-Basis-URL einer lokalen Ollama-Instanz.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
/// Kurzer Connect-Timeout, damit „Ollama läuft nicht“ schnell meldbar ist.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Lokale LLMs können Minuten brauchen — großzügiges Lese-Timeout.
const READ_TIMEOUT: Duration = Duration::from_secs(600);

/// Ereignisse der KI-Threads an die UI.
#[derive(Debug)]
pub enum OllamaEvent {
    Models(Result<Vec<String>, String>),
    Generated(Result<String, String>),
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<TagsModel>,
}

#[derive(Debug, Deserialize)]
struct TagsModel {
    name: String,
}

#[derive(Debug, Deserialize)]
struct GenerateResponse {
    response: String,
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

/// Startet eine Generierung (POST /api/generate, nicht-streamend) und
/// gibt den Antworttext zurück.
pub fn generate(url: &str, model: &str, prompt: &str) -> Result<String, String> {
    let resp = agent()
        .post(&format!("{}/api/generate", base(url)))
        .send_json(serde_json::json!({
            "model": model,
            "prompt": prompt,
            "stream": false,
        }))
        .map_err(|e| http_error("Generierung fehlgeschlagen", e))?;
    let out: GenerateResponse = resp
        .into_json()
        .map_err(|e| format!("Ollama-Antwort unlesbar: {e}"))?;
    Ok(out.response)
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
    fn generate_response_parses_text() {
        let json = r#"{"model":"mistral:latest","response":"Zusammenfassung: …","done":true}"#;
        let out: GenerateResponse = serde_json::from_str(json).expect("parse generate");
        assert_eq!(out.response, "Zusammenfassung: …");
    }
}
