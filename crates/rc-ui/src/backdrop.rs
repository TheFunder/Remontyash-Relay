use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, TextureWrapMode,
    pos2,
};
use rc_core::{BackdropPreset, ConnectionState};

/// Fixed internal resolution of the reference fBm/mesh layer (`640x400`, DPI-independent).
pub const BG_W: usize = 640;
pub const BG_H: usize = 400;
/// Crisp live render resolution (`512x320`), generated off the UI thread.
const LIVE_W: usize = 512;
const LIVE_H: usize = 320;
const BG_ASPECT: f32 = BG_W as f32 / BG_H as f32;

const DARK_BG_RGB: [f32; 3] = [14.0 / 255.0, 17.0 / 255.0, 23.0 / 255.0]; // #0E1117
const LIGHT_BG_RGB: [f32; 3] = [228.0 / 255.0, 237.0 / 255.0, 245.0 / 255.0]; // #E4EDF5

const BAYER_4X4: [f32; 16] = [
    0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0,
];

struct PresetWaveParams {
    freq: f32,
    phase_q: [f32; 4],
    phase_r: [f32; 2],
    phase_fin: f32,
    light_freq: [f32; 2],
    light_phase: [f32; 2],
}

fn preset_wave_params(preset: BackdropPreset) -> &'static PresetWaveParams {
    match preset {
        BackdropPreset::SpotifyWrapped => &PresetWaveParams {
            freq: 1.00,
            phase_q: [0.3, 1.1, 2.4, 0.8],
            phase_r: [0.7, 2.1],
            phase_fin: 0.45,
            light_freq: [8.5, 7.8],
            light_phase: [0.0, 0.0],
        },
        BackdropPreset::GraphiteCore => &PresetWaveParams {
            freq: 0.92,
            phase_q: [1.9, 0.4, 3.2, 1.7],
            phase_r: [2.2, 1.1],
            phase_fin: 1.60,
            light_freq: [7.6, 7.0],
            light_phase: [1.1, 2.3],
        },
        BackdropPreset::KernelMatrix => &PresetWaveParams {
            freq: 1.10,
            phase_q: [2.8, 2.2, 0.9, 3.1],
            phase_r: [1.4, 3.4],
            phase_fin: 2.35,
            light_freq: [9.4, 8.6],
            light_phase: [2.2, 0.7],
        },
        BackdropPreset::BiosMidnight => &PresetWaveParams {
            freq: 0.96,
            phase_q: [3.6, 1.5, 1.8, 2.5],
            phase_r: [3.1, 0.6],
            phase_fin: 2.95,
            light_freq: [8.2, 7.6],
            light_phase: [0.9, 3.8],
        },
        BackdropPreset::ThermalThrottling => &PresetWaveParams {
            freq: 1.06,
            phase_q: [4.2, 2.9, 0.6, 1.9],
            phase_r: [0.9, 2.7],
            phase_fin: 3.70,
            light_freq: [9.0, 8.2],
            light_phase: [3.1, 1.5],
        },
        BackdropPreset::CyberdeckCrt => &PresetWaveParams {
            freq: 1.16,
            phase_q: [0.9, 3.8, 2.9, 0.4],
            phase_r: [2.6, 1.9],
            phase_fin: 4.55,
            light_freq: [10.0, 9.2],
            light_phase: [1.7, 4.4],
        },
        BackdropPreset::SiliconFrost => &PresetWaveParams {
            freq: 0.94,
            phase_q: [2.1, 0.7, 3.7, 2.2],
            phase_r: [1.8, 2.9],
            phase_fin: 5.20,
            light_freq: [7.8, 7.4],
            light_phase: [4.2, 2.1],
        },
    }
}

