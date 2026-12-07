//! Dynamic multi-layer snowfall, blizzard cycles & 5-hour bottom snowdrift accumulation.
//! Author: TheFunder (MIT).

use std::f32::consts::TAU;

use egui::{
    Color32, Context, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Stroke, epaint::Vertex,
    pos2,
};

const BIN_WIDTH_PX: f32 = 3.0;
const POOL_SIZE: usize = 220;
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
    x: f32,
    y: f32,
    layer: FlakeLayer,
    radius: f32,
    fall_speed: f32,
    sway_amp: f32,
    sway_freq: f32,
    phase: f32,
    alpha: u8,
    drift_weight: f32,
}

pub struct SnowSystem {
    flakes: Vec<Snowflake>,
    drifts: Vec<f32>,
    last_width: f32,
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
            drifts: Vec::new(),
            last_width: 0.0,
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
            let mut f = sys.spawn_flake(layer, 1060.0, 700.0);
            f.x = sys.next_f32() * 1060.0;
            f.y = sys.next_f32() * 700.0;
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

    fn spawn_flake(&mut self, layer: FlakeLayer, width: f32, _height: f32) -> Snowflake {
        let r_rand = self.next_f32();
        let s_rand = self.next_f32();
        let (radius, fall_speed, sway_amp, sway_freq, alpha, drift_weight) = match layer {
            FlakeLayer::Far => (
                0.95 + r_rand * 0.95,
                20.0 + s_rand * 16.0,
                5.0 + self.next_f32() * 7.0,
                0.7 + self.next_f32() * 0.6,
                55 + (self.next_f32() * 55.0) as u8,
                0.35,
            ),
            FlakeLayer::Mid => (
                1.9 + r_rand * 1.4,
                38.0 + s_rand * 28.0,
                10.0 + self.next_f32() * 12.0,
                0.9 + self.next_f32() * 0.8,
                115 + (self.next_f32() * 70.0) as u8,
                0.75,
            ),
            FlakeLayer::Near => (
                3.3 + r_rand * 2.2,
                66.0 + s_rand * 48.0,
                15.0 + self.next_f32() * 16.0,
                1.1 + self.next_f32() * 0.9,
                160 + (self.next_f32() * 75.0) as u8,
                1.15,
            ),
        };
        Snowflake {
            x: self.next_f32() * width.max(100.0),
            y: -radius - self.next_f32() * 24.0,
            layer,
            radius,
            fall_speed,
            sway_amp,
            sway_freq,
            phase: self.next_f32() * TAU,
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
        // Overlapping long waves (116s and 49s periods) + sudden gusts (13s)
        let base_wave = 0.5 + 0.5 * (t * (TAU / 116.0) - 1.1).sin();
        let mod_wave = 0.5 + 0.5 * (t * (TAU / 49.0) + 0.7).sin();
        let storm_raw = 0.65 * base_wave + 0.35 * mod_wave;
        // Shape curve so calm snowfall lingers (~55%) and sharp blizzards surge vividly
        let storm = ((storm_raw - 0.18) / 0.76).clamp(0.0, 1.0).powf(1.35);

        let calm_breeze = 12.0 * (t * (TAU / 29.0)).sin();
        let gust = 0.5 + 0.5 * (t * (TAU / 13.0) + 0.4).sin();
        let blizzard_wind = 115.0 + 135.0 * storm + 45.0 * storm * gust;
        // Slow wind direction shift on long cycle
        let dir = if (t * (TAU / 240.0)).sin() >= -0.35 {
            1.0
        } else {
            -0.85
        };
        let wind_vx = calm_breeze * (1.0 - storm) + dir * blizzard_wind * storm;
        (storm, wind_vx)
    }

    fn ensure_bins(&mut self, width: f32) {
        let count = ((width / BIN_WIDTH_PX).ceil() as usize + 2).max(16);
        if self.drifts.len() == count {
            return;
        }
        if self.drifts.is_empty() {
            self.drifts = vec![0.0; count];
            self.last_width = width;
            return;
        }
        // Resample existing snowdrifts smoothly when window is resized
        let old = std::mem::take(&mut self.drifts);
        let old_len = old.len();
        let mut next = Vec::with_capacity(count);
        for i in 0..count {
            let pos = if count > 1 {
                (i as f32 / (count - 1) as f32) * (old_len - 1) as f32
            } else {
                0.0
            };
            let lo = (pos.floor() as usize).min(old_len - 1);
            let hi = (lo + 1).min(old_len - 1);
            let frac = pos - lo as f32;
            next.push(old[lo] * (1.0 - frac) + old[hi] * frac);
        }
        self.drifts = next;
        self.last_width = width;
    }

    pub fn update(&mut self, dt: f32, bounds: Rect, enabled: bool) {
        if !enabled || !bounds.is_positive() {
            return;
        }
        let dt = dt.clamp(0.0, 0.25);
        self.elapsed += dt as f64;
        self.ensure_bins(bounds.width());

        let (storm, wind_vx) = Self::weather_at(self.elapsed);
        self.storm_intensity = storm;
        self.wind_vx = wind_vx;

        let active_count = (95.0 + (POOL_SIZE as f32 - 95.0) * storm).round() as usize;
        let w = bounds.width();
        let h = bounds.height();
        let max_drift = (h * 0.22).min(126.0);
        // Scale deposit so ~5h reaches near max_drift (~95-115px) across rolling dunes
        let base_deposit = (max_drift / TARGET_ACCUM_SECONDS) * 2.15;

        let mut i = 0;
        while i < active_count.min(self.flakes.len()) {
            let mut landed_x = None;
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
                let turb = (self.elapsed as f32 * 3.1 + f.phase * 2.3).cos() * (26.0 * storm);

                f.x += (wind_vx * layer_wind + sway + turb) * dt;
                f.y += f.fall_speed * speed_mul * dt;

                // Horizontal wrap around window edges seamlessly
                if f.x < -12.0 {
                    f.x += w + 24.0;
                } else if f.x > w + 12.0 {
                    f.x -= w + 24.0;
                }

                // Landing surface height at flake x
                let bin = ((f.x.clamp(0.0, w)) / BIN_WIDTH_PX).round() as usize;
                let surface_y = if let Some(&dh) = self.drifts.get(bin) {
                    h - dh
                } else {
                    h
                };

                if f.y >= surface_y {
                    landed_x = Some(f.x);
                    landed_w = f.drift_weight;
                }
            }

            if let Some(lx) = landed_x {
                self.deposit_snow(lx, landed_w, base_deposit, max_drift, w);
                let layer = self.flakes[i].layer;
                self.flakes[i] = self.spawn_flake(layer, w, h);
            }
            i += 1;
        }

        // Smooth snowpack continuously so drifts settle into wind-sculpted rolling dunes
        self.relax_drifts(dt, max_drift);
    }

