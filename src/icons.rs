use eframe::egui::{
    epaint::{PathStroke, Shape},
    pos2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2,
};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    BrandSpark,
    Today,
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
}

struct IconCtx<'a> {
    painter: &'a Painter,
    rect: Rect,
    scale: f32,
}

impl<'a> IconCtx<'a> {
    fn new(painter: &'a Painter, rect: Rect) -> Self {
        let side = rect.width().min(rect.height());
        let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
        Self {
            painter,
            rect: square,
            scale: side,
        }
    }

    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.rect.left() + x * self.scale,
            self.rect.top() + y * self.scale,
        )
    }

    fn r(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.p(x0, y0), self.p(x1, y1))
    }

    fn s(&self, v: f32) -> f32 {
        (v * self.scale).max(1.0)
    }

    fn cr(&self, v: f32) -> CornerRadius {
        CornerRadius::same((v * self.scale).round().clamp(1.0, 255.0) as u8)
    }

    fn poly(&self, pts: &[(f32, f32)], fill: Color32, stroke: Stroke) {
        let mapped = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter
            .add(Shape::convex_polygon(mapped, fill, stroke));
    }

    fn polyline(&self, pts: &[(f32, f32)], width: f32, color: Color32) {
        let mapped: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        let w = self.s(width);
        self.painter
            .add(Shape::line(mapped.clone(), PathStroke::new(w, color)));
        // Rounded caps at endpoints and joints
        let rad = w * 0.5;
        for pt in mapped {
            self.painter.circle_filled(pt, rad, color);
        }
    }

    fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color32) {
        let p0 = self.p(x0, y0);
        let p1 = self.p(x1, y1);
        let w = self.s(width);
        self.painter.line_segment([p0, p1], Stroke::new(w, color));
        self.painter.circle_filled(p0, w * 0.5, color);
        self.painter.circle_filled(p1, w * 0.5, color);
    }

    fn arc_points(
        &self,
        cx: f32,
        cy: f32,
        rad: f32,
        start_deg: f32,
        end_deg: f32,
        steps: usize,
    ) -> Vec<Pos2> {
        (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let a = (start_deg + (end_deg - start_deg) * t).to_radians();
                self.p(cx + rad * a.cos(), cy + rad * a.sin())
            })
            .collect()
    }
}

/// Paints a modern multi-colored vector icon for any of the 12 MindGrid note symbols.
pub fn paint_symbol_icon(painter: &Painter, rect: Rect, symbol: &str) {
    let c = IconCtx::new(painter, rect);
    // Variation Selector U+FE0F optional: "⚠" und "⚠️" sind dasselbe Symbol.
    match symbol.trim_end_matches('\u{fe0f}') {
        "📝" => paint_note(&c),
        "💡" => paint_idea(&c),
        "✅" => paint_task(&c),
        "⚠" => paint_warning(&c),
        "🔥" => paint_urgent(&c),
        "📌" => paint_pinned(&c),
        "📅" => paint_calendar(&c, Color32::from_rgb(239, 68, 68)),
        "💬" => paint_meeting(&c),
        "🐛" => paint_bug(&c),
        "🔍" => paint_search(&c),
        "⭐" => paint_star(&c),
        "🎯" => paint_target(&c),
        _ => paint_note(&c),
    }
}

/// Paints a modern colored UI icon for toolbars, sidebars, buttons, and modals.
pub fn paint_ui_icon(painter: &Painter, rect: Rect, icon: UiIcon, tint_override: Option<Color32>) {
    let c = IconCtx::new(painter, rect);
    match icon {
        UiIcon::BrandSpark => paint_brand_spark(&c, tint_override.unwrap_or(Color32::WHITE)),
        UiIcon::Today => paint_calendar(&c, Color32::from_rgb(59, 130, 246)),
        UiIcon::Import => paint_tray_arrow(&c, true),
        UiIcon::ExportDay => paint_tray_arrow(&c, false),
        UiIcon::ExportAll => paint_books(&c),
        UiIcon::ExportZip => paint_zip_box(&c),
        UiIcon::Refresh => paint_refresh(&c),
        UiIcon::Settings => paint_gear(&c),
        UiIcon::SidebarOverview => paint_overview_folder(&c),
        UiIcon::Search => paint_search(&c),
        UiIcon::Clear => paint_clear(
            &c,
            tint_override.unwrap_or(Color32::from_rgb(148, 163, 184)),
        ),
        UiIcon::PrevDay => paint_chevron(
            &c,
            true,
            tint_override.unwrap_or(Color32::from_rgb(96, 165, 250)),
        ),
        UiIcon::NextDay => paint_chevron(
            &c,
            false,
            tint_override.unwrap_or(Color32::from_rgb(96, 165, 250)),
        ),
        UiIcon::SortDesc => paint_sort(&c, true),
        UiIcon::SortAsc => paint_sort(&c, false),
        UiIcon::Clock => paint_clock(&c),
        UiIcon::Save => paint_floppy(&c),
        UiIcon::Edit => paint_pencil(&c),
        UiIcon::Copy => paint_copy(&c),
        UiIcon::Paste => paint_paste(&c),
        UiIcon::Paperclip => paint_paperclip(&c),
        UiIcon::Document => paint_document(&c),
        UiIcon::Picture => paint_picture(&c),
        UiIcon::OpenExternal => paint_open_external(&c),
        UiIcon::Delete => paint_trash(&c, tint_override.unwrap_or(Color32::from_rgb(239, 68, 68))),
        UiIcon::FolderOpen => paint_folder_open(&c),
        UiIcon::PlusNew => paint_plus_badge(&c),
        UiIcon::Check => paint_check(&c, tint_override.unwrap_or(Color32::WHITE)),
        UiIcon::Database => paint_database(&c),
        UiIcon::User => paint_user(&c),
        UiIcon::Book => paint_book(&c),
        UiIcon::Help => paint_help(&c),
    }
}

