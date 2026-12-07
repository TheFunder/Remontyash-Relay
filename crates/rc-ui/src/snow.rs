//! Dynamic multi-layer snowfall, blizzard cycles & 5-hour bottom snowdrift accumulation.
//! Uses resolution-independent normalized coordinates so window resize & minimize/restore
//! never clump, shift, or burst-drop snowflakes.
//! Author: TheFunder (MIT).

use std::f32::consts::{PI, TAU};

use egui::{
    Color32, Context, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Stroke, epaint::Vertex,
    pos2,
};

const DRIFT_BINS: usize = 360;
const RENDER_SAMPLES: usize = 180;
const POOL_SIZE: usize = 220;
const MAX_DRIFT_PX: f32 = 122.0;
/// ~5 hours (18,000 s) target for full plush snowdrifts along the bottom of the window.
const TARGET_ACCUM_SECONDS: f32 = 18_000.0;
const WHITE_UV: Pos2 = Pos2::ZERO;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlakeLayer {
    Far,
    Mid,
    Near,
}

#[derive(Clone)]
struct Snowflake {
    /// Horizontal normalized position in `[0.0, 1.0)`.
    nx: f32,
    /// Vertical normalized position in `[-0.06, 1.0]`.
    ny: f32,
    layer: FlakeLayer,
    radius: f32,
    fall_speed: f32,
    sway_amp: f32,
    sway_freq: f32,
    phase: f32,
    spin: f32,
    spin_speed: f32,
    crystal: bool,
    alpha: u8,
    drift_weight: f32,
}

pub struct SnowSystem {
    flakes: Vec<Snowflake>,
    drifts: Vec<f32>,
    elapsed: f64,
    rng_state: u64,
    storm_intensity: f32,
    wind_vx: f32,
}

impl Default for SnowSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl SnowSystem {
    pub fn new() -> Self {
        let mut sys = Self {
            flakes: Vec::with_capacity(POOL_SIZE),
            drifts: vec![0.0; DRIFT_BINS],
            elapsed: 0.0,
            rng_state: 0x5EED_F00D_2026_1207,
            storm_intensity: 0.15,
            wind_vx: 8.0,
        };
        for i in 0..POOL_SIZE {
            let layer = if i < 95 {
                FlakeLayer::Far
            } else if i < 175 {
                FlakeLayer::Mid
            } else {
                FlakeLayer::Near
            };
            let mut f = sys.spawn_flake(layer, 700.0);
            f.nx = sys.next_f32();
            f.ny = sys.next_f32();
            sys.flakes.push(f);
        }
        sys
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x >> 32) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    fn spawn_flake(&mut self, layer: FlakeLayer, ref_h: f32) -> Snowflake {
        let r_rand = self.next_f32();
        let s_rand = self.next_f32();
        let crystal_roll = self.next_f32();
        let (radius, fall_speed, sway_amp, sway_freq, alpha, drift_weight, crystal) = match layer {
            FlakeLayer::Far => (
                0.95 + r_rand * 0.90,
                19.0 + s_rand * 15.0,
                4.5 + self.next_f32() * 6.5,
                0.65 + self.next_f32() * 0.55,
                55 + (self.next_f32() * 52.0) as u8,
                0.35,
                false,
            ),
            FlakeLayer::Mid => (
                1.85 + r_rand * 1.35,
                36.0 + s_rand * 26.0,
                9.5 + self.next_f32() * 11.5,
                0.85 + self.next_f32() * 0.75,
                115 + (self.next_f32() * 68.0) as u8,
                0.75,
                false,
            ),
            FlakeLayer::Near => {
                let is_crystal = crystal_roll > 0.42;
                (
                    if is_crystal {
                        3.6 + r_rand * 2.4
                    } else {
                        2.9 + r_rand * 1.9
                    },
                    60.0 + s_rand * 44.0,
                    14.0 + self.next_f32() * 15.0,
                    1.05 + self.next_f32() * 0.85,
                    158 + (self.next_f32() * 76.0) as u8,
                    1.15,
                    is_crystal,
                )
            }
        };
        let spin_dir = if self.next_f32() >= 0.5 { 1.0 } else { -1.0 };
        Snowflake {
            nx: self.next_f32(),
            ny: -(radius / ref_h.max(640.0)) - self.next_f32() * 0.035,
            layer,
            radius,
            fall_speed,
            sway_amp,
            sway_freq,
            phase: self.next_f32() * TAU,
            spin: self.next_f32() * TAU,
            spin_speed: spin_dir * (0.45 + self.next_f32() * 0.95),
            crystal,
            alpha,
            drift_weight,
        }
    }