    /// Deposits snow with wind-dune modulation over a 5-bin kernel calibrated for ~5h growth.
    fn deposit_snow(&mut self, x: f32, flake_weight: f32, base_deposit: f32, max_drift: f32, w: f32) {
        let len = self.drifts.len();
        if len < 3 {
            return;
        }
        let center = ((x.clamp(0.0, w)) / BIN_WIDTH_PX).round() as isize;
        let nx = (x / w.max(1.0)).clamp(0.0, 1.0);
        // Sculpted dune envelope: taller corners & gentle wave across bottom
        let dune_shape = 0.65
            + 0.45 * (nx * TAU * 1.45 - 0.6).cos().abs()
            + 0.35 * ((nx - 0.5).abs() * 2.0).powf(1.4);
        let amount = base_deposit * (0.7 + 0.6 * self.storm_intensity) * flake_weight * dune_shape * 6.5;

        const KERNEL: [(isize, f32); 5] = [(-2, 0.10), (-1, 0.22), (0, 0.36), (1, 0.22), (2, 0.10)];
        for (offset, kw) in KERNEL {
            let idx = (center + offset).clamp(0, (len - 1) as isize) as usize;
            self.drifts[idx] = (self.drifts[idx] + amount * kw).min(max_drift);
        }
    }

    /// Enforces realistic angle of repose + light diffusion so snowbanks stay plush without spikes.
    fn relax_drifts(&mut self, dt: f32, max_drift: f32) {
        let n = self.drifts.len();
        if n < 3 {
            return;
        }
        const MAX_SLOPE_PER_BIN: f32 = 1.65;
        let blend = (dt * 4.0).min(0.45);
        for i in 0..n - 1 {
            let diff = self.drifts[i] - self.drifts[i + 1];
            if diff.abs() > MAX_SLOPE_PER_BIN {
                let excess = (diff.abs() - MAX_SLOPE_PER_BIN) * 0.48 * blend.max(0.25);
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

    pub fn paint_backdrop_snow(&self, painter: &Painter, bounds: Rect, dark_mode: bool, enabled: bool) {
        if !enabled {
            return;
        }
        let clipped = painter.with_clip_rect(bounds);
        let active_count = (95.0 + (POOL_SIZE as f32 - 95.0) * self.storm_intensity).round() as usize;
        let base_rgb = if dark_mode { (235, 244, 255) } else { (255, 255, 255) };

        for f in self.flakes.iter().take(active_count) {
            if f.layer == FlakeLayer::Near {
                continue;
            }
            let pos = pos2(bounds.left() + f.x, bounds.top() + f.y);
            let a = if dark_mode { f.alpha } else { (f.alpha as f32 * 0.85) as u8 };
            let col = Color32::from_rgba_unmultiplied(base_rgb.0, base_rgb.1, base_rgb.2, a);
            if self.storm_intensity > 0.45 && f.layer == FlakeLayer::Mid {
                // Wind-blown streak for blizzard feel
                let tail = pos2(
                    pos.x - self.wind_vx * 0.018,
                    pos.y - f.fall_speed * 0.018,
                );
                clipped.line_segment([tail, pos], Stroke::new(f.radius * 0.9, col));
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
        if !enabled {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(
            Order::Foreground,
            egui::Id::new("rc-snow-foreground"),
        ));
        let clipped = painter.with_clip_rect(bounds.shrink(1.0));
        let active_count = (95.0 + (POOL_SIZE as f32 - 95.0) * self.storm_intensity).round() as usize;

        // 1. Near soft-bokeh foreground flakes
        for f in self.flakes.iter().take(active_count) {
            if f.layer != FlakeLayer::Near {
                continue;
            }
            let pos = pos2(bounds.left() + f.x, bounds.top() + f.y);
            let halo_col = if dark_mode {
                Color32::from_rgba_unmultiplied(220, 238, 255, f.alpha / 4)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, f.alpha / 3)
            };
            let core_col = Color32::from_rgba_unmultiplied(245, 250, 255, (f.alpha as f32 * 0.78) as u8);
            clipped.circle_filled(pos, f.radius * 1.45, halo_col);
            clipped.circle_filled(pos, f.radius * 0.75, core_col);
            if self.storm_intensity > 0.40 {
                let tail = pos2(
                    pos.x - self.wind_vx * 0.024,
                    pos.y - f.fall_speed * 0.024,
                );
                clipped.line_segment([tail, pos], Stroke::new(f.radius * 0.85, halo_col));
            }
        }

        // 2. Multi-layered accumulated bottom snowdrifts
        if self.drifts.len() < 2 || self.max_drift_height() < 0.35 {
            return;
        }

        let base_y = bounds.bottom();
        let n = self.drifts.len();

        // Layer A: soft translucent shadow/icy depth slightly higher behind main drift
        let mut back_mesh = Mesh::default();
        let mut front_mesh = Mesh::default();
        let mut ridge_pts = Vec::with_capacity(n);

        let top_ice = if dark_mode {
            Color32::from_rgba_unmultiplied(208, 228, 250, 145)
        } else {
            Color32::from_rgba_unmultiplied(226, 238, 252, 165)
        };
        let bot_ice = if dark_mode {
            Color32::from_rgba_unmultiplied(150, 182, 220, 175)
        } else {
            Color32::from_rgba_unmultiplied(200, 220, 245, 190)
        };
        let crest_white = if dark_mode {
            Color32::from_rgba_unmultiplied(242, 248, 255, 220)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 235)
        };
        let base_white = if dark_mode {
            Color32::from_rgba_unmultiplied(200, 218, 240, 200)
        } else {
            Color32::from_rgba_unmultiplied(235, 244, 255, 215)
        };

        for i in 0..n {
            let x = (bounds.left() + i as f32 * BIN_WIDTH_PX).min(bounds.right());
            let dh = self.drifts[i];
            let back_h = (dh * 1.16 + 1.5).min(bounds.height() * 0.25);

            let top_back = pos2(x, base_y - back_h);
            let bot = pos2(x, base_y);
            back_mesh.vertices.push(Vertex {
                pos: top_back,
                uv: WHITE_UV,
                color: top_ice,
            });
            back_mesh.vertices.push(Vertex {
                pos: bot,
                uv: WHITE_UV,
                color: bot_ice,
            });

            let top_front = pos2(x, base_y - dh);
            ridge_pts.push(top_front);
            front_mesh.vertices.push(Vertex {
                pos: top_front,
                uv: WHITE_UV,
                color: crest_white,
            });
            front_mesh.vertices.push(Vertex {
                pos: bot,
                uv: WHITE_UV,
                color: base_white,
            });
        }

        for i in 0..(n - 1) {
            let v0 = (i * 2) as u32;
            let b0 = v0 + 1;
            let v1 = v0 + 2;
            let b1 = v0 + 3;
            back_mesh.indices.extend_from_slice(&[v0, b0, v1, b0, b1, v1]);
            front_mesh.indices.extend_from_slice(&[v0, b0, v1, b0, b1, v1]);
        }

        clipped.add(Shape::mesh(back_mesh));
        clipped.add(Shape::mesh(front_mesh));
        clipped.add(Shape::line(
            ridge_pts,
            Stroke::new(1.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 235)),
        ));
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
        // Simulate 5 hours (18,000 s) in 0.2s ticks
        for _ in 0..(18_000 * 5) {
            snow.update(0.2, bounds, true);
        }
        let max_h = snow.max_drift_height();
        let min_h = snow.drifts.iter().copied().fold(f32::MAX, f32::min);
        assert!(
            max_h >= 40.0 && max_h <= 126.5,
            "5h max drift should be in [40, 126.5], got {max_h}"
        );
        assert!(
            max_h - min_h > 4.0,
            "drifts should form wavy dunes rather than flat line (min={min_h}, max={max_h})"
        );
        snow.clear_drifts();
        assert_eq!(snow.max_drift_height(), 0.0);
    }
}
