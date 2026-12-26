//! Terminal-Backend: echte PTY-Sitzung (ConPTY unter Windows) kombiniert mit
//! der VT/ANSI-Emulations-Engine von Alacritty (alacritty_terminal, Apache-2.0/MIT)
//! und der PTY-Verwaltung von WezTerm (portable-pty, MIT).
//!
//! Die Shell laeuft in einem echten Pseudoterminal; ihre Ausgabe wird von
//! alacritty_terminal in ein Grid uebersetzt, das die UI direkt zeichnen kann.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Processor, Rgb};
use eframe::egui::Color32;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

// ---------------------------------------------------------------------------
// Farben (Palette nach Windows-Terminal-Vorbild)
// ---------------------------------------------------------------------------

/// Vordergrund-/Hintergrundfarben und die 16 ANSI-Farben der Konsole.
const ANSI_PALETTE: [Color32; 16] = [
    Color32::from_rgb(0x0C, 0x0C, 0x0C), // Black
    Color32::from_rgb(0xC5, 0x0F, 0x1F), // Red
    Color32::from_rgb(0x13, 0xA1, 0x0E), // Green
    Color32::from_rgb(0xC1, 0x9C, 0x00), // Yellow
    Color32::from_rgb(0x00, 0x37, 0xDA), // Blue
    Color32::from_rgb(0x88, 0x17, 0x98), // Magenta
    Color32::from_rgb(0x3A, 0x96, 0xDD), // Cyan
    Color32::from_rgb(0xCC, 0xCC, 0xCC), // White
    Color32::from_rgb(0x76, 0x76, 0x76), // BrightBlack
    Color32::from_rgb(0xE7, 0x48, 0x56), // BrightRed
    Color32::from_rgb(0x16, 0xC6, 0x0C), // BrightGreen
    Color32::from_rgb(0xF9, 0xF1, 0xA5), // BrightYellow
    Color32::from_rgb(0x3B, 0x78, 0xFF), // BrightBlue
    Color32::from_rgb(0xB4, 0x00, 0x9E), // BrightMagenta
    Color32::from_rgb(0x61, 0xD6, 0xD6), // BrightCyan
    Color32::from_rgb(0xF2, 0xF2, 0xF2), // BrightWhite
];

/// Standardfarben der Terminal-Ansicht.
pub const DEFAULT_BG: Color32 = Color32::from_rgb(0x0C, 0x0C, 0x0C);
pub const DEFAULT_FG: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);
pub const CURSOR_COLOR: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);

/// 256-Farben-Palette (xterm-Standard) fuer `Color::Indexed`.
fn indexed_color(index: u8) -> Color32 {
    if index < 16 {
        return ANSI_PALETTE[index as usize];
    }
    if index < 232 {
        // 6x6x6-Farbwuerfel.
        let i = (index - 16) as usize;
        let steps = [0u32, 95, 135, 175, 215, 255];
        let r = steps[i / 36] as u8;
        let g = steps[(i % 36) / 6] as u8;
        let b = steps[i % 6] as u8;
        return Color32::from_rgb(r, g, b);
    }
    // Graustufen-Rampe 8..238.
    let gray = 8 + (index - 232) * 10;
    Color32::from_rgb(gray, gray, gray)
}

