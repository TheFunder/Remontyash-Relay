use std::sync::OnceLock;

use egui::{
    Color32, ColorImage, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke,
    TextureHandle, TextureOptions, pos2, vec2,
};
use egui::epaint::Vertex;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Servers,
    Zapret,
    Traffic,
    Logs,
    Updates,
    Settings,
    Bell,
    Sun,
    Moon,
    ChevronDown,
    ChevronRight,
    Search,
    Star,
    StarFilled,
    Restart,
    ArrowUpDown,
    ArrowDown,
    ArrowUp,
    Sliders,
    Gauge,
    Gear,
    Minimize,
    Maximize,
    Close,
    Refresh,
    Plus,
    Trash,
    Power,
}

/// Loads the embedded 64x64 `Remontyash Relay` brand icon as an egui texture.
pub fn brand_logo_texture(ctx: &Context) -> egui::TextureId {
    static TEX: OnceLock<TextureHandle> = OnceLock::new();
    TEX.get_or_init(|| {
        let bytes = include_bytes!("../../../assets/icon_64.png");
        let img = image::load_from_memory(bytes)
            .map(|d| d.to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::new(64, 64));
        let size = [img.width() as usize, img.height() as usize];
        let cimg = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        ctx.load_texture("rc-brand-logo", cimg, TextureOptions::LINEAR)
    })
    .id()
}

/// Renders unified rounded `1.8px` geometric vector icons with zero text emoji or arrows.
pub fn paint_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    paint_icon_with_width(painter, rect, kind, color, 1.8_f32);
}

