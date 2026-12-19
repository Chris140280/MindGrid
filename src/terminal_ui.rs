//! Terminal-Ansicht: zeichnet das PTY-Grid, verarbeitet Tastatur, Maus-Scroll
//! und Einfügen aus der Zwischenablage und stellt eine neue Sitzung bereit.

use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Event, FontId, Frame, Key, Margin, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};

use crate::icons::UiIcon;
use crate::terminal::{
    TermCell, TermCursorShape, TerminalBackend, CURSOR_COLOR, DEFAULT_BG, DEFAULT_FG,
};
use crate::theme::ThemePalette;
use crate::ui::{icon_only_button, MindGridApp};

const TERMINAL_FONT_SIZE: f32 = 13.5;
const TOOLBAR_HEIGHT: f32 = 26.0;

impl MindGridApp {
    /// Beendet die Terminal-Sitzung (beim Verlassen der App).
    pub fn terminal_shutdown(&mut self) {
        if let Some(backend) = &mut self.terminal {
            backend.shutdown();
        }
        self.terminal = None;
    }

    /// Startet eine neue Shell-Sitzung (Fehlermeldung bei Misserfolg).
    fn terminal_spawn(&mut self) -> Result<(), String> {
        let backend = TerminalBackend::spawn(80, 24)?;
        self.terminal = Some(backend);
        Ok(())
    }