fn paint_note(c: &IconCtx<'_>) {
    // Crisp paper sheet
    c.painter.rect(
        c.r(0.14, 0.10, 0.74, 0.88),
        c.cr(0.10),
        Color32::from_rgb(248, 250, 252),
        Stroke::new(c.s(0.05), Color32::from_rgb(148, 163, 184)),
        StrokeKind::Inside,
    );
    // Blue header accent bar
    c.painter.rect_filled(
        c.r(0.24, 0.22, 0.56, 0.29),
        c.cr(0.03),
        Color32::from_rgb(59, 130, 246),
    );
    // Text lines
    c.line(
        0.26,
        0.40,
        0.62,
        0.40,
        0.055,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.26,
        0.54,
        0.56,
        0.54,
        0.055,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.26,
        0.68,
        0.46,
        0.68,
        0.055,
        Color32::from_rgb(148, 163, 184),
    );

    // Overlapping amber pencil (bottom-right)
    c.poly(
        &[(0.52, 0.72), (0.80, 0.44), (0.90, 0.54), (0.62, 0.82)],
        Color32::from_rgb(245, 158, 11),
        Stroke::NONE,
    );
    // Eraser tip
    c.poly(
        &[(0.78, 0.46), (0.85, 0.39), (0.94, 0.48), (0.87, 0.55)],
        Color32::from_rgb(244, 63, 94),
        Stroke::NONE,
    );
    // Wood & graphite tip
    c.poly(
        &[(0.52, 0.72), (0.62, 0.82), (0.47, 0.87)],
        Color32::from_rgb(254, 240, 138),
        Stroke::NONE,
    );
    c.poly(
        &[(0.49, 0.81), (0.53, 0.85), (0.46, 0.88)],
        Color32::from_rgb(30, 41, 59),
        Stroke::NONE,
    );
}

fn paint_idea(c: &IconCtx<'_>) {
    // Sun rays around bulb
    let ray_col = Color32::from_rgb(250, 204, 21);
    c.line(0.50, 0.06, 0.50, 0.14, 0.055, ray_col);
    c.line(0.20, 0.18, 0.26, 0.24, 0.055, ray_col);
    c.line(0.80, 0.18, 0.74, 0.24, 0.055, ray_col);
    c.line(0.12, 0.44, 0.20, 0.44, 0.055, ray_col);
    c.line(0.88, 0.44, 0.80, 0.44, 0.055, ray_col);

    // Bulb neck
    c.poly(
        &[(0.34, 0.56), (0.66, 0.56), (0.61, 0.72), (0.39, 0.72)],
        Color32::from_rgb(250, 204, 21),
        Stroke::NONE,
    );
    // Glowing bulb dome
    c.painter.circle(
        c.p(0.50, 0.43),
        c.s(0.23),
        Color32::from_rgb(250, 204, 21),
        Stroke::new(c.s(0.04), Color32::from_rgb(234, 179, 8)),
    );
    // Inner highlight
    c.painter
        .circle_filled(c.p(0.43, 0.36), c.s(0.07), Color32::from_rgb(254, 249, 195));
    // Filament
    c.polyline(
        &[
            (0.43, 0.56),
            (0.46, 0.45),
            (0.50, 0.50),
            (0.54, 0.45),
            (0.57, 0.56),
        ],
        0.04,
        Color32::from_rgb(217, 119, 6),
    );
    // Screw base
    c.painter.rect_filled(
        c.r(0.38, 0.72, 0.62, 0.82),
        c.cr(0.04),
        Color32::from_rgb(100, 116, 139),
    );
    c.painter.rect_filled(
        c.r(0.41, 0.84, 0.59, 0.91),
        c.cr(0.04),
        Color32::from_rgb(71, 85, 105),
    );
}

fn paint_task(c: &IconCtx<'_>) {
    c.painter.rect(
        c.r(0.12, 0.12, 0.88, 0.88),
        c.cr(0.22),
        Color32::from_rgb(16, 185, 129),
        Stroke::new(c.s(0.04), Color32::from_rgb(5, 150, 105)),
        StrokeKind::Inside,
    );
    c.polyline(
        &[(0.30, 0.52), (0.44, 0.67), (0.72, 0.35)],
        0.10,
        Color32::WHITE,
    );
}