pub fn paint_icon_with_width(
    painter: &Painter,
    rect: Rect,
    kind: IconKind,
    color: Color32,
    width: f32,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;
    let s = Stroke::new(width, color);
    let p = |dx: f32, dy: f32| pos2(c.x + dx * r, c.y + dy * r);

    match kind {
        IconKind::Home => {
            painter.add(Shape::line(
                vec![p(-0.90, -0.05), p(0.0, -0.88), p(0.90, -0.05)],
                s,
            ));
            painter.add(Shape::line(
                vec![
                    p(-0.66, 0.08),
                    p(-0.66, 0.85),
                    p(0.66, 0.85),
                    p(0.66, 0.08),
                ],
                s,
            ));
        }
        IconKind::Servers => {
            let h = r * 0.56;
            let top = Rect::from_center_size(p(0.0, -0.46), vec2(r * 1.66, h));
            let bot = Rect::from_center_size(p(0.0, 0.46), vec2(r * 1.66, h));
            painter.rect_stroke(top, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            painter.rect_stroke(bot, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            painter.circle_filled(p(-0.48, -0.46), r * 0.11, color);
            painter.circle_filled(p(-0.48, 0.46), r * 0.11, color);
        }
        IconKind::Zapret => {
            painter.add(Shape::closed_line(
                vec![
                    p(0.12, -0.94),
                    p(-0.66, 0.10),
                    p(-0.04, 0.10),
                    p(-0.14, 0.94),
                    p(0.66, -0.10),
                    p(0.04, -0.10),
                ],
                s,
            ));
        }
        IconKind::Traffic => {
            painter.line_segment([p(-0.78, 0.72), p(-0.78, 0.16)], s);
            painter.line_segment([p(-0.26, 0.72), p(-0.26, -0.34)], s);
            painter.line_segment([p(0.26, 0.72), p(0.26, -0.78)], s);
            painter.line_segment([p(0.78, 0.72), p(0.78, -0.12)], s);
        }
        IconKind::Logs => {
            painter.line_segment([p(-0.78, -0.50), p(-0.22, 0.0)], s);
            painter.line_segment([p(-0.78, 0.50), p(-0.22, 0.0)], s);
            painter.line_segment([p(0.06, 0.50), p(0.84, 0.50)], s);
            painter.line_segment([p(0.06, -0.44), p(0.84, -0.44)], s);
        }
        IconKind::Updates => {
            painter.line_segment([p(0.0, -0.80), p(0.0, 0.40)], s);
            painter.add(Shape::line(
                vec![p(-0.46, -0.05), p(0.0, 0.42), p(0.46, -0.05)],
                s,
            ));
            painter.line_segment([p(-0.76, 0.80), p(0.76, 0.80)], s);
        }
        IconKind::Settings | IconKind::Gear => {
            painter.circle_stroke(c, r * 0.36, s);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62),
                        pos2(c.x + a.cos() * r * 0.88, c.y + a.sin() * r * 0.88),
                    ],
                    s,
                );
            }
        }
        IconKind::Sliders => {
            painter.line_segment([p(-0.84, -0.48), p(0.84, -0.48)], s);
            painter.line_segment([p(-0.84, 0.0), p(0.84, 0.0)], s);
            painter.line_segment([p(-0.84, 0.48), p(0.84, 0.48)], s);
            painter.circle_filled(p(-0.30, -0.48), r * 0.21, color);
            painter.circle_filled(p(0.34, 0.0), r * 0.21, color);
            painter.circle_filled(p(-0.16, 0.48), r * 0.21, color);
        }
        IconKind::Bell => {
            painter.add(Shape::line(
                vec![
                    p(-0.56, 0.42),
                    p(-0.56, -0.14),
                    p(-0.38, -0.60),
                    p(0.0, -0.78),
                    p(0.38, -0.60),
                    p(0.56, -0.14),
                    p(0.56, 0.42),
                ],
                s,
            ));
            painter.line_segment([p(-0.76, 0.42), p(0.76, 0.42)], s);
            painter.circle_filled(p(0.0, 0.78), r * 0.14, color);
        }
        IconKind::Sun => {
            painter.circle_stroke(c, r * 0.42, s);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * r * 0.66, c.y + a.sin() * r * 0.66),
                        pos2(c.x + a.cos() * r * 0.92, c.y + a.sin() * r * 0.92),
                    ],
                    s,
                );
            }
        }
        IconKind::Moon => {
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = 0.55 + (i as f32 / 10.0) * (std::f32::consts::TAU * 0.72);
                pts.push(pos2(c.x + a.cos() * r * 0.74, c.y + a.sin() * r * 0.74));
            }
            painter.add(Shape::line(pts, s));
            painter.circle_filled(p(0.28, -0.28), r * 0.16, color);
        }
        IconKind::ChevronDown => {
            painter.add(Shape::line(
                vec![p(-0.52, -0.22), p(0.0, 0.34), p(0.52, -0.22)],
                s,
            ));
        }
        IconKind::ChevronRight => {
            painter.add(Shape::line(
                vec![p(-0.22, -0.52), p(0.34, 0.0), p(-0.22, 0.52)],
                s,
            ));
        }
        IconKind::Search => {
            painter.circle_stroke(p(-0.14, -0.14), r * 0.56, s);
            painter.line_segment([p(0.28, 0.28), p(0.80, 0.80)], s);
        }
        IconKind::Star | IconKind::StarFilled => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let rad = if i % 2 == 0 { r * 0.88 } else { r * 0.38 };
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 * std::f32::consts::PI / 5.0);
                pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            if kind == IconKind::StarFilled {
                painter.add(Shape::convex_polygon(pts.clone(), color, s));
            } else {
                painter.add(Shape::closed_line(pts, s));
            }
        }
        IconKind::Restart | IconKind::Refresh => {
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = 0.45 + (i as f32 / 12.0) * (std::f32::consts::TAU * 0.78);
                pts.push(pos2(c.x + a.cos() * r * 0.74, c.y + a.sin() * r * 0.74));
            }
            painter.add(Shape::line(pts, s));
            painter.add(Shape::line(
                vec![p(0.42, -0.62), p(0.80, -0.32), p(0.44, -0.10)],
                s,
            ));
        }
        IconKind::ArrowUpDown => {
            painter.line_segment([p(-0.36, -0.76), p(-0.36, 0.76)], s);
            painter.add(Shape::line(
                vec![p(-0.68, 0.42), p(-0.36, 0.78), p(-0.04, 0.42)],
                s,
            ));
            painter.line_segment([p(0.36, 0.76), p(0.36, -0.76)], s);
            painter.add(Shape::line(
                vec![p(0.04, -0.42), p(0.36, -0.78), p(0.68, -0.42)],
                s,
            ));
        }
        IconKind::ArrowDown => {
            painter.line_segment([p(0.0, -0.76), p(0.0, 0.72)], s);
            painter.add(Shape::line(
                vec![p(-0.46, 0.24), p(0.0, 0.74), p(0.46, 0.24)],
                s,
            ));
        }
        IconKind::ArrowUp => {
            painter.line_segment([p(0.0, 0.76), p(0.0, -0.72)], s);
            painter.add(Shape::line(
                vec![p(-0.46, -0.24), p(0.0, -0.74), p(0.46, -0.24)],
                s,
            ));
        }
        IconKind::Gauge => {
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = std::f32::consts::PI * (1.0 - i as f32 / 10.0);
                pts.push(pos2(
                    c.x + a.cos() * r * 0.82,
                    c.y + r * 0.28 - a.sin() * r * 0.82,
                ));
            }
            painter.add(Shape::line(pts, s));
            painter.line_segment([p(0.0, 0.28), p(0.44, -0.32)], s);
            painter.circle_filled(p(0.0, 0.28), r * 0.16, color);
        }
        IconKind::Minimize => {
            painter.line_segment([p(-0.56, 0.24), p(0.56, 0.24)], s);
        }
        IconKind::Maximize => {
            let b = Rect::from_center_size(c, vec2(r * 1.18, r * 1.18));
            painter.rect_stroke(b, CornerRadius::same(2), s, egui::StrokeKind::Inside);
        }
        IconKind::Close => {
            painter.line_segment([p(-0.54, -0.54), p(0.54, 0.54)], s);
            painter.line_segment([p(0.54, -0.54), p(-0.54, 0.54)], s);
        }
        IconKind::Plus => {
            painter.line_segment([p(0.0, -0.74), p(0.0, 0.74)], s);
            painter.line_segment([p(-0.74, 0.0), p(0.74, 0.0)], s);
        }
        IconKind::Trash => {
            painter.line_segment([p(-0.74, -0.50), p(0.74, -0.50)], s);
            painter.line_segment([p(-0.26, -0.80), p(0.26, -0.80)], s);
            painter.add(Shape::line(
                vec![
                    p(-0.54, -0.48),
                    p(-0.44, 0.80),
                    p(0.44, 0.80),
                    p(0.54, -0.48),
                ],
                s,
            ));
        }
        IconKind::Power => {
            painter.line_segment([p(0.0, -0.88), p(0.0, -0.10)], s);
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = std::f32::consts::FRAC_PI_2 * -0.55
                    + (i as f32 / 12.0) * (std::f32::consts::TAU - std::f32::consts::PI * 0.55);
                pts.push(pos2(
                    c.x + a.sin() * r * 0.76,
                    c.y - a.cos() * r * 0.76 + r * 0.06,
                ));
            }
            painter.add(Shape::line(pts, s));
        }
    }
}