    /// Zeigt das Terminal in einem eigenen Betriebssystem-Fenster (egui-Viewport),
    /// bewusst schmaler als der Bildschirm; frei verschiebbar und skalierbar.
    pub fn render_terminal_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        ctx.show_viewport_immediate(
            egui::ViewportId(egui::Id::new("terminal_fenster")),
            egui::ViewportBuilder::default()
                .with_title("MindGrid – Terminal")
                .with_inner_size([900.0, 540.0])
                .with_min_inner_size([320.0, 200.0]),
            |ctx, _class| {
                self.render_terminal_window(ctx, p);
            },
        );
    }

    /// Inhalt des Terminal-Fensters.
    fn render_terminal_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        // Fenster ueber das X schliessen: Sitzung beenden, Ansicht ausschalten.
        if ctx.input(|i| i.viewport().close_requested()) {
            self.terminal_shutdown();
            self.config.show_terminal = false;
            self.save_config_with_status();
            return;
        }
        // Lazy Spawn beim ersten Anzeigen; bei dauerhaftem Fehler nur alle
        // 5 Sekunden erneut versuchen — nicht in jedem Frame.
        if self.terminal.is_none() {
            let throttled = self
                .terminal_last_spawn_fail
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(5));
            if !throttled {
                match self.terminal_spawn() {
                    Ok(()) => self.terminal_last_spawn_fail = None,
                    Err(e) => {
                        self.terminal_last_spawn_fail = Some(std::time::Instant::now());
                        self.set_status(
                            format!("Terminal konnte nicht gestartet werden: {e}"),
                            true,
                        );
                    }
                }
            }
        }
        if self.terminal.is_none() {
            self.render_terminal_error_panel(ctx, p);
            return;
        }

        // Ausgabe verarbeiten, bevor der Snapshot gezogen wird.
        let got_output = self.terminal.as_mut().map(|t| t.poll()).unwrap_or(false);
        if got_output {
            ctx.request_repaint();
        }

        // Zustand ermitteln, bevor die UI-Klammer greift.
        let (running, exit_code, reader_alive) = {
            let t = self.terminal.as_mut().expect("Terminal geprueft");
            (t.is_running(), t.exit_status(), t.reader_alive())
        };

        egui::CentralPanel::default()
            .frame(Frame::new().fill(DEFAULT_BG).inner_margin(Margin::same(6)))
            .show(ctx, |ui| {
                // Symbolleiste
                ui.horizontal(|ui| {
                    ui.set_min_size(Vec2::new(ui.available_width(), TOOLBAR_HEIGHT));
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Paste,
                        13.0,
                        Vec2::splat(22.0),
                        Some(p.text_muted),
                        p.bg_hover,
                        "Zwischenablage einfügen (Strg+V)",
                    )
                    .clicked()
                    {
                        let text = paste_clipboard();
                        if let Some(backend) = &mut self.terminal {
                            backend.write_input(text.as_bytes());
                        }
                    }
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Neue Sitzung").size(11.0))
                                .min_size(Vec2::new(0.0, 22.0)),
                        )
                        .clicked()
                    {
                        self.terminal_shutdown();
                        match self.terminal_spawn() {
                            Ok(()) => self.terminal_last_spawn_fail = None,
                            Err(e) => {
                                // Drossel setzen, damit der Lazy-Pfad nicht
                                // schon im naechsten Frame erneut spawnt.
                                self.terminal_last_spawn_fail = Some(std::time::Instant::now());
                                self.set_status(
                                    format!("Terminal konnte nicht gestartet werden: {e}"),
                                    true,
                                );
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (cols, rows) = self
                            .terminal
                            .as_ref()
                            .map(|t| (t.columns(), t.screen_lines()))
                            .unwrap_or((0, 0));
                        ui.label(
                            egui::RichText::new(format!("PowerShell · {cols}×{rows}"))
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                });

                // Terminalfläche
                let avail = ui.available_rect_before_wrap();
                let rect = Rect::from_min_size(avail.min, Vec2::new(avail.width(), avail.height()));
                let response = ui.allocate_rect(rect, Sense::click());
                // Nur mit explizitem Fokus Tastatur an die Shell reichen —
                // kein Fallback auf "kein Widget hat Fokus", sonst landet
                // jedes Tippen ins Leere in der Shell. Fokus gibt es per
                // Klick auf die Terminalfläche (request_focus unten).
                let focused = response.has_focus();
                if response.clicked() {
                    response.request_focus();
                }

                // Zellmetrik
                let cell = cell_metrics(ctx);
                let cols = ((rect.width() / cell.x).floor() as usize).max(2);
                let rows = ((rect.height() / cell.y).floor() as usize).max(2);
                let resize_needed = self
                    .terminal
                    .as_ref()
                    .map(|t| t.columns() != cols || t.screen_lines() != rows)
                    .unwrap_or(false);
                if resize_needed {
                    if let Some(t) = &mut self.terminal {
                        t.resize(cols, rows);
                    }
                }

                // Maus-Scroll (negativer Wert = nach unten in der Ausgabe).
                // Trackpad-Deltas sind oft kleiner als eine Zeile: den
                // gebrochenen Rest ueber Frames hinweg aufsammeln, sonst
                // scrollt nichts (Float-Anteil wurde pro Frame zu 0).
                if response.hovered() {
                    let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                    if scroll_y != 0.0 {
                        let accumulated = self.terminal_scroll_rest + scroll_y / cell.y;
                        let lines = accumulated.trunc() as i32;
                        self.terminal_scroll_rest = accumulated - lines as f32;
                        if lines != 0 {
                            if let Some(t) = &mut self.terminal {
                                t.scroll(lines);
                            }
                        }
                    }
                }

                // Tastatureingaben sammeln (nur mit Fokus)
                let input_bytes: Vec<Vec<u8>> = if focused {
                    collect_key_input(ctx)
                } else {
                    Vec::new()
                };
                if let (true, Some(t)) = (!input_bytes.is_empty(), &mut self.terminal) {
                    t.scroll_to_bottom();
                    for bytes in &input_bytes {
                        t.write_input(bytes);
                    }
                }

                // Grid zeichnen
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0, DEFAULT_BG);
                if let Some(t) = &self.terminal {
                    let snapshot = t.snapshot();
                    draw_grid(&painter, rect, &snapshot, cell);
                    let time = ctx.input(|i| i.time);
                    let blink_on = (time % 1.2) < 0.8;
                    draw_cursor(&painter, rect, snapshot.cursor, cell, focused, blink_on);
                }

                // Banner bei beendetem Prozess
                if !running {
                    painter.rect_filled(rect, 0, Color32::from_black_alpha(150));
                    let label = match exit_code {
                        Some(code) => format!("Prozess beendet (Code {code})"),
                        None => "Prozess beendet".to_owned(),
                    };
                    painter.text(
                        rect.center() - Vec2::new(0.0, 22.0),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(15.0),
                        DEFAULT_FG,
                    );
                    let btn_rect = Rect::from_center_size(
                        rect.center() + Vec2::new(0.0, 18.0),
                        Vec2::new(130.0, 28.0),
                    );
                    let btn = ui.put(
                        btn_rect,
                        egui::Button::new(egui::RichText::new("Neue Sitzung").size(12.0)),
                    );
                    if btn.clicked() {
                        self.terminal_shutdown();
                        match self.terminal_spawn() {
                            Ok(()) => self.terminal_last_spawn_fail = None,
                            Err(e) => {
                                // Drossel setzen, damit der Lazy-Pfad nicht
                                // schon im naechsten Frame erneut spawnt.
                                self.terminal_last_spawn_fail = Some(std::time::Instant::now());
                                self.set_status(
                                    format!("Terminal konnte nicht gestartet werden: {e}"),
                                    true,
                                );
                            }
                        }
                    }
                }
            });

        // Regelmäßiges Neuzeichnen: flott, solange die Shell lebt.
        let interval = if reader_alive { 120 } else { 800 };
        ctx.request_repaint_after(Duration::from_millis(interval));
    }

    fn render_terminal_error_panel(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.heading("Terminal nicht verfügbar");
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Das Pseudoterminal konnte nicht gestartet werden.\
                        Prüfen Sie, ob PowerShell oder cmd.exe verfügbar sind.",
                    )
                    .color(p.text_muted),
                );
                ui.add_space(12.0);
                if ui.button("Erneut versuchen").clicked() {
                    match self.terminal_spawn() {
                        Ok(()) => self.terminal_last_spawn_fail = None,
                        Err(e) => {
                            // Wie in den "Neue Sitzung"-Handlern: Drossel
                            // setzen, sonst retryt der Lazy-Pfad pro Frame.
                            self.terminal_last_spawn_fail = Some(std::time::Instant::now());
                            self.set_status(
                                format!("Terminal konnte nicht gestartet werden: {e}"),
                                true,
                            );
                        }
                    }
                }
            });
    }
}

