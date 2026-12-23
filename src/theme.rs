use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    Light,
    Dark,
    Nord,
    Sepia,
    TokyoNight,
    Catppuccin,
    Dracula,
    SolarizedLight,
    Transparent,
    TransparentLight,
    GruvboxDark,
    GruvboxLight,
    SolarizedDark,
    OneDark,
    Monokai,
    RosePine,
    Everforest,
    GitHubLight,
    Kanagawa,
    NightOwl,
    AyuMirage,
    Palenight,
    Synthwave,
    AyuLight,
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::Dark,
        ThemeId::Light,
        ThemeId::Nord,
        ThemeId::Sepia,
        ThemeId::TokyoNight,
        ThemeId::Catppuccin,
        ThemeId::Dracula,
        ThemeId::SolarizedLight,
        ThemeId::Transparent,
        ThemeId::TransparentLight,
        ThemeId::GruvboxDark,
        ThemeId::GruvboxLight,
        ThemeId::SolarizedDark,
        ThemeId::OneDark,
        ThemeId::Monokai,
        ThemeId::RosePine,
        ThemeId::Everforest,
        ThemeId::GitHubLight,
        ThemeId::Kanagawa,
        ThemeId::NightOwl,
        ThemeId::AyuMirage,
        ThemeId::Palenight,
        ThemeId::Synthwave,
        ThemeId::AyuLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Light => "Hell (Modern)",
            ThemeId::Dark => "Dunkel (Slate)",
            ThemeId::Nord => "Nord",
            ThemeId::Sepia => "Sepia (Papier)",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::Catppuccin => "Catppuccin Mocha",
            ThemeId::Dracula => "Dracula",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::Transparent => "Transparent (Dunkel)",
            ThemeId::TransparentLight => "Transparent (Hell)",
            ThemeId::GruvboxDark => "Gruvbox (Dunkel)",
            ThemeId::GruvboxLight => "Gruvbox (Hell)",
            ThemeId::SolarizedDark => "Solarized Dark",
            ThemeId::OneDark => "One Dark",
            ThemeId::Monokai => "Monokai",
            ThemeId::RosePine => "Rosé Pine",
            ThemeId::Everforest => "Everforest",
            ThemeId::GitHubLight => "GitHub (Hell)",
            ThemeId::Kanagawa => "Kanagawa",
            ThemeId::NightOwl => "Night Owl",
            ThemeId::AyuMirage => "Ayu Mirage",
            ThemeId::Palenight => "Palenight",
            ThemeId::Synthwave => "Synthwave '84",
            ThemeId::AyuLight => "Ayu (Hell)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentId {
    Indigo,
    Emerald,
    Amber,
    Rose,
    Sky,
    Teal,
    Orange,
    Fuchsia,
    Lime,
    Red,
    Cyan,
    Violet,
    Pink,
    Coral,
    Gold,
    Petrol,
    Slate,
}

