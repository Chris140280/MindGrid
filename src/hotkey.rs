//! Globaler Hotkey für die Schnell-Notizerfassung.
//!
//! Der Hotkey wird pro Prozess einmal registriert; Events kommen über den
//! globalen Kanal von `global-hotkey` an und werden in der UI-Polling-
//! Schleife eingesammelt. Die Tastenkombination ist plattformabhängig:
//! Windows `Win+Shift+N`, macOS `Cmd+Alt+N` (Cmd+Shift+N wäre unter macOS
//! Finders „Neuer Ordner" und würde systemweit überschrieben), Linux
//! `Super+Shift+N`. Unter Windows ist `META` die Windows-Taste, unter macOS
//! die Cmd-Taste.

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Menschlesbarer Name des Schnell-Notiz-Hotkeys (plattformabhängig).
#[cfg(windows)]
pub const HOTKEY_LABEL: &str = "Win+Shift+N";
#[cfg(target_os = "macos")]
pub const HOTKEY_LABEL: &str = "Cmd+Alt+N";
#[cfg(all(not(windows), not(target_os = "macos")))]
pub const HOTKEY_LABEL: &str = "Super+Shift+N";

/// Modifikatoren des Schnell-Notiz-Hotkeys (plattformabhängig, siehe Modul-Doku).
fn hotkey_modifiers() -> Modifiers {
    #[cfg(windows)]
    {
        Modifiers::META | Modifiers::SHIFT
    }
    #[cfg(target_os = "macos")]
    {
        // Cmd+Alt+N: Cmd+Shift+N ist unter macOS Finders „Neuer Ordner".
        Modifiers::META | Modifiers::ALT
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        Modifiers::META | Modifiers::SHIFT
    }
}

/// Halt den Hotkey registriert, solange die Instanz lebt
/// (Drop deregistriert ihn wieder).
pub struct QuickNoteHotkey {
    _manager: GlobalHotKeyManager,
}

impl QuickNoteHotkey {
    /// Registriert den plattformabhängigen Schnell-Notiz-Hotkey.
    pub fn register() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|e| format!("Hotkey-Manager fehlgeschlagen: {e}"))?;
        let hotkey = HotKey::new(Some(hotkey_modifiers()), Code::KeyN);
        manager
            .register(hotkey)
            .map_err(|e| format!("Hotkey {HOTKEY_LABEL} konnte nicht registriert werden: {e}"))?;
        Ok(Self { _manager: manager })
    }
}

/// Sammelt ausstehende Hotkey-Events ein; true, wenn seit dem letzten
/// Aufruf mindestens ein Tastendruck (nicht Loslassen) empfangen wurde.
pub fn quick_note_hotkey_pressed() -> bool {
    let receiver = GlobalHotKeyEvent::receiver();
    let mut pressed = false;
    while let Ok(event) = receiver.try_recv() {
        if event.state == HotKeyState::Pressed {
            pressed = true;
        }
    }
    pressed
}