/// Zellgroesse der Monospace-Schrift.
fn cell_metrics(ctx: &egui::Context) -> Vec2 {
    ctx.fonts(|f| {
        f.layout_no_wrap(
            "W".to_owned(),
            FontId::monospace(TERMINAL_FONT_SIZE),
            Color32::WHITE,
        )
        .size()
    })
}

/// Liest Text aus der Zwischenablage (leer bei Fehler).
fn paste_clipboard() -> String {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .unwrap_or_default()
}

/// Zeichnet das Zellraster mit Stil-Zusammenfassung pro Zeile.
fn draw_grid(
    painter: &egui::Painter,
    rect: Rect,
    snapshot: &crate::terminal::TerminalSnapshot,
    cell: Vec2,
) {
    let font = FontId::monospace(TERMINAL_FONT_SIZE);
    let cols = snapshot.columns;
    for (row_idx, row) in snapshot.rows.iter().enumerate() {
        let y = rect.top() + row_idx as f32 * cell.y;
        let mut col = 0;
        let row = &row[..cols.min(row.len())];
        while col < row.len() {
            let first: &TermCell = &row[col];
            let mut end = col + 1;
            while end < row.len() && row[end].fg == first.fg && row[end].bg == first.bg {
                end += 1;
            }
            // Hintergrund nur bei Nicht-Standardfarbe
            if first.bg != DEFAULT_BG {
                let bg_rect = Rect::from_min_size(
                    egui::pos2(rect.left() + col as f32 * cell.x, y),
                    Vec2::new((end - col) as f32 * cell.x, cell.y),
                );
                painter.rect_filled(bg_rect, 0, first.bg);
            }
            // Text ohne abschliessende Leerzeichen
            let mut text_end = end;
            while text_end > col && row[text_end - 1].ch == ' ' {
                text_end -= 1;
            }
            if text_end > col {
                let s: String = row[col..text_end].iter().map(|c| c.ch).collect();
                painter.text(
                    egui::pos2(rect.left() + col as f32 * cell.x, y),
                    Align2::LEFT_TOP,
                    s,
                    font.clone(),
                    first.fg,
                );
            }
            col = end;
        }
    }
}

