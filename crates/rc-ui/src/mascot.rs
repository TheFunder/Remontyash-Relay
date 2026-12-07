//! Animated transparent mascot overlay (Rem sitting on the main Frosted Glass panel).
//! Author: TheFunder (MIT).

use std::path::PathBuf;

use egui::{Color32, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};

const MASCOT_FPS: f32 = 10.0;

pub struct MascotPlayer {
    frames: Vec<TextureHandle>,
    aspect: f32,
    loaded: bool,
}

impl Default for MascotPlayer {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            aspect: 127.0 / 220.0,
            loaded: false,
        }
    }
}

fn find_mascot_dir() -> Option<PathBuf> {
    let candidates = [
        rc_core::paths::exe_dir().join("assets").join("mascot"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("mascot"),
        PathBuf::from("assets").join("mascot"),
    ];
    candidates.into_iter().find(|p| p.is_dir())
}

impl MascotPlayer {
    pub fn ensure_loaded(&mut self, ctx: &Context) {
        if self.loaded {
            return;
        }
        self.loaded = true;

        let Some(dir) = find_mascot_dir() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };

        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            })
            .collect();
        files.sort();

        for (idx, path) in files.iter().enumerate() {
            let Ok(img) = image::open(path) else {
                continue;
            };
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            if w == 0 || h == 0 {
                continue;
            }
            if self.frames.is_empty() {
                self.aspect = w as f32 / h as f32;
            }
            let c_img = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                rgba.as_raw(),
            );
            let tex = ctx.load_texture(
                format!("rc-mascot-frame-{idx}"),
                c_img,
                TextureOptions::LINEAR,
            );
            self.frames.push(tex);
        }
    }

    pub fn has_frames(&self) -> bool {
        !self.frames.is_empty()
    }

    /// Renders Rem compactly perched directly on the main Frosted Glass panel's upper-left edge
    /// using the supplied ScrollArea painter so she scrolls cleanly with the card and never overlaps UI controls.
    pub fn paint_sitting_on_panel(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        card_top_left: Pos2,
    ) {
        self.ensure_loaded(ctx);

        let h = 92.0_f32;
        let w = (h * self.aspect).max(48.0);
        // Seated skirt (~74% down sprite) rests flush on card_top_left.y; feet dangle cleanly over left padding.
        let top_left = pos2(card_top_left.x - 1.0, card_top_left.y - h * 0.74);
        let rect = Rect::from_min_size(top_left, vec2(w, h));

        if self.frames.is_empty() {
            painter.circle_filled(
                rect.center(),
                18.0,
                Color32::from_rgba_unmultiplied(16, 185, 129, 45),
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "❄",
                crate::theme::font_body_sb(16.0),
                Color32::from_rgba_unmultiplied(235, 245, 255, 180),
            );
            return;
        }

        let t = ctx.input(|i| i.time) as f32;
        let idx = ((t * MASCOT_FPS) as usize) % self.frames.len();
        let tex = &self.frames[idx];
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    }
}
