//! Prüfung auf neue MindGrid-Releases auf GitHub.
//!
//! Fragt die GitHub-API nach dem neuesten stabilen Release ab und vergleicht
//! die Version semantisch (Major.Minor.Patch) mit der laufenden Programmversion.

use serde::Deserialize;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// API-Endpunkt für das neueste stabile Release.
const RELEASES_API: &str = "https://api.github.com/repos/Chris140280/MindGrid/releases/latest";

/// HTTP-Timeout für die Abfrage.
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

/// Dateiname des Inno-Setup-Installers im Release (nur Windows).
#[cfg(windows)]
pub const SETUP_ASSET_NAME: &str = "mindgrid-setup.exe";

/// Erkennt das Installationspaket unter den Release-Assets (plattformabhängig):
/// unter Windows das Inno-Setup, unter macOS das Disk-Image, unter Linux das
/// Debian-Paket.
#[cfg(windows)]
fn is_setup_asset(name: &str) -> bool {
    name == SETUP_ASSET_NAME
}

#[cfg(target_os = "macos")]
fn is_setup_asset(name: &str) -> bool {
    name.starts_with("MindGrid-") && name.ends_with("-arm64.dmg")
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn is_setup_asset(name: &str) -> bool {
    name.starts_with("mindgrid_") && name.ends_with("_amd64.deb")
}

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
    /// Download-URL des Installationspakets (Windows: mindgrid-setup.exe,
    /// macOS: MindGrid-<version>-arm64.dmg, Linux: Debian-Paket), falls im
    /// Release vorhanden.
    pub setup_download_url: Option<String>,
    /// Größe des Setup-Installers in Bytes (für den Fortschrittsbalken).
    pub setup_size: Option<u64>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
pub struct GhAsset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub browser_download_url: Option<String>,
}

/// Wählt aus den Release-Assets das plattformabhängige Installationspaket aus.
pub fn select_setup_asset(assets: &[GhAsset]) -> Option<(String, u64)> {
    assets
        .iter()
        .find(|a| is_setup_asset(&a.name))
        .and_then(|a| a.browser_download_url.clone().map(|url| (url, a.size)))
}

/// Dateiname für den heruntergeladenen Installer im Temp-Ordner
/// (plattformabhängig).
pub fn setup_download_filename(version: &str) -> String {
    #[cfg(windows)]
    {
        format!("mindgrid-setup-{version}.exe")
    }
    #[cfg(target_os = "macos")]
    {
        format!("MindGrid-{version}-arm64.dmg")
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        format!("mindgrid-{version}_amd64.deb")
    }
}

/// Ob eine neue Version nach der Update-Prüfung selbstständig heruntergeladen
/// wird. Unter Windows ja (stiller Inno-Setup-Upgrade), unter Linux nein —
/// dort lädt der Nutzer das Debian-Paket auf Knopfdruck und installiert es
/// über den Paketmanager.
pub const AUTO_DOWNLOAD: bool = cfg!(windows);

/// Ergebnis des Installer-Starts: ob die App dafür beendet werden soll.
/// Beide Varianten existieren auf allen Plattformen, damit die UI sie
/// unverändert matchen kann; je nach Plattform wird nur eine konstruiert.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallLaunch {
    /// Setup läuft silent im Hintergrund, die App wird beendet.
    SilentUpgrade,
    /// Paket wurde zur manuellen Installation geöffnet, die App bleibt offen.
    ManualInstall,
}

/// Startet den heruntergeladenen Installer plattformabhängig: unter Windows
/// den Inno-Setup-Upgrade im Silent-Modus, unter macOS/Linux das Paket im
/// Datei-Manager (dort bestätigt der Nutzer die Installation selbst).
#[cfg(windows)]
pub fn launch_installer(setup: &Path) -> Result<InstallLaunch, String> {
    std::process::Command::new(setup)
        .args([
            "/VERYSILENT",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/SUPPRESSMSGBOXES",
        ])
        .spawn()
        .map(|_| InstallLaunch::SilentUpgrade)
        .map_err(|e| format!("Setup konnte nicht gestartet werden: {e}"))
}

#[cfg(not(windows))]
pub fn launch_installer(setup: &Path) -> Result<InstallLaunch, String> {
    open::that(setup)
        .map(|_| InstallLaunch::ManualInstall)
        .map_err(|e| format!("Installer konnte nicht geöffnet werden: {e}"))
}

/// Hinweisestext im Update-Dialog vor dem Download (plattformabhängig).
#[cfg(windows)]
pub const INSTALL_HINT: &str = "Die neue Version wird als Inno-Setup-Paket heruntergeladen und danach automatisch installiert.";
#[cfg(target_os = "macos")]
pub const INSTALL_HINT: &str = "Die neue Version wird als Disk-Image (.dmg) heruntergeladen und geöffnet — bitte MindGrid.app daraus in den Programme-Ordner ziehen.";
#[cfg(all(not(windows), not(target_os = "macos")))]
pub const INSTALL_HINT: &str = "Die neue Version wird als Debian-Paket (.deb) heruntergeladen und zur Installation im Paketmanager geöffnet.";

