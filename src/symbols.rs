//! Symbol-Sets für Notiz-Symbole.
//!
//! Der stabile Schlüssel eines Symbols bleibt der Emoji-String aus
//! `models::SYMBOLS` (Datenbank, Filter, Sortierung). Darüber liegt eine
//! wählbare *Darstellung*: „Emoji" (Standard) oder eines der Vektor-Sets.
//! Die Vektor-Sets sind eigene, unter MIT veröffentlichte SVG-Icons
//! (`assets/symbols/<set>/<slot>.svg`, 24x24, `currentColor`), die zur
//! Laufzeit mit `resvg` in Texturen gerendert werden — dadurch sind sie in
//! jeder Größe scharf („hochauflösend") und passen sich der Theme-Farbe an.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, RwLock};

use eframe::egui::{self, Color32, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};

use crate::models::SYMBOLS;

/// Die wählbaren Symbol-Sets. `Modern` ist das bisherige Verhalten
/// (farbige Vektor-Glyphen aus dem Icon-Font, siehe `icons.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SymbolSetId {
    #[default]
    Modern,
    Emoji,
    Outline,
    Filled,
    Thin,
    Duotone,
    Bold,
}

impl SymbolSetId {
    pub const ALL: &'static [SymbolSetId] = &[
        SymbolSetId::Modern,
        SymbolSetId::Emoji,
        SymbolSetId::Outline,
        SymbolSetId::Filled,
        SymbolSetId::Thin,
        SymbolSetId::Duotone,
        SymbolSetId::Bold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SymbolSetId::Modern => "Modern (farbig, Standard)",
            SymbolSetId::Emoji => "Emoji",
            SymbolSetId::Outline => "Vektor Outline",
            SymbolSetId::Filled => "Vektor Gefüllt",
            SymbolSetId::Thin => "Vektor Dünn",
            SymbolSetId::Duotone => "Vektor Duotone",
            SymbolSetId::Bold => "Vektor Fett",
        }
    }

    /// true = wird über SVG-Dateien gerendert (Textur-Cache in diesem Modul).
    pub fn is_svg(self) -> bool {
        !matches!(self, SymbolSetId::Modern | SymbolSetId::Emoji)
    }
}

/// Dateinamen der 20 Symbol-Slots — Reihenfolge identisch zu `models::SYMBOLS`.
/// (Dient als Doku/Test-Anker; die SVGs selbst werden per `include_str!` geladen.)
#[allow(dead_code)]
pub const SLOT_FILES: [&str; 20] = [
    "notiz",
    "idee",
    "aufgabe",
    "wichtig",
    "dringend",
    "gepinnt",
    "termin",
    "chat",
    "bug",
    "suche",
    "stern",
    "ziel",
    "start",
    "lernen",
    "projekt",
    "erinnerung",
    "team",
    "code",
    "anhang",
    "stimmung",
];

macro_rules! include_slots {
    ($dir:literal) => {
        &[
            include_str!(concat!("../assets/symbols/", $dir, "/notiz.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/idee.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/aufgabe.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/wichtig.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/dringend.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/gepinnt.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/termin.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/chat.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/bug.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/suche.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/stern.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/ziel.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/start.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/lernen.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/projekt.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/erinnerung.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/team.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/code.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/anhang.svg")),
            include_str!(concat!("../assets/symbols/", $dir, "/stimmung.svg")),
        ]
    };
}

const OUTLINE_SVGS: &[&str] = include_slots!("outline");
const FILLED_SVGS: &[&str] = include_slots!("filled");
const THIN_SVGS: &[&str] = include_slots!("thin");
const DUOTONE_SVGS: &[&str] = include_slots!("duotone");
const BOLD_SVGS: &[&str] = include_slots!("bold");

