//! Regressionstests für UI-Interaktionen (headless über egui::Context):
//!
//! 1. Kopfzeilen-Buttons in Notizkarten müssen klickbar bleiben, obwohl die
//!    ganze Karte eine Klick-Region (Doppelklick/Kontextmenü) besitzt.
//!    egui gibt bei überlappenden Widgets den Klick an das zuletzt
//!    registrierte Widget — die Karten-Region muss also VOR dem Inhalt
//!    registriert werden.
//! 2. Das Editor-Fenster darf nicht von selbst wachsen und muss nach dem
//!    Verkleinern klein bleiben. Feste Leisten müssen deshalb als Panels im
//!    Fenster (nicht als Geschwister einer höhenfüllenden ScrollArea) liegen.

use eframe::egui;
use std::cell::Cell;
use std::rc::Rc;

fn frame_input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        time: Some(time),
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 1000.0),
        )),
        ..Default::default()
    }
}

fn click_at(events: &mut Vec<egui::Event>, pos: egui::Pos2, press: bool) {
    events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: press,
        modifiers: Default::default(),
    });
}

#[test]
fn note_card_header_button_stays_clickable() {
    let ctx = egui::Context::default();
    let button_clicked = Rc::new(Cell::new(false));
    let card_clicked = Rc::new(Cell::new(false));
    let button_rect = Rc::new(Cell::new(egui::Rect::NOTHING));
    // Echtes Kartenrechteck, im Frame gesichert (wie in der App).
    let card_rect = Rc::new(Cell::new(egui::Rect::NOTHING));

    for t in 0..10i64 {
        let mut events = Vec::new();
        if t >= 2 {
            let r = button_rect.get();
            if t == 3 {
                events.push(egui::Event::PointerMoved(r.center()));
            }
            if t == 4 {
                click_at(&mut events, r.center(), true);
            }
            if t == 5 {
                click_at(&mut events, r.center(), false);
            }
        }
        let bc = button_clicked.clone();
        let cc = card_clicked.clone();
        let br = button_rect.clone();
        let cr = card_rect.clone();
        let _ = ctx.run(frame_input(t as f64 * 0.05, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                // Fix-Muster: Karten-Region zuerst registrieren (Rechteck aus
                // dem vorherigen Frame), dann den Inhalt zeichnen.
                let card_hit_id = ui.id().with(("note_card_hit", 1i64));
                let card_hit_rect = cr.get();
                let card = ui.interact(card_hit_rect, card_hit_id, egui::Sense::click());
                if card.clicked() {
                    cc.set(true);
                }
                let note_response = egui::Frame::new().show(ui, |ui| {
                    let resp =
                        ui.add(egui::Button::new("Bearbeiten").min_size(egui::vec2(120.0, 40.0)));
                    br.set(resp.rect);
                    if resp.clicked() {
                        bc.set(true);
                    }
                });
                cr.set(note_response.response.rect);
            });
        });
    }

    assert!(
        button_clicked.get(),
        "Button in der Karte muss klickbar sein"
    );
    assert!(
        !card_clicked.get(),
        "Karten-Region darf den Button-Klick nicht übernehmen"
    );
    assert!(
        card_rect.get() != egui::Rect::NOTHING,
        "Kartenrechteck muss gesichert worden sein"
    );
}

/// Dokumentiert den Bug im alten Muster (Region NACH dem Frame): egui gibt den
/// Klick an das zuletzt registrierte Widget, der Button bekommt ihn nicht.
#[test]
fn old_pattern_loses_button_click() {
    let ctx = egui::Context::default();
    let button_clicked = Rc::new(Cell::new(false));
    let card_clicked = Rc::new(Cell::new(false));
    let button_rect = Rc::new(Cell::new(egui::Rect::NOTHING));

    for t in 0..10i64 {
        let mut events = Vec::new();
        if t >= 2 {
            let r = button_rect.get();
            if t == 3 {
                events.push(egui::Event::PointerMoved(r.center()));
            }
            if t == 4 {
                click_at(&mut events, r.center(), true);
            }
            if t == 5 {
                click_at(&mut events, r.center(), false);
            }
        }
        let bc = button_clicked.clone();
        let cc = card_clicked.clone();
        let br = button_rect.clone();
        let _ = ctx.run(frame_input(t as f64 * 0.05, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let card = egui::Frame::new().show(ui, |ui| {
                    let resp =
                        ui.add(egui::Button::new("Bearbeiten").min_size(egui::vec2(120.0, 40.0)));
                    br.set(resp.rect);
                    if resp.clicked() {
                        bc.set(true);
                    }
                });
                // Altes Muster: Region erst NACH dem Frame registrieren.
                let card_resp = card.response.interact(egui::Sense::click());
                if card_resp.clicked() {
                    cc.set(true);
                }
            });
        });
    }

    assert!(
        !button_clicked.get(),
        "Altes Muster: Button bekommt den Klick nicht"
    );
    assert!(
        card_clicked.get(),
        "Altes Muster: die Karten-Region stiehlt den Klick"
    );
}

