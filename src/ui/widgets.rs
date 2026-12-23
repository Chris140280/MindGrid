//! UI-Widgets und allgemeine Darstellungshilfen (aus ui.rs ausgelagert).

use super::*;

/// Letzter Tag des Monats.
pub(crate) fn month_end(year: i32, month: u32) -> NaiveDate {
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    first_next
        .and_then(|d| d.pred_opt())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 28).unwrap_or(NaiveDate::MIN))
}

/// Layoutet Text und kürzt ihn mit Auslassungspunkten, bis er in `max_width` passt.
pub(crate) fn fit_text(
    painter: &egui::Painter,
    text: String,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut galley = painter.layout_no_wrap(text.clone(), font.clone(), color);
    if galley.size().x > max_width {
        let mut shortened = text;
        // Grob sprunghaft kürzen statt zeichenweise, damit sehr lange Texte
        // nicht pro Zelle und Frame hunderte Layout-Durchläufe kosten.
        while shortened.chars().count() > 1 {
            let step = (shortened.chars().count() / 4).max(1);
            for _ in 0..step {
                shortened.pop();
            }
            galley = painter.layout_no_wrap(format!("{shortened}…"), font.clone(), color);
            if galley.size().x <= max_width {
                break;
            }
        }
    }
    galley
}

pub(crate) fn symbol_label(icon: &str) -> &'static str {
    SYMBOLS
        .iter()
        .find(|s| s.icon == icon)
        .map(|s| s.label)
        .unwrap_or("Notiz")
}

pub(crate) fn draw_ui_icon(ui: &mut egui::Ui, size: f32, icon: UiIcon, tint: Option<Color32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_ui_icon(ui.painter(), rect, icon, tint);
}

pub(crate) fn draw_symbol_icon(ui: &mut egui::Ui, p: &ThemePalette, size: f32, symbol: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_symbol_icon(ui.painter(), rect, symbol, p.accent_text);
}

/// Zeichnet ein Notiz-Symbol inline in einer Zeile, passend zum aktiven
/// Symbol-Set (Modern = Lucide-Glyph, Emoji = Text, Outline/Filled = SVG).
pub(crate) fn draw_inline_symbol(ui: &mut egui::Ui, p: &ThemePalette, symbol: &str, size: f32) {
    let set = crate::symbols::active_symbol_set();
    if set.is_svg() {
        let px = (size * 2.0).round().max(8.0) as u32;
        if let Some(tex) = crate::symbols::symbol_texture(ui.ctx(), set, symbol, p.accent_text, px)
        {
            let tsize = tex.size();
            ui.add(
                egui::Image::new(egui::load::SizedTexture::new(
                    tex.id(),
                    egui::vec2(tsize[0] as f32, tsize[1] as f32),
                ))
                .fit_to_exact_size(Vec2::splat(size)),
            );
            return;
        }
    }
    if set == crate::symbols::SymbolSetId::Modern {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        paint_symbol_icon(ui.painter(), r, symbol, p.accent_text);
    } else {
        ui.label(RichText::new(symbol).size(size));
    }
}

pub(crate) fn with_alpha_color(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Rendert ein TextEdit; bei `invalid` mit roter Umrandung (Inline-Feedback
/// für Parse-Fehler statt nur einer Meldung in der Statusleiste).
pub(crate) fn add_invalidable_text_edit<'a>(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    invalid: bool,
    edit: egui::TextEdit<'a>,
) -> egui::Response {
    if invalid {
        let prev = ui.visuals_mut().widgets.inactive.bg_stroke;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.3_f32, p.danger);
        let r = ui.add(edit);
        ui.visuals_mut().widgets.inactive.bg_stroke = prev;
        r
    } else {
        ui.add(edit)
    }
}

/// Kopfbereich eines Bestätigungs-Modals (Warn-Icon, Titel, Untertitel).
pub(crate) fn confirm_modal_header(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    title: &str,
    subtitle: &str,
) {
    ui.horizontal(|ui| {
        Frame::new()
            .fill(p.danger_soft)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                draw_ui_icon(ui, 24.0, UiIcon::Delete, Some(p.danger));
            });
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .strong()
                    .size(17.0)
                    .color(p.text_primary),
            );
            ui.label(RichText::new(subtitle).size(12.5).color(p.text_muted));
        });
    });
}

