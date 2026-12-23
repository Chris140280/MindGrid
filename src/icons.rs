//! Zentrale Symbolbibliothek: UI- und Notiz-Icons als Lucide-Glyphen.
//!
//! Die Symbole stammen aus dem Open-Source-Set Lucide (ISC-Lizenz,
//! https://lucide.dev, © Lucide Contributors) und werden über einen
//! eingebetteten Icon-Font gerendert — Glyphen sind Vektorumrisse und
//! bleiben dadurch bei jeder Auflösung und Skalierung scharf. Der Font
//! ist auf die hier verwendeten 44 Glyphen reduziert (ca. 17 KB).
//!
//! Die öffentliche API (UiIcon, paint_ui_icon, paint_symbol_icon) ist
//! identisch zur früheren handgezeichneten Variante; Farb-Überschreibungen
//! über `tint_override` funktionieren unverändert. Ohne `tint_override`
//! werden die Default-Farben theme-abhängig aus der aktiven Palette
//! (siehe `theme::apply_theme`) kontrastoptimiert.

use eframe::egui::{Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Rect};

use crate::theme::{
    adjust_for_contrast, palette, palette_from_ctx, AccentId, ThemeId, ThemePalette,
};

/// Name der Icon-Font-Familie in egui.
pub const ICON_FONT_FAMILY: &str = "lucide";

/// Auf die verwendeten Glyphen reduzierter Lucide-Font (ISC-Lizenz).
const LUCIDE_SUBSET: &[u8] = include_bytes!("../assets/lucide-subset.ttf");

/// Ergänzt die egui-Font-Definitionen um die Lucide-Icon-Familie
/// (vor `ctx.set_fonts(...)` aufrufen).
pub fn add_icon_font(fonts: &mut FontDefinitions) {
    fonts.font_data.insert(
        "lucide".to_owned(),
        FontData::from_static(LUCIDE_SUBSET).into(),
    );
    fonts
        .families
        .entry(FontFamily::Name(ICON_FONT_FAMILY.into()))
        .or_default()
        .push("lucide".to_owned());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiIcon {
    BrandSpark,
    Today,
    CalendarDays,
    Import,
    ExportDay,
    ExportAll,
    ExportZip,
    Refresh,
    Settings,
    SidebarOverview,
    Search,
    Clear,
    PrevDay,
    NextDay,
    SortDesc,
    SortAsc,
    Clock,
    Save,
    Edit,
    Copy,
    Paste,
    Paperclip,
    Document,
    Picture,
    OpenExternal,
    Delete,
    FolderOpen,
    PlusNew,
    Check,
    Database,
    User,
    Book,
    Help,
    MessageCircle,
    Send,
    Hash,
    Smile,
    Users,
    Terminal,
}

impl UiIcon {
    #[cfg(test)]
    pub const ALL: &'static [UiIcon] = &[
        UiIcon::BrandSpark,
        UiIcon::Today,
        UiIcon::CalendarDays,
        UiIcon::Import,
        UiIcon::ExportDay,
        UiIcon::ExportAll,
        UiIcon::ExportZip,
        UiIcon::Refresh,
        UiIcon::Settings,
        UiIcon::SidebarOverview,
        UiIcon::Search,
        UiIcon::Clear,
        UiIcon::PrevDay,
        UiIcon::NextDay,
        UiIcon::SortDesc,
        UiIcon::SortAsc,
        UiIcon::Clock,
        UiIcon::Save,
        UiIcon::Edit,
        UiIcon::Copy,
        UiIcon::Paste,
        UiIcon::Paperclip,
        UiIcon::Document,
        UiIcon::Picture,
        UiIcon::OpenExternal,
        UiIcon::Delete,
        UiIcon::FolderOpen,
        UiIcon::PlusNew,
        UiIcon::Check,
        UiIcon::Database,
        UiIcon::User,
        UiIcon::Book,
        UiIcon::Help,
        UiIcon::MessageCircle,
        UiIcon::Send,
        UiIcon::Hash,
        UiIcon::Smile,
        UiIcon::Users,
        UiIcon::Terminal,
    ];
}