/// Hinweisestext im Update-Dialog nach abgeschlossenem Download.
#[cfg(windows)]
pub const DOWNLOADED_HINT: &str = "Update heruntergeladen – Installation startet, MindGrid wird dafür beendet (offene Eingaben werden gespeichert).";
#[cfg(target_os = "macos")]
pub const DOWNLOADED_HINT: &str =
    "Update heruntergeladen – Disk-Image wurde geöffnet. Bitte MindGrid.app in den Programme-Ordner ziehen.";
#[cfg(all(not(windows), not(target_os = "macos")))]
pub const DOWNLOADED_HINT: &str =
    "Update heruntergeladen – bitte die Installation im Paketmanager bestätigen.";

/// Beschriftung des Download-Buttons im Update-Dialog (plattformabhängig).
#[cfg(windows)]
pub const DOWNLOAD_BUTTON: &str = "Jetzt herunterladen & installieren";
#[cfg(not(windows))]
pub const DOWNLOAD_BUTTON: &str = "Jetzt herunterladen";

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

    let (setup_download_url, setup_size) = match select_setup_asset(&release.assets) {
        Some((url, size)) => (Some(url), Some(size)),
        None => (None, None),
    };

    Ok(ReleaseInfo {
        version: release.tag_name.trim().trim_start_matches('v').to_string(),
        name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("MindGrid {}", release.tag_name)),
        url: release.html_url,
        setup_download_url,
        setup_size,
    })
}

/// Ereignis eines laufenden Downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadEvent {
    /// Fortschritt: (heruntergeladene Bytes, Gesamt-Bytes; 0 = unbekannt).
    Progress(u64, u64),
    /// Download beendet: Ok(bytes) oder Fehlermeldung.
    Finished(Result<u64, String>),
}

/// Lädt eine Datei per HTTP herunter und meldet Fortschritt und Abschluss über
/// den Kanal (blockierend, daher nur aus einem Hintergrund-Thread aufrufen).
pub fn download_file(
    url: &str,
    dest: &Path,
    events: mpsc::Sender<DownloadEvent>,
) -> Result<u64, UpdateError> {
    let result = (|events: &mpsc::Sender<DownloadEvent>| -> Result<u64, UpdateError> {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(60))
            .build();
        let response = agent
            .get(url)
            .set("User-Agent", "MindGrid-Update-Download")
            .call()
            .map_err(|e| UpdateError::Http(e.to_string()))?;
        let total = response
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let mut reader = response.into_reader();
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                UpdateError::Http(format!("Zielordner konnte nicht erstellt werden: {e}"))
            })?;
        }
        let mut file = std::fs::File::create(dest).map_err(|e| {
            UpdateError::Http(format!("Zieldatei konnte nicht erstellt werden: {e}"))
        })?;
        let mut downloaded: u64 = 0;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| UpdateError::Http(format!("Lesefehler beim Download: {e}")))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])
                .map_err(|e| UpdateError::Http(format!("Schreibfehler beim Download: {e}")))?;
            downloaded += n as u64;
            let _ = events.send(DownloadEvent::Progress(downloaded, total));
        }
        file.flush()
            .map_err(|e| UpdateError::Http(format!("Schreibfehler beim Download: {e}")))?;
        Ok(downloaded)
    })(&events);
    let _ = events.send(DownloadEvent::Finished(
        result.clone().map_err(|e| e.to_string()),
    ));
    result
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

    #[test]
    fn select_setup_asset_picks_installer() {
        let assets = vec![
            GhAsset {
                name: "mindgrid.exe".into(),
                size: 10,
                browser_download_url: Some("https://example.com/mindgrid.exe".into()),
            },
            GhAsset {
                name: "mindgrid-setup.exe".into(),
                size: 42,
                browser_download_url: Some("https://example.com/mindgrid-setup.exe".into()),
            },
            GhAsset {
                name: "mindgrid_1.7.0_amd64.deb".into(),
                size: 43,
                browser_download_url: Some("https://example.com/mindgrid_1.7.0_amd64.deb".into()),
            },
            GhAsset {
                name: "MindGrid-1.7.0-arm64.dmg".into(),
                size: 44,
                browser_download_url: Some("https://example.com/MindGrid-1.7.0-arm64.dmg".into()),
            },
        ];
        #[cfg(windows)]
        assert_eq!(
            select_setup_asset(&assets),
            Some(("https://example.com/mindgrid-setup.exe".to_string(), 42))
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            select_setup_asset(&assets),
            Some((
                "https://example.com/MindGrid-1.7.0-arm64.dmg".to_string(),
                44
            ))
        );
        #[cfg(all(not(windows), not(target_os = "macos")))]
        assert_eq!(
            select_setup_asset(&assets),
            Some((
                "https://example.com/mindgrid_1.7.0_amd64.deb".to_string(),
                43
            ))
        );
        assert_eq!(select_setup_asset(&assets[..1]), None);
        assert_eq!(select_setup_asset(&[]), None);
    }

    #[test]
    fn setup_download_filename_matches_platform() {
        let name = setup_download_filename("1.7.0");
        #[cfg(windows)]
        assert_eq!(name, "mindgrid-setup-1.7.0.exe");
        #[cfg(target_os = "macos")]
        assert_eq!(name, "MindGrid-1.7.0-arm64.dmg");
        #[cfg(all(not(windows), not(target_os = "macos")))]
        assert_eq!(name, "mindgrid-1.7.0_amd64.deb");
    }
}