/// Button-Zeile eines Bestätigungs-Modals: Danger-Aktion, dann Abbrechen.
pub(crate) fn confirm_modal_buttons(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    confirm: &mut bool,
    cancel: &mut bool,
) {
    if danger_icon_button(ui, p, UiIcon::Delete, 17.5, "Endgültig löschen").clicked() {
        *confirm = true;
    }
    if ui
        .add(egui::Button::new("Abbrechen").corner_radius(CornerRadius::same(RADIUS_BTN)))
        .clicked()
    {
        *cancel = true;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn custom_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    icon_tint: Option<Color32>,
    label: &str,
    fill: Color32,
    hover_fill: Color32,
    stroke: Stroke,
    hover_stroke: Stroke,
    text_color: Color32,
    corner_radius: u8,
) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color);
    let pad_x = 11.0;
    let pad_y = 6.0;
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let w = pad_x * 2.0 + icon_size + gap + galley.size().x;
    let h = (icon_size.max(galley.size().y) + pad_y * 2.0).max(32.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            if label.is_empty() {
                "Schaltfläche"
            } else {
                label
            },
        )
    });

    let (bg, bd) = if resp.is_pointer_button_down_on() {
        (p.accent_soft, Stroke::new(1.3_f32, p.accent))
    } else if resp.hovered() {
        (hover_fill, hover_stroke)
    } else {
        (fill, stroke)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(corner_radius),
        bg,
        bd,
        egui::StrokeKind::Inside,
    );

    if resp.has_focus() {
        ui.painter().rect(
            rect.expand(2.5),
            CornerRadius::same(corner_radius + 2),
            Color32::TRANSPARENT,
            Stroke::new(1.5_f32, p.accent),
            egui::StrokeKind::Outside,
        );
    }

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
        Vec2::splat(icon_size),
    );
    paint_ui_icon(ui.painter(), icon_rect, icon, icon_tint);

    if !label.is_empty() {
        let text_pos = pos2(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, text_color);
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
    active: bool,
) -> egui::Response {
    let fill = if active { p.accent_soft } else { p.bg_card };
    let stroke = if active {
        Stroke::new(1.3_f32, p.accent)
    } else {
        Stroke::new(1.0_f32, p.border)
    };
    let color = if active {
        p.accent_text
    } else {
        p.text_primary
    };
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        None,
        label,
        fill,
        p.bg_hover,
        stroke,
        Stroke::new(1.2_f32, p.accent_border),
        color,
        9,
    )
}

pub(crate) fn primary_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
) -> egui::Response {
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        Some(p.text_on_accent),
        label,
        p.accent,
        p.accent,
        Stroke::NONE,
        Stroke::new(1.2_f32, p.text_on_accent),
        p.text_on_accent,
        10,
    )
}

pub(crate) fn danger_icon_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    label: &str,
) -> egui::Response {
    custom_icon_button(
        ui,
        p,
        icon,
        icon_size,
        Some(p.text_on_danger),
        label,
        p.danger,
        p.danger,
        Stroke::NONE,
        Stroke::new(1.2_f32, p.text_on_danger),
        p.text_on_danger,
        9,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_only_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: UiIcon,
    icon_size: f32,
    box_size: Vec2,
    tint: Option<Color32>,
    hover_fill: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(box_size, Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip.to_owned())
    });
    let fill = if resp.is_pointer_button_down_on() {
        p.accent_soft
    } else if resp.hovered() {
        hover_fill
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if resp.has_focus() {
        Stroke::new(1.5_f32, p.accent)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, p.border)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    paint_ui_icon(ui.painter(), icon_rect, icon, tint);
    resp.on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn symbol_tile(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: &str,
    tooltip: &str,
    selected: bool,
    tile_size: Vec2,
    icon_size: f32,
    idle_fill: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(tile_size, Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip.to_owned())
    });
    let (fill, stroke) = if resp.has_focus() || selected {
        (p.accent_soft, Stroke::new(1.8_f32, p.accent))
    } else if resp.hovered() {
        (p.bg_hover, Stroke::new(1.2_f32, p.accent_border))
    } else {
        (idle_fill, Stroke::new(1.0_f32, p.border_subtle))
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    paint_symbol_icon(ui.painter(), icon_rect, icon, p.accent_text);
    resp.on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn render_code_language_picker(ui: &mut egui::Ui, id_salt: &str, selected: &mut String) {
    let selected_label = if selected.is_empty() {
        "Text (Markdown)".to_string()
    } else {
        code_editor::language_label(selected).to_string()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(RichText::new(selected_label).size(13.0))
        .width(160.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, String::new(), "Text (Markdown)");
            for lang in code_editor::CODE_LANGUAGES {
                ui.selectable_value(selected, lang.id.to_string(), lang.label);
            }
        });
}

pub(crate) fn render_symbol_picker(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    selected_symbol: &mut String,
    tile_size: Vec2,
    icon_size: f32,
    idle_fill: Color32,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for sym in SYMBOLS {
            let selected = *selected_symbol == sym.icon;
            if symbol_tile(
                ui, p, sym.icon, sym.label, selected, tile_size, icon_size, idle_fill,
            )
            .clicked()
            {
                *selected_symbol = sym.icon.to_string();
            }
        }
    });
}