/// Lucide-Codepoint je UI-Icon.
fn ui_glyph(icon: UiIcon) -> char {
    match icon {
        UiIcon::BrandSpark => '\u{e416}',      // sparkles
        UiIcon::Today => '\u{e063}',           // calendar
        UiIcon::CalendarDays => '\u{e2b9}',    // calendar-days
        UiIcon::Import => '\u{e22f}',          // import
        UiIcon::ExportDay => '\u{e601}',       // upload
        UiIcon::ExportAll => '\u{e0cf}',       // files
        UiIcon::ExportZip => '\u{e30d}',       // file-archive
        UiIcon::Refresh => '\u{e145}',         // refresh-cw
        UiIcon::Settings => '\u{e154}',        // settings
        UiIcon::SidebarOverview => '\u{e59c}', // notebook-text
        UiIcon::Search => '\u{e151}',          // search
        UiIcon::Clear => '\u{e1b2}',           // x
        UiIcon::PrevDay => '\u{e06e}',         // chevron-left
        UiIcon::NextDay => '\u{e06f}',         // chevron-right
        UiIcon::SortDesc => '\u{e047}',        // arrow-down-wide-narrow
        UiIcon::SortAsc => '\u{e04c}',         // arrow-up-narrow-wide
        UiIcon::Clock => '\u{e087}',           // clock
        UiIcon::Save => '\u{e14d}',            // save
        UiIcon::Edit => '\u{e1f9}',            // pencil
        UiIcon::Copy => '\u{e09e}',            // copy
        UiIcon::Paste => '\u{e3ec}',           // clipboard-paste
        UiIcon::Paperclip => '\u{e12d}',       // paperclip
        UiIcon::Document => '\u{e0cc}',        // file-text
        UiIcon::Picture => '\u{e0f6}',         // image
        UiIcon::OpenExternal => '\u{e0b9}',    // external-link
        UiIcon::Delete => '\u{e18e}',          // trash-2
        UiIcon::FolderOpen => '\u{e247}',      // folder-open
        UiIcon::PlusNew => '\u{e13d}',         // plus
        UiIcon::Check => '\u{e06c}',           // check
        UiIcon::Database => '\u{e0ad}',        // database
        UiIcon::User => '\u{e19f}',            // user
        UiIcon::Book => '\u{e05f}',            // book-open
        UiIcon::Help => '\u{e602}',            // circle-question-mark
        UiIcon::MessageCircle => '\u{e11a}',   // message-circle
        UiIcon::Send => '\u{e156}',            // send
        UiIcon::Hash => '\u{e0f3}',            // hash
        UiIcon::Smile => '\u{e168}',           // smile
        UiIcon::Users => '\u{e1a4}',           // users
        UiIcon::Terminal => '\u{e20a}',        // square-terminal
    }
}

/// Bisherige Farb-Identität je Icon (aus den handgezeichneten Varianten
/// übernommen), damit die Oberfläche ihren Charakter behält. Die Farbe wird
/// anschließend theme-abhängig auf WCAG-Nicht-Text-Kontrast (3:1) gegen den
/// Kartengrund gebracht — auf hellen Themes werden helle Töne (z. B. Grau,
/// Bernstein) abgedunkelt, auf dunklen ggf. aufgehellt.
fn ui_default_color(icon: UiIcon, p: &ThemePalette) -> Color32 {
    let base = ui_base_color(icon);
    adjust_for_contrast(base, p.bg_card, p.is_dark, 3.0)
}