/// Renders a crisp circular (`34x34px`) geometric vector flag for the home server banner & server lists.
pub fn paint_country_flag_circle(painter: &Painter, center: Pos2, radius: f32, code: Option<&str>) {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    match code.unwrap_or("").to_ascii_uppercase().as_str() {
        "RU" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::from_rgb(0, 57, 166));
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(213, 43, 30));
        }
        "DE" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(18, 18, 18));
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::from_rgb(221, 0, 0));
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(255, 206, 0));
        }
        "NL" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(174, 28, 40));
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(33, 70, 139));
        }
        "FR" => {
            fill_circle_vband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(0, 85, 164));
            fill_circle_vband(painter, center, radius, 0.33, 0.67, Color32::WHITE);
            fill_circle_vband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(239, 65, 53));
        }
        "EE" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(0, 114, 206));
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::from_rgb(20, 20, 22));
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::WHITE);
        }
        "LV" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.40, Color32::from_rgb(158, 48, 57));
            fill_circle_hband(painter, center, radius, 0.40, 0.60, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.60, 1.0, Color32::from_rgb(158, 48, 57));
        }
        "LT" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(253, 185, 19));
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::from_rgb(0, 106, 68));
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(193, 39, 45));
        }
        "AT" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.34, Color32::from_rgb(237, 41, 57));
            fill_circle_hband(painter, center, radius, 0.33, 0.67, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.66, 1.0, Color32::from_rgb(237, 41, 57));
        }
        "UA" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.50, Color32::from_rgb(0, 87, 183));
            fill_circle_hband(painter, center, radius, 0.50, 1.0, Color32::from_rgb(255, 215, 0));
        }
        "PL" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.50, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.50, 1.0, Color32::from_rgb(220, 20, 60));
        }
        "FI" => {
            painter.circle_filled(center, radius, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.38, 0.62, Color32::from_rgb(0, 53, 128));
            fill_circle_vband(painter, center, radius, 0.30, 0.48, Color32::from_rgb(0, 53, 128));
        }
        "SE" => {
            painter.circle_filled(center, radius, Color32::from_rgb(0, 106, 167));
            fill_circle_hband(painter, center, radius, 0.38, 0.62, Color32::from_rgb(254, 204, 2));
            fill_circle_vband(painter, center, radius, 0.30, 0.48, Color32::from_rgb(254, 204, 2));
        }
        "CH" => {
            painter.circle_filled(center, radius, Color32::from_rgb(213, 43, 30));
            painter.rect_filled(
                Rect::from_center_size(center, vec2(radius * 1.10, radius * 0.36)),
                CornerRadius::ZERO,
                Color32::WHITE,
            );
            painter.rect_filled(
                Rect::from_center_size(center, vec2(radius * 0.36, radius * 1.10)),
                CornerRadius::ZERO,
                Color32::WHITE,
            );
        }
        "US" => {
            for i in 0..7 {
                let c = if i % 2 == 0 {
                    Color32::from_rgb(178, 34, 52)
                } else {
                    Color32::WHITE
                };
                fill_circle_hband(painter, center, radius, i as f32 / 7.0, (i + 1) as f32 / 7.0, c);
            }
            fill_circle_quadrant(painter, center, radius, Color32::from_rgb(60, 59, 110));
        }
        "GB" => {
            painter.circle_filled(center, radius, Color32::from_rgb(1, 33, 105));
            fill_circle_hband(painter, center, radius, 0.36, 0.64, Color32::WHITE);
            fill_circle_vband(painter, center, radius, 0.36, 0.64, Color32::WHITE);
            fill_circle_hband(painter, center, radius, 0.42, 0.58, Color32::from_rgb(200, 16, 46));
            fill_circle_vband(painter, center, radius, 0.42, 0.58, Color32::from_rgb(200, 16, 46));
        }
        "TR" => {
            painter.circle_filled(center, radius, Color32::from_rgb(227, 10, 23));
            let m = pos2(center.x - radius * 0.14, center.y);
            painter.circle_filled(m, radius * 0.46, Color32::WHITE);
            painter.circle_filled(
                pos2(m.x + radius * 0.12, center.y),
                radius * 0.36,
                Color32::from_rgb(227, 10, 23),
            );
        }
        "JP" => {
            painter.circle_filled(center, radius, Color32::WHITE);
            painter.circle_filled(center, radius * 0.50, Color32::from_rgb(188, 0, 45));
        }
        "SG" => {
            fill_circle_hband(painter, center, radius, 0.0, 0.50, Color32::from_rgb(239, 51, 64));
            fill_circle_hband(painter, center, radius, 0.50, 1.0, Color32::WHITE);
        }
        "CA" => {
            fill_circle_vband(painter, center, radius, 0.0, 0.26, Color32::from_rgb(255, 0, 0));
            fill_circle_vband(painter, center, radius, 0.26, 0.74, Color32::WHITE);
            fill_circle_vband(painter, center, radius, 0.74, 1.0, Color32::from_rgb(255, 0, 0));
            painter.circle_filled(center, radius * 0.24, Color32::from_rgb(255, 0, 0));
        }
        "KZ" => {
            painter.circle_filled(center, radius, Color32::from_rgb(0, 175, 202));
            painter.circle_filled(center, radius * 0.36, Color32::from_rgb(254, 197, 12));
        }
        _ => {
            painter.circle_filled(center, radius, Color32::from_rgb(38, 46, 62));
            let s = Stroke::new(1.5_f32, Color32::from_rgb(156, 163, 175));
            painter.circle_stroke(center, radius * 0.62, s);
            painter.line_segment(
                [pos2(center.x - radius * 0.58, center.y), pos2(center.x + radius * 0.58, center.y)],
                s,
            );
            let _ = rect;
        }
    }
}