/// Zeichnet den Cursor (blinkend mit Fokus, Kontur ohne).
fn draw_cursor(
    painter: &egui::Painter,
    rect: Rect,
    cursor: Option<crate::terminal::TermCursor>,
    cell: Vec2,
    focused: bool,
    blink_on: bool,
) {
    let Some(cursor) = cursor else { return };
    if focused && !blink_on {
        return;
    }
    let cell_rect = Rect::from_min_size(
        egui::pos2(
            rect.left() + cursor.col as f32 * cell.x,
            rect.top() + cursor.row as f32 * cell.y,
        ),
        cell,
    );
    if !focused {
        painter.rect(
            cell_rect,
            CornerRadius::same(1),
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, CURSOR_COLOR.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );
        return;
    }
    match cursor.shape {
        TermCursorShape::Block => {
            painter.rect_filled(cell_rect, 0, CURSOR_COLOR.gamma_multiply(0.45));
        }
        TermCursorShape::Underline => {
            let line = Rect::from_min_size(
                egui::pos2(cell_rect.left(), cell_rect.bottom() - 2.5),
                Vec2::new(cell_rect.width(), 2.5),
            );
            painter.rect_filled(line, 0, CURSOR_COLOR.gamma_multiply(0.8));
        }
        TermCursorShape::Beam => {
            let line = Rect::from_min_size(cell_rect.min, Vec2::new(2.0, cell_rect.height()));
            painter.rect_filled(line, 0, CURSOR_COLOR.gamma_multiply(0.8));
        }
    }
}