    pub fn clear_drifts(&mut self) {
        self.drifts.fill(0.0);
    }

    pub fn max_drift_height(&self) -> f32 {
        self.drifts.iter().copied().fold(0.0_f32, f32::max)
    }

    pub fn storm_intensity(&self) -> f32 {
        self.storm_intensity
    }

    /// Computes organic calm <-> blizzard weather modulation `(storm [0..1], wind_vx px/s)`.
    fn weather_at(time_s: f64) -> (f32, f32) {
        let t = time_s as f32;
        let base_wave = 0.5 + 0.5 * (t * (TAU / 116.0) - 1.1).sin();
        let mod_wave = 0.5 + 0.5 * (t * (TAU / 49.0) + 0.7).sin();
        let storm_raw = 0.65 * base_wave + 0.35 * mod_wave;
        let storm = ((storm_raw - 0.18) / 0.76).clamp(0.0, 1.0).powf(1.35);

        let calm_breeze = 12.0 * (t * (TAU / 29.0)).sin();
        let gust = 0.5 + 0.5 * (t * (TAU / 13.0) + 0.4).sin();
        let blizzard_wind = 115.0 + 135.0 * storm + 45.0 * storm * gust;
        let dir = if (t * (TAU / 240.0)).sin() >= -0.35 {
            1.0
        } else {
            -0.85
        };
        let wind_vx = calm_breeze * (1.0 - storm) + dir * blizzard_wind * storm;
        (storm, wind_vx)
    }

    pub fn update(&mut self, dt: f32, bounds: Rect, enabled: bool) {
        // Pause physics completely when disabled, minimized, hidden in tray, or abnormally collapsed
        if !enabled || !bounds.is_positive() || bounds.width() < 320.0 || bounds.height() < 240.0
        {
            return;
        }
        // Strict dt clamp prevents clump/burst waves after minimizing, sleeping, or window drags
        let dt = dt.clamp(0.0, 0.05);
        self.elapsed += dt as f64;

        let (storm, wind_vx) = Self::weather_at(self.elapsed);
        self.storm_intensity = storm;
        self.wind_vx = wind_vx;

        let active_count = (95.0 + (POOL_SIZE as f32 - 95.0) * storm).round() as usize;
        let w = bounds.width();
        let h = bounds.height();
        let ref_w = w.max(960.0);
        let ref_h = h.max(640.0);
        let max_drift = (h * 0.21).min(MAX_DRIFT_PX);
        // Calibrated so ~5 hours (18,000 s) slowly fills rolling bottom snowbanks
        let base_deposit = (MAX_DRIFT_PX / TARGET_ACCUM_SECONDS) * 2.20;

        let mut i = 0;
        while i < active_count.min(self.flakes.len()) {
            let mut landed_nx = None;
            let mut landed_w = 0.0_f32;

            {
                let f = &mut self.flakes[i];
                let layer_wind = match f.layer {
                    FlakeLayer::Far => 0.35,
                    FlakeLayer::Mid => 0.72,
                    FlakeLayer::Near => 1.15,
                };
                let speed_mul = 1.0 + storm * 0.85;
                let sway = (self.elapsed as f32 * f.sway_freq + f.phase).sin() * f.sway_amp;
                let turb = (self.elapsed as f32 * 3.1 + f.phase * 2.3).cos() * (24.0 * storm);

                let vx = wind_vx * layer_wind + sway + turb;
                let vy = f.fall_speed * speed_mul;

                f.nx = (f.nx + (vx / ref_w) * dt).rem_euclid(1.0);
                f.ny += (vy / ref_h) * dt;
                f.spin = (f.spin + f.spin_speed * (1.0 + storm * 0.6) * dt).rem_euclid(TAU);

                let bin = ((f.nx * (DRIFT_BINS - 1) as f32).round() as usize).min(DRIFT_BINS - 1);
                let dh = self.drifts[bin].min(max_drift);
                let surface_ny = 1.0 - (dh / h);

                if f.ny >= surface_ny {
                    landed_nx = Some(f.nx);
                    landed_w = f.drift_weight;
                }
            }

            if let Some(lnx) = landed_nx {
                self.deposit_snow(lnx, landed_w, base_deposit, max_drift);
                let layer = self.flakes[i].layer;
                self.flakes[i] = self.spawn_flake(layer, ref_h);
            }
            i += 1;
        }

        self.relax_drifts(dt, max_drift);
    }

