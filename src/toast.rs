//! Windows-Toast-Benachrichtigungen (für Erinnerungen).
//! Auf Nicht-Windows-Systemen ist die Funktion ein protokollierender No-op,
//! damit die übrige Erinnerungslogik plattformunabhängig testbar bleibt.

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

#[cfg(not(windows))]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    eprintln!("Toast (nur unter Windows verfügbar): {title} | {line1} | {line2}");
    Ok(())
}