/// Rohe Farb-Identität je Icon vor der Theme-Anpassung.
fn ui_base_color(icon: UiIcon) -> Color32 {
    match icon {
        UiIcon::BrandSpark | UiIcon::Check => Color32::WHITE,
        UiIcon::Today
        | UiIcon::ExportDay
        | UiIcon::Save
        | UiIcon::Picture
        | UiIcon::OpenExternal => Color32::from_rgb(59, 130, 246),
        UiIcon::CalendarDays => Color32::from_rgb(245, 158, 11),
        UiIcon::Import | UiIcon::PlusNew => Color32::from_rgb(16, 185, 129),
        UiIcon::ExportAll | UiIcon::User | UiIcon::Help => Color32::from_rgb(99, 102, 241),
        UiIcon::ExportZip | UiIcon::SidebarOverview | UiIcon::FolderOpen | UiIcon::Edit => {
            Color32::from_rgb(217, 119, 6)
        }
        UiIcon::Refresh | UiIcon::Clock | UiIcon::Database => Color32::from_rgb(14, 165, 233),
        UiIcon::Settings | UiIcon::Document => Color32::from_rgb(148, 163, 184),
        UiIcon::Search | UiIcon::SortDesc | UiIcon::SortAsc | UiIcon::Paperclip | UiIcon::Book => {
            Color32::from_rgb(100, 116, 139)
        }
        UiIcon::Clear => Color32::from_rgb(148, 163, 184),
        UiIcon::PrevDay | UiIcon::NextDay => Color32::from_rgb(96, 165, 250),
        UiIcon::Copy => Color32::from_rgb(2, 132, 199),
        UiIcon::Paste => Color32::from_rgb(34, 197, 94),
        UiIcon::Delete => Color32::from_rgb(239, 68, 68),
        UiIcon::MessageCircle | UiIcon::Send => Color32::from_rgb(16, 185, 129),
        UiIcon::Hash | UiIcon::Users => Color32::from_rgb(99, 102, 241),
        UiIcon::Smile => Color32::from_rgb(245, 158, 11),
        UiIcon::Terminal => Color32::from_rgb(14, 165, 233),
    }
}

fn draw_glyph(painter: &Painter, rect: Rect, glyph: char, color: Color32) {
    let side = rect.width().min(rect.height());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph.to_string(),
        FontId::new(side * 0.95, FontFamily::Name(ICON_FONT_FAMILY.into())),
        color,
    );
}