    /// Deposits snow with wind-dune modulation over a smooth 9-bin Gaussian kernel.
    fn deposit_snow(&mut self, nx: f32, flake_weight: f32, base_deposit: f32, max_drift: f32) {
        let len = self.drifts.len();
        if len < 5 {
            return;
        }
        let nx = nx.clamp(0.0, 1.0);
        let center = (nx * (len - 1) as f32).round() as isize;
        let dune_shape = 0.62
            + 0.46 * (nx * TAU * 1.45 - 0.6).cos().abs()
            + 0.34 * ((nx - 0.5).abs() * 2.0).powf(1.4);
        let amount = base_deposit * (0.72 + 0.58 * self.storm_intensity) * flake_weight * dune_shape * 7.5;

        const KERNEL: [(isize, f32); 9] = [
            (-4, 0.03),
            (-3, 0.06),
            (-2, 0.11),
            (-1, 0.18),
            (0, 0.24),
            (1, 0.18),
            (2, 0.11),
            (3, 0.06),
            (4, 0.03),
        ];
        for (offset, kw) in KERNEL {
            let idx = (center + offset).clamp(0, (len - 1) as isize) as usize;
            self.drifts[idx] = (self.drifts[idx] + amount * kw).min(max_drift);
        }
    }

    /// Enforces gentle angle of repose so snowbanks remain smooth dunes without sharp spikes.
    fn relax_drifts(&mut self, dt: f32, max_drift: f32) {
        let n = self.drifts.len();
        if n < 3 {
            return;
        }
        const MAX_SLOPE_PER_BIN: f32 = 1.45;
        let blend = (dt * 4.5).min(0.45);
        for i in 0..n - 1 {
            let diff = self.drifts[i] - self.drifts[i + 1];
            if diff.abs() > MAX_SLOPE_PER_BIN {
                let excess = (diff.abs() - MAX_SLOPE_PER_BIN) * 0.48 * blend.max(0.22);
                if diff > 0.0 {
                    self.drifts[i] -= excess;
                    self.drifts[i + 1] = (self.drifts[i + 1] + excess).min(max_drift);
                } else {
                    self.drifts[i] = (self.drifts[i] + excess).min(max_drift);
                    self.drifts[i + 1] -= excess;
                }
            }
        }
    }

    fn sample_drift_at(&self, u: f32) -> f32 {
        let n = self.drifts.len();
        if n == 0 {
            return 0.0;
        }
        let pos = (u.clamp(0.0, 1.0)) * (n - 1) as f32;
        let i0 = (pos.floor() as usize).min(n - 1);
        let i1 = (i0 + 1).min(n - 1);
        let frac = pos - i0 as f32;
        self.drifts[i0] * (1.0 - frac) + self.drifts[i1] * frac
    }

    fn paint_crystal_flake(
        painter: &Painter,
        center: Pos2,
        radius: f32,
        spin: f32,
        halo_col: Color32,
        core_col: Color32,
    ) {
        painter.circle_filled(center, radius * 1.45, halo_col);
        let stroke = Stroke::new((radius * 0.24).max(1.0), core_col);
        let branch_stroke = Stroke::new((radius * 0.16).max(0.8), core_col);
        for arm in 0..3 {
            let angle = spin + (arm as f32) * (PI / 3.0);
            let dir = egui::vec2(angle.cos(), angle.sin());
            let perp = egui::vec2(-dir.y, dir.x);
            let p1 = center - dir * radius;
            let p2 = center + dir * radius;
            painter.line_segment([p1, p2], stroke);

            if radius >= 4.0 {
                // Delicate crystalline side ticks on both halves
                for sign in [-1.0_f32, 1.0_f32] {
                    let tip = center + dir * (radius * 0.58 * sign);
                    let spur = dir * (0.28 * sign) + perp * 0.26;
                    let spur2 = dir * (0.28 * sign) - perp * 0.26;
                    painter.line_segment([tip, tip + spur * radius], branch_stroke);
                    painter.line_segment([tip, tip + spur2 * radius], branch_stroke);
                }
            }
        }
        painter.circle_filled(center, (radius * 0.26).max(1.0), core_col);
    }

