//! Projekt-/Mindmap-Bereich: mehrere Nutzer bearbeiten gemeinsam Mindmaps,
//! die in der geteilten SQLite-Datenbank liegen (Netzlaufwerk/UNC).
//!
//! Kollaborationsmodell:
//! - Knoten, Positionen und Farben liegen in der geteilten Datenbank; alle
//!   Clients laden sie im konfigurierbaren Sync-Intervall neu.
//! - Ein Heartbeat (`project_presence`) zeigt pro Projekt, wer gerade dabei
//!   ist und welchen Knoten der jeweilige Nutzer ausgewählt hat.
//! - Text-/Farbänderungen nutzen eine optimistische Sperre wie bei Notizen;
//!   Positionen sind "letzte Änderung gewinnt" (kontinuierliche Werte,
//!   kollisionsarm).

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use crate::icons::UiIcon;
use crate::models::{MindmapNode, MindmapPresence, Project};
use crate::theme::{contrasting_text_color, ThemePalette, RADIUS_BTN};
use crate::ui::{icon_button, icon_only_button, render_markdown_preview_colored, MindGridApp};

/// Heartbeat-Intervall (Präsenz + Live-Neuladen der Knoten).
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(2);
/// Backoff für Ladeversuche der Projektliste: Nach einem Fehlschlag wird
/// erst nach dieser Zeit erneut versucht — die blockierenden SQLite-Zugriffe
/// würden sonst in jedem Frame die UI ausbremsen.
const PROJECTS_LOAD_RETRY_INTERVAL: Duration = Duration::from_secs(5);
/// Präsenz-Fenster: Nutzer gelten als "aktiv", wenn der Heartbeat jünger ist.
const PRESENCE_WINDOW_SECS: i64 = 15;
/// Zoomgrenzen.
const MIN_ZOOM: f32 = 0.35;
const MAX_ZOOM: f32 = 2.5;
/// Knotengröße.
const NODE_MIN_WIDTH: f32 = 90.0;
const NODE_MAX_TEXT_WIDTH: f32 = 230.0;
const NODE_PADDING: Vec2 = Vec2::new(16.0, 11.0);
/// Schriftgröße des Knoten-Textes (etwas kompakter als der Notiz-Body).
const NODE_FONT_SIZE: f32 = 13.0;
/// Abstand beim Anlegen neuer Kindknoten.
const NEW_CHILD_OFFSET: Vec2 = Vec2::new(300.0, 0.0);
const NEW_SIBLING_OFFSET: Vec2 = Vec2::new(0.0, 80.0);

/// Feste Knoten-Farben (Hex); leer = Theme-Akzentfarbe.
pub const NODE_COLORS: &[&str] = &[
    "", "#4f46e5", "#059669", "#d97706", "#e11d48", "#0284c7", "#7c3aed", "#db2777", "#65a30d",
    "#78716c",
];

/// Hex-Farbe (`#rrggbb`) in eine egui-Farbe umwandeln; Fehler → Akzentfarbe.
/// Textfarben für einen Knoten: auf gefärbten Knoten kontrastreiche
/// Schwarz-/Weiß-Variante der Knotenfarbe, sonst Theme-Farben.
fn node_text_colors(node: &MindmapNode, p: &ThemePalette) -> (Color32, Color32, Color32) {
    if node.color.is_empty() {
        (p.text_primary, p.text_muted, p.accent_text)
    } else {
        let fg = contrasting_text_color(parse_node_color(&node.color, p.accent));
        (fg, fg.gamma_multiply(0.8), fg)
    }
}

/// Rendert den Markdown-Inhalt eines Knotens in ein Child-UI. Der Knotentext
/// wird etwas kompakter gesetzt als der Notiz-Body.
fn render_node_markdown(
    ui: &mut egui::Ui,
    text: &str,
    p: &ThemePalette,
    text_color: Color32,
    muted: Color32,
    accent_text: Color32,
) {
    ui.set_max_width(NODE_MAX_TEXT_WIDTH);
    ui.style_mut().text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(NODE_FONT_SIZE, egui::FontFamily::Proportional),
    );
    render_markdown_preview_colored(
        ui,
        if text.is_empty() { " " } else { text },
        p,
        false,
        text_color,
        muted,
        accent_text,
    );
}

fn parse_node_color(hex: &str, accent: Color32) -> Color32 {
    let hex = hex.trim();
    // Slicing nur für reines ASCII — `len()` zählt Bytes, und der Wert kommt
    // ungeprüft aus der geteilten Datenbank (z. B. "#äöü" hat 7 Bytes, aber
    // kein sicheres ASCII-Slicing an den Grenzen).
    if hex.len() == 7 && hex.starts_with('#') && hex.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[1..3], 16),
            u8::from_str_radix(&hex[3..5], 16),
            u8::from_str_radix(&hex[5..7], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    accent
}

/// Stabile, angenehme Farbe für Präsenz-Badges (Hash aus dem Nutzernamen).
fn presence_color(name: &str) -> Color32 {
    let palette = [
        Color32::from_rgb(79, 70, 229),
        Color32::from_rgb(5, 150, 105),
        Color32::from_rgb(217, 119, 6),
        Color32::from_rgb(225, 29, 72),
        Color32::from_rgb(2, 132, 199),
        Color32::from_rgb(124, 58, 237),
        Color32::from_rgb(219, 39, 119),
        Color32::from_rgb(101, 163, 13),
    ];
    let mut hash: u64 = 5381;
    for b in name.as_bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(*b as u64);
    }
    palette[(hash % palette.len() as u64) as usize]
}