#[test]
fn editor_window_shrinks_and_stays_shrunk() {
    let ctx = egui::Context::default();
    // UI-Symbole nutzen die Lucide-Icon-Familie; ohne Registrierung paniziert
    // epaint beim ersten Icon-Text ("not bound to any fonts").
    let mut fonts = egui::FontDefinitions::default();
    crate::icons::add_icon_font(&mut fonts);
    ctx.set_fonts(fonts);
    let mut last_rect = egui::Rect::NOTHING;
    let mut initial_height = f32::NAN;

    for t in 0..40i64 {
        let mut events = Vec::new();
        if t == 2 {
            events.push(egui::Event::PointerMoved(egui::Pos2::new(
                last_rect.right() - 1.0,
                last_rect.center().y,
            )));
        }
        if t == 3 {
            click_at(
                &mut events,
                egui::Pos2::new(last_rect.right() - 1.0, last_rect.center().y),
                true,
            );
        }
        if (4..20).contains(&t) {
            let x = last_rect.right() - 1.0 - ((t - 3) * 30) as f32;
            events.push(egui::Event::PointerMoved(egui::Pos2::new(
                x.max(100.0),
                last_rect.center().y,
            )));
        }
        if t == 20 {
            click_at(
                &mut events,
                egui::Pos2::new(100.0, last_rect.center().y),
                false,
            );
        }

        let _ = ctx.run(frame_input(t as f64 * 0.05, events), |ctx| {
            let mut edit_content = String::new();
            let mut edit_symbol = String::new();
            let mut edit_date_str = String::new();
            let mut edit_time_str = String::new();
            let colors = crate::code_editor::CodeColors::from_palette(
                true,
                egui::Color32::GOLD,
                egui::Color32::GREEN,
                egui::Color32::GRAY,
                egui::Color32::WHITE,
            );
            egui::Window::new("Notiz bearbeiten – 03.12.2026")
                .open(&mut true)
                .collapsible(false)
                .min_width(380.0)
                .min_height(280.0)
                .resizable(true)
                .default_size(egui::vec2(880.0, 620.0))
                .show(ctx, |ui| {
                    // Fix-Muster: feste Leisten als Panels im Fenster.
                    egui::TopBottomPanel::top("note_editor_window_top").show_inside(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = ui.button("Maximieren");
                        });
                    });
                    egui::TopBottomPanel::bottom("note_editor_window_bottom").show_inside(
                        ui,
                        |ui| {
                            ui.horizontal(|ui| {
                                let _ = ui.button("Speichern");
                                let _ = ui.button("Fertig");
                            });
                        },
                    );
                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink(false)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Datum:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit_date_str)
                                            .desired_width(96.0),
                                    );
                                    ui.label("Uhrzeit:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit_time_str)
                                            .desired_width(58.0),
                                    );
                                });
                                crate::ui::render_symbol_picker(
                                    ui,
                                    &crate::theme::palette(
                                        crate::theme::ThemeId::Dark,
                                        crate::theme::AccentId::Indigo,
                                    ),
                                    &mut edit_symbol,
                                    egui::Vec2::splat(36.0),
                                    23.5,
                                    egui::Color32::from_gray(40),
                                );
                                crate::code_editor::code_edit_box(
                                    ui,
                                    "window_edit_code",
                                    "Rust",
                                    &mut edit_content,
                                    &colors,
                                    20,
                                    "Code bearbeiten...",
                                );
                            });
                    });
                });
        });

        if let Some(rect) =
            ctx.memory(|mem| mem.area_rect(egui::Id::new("Notiz bearbeiten – 03.12.2026")))
        {
            if initial_height.is_nan() && t >= 1 {
                initial_height = rect.height();
            }
            last_rect = rect;
        }
    }

    assert!(
        last_rect.width() < 500.0,
        "Fenster muss nach dem Verkleinern klein bleiben, Breite={}",
        last_rect.width()
    );
    assert!(
        (last_rect.height() - initial_height).abs() < 2.0,
        "Fensterhöhe darf nicht von selbst wachsen, Höhe={} vs. Start {}",
        last_rect.height(),
        initial_height
    );
}