fn preset_palette(preset: BackdropPreset, conn: &ConnectionState, dark: bool) -> [[f32; 3]; 4] {
    if !dark {
        return match conn {
            ConnectionState::Connecting => [
                [0.920, 0.720, 0.420],
                [0.945, 0.785, 0.480],
                [0.930, 0.680, 0.450],
                [0.960, 0.840, 0.600],
            ],
            ConnectionState::Connected => [
                [0.340, 0.760, 0.620],
                [0.310, 0.730, 0.790],
                [0.480, 0.810, 0.560],
                [0.580, 0.850, 0.760],
            ],
            ConnectionState::Error(_) => [
                [0.910, 0.490, 0.540],
                [0.935, 0.580, 0.620],
                [0.860, 0.410, 0.480],
                [0.950, 0.670, 0.700],
            ],
            ConnectionState::Disconnected => match preset {
                BackdropPreset::SpotifyWrapped => [
                    [0.350, 0.720, 0.620],
                    [0.320, 0.670, 0.820],
                    [0.480, 0.520, 0.860],
                    [0.600, 0.820, 0.760],
                ],
                BackdropPreset::GraphiteCore => [
                    [0.680, 0.720, 0.780],
                    [0.610, 0.660, 0.730],
                    [0.740, 0.780, 0.840],
                    [0.810, 0.840, 0.890],
                ],
                BackdropPreset::KernelMatrix => [
                    [0.340, 0.710, 0.590],
                    [0.300, 0.680, 0.730],
                    [0.500, 0.780, 0.450],
                    [0.620, 0.840, 0.720],
                ],
                BackdropPreset::BiosMidnight => [
                    [0.420, 0.560, 0.890],
                    [0.360, 0.700, 0.890],
                    [0.540, 0.580, 0.910],
                    [0.660, 0.780, 0.940],
                ],
                BackdropPreset::ThermalThrottling => [
                    [0.910, 0.610, 0.460],
                    [0.930, 0.720, 0.420],
                    [0.890, 0.530, 0.540],
                    [0.950, 0.800, 0.620],
                ],
                BackdropPreset::CyberdeckCrt => [
                    [0.690, 0.520, 0.910],
                    [0.350, 0.740, 0.840],
                    [0.860, 0.500, 0.690],
                    [0.660, 0.770, 0.910],
                ],
                BackdropPreset::SiliconFrost => [
                    [0.390, 0.690, 0.830],
                    [0.470, 0.750, 0.880],
                    [0.560, 0.820, 0.870],
                    [0.700, 0.870, 0.930],
                ],
            },
        };
    }

    // Deep but clearly readable dark palettes: velvet colour fields over the `#0E1117` base.
    match conn {
        ConnectionState::Connecting => [
            [0.400, 0.250, 0.070],
            [0.500, 0.320, 0.080],
            [0.450, 0.200, 0.070],
            [0.520, 0.360, 0.120],
        ],
        ConnectionState::Connected => [
            [0.050, 0.400, 0.300],
            [0.060, 0.340, 0.450],
            [0.120, 0.450, 0.250],
            [0.080, 0.480, 0.400],
        ],
        ConnectionState::Error(_) => [
            [0.420, 0.100, 0.140],
            [0.520, 0.140, 0.200],
            [0.360, 0.080, 0.160],
            [0.480, 0.160, 0.180],
        ],
        ConnectionState::Disconnected => match preset {
            BackdropPreset::SpotifyWrapped => [
                [0.059, 0.420, 0.345], // deep emerald
                [0.055, 0.353, 0.451], // teal
                [0.180, 0.170, 0.525], // indigo
                [0.350, 0.165, 0.525], // violet
            ],
            BackdropPreset::GraphiteCore => [
                [0.180, 0.220, 0.300],
                [0.220, 0.270, 0.370],
                [0.280, 0.330, 0.430],
                [0.150, 0.300, 0.350],
            ],
            BackdropPreset::KernelMatrix => [
                [0.050, 0.330, 0.220],
                [0.060, 0.420, 0.300],
                [0.100, 0.370, 0.180],
                [0.050, 0.300, 0.380],
            ],
            BackdropPreset::BiosMidnight => [
                [0.070, 0.180, 0.450],
                [0.090, 0.280, 0.550],
                [0.200, 0.200, 0.550],
                [0.060, 0.340, 0.500],
            ],
            BackdropPreset::ThermalThrottling => [
                [0.400, 0.150, 0.120],
                [0.500, 0.260, 0.100],
                [0.420, 0.120, 0.250],
                [0.520, 0.330, 0.120],
            ],
            BackdropPreset::CyberdeckCrt => [
                [0.300, 0.120, 0.480],
                [0.080, 0.300, 0.520],
                [0.460, 0.120, 0.380],
                [0.100, 0.420, 0.480],
            ],
            BackdropPreset::SiliconFrost => [
                [0.100, 0.280, 0.450],
                [0.140, 0.400, 0.560],
                [0.220, 0.460, 0.580],
                [0.280, 0.480, 0.560],
            ],
        },
    }
}