fn paint_warning(c: &IconCtx<'_>) {
    c.poly(
        &[(0.50, 0.12), (0.90, 0.86), (0.10, 0.86)],
        Color32::from_rgb(245, 158, 11),
        Stroke::new(c.s(0.05), Color32::from_rgb(217, 119, 6)),
    );
    c.line(0.50, 0.36, 0.50, 0.60, 0.085, Color32::from_rgb(30, 41, 59));
    c.painter
        .circle_filled(c.p(0.50, 0.74), c.s(0.052), Color32::from_rgb(30, 41, 59));
}

fn paint_urgent(c: &IconCtx<'_>) {
    // Outer coral-red/orange flame composed of convex shapes
    c.painter
        .circle_filled(c.p(0.50, 0.64), c.s(0.27), Color32::from_rgb(239, 68, 68));
    c.poly(
        &[(0.24, 0.62), (0.52, 0.10), (0.76, 0.62)],
        Color32::from_rgb(239, 68, 68),
        Stroke::NONE,
    );
    // Mid orange tongue
    c.painter
        .circle_filled(c.p(0.51, 0.66), c.s(0.20), Color32::from_rgb(249, 115, 22));
    c.poly(
        &[(0.33, 0.66), (0.53, 0.25), (0.70, 0.66)],
        Color32::from_rgb(249, 115, 22),
        Stroke::NONE,
    );
    // Inner golden core
    c.painter
        .circle_filled(c.p(0.50, 0.71), c.s(0.12), Color32::from_rgb(250, 204, 21));
    c.poly(
        &[(0.39, 0.72), (0.50, 0.45), (0.61, 0.72)],
        Color32::from_rgb(250, 204, 21),
        Stroke::NONE,
    );
}

fn paint_pinned(c: &IconCtx<'_>) {
    // Metallic needle
    c.line(
        0.42,
        0.58,
        0.18,
        0.84,
        0.065,
        Color32::from_rgb(148, 163, 184),
    );
    // Pin collar
    c.poly(
        &[(0.34, 0.46), (0.54, 0.66), (0.70, 0.50), (0.50, 0.30)],
        Color32::from_rgb(225, 29, 72),
        Stroke::NONE,
    );
    // Pin base flange
    c.line(0.32, 0.44, 0.56, 0.68, 0.09, Color32::from_rgb(244, 63, 94));
    // Pin top cap
    c.line(0.52, 0.20, 0.78, 0.46, 0.11, Color32::from_rgb(244, 63, 94));
    c.painter
        .circle_filled(c.p(0.65, 0.33), c.s(0.06), Color32::from_rgb(253, 164, 175));
}

fn paint_calendar(c: &IconCtx<'_>, header_color: Color32) {
    // Card body
    c.painter.rect(
        c.r(0.12, 0.18, 0.88, 0.88),
        c.cr(0.12),
        Color32::from_rgb(248, 250, 252),
        Stroke::new(c.s(0.045), Color32::from_rgb(148, 163, 184)),
        StrokeKind::Inside,
    );
    // Colored top header
    c.painter
        .rect_filled(c.r(0.12, 0.18, 0.88, 0.39), c.cr(0.10), header_color);
    c.painter.rect_filled(
        c.r(0.12, 0.30, 0.88, 0.40),
        CornerRadius::ZERO,
        header_color,
    );
    // Rings
    c.line(0.33, 0.11, 0.33, 0.24, 0.07, Color32::from_rgb(71, 85, 105));
    c.line(0.67, 0.11, 0.67, 0.24, 0.07, Color32::from_rgb(71, 85, 105));
    // Calendar grid cells
    let cell_col = Color32::from_rgb(148, 163, 184);
    c.painter
        .rect_filled(c.r(0.24, 0.50, 0.37, 0.61), c.cr(0.03), cell_col);
    c.painter
        .rect_filled(c.r(0.44, 0.50, 0.57, 0.61), c.cr(0.03), cell_col);
    c.painter
        .rect_filled(c.r(0.64, 0.50, 0.77, 0.61), c.cr(0.03), header_color);
    c.painter
        .rect_filled(c.r(0.24, 0.68, 0.37, 0.79), c.cr(0.03), cell_col);
    c.painter
        .rect_filled(c.r(0.44, 0.68, 0.57, 0.79), c.cr(0.03), cell_col);
}

fn paint_meeting(c: &IconCtx<'_>) {
    // Bubble tail
    c.poly(
        &[(0.24, 0.68), (0.44, 0.72), (0.18, 0.87)],
        Color32::from_rgb(14, 165, 233),
        Stroke::NONE,
    );
    // Main bubble
    c.painter.rect(
        c.r(0.12, 0.16, 0.88, 0.74),
        c.cr(0.20),
        Color32::from_rgb(14, 165, 233),
        Stroke::new(c.s(0.04), Color32::from_rgb(2, 132, 199)),
        StrokeKind::Inside,
    );
    // Three crisp typing dots
    c.painter
        .circle_filled(c.p(0.32, 0.45), c.s(0.06), Color32::WHITE);
    c.painter
        .circle_filled(c.p(0.50, 0.45), c.s(0.06), Color32::WHITE);
    c.painter
        .circle_filled(c.p(0.68, 0.45), c.s(0.06), Color32::WHITE);
}