/// Alle SVG-Sets für Tests/Doku.
const ALL_SVG_SETS: &[(SymbolSetId, &[&str])] = &[
    (SymbolSetId::Outline, OUTLINE_SVGS),
    (SymbolSetId::Filled, FILLED_SVGS),
    (SymbolSetId::Thin, THIN_SVGS),
    (SymbolSetId::Duotone, DUOTONE_SVGS),
    (SymbolSetId::Bold, BOLD_SVGS),
];

/// SVG-Quelltext eines Slots (nur Vektor-Sets).
fn slot_svg(set: SymbolSetId, slot: usize) -> Option<&'static str> {
    let svgs = ALL_SVG_SETS
        .iter()
        .find(|(s, _)| *s == set)
        .map(|(_, svgs)| *svgs)?;
    svgs.get(slot).copied()
}

/// Slot-Index eines Symbol-Schlüssels (Position in `SYMBOLS`).
pub fn slot_index(symbol: &str) -> usize {
    SYMBOLS.iter().position(|s| s.icon == symbol).unwrap_or(0)
}

/// Aktuell aktives Set (global, damit freie Zeichenfunktionen ohne
/// App-Zugriff darauf zugreifen können).
static ACTIVE_SET: RwLock<SymbolSetId> = RwLock::new(SymbolSetId::Modern);

pub fn set_active_symbol_set(set: SymbolSetId) {
    *ACTIVE_SET.write().unwrap_or_else(|e| e.into_inner()) = set;
}

pub fn active_symbol_set() -> SymbolSetId {
    *ACTIVE_SET.read().unwrap_or_else(|e| e.into_inner())
}

/// Cache-Schlüssel: (Set, Slot, Farbe, Größe).
type TexKey = (SymbolSetId, usize, Color32, u32);

/// Textur-Cache: (Set, Slot, Farbe, Größe) -> Textur.
static TEX_CACHE: OnceLock<Mutex<HashMap<TexKey, TextureHandle>>> = OnceLock::new();

/// Rendert das Symbol eines Slots als Textur (vektorbasiert, daher in jeder
/// Größe scharf). Ergebnis wird gecacht. `None` bei Nicht-SVG-Sets.
pub fn symbol_texture(
    ctx: &egui::Context,
    set: SymbolSetId,
    symbol: &str,
    color: Color32,
    px: u32,
) -> Option<TextureHandle> {
    let slot = slot_index(symbol);
    let svg = slot_svg(set, slot)?;
    let key = (set, slot, color, px);
    let cache = TEX_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(tex) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(tex.clone());
    }
    // `currentColor` durch die Zielfarbe ersetzen, dann mit resvg rendern.
    let hex = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
    let svg = svg.replace("currentColor", &hex);
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(&svg, &opt).ok()?;
    let scale = px as f32 / 24.0;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], pixmap.data());
    let name = format!("symbol_{:?}_{slot}_{:08x}_{px}", set, color.to_array()[0]);
    let tex = ctx.load_texture(name, img, TextureOptions::LINEAR);
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, tex.clone());
    Some(tex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_files_match_symbols_len() {
        assert_eq!(SLOT_FILES.len(), SYMBOLS.len());
        for (set, svgs) in ALL_SVG_SETS {
            assert_eq!(svgs.len(), SLOT_FILES.len(), "{set:?}: Slot-Anzahl falsch");
        }
    }

    #[test]
    fn svgs_are_valid_and_use_current_color() {
        for (set, svgs) in ALL_SVG_SETS {
            for svg in *svgs {
                assert!(svg.contains("currentColor"), "{set:?}: currentColor fehlt");
                assert!(svg.starts_with("<svg"), "{set:?}: kein SVG-Root");
                assert!(usvg::Tree::from_str(svg, &usvg::Options::default()).is_ok());
            }
        }
        assert!(slot_svg(SymbolSetId::Emoji, 0).is_none());
        assert!(slot_svg(SymbolSetId::Modern, 0).is_none());
    }

    #[test]
    fn slot_index_finds_all_symbol_keys() {
        for (i, sym) in SYMBOLS.iter().enumerate() {
            assert_eq!(slot_index(sym.icon), i);
        }
    }
}
