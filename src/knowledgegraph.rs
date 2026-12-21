//! Wissensgraph: Wiki-Artikel und verknüpfte Notizen als interaktiver,
//! force-directed Graph in einem eigenen Fenster.
//!
//! Knoten: alle Wiki-Artikel sowie Notizen, die mindestens einen
//! `[[Wikilink]]` enthalten (sonst würden tausende Tagesnotizen den Graph
//! überfluten). Kanten: `[[Titel]]`-Verweise Artikel↔Artikel und
//! Notiz→Artikel. Die Physik-Simulation (Abstoßung/Attraktion) läuft in
//! `tick`, das Rendering in `render` — beides bewusst UI-nah, aber die
//! Graph-Konstruktion (`build`) ist rein und unit-testbar.

use chrono::NaiveDate;
use eframe::egui::{self, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};

use crate::theme::ThemePalette;
use crate::ui::extract_wikilinks;

/// Maximale Anzahl Notiz-Knoten (neueste zuerst) — Schutz vor Graph-Überflutung.
pub const MAX_NOTE_NODES: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GraphNodeKind {
    Article(i64),
    Note(i64),
}

pub struct GraphNode {
    pub kind: GraphNodeKind,
    pub label: String,
    pub sublabel: String,
    /// Notizdatum (nur bei Note-Knoten) für das Anspringen der Notiz.
    pub note_date: Option<NaiveDate>,
    pub pos: Pos2,
    pub vel: Vec2,
    pub pinned: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GraphEdge {
    pub a: usize,
    pub b: usize,
}

/// Ergebnis einer Interaktion im Graphen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GraphAction {
    None,
    OpenArticle(i64),
    OpenNote(i64, NaiveDate),
}

#[derive(Default)]
pub struct KnowledgeGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub selected: Option<usize>,
}