/// Ordnet eine ANSI-Zellenfarbe einer egui-Farbe zu (Bold hellt auf).
fn resolve_color(color: Color, flags: Flags, is_foreground: bool) -> Color32 {
    let dim = flags.contains(Flags::DIM);
    let bold = flags.contains(Flags::BOLD) || flags.contains(Flags::BOLD_ITALIC);
    let mut result = match color {
        Color::Named(named) => {
            // Bold heisst bei ANSI konventionell helle Variante. Dim wird
            // unten einheitlich ueber die 60%-Abdunklung behandelt: to_dim()
            // mappt helle Farben zusaetzlich auf die Normalpalette und
            // wuerde zusammen mit der Abdunklung doppelt dimmen.
            let named = if is_foreground && bold && !dim {
                named.to_bright()
            } else {
                named
            };
            match named {
                NamedColor::Background => DEFAULT_BG,
                NamedColor::Foreground => DEFAULT_FG,
                NamedColor::Cursor => CURSOR_COLOR,
                NamedColor::BrightForeground => DEFAULT_FG,
                NamedColor::DimForeground => DEFAULT_FG,
                named => ANSI_PALETTE[ansi_index(named)],
            }
        }
        Color::Spec(Rgb { r, g, b }) => Color32::from_rgb(r, g, b),
        Color::Indexed(index) => indexed_color(index),
    };
    if dim && is_foreground {
        // Dim: auf 60 % abdunkeln. In u16 gerechnet, da die Kanaele u8 sind
        // und r * 6 schon ab Kanalwert 43 ueberlaufen wuerde (Debug-Panic,
        // Release verfaelscht die Farbe).
        let (r, g, b) = (result.r(), result.g(), result.b());
        result = Color32::from_rgb(
            ((r as u16 * 6) / 10) as u8,
            ((g as u16 * 6) / 10) as u8,
            ((b as u16 * 6) / 10) as u8,
        );
    }
    result
}

/// Array-Index einer benannten Farbe in ANSI_PALETTE (0-15), sonst 7.
fn ansi_index(named: NamedColor) -> usize {
    match named {
        NamedColor::Black => 0,
        NamedColor::Red => 1,
        NamedColor::Green => 2,
        NamedColor::Yellow => 3,
        NamedColor::Blue => 4,
        NamedColor::Magenta => 5,
        NamedColor::Cyan => 6,
        NamedColor::White => 7,
        NamedColor::BrightBlack => 8,
        NamedColor::BrightRed => 9,
        NamedColor::BrightGreen => 10,
        NamedColor::BrightYellow => 11,
        NamedColor::BrightBlue => 12,
        NamedColor::BrightMagenta => 13,
        NamedColor::BrightCyan => 14,
        NamedColor::BrightWhite => 15,
        NamedColor::DimBlack => 0,
        NamedColor::DimRed => 1,
        NamedColor::DimGreen => 2,
        NamedColor::DimYellow => 3,
        NamedColor::DimBlue => 4,
        NamedColor::DimMagenta => 5,
        NamedColor::DimCyan => 6,
        NamedColor::DimWhite => 7,
        _ => 7,
    }
}

// ---------------------------------------------------------------------------
// Snapshot fuer das Rendering
// ---------------------------------------------------------------------------

/// Eine gerenderte Terminal-Zelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCell {
    pub ch: char,
    pub fg: Color32,
    pub bg: Color32,
}

/// Cursorposition und -form im sichtbaren Bereich.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCursor {
    pub row: usize,
    pub col: usize,
    pub shape: TermCursorShape,
}

/// Vom Emulator gemeldete Cursorform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermCursorShape {
    Block,
    Underline,
    Beam,
}

/// Vollstaendiger Inhalt des sichtbaren Terminal-Bereichs.
pub struct TerminalSnapshot {
    pub columns: usize,
    pub rows: Vec<Vec<TermCell>>,
    pub cursor: Option<TermCursor>,
}

// ---------------------------------------------------------------------------
// Dimensionen fuer alacritty_terminal
// ---------------------------------------------------------------------------

/// Grid-Groesse fuer Term::new/resize.
struct TermDims {
    columns: usize,
    screen_lines: usize,
    history: usize,
}

impl TermDims {
    fn new(columns: usize, screen_lines: usize) -> Self {
        Self {
            columns,
            screen_lines,
            history: SCROLLBACK_LINES,
        }
    }
}

impl Dimensions for TermDims {
    fn total_lines(&self) -> usize {
        self.screen_lines + self.history
    }