/// Zufällige Client-ID (hex), damit mehrere Fenster derselben Maschine
/// unterscheidbar bleiben.
fn new_client_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_err() {
        // Fallback: Zeitstempel als Entropiequelle.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        bytes.copy_from_slice(&nanos.to_le_bytes());
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Gesamter UI-Zustand des Mindmap-Bereichs.
pub struct MindmapState {
    pub projects: Vec<Project>,
    pub projects_loaded: bool,
    pub active_project: Option<i64>,
    /// `updated_at` des aktiven Projekts (optimistische Sperre für Umbenennen).
    pub active_project_updated_at: String,
    pub nodes: Vec<MindmapNode>,
    pub presence: Vec<MindmapPresence>,
    pub client_id: String,
    pub selected_node: Option<i64>,
    pub dragging_node: Option<i64>,
    pub drag_grab: Vec2,
    pub drag_moved: bool,
    pub pan: Vec2,
    pub zoom: f32,
    pub editing_node: Option<i64>,
    pub edit_buffer: String,
    pub edit_updated_at: String,
    pub edit_request_focus: bool,
    /// Bildschirmrechtecke der Knoten des letzten Frames (Hit-Test/Overlay).
    pub node_rects: HashMap<i64, Rect>,
    /// Cache für die gemessene Markdown-Inhaltsgröße der Knoten,
    /// Schlüssel = (Knoten-ID, Text) — spart das doppelte Rendern pro Frame.
    pub node_content_cache: HashMap<(i64, String), Vec2>,
    pub pending_node_delete: Option<(i64, usize)>,
    pub pending_project_delete: Option<(i64, String)>,
    pub show_new_project: bool,
    pub new_project_name: String,
    pub new_project_desc: String,
    pub show_edit_project: bool,
    pub edit_project_name: String,
    pub edit_project_desc: String,
    pub last_heartbeat: Instant,
    /// Zeitstempel des letzten Ladeversuchs der Projektliste (Backoff).
    pub last_load_attempt: Instant,
    pub needs_initial_center: bool,
}

impl Default for MindmapState {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            projects_loaded: false,
            active_project: None,
            active_project_updated_at: String::new(),
            nodes: Vec::new(),
            presence: Vec::new(),
            client_id: new_client_id(),
            selected_node: None,
            dragging_node: None,
            drag_grab: Vec2::ZERO,
            drag_moved: false,
            pan: Vec2::ZERO,
            zoom: 1.0,
            editing_node: None,
            edit_buffer: String::new(),
            edit_updated_at: String::new(),
            edit_request_focus: false,
            node_rects: HashMap::new(),
            node_content_cache: HashMap::new(),
            pending_node_delete: None,
            pending_project_delete: None,
            show_new_project: false,
            new_project_name: String::new(),
            new_project_desc: String::new(),
            show_edit_project: false,
            edit_project_name: String::new(),
            edit_project_desc: String::new(),
            last_heartbeat: Instant::now() - HEARTBEAT_INTERVAL,
            last_load_attempt: Instant::now() - PROJECTS_LOAD_RETRY_INTERVAL,
            needs_initial_center: true,
        }
    }
}

impl MindmapState {
    fn node_by_id(&self, id: i64) -> Option<&MindmapNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    fn active_project_meta(&self) -> Option<&Project> {
        let id = self.active_project?;
        self.projects.iter().find(|p| p.id == id)
    }

    /// Menge aller Nachkommen-IDs eines Knotens (ohne den Knoten selbst).
    fn descendant_ids(&self, id: i64) -> HashSet<i64> {
        let mut out = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(id);
        while let Some(cur) = queue.pop_front() {
            for n in &self.nodes {
                if n.parent_id == Some(cur) && out.insert(n.id) {
                    queue.push_back(n.id);
                }
            }
        }
        out
    }

    /// Root-Knoten-IDs (parent_id IS NULL).
    fn root_ids(&self) -> Vec<i64> {
        self.nodes
            .iter()
            .filter(|n| n.parent_id.is_none())
            .map(|n| n.id)
            .collect()
    }
}

impl MindGridApp {
    /// Lädt die Projektliste einmalig (beim ersten Öffnen des Bereichs).
    pub(crate) fn mindmap_ensure_loaded(&mut self) {
        if self.mindmap.projects_loaded {
            return;
        }
        if self.db.is_none() {
            // Ohne Datenbank gibt es nichts zu laden — Versuch nicht endlos
            // wiederholen.
            self.mindmap.projects_loaded = true;
            return;
        }
        // Backoff: Nach einem Fehlschlag (z. B. Netzlaufwerk nicht
        // erreichbar) nicht in jedem Frame erneut versuchen — die
        // blockierenden SQLite-Zugriffe würden sonst die UI dauerhaft
        // ausbremsen und die Statusmeldung in jedem Frame erneuern.
        if self.mindmap.last_load_attempt.elapsed() < PROJECTS_LOAD_RETRY_INTERVAL {
            return;
        }
        self.mindmap.last_load_attempt = Instant::now();
        let ok = self.mindmap_reload_projects();
        // Flag erst bei Erfolg setzen — bei einem Fehler (z. B. Netzlaufwerk
        // momentan nicht erreichbar) versucht der nächste Aufruf es erneut.
        self.mindmap.projects_loaded = ok;
        if ok && self.mindmap.active_project.is_none() {
            self.mindmap.active_project = self.mindmap.projects.first().map(|p| p.id);
        }
        self.mindmap_reload_nodes();
    }

    /// Projektliste neu laden (aktives Projekt beibehalten, wenn möglich).
    pub(crate) fn mindmap_reload_projects(&mut self) -> bool {
        let Some(db) = self.db.as_ref() else {
            return false;
        };
        match db.get_projects() {
            Ok(projects) => {
                self.mindmap.projects = projects;
                if let Some(active) = self.mindmap.active_project {
                    if !self.mindmap.projects.iter().any(|p| p.id == active) {
                        self.mindmap.active_project = None;
                    }
                }
                if self.mindmap.active_project.is_none() {
                    self.mindmap.active_project = self.mindmap.projects.first().map(|p| p.id);
                }
                if let Some(meta) = self.mindmap.active_project_meta() {
                    self.mindmap.active_project_updated_at = meta.updated_at.clone();
                }
                true
            }
            Err(e) => {
                self.set_status(format!("Projekte konnten nicht geladen werden: {e}"), true);
                false
            }
        }
    }

    /// Knoten des aktiven Projekts neu laden.
    pub(crate) fn mindmap_reload_nodes(&mut self) {
        // Während ein Knoten gezogen wird, nicht aus der DB neu laden: Die
        // Drag-Position existiert nur in self.mindmap.nodes und würde durch
        // die DB-Daten überschrieben — drag_stopped würde dann die alte
        // Position persistieren (Knoten springt zurück). Der Reload wird
        // nachgeholt, sobald der Drag beendet ist (siehe mindmap_draw_canvas).
        if self.mindmap.dragging_node.is_some() {
            return;
        }
        let Some(project_id) = self.mindmap.active_project else {
            self.mindmap.nodes.clear();
            return;
        };
        let Some(db) = self.db.as_ref() else {
            return;
        };
        match db.get_nodes_for_project(project_id) {
            Ok(nodes) => {
                // Ausgewählten/bearbeiteten Knoten verwerfen, falls gelöscht.
                if let Some(sel) = self.mindmap.selected_node {
                    if !nodes.iter().any(|n| n.id == sel) {
                        self.mindmap.selected_node = None;
                    }
                }
                if let Some(edit) = self.mindmap.editing_node {
                    if !nodes.iter().any(|n| n.id == edit) {
                        self.mindmap.editing_node = None;
                    }
                }
                self.mindmap.nodes = nodes;
                // Texte kommen neu aus der DB — Mess-Cache verwerfen.
                self.mindmap.node_content_cache.clear();
                if self.mindmap.needs_initial_center {
                    self.mindmap.needs_initial_center = false;
                    self.mindmap_center_on_content(Vec2::new(800.0, 600.0));
                }
            }
            Err(e) => self.set_status(format!("Mindmap konnte nicht geladen werden: {e}"), true),
        }
    }