impl KnowledgeGraph {
    /// Baut den Graphen aus Artikeldaten (id, titel, content) und Notizdaten
    /// (id, datum, content). Notizen ohne `[[Wikilink]]` werden ignoriert;
    /// Kanten werden dedupliziert; Titelabgleich ist case-insensitiv.
    pub fn build(
        articles: &[(i64, String, String)],
        notes: &[(i64, NaiveDate, String)],
        center: Pos2,
    ) -> Self {
        let mut nodes: Vec<GraphNode> = Vec::new();
        let mut edges: Vec<GraphEdge> = Vec::new();
        let mut seen_edges: HashSet<(usize, usize)> = HashSet::new();
        // Titel (kleingeschrieben) → Knotenindex für die Verweis-Auflösung.
        let mut title_to_idx: HashMap<String, usize> = HashMap::new();

        let push_edge =
            |edges: &mut Vec<GraphEdge>, seen: &mut HashSet<(usize, usize)>, a: usize, b: usize| {
                if a == b {
                    return;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                if seen.insert(key) {
                    edges.push(GraphEdge { a, b });
                }
            };

        // Artikel-Knoten.
        for (id, title, _content) in articles {
            let idx = nodes.len();
            title_to_idx.insert(title.to_lowercase(), idx);
            nodes.push(GraphNode {
                kind: GraphNodeKind::Article(*id),
                label: title.clone(),
                sublabel: "Wiki-Artikel".to_string(),
                note_date: None,
                pos: center,
                vel: Vec2::ZERO,
                pinned: false,
            });
        }

        // Artikel↔Artikel-Kanten.
        for (i, (_, _, content)) in articles.iter().enumerate() {
            for target in extract_wikilinks(content) {
                if let Some(&j) = title_to_idx.get(&target.to_lowercase()) {
                    push_edge(&mut edges, &mut seen_edges, i, j);
                }
            }
        }

        // Notiz-Knoten nur für Notizen mit mindestens einem auflösbaren Verweis.
        for (id, date, content) in notes.iter().take(MAX_NOTE_NODES) {
            let targets: Vec<usize> = extract_wikilinks(content)
                .iter()
                .filter_map(|t| title_to_idx.get(&t.to_lowercase()).copied())
                .collect();
            if targets.is_empty() {
                continue;
            }
            let idx = nodes.len();
            let first_line = content.lines().next().unwrap_or("").trim();
            let label: String = first_line.chars().take(28).collect();
            nodes.push(GraphNode {
                kind: GraphNodeKind::Note(*id),
                label: if label.is_empty() {
                    "(Notiz)".to_string()
                } else {
                    label
                },
                sublabel: date.format("%d.%m.%Y").to_string(),
                note_date: Some(*date),
                pos: center,
                vel: Vec2::ZERO,
                pinned: false,
            });
            for t in targets {
                push_edge(&mut edges, &mut seen_edges, idx, t);
            }
        }

        // Startpositionen: Golden-Angle-Spirale, damit die Simulation
        // nicht aus lauter übereinanderliegenden Knoten starten muss.
        for (i, node) in nodes.iter_mut().enumerate() {
            let angle = i as f32 * 2.39996;
            let radius = 30.0 + 16.0 * (i as f32).sqrt();
            node.pos = center + Vec2::new(angle.cos(), angle.sin()) * radius;
        }

        Self {
            nodes,
            edges,
            selected: None,
        }
    }

    /// Ein Simulationsschritt (Fruchterman-Reingold light): Abstoßung zwischen
    /// allen Knoten, Attraktion entlang der Kanten, leichte Zentrierung,
    /// Dämpfung. Gepinnte (gezogene) Knoten bewegen sich nicht.
    pub fn tick(&mut self, bounds: Rect) {
        let n = self.nodes.len();
        if n < 2 {
            return;
        }
        let k = ((bounds.width() * bounds.height()) / n as f32).sqrt() * 0.5;
        let mut forces = vec![Vec2::ZERO; n];

        // Abstoßung (O(n²), bei persönlichen Wiki-Größen unkritisch).
        for i in 0..n {
            for j in (i + 1)..n {
                let delta = self.nodes[i].pos - self.nodes[j].pos;
                let dist = delta.length();
                // Koinzidente Knoten haben keine definierte Richtung —
                // deterministische Fluchtrichtung aus den Indizes ableiten.
                let dir = if dist < 0.01 {
                    let angle = (i * 31 + j * 17) as f32 * 0.7;
                    Vec2::new(angle.cos(), angle.sin())
                } else {
                    delta / dist
                };
                let f = dir * (k * k / dist.max(0.01)) * 0.015;
                forces[i] += f;
                forces[j] -= f;
            }
        }
        // Attraktion entlang der Kanten.
        for e in &self.edges {
            let delta = self.nodes[e.b].pos - self.nodes[e.a].pos;
            let dist = delta.length();
            let dir = if dist < 0.01 {
                let angle = (e.a * 31 + e.b * 17) as f32 * 0.7;
                Vec2::new(angle.cos(), angle.sin())
            } else {
                delta / dist
            };
            let f = dir * (dist.max(0.01) * dist.max(0.01) / k) * 0.015;
            forces[e.a] += f;
            forces[e.b] -= f;
        }

        let center = bounds.center();
        for (node, f) in self.nodes.iter_mut().zip(forces) {
            if node.pinned {
                node.vel = Vec2::ZERO;
                continue;
            }
            node.vel += f;
            node.vel += (center - node.pos) * 0.002; // sanfte Zentrierung
            node.vel *= 0.85; // Dämpfung
            let speed = node.vel.length();
            if speed > 30.0 {
                node.vel *= 30.0 / speed;
            }
            node.pos += node.vel;
            node.pos.x = node
                .pos
                .x
                .clamp(bounds.left() + 40.0, bounds.right() - 40.0);
            node.pos.y = node
                .pos
                .y
                .clamp(bounds.top() + 30.0, bounds.bottom() - 30.0);
        }
    }

    /// Rendert den Graphen in die verfügbare Fläche und verarbeitet
    /// Interaktion: Klick = Auswahl, Doppelklick = Öffnen, Ziehen = Pinnen.
    pub fn render(&mut self, ui: &mut egui::Ui, p: &ThemePalette) -> GraphAction {
        let desired = ui.available_size().max(Vec2::splat(200.0));
        let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        self.tick(rect);

        let painter = ui.painter_at(rect);
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut action = GraphAction::None;
        let mut hovered: Option<usize> = None;

        // Kanten.
        for e in &self.edges {
            painter.line_segment(
                [self.nodes[e.a].pos, self.nodes[e.b].pos],
                Stroke::new(1.0_f32, p.border_subtle),
            );
        }

        // Knoten + Hit-Testing.
        let show_all_labels = self.nodes.len() <= 40;
        for (i, node) in self.nodes.iter().enumerate() {
            let radius = 13.0_f32;
            let is_selected = self.selected == Some(i);
            let is_hovered = pointer
                .map(|pt| pt.distance(node.pos) <= radius + 4.0)
                .unwrap_or(false);
            if is_hovered {
                hovered = Some(i);
            }
            let (fill, ring) = match node.kind {
                GraphNodeKind::Article(_) => (p.accent, p.accent_border),
                GraphNodeKind::Note(_) => (p.success, p.border),
            };
            painter.circle_filled(node.pos, radius, fill);
            painter.circle_stroke(
                node.pos,
                radius + if is_selected { 4.0 } else { 1.5 },
                Stroke::new(
                    if is_selected { 2.5_f32 } else { 1.0_f32 },
                    if is_selected { p.text_primary } else { ring },
                ),
            );
            if show_all_labels || is_selected || is_hovered {
                let label_pos = node.pos + Vec2::new(0.0, radius + 8.0);
                painter.text(
                    label_pos,
                    egui::Align2::CENTER_TOP,
                    &node.label,
                    egui::FontId::proportional(11.0),
                    if is_selected || is_hovered {
                        p.text_primary
                    } else {
                        p.text_muted
                    },
                );
            }
        }

        // Interaktion.
        if let Some(pt) = pointer {
            if let Some(i) = hovered {
                if response.double_clicked() {
                    action = match self.nodes[i].kind {
                        GraphNodeKind::Article(id) => GraphAction::OpenArticle(id),
                        GraphNodeKind::Note(id) => self.nodes[i]
                            .note_date
                            .map(|d| GraphAction::OpenNote(id, d))
                            .unwrap_or(GraphAction::None),
                    };
                } else if response.clicked() {
                    self.selected = Some(i);
                } else if response.dragged() {
                    self.nodes[i].pinned = true;
                    self.nodes[i].pos = Pos2::new(
                        pt.x.clamp(rect.left() + 40.0, rect.right() - 40.0),
                        pt.y.clamp(rect.top() + 30.0, rect.bottom() - 30.0),
                    );
                }
            } else if response.clicked() {
                self.selected = None;
            }
        }
        // Rechtsklick löst die Pinning-Bindung des Knotens unter dem Zeiger.
        if response.secondary_clicked() {
            if let Some(i) = hovered {
                self.nodes[i].pinned = false;
            }
        }

        action
    }

    /// Info-Text zum aktuell ausgewählten Knoten (für das Details-Panel).
    pub fn selected_info(&self) -> Option<String> {
        self.selected.map(|i| {
            let node = &self.nodes[i];
            let kind = match node.kind {
                GraphNodeKind::Article(_) => "Wiki-Artikel",
                GraphNodeKind::Note(_) => "Notiz",
            };
            format!("{} — {}\n{}", kind, node.label, node.sublabel)
        })
    }
}

/// Hilfstexte für das Graph-Fenster.
pub fn hint_text() -> RichText {
    RichText::new("Klick: auswählen · Doppelklick: öffnen · Ziehen: fixieren · Rechtsklick: lösen")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos() -> Pos2 {
        Pos2::new(400.0, 300.0)
    }

    #[test]
    fn build_creates_article_nodes_and_edges() {
        let articles = vec![
            (1, "Rust".to_string(), "Siehe [[Ownership]]".to_string()),
            (2, "Ownership".to_string(), "Gehört zu [[Rust]]".to_string()),
            (3, "Isoliert".to_string(), "Keine Verweise".to_string()),
        ];
        let graph = KnowledgeGraph::build(&articles, &[], pos());
        assert_eq!(graph.nodes.len(), 3);
        // Rust↔Ownership ist eine Kante (dedupliziert, obwohl beide Richtungen
        // verweisen), Isoliert hat keine.
        assert_eq!(graph.edges.len(), 1);
        let e = graph.edges[0];
        assert!((e.a == 0 && e.b == 1) || (e.a == 1 && e.b == 0));
    }

    #[test]
    fn build_note_nodes_only_with_resolvable_links() {
        let articles = vec![(1, "Rust".to_string(), String::new())];
        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let notes = vec![
            (10, d, "Lernt [[Rust]] heute".to_string()),
            (11, d, "Keine Verweise hier".to_string()),
            (12, d, "Verweis auf [[GibtsNicht]]".to_string()),
        ];
        let graph = KnowledgeGraph::build(&articles, &notes, pos());
        // 1 Artikel + 1 Notiz (nur id=10 hat auflösbaren Verweis).
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.nodes[1].kind, GraphNodeKind::Note(10));
        assert_eq!(graph.nodes[1].note_date, Some(d));
    }