    pub fn paint_backdrop_snow(&self, painter: &Painter, bounds: Rect, dark_mode: bool, enabled: bool) {
        if !enabled || !bounds.is_positive() || bounds.width() < 200.0 || bounds.height() < 160.0 {
            return;
        }
        let clipped = painter.with_clip_rect(bounds);
        let active_count =
            (95.0 + (POOL_SIZE as f32 - 95.0) * self.storm_intensity).round() as usize;
        let w = bounds.width();
        let h = bounds.height();
        let base_rgb = if dark_mode {
            (234, 244, 255)
        } else {
            (255, 255, 255)
        };

        for f in self.flakes.iter().take(active_count) {
            if f.layer == FlakeLayer::Near || f.ny < -0.05 {
                continue;
            }
            let pos = pos2(bounds.left() + f.nx * w, bounds.top() + f.ny * h);
            let a = if dark_mode {
                f.alpha
            } else {
                (f.alpha as f32 * 0.85) as u8
            };
            let col = Color32::from_rgba_unmultiplied(base_rgb.0, base_rgb.1, base_rgb.2, a);
            if self.storm_intensity > 0.45 && f.layer == FlakeLayer::Mid {
                let tail = pos2(pos.x - self.wind_vx * 0.018, pos.y - f.fall_speed * 0.018);
                clipped.line_segment([tail, pos], Stroke::new(f.radius * 0.9, col));
            } else if f.layer == FlakeLayer::Mid {
                let halo = Color32::from_rgba_unmultiplied(base_rgb.0, base_rgb.1, base_rgb.2, a / 3);
                clipped.circle_filled(pos, f.radius * 1.45, halo);
                clipped.circle_filled(pos, f.radius * 0.78, col);
            } else {
                clipped.circle_filled(pos, f.radius, col);
            }
        }
    }

    pub fn paint_foreground_snow_and_drifts(
        &self,
        ctx: &Context,
        bounds: Rect,
        dark_mode: bool,
        enabled: bool,
    ) {
        if !enabled || !bounds.is_positive() || bounds.width() < 200.0 || bounds.height() < 160.0 {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(
            Order::Foreground,
            egui::Id::new("rc-snow-foreground"),
        ));
        let clipped = painter.with_clip_rect(bounds.shrink(1.0));
        let active_count =
            (95.0 + (POOL_SIZE as f32 - 95.0) * self.storm_intensity).round() as usize;
        let w = bounds.width();
        let h = bounds.height();

        // 1. Foreground soft-bokeh & crystalline 6-point star flakes
        for f in self.flakes.iter().take(active_count) {
            if f.layer != FlakeLayer::Near || f.ny < -0.05 {
                continue;
            }
            let pos = pos2(bounds.left() + f.nx * w, bounds.top() + f.ny * h);
            let halo_col = if dark_mode {
                Color32::from_rgba_unmultiplied(212, 234, 255, f.alpha / 5)
            } else {
                Color32::from_rgba_unmultiplied(245, 252, 255, f.alpha / 4)
            };
            let core_col =
                Color32::from_rgba_unmultiplied(246, 251, 255, (f.alpha as f32 * 0.80) as u8);

            if f.crystal && self.storm_intensity < 0.68 {
                Self::paint_crystal_flake(&clipped, pos, f.radius, f.spin, halo_col, core_col);
            } else {
                clipped.circle_filled(pos, f.radius * 1.55, halo_col);
                clipped.circle_filled(pos, f.radius * 0.72, core_col);
            }
            if self.storm_intensity > 0.40 {
                let tail = pos2(pos.x - self.wind_vx * 0.024, pos.y - f.fall_speed * 0.024);
                clipped.line_segment([tail, pos], Stroke::new(f.radius * 0.82, halo_col));
            }
        }

        // 2. Multi-layered sculpted bottom snowdrifts with soft glaze & frost sparkles
        let max_h = self.max_drift_height();
        if self.drifts.len() < 4 || max_h < 0.35 {
            return;
        }

        let base_y = bounds.bottom();
        let max_render_h = (h * 0.21).min(MAX_DRIFT_PX);

        let mut back_mesh = Mesh::default();
        let mut mid_mesh = Mesh::default();
        let mut front_mesh = Mesh::default();
        let mut ridge_pts = Vec::with_capacity(RENDER_SAMPLES + 1);

        let back_top = if dark_mode {
            Color32::from_rgba_unmultiplied(154, 194, 236, 95)
        } else {
            Color32::from_rgba_unmultiplied(198, 222, 248, 125)
        };
        let back_bot = if dark_mode {
            Color32::from_rgba_unmultiplied(110, 148, 196, 135)
        } else {
            Color32::from_rgba_unmultiplied(172, 204, 238, 155)
        };
        let mid_top = if dark_mode {
            Color32::from_rgba_unmultiplied(206, 228, 250, 145)
        } else {
            Color32::from_rgba_unmultiplied(228, 240, 254, 165)
        };
        let mid_bot = if dark_mode {
            Color32::from_rgba_unmultiplied(155, 188, 226, 175)
        } else {
            Color32::from_rgba_unmultiplied(202, 222, 246, 190)
        };
        let crest_white = if dark_mode {
            Color32::from_rgba_unmultiplied(244, 249, 255, 226)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 238)
        };
        let base_white = if dark_mode {
            Color32::from_rgba_unmultiplied(204, 222, 242, 210)
        } else {
            Color32::from_rgba_unmultiplied(236, 245, 255, 220)
        };