fn paint_bug(c: &IconCtx<'_>) {
    let leg_col = Color32::from_rgb(71, 85, 105);
    // Legs & antennae
    c.line(0.38, 0.22, 0.28, 0.12, 0.05, leg_col);
    c.line(0.62, 0.22, 0.72, 0.12, 0.05, leg_col);
    c.line(0.26, 0.44, 0.12, 0.38, 0.05, leg_col);
    c.line(0.74, 0.44, 0.88, 0.38, 0.05, leg_col);
    c.line(0.24, 0.58, 0.10, 0.60, 0.05, leg_col);
    c.line(0.76, 0.58, 0.90, 0.60, 0.05, leg_col);
    c.line(0.28, 0.72, 0.15, 0.82, 0.05, leg_col);
    c.line(0.72, 0.72, 0.85, 0.82, 0.05, leg_col);

    // Head
    c.painter
        .circle_filled(c.p(0.50, 0.30), c.s(0.14), Color32::from_rgb(51, 65, 85));
    // Coral-red shell
    c.painter.rect(
        c.r(0.24, 0.33, 0.76, 0.86),
        c.cr(0.26),
        Color32::from_rgb(239, 68, 68),
        Stroke::new(c.s(0.04), Color32::from_rgb(185, 28, 28)),
        StrokeKind::Inside,
    );
    // Center wing split & spots
    c.line(0.50, 0.35, 0.50, 0.84, 0.04, Color32::from_rgb(51, 65, 85));
    c.painter
        .circle_filled(c.p(0.37, 0.52), c.s(0.055), Color32::from_rgb(30, 41, 59));
    c.painter
        .circle_filled(c.p(0.63, 0.52), c.s(0.055), Color32::from_rgb(30, 41, 59));
    c.painter
        .circle_filled(c.p(0.39, 0.70), c.s(0.045), Color32::from_rgb(30, 41, 59));
    c.painter
        .circle_filled(c.p(0.61, 0.70), c.s(0.045), Color32::from_rgb(30, 41, 59));
}

fn paint_search(c: &IconCtx<'_>) {
    // Handle
    c.line(
        0.58,
        0.58,
        0.84,
        0.84,
        0.11,
        Color32::from_rgb(100, 116, 139),
    );
    // Glass lens
    c.painter.circle(
        c.p(0.41, 0.41),
        c.s(0.25),
        Color32::from_rgb(186, 230, 253),
        Stroke::new(c.s(0.085), Color32::from_rgb(37, 99, 235)),
    );
    // Glint
    c.painter
        .circle_filled(c.p(0.33, 0.33), c.s(0.055), Color32::WHITE);
}

fn paint_star(c: &IconCtx<'_>) {
    let fill = Color32::from_rgb(251, 191, 36);
    let edge = Color32::from_rgb(245, 158, 11);
    let outer_r = 0.42;
    let inner_r = 0.18;
    let cx = 0.50;
    let cy = 0.52;

    let mut inner_pts = Vec::with_capacity(5);
    for i in 0..5 {
        let a_inner = ((i as f32) * 72.0 - 90.0 + 36.0).to_radians();
        inner_pts.push((cx + inner_r * a_inner.cos(), cy + inner_r * a_inner.sin()));
    }
    // Draw central pentagon + 5 outer triangles (all strictly convex!)
    c.poly(&inner_pts, fill, Stroke::NONE);
    for i in 0..5 {
        let a_outer = ((i as f32) * 72.0 - 90.0).to_radians();
        let tip = (cx + outer_r * a_outer.cos(), cy + outer_r * a_outer.sin());
        let prev = inner_pts[(i + 4) % 5];
        let next = inner_pts[i];
        c.poly(&[prev, tip, next], fill, Stroke::NONE);
        c.line(prev.0, prev.1, tip.0, tip.1, 0.035, edge);
        c.line(tip.0, tip.1, next.0, next.1, 0.035, edge);
    }
    c.painter.circle_filled(
        c.p(0.46, 0.46),
        c.s(0.065),
        Color32::from_rgb(254, 240, 138),
    );
}

fn paint_target(c: &IconCtx<'_>) {
    c.painter
        .circle_filled(c.p(0.48, 0.52), c.s(0.38), Color32::from_rgb(239, 68, 68));
    c.painter
        .circle_filled(c.p(0.48, 0.52), c.s(0.26), Color32::from_rgb(248, 250, 252));
    c.painter
        .circle_filled(c.p(0.48, 0.52), c.s(0.14), Color32::from_rgb(239, 68, 68));
    // Dart shaft & feathers
    c.line(
        0.48,
        0.52,
        0.85,
        0.15,
        0.06,
        Color32::from_rgb(14, 165, 233),
    );
    c.poly(
        &[(0.74, 0.14), (0.88, 0.12), (0.86, 0.26), (0.76, 0.24)],
        Color32::from_rgb(250, 204, 21),
        Stroke::NONE,
    );
    c.painter
        .circle_filled(c.p(0.48, 0.52), c.s(0.055), Color32::from_rgb(30, 41, 59));
}

