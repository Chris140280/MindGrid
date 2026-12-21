//! Befehlspalette (Strg+K): Fuzzy-Suche über Aktionen, Notizen und
//! Wiki-Artikel in einem zentrierten Popup.
//!
//! Das Modul ist bewusst unabhängig von `MindGridApp`-Interna: Die App
//! reicht Einträge herein (`PaletteItem`) und erhält bei Bestätigung eine
//! Auswahl (`PaletteSelection`) zurück. So bleibt die Palette eigenständig
//! testbar und ui.rs wächst nicht weiter.

use crate::theme::ThemePalette;
use eframe::egui::{self, Align, Color32, RichText, TextEdit};

/// Gruppe eines Palette-Eintrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteGroup {
    Action,
    Note,
    Article,
}

impl PaletteGroup {
    fn label(self) -> &'static str {
        match self {
            Self::Action => "Aktion",
            Self::Note => "Notiz",
            Self::Article => "Wiki",
        }
    }
}

/// Ein Eintrag in der Befehlspalette.
#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub group: PaletteGroup,
    /// Stabile ID — wird bei Auswahl unverändert zurückgegeben
    /// (Aktionsschlüssel oder Datensatz-ID als String).
    pub id: String,
    pub title: String,
    pub subtitle: String,
}

/// Bestätigte Auswahl der Palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSelection {
    pub group: PaletteGroup,
    pub id: String,
}

/// Maximal sichtbare Treffer in der Liste.
const MAX_VISIBLE: usize = 12;

/// Zustand der Befehlspalette (ein Feld in der App).
#[derive(Default)]
pub struct CommandPalette {
    open: bool,
    just_opened: bool,
    query: String,
    selected: usize,
}

impl CommandPalette {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
            self.just_opened = true;
            self.query.clear();
            self.selected = 0;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Rendert die Palette als zentriertes Fenster über der App.
    /// Gibt bei Bestätigung (Enter oder Klick) die Auswahl zurück;
    /// Esc schließt ohne Auswahl.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        items: &[PaletteItem],
        p: &ThemePalette,
    ) -> Option<PaletteSelection> {
        if !self.open {
            return None;
        }

        // Fuzzy-Filter + Bewertung, Score absteigend.
        let mut hits: Vec<(i32, usize)> = items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                let haystack = format!("{} {}", item.title, item.subtitle);
                fuzzy_score(&self.query, &haystack).map(|score| (score, idx))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        hits.truncate(MAX_VISIBLE);
        if self.selected >= hits.len() {
            self.selected = hits.len().saturating_sub(1);
        }

        let mut selection: Option<PaletteSelection> = None;
        let mut close_requested = false;

        egui::Window::new(RichText::new("Befehlspalette").strong())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 60.0))
            .show(ctx, |ui| {
                ui.set_min_width(440.0);

                let input_id = egui::Id::new("command_palette_input");
                if self.just_opened {
                    ui.ctx().memory_mut(|m| m.request_focus(input_id));
                    self.just_opened = false;
                }
                let resp = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .id(input_id)
                        .hint_text("Aktion, Notiz oder Wiki-Artikel suchen …")
                        .desired_width(f32::INFINITY),
                );

                let (down, up, enter, esc) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                    )
                });
                if resp.has_focus() && !hits.is_empty() {
                    if down {
                        self.selected = (self.selected + 1) % hits.len();
                    }
                    if up {
                        self.selected = (self.selected + hits.len() - 1) % hits.len();
                    }
                    if enter {
                        let idx = hits[self.selected].1;
                        selection = Some(PaletteSelection {
                            group: items[idx].group,
                            id: items[idx].id.clone(),
                        });
                        close_requested = true;
                    }
                }
                if esc {
                    close_requested = true;
                }

                ui.add_space(6.0);
                if hits.is_empty() {
                    ui.label(
                        RichText::new("Keine Treffer")
                            .size(12.5)
                            .color(p.text_muted),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(360.0)
                        .show(ui, |ui| {
                            for (row, &(_, idx)) in hits.iter().enumerate() {
                                let item = &items[idx];
                                let selected = row == self.selected;
                                let inner = egui::Frame::new()
                                    .fill(if selected {
                                        p.bg_hover
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(&item.title).size(13.0).color(
                                                        if selected {
                                                            p.accent_text
                                                        } else {
                                                            p.text_primary
                                                        },
                                                    ),
                                                );
                                                if !item.subtitle.is_empty() {
                                                    ui.label(
                                                        RichText::new(&item.subtitle)
                                                            .size(11.0)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(item.group.label())
                                                            .size(10.0)
                                                            .color(p.text_muted),
                                                    );
                                                },
                                            );
                                        });
                                    });
                                let row_resp = inner.response.interact(egui::Sense::click());
                                if row_resp.hovered() && self.selected != row {
                                    self.selected = row;
                                }
                                if row_resp.clicked() {
                                    selection = Some(PaletteSelection {
                                        group: item.group,
                                        id: item.id.clone(),
                                    });
                                    close_requested = true;
                                }
                            }
                        });
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new("↑↓ auswählen · Enter öffnen · Esc schließen")
                        .size(10.5)
                        .color(p.text_muted),
                );
            });

        if close_requested {
            self.close();
        }
        selection
    }
}

/// Fuzzy-Match-Score: Alle Zeichen der Query müssen in Reihenfolge im Text
/// vorkommen (case-insensitive, Unicode-bewusst). Zusammenhängende Treffer
/// und Wortanfänge werden belohnt, längere Texte leicht bestraft.
/// `None` = kein Match.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut qi = 0usize;
    let mut score: i32 = 0;
    let mut last: Option<usize> = None;
    for (ti, &tc) in t.iter().enumerate() {
        if qi < q.len() && tc == q[qi] {
            score += 1;
            if ti > 0 && last == Some(ti - 1) {
                score += 4; // zusammenhängende Treffer
            }
            if ti == 0 || !t[ti - 1].is_alphanumeric() {
                score += 3; // Wortanfang
            }
            last = Some(ti);
            qi += 1;
        }
    }
    if qi == q.len() {
        Some(score - (t.len() as i32) / 8)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_match_requires_subsequence() {
        assert!(fuzzy_score("not", "Neue Notiz schreiben").is_some());
        assert!(fuzzy_score("net", "Neue Notiz").is_some());
        assert!(fuzzy_score("nts", "Neue Notiz").is_none());
        assert!(fuzzy_score("xyz", "Neue Notiz").is_none());
        assert!(fuzzy_score("notiz", "Not").is_none());
    }

    #[test]
    fn fuzzy_match_is_case_insensitive_and_unicode_aware() {
        assert!(fuzzy_score("ÜBER", "Über das Projekt").is_some());
        assert!(fuzzy_score("über", "Über das Projekt").is_some());
        assert!(fuzzy_score("", "irgendwas").is_some());
    }

    #[test]
    fn fuzzy_score_prefers_consecutive_and_word_start() {
        let consecutive = fuzzy_score("kal", "Kalender").unwrap();
        let scattered = fuzzy_score("kal", "Kompakt und legen").unwrap();
        assert!(consecutive > scattered);
        let word_start = fuzzy_score("not", "Notiz").unwrap();
        let mid_word = fuzzy_score("not", "Anotieren").unwrap();
        assert!(word_start > mid_word);
    }
}