    /// Heartbeat + Live-Neuladen; wird im Update-Loop aufgerufen.
    pub(crate) fn mindmap_tick(&mut self) {
        if !self.config.show_mindmap {
            return;
        }
        self.mindmap_ensure_loaded();
        if self.mindmap.last_heartbeat.elapsed() < HEARTBEAT_INTERVAL {
            return;
        }
        self.mindmap.last_heartbeat = Instant::now();
        let Some(project_id) = self.mindmap.active_project else {
            return;
        };
        let node_id = self.mindmap.selected_node;
        let client_id = self.mindmap.client_id.clone();
        let user_name = self.current_author.clone();
        let heartbeat = {
            let Some(db) = self.db.as_mut() else {
                return;
            };
            db.heartbeat_presence(project_id, &client_id, &user_name, node_id)
        };
        if let Err(e) = heartbeat {
            self.set_status(e, true);
        }
        self.mindmap_reload_nodes();
        let presence = {
            let Some(db) = self.db.as_ref() else {
                return;
            };
            db.get_active_presence(project_id, PRESENCE_WINDOW_SECS)
        };
        match presence {
            Ok(rows) => self.mindmap.presence = rows,
            Err(e) => self.set_status(e, true),
        }
    }

    /// Aufräumen beim Beenden/Wechseln: eigenen Heartbeat entfernen.
    pub(crate) fn mindmap_on_exit(&mut self) {
        let Some(db) = self.db.as_mut() else {
            return;
        };
        let client_id = self.mindmap.client_id.clone();
        if let Err(e) = db.clear_presence(&client_id) {
            eprintln!("Präsenz konnte nicht entfernt werden: {e}");
        }
    }