fn fill_circle_hband(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    y0_frac: f32,
    y1_frac: f32,
    color: Color32,
) {
    let y0 = (center.y - radius + 2.0 * radius * y0_frac).clamp(center.y - radius, center.y + radius);
    let y1 = (center.y - radius + 2.0 * radius * y1_frac).clamp(center.y - radius, center.y + radius);
    if y1 <= y0 {
        return;
    }
    const STEPS: usize = 5;
    let mut left_pts = Vec::with_capacity(STEPS + 1);
    let mut right_pts = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let y = y0 + (y1 - y0) * (i as f32 / STEPS as f32);
        let dy = y - center.y;
        let dx = (radius * radius - dy * dy).max(0.0).sqrt();
        left_pts.push(pos2(center.x - dx, y));
        right_pts.push(pos2(center.x + dx, y));
    }
    paint_strip_mesh(painter, &left_pts, &right_pts, color);
}

fn fill_circle_vband(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    x0_frac: f32,
    x1_frac: f32,
    color: Color32,
) {
    let x0 = (center.x - radius + 2.0 * radius * x0_frac).clamp(center.x - radius, center.x + radius);
    let x1 = (center.x - radius + 2.0 * radius * x1_frac).clamp(center.x - radius, center.x + radius);
    if x1 <= x0 {
        return;
    }
    const STEPS: usize = 5;
    let mut top_pts = Vec::with_capacity(STEPS + 1);
    let mut bot_pts = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let x = x0 + (x1 - x0) * (i as f32 / STEPS as f32);
        let dx = x - center.x;
        let dy = (radius * radius - dx * dx).max(0.0).sqrt();
        top_pts.push(pos2(x, center.y - dy));
        bot_pts.push(pos2(x, center.y + dy));
    }
    paint_strip_mesh(painter, &top_pts, &bot_pts, color);
}

fn fill_circle_quadrant(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let mut pts = Vec::with_capacity(7);
    pts.push(center);
    for i in 0..=5 {
        let a = std::f32::consts::PI + (i as f32 / 5.0) * std::f32::consts::FRAC_PI_2;
        pts.push(pos2(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_strip_mesh(painter: &Painter, a: &[Pos2], b: &[Pos2], color: Color32) {
    let mut mesh = Mesh::default();
    for (&pa, &pb) in a.iter().zip(b.iter()) {
        mesh.vertices.push(Vertex {
            pos: pa,
            uv: egui::epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(Vertex {
            pos: pb,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    for i in 0..a.len().saturating_sub(1) {
        let idx = (i * 2) as u32;
        mesh.add_triangle(idx, idx + 1, idx + 2);
        mesh.add_triangle(idx + 1, idx + 3, idx + 2);
    }
    painter.add(Shape::mesh(mesh));
}
