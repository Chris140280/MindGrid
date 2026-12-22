//! Windows-Toast-Benachrichtigungen (für Erinnerungen).
//! DIAG-Branch: winrt-notification-Referenz entfernt, um den CI-Crash zu isolieren.

#[cfg(windows)]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    eprintln!("DIAG toast stub: {title} | {line1} | {line2}");
    Ok(())
}

#[cfg(not(windows))]
pub fn show_toast(title: &str, line1: &str, line2: &str) -> Result<(), String> {
    eprintln!("Toast (nur unter Windows verfügbar): {title} | {line1} | {line2}");
    Ok(())
}