fn paint_brand_spark(c: &IconCtx<'_>, color: Color32) {
    // 4-point sparkle composed of two crossing convex diamonds
    c.poly(
        &[(0.50, 0.08), (0.61, 0.50), (0.50, 0.92), (0.39, 0.50)],
        color,
        Stroke::NONE,
    );
    c.poly(
        &[(0.08, 0.50), (0.50, 0.39), (0.92, 0.50), (0.50, 0.61)],
        color,
        Stroke::NONE,
    );
    // Warm golden mini accent star
    let gold = Color32::from_rgb(250, 204, 21);
    c.painter.circle_filled(c.p(0.80, 0.20), c.s(0.08), gold);
}

fn paint_tray_arrow(c: &IconCtx<'_>, is_import: bool) {
    // Tray bottom U-shape
    let tray_col = Color32::from_rgb(100, 116, 139);
    c.polyline(
        &[(0.16, 0.58), (0.16, 0.84), (0.84, 0.84), (0.84, 0.58)],
        0.09,
        tray_col,
    );
    let (arrow_col, shaft_y0, shaft_y1, tip_y, wing_y) = if is_import {
        (Color32::from_rgb(16, 185, 129), 0.14, 0.62, 0.68, 0.46)
    } else {
        (Color32::from_rgb(59, 130, 246), 0.64, 0.18, 0.12, 0.34)
    };
    c.line(0.50, shaft_y0, 0.50, shaft_y1, 0.095, arrow_col);
    c.poly(
        &[(0.30, wing_y), (0.70, wing_y), (0.50, tip_y)],
        arrow_col,
        Stroke::NONE,
    );
}

fn paint_books(c: &IconCtx<'_>) {
    // Three colorful notebooks side by side
    c.painter.rect_filled(
        c.r(0.12, 0.16, 0.34, 0.86),
        c.cr(0.06),
        Color32::from_rgb(99, 102, 241),
    );
    c.painter.rect_filled(
        c.r(0.38, 0.12, 0.60, 0.86),
        c.cr(0.06),
        Color32::from_rgb(16, 185, 129),
    );
    c.painter.rect_filled(
        c.r(0.64, 0.20, 0.86, 0.86),
        c.cr(0.06),
        Color32::from_rgb(245, 158, 11),
    );
    // Crisp spine stripes
    c.line(0.18, 0.28, 0.28, 0.28, 0.045, Color32::WHITE);
    c.line(0.44, 0.24, 0.54, 0.24, 0.045, Color32::WHITE);
    c.line(0.70, 0.32, 0.80, 0.32, 0.045, Color32::WHITE);
}

fn paint_zip_box(c: &IconCtx<'_>) {
    c.painter.rect(
        c.r(0.14, 0.16, 0.86, 0.86),
        c.cr(0.12),
        Color32::from_rgb(245, 158, 11),
        Stroke::new(c.s(0.04), Color32::from_rgb(217, 119, 6)),
        StrokeKind::Inside,
    );
    // Top lid seam
    c.line(0.16, 0.36, 0.84, 0.36, 0.045, Color32::from_rgb(180, 83, 9));
    // Center zipper/tape strip
    c.painter.rect_filled(
        c.r(0.43, 0.16, 0.57, 0.64),
        c.cr(0.03),
        Color32::from_rgb(254, 243, 199),
    );
    c.painter.rect_filled(
        c.r(0.45, 0.44, 0.55, 0.58),
        c.cr(0.02),
        Color32::from_rgb(180, 83, 9),
    );
}

fn paint_refresh(c: &IconCtx<'_>) {
    let blue = Color32::from_rgb(56, 189, 248);
    let teal = Color32::from_rgb(16, 185, 129);
    let w = c.s(0.09);

    let top_arc = c.arc_points(0.50, 0.50, 0.30, -155.0, -25.0, 14);
    c.painter
        .add(Shape::line(top_arc, PathStroke::new(w, blue)));
    c.poly(
        &[(0.74, 0.18), (0.86, 0.38), (0.64, 0.38)],
        blue,
        Stroke::NONE,
    );

    let bot_arc = c.arc_points(0.50, 0.50, 0.30, 25.0, 155.0, 14);
    c.painter
        .add(Shape::line(bot_arc, PathStroke::new(w, teal)));
    c.poly(
        &[(0.26, 0.82), (0.14, 0.62), (0.36, 0.62)],
        teal,
        Stroke::NONE,
    );
}

