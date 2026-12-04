use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle};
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
}

impl AccentId {
    pub const ALL: &'static [AccentId] = &[
        AccentId::Indigo,
        AccentId::Emerald,
        AccentId::Amber,
        AccentId::Rose,
        AccentId::Sky,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccentId::Indigo => "Indigo",
            AccentId::Emerald => "Smaragd",
            AccentId::Amber => "Bernstein",
            AccentId::Rose => "Rose",
            AccentId::Sky => "Himmelblau",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            AccentId::Indigo => Color32::from_rgb(99, 102, 241),
            AccentId::Emerald => Color32::from_rgb(16, 185, 129),
            AccentId::Amber => Color32::from_rgb(245, 158, 11),
            AccentId::Rose => Color32::from_rgb(244, 63, 94),
            AccentId::Sky => Color32::from_rgb(14, 165, 233),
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

pub fn palette(theme: ThemeId, accent: AccentId) -> ThemePalette {
    let acc = accent.color();
    match theme {
        ThemeId::Light => {
            let danger = Color32::from_rgb(220, 38, 38);
            let success = Color32::from_rgb(22, 163, 74);
            ThemePalette {
                is_dark: false,
                bg_main: Color32::from_rgb(244, 246, 251),
                bg_sidebar: Color32::from_rgb(236, 240, 247),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_elevated: Color32::from_rgb(255, 255, 255),
                bg_input: Color32::from_rgb(248, 250, 253),
                bg_hover: Color32::from_rgb(232, 237, 246),
                border: Color32::from_rgb(214, 222, 235),
                border_subtle: Color32::from_rgb(229, 235, 244),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent: acc,
                accent_soft: with_alpha(acc, 28),
                accent_border: with_alpha(acc, 110),
                danger,
                danger_soft: with_alpha(danger, 26),
                success,
                success_soft: with_alpha(success, 26),
                shadow: Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(18),
                },
            }
        }
        ThemeId::Dark => {
            let danger = Color32::from_rgb(248, 113, 113);
            let success = Color32::from_rgb(74, 222, 128);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgb(11, 17, 30),
                bg_sidebar: Color32::from_rgb(17, 24, 39),
                bg_card: Color32::from_rgb(25, 34, 52),
                bg_elevated: Color32::from_rgb(31, 42, 63),
                bg_input: Color32::from_rgb(14, 20, 34),
                bg_hover: Color32::from_rgb(37, 49, 74),
                border: Color32::from_rgb(51, 65, 88),
                border_subtle: Color32::from_rgb(36, 48, 69),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                accent: acc,
                accent_soft: with_alpha(acc, 42),
                accent_border: with_alpha(acc, 130),
                danger,
                danger_soft: with_alpha(danger, 36),
                success,
                success_soft: with_alpha(success, 32),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(75),
                },
            }
        }
        ThemeId::Nord => {
            let danger = Color32::from_rgb(191, 97, 106);
            let success = Color32::from_rgb(163, 190, 140);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgb(40, 46, 57),
                bg_sidebar: Color32::from_rgb(46, 52, 64),
                bg_card: Color32::from_rgb(56, 63, 78),
                bg_elevated: Color32::from_rgb(63, 71, 88),
                bg_input: Color32::from_rgb(36, 41, 51),
                bg_hover: Color32::from_rgb(67, 76, 94),
                border: Color32::from_rgb(76, 86, 106),
                border_subtle: Color32::from_rgb(64, 73, 91),
                text_primary: Color32::from_rgb(236, 239, 244),
                text_muted: Color32::from_rgb(176, 185, 202),
                accent: acc,
                accent_soft: with_alpha(acc, 44),
                accent_border: with_alpha(acc, 130),
                danger,
                danger_soft: with_alpha(danger, 36),
                success,
                success_soft: with_alpha(success, 32),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(65),
                },
            }
        }
        ThemeId::Sepia => {
            let danger = Color32::from_rgb(194, 65, 52);
            let success = Color32::from_rgb(46, 125, 50);
            ThemePalette {
                is_dark: false,
                bg_main: Color32::from_rgb(245, 239, 226),
                bg_sidebar: Color32::from_rgb(237, 229, 211),
                bg_card: Color32::from_rgb(253, 249, 240),
                bg_elevated: Color32::from_rgb(255, 252, 245),
                bg_input: Color32::from_rgb(250, 246, 236),
                bg_hover: Color32::from_rgb(231, 221, 200),
                border: Color32::from_rgb(212, 200, 178),
                border_subtle: Color32::from_rgb(228, 218, 198),
                text_primary: Color32::from_rgb(58, 44, 30),
                text_muted: Color32::from_rgb(122, 104, 84),
                accent: acc,
                accent_soft: with_alpha(acc, 32),
                accent_border: with_alpha(acc, 115),
                danger,
                danger_soft: with_alpha(danger, 26),
                success,
                success_soft: with_alpha(success, 26),
                shadow: Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(22),
                },
            }
        }
        ThemeId::TokyoNight => {
            let danger = Color32::from_rgb(247, 118, 142);
            let success = Color32::from_rgb(158, 206, 106);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgb(26, 27, 38),
                bg_sidebar: Color32::from_rgb(22, 22, 30),
                bg_card: Color32::from_rgb(31, 35, 53),
                bg_elevated: Color32::from_rgb(41, 46, 66),
                bg_input: Color32::from_rgb(20, 21, 30),
                bg_hover: Color32::from_rgb(47, 51, 77),
                border: Color32::from_rgb(59, 66, 97),
                border_subtle: Color32::from_rgb(42, 46, 66),
                text_primary: Color32::from_rgb(192, 202, 245),
                text_muted: Color32::from_rgb(154, 165, 206),
                accent: acc,
                accent_soft: with_alpha(acc, 44),
                accent_border: with_alpha(acc, 130),
                danger,
                danger_soft: with_alpha(danger, 36),
                success,
                success_soft: with_alpha(success, 32),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(70),
                },
            }
        }
        ThemeId::Catppuccin => {
            let danger = Color32::from_rgb(243, 139, 168);
            let success = Color32::from_rgb(166, 227, 161);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgb(30, 30, 46),
                bg_sidebar: Color32::from_rgb(24, 24, 37),
                bg_card: Color32::from_rgb(38, 38, 55),
                bg_elevated: Color32::from_rgb(49, 50, 68),
                bg_input: Color32::from_rgb(17, 17, 27),
                bg_hover: Color32::from_rgb(54, 54, 78),
                border: Color32::from_rgb(69, 71, 90),
                border_subtle: Color32::from_rgb(49, 50, 68),
                text_primary: Color32::from_rgb(205, 214, 244),
                text_muted: Color32::from_rgb(166, 173, 200),
                accent: acc,
                accent_soft: with_alpha(acc, 44),
                accent_border: with_alpha(acc, 130),
                danger,
                danger_soft: with_alpha(danger, 36),
                success,
                success_soft: with_alpha(success, 32),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(70),
                },
            }
        }
        ThemeId::Dracula => {
            let danger = Color32::from_rgb(255, 85, 85);
            let success = Color32::from_rgb(80, 250, 123);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgb(40, 42, 54),
                bg_sidebar: Color32::from_rgb(33, 34, 44),
                bg_card: Color32::from_rgb(48, 50, 65),
                bg_elevated: Color32::from_rgb(58, 60, 78),
                bg_input: Color32::from_rgb(30, 32, 41),
                bg_hover: Color32::from_rgb(58, 61, 80),
                border: Color32::from_rgb(68, 71, 90),
                border_subtle: Color32::from_rgb(56, 58, 76),
                text_primary: Color32::from_rgb(248, 248, 242),
                text_muted: Color32::from_rgb(162, 168, 200),
                accent: acc,
                accent_soft: with_alpha(acc, 46),
                accent_border: with_alpha(acc, 135),
                danger,
                danger_soft: with_alpha(danger, 38),
                success,
                success_soft: with_alpha(success, 34),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(75),
                },
            }
        }
        ThemeId::SolarizedLight => {
            let danger = Color32::from_rgb(220, 50, 47);
            let success = Color32::from_rgb(133, 153, 0);
            ThemePalette {
                is_dark: false,
                bg_main: Color32::from_rgb(253, 246, 227),
                bg_sidebar: Color32::from_rgb(238, 232, 213),
                bg_card: Color32::from_rgb(255, 254, 247),
                bg_elevated: Color32::from_rgb(255, 254, 247),
                bg_input: Color32::from_rgb(250, 244, 228),
                bg_hover: Color32::from_rgb(234, 226, 205),
                border: Color32::from_rgb(216, 208, 183),
                border_subtle: Color32::from_rgb(230, 223, 201),
                text_primary: Color32::from_rgb(7, 54, 66),
                text_muted: Color32::from_rgb(101, 123, 131),
                accent: acc,
                accent_soft: with_alpha(acc, 30),
                accent_border: with_alpha(acc, 115),
                danger,
                danger_soft: with_alpha(danger, 26),
                success,
                success_soft: with_alpha(success, 26),
                shadow: Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(20),
                },
            }
        }
        ThemeId::Transparent => {
            // Dunkle Glas-Optik: Flächen halbtransparent, Text voll deckend.
            // Echte Durchsichtigkeit erfordert den transparenten Viewport aus main.rs.
            let danger = Color32::from_rgb(248, 113, 113);
            let success = Color32::from_rgb(74, 222, 128);
            ThemePalette {
                is_dark: true,
                bg_main: Color32::from_rgba_unmultiplied(28, 36, 55, 180),
                bg_sidebar: Color32::from_rgba_unmultiplied(37, 47, 71, 190),
                bg_card: Color32::from_rgba_unmultiplied(48, 60, 89, 195),
                bg_elevated: Color32::from_rgba_unmultiplied(58, 71, 103, 220),
                bg_input: Color32::from_rgba_unmultiplied(22, 29, 47, 205),
                bg_hover: Color32::from_rgba_unmultiplied(66, 80, 114, 210),
                border: Color32::from_rgba_unmultiplied(150, 165, 200, 110),
                border_subtle: Color32::from_rgba_unmultiplied(115, 130, 165, 80),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(174, 186, 209),
                accent: acc,
                accent_soft: with_alpha(acc, 44),
                accent_border: with_alpha(acc, 130),
                danger,
                danger_soft: with_alpha(danger, 36),
                success,
                success_soft: with_alpha(success, 32),
                shadow: Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(80),
                },
            }
        }
        ThemeId::TransparentLight => {
            // Helle Glas-Optik: Milchglas-Flächen, dunkler Text voll deckend.
            // Echte Durchsichtigkeit erfordert den transparenten Viewport aus main.rs.
            let danger = Color32::from_rgb(220, 38, 38);
            let success = Color32::from_rgb(22, 163, 74);
            ThemePalette {
                is_dark: false,
                bg_main: Color32::from_rgba_unmultiplied(248, 250, 255, 185),
                bg_sidebar: Color32::from_rgba_unmultiplied(238, 243, 251, 195),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                bg_elevated: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                bg_input: Color32::from_rgba_unmultiplied(242, 247, 253, 220),
                bg_hover: Color32::from_rgba_unmultiplied(222, 231, 245, 210),
                border: Color32::from_rgba_unmultiplied(120, 138, 172, 105),
                border_subtle: Color32::from_rgba_unmultiplied(150, 165, 195, 80),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(92, 107, 130),
                accent: acc,
                accent_soft: with_alpha(acc, 30),
                accent_border: with_alpha(acc, 115),
                danger,
                danger_soft: with_alpha(danger, 26),
                success,
                success_soft: with_alpha(success, 26),
                shadow: Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(28),
                },
            }
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: ThemeId, accent: AccentId) -> ThemePalette {
    let p = palette(theme, accent);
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
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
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
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(14.0, FontFamily::Proportional),
        );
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