        for s in 0..=RENDER_SAMPLES {
            let u = s as f32 / RENDER_SAMPLES as f32;
            let x = bounds.left() + u * w;

            // Smooth 3-point sample so curves stay velvety even at 1680px window width
            let du = 1.0 / RENDER_SAMPLES as f32;
            let dh = (0.25 * self.sample_drift_at(u - du)
                + 0.50 * self.sample_drift_at(u)
                + 0.25 * self.sample_drift_at(u + du))
            .min(max_render_h);

            // Slight horizontal phase offset on back & mid ridges for multi-dune parallax feel
            let back_dh = (self.sample_drift_at((u + 0.045).min(1.0)) * 1.18 + 2.2)
                .min(h * 0.24);
            let mid_dh = (self.sample_drift_at((u - 0.02).max(0.0)) * 1.07 + 0.9)
                .min(h * 0.22);

            let bot = pos2(x, base_y);

            back_mesh.vertices.push(Vertex {
                pos: pos2(x, base_y - back_dh),
                uv: WHITE_UV,
                color: back_top,
            });
            back_mesh.vertices.push(Vertex {
                pos: bot,
                uv: WHITE_UV,
                color: back_bot,
            });

            mid_mesh.vertices.push(Vertex {
                pos: pos2(x, base_y - mid_dh),
                uv: WHITE_UV,
                color: mid_top,
            });
            mid_mesh.vertices.push(Vertex {
                pos: bot,
                uv: WHITE_UV,
                color: mid_bot,
            });

            let crest = pos2(x, base_y - dh);
            ridge_pts.push(crest);
            front_mesh.vertices.push(Vertex {
                pos: crest,
                uv: WHITE_UV,
                color: crest_white,
            });
            front_mesh.vertices.push(Vertex {
                pos: bot,
                uv: WHITE_UV,
                color: base_white,
            });
        }

        for i in 0..RENDER_SAMPLES {
            let v0 = (i * 2) as u32;
            let b0 = v0 + 1;
            let v1 = v0 + 2;
            let b1 = v0 + 3;
            back_mesh.indices.extend_from_slice(&[v0, b0, v1, b0, b1, v1]);
            mid_mesh.indices.extend_from_slice(&[v0, b0, v1, b0, b1, v1]);
            front_mesh.indices.extend_from_slice(&[v0, b0, v1, b0, b1, v1]);
        }

        clipped.add(Shape::mesh(back_mesh));
        clipped.add(Shape::mesh(mid_mesh));
        clipped.add(Shape::mesh(front_mesh));