pub(crate) fn render_pill(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    text_color: Color32,
    bg: Color32,
    border: Option<Color32>,
) {
    let mut frame = Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 3));
    if let Some(b) = border {
        frame = frame.stroke(Stroke::new(1.0_f32, b));
    }
    frame.show(ui, |ui| {
        ui.label(RichText::new(text).size(size).strong().color(text_color));
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sidebar_tree_row(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    count: usize,
    badge: Option<&str>,
    selected: bool,
    font_size: f32,
    bold: bool,
    height: f32,
) -> egui::Response {
    let width = ui.available_width().max(100.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.to_owned())
    });
    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if selected || resp.has_focus() {
        Stroke::new(1.0_f32, p.accent_border)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        border,
        egui::StrokeKind::Inside,
    );

    if selected {
        let indicator = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, rect.top() + 5.0),
            Vec2::new(3.0, rect.height() - 10.0),
        );
        ui.painter()
            .rect_filled(indicator, CornerRadius::same(2), p.accent);
    }

    let text_color = if selected {
        p.accent_text
    } else {
        p.text_primary
    };
    let font = if bold {
        FontId::proportional(font_size + 0.3)
    } else {
        FontId::proportional(font_size)
    };
    let text_galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, text_color);
    let label_pos = egui::pos2(
        rect.left() + 10.0,
        rect.center().y - text_galley.size().y * 0.5,
    );
    ui.painter().galley(label_pos, text_galley, text_color);

    // Count pill on the right (bei 0 abgedimmt, damit leere Zeilen nicht wie
    // Inhalte wirken)
    let count_is_zero = count == 0;
    let count_text_color = if selected {
        p.accent_text
    } else if count_is_zero {
        with_alpha_color(p.text_muted, 100)
    } else {
        p.text_muted
    };
    let count_str = count.to_string();
    let count_galley =
        ui.painter()
            .layout_no_wrap(count_str, FontId::proportional(11.5), count_text_color);
    let pill_w = (count_galley.size().x + 12.0).max(22.0);
    let pill_h = 18.0;
    let pill_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - pill_w - 6.0, rect.center().y - pill_h * 0.5),
        Vec2::new(pill_w, pill_h),
    );
    if !count_is_zero || selected {
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(9),
            if selected { p.bg_card } else { p.bg_input },
        );
    }
    ui.painter().galley(
        egui::pos2(
            pill_rect.center().x - count_galley.size().x * 0.5,
            pill_rect.center().y - count_galley.size().y * 0.5,
        ),
        count_galley,
        count_text_color,
    );

    if let Some(badge_text) = badge {
        let b_galley = ui.painter().layout_no_wrap(
            badge_text.to_string(),
            FontId::proportional(11.0),
            p.text_on_accent,
        );
        let b_w = b_galley.size().x + 10.0;
        let b_rect = egui::Rect::from_min_size(
            egui::pos2(pill_rect.left() - b_w - 6.0, rect.center().y - 9.0),
            Vec2::new(b_w, 18.0),
        );
        ui.painter()
            .rect_filled(b_rect, CornerRadius::same(9), p.accent);
        ui.painter().galley(
            egui::pos2(
                b_rect.center().x - b_galley.size().x * 0.5,
                b_rect.center().y - b_galley.size().y * 0.5,
            ),
            b_galley,
            p.text_on_accent,
        );
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn make_text_format(
    font_id: egui::FontId,
    color: Color32,
    background: Color32,
    strikethrough: bool,
    p: &ThemePalette,
) -> egui::TextFormat {
    egui::TextFormat {
        font_id,
        color,
        background,
        strikethrough: if strikethrough {
            Stroke::new(1.0_f32, p.text_muted)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    }
}

/// Kleine Schaltfläche der Wiki-Werkzeugleiste.
pub(crate) fn small_toolbar_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(p.text_primary))
            .fill(p.bg_card)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .corner_radius(CornerRadius::same(6)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_end_handles_leap_years_and_year_boundary() {
        assert_eq!(
            month_end(2024, 2),
            NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
        );
        assert_eq!(
            month_end(2023, 2),
            NaiveDate::from_ymd_opt(2023, 2, 28).unwrap()
        );
        assert_eq!(
            month_end(2024, 12),
            NaiveDate::from_ymd_opt(2024, 12, 31).unwrap()
        );
        assert_eq!(
            month_end(2024, 4),
            NaiveDate::from_ymd_opt(2024, 4, 30).unwrap()
        );
    }

    #[test]
    fn symbol_label_known_and_unknown() {
        assert_eq!(symbol_label(SYMBOLS[0].icon), SYMBOLS[0].label);
        assert_eq!(symbol_label("gibt-es-nicht"), "Notiz");
    }

    #[test]
    fn with_alpha_color_sets_alpha() {
        // Color32 speichert vormultipliziertes Alpha; bei vollem Alpha
        // bleiben die RGB-Werte exakt erhalten.
        let opaque = with_alpha_color(Color32::from_rgb(10, 20, 30), 255);
        assert_eq!(opaque.r(), 10);
        assert_eq!(opaque.g(), 20);
        assert_eq!(opaque.b(), 30);
        assert_eq!(opaque.a(), 255);
        // Entspricht exakt der egui-Semantik fuer unmultippliziertes RGBA.
        let c = with_alpha_color(Color32::from_rgb(10, 20, 30), 128);
        assert_eq!(c, Color32::from_rgba_unmultiplied(10, 20, 30, 128));
        assert_eq!(c.a(), 128);
    }
}
