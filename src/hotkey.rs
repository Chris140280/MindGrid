//! Globaler Hotkey (Win+Shift+N) für die Schnell-Notizerfassung.
//!
//! Der Hotkey wird pro Prozess einmal registriert; Events kommen über den
//! globalen Kanal von `global-hotkey` an und werden in der UI-Polling-
//! Schleife eingesammelt. Unter Windows ist `META` die Windows-Taste.

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Halt den Hotkey registriert, solange die Instanz lebt
/// (Drop deregistriert ihn wieder).
pub struct QuickNoteHotkey {
    _manager: GlobalHotKeyManager,
}

impl QuickNoteHotkey {
    /// Registriert Win+Shift+N als Schnell-Notiz-Hotkey.
    pub fn register() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|e| format!("Hotkey-Manager fehlgeschlagen: {e}"))?;
        let hotkey = HotKey::new(Some(Modifiers::META | Modifiers::SHIFT), Code::KeyN);
        manager
            .register(hotkey)
            .map_err(|e| format!("Hotkey Win+Shift+N konnte nicht registriert werden: {e}"))?;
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