fn paint_gear(c: &IconCtx<'_>) {
    let steel = Color32::from_rgb(148, 163, 184);
    let accent = Color32::from_rgb(56, 189, 248);
    for i in 0..8 {
        let a = (i as f32) * (TAU / 8.0);
        let x0 = 0.50 + 0.24 * a.cos();
        let y0 = 0.50 + 0.24 * a.sin();
        let x1 = 0.50 + 0.39 * a.cos();
        let y1 = 0.50 + 0.39 * a.sin();
        c.line(x0, y0, x1, y1, 0.11, steel);
    }
    c.painter.circle(
        c.p(0.50, 0.50),
        c.s(0.24),
        Color32::from_rgb(71, 85, 105),
        Stroke::new(c.s(0.07), steel),
    );
    c.painter.circle_filled(c.p(0.50, 0.50), c.s(0.11), accent);
}

fn paint_overview_folder(c: &IconCtx<'_>) {
    // Colored index cards peeking out
    c.painter.rect_filled(
        c.r(0.20, 0.14, 0.78, 0.45),
        c.cr(0.06),
        Color32::from_rgb(99, 102, 241),
    );
    c.painter.rect_filled(
        c.r(0.16, 0.24, 0.84, 0.52),
        c.cr(0.06),
        Color32::from_rgb(56, 189, 248),
    );
    // Front folder body
    c.painter.rect(
        c.r(0.12, 0.36, 0.88, 0.86),
        c.cr(0.10),
        Color32::from_rgb(245, 158, 11),
        Stroke::new(c.s(0.04), Color32::from_rgb(217, 119, 6)),
        StrokeKind::Inside,
    );
}

fn paint_clear(c: &IconCtx<'_>, color: Color32) {
    c.line(0.26, 0.26, 0.74, 0.74, 0.11, color);
    c.line(0.74, 0.26, 0.26, 0.74, 0.11, color);
}

fn paint_chevron(c: &IconCtx<'_>, left: bool, color: Color32) {
    if left {
        c.polyline(&[(0.62, 0.22), (0.34, 0.50), (0.62, 0.78)], 0.11, color);
    } else {
        c.polyline(&[(0.38, 0.22), (0.66, 0.50), (0.38, 0.78)], 0.11, color);
    }
}

fn paint_sort(c: &IconCtx<'_>, desc: bool) {
    let bar_col = Color32::from_rgb(148, 163, 184);
    let arrow_col = Color32::from_rgb(99, 102, 241);
    c.line(0.16, 0.28, 0.52, 0.28, 0.08, bar_col);
    c.line(0.16, 0.50, 0.42, 0.50, 0.08, bar_col);
    c.line(0.16, 0.72, 0.32, 0.72, 0.08, bar_col);

    if desc {
        c.line(0.72, 0.20, 0.72, 0.74, 0.09, arrow_col);
        c.poly(
            &[(0.56, 0.62), (0.88, 0.62), (0.72, 0.84)],
            arrow_col,
            Stroke::NONE,
        );
    } else {
        c.line(0.72, 0.26, 0.72, 0.80, 0.09, arrow_col);
        c.poly(
            &[(0.56, 0.38), (0.88, 0.38), (0.72, 0.16)],
            arrow_col,
            Stroke::NONE,
        );
    }
}

fn paint_clock(c: &IconCtx<'_>) {
    c.painter.circle(
        c.p(0.50, 0.50),
        c.s(0.38),
        Color32::from_rgb(224, 242, 254),
        Stroke::new(c.s(0.08), Color32::from_rgb(14, 165, 233)),
    );
    c.polyline(
        &[(0.50, 0.28), (0.50, 0.52), (0.66, 0.60)],
        0.075,
        Color32::from_rgb(30, 41, 59),
    );
}