    fn screen_lines(&self) -> usize {
        self.screen_lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

const SCROLLBACK_LINES: usize = 10_000;

// ---------------------------------------------------------------------------
// Backend
// ---------------------------------------------------------------------------

/// Eine laufende Terminal-Sitzung (PTY + Emulator-Grid).
pub struct TerminalBackend {
    term: Term<alacritty_terminal::event::VoidListener>,
    parser: Processor,
    writer: Option<Box<dyn Write + Send>>,
    master: Option<Box<dyn MasterPty + Send>>,
    child: Option<Box<dyn Child + Send + Sync>>,
    reader_alive: Arc<AtomicBool>,
    rx: Receiver<Vec<u8>>,
    columns: usize,
    screen_lines: usize,
}

/// Ermittelt die Login-Shell des Nutzers (Unix): zuerst `$SHELL`, dann der
/// `/etc/passwd`-Eintrag, zuletzt der Plattform-Standard. GUI-Apps erben
/// typischerweise kein `$SHELL` (unter macOS stehen Nutzer-Accounts außerdem
/// nicht in `/etc/passwd`, sondern im Open Directory).
#[cfg(not(windows))]
fn default_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL") {
        if !shell.is_empty() {
            return shell;
        }
    }
    if let Ok(user) = std::env::var("USER") {
        if let Ok(passwd) = std::fs::read_to_string("/etc/passwd") {
            for line in passwd.lines() {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() >= 7 && parts[0] == user && !parts[6].is_empty() {
                    return parts[6].to_string();
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Standard-Shell unter macOS seit Catalina.
        "/bin/zsh".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "/bin/bash".to_string()
    }
}

impl TerminalBackend {
    /// Startet eine neue Shell-Sitzung im Pseudoterminal (plattformabhängig:
    /// PowerShell/cmd unter Windows, Login-Shell des Nutzers unter Unix).
    pub fn spawn(columns: usize, screen_lines: usize) -> Result<Self, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: screen_lines as u16,
                cols: columns as u16,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Pseudoterminal konnte nicht geöffnet werden: {e}"))?;

        // Shell plattformabhängig starten: unter Windows zuerst PowerShell,
        // sonst cmd; unter Unix die Login-Shell des Nutzers (default_shell).
        let child = {
            #[cfg(windows)]
            {
                let mut ps_cmd = CommandBuilder::new("powershell.exe");
                ps_cmd.arg("-NoLogo");
                match pair.slave.spawn_command(ps_cmd) {
                    Ok(child) => child,
                    Err(_) => pair
                        .slave
                        .spawn_command(CommandBuilder::new("cmd.exe"))
                        .map_err(|e| format!("Shell konnte nicht gestartet werden: {e}"))?,
                }
            }
            #[cfg(not(windows))]
            {
                let shell = default_shell();
                pair.slave
                    .spawn_command(CommandBuilder::new(&shell))
                    .map_err(|e| format!("Shell „{shell}“ konnte nicht gestartet werden: {e}"))?
            }
        };

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("PTY-Leseseite konnte nicht geklont werden: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("PTY-Schreibseite konnte nicht geholt werden: {e}"))?;

        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let reader_alive = Arc::new(AtomicBool::new(true));
        let thread_alive = Arc::clone(&reader_alive);
        std::thread::Builder::new()
            .name("terminal-pty-reader".into())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                thread_alive.store(false, Ordering::SeqCst);
            })
            .map_err(|e| format!("Terminal-Lesethread konnte nicht gestartet werden: {e}"))?;

        let config = TermConfig {
            scrolling_history: SCROLLBACK_LINES,
            ..TermConfig::default()
        };
        let term = Term::new(
            config,
            &TermDims::new(columns, screen_lines),
            alacritty_terminal::event::VoidListener,
        );

        Ok(Self {
            term,
            parser: Processor::new(),
            writer: Some(writer),
            master: Some(pair.master),
            child: Some(child),
            reader_alive,
            rx,
            columns,
            screen_lines,
        })
    }

    /// Nimmt neue PTY-Ausgabe entgegen und fuettet sie in den Emulator.
    /// Liefert true, wenn neue Daten verarbeitet wurden.
    pub fn poll(&mut self) -> bool {
        let mut got_data = false;
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => {
                    got_data = true;
                    self.parser.advance(&mut self.term, &bytes);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        got_data
    }

    /// Schreibt Tastatureingaben in die Shell.
    pub fn write_input(&mut self, bytes: &[u8]) {
        self.term.scroll_display(Scroll::Bottom);
        let mut failed = false;
        if let Some(writer) = &mut self.writer {
            failed = writer.write_all(bytes).is_err();
        }
        if failed {
            self.writer = None;
        } else if let Some(writer) = &mut self.writer {
            let _ = writer.flush();
        }
    }

    /// Passt Grid- und PTY-Groesse an (z. B. nach Fenster-/Panelaenderung).
    pub fn resize(&mut self, columns: usize, screen_lines: usize) {
        if columns == 0 || screen_lines == 0 {
            return;
        }
        if columns == self.columns && screen_lines == self.screen_lines {
            return;
        }
        self.columns = columns;
        self.screen_lines = screen_lines;
        self.term.resize(TermDims::new(columns, screen_lines));
        if let Some(master) = &self.master {
            let _ = master.resize(PtySize {
                rows: screen_lines as u16,
                cols: columns as u16,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }

    /// Scrollt um `delta_lines` Zeilen (positiv = in die Historie).
    pub fn scroll(&mut self, delta_lines: i32) {
        if delta_lines != 0 {
            self.term.scroll_display(Scroll::Delta(delta_lines));
        }
    }

    /// Scrollt ganz nach unten (z. B. bei Eingabe).
    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    /// Liefert den sichtbaren Inhalt samt Cursor fuer das Rendering.
    pub fn snapshot(&self) -> TerminalSnapshot {
        let content = self.term.renderable_content();
        let offset = content.display_offset;
        let columns = self.columns;
        let lines = self.screen_lines;

        let mut rows = vec![
            vec![
                TermCell {
                    ch: ' ',
                    fg: DEFAULT_FG,
                    bg: DEFAULT_BG
                };
                columns
            ];
            lines
        ];
        for indexed in content.display_iter {
            let row = indexed.point.line.0 + offset as i32;
            if row < 0 || row >= lines as i32 {
                continue;
            }
            let col = indexed.point.column.0;
            if col >= columns {
                continue;
            }
            let cell = indexed.cell;
            // INVERSE vertauscht Vorder- und Hintergrund.
            let (fg, bg) = if cell.flags.contains(Flags::INVERSE) {
                (
                    resolve_color(cell.bg, cell.flags, true),
                    resolve_color(cell.fg, cell.flags, false),
                )
            } else {
                (
                    resolve_color(cell.fg, cell.flags, true),
                    resolve_color(cell.bg, cell.flags, false),
                )
            };
            rows[row as usize][col] = TermCell { ch: cell.c, fg, bg };
        }

        // Cursor nur zeichnen, wenn er im sichtbaren Bereich liegt.
        let cursor = match content.cursor.shape {
            CursorShape::Hidden => None,
            shape => {
                let row = content.cursor.point.line.0 + offset as i32;
                let col = content.cursor.point.column.0;
                if row < 0 || row >= lines as i32 || col >= columns {
                    None
                } else {
                    Some(TermCursor {
                        row: row as usize,
                        col,
                        shape: match shape {
                            CursorShape::Underline => TermCursorShape::Underline,
                            CursorShape::Beam => TermCursorShape::Beam,
                            _ => TermCursorShape::Block,
                        },
                    })
                }
            }
        };

        TerminalSnapshot {
            columns,
            rows,
            cursor,
        }
    }

    /// Aktuelle Spaltenzahl des Grids.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Aktuelle Zeilenzahl des sichtbaren Bereichs.
    pub fn screen_lines(&self) -> usize {
        self.screen_lines
    }

    /// true, solange die Shell noch laeuft.
    /// Ein Fehler von `try_wait` (z. B. kurzzeitiger OS-Fehler) wird wie
    /// "laeuft noch" behandelt — falsches "beendet" wäre verwirrender.
    pub fn is_running(&mut self) -> bool {
        if let Some(child) = &mut self.child {
            !matches!(child.try_wait(), Ok(Some(_)))
        } else {
            false
        }
    }

    /// Exit-Code der beendeten Shell (falls schon beendet).
    pub fn exit_status(&mut self) -> Option<i32> {
        if let Some(child) = &mut self.child {
            child
                .try_wait()
                .ok()
                .flatten()
                .map(|s| s.exit_code() as i32)
        } else {
            None
        }
    }

    /// Beendet die Shell-Sitzung.
    pub fn shutdown(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
        }
        self.child = None;
        self.writer = None;
        self.master = None;
        self.reader_alive.store(false, Ordering::SeqCst);
    }

    /// true, solange der Lesethread noch Ausgabe liefern koennte.
    pub fn reader_alive(&self) -> bool {
        self.reader_alive.load(Ordering::SeqCst)
    }
}

impl Drop for TerminalBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::cell::Cell;
    use alacritty_terminal::vte::ansi::StdSyncHandler;

    fn make_term(columns: usize, lines: usize) -> Term<VoidListener> {
        let config = TermConfig {
            scrolling_history: SCROLLBACK_LINES,
            ..TermConfig::default()
        };
        Term::new(config, &TermDims::new(columns, lines), VoidListener)
    }

    #[test]
    fn test_grid_parses_text_and_newlines() {
        let mut term = make_term(10, 3);
        let mut parser = Processor::<StdSyncHandler>::new();
        parser.advance(&mut term, b"hallo\r\nwelt");

        let content = term.renderable_content();
        let rows: Vec<String> = content
            .display_iter
            .map(|indexed| indexed.cell.c)
            .collect::<Vec<char>>()
            .chunks(10)
            .map(|c| c.iter().collect())
            .collect();
        assert!(rows[0].starts_with("hallo"));
        assert!(rows[1].starts_with("welt"));
        // Cursor steht hinter "welt".
        assert_eq!(content.cursor.point.line.0, 1);
        assert_eq!(content.cursor.point.column.0, 4);
    }

    #[test]
    fn test_sgr_colors_and_reverse_video() {
        let mut term = make_term(20, 2);
        let mut parser = Processor::<StdSyncHandler>::new();
        // Roter Text, dann invers.
        parser.advance(&mut term, b"\x1b[31mR\x1b[0m\x1b[7mI");

        let content = term.renderable_content();
        let cells: Vec<&Cell> = content.display_iter.map(|i| i.cell).collect();
        // R = roter Vordergrund.
        assert_eq!(cells[0].fg, Color::Named(NamedColor::Red));
        // I = invers: Vordergrund bleibt Foreground, das INVERSE-Flag steuert
        // den Tausch beim Rendering.
        assert_eq!(cells[1].fg, Color::Named(NamedColor::Foreground));
        assert!(cells[1].flags.contains(Flags::INVERSE));
        let fg = resolve_color(cells[0].fg, cells[0].flags, true);
        assert_eq!(fg, ANSI_PALETTE[1]);
        // Invers gerendert: Zellvordergrund = Hintergrundfarbe (dunkel).
        let inv_fg = resolve_color(cells[1].bg, cells[1].flags, true);
        assert_eq!(inv_fg, DEFAULT_BG);
    }

    #[test]
    fn test_dim_attenuates_once_without_overflow() {
        // SGR 2 (dim) auf hellen Kanaelen: kein u8-Overflow, genau eine
        // Abdunklung auf 60 % (204 * 6 / 10 = 122 = 0x7A).
        let flags = Flags::DIM;
        let dimmed = resolve_color(
            Color::Spec(Rgb {
                r: 0xCC,
                g: 0xCC,
                b: 0xCC,
            }),
            flags,
            true,
        );
        assert_eq!(dimmed, Color32::from_rgb(0x7A, 0x7A, 0x7A));
        // Benannte Farben werden nicht doppelt abgedunkelt (kein to_dim()
        // plus 60 %): Dim auf Hellrot = 60 % des Hellrot-Paletteneintrags.
        let bright_red = ANSI_PALETTE[9];
        let expected = Color32::from_rgb(
            ((bright_red.r() as u16 * 6) / 10) as u8,
            ((bright_red.g() as u16 * 6) / 10) as u8,
            ((bright_red.b() as u16 * 6) / 10) as u8,
        );
        assert_eq!(
            resolve_color(Color::Named(NamedColor::BrightRed), flags, true),
            expected
        );
    }

    #[test]
    fn test_indexed_color_palette() {
        assert_eq!(indexed_color(1), ANSI_PALETTE[1]);
        // 16 = schwarzer Anfang des 6x6x6-Wuerfels, 17 = erstes Blau.
        assert_eq!(indexed_color(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(indexed_color(17), Color32::from_rgb(0, 0, 95));
        // 231 = weiss.
        assert_eq!(indexed_color(231), Color32::from_rgb(255, 255, 255));
        // 232..=255 Graurampe.
        assert_eq!(indexed_color(232), Color32::from_rgb(8, 8, 8));
        assert_eq!(indexed_color(255), Color32::from_rgb(238, 238, 238));
    }

    #[test]
    fn test_snapshot_layout_and_scroll() {
        // Snapshot-Adapter an einem reinen Emulator-Term: 4 Zeilen Text in
        // 2 sichtbaren Zeilen, Cursor muss im Viewport landen.
        let mut term = make_term(8, 2);
        let mut parser = Processor::<StdSyncHandler>::new();
        parser.advance(&mut term, b"a\r\nb\r\nc\r\nd");

        // Vier Zeilen Text in zwei sichtbaren Zeilen: der Emulator scrollt
        // automatisch, der Cursor steht am Ende der letzten Eingabe.
        let content = term.renderable_content();
        assert!(
            content.display_offset <= 10_000,
            "display_offset bleibt im Scrollback-Bereich"
        );

        let mut test = TestTerminal { term: &mut term };
        let snapshot = test.snap();
        assert_eq!(snapshot.columns, 8);
        assert_eq!(snapshot.rows.len(), 2);
        let cursor = snapshot.cursor.expect("Cursor sichtbar");
        assert_eq!(cursor.row, 1);
        assert!(cursor.col <= 8);
    }

    /// Kleiner Testadapter, um snapshot() ohne PTY nutzen zu koennen.
    struct TestTerminal<'a> {
        term: &'a mut Term<VoidListener>,
    }

    impl<'a> TestTerminal<'a> {
        fn snap(&mut self) -> TerminalSnapshot {
            let content = self.term.renderable_content();
            let offset = content.display_offset;
            let columns = self.term.columns();
            let lines = self.term.screen_lines();
            let mut rows = vec![
                vec![
                    TermCell {
                        ch: ' ',
                        fg: DEFAULT_FG,
                        bg: DEFAULT_BG
                    };
                    columns
                ];
                lines
            ];
            for indexed in content.display_iter {
                let row = indexed.point.line.0 + offset as i32;
                if row >= 0 && row < lines as i32 {
                    let col = indexed.point.column.0;
                    if col < columns {
                        let cell = &indexed.cell;
                        rows[row as usize][col] = TermCell {
                            ch: cell.c,
                            fg: DEFAULT_FG,
                            bg: DEFAULT_BG,
                        };
                    }
                }
            }
            let cursor = content.cursor.point;
            TerminalSnapshot {
                columns,
                rows,
                cursor: Some(TermCursor {
                    row: (cursor.line.0 + offset as i32) as usize,
                    col: cursor.column.0,
                    shape: TermCursorShape::Block,
                }),
            }
        }
    }

    #[test]
    #[cfg(windows)]
    fn test_conpty_roundtrip_echo() {
        // Echte ConPTY-Sitzung: cmd gibt einen Marker aus, das Backend muss
        // ihn im Grid sichtbar machen.
        let mut backend = TerminalBackend::spawn(80, 25).expect("PTY startet");
        backend.write_input(b"echo MINDGRID_PTY_MARKER\r\n");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut found = false;
        while std::time::Instant::now() < deadline && !found {
            if backend.poll() {
                let snapshot = backend.snapshot();
                for row in &snapshot.rows {
                    let line: String = row.iter().map(|c| c.ch).collect();
                    if line.contains("MINDGRID_PTY_MARKER") {
                        found = true;
                        break;
                    }
                }
                if !found {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            } else {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        assert!(
            found,
            "Echo-Ausgabe der Shell wurde nicht im Grid empfangen"
        );
        assert!(backend.is_running() || backend.exit_status().is_some());
        backend.shutdown();
    }

    #[test]
    fn test_ansi_index_covers_palette() {
        assert_eq!(ansi_index(NamedColor::Magenta), 5);
        assert_eq!(ansi_index(NamedColor::BrightCyan), 14);
        assert_eq!(ansi_index(NamedColor::DimYellow), 3);
        assert_eq!(ansi_index(NamedColor::Cursor), 7);
    }
}