/// Paints a note symbol according to the active symbol set (`symbols.rs`):
/// Modern = colored Lucide glyphs, Emoji = system emoji font, Outline/Filled
/// = embedded SVG icons tinted with `tint` (sharp at any size).
pub fn paint_symbol_icon(painter: &Painter, rect: Rect, symbol: &str, tint: Color32) {
    use crate::symbols::{active_symbol_set, symbol_texture, SymbolSetId};
    let set = active_symbol_set();
    if set.is_svg() {
        let px = (rect.width().min(rect.height()).max(8.0) * 2.0).round() as u32;
        if let Some(tex) = symbol_texture(painter.ctx(), set, symbol, tint, px) {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(eframe::egui::pos2(0.0, 0.0), eframe::egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }
    if set == SymbolSetId::Emoji {
        let side = rect.width().min(rect.height());
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            symbol.trim_end_matches('\u{fe0f}').to_string(),
            FontId::new(side * 0.9, FontFamily::Proportional),
            Color32::WHITE,
        );
        return;
    }
    // Variation Selector U+FE0F optional: "⚠" und "⚠️" sind dasselbe Symbol.
    let (glyph, color) = match symbol.trim_end_matches('\u{fe0f}') {
        "📝" => ('\u{e59a}', Color32::from_rgb(59, 130, 246)), // notebook-pen
        "💡" => ('\u{e1c2}', Color32::from_rgb(251, 191, 36)), // lightbulb
        "✅" => ('\u{e16a}', Color32::from_rgb(16, 185, 129)), // square-check-big
        "⚠" => ('\u{e193}', Color32::from_rgb(245, 158, 11)),  // triangle-alert
        "🔥" => ('\u{e0d2}', Color32::from_rgb(239, 68, 68)),  // flame
        "📌" => ('\u{e259}', Color32::from_rgb(244, 63, 94)),  // pin
        "📅" => ('\u{e063}', Color32::from_rgb(239, 68, 68)),  // calendar
        "💬" => ('\u{e117}', Color32::from_rgb(14, 165, 233)), // message-square
        "🐛" => ('\u{e20c}', Color32::from_rgb(239, 68, 68)),  // bug
        "🔍" => ('\u{e151}', Color32::from_rgb(100, 116, 139)), // search
        "⭐" => ('\u{e176}', Color32::from_rgb(251, 191, 36)), // star
        "🎯" => ('\u{e180}', Color32::from_rgb(239, 68, 68)),  // target
        "🚀" => ('\u{e416}', Color32::from_rgb(139, 92, 246)), // sparkles
        "📚" => ('\u{e05f}', Color32::from_rgb(16, 185, 129)), // book-open
        "📁" => ('\u{e247}', Color32::from_rgb(245, 158, 11)), // folder-open
        "⏰" => ('\u{e087}', Color32::from_rgb(14, 165, 233)), // clock
        "👥" => ('\u{e1a4}', Color32::from_rgb(20, 184, 166)), // users
        "💻" => ('\u{e20a}', Color32::from_rgb(100, 116, 139)), // square-terminal
        "📎" => ('\u{e12d}', Color32::from_rgb(249, 115, 22)), // paperclip
        "😊" => ('\u{e168}', Color32::from_rgb(236, 72, 153)), // smile
        _ => ('\u{e59a}', Color32::from_rgb(59, 130, 246)),    // notebook-pen
    };
    // Theme-abhängig auf Kontrast gegen den Kartengrund bringen (helles
    // Theme → abdunkeln), damit Symbole auf hellen Notizen lesbar bleiben.
    let color = match palette_from_ctx(painter.ctx()) {
        Some(p) => adjust_for_contrast(color, p.bg_card, p.is_dark, 3.0),
        None => color,
    };
    draw_glyph(painter, rect, glyph, color);
}

/// Paints a modern colored UI icon for toolbars, sidebars, buttons, and modals.
/// Ohne `tint_override` wird die theme-abhängige Default-Farbe aus der
/// aktiven Palette (im egui-Context von `apply_theme` hinterlegt) verwendet.
pub fn paint_ui_icon(painter: &Painter, rect: Rect, icon: UiIcon, tint_override: Option<Color32>) {
    let color = match tint_override {
        Some(c) => c,
        None => {
            let p = palette_from_ctx(painter.ctx())
                .unwrap_or_else(|| palette(ThemeId::Dark, AccentId::Indigo));
            ui_default_color(icon, &p)
        }
    };
    draw_glyph(painter, rect, ui_glyph(icon), color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{contrast_ratio, ThemeId};

    /// Default-Farben aller UI-Icons müssen auf dem Kartengrund jedes Themes
    /// mindestens WCAG-Nicht-Text-Kontrast (3:1) erreichen — auch auf hellen
    /// Themes, wo frühere Fixwerte (z. B. Grau 148,163,184 auf Weiß) durch-
    /// schimmerten.
    #[test]
    fn default_icon_colors_meet_non_text_contrast_on_all_themes() {
        for theme in ThemeId::ALL {
            let p = palette(*theme, AccentId::Indigo);
            for icon in UiIcon::ALL {
                let c = ui_default_color(*icon, &p);
                let ratio = contrast_ratio(c, p.bg_card);
                assert!(
                    ratio >= 3.0,
                    "{theme:?}: {icon:?} auf bg_card nur {ratio:.2}:1"
                );
            }
        }
    }

    /// UiIcon::ALL muss jede Variante genau einmal enthalten.
    #[test]
    fn icon_all_covers_every_variant() {
        assert_eq!(UiIcon::ALL.len(), 39);
        let mut seen = std::collections::HashSet::new();
        for icon in UiIcon::ALL {
            assert!(seen.insert(*icon), "doppelte Variante: {icon:?}");
        }
    }
}