fn paint_floppy(c: &IconCtx<'_>) {
    // Blue diskette body
    c.painter.rect(
        c.r(0.14, 0.14, 0.86, 0.86),
        c.cr(0.10),
        Color32::from_rgb(59, 130, 246),
        Stroke::new(c.s(0.04), Color32::from_rgb(37, 99, 235)),
        StrokeKind::Inside,
    );
    // Silver top shutter
    c.painter.rect_filled(
        c.r(0.28, 0.14, 0.66, 0.40),
        c.cr(0.04),
        Color32::from_rgb(226, 232, 240),
    );
    c.painter.rect_filled(
        c.r(0.50, 0.19, 0.60, 0.35),
        c.cr(0.02),
        Color32::from_rgb(59, 130, 246),
    );
    // Crisp white label area
    c.painter
        .rect_filled(c.r(0.24, 0.54, 0.76, 0.82), c.cr(0.05), Color32::WHITE);
    c.line(
        0.32,
        0.64,
        0.68,
        0.64,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.32,
        0.74,
        0.58,
        0.74,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
}

fn paint_pencil(c: &IconCtx<'_>) {
    // Amber pencil body
    c.poly(
        &[(0.24, 0.64), (0.66, 0.22), (0.78, 0.34), (0.36, 0.76)],
        Color32::from_rgb(245, 158, 11),
        Stroke::NONE,
    );
    // Rose eraser
    c.poly(
        &[(0.64, 0.24), (0.74, 0.14), (0.86, 0.26), (0.76, 0.36)],
        Color32::from_rgb(244, 63, 94),
        Stroke::NONE,
    );
    // Tip
    c.poly(
        &[(0.24, 0.64), (0.36, 0.76), (0.16, 0.84)],
        Color32::from_rgb(254, 240, 138),
        Stroke::NONE,
    );
    c.poly(
        &[(0.19, 0.76), (0.24, 0.81), (0.15, 0.85)],
        Color32::from_rgb(51, 65, 85),
        Stroke::NONE,
    );
}

fn paint_copy(c: &IconCtx<'_>) {
    // Back sheet
    c.painter.rect(
        c.r(0.32, 0.14, 0.84, 0.70),
        c.cr(0.08),
        Color32::from_rgb(148, 163, 184),
        Stroke::new(c.s(0.04), Color32::from_rgb(100, 116, 139)),
        StrokeKind::Inside,
    );
    // Front bright sky-blue sheet
    c.painter.rect(
        c.r(0.16, 0.30, 0.68, 0.86),
        c.cr(0.08),
        Color32::from_rgb(56, 189, 248),
        Stroke::new(c.s(0.04), Color32::from_rgb(2, 132, 199)),
        StrokeKind::Inside,
    );
    c.line(0.28, 0.48, 0.56, 0.48, 0.055, Color32::WHITE);
    c.line(0.28, 0.62, 0.56, 0.62, 0.055, Color32::WHITE);
}

fn paint_paste(c: &IconCtx<'_>) {
    // Clipboard board
    c.painter.rect(
        c.r(0.20, 0.16, 0.80, 0.88),
        c.cr(0.08),
        Color32::from_rgb(148, 163, 184),
        Stroke::new(c.s(0.04), Color32::from_rgb(100, 116, 139)),
        StrokeKind::Inside,
    );
    // Paper inside
    c.painter
        .rect_filled(c.r(0.28, 0.28, 0.72, 0.80), c.cr(0.04), Color32::WHITE);
    c.line(
        0.34,
        0.44,
        0.62,
        0.44,
        0.05,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.34,
        0.58,
        0.58,
        0.58,
        0.05,
        Color32::from_rgb(148, 163, 184),
    );
    // Clip on top
    c.painter.rect_filled(
        c.r(0.40, 0.10, 0.60, 0.22),
        c.cr(0.05),
        Color32::from_rgb(71, 85, 105),
    );
    // Down arrow (paste into)
    c.line(0.50, 0.62, 0.50, 0.84, 0.07, Color32::from_rgb(34, 197, 94));
    c.poly(
        &[(0.42, 0.74), (0.58, 0.74), (0.50, 0.86)],
        Color32::from_rgb(34, 197, 94),
        Stroke::NONE,
    );
}

fn paint_paperclip(c: &IconCtx<'_>) {
    let col = Color32::from_rgb(100, 116, 139);
    c.polyline(
        &[
            (0.30, 0.50),
            (0.30, 0.26),
            (0.62, 0.20),
            (0.70, 0.50),
            (0.70, 0.74),
            (0.44, 0.80),
            (0.36, 0.56),
            (0.36, 0.34),
        ],
        0.075,
        col,
    );
}

fn paint_document(c: &IconCtx<'_>) {
    // Sheet with folded corner
    c.painter.rect(
        c.r(0.22, 0.12, 0.78, 0.88),
        c.cr(0.06),
        Color32::WHITE,
        Stroke::new(c.s(0.045), Color32::from_rgb(148, 163, 184)),
        StrokeKind::Inside,
    );
    c.poly(
        &[(0.60, 0.12), (0.78, 0.30), (0.60, 0.30)],
        Color32::from_rgb(148, 163, 184),
        Stroke::NONE,
    );
    c.line(
        0.32,
        0.46,
        0.68,
        0.46,
        0.05,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.32,
        0.58,
        0.68,
        0.58,
        0.05,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.32,
        0.70,
        0.52,
        0.70,
        0.05,
        Color32::from_rgb(148, 163, 184),
    );
}

fn paint_picture(c: &IconCtx<'_>) {
    // Frame
    c.painter.rect(
        c.r(0.14, 0.20, 0.86, 0.80),
        c.cr(0.07),
        Color32::WHITE,
        Stroke::new(c.s(0.05), Color32::from_rgb(59, 130, 246)),
        StrokeKind::Inside,
    );
    // Sky area + sun
    c.painter.rect_filled(
        c.r(0.18, 0.24, 0.82, 0.76),
        c.cr(0.04),
        Color32::from_rgb(186, 230, 253),
    );
    c.painter
        .circle_filled(c.p(0.34, 0.38), c.s(0.07), Color32::from_rgb(251, 191, 36));
    // Mountains
    c.poly(
        &[
            (0.18, 0.76),
            (0.40, 0.46),
            (0.56, 0.70),
            (0.66, 0.58),
            (0.82, 0.76),
        ],
        Color32::from_rgb(34, 197, 94),
        Stroke::NONE,
    );
}

fn paint_open_external(c: &IconCtx<'_>) {
    let col = Color32::from_rgb(59, 130, 246);
    // Box with open top-right corner
    c.polyline(
        &[
            (0.62, 0.18),
            (0.20, 0.18),
            (0.20, 0.82),
            (0.82, 0.82),
            (0.82, 0.40),
        ],
        0.07,
        col,
    );
    // Diagonal arrow
    c.line(0.46, 0.56, 0.78, 0.24, 0.07, col);
    c.line(0.60, 0.24, 0.78, 0.24, 0.06, col);
    c.line(0.78, 0.24, 0.78, 0.42, 0.06, col);
}

fn paint_trash(c: &IconCtx<'_>, color: Color32) {
    // Handle & lid
    c.line(0.38, 0.18, 0.62, 0.18, 0.065, color);
    c.line(0.18, 0.27, 0.82, 0.27, 0.08, color);
    // Bucket trapezoid
    c.poly(
        &[(0.24, 0.32), (0.76, 0.32), (0.70, 0.86), (0.30, 0.86)],
        color,
        Stroke::NONE,
    );
    // Vertical cutout ribs
    let rib = Color32::from_rgba_unmultiplied(255, 255, 255, 210);
    c.line(0.41, 0.43, 0.43, 0.75, 0.05, rib);
    c.line(0.59, 0.43, 0.57, 0.75, 0.05, rib);
}

fn paint_folder_open(c: &IconCtx<'_>) {
    // Back tab
    c.painter.rect_filled(
        c.r(0.14, 0.20, 0.48, 0.40),
        c.cr(0.06),
        Color32::from_rgb(217, 119, 6),
    );
    c.painter.rect_filled(
        c.r(0.14, 0.28, 0.82, 0.80),
        c.cr(0.08),
        Color32::from_rgb(217, 119, 6),
    );
    // Front tilted open flap
    c.poly(
        &[(0.14, 0.82), (0.24, 0.46), (0.90, 0.46), (0.80, 0.82)],
        Color32::from_rgb(251, 191, 36),
        Stroke::NONE,
    );
}

fn paint_plus_badge(c: &IconCtx<'_>) {
    c.painter
        .circle_filled(c.p(0.50, 0.50), c.s(0.40), Color32::from_rgb(16, 185, 129));
    c.line(0.30, 0.50, 0.70, 0.50, 0.10, Color32::WHITE);
    c.line(0.50, 0.30, 0.50, 0.70, 0.10, Color32::WHITE);
}

fn paint_check(c: &IconCtx<'_>, color: Color32) {
    c.polyline(&[(0.22, 0.54), (0.42, 0.72), (0.78, 0.30)], 0.11, color);
}

fn paint_database(c: &IconCtx<'_>) {
    let body = Color32::from_rgb(14, 165, 233);
    let top = Color32::from_rgb(125, 211, 252);
    let seam = Color32::from_rgb(224, 242, 254);

    c.painter
        .rect_filled(c.r(0.20, 0.24, 0.80, 0.80), c.cr(0.12), body);
    c.painter
        .rect_filled(c.r(0.20, 0.16, 0.80, 0.34), c.cr(0.12), top);
    c.line(0.22, 0.48, 0.78, 0.48, 0.05, seam);
    c.line(0.22, 0.65, 0.78, 0.65, 0.05, seam);
}

fn paint_user(c: &IconCtx<'_>) {
    let col = Color32::from_rgb(99, 102, 241);
    c.painter.circle_filled(c.p(0.50, 0.34), c.s(0.17), col);
    c.painter
        .rect_filled(c.r(0.22, 0.56, 0.78, 0.86), c.cr(0.22), col);
}

/// Fragezeichen-Kreis für die Hilfe.
fn paint_help(c: &IconCtx<'_>) {
    let col = Color32::from_rgb(99, 102, 241);
    c.painter.circle_filled(c.p(0.50, 0.50), c.s(0.36), col);
    c.painter.text(
        c.p(0.50, 0.48),
        Align2::CENTER_CENTER,
        "?",
        FontId::proportional(c.s(0.58)),
        Color32::WHITE,
    );
}

fn paint_book(c: &IconCtx<'_>) {
    let page = Color32::from_rgb(248, 250, 252);
    let stroke = Stroke::new(c.s(0.055), Color32::from_rgb(148, 163, 184));
    // Offenes Buch: zwei Seiten mit Mittelfalz
    c.painter.rect(
        c.r(0.08, 0.20, 0.42, 0.78),
        c.cr(0.04),
        page,
        stroke,
        StrokeKind::Inside,
    );
    c.painter.rect(
        c.r(0.58, 0.20, 0.92, 0.78),
        c.cr(0.04),
        page,
        stroke,
        StrokeKind::Inside,
    );
    c.line(
        0.50,
        0.14,
        0.50,
        0.86,
        0.07,
        Color32::from_rgb(59, 130, 246),
    );
    // Textzeilen
    c.line(
        0.14,
        0.34,
        0.36,
        0.34,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.14,
        0.48,
        0.36,
        0.48,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.14,
        0.62,
        0.32,
        0.62,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.64,
        0.34,
        0.86,
        0.34,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.64,
        0.48,
        0.86,
        0.48,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
    c.line(
        0.64,
        0.62,
        0.82,
        0.62,
        0.045,
        Color32::from_rgb(148, 163, 184),
    );
}