    /// Mindmap-Inhalt ins Zentrum rücken (nach Projektwechsel/Start).
    fn mindmap_center_on_content(&mut self, viewport: Vec2) {
        if self.mindmap.nodes.is_empty() {
            return;
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for n in &self.mindmap.nodes {
            min_x = min_x.min(n.pos_x);
            min_y = min_y.min(n.pos_y);
            max_x = max_x.max(n.pos_x);
            max_y = max_y.max(n.pos_y);
        }
        let center = Vec2::new(
            ((min_x + max_x) / 2.0) as f32,
            ((min_y + max_y) / 2.0) as f32,
        );
        self.mindmap.pan = viewport * 0.5 - center;
    }

    /// Automatisches Baum-Layout berechnen und Positionen in der DB speichern
    /// (alle Clients sehen dasselbe Layout nach dem nächsten Sync).
    fn mindmap_apply_auto_layout(&mut self) {
        if self.mindmap.nodes.is_empty() {
            return;
        }
        let roots = self.mindmap.root_ids();
        // Kinder-Listen je Knoten.
        let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
        for n in &self.mindmap.nodes {
            if let Some(p) = n.parent_id {
                children.entry(p).or_default().push(n.id);
            }
        }
        for list in children.values_mut() {
            list.sort_unstable();
        }

        // Blätter stapeln (in-order), Eltern zentrieren über ihren Kindern.
        const LEVEL_GAP: f64 = 300.0;
        const LEAF_GAP: f64 = 90.0;
        let mut next_y: f64 = 0.0;
        let mut new_pos: HashMap<i64, (f64, f64)> = HashMap::new();

        fn assign(
            id: i64,
            depth: f64,
            children: &HashMap<i64, Vec<i64>>,
            next_y: &mut f64,
            out: &mut HashMap<i64, (f64, f64)>,
        ) {
            let kids = children.get(&id).map(|v| v.as_slice()).unwrap_or(&[]);
            let y = if kids.is_empty() {
                let y = *next_y;
                *next_y += LEAF_GAP;
                y
            } else {
                let mut child_ys = Vec::with_capacity(kids.len());
                for &k in kids {
                    assign(k, depth + 1.0, children, next_y, out);
                    if let Some((_, ky)) = out.get(&k) {
                        child_ys.push(*ky);
                    }
                }
                // Doppelte Berechnung vermeiden: Kinder wurden bereits gesetzt.
                child_ys.iter().sum::<f64>() / child_ys.len() as f64
            };
            out.insert(id, (depth * LEVEL_GAP, y));
        }

        for &root in &roots {
            assign(root, 0.0, &children, &mut next_y, &mut new_pos);
        }

        let Some(db) = self.db.as_mut() else {
            return;
        };
        for (id, (x, y)) in &new_pos {
            if let Err(e) = db.update_node_position(*id, *x, *y) {
                self.set_status(e, true);
                return;
            }
        }
        self.mindmap_reload_nodes();
        self.set_status("Automatisches Layout angewendet.", false);
    }

    /// Neuen Kindknoten am ausgewählten Knoten anlegen (Tab / +).
    fn mindmap_add_child(&mut self) {
        let Some(parent_id) = self.mindmap.selected_node else {
            return;
        };
        let Some(parent) = self.mindmap.node_by_id(parent_id).cloned() else {
            return;
        };
        let Some(project_id) = self.mindmap.active_project else {
            return;
        };
        let pos = (parent.pos_x + NEW_CHILD_OFFSET.x as f64, parent.pos_y);
        self.mindmap_create_node(project_id, Some(parent_id), &parent.color, pos);
    }

    /// Neuen Geschwisterknoten am ausgewählten Knoten anlegen (Enter).
    fn mindmap_add_sibling(&mut self) {
        let Some(selected) = self.mindmap.selected_node else {
            return;
        };
        let Some(node) = self.mindmap.node_by_id(selected).cloned() else {
            return;
        };
        let Some(project_id) = self.mindmap.active_project else {
            return;
        };
        let Some(parent_id) = node.parent_id else {
            // Wurzelknoten: Geschwister am Root gibt es nicht → Kind anlegen.
            self.mindmap_add_child();
            return;
        };
        let pos = (node.pos_x, node.pos_y + NEW_SIBLING_OFFSET.y as f64);
        self.mindmap_create_node(project_id, Some(parent_id), &node.color, pos);
    }

    fn mindmap_create_node(
        &mut self,
        project_id: i64,
        parent_id: Option<i64>,
        color: &str,
        pos: (f64, f64),
    ) {
        let author = self.current_author.clone();
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.insert_node(
            project_id,
            parent_id,
            "Neuer Knoten",
            color,
            pos.0,
            pos.1,
            &author,
        ) {
            Ok(id) => {
                self.mindmap.selected_node = Some(id);
                self.mindmap_reload_nodes();
                // Direkt in die Bearbeitung springen.
                self.mindmap.editing_node = Some(id);
                self.mindmap.edit_buffer.clear();
                if let Some(n) = self.mindmap.node_by_id(id) {
                    self.mindmap.edit_updated_at = n.updated_at.clone();
                }
                self.mindmap.edit_request_focus = true;
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Text/Farbe eines Knotens speichern (optimistische Sperre).
    fn mindmap_commit_edit(&mut self) {
        let Some(id) = self.mindmap.editing_node else {
            return;
        };
        self.mindmap.editing_node = None;
        let text = self.mindmap.edit_buffer.trim().to_string();
        if text.is_empty() {
            // Leere Eingabe → Änderung verwerfen.
            return;
        }
        let expected = self.mindmap.edit_updated_at.clone();
        let Some(node) = self.mindmap.node_by_id(id).cloned() else {
            return;
        };
        if node.text == text {
            return;
        }
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.update_node(id, &text, &node.color, Some(&expected)) {
            Ok(()) => self.mindmap_reload_nodes(),
            Err(e) => {
                self.set_status(e, true);
                self.mindmap_reload_nodes();
            }
        }
    }

    /// Farbe des ausgewählten Knotens setzen.
    fn mindmap_set_node_color(&mut self, color: &str) {
        let Some(id) = self.mindmap.selected_node else {
            return;
        };
        let Some(node) = self.mindmap.node_by_id(id).cloned() else {
            return;
        };
        if node.color == color {
            return;
        }
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.update_node(id, &node.text, color, Some(&node.updated_at)) {
            Ok(()) => self.mindmap_reload_nodes(),
            Err(e) => {
                self.set_status(e, true);
                self.mindmap_reload_nodes();
            }
        }
    }

    /// Knoten löschen (nach Bestätigung).
    fn mindmap_delete_node(&mut self, id: i64) {
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.delete_node(id) {
            Ok(_) => {
                if self.mindmap.selected_node == Some(id) {
                    self.mindmap.selected_node = None;
                }
                if self.mindmap.editing_node == Some(id) {
                    self.mindmap.editing_node = None;
                }
                self.mindmap_reload_nodes();
                self.set_status("Knoten samt Unterknoten gelöscht.", false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Projekt umbenennen (optimistische Sperre).
    fn mindmap_commit_project_edit(&mut self) {
        let Some(id) = self.mindmap.active_project else {
            return;
        };
        self.mindmap.show_edit_project = false;
        let name = self.mindmap.edit_project_name.trim().to_string();
        let desc = self.mindmap.edit_project_desc.trim().to_string();
        let expected = self.mindmap.active_project_updated_at.clone();
        if name.is_empty() {
            self.set_status("Der Projektname darf nicht leer sein.", true);
            return;
        }
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.update_project(id, &name, &desc, Some(&expected)) {
            Ok(()) => {
                self.mindmap_reload_projects();
                self.set_status("Projekt gespeichert.", false);
            }
            Err(e) => {
                self.mindmap_reload_projects();
                self.set_status(e, true);
            }
        }
    }

    /// Projekt löschen (nach Bestätigung).
    fn mindmap_delete_project_by_id(&mut self, id: i64) {
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.delete_project(id) {
            Ok(_) => {
                self.mindmap.active_project = None;
                self.mindmap.nodes.clear();
                self.mindmap.presence.clear();
                self.mindmap.selected_node = None;
                self.mindmap.editing_node = None;
                self.mindmap_reload_projects();
                self.mindmap_reload_nodes();
                self.set_status("Projekt gelöscht.", false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Projekt anlegen (Dialog "Neues Projekt").
    fn mindmap_create_project(&mut self) {
        self.mindmap.show_new_project = false;
        let name = self.mindmap.new_project_name.trim().to_string();
        let desc = self.mindmap.new_project_desc.trim().to_string();
        if name.is_empty() {
            self.set_status("Der Projektname darf nicht leer sein.", true);
            return;
        }
        let author = self.current_author.clone();
        let Some(db) = self.db.as_mut() else {
            return;
        };
        match db.insert_project(&name, &desc, &author, &name) {
            Ok(id) => {
                self.mindmap.new_project_name.clear();
                self.mindmap.new_project_desc.clear();
                self.mindmap.active_project = Some(id);
                self.mindmap.selected_node = None;
                self.mindmap.needs_initial_center = true;
                self.mindmap_reload_projects();
                self.mindmap_reload_nodes();
                self.set_status(format!("Projekt „{name}“ angelegt."), false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    // ------------------------------------------------------------------
    // Rendering
    // ------------------------------------------------------------------

    pub fn render_mindmap_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        self.mindmap_ensure_loaded();

        self.render_mindmap_sidebar(ctx, p);
        self.render_mindmap_canvas(ctx, p);
        self.render_mindmap_modals(ctx, p);
        self.render_mindmap_edit_overlay(ctx, p);
    }

    fn render_mindmap_sidebar(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::SidePanel::left("mindmap_projects_panel")
            .resizable(true)
            .default_width(280.0)
            .min_width(210.0)
            .max_width(420.0)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Projekte")
                        .strong()
                        .size(16.0)
                        .color(p.text_primary),
                );
                ui.add_space(6.0);

                if icon_button(ui, p, UiIcon::PlusNew, 17.0, "Neues Projekt", false)
                    .on_hover_text("Gemeinsames Projekt mit Mindmap anlegen")
                    .clicked()
                {
                    self.mindmap.new_project_name.clear();
                    self.mindmap.new_project_desc.clear();
                    self.mindmap.show_new_project = true;
                }

                ui.add_space(8.0);
                ScrollArea::vertical().show(ui, |ui| {
                    let projects = self.mindmap.projects.clone();
                    for project in &projects {
                        let active = self.mindmap.active_project == Some(project.id);
                        let fill = if active {
                            p.accent_soft
                        } else {
                            Color32::TRANSPARENT
                        };
                        let frame = Frame::new()
                            .fill(fill)
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 8));
                        let resp = frame.show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(RichText::new(&project.name).strong().size(14.5).color(
                                if active {
                                    p.accent_text
                                } else {
                                    p.text_primary
                                },
                            ));
                            let creator = if project.created_by.is_empty() {
                                String::new()
                            } else {
                                format!("von {}", project.created_by)
                            };
                            if !creator.is_empty() {
                                ui.label(RichText::new(creator).size(12.0).color(p.text_muted));
                            }
                        });
                        let row = resp
                            .response
                            .interact(Sense::click())
                            .on_hover_text("Projekt öffnen");
                        if row.clicked() && self.mindmap.active_project != Some(project.id) {
                            self.mindmap.active_project = Some(project.id);
                            self.mindmap.selected_node = None;
                            self.mindmap.editing_node = None;
                            self.mindmap.needs_initial_center = true;
                            self.mindmap.presence.clear();
                            self.mindmap_reload_projects();
                            self.mindmap_reload_nodes();
                        }
                        ui.add_space(2.0);
                    }
                });

                // Präsenz: Wer ist gerade in diesem Projekt?
                if let Some(meta) = self.mindmap.active_project_meta() {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Aktiv in diesem Projekt")
                            .strong()
                            .size(13.5)
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    for presence in &self.mindmap.presence {
                        let is_me = presence.client_id == self.mindmap.client_id;
                        let color = presence_color(&presence.user_name);
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 5.0, color);
                            ui.label(
                                RichText::new(format!(
                                    "{}{}",
                                    presence.user_name,
                                    if is_me { " (ich)" } else { "" }
                                ))
                                .size(12.5)
                                .color(p.text_muted),
                            );
                        });
                    }
                    if self.mindmap.presence.is_empty() {
                        ui.label(
                            RichText::new("Niemand sonst ist gerade hier.")
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    }
                    ui.label(
                        RichText::new(format!(
                            "Änderungen werden automatisch synchronisiert ({}).",
                            meta.updated_at
                        ))
                        .size(11.0)
                        .color(p.text_muted),
                    );
                }
            });
    }

    fn render_mindmap_canvas(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg_main).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                // Werkzeugleiste
                egui::TopBottomPanel::top("mindmap_toolbar")
                    .frame(
                        Frame::new()
                            .fill(p.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, p.border_subtle))
                            .inner_margin(Margin::symmetric(12, 7)),
                    )
                    .show_inside(ui, |ui| {
                        ui.horizontal(|ui| {
                            let project_name = self
                                .mindmap
                                .active_project_meta()
                                .map(|pr| pr.name.clone())
                                .unwrap_or_else(|| "Kein Projekt".to_string());
                            ui.label(
                                RichText::new(&project_name)
                                    .strong()
                                    .size(15.0)
                                    .color(p.text_primary),
                            );
                            ui.separator();

                            if icon_button(ui, p, UiIcon::Edit, 16.5, "Umbenennen", false)
                                .on_hover_text("Projekt umbenennen / Beschreibung ändern")
                                .clicked()
                                && self.mindmap.active_project.is_some()
                            {
                                let (name, desc) = self
                                    .mindmap
                                    .active_project_meta()
                                    .map(|meta| (meta.name.clone(), meta.description.clone()))
                                    .unwrap_or_default();
                                self.mindmap.edit_project_name = name;
                                self.mindmap.edit_project_desc = desc;
                                self.mindmap.show_edit_project = true;
                            }
                            if icon_button(ui, p, UiIcon::Delete, 16.5, "Löschen", false)
                                .on_hover_text("Projekt mitsamt Mindmap löschen")
                                .clicked()
                            {
                                if let Some(meta) = self.mindmap.active_project_meta() {
                                    self.mindmap.pending_project_delete =
                                        Some((meta.id, meta.name.clone()));
                                }
                            }

                            ui.separator();
                            if icon_button(ui, p, UiIcon::SortDesc, 16.5, "Auto-Layout", false)
                                .on_hover_text("Baum-Layout automatisch anordnen (für alle)")
                                .clicked()
                            {
                                self.mindmap_apply_auto_layout();
                            }
                            if icon_only_button(
                                ui,
                                p,
                                UiIcon::Refresh,
                                16.0,
                                Vec2::splat(28.0),
                                None,
                                p.bg_hover,
                                "Ansicht zurücksetzen",
                            )
                            .clicked()
                            {
                                self.mindmap.zoom = 1.0;
                                self.mindmap.needs_initial_center = true;
                                self.mindmap_center_on_content(ui.available_size());
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{:>3.0}%",
                                            self.mindmap.zoom * 100.0
                                        ))
                                        .size(12.0)
                                        .color(p.text_muted),
                                    );
                                },
                            );
                        });
                    });

                // Farben + Knoten-Aktionen
                egui::TopBottomPanel::top("mindmap_node_actions")
                    .frame(
                        Frame::new()
                            .fill(p.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, p.border_subtle))
                            .inner_margin(Margin::symmetric(12, 7)),
                    )
                    .show_inside(ui, |ui| {
                        ui.horizontal(|ui| {
                            let has_selection = self.mindmap.selected_node.is_some();
                            if icon_button(
                                ui,
                                p,
                                UiIcon::PlusNew,
                                16.5,
                                "Unterknoten",
                                has_selection,
                            )
                            .on_hover_text("Unterknoten am ausgewählten Knoten anlegen (Tab)")
                            .clicked()
                            {
                                self.mindmap_add_child();
                            }
                            if icon_button(ui, p, UiIcon::Copy, 16.5, "Geschwister", has_selection)
                                .on_hover_text("Knoten auf derselben Ebene anlegen (Enter)")
                                .clicked()
                            {
                                self.mindmap_add_sibling();
                            }
                            if icon_button(
                                ui,
                                p,
                                UiIcon::Delete,
                                16.5,
                                "Knoten löschen",
                                has_selection,
                            )
                            .on_hover_text("Knoten samt Unterknoten löschen (Entf)")
                            .clicked()
                            {
                                self.mindmap_request_delete_selected();
                            }

                            ui.separator();
                            ui.label(RichText::new("Farbe:").size(12.5).color(p.text_muted));
                            for hex in NODE_COLORS {
                                let color = if hex.is_empty() {
                                    p.accent
                                } else {
                                    parse_node_color(hex, p.accent)
                                };
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                let stroke = if self.color_matches_selected(hex) {
                                    Stroke::new(2.5_f32, p.text_primary)
                                } else {
                                    Stroke::new(1.0_f32, p.border)
                                };
                                ui.painter().rect(
                                    rect,
                                    CornerRadius::same(6),
                                    color,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                                if resp.clicked() {
                                    self.mindmap_set_node_color(hex);
                                }
                                let label = if hex.is_empty() {
                                    "Akzentfarbe (Theme)"
                                } else {
                                    hex
                                };
                                resp.on_hover_text(label);
                            }
                        });
                    });

                // Canvas
                let canvas_frame = egui::Frame::new().fill(p.bg_main);
                canvas_frame.show(ui, |ui| {
                    let (canvas_rect, canvas_resp) =
                        ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                    self.mindmap_draw_canvas(ui, p, canvas_rect, &canvas_resp);
                });
            });
    }

    fn color_matches_selected(&self, hex: &str) -> bool {
        self.mindmap
            .selected_node
            .and_then(|id| self.mindmap.node_by_id(id))
            .map(|n| n.color == hex)
            .unwrap_or(false)
    }

    fn mindmap_request_delete_selected(&mut self) {
        let Some(id) = self.mindmap.selected_node else {
            return;
        };
        let count = self.mindmap.descendant_ids(id).len() + 1;
        self.mindmap.pending_node_delete = Some((id, count));
    }

    fn mindmap_draw_canvas(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        canvas_rect: Rect,
        canvas_resp: &egui::Response,
    ) {
        let to_screen = |world: Pos2, pan: Vec2, zoom: f32| -> Pos2 {
            Pos2::new(
                canvas_rect.left() + world.x * zoom + pan.x,
                canvas_rect.top() + world.y * zoom + pan.y,
            )
        };

        // Zoom per Mausrad (um die Mausposition herum).
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if canvas_resp.hovered() && scroll.abs() > 0.01 {
            let factor = (-scroll / 200.0).exp();
            let new_zoom = (self.mindmap.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
            if let Some(pointer) = canvas_resp.hover_pos() {
                // Weltkoordinate unter der Maus festhalten.
                let world = Pos2::new(
                    (pointer.x - canvas_rect.left() - self.mindmap.pan.x) / self.mindmap.zoom,
                    (pointer.y - canvas_rect.top() - self.mindmap.pan.y) / self.mindmap.zoom,
                );
                self.mindmap.pan.x = pointer.x - canvas_rect.left() - world.x * new_zoom;
                self.mindmap.pan.y = pointer.y - canvas_rect.top() - world.y * new_zoom;
            }
            self.mindmap.zoom = new_zoom;
        }

        // Pan per Hintergrund-Drag (nur wenn kein Knoten gezogen wird).
        if canvas_resp.dragged() && self.mindmap.dragging_node.is_none() {
            self.mindmap.pan += canvas_resp.drag_delta();
        }

        let painter = ui.painter_at(canvas_rect);
        let zoom = self.mindmap.zoom;
        let pan = self.mindmap.pan;

        // --- Layout-Pass: Knotenrechtecke berechnen (Weltkoordinaten).
        // Die Größe ergibt sich aus dem gerenderten Markdown-Inhalt; der
        // Inhalt wird hier gemessen und im Zeichen-Pass erneut gezeichnet
        // (dort malt das Knoten-Rechteck darüber).
        let mut rects: HashMap<i64, Rect> = HashMap::new();
        let mut content_sizes: HashMap<i64, Vec2> = HashMap::new();
        for node in &self.mindmap.nodes {
            let (text, muted, accent_text) = node_text_colors(node, p);
            let center_screen =
                to_screen(Pos2::new(node.pos_x as f32, node.pos_y as f32), pan, zoom);
            // Größe aus dem Cache, solange sich der Knotentext nicht geändert hat.
            let content = match self
                .mindmap
                .node_content_cache
                .get(&(node.id, node.text.clone()))
            {
                Some(c) => *c,
                None => {
                    let mut content = Vec2::new(1.0, 1.0);
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_min_size(
                                center_screen,
                                Vec2::new(NODE_MAX_TEXT_WIDTH, 4000.0),
                            ))
                            .sense(Sense::hover()),
                        |ui| {
                            render_node_markdown(ui, &node.text, p, text, muted, accent_text);
                            content = ui.min_rect().size();
                        },
                    );
                    self.mindmap
                        .node_content_cache
                        .insert((node.id, node.text.clone()), content);
                    content
                }
            };
            let size = (content + NODE_PADDING * 2.0).max(Vec2::new(NODE_MIN_WIDTH, 34.0));
            content_sizes.insert(node.id, content);
            rects.insert(node.id, Rect::from_center_size(center_screen, size));
        }
        self.mindmap.node_rects = rects.clone();

        // --- Kanten (geschwungene Bezier-Annäherung als Linienzug).
        let node_by_id: HashMap<i64, &MindmapNode> =
            self.mindmap.nodes.iter().map(|n| (n.id, n)).collect();
        for node in &self.mindmap.nodes {
            let Some(parent) = node.parent_id.and_then(|pid| node_by_id.get(&pid)) else {
                continue;
            };
            let Some(from_rect) = rects.get(&parent.id) else {
                continue;
            };
            let Some(to_rect) = rects.get(&node.id) else {
                continue;
            };
            let from = Pos2::new(from_rect.right(), from_rect.center().y);
            let to = Pos2::new(to_rect.left(), to_rect.center().y);
            if to.x < from.x {
                // Knoten überlappt nach links: direkte Verbindung zeichnen.
                painter.line_segment([from, to], Stroke::new(1.5_f32, p.border));
                continue;
            }
            let mid_x = (from.x + to.x) * 0.5;
            let points: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    Pos2::new(
                        (1.0 - t) * (1.0 - t) * (1.0 - t) * from.x
                            + 3.0 * (1.0 - t) * (1.0 - t) * t * mid_x
                            + 3.0 * (1.0 - t) * t * t * mid_x
                            + t * t * t * to.x,
                        (1.0 - t) * (1.0 - t) * (1.0 - t) * from.y
                            + 3.0 * (1.0 - t) * (1.0 - t) * t * from.y
                            + 3.0 * (1.0 - t) * t * t * to.y
                            + t * t * t * to.y,
                    )
                })
                .collect();
            let edge_color = if node.color.is_empty() {
                p.border
            } else {
                parse_node_color(&node.color, p.accent).gamma_multiply(0.6)
            };
            painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, edge_color)));
        }

        // --- Knoten zeichnen + Interaktion.
        let mut selected_this_frame = self.mindmap.selected_node;
        let nodes = self.mindmap.nodes.clone();
        for node in &nodes {
            let Some(rect) = rects.get(&node.id) else {
                continue;
            };
            let selected = self.mindmap.selected_node == Some(node.id);
            let fill = if node.color.is_empty() {
                p.bg_card
            } else {
                let base = parse_node_color(&node.color, p.accent);
                Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 235)
            };
            let stroke = if selected {
                Stroke::new(2.2_f32, p.accent)
            } else {
                Stroke::new(1.2_f32, p.border)
            };
            painter.rect(
                *rect,
                CornerRadius::same(10),
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );

            // Markdown-Inhalt des Knotens (Größe aus dem Layout-Pass).
            if let Some(content) = content_sizes.get(&node.id) {
                let (text, muted, accent_text) = node_text_colors(node, p);
                let text_origin = Pos2::new(
                    rect.left() + NODE_PADDING.x,
                    rect.center().y - content.y * 0.5,
                );
                ui.allocate_new_ui(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(text_origin, *content))
                        .sense(Sense::hover()),
                    |ui| {
                        render_node_markdown(ui, &node.text, p, text, muted, accent_text);
                    },
                );
            }

            // Bearbeitungspunkt für Knoten, die andere Nutzer offen haben.
            for presence in &self.mindmap.presence {
                if presence.client_id == self.mindmap.client_id {
                    continue;
                }
                if presence.node_id == Some(node.id) {
                    let badge_center = Pos2::new(rect.right() - 6.0, rect.top() + 6.0);
                    let color = presence_color(&presence.user_name);
                    painter.circle_filled(badge_center, 5.0, color);
                    let initial = presence
                        .user_name
                        .chars()
                        .next()
                        .map(|c| c.to_string())
                        .unwrap_or_default();
                    painter.text(
                        badge_center,
                        Align2::CENTER_CENTER,
                        initial,
                        FontId::proportional(9.0),
                        contrasting_text_color(color),
                    );
                }
            }

            // Interaktion
            let node_resp = ui
                .interact(
                    *rect,
                    egui::Id::new(("mindmap_node", node.id)),
                    Sense::click_and_drag(),
                )
                .on_hover_text(if node.created_by.is_empty() {
                    "Ziehen zum Verschieben, Doppelklick zum Bearbeiten".to_string()
                } else {
                    format!(
                        "Von {} angelegt · Ziehen zum Verschieben, Doppelklick zum Bearbeiten",
                        node.created_by
                    )
                });

            if node_resp.drag_started() {
                self.mindmap.dragging_node = Some(node.id);
                self.mindmap.drag_moved = false;
                if let Some(pos) = node_resp.interact_pointer_pos() {
                    let world = Pos2::new(
                        (pos.x - canvas_rect.left() - pan.x) / zoom,
                        (pos.y - canvas_rect.top() - pan.y) / zoom,
                    );
                    self.mindmap.drag_grab =
                        Vec2::new(world.x - node.pos_x as f32, world.y - node.pos_y as f32);
                }
            }
            if node_resp.dragged() && self.mindmap.dragging_node == Some(node.id) {
                if let Some(pos) = node_resp.interact_pointer_pos() {
                    let world_x =
                        (pos.x - canvas_rect.left() - pan.x) / zoom - self.mindmap.drag_grab.x;
                    let world_y =
                        (pos.y - canvas_rect.top() - pan.y) / zoom - self.mindmap.drag_grab.y;
                    if let Some(n) = self.mindmap.nodes.iter_mut().find(|n| n.id == node.id) {
                        n.pos_x = world_x as f64;
                        n.pos_y = world_y as f64;
                    }
                    self.mindmap.drag_moved = true;
                }
            }
            if node_resp.drag_stopped() && self.mindmap.dragging_node == Some(node.id) {
                self.mindmap.dragging_node = None;
                if self.mindmap.drag_moved {
                    if let Some(n) = self.mindmap.node_by_id(node.id) {
                        let (x, y) = (n.pos_x, n.pos_y);
                        if let Some(db) = self.db.as_mut() {
                            if let Err(e) = db.update_node_position(node.id, x, y) {
                                self.set_status(e, true);
                            }
                        }
                    }
                }
                // Den während des Drags aufgeschobenen Reload nachholen
                // (siehe mindmap_reload_nodes).
                self.mindmap_reload_nodes();
            }
            if node_resp.clicked() {
                selected_this_frame = Some(node.id);
            }
            if node_resp.double_clicked() && self.mindmap.editing_node != Some(node.id) {
                self.mindmap.editing_node = Some(node.id);
                self.mindmap.edit_buffer = node.text.clone();
                self.mindmap.edit_updated_at = node.updated_at.clone();
                self.mindmap.edit_request_focus = true;
            }
        }

        // Klick auf leere Fläche: Auswahl aufheben.
        if canvas_resp.clicked() && self.mindmap.dragging_node.is_none() {
            let clicked_on_node = rects.values().any(|r| {
                canvas_resp
                    .interact_pointer_pos()
                    .map(|pos| r.contains(pos))
                    .unwrap_or(false)
            });
            if !clicked_on_node {
                selected_this_frame = None;
            }
        }
        if selected_this_frame != self.mindmap.selected_node {
            self.mindmap.selected_node = selected_this_frame;
        }

        // Tastenkürzel (nur wenn gerade kein Textfeld aktiv ist).
        let wants_keyboard = ui.ctx().wants_keyboard_input();
        if !wants_keyboard
            && self.mindmap.editing_node.is_none()
            && self.mindmap.selected_node.is_some()
        {
            let (tab, enter, del) = ui.input(|i| {
                (
                    i.key_pressed(Key::Tab),
                    i.key_pressed(Key::Enter),
                    i.key_pressed(Key::Delete),
                )
            });
            if tab {
                self.mindmap_add_child();
            } else if enter {
                self.mindmap_add_sibling();
            } else if del {
                self.mindmap_request_delete_selected();
            }
        }

        // Leerer Zustand
        if self.mindmap.nodes.is_empty() {
            let msg = if self.mindmap.active_project.is_some() {
                "Diese Mindmap ist leer. Wähle einen Knoten und lege Unterknoten an."
            } else {
                "Kein Projekt vorhanden. Lege links ein neues Projekt an."
            };
            painter.text(
                canvas_rect.center(),
                Align2::CENTER_CENTER,
                msg,
                FontId::proportional(15.0),
                p.text_muted,
            );
        }
    }

    /// Inline-Texteditor direkt auf dem Knoten.
    fn render_mindmap_edit_overlay(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(id) = self.mindmap.editing_node else {
            return;
        };
        let Some(rect) = self.mindmap.node_rects.get(&id).copied() else {
            return;
        };
        let overlay_rect = rect.expand2(Vec2::new(24.0, 8.0));
        let mut commit = false;
        let mut cancel = false;
        let mut editor_has_focus = false;

        egui::Area::new(egui::Id::new("mindmap_node_editor"))
            .fixed_pos(overlay_rect.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_max_width(overlay_rect.width());
                let response = egui::Frame::new()
                    .fill(p.bg_input)
                    .stroke(Stroke::new(2.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        let editor = egui::TextEdit::multiline(&mut self.mindmap.edit_buffer)
                            .desired_width(overlay_rect.width() - 26.0)
                            .font(egui::TextStyle::Body)
                            .id(egui::Id::new("mindmap_node_edit_field"));
                        let editor_resp = ui.add(editor);
                        editor_has_focus = editor_resp.has_focus();
                        if self.mindmap.edit_request_focus {
                            self.mindmap.edit_request_focus = false;
                            editor_resp.request_focus();
                        }
                        if editor_resp.lost_focus() {
                            commit = true;
                        }
                    });
                let _ = response;
            });

        // Enter = übernehmen, Esc = abbrechen — aber nur, wenn das
        // Edit-Feld tatsächlich Tastaturfokus hat. Sonst würde z. B. Enter
        // in einem anderen Dialog (Projekt anlegen/umbenennen) den
        // Knotentext übernehmen bzw. Esc die Bearbeitung abbrechen.
        if editor_has_focus {
            ctx.input(|i| {
                if i.key_pressed(Key::Enter) && !i.modifiers.shift {
                    commit = true;
                }
                if i.key_pressed(Key::Escape) {
                    cancel = true;
                }
            });
        }

        if cancel {
            self.mindmap.editing_node = None;
        } else if commit {
            self.mindmap_commit_edit();
        }
    }

    /// Bestätigungs- und Eingabedialoge des Mindmap-Bereichs.
    fn render_mindmap_modals(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        // Knoten löschen bestätigen
        if let Some((id, count)) = self.mindmap.pending_node_delete {
            let mut confirm = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("mindmap_node_delete_confirm")).show(ctx, |ui| {
                ui.set_width(390.0);
                ui.label(
                    RichText::new("Knoten löschen")
                        .strong()
                        .size(17.0)
                        .color(p.text_primary),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!(
                        "Sollen der Knoten und seine {count} Unterknoten wirklich gelöscht werden? \
                         Diese Änderung gilt für alle Nutzer und kann nicht rückgängig gemacht werden."
                    ))
                    .color(p.text_primary),
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Endgültig löschen").color(p.text_on_danger),
                            )
                            .fill(p.danger)
                            .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Abbrechen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
            if confirm {
                self.mindmap.pending_node_delete = None;
                self.mindmap_delete_node(id);
            } else if cancel || modal.should_close() {
                self.mindmap.pending_node_delete = None;
            }
        }

        // Projekt löschen bestätigen
        if let Some((id, name)) = self.mindmap.pending_project_delete.clone() {
            let mut confirm = false;
            let mut cancel = false;
            let modal =
                egui::Modal::new(egui::Id::new("mindmap_project_delete_confirm")).show(ctx, |ui| {
                    ui.set_width(390.0);
                    ui.label(
                        RichText::new("Projekt löschen")
                            .strong()
                            .size(17.0)
                            .color(p.text_primary),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                        "Soll das Projekt „{name}“ mitsamt der gesamten Mindmap wirklich gelöscht \
                         werden? Alle Nutzer verlieren den Zugang, die Daten werden entfernt."
                    ))
                        .color(p.text_primary),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Endgültig löschen").color(p.text_on_danger),
                                )
                                .fill(p.danger)
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                            )
                            .clicked()
                        {
                            confirm = true;
                        }
                        if ui
                            .add(
                                egui::Button::new("Abbrechen")
                                    .corner_radius(CornerRadius::same(RADIUS_BTN)),
                            )
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
            if confirm {
                self.mindmap.pending_project_delete = None;
                self.mindmap_delete_project_by_id(id);
            } else if cancel || modal.should_close() {
                self.mindmap.pending_project_delete = None;
            }
        }

        // Neues Projekt anlegen
        if self.mindmap.show_new_project {
            let mut create = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("mindmap_new_project")).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(
                    RichText::new("Neues Projekt anlegen")
                        .strong()
                        .size(17.0)
                        .color(p.text_primary),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Das Projekt und seine Mindmap werden in der gemeinsamen \
                         Datenbank angelegt und stehen allen Nutzern sofort zur Verfügung.",
                    )
                    .size(12.5)
                    .color(p.text_muted),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 18.0], egui::Label::new("Name:"));
                    let name_field = ui.add(
                        egui::TextEdit::singleline(&mut self.mindmap.new_project_name)
                            .desired_width(260.0)
                            .hint_text("z. B. Website-Relaunch"),
                    );
                    if name_field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        create = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 18.0], egui::Label::new("Beschreibung:"));
                    ui.add(
                        egui::TextEdit::multiline(&mut self.mindmap.new_project_desc)
                            .desired_width(260.0)
                            .desired_rows(2),
                    );
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Anlegen").color(p.text_on_accent))
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        create = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Abbrechen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
            if create {
                self.mindmap_create_project();
            } else if cancel || modal.should_close() {
                self.mindmap.show_new_project = false;
            }
        }

        // Projekt umbenennen / Beschreibung bearbeiten
        if self.mindmap.show_edit_project {
            let mut save = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("mindmap_edit_project")).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(
                    RichText::new("Projekt bearbeiten")
                        .strong()
                        .size(17.0)
                        .color(p.text_primary),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 18.0], egui::Label::new("Name:"));
                    let name_field = ui.add(
                        egui::TextEdit::singleline(&mut self.mindmap.edit_project_name)
                            .desired_width(260.0),
                    );
                    if name_field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        save = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 18.0], egui::Label::new("Beschreibung:"));
                    ui.add(
                        egui::TextEdit::multiline(&mut self.mindmap.edit_project_desc)
                            .desired_width(260.0)
                            .desired_rows(2),
                    );
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Speichern").color(p.text_on_accent))
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("Abbrechen")
                                .corner_radius(CornerRadius::same(RADIUS_BTN)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
            if save {
                self.mindmap_commit_project_edit();
            } else if cancel || modal.should_close() {
                self.mindmap.show_edit_project = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_node_color_handles_valid_and_invalid() {
        let accent = Color32::from_rgb(1, 2, 3);
        assert_eq!(
            parse_node_color("#4f46e5", accent),
            Color32::from_rgb(0x4f, 0x46, 0xe5)
        );
        assert_eq!(parse_node_color("", accent), accent);
        assert_eq!(parse_node_color("#xyz", accent), accent);
        assert_eq!(parse_node_color("#12345", accent), accent);
    }

    #[test]
    fn presence_color_is_stable() {
        assert_eq!(presence_color("anna@PC1"), presence_color("anna@PC1"));
        // Verschiedene Namen liefern Farben aus der Palette.
        let c = presence_color("dev@PC2");
        assert_ne!(c, Color32::TRANSPARENT);
    }

    #[test]
    fn node_colors_have_valid_hex_or_empty() {
        for hex in NODE_COLORS {
            assert!(hex.is_empty() || (hex.len() == 7 && hex.starts_with('#')));
        }
    }
}