impl AccentId {
    pub const ALL: &'static [AccentId] = &[
        AccentId::Indigo,
        AccentId::Emerald,
        AccentId::Amber,
        AccentId::Rose,
        AccentId::Sky,
        AccentId::Teal,
        AccentId::Orange,
        AccentId::Fuchsia,
        AccentId::Lime,
        AccentId::Red,
        AccentId::Cyan,
        AccentId::Violet,
        AccentId::Pink,
        AccentId::Coral,
        AccentId::Gold,
        AccentId::Petrol,
        AccentId::Slate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccentId::Indigo => "Indigo",
            AccentId::Emerald => "Smaragd",
            AccentId::Amber => "Bernstein",
            AccentId::Rose => "Rose",
            AccentId::Sky => "Himmelblau",
            AccentId::Teal => "Teal",
            AccentId::Orange => "Orange",
            AccentId::Fuchsia => "Fuchsia",
            AccentId::Lime => "Limette",
            AccentId::Red => "Rot",
            AccentId::Cyan => "Cyan",
            AccentId::Violet => "Violett",
            AccentId::Pink => "Pink",
            AccentId::Coral => "Koralle",
            AccentId::Gold => "Gold",
            AccentId::Petrol => "Petrol",
            AccentId::Slate => "Schiefer",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            AccentId::Indigo => Color32::from_rgb(99, 102, 241),
            AccentId::Emerald => Color32::from_rgb(16, 185, 129),
            AccentId::Amber => Color32::from_rgb(245, 158, 11),
            AccentId::Rose => Color32::from_rgb(244, 63, 94),
            AccentId::Sky => Color32::from_rgb(14, 165, 233),
            AccentId::Teal => Color32::from_rgb(20, 184, 166),
            AccentId::Orange => Color32::from_rgb(249, 115, 22),
            AccentId::Fuchsia => Color32::from_rgb(217, 70, 239),
            AccentId::Lime => Color32::from_rgb(132, 204, 22),
            AccentId::Red => Color32::from_rgb(239, 68, 68),
            AccentId::Cyan => Color32::from_rgb(6, 182, 212),
            AccentId::Violet => Color32::from_rgb(139, 92, 246),
            AccentId::Pink => Color32::from_rgb(236, 72, 153),
            AccentId::Coral => Color32::from_rgb(255, 111, 97),
            AccentId::Gold => Color32::from_rgb(212, 175, 55),
            AccentId::Petrol => Color32::from_rgb(15, 118, 110),
            AccentId::Slate => Color32::from_rgb(100, 116, 139),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg_main: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_elevated: Color32,
    pub bg_input: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    /// Akzentfarbe zur Verwendung als *Textfarbe* auf Karten-/Panelgrund:
    /// bei hellen Themes so weit abgedunkelt, dass der Kontrast >= 4.5:1
    /// bleibt (WCAG AA). Für Flächen (Badges, Balken) weiterhin `accent`.
    pub accent_text: Color32,
    /// Text-/Icon-Farbe auf vollflächigem `accent` (Buttons, Badges):
    /// Weiß oder Schwarz, je nachdem welcher Kontrast auf `accent` höher
    /// ist — bei hellen Akzenten (z. B. Bernstein, Limette) Schwarz.
    pub text_on_accent: Color32,
    /// Text-/Icon-Farbe auf vollflächigem `danger` (Löschen-Buttons).
    pub text_on_danger: Color32,
    /// Text-/Icon-Farbe auf vollflächigem `success` (z. B. Checkbox-Haken).
    pub text_on_success: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub shadow: Shadow,
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Zentrale Button-/Typografie-Konstanten (vorher Magic Numbers in ui.rs).
pub const RADIUS_BTN: u8 = 9;
pub const RADIUS_BTN_SMALL: u8 = 8;
pub const BTN_MIN_SIZE: Vec2 = Vec2::splat(30.0);
pub const FONT_PANEL_HEADING: f32 = 16.0;
pub const FONT_TREE_ROW: f32 = 14.5;
pub const FONT_TREE_ROW_SUB: f32 = 13.5;

fn srgb_channel_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative Luminanz nach WCAG (sRGB).
fn relative_luminance(c: Color32) -> f32 {
    let lin = |v: u8| srgb_channel_to_linear(v as f32 / 255.0);
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Kontrastverhältnis zweier opaker Farben nach WCAG (1.0 ..= 21.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Wählt Weiß oder Schwarz — je nachdem, welche Textfarbe auf der
/// farbigen Fläche `bg` den höheren WCAG-Kontrast erreicht. Für Text und
/// Icons auf Akzent-/Danger-/Success-Flächen, damit helle Akzentfarben auf
/// hellen Themes nicht zu weißem Text auf heller Fläche führen.
pub fn contrasting_text_color(bg: Color32) -> Color32 {
    if contrast_ratio(Color32::WHITE, bg) >= contrast_ratio(Color32::BLACK, bg) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// Hellt eine Farbe Richtung Weiß auf (für dunkle Themes).
fn lighten(c: Color32, amount: f32) -> Color32 {
    let mix = |v: u8| (v as f32 + (255.0 - v as f32) * amount).round() as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

/// Dunkelt eine Farbe Richtung Schwarz ab (für helle Themes).
fn darken(c: Color32, amount: f32) -> Color32 {
    let mix = |v: u8| (v as f32 * (1.0 - amount)).round() as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

/// Liefert eine Variante von `color`, die auf `background` mindestens
/// `min_contrast` erreicht (WCAG AA für Fließtext: 4.5:1, für Icons/Grafiken
/// genügen 3:1). Dunkle Hintergründe werden durch Aufhellen gelöst, helle
/// durch Abdunkeln.
pub fn adjust_for_contrast(
    color: Color32,
    background: Color32,
    is_dark: bool,
    min_contrast: f32,
) -> Color32 {
    let mut color = color;
    for _ in 0..40 {
        if contrast_ratio(color, background) >= min_contrast {
            return color;
        }
        color = if is_dark {
            lighten(color, 0.08)
        } else {
            darken(color, 0.08)
        };
    }
    color
}

/// Wie `adjust_for_contrast` mit WCAG-AA-Fließtextkontrast (4.5:1).
fn accent_for_contrast(accent: Color32, background: Color32, is_dark: bool) -> Color32 {
    adjust_for_contrast(accent, background, is_dark, 4.5)
}

/// Context-Key, unter dem `apply_theme` die aktive Palette im egui-Context
/// ablegt, damit UI-Code ohne Paletten-Parameter theme-aware Farben wählen
/// kann (z. B. Default-Icon-Farben in icons.rs).
fn palette_ctx_id() -> egui::Id {
    egui::Id::new("mindgrid_theme_palette")
}

/// Liest die von `apply_theme` hinterlegte aktive Palette aus dem egui-Context.
pub fn palette_from_ctx(ctx: &egui::Context) -> Option<ThemePalette> {
    ctx.data_mut(|d| d.get_temp(palette_ctx_id()))
}

/// Farbtabellen-Eintrag je Theme. Alle Farben als RGBA (unmultiplied), sodass
/// die Werte 1:1 den bisherigen Literalen entsprechen; opake Farben nutzen
/// Alpha 255.
struct ThemeColors {
    is_dark: bool,
    bg_main: [u8; 4],
    bg_sidebar: [u8; 4],
    bg_card: [u8; 4],
    bg_elevated: [u8; 4],
    bg_input: [u8; 4],
    bg_hover: [u8; 4],
    border: [u8; 4],
    border_subtle: [u8; 4],
    text_primary: [u8; 4],
    text_muted: [u8; 4],
    danger: [u8; 4],
    success: [u8; 4],
    accent_soft_alpha: u8,
    accent_border_alpha: u8,
    danger_soft_alpha: u8,
    success_soft_alpha: u8,
    shadow_offset: [i8; 2],
    shadow_blur: u8,
    shadow_alpha: u8,
}

/// Index in `THEME_COLORS` (Reihenfolge wie in `ThemeId::ALL`).
fn theme_table_index(theme: ThemeId) -> usize {
    match theme {
        ThemeId::Dark => 0,
        ThemeId::Light => 1,
        ThemeId::Nord => 2,
        ThemeId::Sepia => 3,
        ThemeId::TokyoNight => 4,
        ThemeId::Catppuccin => 5,
        ThemeId::Dracula => 6,
        ThemeId::SolarizedLight => 7,
        ThemeId::Transparent => 8,
        ThemeId::TransparentLight => 9,
        ThemeId::GruvboxDark => 10,
        ThemeId::GruvboxLight => 11,
        ThemeId::SolarizedDark => 12,
        ThemeId::OneDark => 13,
        ThemeId::Monokai => 14,
        ThemeId::RosePine => 15,
        ThemeId::Everforest => 16,
        ThemeId::GitHubLight => 17,
        ThemeId::Kanagawa => 18,
        ThemeId::NightOwl => 19,
        ThemeId::AyuMirage => 20,
        ThemeId::Palenight => 21,
        ThemeId::Synthwave => 22,
        ThemeId::AyuLight => 23,
    }
}

const THEME_COLORS: [ThemeColors; 24] = [
    // Dark
    ThemeColors {
        is_dark: true,
        bg_main: [11, 17, 30, 255],
        bg_sidebar: [17, 24, 39, 255],
        bg_card: [25, 34, 52, 255],
        bg_elevated: [31, 42, 63, 255],
        bg_input: [14, 20, 34, 255],
        bg_hover: [37, 49, 74, 255],
        border: [51, 65, 88, 255],
        border_subtle: [36, 48, 69, 255],
        text_primary: [241, 245, 249, 255],
        text_muted: [148, 163, 184, 255],
        danger: [248, 113, 113, 255],
        success: [74, 222, 128, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Light
    ThemeColors {
        is_dark: false,
        bg_main: [244, 246, 251, 255],
        bg_sidebar: [236, 240, 247, 255],
        bg_card: [255, 255, 255, 255],
        bg_elevated: [255, 255, 255, 255],
        bg_input: [248, 250, 253, 255],
        bg_hover: [232, 237, 246, 255],
        border: [214, 222, 235, 255],
        border_subtle: [229, 235, 244, 255],
        text_primary: [15, 23, 42, 255],
        text_muted: [71, 85, 105, 255],
        danger: [220, 38, 38, 255],
        success: [22, 163, 74, 255],
        accent_soft_alpha: 28,
        accent_border_alpha: 110,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 18,
    },
    // Nord
    ThemeColors {
        is_dark: true,
        bg_main: [40, 46, 57, 255],
        bg_sidebar: [46, 52, 64, 255],
        bg_card: [56, 63, 78, 255],
        bg_elevated: [63, 71, 88, 255],
        bg_input: [36, 41, 51, 255],
        bg_hover: [67, 76, 94, 255],
        border: [76, 86, 106, 255],
        border_subtle: [64, 73, 91, 255],
        text_primary: [236, 239, 244, 255],
        text_muted: [176, 185, 202, 255],
        danger: [191, 97, 106, 255],
        success: [163, 190, 140, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 16,
        shadow_alpha: 65,
    },
    // Sepia
    ThemeColors {
        is_dark: false,
        bg_main: [245, 239, 226, 255],
        bg_sidebar: [237, 229, 211, 255],
        bg_card: [253, 249, 240, 255],
        bg_elevated: [255, 252, 245, 255],
        bg_input: [250, 246, 236, 255],
        bg_hover: [231, 221, 200, 255],
        border: [212, 200, 178, 255],
        border_subtle: [228, 218, 198, 255],
        text_primary: [58, 44, 30, 255],
        text_muted: [101, 85, 66, 255],
        danger: [194, 65, 52, 255],
        success: [46, 125, 50, 255],
        accent_soft_alpha: 32,
        accent_border_alpha: 115,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 22,
    },
    // Tokyo Night
    ThemeColors {
        is_dark: true,
        bg_main: [26, 27, 38, 255],
        bg_sidebar: [22, 22, 30, 255],
        bg_card: [31, 35, 53, 255],
        bg_elevated: [41, 46, 66, 255],
        bg_input: [20, 21, 30, 255],
        bg_hover: [47, 51, 77, 255],
        border: [59, 66, 97, 255],
        border_subtle: [42, 46, 66, 255],
        text_primary: [192, 202, 245, 255],
        text_muted: [154, 165, 206, 255],
        danger: [247, 118, 142, 255],
        success: [158, 206, 106, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 70,
    },
    // Catppuccin Mocha
    ThemeColors {
        is_dark: true,
        bg_main: [30, 30, 46, 255],
        bg_sidebar: [24, 24, 37, 255],
        bg_card: [38, 38, 55, 255],
        bg_elevated: [49, 50, 68, 255],
        bg_input: [17, 17, 27, 255],
        bg_hover: [54, 54, 78, 255],
        border: [69, 71, 90, 255],
        border_subtle: [49, 50, 68, 255],
        text_primary: [205, 214, 244, 255],
        text_muted: [166, 173, 200, 255],
        danger: [243, 139, 168, 255],
        success: [166, 227, 161, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 70,
    },
    // Dracula
    ThemeColors {
        is_dark: true,
        bg_main: [40, 42, 54, 255],
        bg_sidebar: [33, 34, 44, 255],
        bg_card: [48, 50, 65, 255],
        bg_elevated: [58, 60, 78, 255],
        bg_input: [30, 32, 41, 255],
        bg_hover: [58, 61, 80, 255],
        border: [68, 71, 90, 255],
        border_subtle: [56, 58, 76, 255],
        text_primary: [248, 248, 242, 255],
        text_muted: [162, 168, 200, 255],
        danger: [255, 85, 85, 255],
        success: [80, 250, 123, 255],
        accent_soft_alpha: 46,
        accent_border_alpha: 135,
        danger_soft_alpha: 38,
        success_soft_alpha: 34,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Solarized Light
    ThemeColors {
        is_dark: false,
        bg_main: [253, 246, 227, 255],
        bg_sidebar: [238, 232, 213, 255],
        bg_card: [255, 254, 247, 255],
        bg_elevated: [255, 254, 247, 255],
        bg_input: [250, 244, 228, 255],
        bg_hover: [234, 226, 205, 255],
        border: [216, 208, 183, 255],
        border_subtle: [230, 223, 201, 255],
        text_primary: [7, 54, 66, 255],
        text_muted: [77, 104, 112, 255],
        danger: [220, 50, 47, 255],
        success: [133, 153, 0, 255],
        accent_soft_alpha: 30,
        accent_border_alpha: 115,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 20,
    },
    // Transparent (Dunkel): Dunkle Glas-Optik, Flächen halbtransparent,
    // Text voll deckend. Echte Durchsichtigkeit erfordert den transparenten
    // Viewport aus main.rs.
    ThemeColors {
        is_dark: true,
        bg_main: [28, 36, 55, 180],
        bg_sidebar: [37, 47, 71, 190],
        bg_card: [48, 60, 89, 195],
        bg_elevated: [58, 71, 103, 220],
        bg_input: [22, 29, 47, 205],
        bg_hover: [66, 80, 114, 210],
        border: [150, 165, 200, 110],
        border_subtle: [115, 130, 165, 80],
        text_primary: [241, 245, 249, 255],
        text_muted: [174, 186, 209, 255],
        danger: [248, 113, 113, 255],
        success: [74, 222, 128, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 80,
    },
    // Transparent (Hell): Milchglas-Flächen, dunkler Text voll deckend.
    // Echte Durchsichtigkeit erfordert den transparenten Viewport aus main.rs.
    ThemeColors {
        is_dark: false,
        bg_main: [248, 250, 255, 185],
        bg_sidebar: [238, 243, 251, 195],
        bg_card: [255, 255, 255, 215],
        bg_elevated: [255, 255, 255, 235],
        bg_input: [242, 247, 253, 220],
        bg_hover: [222, 231, 245, 210],
        border: [120, 138, 172, 105],
        border_subtle: [150, 165, 195, 80],
        text_primary: [15, 23, 42, 255],
        text_muted: [71, 85, 105, 255],
        danger: [220, 38, 38, 255],
        success: [22, 163, 74, 255],
        accent_soft_alpha: 30,
        accent_border_alpha: 115,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 28,
    },
    // Gruvbox Dark
    ThemeColors {
        is_dark: true,
        bg_main: [40, 40, 40, 255],
        bg_sidebar: [50, 48, 47, 255],
        bg_card: [60, 56, 54, 255],
        bg_elevated: [80, 73, 69, 255],
        bg_input: [29, 32, 33, 255],
        bg_hover: [102, 92, 84, 255],
        border: [124, 111, 100, 255],
        border_subtle: [80, 73, 69, 255],
        text_primary: [235, 219, 178, 255],
        text_muted: [168, 153, 132, 255],
        danger: [251, 73, 52, 255],
        success: [184, 187, 38, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Gruvbox Light
    ThemeColors {
        is_dark: false,
        bg_main: [251, 241, 199, 255],
        bg_sidebar: [242, 229, 188, 255],
        bg_card: [255, 248, 225, 255],
        bg_elevated: [255, 253, 244, 255],
        bg_input: [237, 224, 189, 255],
        bg_hover: [229, 213, 168, 255],
        border: [213, 196, 161, 255],
        border_subtle: [232, 220, 189, 255],
        text_primary: [60, 56, 54, 255],
        text_muted: [107, 95, 82, 255],
        danger: [204, 36, 29, 255],
        success: [152, 151, 26, 255],
        accent_soft_alpha: 28,
        accent_border_alpha: 110,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 18,
    },
    // Solarized Dark
    ThemeColors {
        is_dark: true,
        bg_main: [0, 43, 54, 255],
        bg_sidebar: [7, 54, 66, 255],
        bg_card: [11, 58, 71, 255],
        bg_elevated: [17, 75, 95, 255],
        bg_input: [0, 33, 42, 255],
        bg_hover: [21, 94, 117, 255],
        border: [58, 125, 140, 255],
        border_subtle: [29, 82, 96, 255],
        text_primary: [131, 148, 150, 255],
        text_muted: [147, 161, 161, 255],
        danger: [220, 50, 47, 255],
        success: [133, 153, 0, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 70,
    },
    // One Dark
    ThemeColors {
        is_dark: true,
        bg_main: [40, 44, 52, 255],
        bg_sidebar: [33, 37, 43, 255],
        bg_card: [46, 50, 60, 255],
        bg_elevated: [58, 63, 75, 255],
        bg_input: [27, 31, 36, 255],
        bg_hover: [75, 82, 99, 255],
        border: [92, 99, 112, 255],
        border_subtle: [75, 82, 99, 255],
        text_primary: [171, 178, 191, 255],
        text_muted: [157, 165, 180, 255],
        danger: [224, 108, 117, 255],
        success: [152, 195, 121, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Monokai
    ThemeColors {
        is_dark: true,
        bg_main: [39, 40, 34, 255],
        bg_sidebar: [46, 47, 41, 255],
        bg_card: [56, 56, 48, 255],
        bg_elevated: [73, 73, 63, 255],
        bg_input: [30, 31, 26, 255],
        bg_hover: [90, 91, 77, 255],
        border: [117, 113, 94, 255],
        border_subtle: [90, 91, 77, 255],
        text_primary: [248, 248, 242, 255],
        text_muted: [166, 166, 141, 255],
        danger: [249, 38, 114, 255],
        success: [166, 226, 46, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 135,
        danger_soft_alpha: 38,
        success_soft_alpha: 34,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Rosé Pine
    ThemeColors {
        is_dark: true,
        bg_main: [25, 23, 36, 255],
        bg_sidebar: [31, 29, 46, 255],
        bg_card: [38, 35, 58, 255],
        bg_elevated: [50, 47, 71, 255],
        bg_input: [20, 18, 31, 255],
        bg_hover: [64, 61, 92, 255],
        border: [82, 79, 114, 255],
        border_subtle: [64, 61, 92, 255],
        text_primary: [224, 222, 244, 255],
        text_muted: [144, 140, 170, 255],
        danger: [235, 111, 146, 255],
        success: [156, 207, 216, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 70,
    },
    // Everforest
    ThemeColors {
        is_dark: true,
        bg_main: [45, 53, 59, 255],
        bg_sidebar: [52, 63, 68, 255],
        bg_card: [61, 72, 77, 255],
        bg_elevated: [74, 85, 91, 255],
        bg_input: [39, 46, 51, 255],
        bg_hover: [86, 99, 90, 255],
        border: [122, 132, 120, 255],
        border_subtle: [86, 99, 90, 255],
        text_primary: [211, 198, 170, 255],
        text_muted: [167, 176, 171, 255],
        danger: [230, 126, 128, 255],
        success: [167, 192, 128, 255],
        accent_soft_alpha: 44,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 16,
        shadow_alpha: 65,
    },
    // GitHub Light
    ThemeColors {
        is_dark: false,
        bg_main: [246, 248, 250, 255],
        bg_sidebar: [255, 255, 255, 255],
        bg_card: [255, 255, 255, 255],
        bg_elevated: [255, 255, 255, 255],
        bg_input: [240, 242, 245, 255],
        bg_hover: [234, 238, 242, 255],
        border: [209, 217, 224, 255],
        border_subtle: [227, 232, 238, 255],
        text_primary: [31, 35, 40, 255],
        text_muted: [89, 99, 110, 255],
        danger: [209, 36, 47, 255],
        success: [26, 127, 55, 255],
        accent_soft_alpha: 28,
        accent_border_alpha: 110,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 18,
    },
    // Kanagawa
    ThemeColors {
        is_dark: true,
        bg_main: [31, 31, 40, 255],
        bg_sidebar: [22, 22, 29, 255],
        bg_card: [42, 42, 55, 255],
        bg_elevated: [54, 54, 70, 255],
        bg_input: [22, 22, 29, 255],
        bg_hover: [54, 54, 70, 255],
        border: [84, 84, 109, 255],
        border_subtle: [54, 54, 70, 255],
        text_primary: [220, 215, 186, 255],
        text_muted: [200, 192, 147, 255],
        danger: [228, 104, 118, 255],
        success: [152, 187, 108, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Night Owl
    ThemeColors {
        is_dark: true,
        bg_main: [1, 22, 39, 255],
        bg_sidebar: [1, 14, 26, 255],
        bg_card: [10, 42, 64, 255],
        bg_elevated: [16, 54, 80, 255],
        bg_input: [1, 14, 26, 255],
        bg_hover: [16, 54, 80, 255],
        border: [29, 59, 83, 255],
        border_subtle: [16, 42, 64, 255],
        text_primary: [214, 222, 235, 255],
        text_muted: [139, 157, 157, 255],
        danger: [239, 83, 80, 255],
        success: [34, 218, 110, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Ayu Mirage
    ThemeColors {
        is_dark: true,
        bg_main: [31, 36, 48, 255],
        bg_sidebar: [25, 30, 42, 255],
        bg_card: [36, 43, 56, 255],
        bg_elevated: [42, 50, 65, 255],
        bg_input: [25, 30, 42, 255],
        bg_hover: [42, 50, 65, 255],
        border: [58, 67, 84, 255],
        border_subtle: [42, 50, 65, 255],
        text_primary: [203, 204, 198, 255],
        text_muted: [138, 148, 166, 255],
        danger: [242, 135, 121, 255],
        success: [166, 204, 112, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Palenight
    ThemeColors {
        is_dark: true,
        bg_main: [41, 45, 62, 255],
        bg_sidebar: [30, 34, 53, 255],
        bg_card: [50, 54, 74, 255],
        bg_elevated: [58, 63, 86, 255],
        bg_input: [30, 34, 53, 255],
        bg_hover: [58, 63, 86, 255],
        border: [74, 80, 114, 255],
        border_subtle: [58, 63, 86, 255],
        text_primary: [166, 172, 205, 255],
        text_muted: [150, 156, 195, 255],
        danger: [240, 113, 120, 255],
        success: [195, 232, 141, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Synthwave '84
    ThemeColors {
        is_dark: true,
        bg_main: [38, 35, 53, 255],
        bg_sidebar: [26, 22, 38, 255],
        bg_card: [42, 33, 57, 255],
        bg_elevated: [52, 41, 74, 255],
        bg_input: [26, 22, 38, 255],
        bg_hover: [52, 41, 74, 255],
        border: [58, 51, 85, 255],
        border_subtle: [52, 41, 74, 255],
        text_primary: [254, 254, 250, 255],
        text_muted: [132, 139, 191, 255],
        danger: [254, 68, 80, 255],
        success: [114, 241, 184, 255],
        accent_soft_alpha: 42,
        accent_border_alpha: 130,
        danger_soft_alpha: 36,
        success_soft_alpha: 32,
        shadow_offset: [0, 6],
        shadow_blur: 18,
        shadow_alpha: 75,
    },
    // Ayu Light
    ThemeColors {
        is_dark: false,
        bg_main: [250, 250, 250, 255],
        bg_sidebar: [243, 244, 245, 255],
        bg_card: [255, 255, 255, 255],
        bg_elevated: [255, 255, 255, 255],
        bg_input: [243, 244, 245, 255],
        bg_hover: [231, 233, 235, 255],
        border: [217, 216, 214, 255],
        border_subtle: [231, 233, 235, 255],
        text_primary: [87, 95, 102, 255],
        text_muted: [95, 107, 118, 255],
        danger: [224, 82, 82, 255],
        success: [134, 179, 0, 255],
        accent_soft_alpha: 28,
        accent_border_alpha: 110,
        danger_soft_alpha: 26,
        success_soft_alpha: 26,
        shadow_offset: [0, 4],
        shadow_blur: 14,
        shadow_alpha: 18,
    },
];

pub fn palette(theme: ThemeId, accent: AccentId) -> ThemePalette {
    let acc = accent.color();
    let c = &THEME_COLORS[theme_table_index(theme)];
    let rgba = |v: [u8; 4]| Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3]);
    let danger = rgba(c.danger);
    let success = rgba(c.success);
    ThemePalette {
        is_dark: c.is_dark,
        bg_main: rgba(c.bg_main),
        bg_sidebar: rgba(c.bg_sidebar),
        bg_card: rgba(c.bg_card),
        bg_elevated: rgba(c.bg_elevated),
        bg_input: rgba(c.bg_input),
        bg_hover: rgba(c.bg_hover),
        border: rgba(c.border),
        border_subtle: rgba(c.border_subtle),
        text_primary: rgba(c.text_primary),
        text_muted: rgba(c.text_muted),
        accent: acc,
        accent_text: accent_for_contrast(acc, rgba(c.bg_card), c.is_dark),
        text_on_accent: contrasting_text_color(acc),
        text_on_danger: contrasting_text_color(danger),
        text_on_success: contrasting_text_color(success),
        accent_soft: with_alpha(acc, c.accent_soft_alpha),
        accent_border: with_alpha(acc, c.accent_border_alpha),
        danger,
        danger_soft: with_alpha(danger, c.danger_soft_alpha),
        success,
        success_soft: with_alpha(success, c.success_soft_alpha),
        shadow: Shadow {
            offset: c.shadow_offset,
            blur: c.shadow_blur,
            spread: 0,
            color: Color32::from_black_alpha(c.shadow_alpha),
        },
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: ThemeId, accent: AccentId) -> ThemePalette {
    let p = palette(theme, accent);
    ctx.data_mut(|d| d.insert_temp(palette_ctx_id(), p));
    let mut visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg_main;
    visuals.window_fill = p.bg_elevated;
    visuals.extreme_bg_color = p.bg_input;
    visuals.faint_bg_color = p.bg_sidebar;
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = p.shadow;
    visuals.popup_shadow = p.shadow;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(9);

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, p.accent_border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(9);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.weak_bg_fill = p.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.text_on_accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(9);

    visuals.widgets.open.bg_fill = p.bg_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(9);

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.2_f32, p.accent);

    ctx.style_mut(|style| {
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.interact_size = egui::vec2(32.0, 30.0);
        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.bar_inner_margin = 3.0;
        style.spacing.scroll.bar_outer_margin = 3.0;

        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );
    });

    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_index_covers_all_themes() {
        assert_eq!(THEME_COLORS.len(), ThemeId::ALL.len());
        let mut seen = vec![false; THEME_COLORS.len()];
        for theme in ThemeId::ALL {
            let idx = theme_table_index(*theme);
            assert!(idx < THEME_COLORS.len());
            assert!(!seen[idx], "Doppelter Tabellenindex für {theme:?}");
            seen[idx] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }

    /// text_muted und accent_text müssen auf Sidebar-, Haupt- und Karten-
    /// grund WCAG-AA-Fließtextkontrast (4.5:1) erreichen.
    #[test]
    fn muted_and_accent_text_meet_wcag_contrast() {
        for theme in ThemeId::ALL {
            for accent in AccentId::ALL {
                let p = palette(*theme, *accent);
                for bg in [p.bg_sidebar, p.bg_main] {
                    let muted = contrast_ratio(p.text_muted, bg);
                    assert!(
                        muted >= 4.5,
                        "{theme:?}/{accent:?}: text_muted auf bg_sidebar/bg_main nur {muted:.2}:1"
                    );
                }
                let accent_text = contrast_ratio(p.accent_text, p.bg_card);
                assert!(
                    accent_text >= 4.5,
                    "{theme:?}/{accent:?}: accent_text auf bg_card nur {accent_text:.2}:1"
                );
            }
        }
    }

    /// text_on_accent/danger/success müssen auf der jeweiligen Vollfläche
    /// (accent/danger/success) WCAG-AA-Kontrast (4.5:1) erreichen — auch bei
    /// hellen Akzenten auf hellen Themes.
    #[test]
    fn text_on_solid_fills_meet_wcag_contrast() {
        for theme in ThemeId::ALL {
            for accent in AccentId::ALL {
                let p = palette(*theme, *accent);
                for (fg, bg, name) in [
                    (p.text_on_accent, p.accent, "text_on_accent"),
                    (p.text_on_danger, p.danger, "text_on_danger"),
                    (p.text_on_success, p.success, "text_on_success"),
                ] {
                    let ratio = contrast_ratio(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{theme:?}/{accent:?}: {name} auf Vollfläche nur {ratio:.2}:1"
                    );
                    assert!(fg == Color32::WHITE || fg == Color32::BLACK);
                }
            }
        }
    }

    /// adjust_for_contrast muss den Mindestkontrast erreichen (Icons 3:1,
    /// Text 4.5:1) — auch Weiß auf Weiß (helles Theme) wird abgedunkelt.
    #[test]
    fn adjust_for_contrast_meets_minimum() {
        for theme in ThemeId::ALL {
            let p = palette(*theme, AccentId::Indigo);
            let white_on_card = adjust_for_contrast(Color32::WHITE, p.bg_card, p.is_dark, 3.0);
            assert!(contrast_ratio(white_on_card, p.bg_card) >= 3.0);
            let text = adjust_for_contrast(Color32::WHITE, p.bg_card, p.is_dark, 4.5);
            assert!(contrast_ratio(text, p.bg_card) >= 4.5);
            // Bereits kontrastreiche Farbe bleibt unverändert.
            let dark_text = adjust_for_contrast(p.text_primary, p.bg_card, p.is_dark, 3.0);
            assert_eq!(dark_text, p.text_primary);
        }
    }

    /// Auf dunklen Themes bleibt accent_text die Akzentfarbe (oder eine leichte
    /// Aufhellung), auf hellen wird sie deutlich abgedunkelt.
    #[test]
    fn accent_text_is_derived_per_theme_brightness() {
        for accent in AccentId::ALL {
            let dark = palette(ThemeId::Dark, *accent);
            assert!(dark.accent_text.r() >= accent.color().r());
            assert!(dark.accent_text.g() >= accent.color().g());
            assert!(dark.accent_text.b() >= accent.color().b());
            let light = palette(ThemeId::Light, *accent);
            assert!(light.accent_text.r() <= accent.color().r());
            assert!(light.accent_text.g() <= accent.color().g());
            assert!(light.accent_text.b() <= accent.color().b());
        }
    }

    /// Spot-Checks: Tabellenwerte gegen die alten Literal-Werte (RGBA,
    /// unmultiplied – nicht über r()/g()/b() transluzenter Farben lesen).
    #[test]
    fn table_matches_old_literal_values() {
        let dark = &THEME_COLORS[theme_table_index(ThemeId::Dark)];
        assert!(dark.is_dark);
        assert_eq!(dark.bg_main, [11, 17, 30, 255]);
        assert_eq!(dark.bg_card, [25, 34, 52, 255]);
        assert_eq!(dark.border_subtle, [36, 48, 69, 255]);
        assert_eq!(dark.accent_soft_alpha, 42);
        assert_eq!(dark.shadow_blur, 18);
        assert_eq!(dark.shadow_alpha, 75);

        let light = &THEME_COLORS[theme_table_index(ThemeId::Light)];
        assert!(!light.is_dark);
        assert_eq!(light.bg_main, [244, 246, 251, 255]);
        assert_eq!(light.danger, [220, 38, 38, 255]);
        assert_eq!(light.shadow_offset, [0, 4]);

        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::Nord)].border,
            [76, 86, 106, 255]
        );
        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::Sepia)].text_primary,
            [58, 44, 30, 255]
        );
        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::TokyoNight)].bg_hover,
            [47, 51, 77, 255]
        );
        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::Catppuccin)].bg_input,
            [17, 17, 27, 255]
        );
        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::Dracula)].accent_border_alpha,
            135
        );
        assert_eq!(
            THEME_COLORS[theme_table_index(ThemeId::SolarizedLight)].success,
            [133, 153, 0, 255]
        );

        // Transparente Themes behalten ihre Alpha-Werte.
        let transparent = &THEME_COLORS[theme_table_index(ThemeId::Transparent)];
        assert_eq!(transparent.bg_main, [28, 36, 55, 180]);
        assert_eq!(transparent.bg_card, [48, 60, 89, 195]);
        assert_eq!(transparent.border, [150, 165, 200, 110]);
        assert_eq!(transparent.shadow_alpha, 80);

        let transparent_light = &THEME_COLORS[theme_table_index(ThemeId::TransparentLight)];
        assert_eq!(transparent_light.bg_elevated, [255, 255, 255, 235]);
        assert_eq!(transparent_light.border_subtle, [150, 165, 195, 80]);
    }

    /// palette() muss die Tabelle 1:1 abbilden. Opake Farben (Alpha 255) sind
    /// in Color32 premultiplied == unmultiplied und direkt vergleichbar;
    /// transluzente Farben nur über alpha() und die Tabelle prüfen, sonst
    /// scheitern Assertions an Premultiplied-Rundung.
    #[test]
    fn palette_matches_table_for_all_themes_and_accents() {
        for theme in ThemeId::ALL {
            let c = &THEME_COLORS[theme_table_index(*theme)];
            for accent in AccentId::ALL {
                let p = palette(*theme, *accent);
                assert_eq!(p.is_dark, c.is_dark);

                for (actual, expected) in [
                    (p.bg_main, c.bg_main),
                    (p.bg_sidebar, c.bg_sidebar),
                    (p.bg_card, c.bg_card),
                    (p.bg_elevated, c.bg_elevated),
                    (p.bg_input, c.bg_input),
                    (p.bg_hover, c.bg_hover),
                    (p.border, c.border),
                    (p.border_subtle, c.border_subtle),
                    (p.text_primary, c.text_primary),
                    (p.text_muted, c.text_muted),
                    (p.danger, c.danger),
                    (p.success, c.success),
                ] {
                    assert_eq!(actual.a(), expected[3]);
                    if expected[3] == 255 {
                        assert_eq!(
                            [actual.r(), actual.g(), actual.b()],
                            [expected[0], expected[1], expected[2]]
                        );
                    }
                }

                let acc = accent.color();
                assert_eq!(p.accent, acc);
                assert_eq!(p.accent_soft.a(), c.accent_soft_alpha);
                // accent_soft ist transluzent (premultiplied) – gegen den
                // erwarteten Konstruktionsweg from_rgba_unmultiplied prüfen.
                assert_eq!(
                    p.accent_soft,
                    Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), c.accent_soft_alpha)
                );
                assert_eq!(p.accent_border.a(), c.accent_border_alpha);
                assert_eq!(p.danger_soft.a(), c.danger_soft_alpha);
                assert_eq!(p.success_soft.a(), c.success_soft_alpha);

                assert_eq!(p.shadow.offset, c.shadow_offset);
                assert_eq!(p.shadow.blur, c.shadow_blur);
                assert_eq!(p.shadow.spread, 0);
                assert_eq!(p.shadow.color.a(), c.shadow_alpha);
            }
        }
    }
}