        // Soft glowing rim highlight + crisp snow ridge
        clipped.add(Shape::line(
            ridge_pts.clone(),
            Stroke::new(3.6_f32, Color32::from_rgba_unmultiplied(235, 246, 255, 75)),
        ));
        clipped.add(Shape::line(
            ridge_pts.clone(),
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 235)),
        ));

        // Subtle ice-crystal sparkles gently twinkling along accumulated snowbanks
        if max_h > 3.0 {
            let t = self.elapsed as f32;
            for k in 0..20 {
                let idx = (k * (RENDER_SAMPLES / 20) + 4).min(ridge_pts.len() - 1);
                let p = ridge_pts[idx];
                let tw = (0.5 + 0.5 * (t * (1.7 + (k % 5) as f32 * 0.45) + k as f32 * 2.1).sin()).powi(5);
                if tw > 0.25 {
                    let y_off = 2.0 + ((k * 7) % 10) as f32;
                    let c = pos2(p.x, (p.y + y_off).min(base_y - 2.0));
                    let a = (tw * 195.0) as u8;
                    clipped.circle_filled(
                        c,
                        1.1 + tw * 1.2,
                        Color32::from_rgba_unmultiplied(255, 255, 255, a),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_cycles_between_calm_and_blizzard() {
        let mut min_s = 1.0_f32;
        let mut max_s = 0.0_f32;
        for sec in (0..=240).step_by(2) {
            let (s, _) = SnowSystem::weather_at(sec as f64);
            min_s = min_s.min(s);
            max_s = max_s.max(s);
        }
        assert!(min_s < 0.25, "calm phase expected < 0.25, got {min_s}");
        assert!(max_s > 0.75, "blizzard phase expected > 0.75, got {max_s}");
    }

    #[test]
    fn snowdrifts_accumulate_over_five_hours_and_clear_cleanly() {
        let mut snow = SnowSystem::new();
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1060.0, 700.0));
        // Simulate 5 hours (18,000 s) in 0.05s ticks (clamped frame dt)
        for _ in 0..(18_000 * 20) {
            snow.update(0.05, bounds, true);
        }
        let max_h = snow.max_drift_height();
        let min_h = snow.drifts.iter().copied().fold(f32::MAX, f32::min);
        assert!(
            max_h >= 40.0 && max_h <= MAX_DRIFT_PX + 0.5,
            "5h max drift should be in [40, {MAX_DRIFT_PX}], got {max_h}"
        );
        assert!(
            max_h - min_h > 4.0,
            "drifts should form wavy dunes rather than flat line (min={min_h}, max={max_h})"
        );
        snow.clear_drifts();
        assert_eq!(snow.max_drift_height(), 0.0);
    }

    #[test]
    fn resize_and_minimize_preserve_distribution_without_burst_or_clumping() {
        let mut snow = SnowSystem::new();
        let normal = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1060.0, 700.0));
        for _ in 0..400 {
            snow.update(0.03, normal, true);
        }
        let before_max_drift = snow.max_drift_height();
        let before_positions: Vec<(f32, f32)> =
            snow.flakes.iter().map(|f| (f.nx, f.ny)).collect();

        // Minimized / tray collapsed rectangles must completely pause state
        let collapsed_zero = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(0.0, 0.0));
        let collapsed_tiny = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(160.0, 28.0));
        snow.update(30.0, collapsed_zero, true);
        snow.update(30.0, collapsed_tiny, true);
        assert_eq!(snow.max_drift_height(), before_max_drift);
        for (idx, f) in snow.flakes.iter().enumerate() {
            assert_eq!((f.nx, f.ny), before_positions[idx]);
        }

        // Restoring with a huge dt spike clamps to <= 0.05s and resizing keeps full-width spread
        let wide = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1680.0, 1080.0));
        snow.update(45.0, wide, true);
        assert!(
            (snow.max_drift_height() - before_max_drift).abs() < 1.0,
            "restore after minimize must not dump snow in a burst"
        );
        let right_half_count = snow.flakes.iter().filter(|f| f.nx > 0.5).count();
        assert!(
            right_half_count > 60 && right_half_count < POOL_SIZE - 40,
            "flakes must remain evenly distributed across resized viewport, got right_half={right_half_count}"
        );
    }
}
