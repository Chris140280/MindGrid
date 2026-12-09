//! Prüfung auf neue MindGrid-Releases auf GitHub.
//!
//! Fragt die GitHub-API nach dem neuesten stabilen Release ab und vergleicht
//! die Version semantisch (Major.Minor.Patch) mit der laufenden Programmversion.

use serde::Deserialize;
use std::time::Duration;

/// API-Endpunkt für das neueste stabile Release.
const RELEASES_API: &str =
    "https://api.github.com/repos/Chris140280/MindGrid/releases/latest";

/// HTTP-Timeout für die Abfrage.
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

/// Version des laufenden Programms (aus Cargo.toml).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nutzerfreundliche Eingabemaske für die Versionsnummer.
pub fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next().unwrap_or(core);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// true, wenn `latest` eine höhere Version als `current` ist.
/// Unparsbare Versionen gelten nie als neuer.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// Informationen zum neuesten GitHub-Release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Version ohne führendes "v" (z. B. "1.1.3").
    pub version: String,
    /// Titel des Releases.
    pub name: String,
    /// URL der Release-Seite im Browser.
    pub url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    html_url: String,
}

/// Fehler der Release-Abfrage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// Kein Release gefunden (leeres Projekt oder Netzwerkseitig leer).
    NoRelease,
    /// Netzwerk- oder API-Fehler.
    Http(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::NoRelease => write!(f, "Kein Release auf GitHub gefunden."),
            UpdateError::Http(msg) => write!(f, "Update-Prüfung fehlgeschlagen: {msg}"),
        }
    }
}

/// Fragt GitHub nach dem neuesten stabilen Release ab (blockierend, daher
/// nur aus einem Hintergrund-Thread aufrufen).
pub fn fetch_latest_release() -> Result<ReleaseInfo, UpdateError> {
    let agent = ureq::AgentBuilder::new().timeout(HTTP_TIMEOUT).build();
    let release: GhRelease = agent
        .get(RELEASES_API)
        .set("User-Agent", "MindGrid-Update-Check")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => UpdateError::NoRelease,
            other => UpdateError::Http(other.to_string()),
        })?
        .into_json()
        .map_err(|e| UpdateError::Http(e.to_string()))?;

    Ok(ReleaseInfo {
        version: release.tag_name.trim().trim_start_matches('v').to_string(),
        name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("MindGrid {}", release.tag_name)),
        url: release.html_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_handles_prefix_and_suffix() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("V10.0.1"), Some((10, 0, 1)));
        assert_eq!(parse_version("1.2.3-beta.1"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2.3+build.7"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("abc"), None);
    }

    #[test]
    fn is_newer_compares_semantically() {
        assert!(is_newer("1.1.3", "1.1.2"));
        assert!(is_newer("v2.0.0", "1.9.9"));
        assert!(is_newer("1.1.3-beta", "1.1.2"));
        assert!(!is_newer("1.1.2", "1.1.2"));
        assert!(!is_newer("1.1.1", "1.1.2"));
        assert!(!is_newer("unparsbar", "1.1.2"));
    }
}