/// Regressionstest fuer das "Uebersicht & Suche"-SidePanel: egui speichert nach
/// jedem Frame die Inhalts-Mindestbreite des Panels als neue Panelbreite. Ist ein
/// Widget im Panel breiter als die Zielbreite, springt das Panel nach dem Loslassen
/// der Maus auf die alte (breite) Position zurueck.
///
/// Hier wird das Panel inkl. Datums-Jump-Leiste simuliert und per Pointer-Events
/// von 310 auf ~260 verschmalert. Danach darf die Breite nicht wieder auf >= 300
/// zurueckspringen.
fn run_left_panel_drag(jump_bar_reserves_buttons: bool) -> f32 {
    let ctx = egui::Context::default();
    let mut query = String::new();
    let mut t = 0.0f64;
    let mut width = 0.0f32;

    for frame in 0..25i64 {
        let mut events = Vec::new();
        match frame {
            5 => events.push(egui::Event::PointerMoved(egui::Pos2::new(310.0, 500.0))),
            6 => {
                events.push(egui::Event::PointerMoved(egui::Pos2::new(310.0, 500.0)));
                events.push(egui::Event::PointerButton {
                    pos: egui::Pos2::new(310.0, 500.0),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                });
            }
            7..=13 => {
                let x = 305.0 - (frame - 7) as f32 * 8.0; // 305 .. 257
                events.push(egui::Event::PointerMoved(egui::Pos2::new(x, 500.0)));
            }
            14 => {
                events.push(egui::Event::PointerMoved(egui::Pos2::new(257.0, 500.0)));
                events.push(egui::Event::PointerButton {
                    pos: egui::Pos2::new(257.0, 500.0),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                });
            }
            _ => {}
        }
        let _ = ctx.run(frame_input(t, events), |ctx| {
            egui::SidePanel::left("date_hierarchy_panel")
                .resizable(true)
                .default_width(310.0)
                .min_width(250.0)
                .max_width(460.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let _ =
                            ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                        ui.label(egui::RichText::new("Übersicht & Suche").size(16.0).strong());
                    });
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let _ = ui.allocate_exact_size(
                                    egui::vec2(17.0, 17.0),
                                    egui::Sense::hover(),
                                );
                                let _ = ui.add(
                                    egui::TextEdit::singleline(&mut query)
                                        .frame(false)
                                        .hint_text("Notizen durchsuchen (Strg+F)...")
                                        .desired_width(ui.available_width()),
                                );
                            });
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Chronologische Übersicht")
                                    .size(12.5)
                                    .strong(),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let _ = ui
                                .allocate_exact_size(egui::vec2(28.0, 24.0), egui::Sense::click());
                            let _ = ui.add(
                                egui::Button::new(egui::RichText::new("Heute").size(12.0))
                                    .min_size(egui::vec2(48.0, 24.0)),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let _ =
                            ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::click());
                        let jump_w = if jump_bar_reserves_buttons {
                            (ui.available_width() - 32.0 - 32.0 - 2.0 * ui.spacing().item_spacing.x)
                                .max(95.0)
                        } else {
                            // Altes Muster: nur 40px reserviert, obwohl zwei
                            // 32px-Buttons + Abstaende in der Zeile liegen.
                            (ui.available_width() - 40.0).max(95.0)
                        };
                        let mut s = String::new();
                        let _ = ui.add(
                            egui::TextEdit::singleline(&mut s)
                                .desired_width(jump_w)
                                .hint_text("JJJJ-MM-TT"),
                        );
                        let _ =
                            ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::click());
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("date_tree_scroll")
                        .show(ui, |ui| {
                            let w = ui.available_width().max(100.0);
                            let _ =
                                ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::click());
                        });
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                width = ui.max_rect().min.x;
            });
        });
        t += 0.05;
    }
    width
}

#[test]
fn left_panel_resize_stays_narrow() {
    let width = run_left_panel_drag(true);
    assert!(
        width < 300.0,
        "Panel muss nach dem Verschmalern schmal bleiben, Breite={width}"
    );
}

/// Dokumentiert das alte Verhalten: reserviert die Jump-Leiste nicht genug Platz,
/// springt das Panel auf die alte Breite zurueck.
#[test]
fn left_panel_resize_old_pattern_snaps_back() {
    let width = run_left_panel_drag(false);
    assert!(
        width >= 300.0,
        "Altes Muster muss zurueckspringen, Breite={width}"
    );
}
