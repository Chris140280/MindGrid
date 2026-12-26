//! Toast-Benachrichtigungen (für Erinnerungen).
//! Unter Windows via tauri-winrt-notification, unter macOS nativ via
//! `osascript` (display notification). Auf anderen Systemen ist die Funktion
//! ein protokollierender No-op, damit die übrige Erinnerungslogik
//! plattformunabhängig testbar bleibt.

#[cfg(windows)]
use tauri_winrt_notification::{Duration, Sound, Toast};

/// Zeigt einen Toast mit Titel und zwei Textzeilen.
/// Bei Misserfolg wird eine Fehlermeldung zurückgegeben, damit die UI
/// auf eine In-App-Statusmeldung ausweichen kann.
#[cfg(windows)]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    Toast::new(Toast::POWERSHELL_APP_ID)
        .title(title)
        .text1(line1)
        .text2(line2)
        .duration(Duration::Short)
        .sound(Some(Sound::Default))
        .show()
        .map_err(|e| format!("Toast konnte nicht angezeigt werden: {e}"))
}

/// Setzt einen String in AppleScript-Anführungszeichen (\" und \\ escapen).
#[cfg(target_os = "macos")]
fn as_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Zeigt eine native macOS-Benachrichtigung über das Notification Center.
#[cfg(target_os = "macos")]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    let body = if line2.is_empty() {
        line1.to_string()
    } else {
        format!("{line1}\n{line2}")
    };
    let script = format!(
        "display notification {} with title {}",
        as_quote(&body),
        as_quote(title)
    );
    let status = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("Benachrichtigung konnte nicht angezeigt werden: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("osascript meldete einen Fehler bei der Benachrichtigung".to_string())
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    eprintln!("Toast (nur unter Windows/macOS verfügbar): {title} | {line1} | {line2}");
    Ok(())
}