fn sin_lut() -> &'static [f32; 1024] {
    static LUT: OnceLock<[f32; 1024]> = OnceLock::new();
    LUT.get_or_init(|| {
        std::array::from_fn(|i| ((i as f32 / 1024.0) * std::f32::consts::TAU).sin())
    })
}

#[inline(always)]
fn fast_sin(x: f32) -> f32 {
    let lut = sin_lut();
    let wrapped = (x * (1024.0 / std::f32::consts::TAU)).rem_euclid(1024.0);
    let idx = wrapped as usize & 1023;
    let next = (idx + 1) & 1023;
    let frac = wrapped - (wrapped as u32) as f32;
    lut[idx] + (lut[next] - lut[idx]) * frac
}

#[inline(always)]
fn fast_cos(x: f32) -> f32 {
    fast_sin(x + std::f32::consts::FRAC_PI_2)
}

#[inline(always)]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline(always)]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline(always)]
fn to_c32_rgb_dither(rgb: [f32; 3], dither: f32) -> Color32 {
    Color32::from_rgb(
        ((rgb[0] + dither) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((rgb[1] + dither) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((rgb[2] + dither) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Renders the fixed `640x400` silky mesh-gradient / domain-warped fBm frame deterministically.
pub fn render_bg_pixels(
    pixels: &mut Vec<Color32>,
    dark: bool,
    cols: [[f32; 3]; 4],
    intensity: f32,
    breath: f32,
    now: f32,
    preset: BackdropPreset,
) {
    render_bg_pixels_sized(
        pixels, BG_W, BG_H, dark, cols, intensity, breath, now, preset, false,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_bg_pixels_sized(
    pixels: &mut Vec<Color32>,
    width: usize,
    height: usize,
    dark: bool,
    cols: [[f32; 3]; 4],
    intensity: f32,
    breath: f32,
    now: f32,
    preset: BackdropPreset,
    soften_edges: bool,
) {
    pixels.clear();
    pixels.reserve(width * height);
    let wp = preset_wave_params(preset);
    let inv_w = 1.0 / width as f32;
    let inv_h = 1.0 / height as f32;
    let dither_amp = if intensity > 0.001 { 3.0 / 255.0 } else { 0.0 };

    if dark {
        let t = now * 0.16;
        let s = wp.freq;
        for y in 0..height {
            let v_coord = (y as f32 + 0.5) * inv_h;
            let py = v_coord * s;
            let sin_r = fast_sin(py * 3.3 + t * 0.9 + wp.phase_q[0]);
            let edge_y = if soften_edges {
                smoothstep(0.0, 0.04, v_coord) * smoothstep(0.0, 0.04, 1.0 - v_coord)
            } else {
                1.0
            };
            let bayer_row = (y & 3) << 2;

            for x in 0..width {
                let u = (x as f32 + 0.5) * inv_w;
                let px = u * BG_ASPECT * s;

                // Two-layer domain warp over the whole window.
                let w0y = py + 0.24 * fast_cos(px * 2.7 - t * 0.7 + wp.phase_q[1]);
                let wx = px
                    + 0.24 * sin_r
                    + 0.12 * fast_sin(w0y * 4.4 + px * 1.6 + t * 0.8 + wp.phase_q[2]);
                let wy = w0y + 0.10 * fast_cos(wx * 3.8 - t * 0.5 + wp.phase_q[3]);

                let f1 = 0.5 + 0.5 * fast_sin(wx * 4.0 + wy * 2.6 + wp.phase_r[0] + t * 0.5);
                let f2 = 0.5 + 0.5 * fast_sin(wx * 2.4 - wy * 4.0 + wp.phase_r[1] - t * 0.4);
                let f3 = 0.5
                    + 0.5
                        * fast_sin(
                            (wx + wy) * 2.8 + 1.2 * fast_sin(wx * 1.9 + wp.phase_fin) + t * 0.3,
                        );

                let mut mesh = lerp3(cols[0], cols[1], smoothstep(0.15, 0.85, f1));
                mesh = lerp3(mesh, cols[2], smoothstep(0.20, 0.85, f2) * 0.85);
                mesh = lerp3(mesh, cols[3], smoothstep(0.30, 0.90, f3) * 0.70);

                // Colour presence is spread over the whole window with soft dark pockets.
                let field = 0.40 * f1 + 0.35 * f2 + 0.25 * f3;
                let coverage = (0.34 + 0.66 * smoothstep(0.12, 0.88, field)) * breath;
                let edge_fade = if soften_edges {
                    edge_y * smoothstep(0.0, 0.04, u) * smoothstep(0.0, 0.04, 1.0 - u)
                } else {
                    1.0
                };
                let mix_t = (coverage * intensity * edge_fade).clamp(0.0, 1.0);
                let rgb = lerp3(DARK_BG_RGB, mesh, mix_t);
                let dither = (BAYER_4X4[bayer_row | (x & 3)] * (1.0 / 15.0) - 0.5) * dither_amp;
                pixels.push(to_c32_rgb_dither(rgb, dither));
            }
        }
    } else {
        let t = now * 0.32;
        for y in 0..height {
            let uv_y = (y as f32 + 0.5) * inv_h;
            let wy_base = fast_sin(uv_y * 3.4 + t + wp.light_phase[0]) * 0.065;
            let wy_cross = fast_sin(uv_y * 2.8 + t * 0.6 + wp.light_phase[0]) * 0.040;
            let x_blend_y = (uv_y - 0.5) * 1.55;
            let bayer_row = (y & 3) << 2;

            for x in 0..width {
                let uv_x = (x as f32 + 0.5) * inv_w;
                let wx = uv_x + wy_base + fast_cos(uv_x * 2.7 - t * 0.6 + wp.light_phase[1]) * 0.040;
                let wy =
                    uv_y + fast_cos(uv_x * 3.1 - t * 0.75 + wp.light_phase[1]) * 0.065 + wy_cross;

                let dx1 = (wx - 0.14) * (BG_ASPECT * 0.78);
                let dy1 = wy - 0.88;
                let d1 = (dx1 * dx1 + dy1 * dy1).sqrt();

                let dx2 = (wx - 0.86) * (BG_ASPECT * 0.78);
                let dy2 = wy - 0.12;
                let d2 = (dx2 * dx2 + dy2 * dy2).sqrt();

                let wave1 =
                    0.5 + 0.5 * fast_sin(d1 * wp.light_freq[0] - t * 1.1 + wp.light_phase[0]);
                let wave2 =
                    0.5 + 0.5 * fast_sin(d2 * wp.light_freq[1] + t * 0.9 + wp.light_phase[1]);
                let band = wave1 + (wave2 - wave1) * smoothstep(0.20, 0.80, uv_x);

                let mut grad = lerp3(cols[0], cols[1], smoothstep(0.08, 0.62, band));
                grad = lerp3(
                    grad,
                    cols[2],
                    smoothstep(0.35, 0.94, wave2 * 0.65 + (1.0 - wave1) * 0.35),
                );
                grad = lerp3(grad, cols[3], smoothstep(0.25, 0.90, wave1 * wave2));

                let cx = (uv_x - 0.5) * 1.38;
                let radial = (cx * cx + x_blend_y * x_blend_y).sqrt();
                let edge_mask = smoothstep(0.20, 0.96, radial);
                let wave_envelope = edge_mask * (0.60 + 0.40 * (wave1 + wave2) * 0.5) * breath;
                let mix_t = (wave_envelope * 0.72 * intensity).clamp(0.0, 0.86);
                let rgb = lerp3(LIGHT_BG_RGB, grad, mix_t);
                let dither = (BAYER_4X4[bayer_row | (x & 3)] * (1.0 / 15.0) - 0.5) * dither_amp;
                pixels.push(to_c32_rgb_dither(rgb, dither));
            }
        }
    }
}

/// Returns the shared 128x128 tileable 1:1 physical-pixel monochrome grain texture.
pub fn film_grain_texture(ctx: &Context) -> egui::TextureId {
    static GRAIN_TEX: OnceLock<TextureHandle> = OnceLock::new();
    GRAIN_TEX
        .get_or_init(|| {
            const SZ: usize = 128;
            let mut pixels = Vec::with_capacity(SZ * SZ);
            for y in 0..SZ {
                for x in 0..SZ {
                    let h = ((x as u32).wrapping_mul(73_856_093)
                        ^ (y as u32).wrapping_mul(19_349_663))
                    .wrapping_mul(0x2C1B_3C6D);
                    let v = 90u8.saturating_add(((h >> 24) as u8) % 64);
                    pixels.push(Color32::from_gray(v));
                }
            }
            let opts = TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Nearest,
                wrap_mode: TextureWrapMode::Repeat,
                ..Default::default()
            };
            ctx.load_texture("rc-film-grain", ColorImage { size: [SZ, SZ], pixels }, opts)
        })
        .id()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BgKey {
    dark: bool,
    cols_q: [[u8; 3]; 4],
    intensity_q: u8,
    breath_q: u8,
    preset: BackdropPreset,
}

#[derive(Clone, Copy)]
struct RenderRequest {
    key: BgKey,
    dark: bool,
    cols: [[f32; 3]; 4],
    intensity: f32,
    breath: f32,
    now: f32,
    preset: BackdropPreset,
}

struct RenderResult {
    key: BgKey,
    image: ColorImage,
}

struct Worker {
    tx: Sender<RenderRequest>,
    rx: Receiver<RenderResult>,
    in_flight: bool,
}

/// Spawns the fBm worker thread: the UI thread only sends parameters and receives ready images.
fn spawn_worker(ctx: Context) -> Worker {
    let (req_tx, req_rx) = mpsc::channel::<RenderRequest>();
    let (res_tx, res_rx) = mpsc::channel::<RenderResult>();
    let _ = thread::Builder::new()
        .name("rc-backdrop-fbm".into())
        .spawn(move || {
            let mut buf: Vec<Color32> = Vec::new();
            while let Ok(mut req) = req_rx.recv() {
                while let Ok(newer) = req_rx.try_recv() {
                    req = newer;
                }
                render_bg_pixels_sized(
                    &mut buf,
                    LIVE_W,
                    LIVE_H,
                    req.dark,
                    req.cols,
                    req.intensity,
                    req.breath,
                    req.now,
                    req.preset,
                    true,
                );
                let image = ColorImage {
                    size: [LIVE_W, LIVE_H],
                    pixels: buf.clone(),
                };
                if res_tx.send(RenderResult { key: req.key, image }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    Worker {
        tx: req_tx,
        rx: res_rx,
        in_flight: false,
    }
}

#[derive(Default)]
pub struct BackdropRenderer {
    texture: Option<TextureHandle>,
    pixels: Vec<Color32>,
    blended_cols: Option<[[f32; 3]; 4]>,
    last_time: f64,
    last_anim_time: f64,
    last_key: Option<BgKey>,
    worker: Option<Worker>,
}

fn live_texture_options() -> TextureOptions {
    TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: TextureWrapMode::ClampToEdge,
        ..Default::default()
    }
}

impl BackdropRenderer {
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        rect: Rect,
        dark: bool,
        preset: BackdropPreset,
        intensity_pct: u8,
        animated: bool,
        conn: &ConnectionState,
    ) {
        if !rect.is_positive() {
            return;
        }
        let intensity = (intensity_pct.min(100) as f32) / 100.0;
        let now_f64 = ctx.input(|i| i.time);
        let dt = (now_f64 - self.last_time).clamp(0.0, 0.1) as f32;
        self.last_time = now_f64;

        let target = preset_palette(preset, conn, dark);
        let cols = match self.blended_cols {
            Some(prev) => {
                let k = (dt * 4.5).clamp(0.0, 1.0);
                let mut next = [[0.0; 3]; 4];
                for i in 0..4 {
                    next[i] = lerp3(prev[i], target[i], k);
                }
                next
            }
            None => target,
        };
        self.blended_cols = Some(cols);

        let now = now_f64 as f32;
        let breath = if *conn == ConnectionState::Connecting {
            0.86 + 0.14 * (0.5 + 0.5 * fast_sin(now * 2.6))
        } else {
            1.0
        };

        let q = |v: f32| -> u8 { (v * 255.0).round().clamp(0.0, 255.0) as u8 };
        let qcols = |c: &[[f32; 3]; 4]| -> [[u8; 3]; 4] {
            [
                [q(c[0][0]), q(c[0][1]), q(c[0][2])],
                [q(c[1][0]), q(c[1][1]), q(c[1][2])],
                [q(c[2][0]), q(c[2][1]), q(c[2][2])],
                [q(c[3][0]), q(c[3][1]), q(c[3][2])],
            ]
        };
        let key = BgKey {
            dark,
            cols_q: qcols(&cols),
            intensity_q: q(intensity),
            breath_q: q(breath),
            preset,
        };
        let target_cols_q = qcols(&target);

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let should_animate = animated && intensity_pct > 0 && !minimized;

        // First frame only: render synchronously so the window never opens blank.
        if self.texture.is_none() {
            render_bg_pixels_sized(
                &mut self.pixels,
                LIVE_W,
                LIVE_H,
                dark,
                cols,
                intensity,
                breath,
                now,
                preset,
                true,
            );
            let img = ColorImage {
                size: [LIVE_W, LIVE_H],
                pixels: self.pixels.clone(),
            };
            self.texture = Some(ctx.load_texture("rc-fbm-backdrop", img, live_texture_options()));
            self.last_key = Some(key);
            self.last_anim_time = now_f64;
        }

        if self.worker.is_none() {
            self.worker = Some(spawn_worker(ctx.clone()));
        }

        // Collect the newest finished frame (never blocks the UI thread).
        if let Some(worker) = self.worker.as_mut() {
            let mut latest: Option<RenderResult> = None;
            while let Ok(res) = worker.rx.try_recv() {
                latest = Some(res);
            }
            if let Some(res) = latest {
                worker.in_flight = false;
                if let Some(handle) = self.texture.as_mut() {
                    handle.set(res.image, live_texture_options());
                }
                self.last_key = Some(res.key);
            }
        }

        // Ask the worker for the next frame when parameters changed or animation is due.
        let anim_due = should_animate && (now_f64 - self.last_anim_time).abs() >= 0.033;
        if let Some(worker) = self.worker.as_mut() {
            if !worker.in_flight && (self.last_key != Some(key) || anim_due) {
                let req = RenderRequest {
                    key,
                    dark,
                    cols,
                    intensity,
                    breath,
                    now,
                    preset,
                };
                if worker.tx.send(req).is_ok() {
                    worker.in_flight = true;
                    self.last_anim_time = now_f64;
                }
            }
        }

        if should_animate || (!minimized && key.cols_q != target_cols_q) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        if let Some(tex) = self.texture.as_ref() {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(c: &Color32) -> f32 {
        (c.r() as f32 + c.g() as f32 + c.b() as f32) / 3.0
    }

    #[test]
    fn dark_fbm_is_640x400_deterministic_and_balanced() {
        let cols = preset_palette(BackdropPreset::SpotifyWrapped, &ConnectionState::Disconnected, true);
        let mut a = Vec::new();
        let mut b = Vec::new();
        render_bg_pixels(&mut a, true, cols, 0.85, 1.0, 0.0, BackdropPreset::SpotifyWrapped);
        render_bg_pixels(&mut b, true, cols, 0.85, 1.0, 0.0, BackdropPreset::SpotifyWrapped);
        assert_eq!(a.len(), 640 * 400);
        assert_eq!(a, b);

        let max_ch = a.iter().map(|c| c.r().max(c.g()).max(c.b())).max().unwrap_or(0);
        assert!(max_ch <= 150, "expected refined dark ceiling, got max channel {max_ch}");

        let avg = a.iter().map(luma).sum::<f32>() / a.len() as f32;
        assert!(
            (28.0..=90.0).contains(&avg),
            "expected visible but deep dark mesh, got avg_luma={avg:.2}"
        );

        // Colour must be spread over the whole window, not only one corner.
        let quad = |x0: usize, y0: usize| -> f32 {
            let mut sum = 0.0;
            let mut n = 0.0;
            for y in y0..y0 + 200 {
                for x in x0..x0 + 320 {
                    sum += luma(&a[y * 640 + x]);
                    n += 1.0;
                }
            }
            sum / n
        };
        for (x0, y0) in [(0, 0), (320, 0), (0, 200), (320, 200)] {
            let q = quad(x0, y0);
            assert!(q >= 24.0, "quadrant ({x0},{y0}) too dark: {q:.2}");
        }
    }

    #[test]
    fn all_presets_are_distinct_and_respect_zero_intensity() {
        let cols = preset_palette(BackdropPreset::SpotifyWrapped, &ConnectionState::Disconnected, true);
        let mut z = Vec::new();
        render_bg_pixels(&mut z, true, cols, 0.0, 1.0, 1.0, BackdropPreset::SpotifyWrapped);
        assert!(z.iter().all(|&c| c == Color32::from_rgb(14, 17, 23)));

        let mut prev: Option<Vec<Color32>> = None;
        for preset in BackdropPreset::ALL {
            let pcols = preset_palette(preset, &ConnectionState::Disconnected, true);
            let mut buf = Vec::new();
            render_bg_pixels(&mut buf, true, pcols, 1.0, 1.0, 0.4, preset);
            if let Some(p) = prev.as_ref() {
                assert_ne!(&buf, p);
            }
            prev = Some(buf);
        }
    }
}