    #[test]
    fn build_matching_is_case_insensitive_and_deduped() {
        let articles = vec![
            (1, "Rust".to_string(), "[[OTHER]] und [[Other]]".to_string()),
            (2, "Other".to_string(), String::new()),
        ];
        let graph = KnowledgeGraph::build(&articles, &[], pos());
        // [[OTHER]] matcht "Other" case-insensitiv; Doppelverweis = 1 Kante.
        assert_eq!(graph.edges.len(), 1);
    }

    #[test]
    fn build_discards_self_references() {
        let articles = vec![(1, "Rust".to_string(), "[[Rust]]".to_string())];
        let graph = KnowledgeGraph::build(&articles, &[], pos());
        assert_eq!(graph.edges.len(), 0);
    }

    #[test]
    fn tick_moves_unpinned_nodes_and_keeps_pinned() {
        let articles = vec![
            (1, "A".to_string(), "[[B]]".to_string()),
            (2, "B".to_string(), String::new()),
        ];
        let mut graph = KnowledgeGraph::build(&articles, &[], pos());
        // Beide Knoten auf dieselbe Position zwingen → Abstoßung muss wirken.
        for n in graph.nodes.iter_mut() {
            n.pos = pos();
        }
        graph.nodes[0].pinned = true;
        let pinned_before = graph.nodes[0].pos;
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        graph.tick(bounds);
        assert_eq!(
            graph.nodes[0].pos, pinned_before,
            "gepinnter Knoten ruchlos"
        );
        assert!(
            graph.nodes[1].pos != pinned_before,
            "freier Knoten muss sich bewegen"
        );
    }
}