/// Sammelt Tastatur- und Einfüge-Events als PTY-Bytefolgen.
fn collect_key_input(ctx: &egui::Context) -> Vec<Vec<u8>> {
    let events = ctx.input(|i| i.events.clone());
    let modifiers = ctx.input(|i| i.modifiers);
    let alt = modifiers.alt;
    let mut out = Vec::new();
    for event in events {
        match event {
            Event::Text(text) => {
                let mut bytes = Vec::new();
                if alt {
                    bytes.push(0x1b);
                }
                bytes.extend_from_slice(text.as_bytes());
                out.push(bytes);
            }
            Event::Paste(text) => {
                // Zeilenumbrueche als CR an die Shell.
                let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
                out.push(normalized.into_bytes());
            }
            // egui-winit faengt Strg+C/Strg+X als Copy/Cut ab, bevor ein
            // Key-Event entsteht — die Steuerbytes an die Shell reichen.
            Event::Copy => {
                if modifiers.ctrl || modifiers.command {
                    out.push(vec![0x03]); // Strg+C (SIGINT)
                }
            }
            Event::Cut => {
                if modifiers.ctrl || modifiers.command {
                    out.push(vec![0x18]); // Strg+X
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                if let Some(bytes) = key_input_bytes(key, modifiers) {
                    out.push(bytes);
                }
            }
            _ => {}
        }
    }
    out
}

/// Ordnet ein Key-Event einer PTY-Bytefolge zu. Druckbare Zeichen kommen als
/// Text-Event (hier nicht behandelt); nur Ctrl-Kombinationen und Sondertasten.
fn key_input_bytes(key: Key, modifiers: egui::Modifiers) -> Option<Vec<u8>> {
    // Ctrl + Buchstabe → Steuerzeichen 0x01..0x1A.
    // Achtung: Unter Windows setzt egui-winit `command` == `ctrl` — ein
    // zusaetzliches `!modifiers.command` wuerde diesen Zweig dort komplett
    // deaktivieren (alle Strg+Buchstabe-Kombinationen blieben ungesendet).
    if modifiers.ctrl && !modifiers.alt {
        let letter = match key {
            Key::A => Some(b'a'),
            Key::B => Some(b'b'),
            Key::C => Some(b'c'),
            Key::D => Some(b'd'),
            Key::E => Some(b'e'),
            Key::F => Some(b'f'),
            Key::G => Some(b'g'),
            Key::H => Some(b'h'),
            Key::I => Some(b'i'),
            Key::J => Some(b'j'),
            Key::K => Some(b'k'),
            Key::L => Some(b'l'),
            Key::M => Some(b'm'),
            Key::N => Some(b'n'),
            Key::O => Some(b'o'),
            Key::P => Some(b'p'),
            Key::Q => Some(b'q'),
            Key::R => Some(b'r'),
            Key::S => Some(b's'),
            Key::T => Some(b't'),
            Key::U => Some(b'u'),
            Key::V => Some(b'v'),
            Key::W => Some(b'w'),
            Key::X => Some(b'x'),
            Key::Y => Some(b'y'),
            Key::Z => Some(b'z'),
            Key::Space => Some(b' '),
            Key::Backtick => Some(b'`'),
            _ => None,
        };
        if let Some(letter) = letter {
            if letter.is_ascii_lowercase() {
                return Some(vec![letter - b'a' + 1]);
            }
            // Ctrl+Space / Ctrl+@ / Ctrl+` sind klassisch NUL.
            return Some(vec![0x00]);
        }
    }

    // Sondertasten ohne Text-Event
    let seq: Vec<u8> = match key {
        Key::Enter => b"\r".to_vec(),
        Key::Backspace => {
            if modifiers.ctrl {
                b"\x08".to_vec()
            } else {
                b"\x7f".to_vec()
            }
        }
        Key::Tab => {
            if modifiers.shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        Key::Escape => b"\x1b".to_vec(),
        Key::ArrowUp => csi_seq(b'A', &modifiers),
        Key::ArrowDown => csi_seq(b'B', &modifiers),
        Key::ArrowRight => csi_seq(b'C', &modifiers),
        Key::ArrowLeft => csi_seq(b'D', &modifiers),
        Key::Home => csi_seq(b'H', &modifiers),
        Key::End => csi_seq(b'F', &modifiers),
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => b"\x1b[15~".to_vec(),
        Key::F6 => b"\x1b[17~".to_vec(),
        Key::F7 => b"\x1b[18~".to_vec(),
        Key::F8 => b"\x1b[19~".to_vec(),
        Key::F9 => b"\x1b[20~".to_vec(),
        Key::F10 => b"\x1b[21~".to_vec(),
        Key::F11 => b"\x1b[23~".to_vec(),
        Key::F12 => b"\x1b[24~".to_vec(),
        _ => return None,
    };
    Some(seq)
}

/// CSI-Sequenz fuer Pfeiltasten mit Modifikator-Codierung (1;2=Shift, 1;5=Ctrl,
/// 1;3=Alt).
fn csi_seq(final_byte: u8, modifiers: &egui::Modifiers) -> Vec<u8> {
    let param = if modifiers.ctrl {
        "1;5"
    } else if modifiers.shift {
        "1;2"
    } else if modifiers.alt {
        "1;3"
    } else {
        ""
    };
    if param.is_empty() {
        vec![0x1b, b'[', final_byte]
    } else {
        format!("\x1b[{}{}", param, final_byte as char).into_bytes()
    }
}
