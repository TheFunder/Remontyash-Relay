//! Frosted Glass Mini-Games (Block Blast, Snake) & Calculator modals.
//! Author: TheFunder (MIT).

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::{
    Align, Align2, Area, Color32, Context, CornerRadius, Id, Key, Layout, Order, Pos2, Rect,
    RichText, Sense, Stroke, Ui, pos2, vec2,
};

use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono, font_mono_bold};
use crate::widgets::{accent_pill_button, frosted_card, glass_pill_button, lerp_color, nested_card};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MinigameModal {
    BlockBlast,
    Snake,
    Calculator,
}

#[derive(Default, Clone)]
struct MinigameRecords {
    block_blast_best: u32,
    snake_best: u32,
}

fn records_path() -> PathBuf {
    rc_core::paths::config_path()
        .parent()
        .map(|p| p.join("minigames.txt"))
        .unwrap_or_else(|| PathBuf::from("minigames.txt"))
}

fn load_records() -> MinigameRecords {
    let mut rec = MinigameRecords::default();
    if let Ok(text) = fs::read_to_string(records_path()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if let Ok(n) = v.trim().parse::<u32>() {
                    match k.trim() {
                        "block_blast_best" => rec.block_blast_best = n,
                        "snake_best" => rec.snake_best = n,
                        _ => {}
                    }
                }
            }
        }
    }
    rec
}

fn save_records(rec: &MinigameRecords) {
    let p = records_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content = format!(
        "block_blast_best={}\nsnake_best={}\n",
        rec.block_blast_best, rec.snake_best
    );
    let _ = fs::write(p, content);
}

/// Simple deterministic-free xorshift64 PRNG seeded from system clock.
struct FastRng(u64);

impl FastRng {
    fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(seed ^ 0xA076_1D64_78BD_642F)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn gen_range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }
}

pub struct MinigamesState {
    pub panel_open: bool,
    pub active_modal: Option<MinigameModal>,
    records: MinigameRecords,
    block_blast: BlockBlastGame,
    snake: SnakeGame,
    calc: CalculatorState,
}

impl Default for MinigamesState {
    fn default() -> Self {
        let records = load_records();
        Self {
            panel_open: false,
            active_modal: None,
            block_blast: BlockBlastGame::new(),
            snake: SnakeGame::new(),
            calc: CalculatorState::default(),
            records,
        }
    }
}

impl MinigamesState {
    pub fn open(&mut self, modal: MinigameModal) {
        self.active_modal = Some(modal);
        if modal == MinigameModal::Snake {
            self.snake.last_tick = None;
        }
    }

    pub fn close(&mut self) {
        self.active_modal = None;
        // Stop snake loop cleanly when modal closes.
        self.snake.last_tick = None;
    }

    pub fn show_modal(&mut self, ctx: &Context, theme: &ThemePalette) {
        let Some(modal) = self.active_modal else {
            return;
        };

        // Close on Escape (for Calculator, Escape clears unless already "0").
        if modal != MinigameModal::Calculator && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close();
            return;
        }

        let screen = ctx.screen_rect();
        Area::new(Id::new("minigame-modal-backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                );
                if resp.clicked() {
                    self.close();
                }
            });

        let modal_w = match modal {
            MinigameModal::BlockBlast => 440.0,
            MinigameModal::Snake => 420.0,
            MinigameModal::Calculator => 340.0,
        };

        let mut should_close = false;
        Area::new(Id::new("minigame-modal-card"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme.modal_bg)
                    .corner_radius(CornerRadius::same(22))
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.set_width(modal_w);

                        // Header with title and close button (×)
                        let title = match modal {
                            MinigameModal::BlockBlast => "🎮  Блок Бласт",
                            MinigameModal::Snake => "🐍  Змейка",
                            MinigameModal::Calculator => "🧮  Калькулятор",
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(title)
                                    .font(font_display(17.0))
                                    .color(theme.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (cr, cresp) =
                                    ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                                let bg = if cresp.hovered() {
                                    theme.close_hover_bg
                                } else {
                                    theme.card_l2
                                };
                                ui.painter().circle_filled(cr.center(), 15.0, bg);
                                ui.painter().text(
                                    cr.center(),
                                    Align2::CENTER_CENTER,
                                    "×",
                                    font_body_sb(16.0),
                                    theme.text_primary,
                                );
                                if cresp.clicked() {
                                    should_close = true;
                                }
                            });
                        });
                        ui.add_space(12.0);

                        match modal {
                            MinigameModal::BlockBlast => {
                                self.block_blast
                                    .render(ui, theme, &mut self.records);
                            }
                            MinigameModal::Snake => {
                                self.snake.render(ui, theme, &mut self.records);
                            }
                            MinigameModal::Calculator => {
                                self.calc.render(ui, theme);
                            }
                        }
                    });
            });

        if should_close {
            self.close();
        }
    }
}

/// Compact Frosted Glass launcher card rendered on the Home screen when toggled open.
pub fn render_launcher_panel(
    ui: &mut Ui,
    theme: &ThemePalette,
    state: &mut MinigamesState,
) {
    frosted_card(ui, theme, 20.0, 14, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Мини-игры и инструменты")
                    .font(font_body_sb(13.0))
                    .color(theme.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("fun edition")
                        .font(font_mono(10.5))
                        .color(theme.text_muted),
                );
            });
        });
        ui.add_space(10.0);

        let gap = 10.0;
        let col_w = ((ui.available_width() - gap * 2.0) / 3.0).floor().max(110.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if glass_pill_button(ui, theme, "🎮  Блок Бласт", vec2(col_w, 38.0)).clicked() {
                state.open(MinigameModal::BlockBlast);
            }
            if glass_pill_button(ui, theme, "🐍  Змейка", vec2(col_w, 38.0)).clicked() {
                state.open(MinigameModal::Snake);
            }
            if glass_pill_button(ui, theme, "🧮  Калькулятор", vec2(col_w, 38.0)).clicked() {
                state.open(MinigameModal::Calculator);
            }
        });
    });
}

// ============================================================================
// 1. BLOCK BLAST (8x8)
// ============================================================================

#[derive(Clone)]
struct Polyomino {
    cells: Vec<(i32, i32)>,
    color: Color32,
}

impl Polyomino {
    fn bounds(&self) -> (i32, i32) {
        let max_r = self.cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
        let max_c = self.cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
        (max_r, max_c)
    }
}

const BB_SHAPES: &[&[(i32, i32)]] = &[
    &[(0, 0)],
    &[(0, 0), (0, 1)],
    &[(0, 0), (1, 0)],
    &[(0, 0), (0, 1), (0, 2)],
    &[(0, 0), (1, 0), (2, 0)],
    &[(0, 0), (0, 1), (0, 2), (0, 3)],
    &[(0, 0), (1, 0), (2, 0), (3, 0)],
    &[(0, 0), (0, 1), (1, 0), (1, 1)],
    &[(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2)],
    &[(0, 0), (1, 0), (1, 1)],
    &[(0, 0), (0, 1), (1, 0)],
    &[(0, 0), (1, 0), (2, 0), (2, 1)],
    &[(0, 1), (1, 1), (2, 1), (2, 0)],
    &[(0, 0), (0, 1), (0, 2), (1, 1)],
    &[(0, 0), (0, 1), (1, 1), (1, 2)],
    &[(0, 1), (0, 2), (1, 0), (1, 1)],
];

const BB_COLORS: &[Color32] = &[
    Color32::from_rgb(16, 185, 129),  // emerald
    Color32::from_rgb(56, 189, 248),  // sky
    Color32::from_rgb(167, 139, 250), // violet
    Color32::from_rgb(251, 191, 36),  // amber
    Color32::from_rgb(244, 114, 182), // pink
    Color32::from_rgb(52, 211, 153),  // mint
];

struct BlockBlastGame {
    grid: [[Option<Color32>; 8]; 8],
    tray: [Option<Polyomino>; 3],
    selected: Option<usize>,
    dragging: Option<usize>,
    score: u32,
    game_over: bool,
    clear_flash: f32,
    last_cleared_rows: [bool; 8],
    last_cleared_cols: [bool; 8],
    rng: FastRng,
}

impl BlockBlastGame {
    fn new() -> Self {
        let mut g = Self {
            grid: [[None; 8]; 8],
            tray: [None, None, None],
            selected: None,
            dragging: None,
            score: 0,
            game_over: false,
            clear_flash: 0.0,
            last_cleared_rows: [false; 8],
            last_cleared_cols: [false; 8],
            rng: FastRng::new(),
        };
        g.refill_tray();
        g
    }

    fn reset(&mut self) {
        self.grid = [[None; 8]; 8];
        self.selected = None;
        self.dragging = None;
        self.score = 0;
        self.game_over = false;
        self.clear_flash = 0.0;
        self.last_cleared_rows = [false; 8];
        self.last_cleared_cols = [false; 8];
        self.refill_tray();
    }

    fn refill_tray(&mut self) {
        for slot in &mut self.tray {
            let shape = BB_SHAPES[self.rng.gen_range(BB_SHAPES.len())];
            let color = BB_COLORS[self.rng.gen_range(BB_COLORS.len())];
            *slot = Some(Polyomino {
                cells: shape.to_vec(),
                color,
            });
        }
        self.check_game_over();
    }

    fn can_place(&self, piece: &Polyomino, r0: i32, c0: i32) -> bool {
        for &(dr, dc) in &piece.cells {
            let r = r0 + dr;
            let c = c0 + dc;
            if !(0..8).contains(&r) || !(0..8).contains(&c) {
                return false;
            }
            if self.grid[r as usize][c as usize].is_some() {
                return false;
            }
        }
        true
    }

    fn check_game_over(&mut self) {
        for piece in self.tray.iter().flatten() {
            for r in 0..8 {
                for c in 0..8 {
                    if self.can_place(piece, r, c) {
                        self.game_over = false;
                        return;
                    }
                }
            }
        }
        self.game_over = true;
    }

    fn place_piece(&mut self, slot_idx: usize, r0: i32, c0: i32, records: &mut MinigameRecords) -> bool {
        let Some(piece) = self.tray[slot_idx].clone() else {
            return false;
        };
        if !self.can_place(&piece, r0, c0) {
            return false;
        }
        for &(dr, dc) in &piece.cells {
            self.grid[(r0 + dr) as usize][(c0 + dc) as usize] = Some(piece.color);
        }
        self.tray[slot_idx] = None;
        self.selected = None;
        self.dragging = None;

        // Check full rows & columns
        let mut full_rows = [false; 8];
        let mut full_cols = [false; 8];
        let mut lines = 0u32;
        for r in 0..8 {
            if (0..8).all(|c| self.grid[r][c].is_some()) {
                full_rows[r] = true;
                lines += 1;
            }
        }
        for c in 0..8 {
            if (0..8).all(|r| self.grid[r][c].is_some()) {
                full_cols[c] = true;
                lines += 1;
            }
        }
        if lines > 0 {
            for r in 0..8 {
                for c in 0..8 {
                    if full_rows[r] || full_cols[c] {
                        self.grid[r][c] = None;
                    }
                }
            }
            self.last_cleared_rows = full_rows;
            self.last_cleared_cols = full_cols;
            self.clear_flash = 1.0;
        }

        self.score += piece.cells.len() as u32 + lines * lines * 10;
        if self.score > records.block_blast_best {
            records.block_blast_best = self.score;
            save_records(records);
        }

        if self.tray.iter().all(|s| s.is_none()) {
            self.refill_tray();
        } else {
            self.check_game_over();
        }
        true
    }

    fn render(&mut self, ui: &mut Ui, theme: &ThemePalette, records: &mut MinigameRecords) {
        // Decay clear flash animation
        if self.clear_flash > 0.01 {
            let dt = ui.input(|i| i.unstable_dt).min(0.05);
            self.clear_flash = (self.clear_flash - dt * 3.2).max(0.0);
            ui.ctx().request_repaint();
        }

        // Scoreboard
        nested_card(ui, theme, 14.0, 10, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Счёт: {}", self.score))
                        .font(font_mono_bold(14.0))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Рекорд: {}", records.block_blast_best))
                            .font(font_mono(13.0))
                            .color(theme.accent),
                    );
                });
            });
        });
        ui.add_space(10.0);

        // 8x8 Board
        let cell_sz = 38.0;
        let gap = 4.0;
        let board_px = cell_sz * 8.0 + gap * 7.0;
        let active_idx = self.dragging.or(self.selected);

        let mut hover_cell: Option<(i32, i32)> = None;
        let mut board_rect_saved = Rect::NOTHING;

        ui.vertical_centered(|ui| {
            let (board_rect, board_resp) =
                ui.allocate_exact_size(vec2(board_px, board_px), Sense::click_and_drag());
            board_rect_saved = board_rect;
            let painter = ui.painter();

            // Compute hovered anchor cell if pointer is over board
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                if board_rect.contains(pos) {
                    let step = cell_sz + gap;
                    let col = ((pos.x - board_rect.left()) / step).floor() as i32;
                    let row = ((pos.y - board_rect.top()) / step).floor() as i32;
                    if (0..8).contains(&row) && (0..8).contains(&col) {
                        if let Some(idx) = active_idx {
                            if let Some(piece) = &self.tray[idx] {
                                let (h, w) = piece.bounds();
                                let r0 = (row - h / 2).clamp(0, 8 - h);
                                let c0 = (col - w / 2).clamp(0, 8 - w);
                                hover_cell = Some((r0, c0));
                            }
                        }
                    }
                }
            }

            let preview_valid = match (active_idx, hover_cell) {
                (Some(idx), Some((r0, c0))) => self.tray[idx]
                    .as_ref()
                    .is_some_and(|p| self.can_place(p, r0, c0)),
                _ => false,
            };

            // Paint 8x8 cells
            for r in 0..8 {
                for c in 0..8 {
                    let x = board_rect.left() + c as f32 * (cell_sz + gap);
                    let y = board_rect.top() + r as f32 * (cell_sz + gap);
                    let rect = Rect::from_min_size(pos2(x, y), vec2(cell_sz, cell_sz));

                    let mut fill = self.grid[r][c].unwrap_or(theme.card_l2);
                    if self.clear_flash > 0.01
                        && (self.last_cleared_rows[r] || self.last_cleared_cols[c])
                    {
                        fill = lerp_color(fill, theme.accent, self.clear_flash * 0.75);
                    }
                    painter.rect_filled(rect, CornerRadius::same(7), fill);
                }
            }

            // Paint placement preview highlight
            if let (Some(idx), Some((r0, c0))) = (active_idx, hover_cell) {
                if let Some(piece) = &self.tray[idx] {
                    let tint = if preview_valid {
                        Color32::from_rgba_unmultiplied(
                            piece.color.r(),
                            piece.color.g(),
                            piece.color.b(),
                            155,
                        )
                    } else {
                        Color32::from_rgba_unmultiplied(239, 68, 68, 120)
                    };
                    for &(dr, dc) in &piece.cells {
                        let r = r0 + dr;
                        let c = c0 + dc;
                        if (0..8).contains(&r) && (0..8).contains(&c) {
                            let x = board_rect.left() + c as f32 * (cell_sz + gap);
                            let y = board_rect.top() + r as f32 * (cell_sz + gap);
                            let rect = Rect::from_min_size(pos2(x, y), vec2(cell_sz, cell_sz));
                            painter.rect_filled(rect, CornerRadius::same(7), tint);
                        }
                    }
                }
            }

            // Click-to-place when a piece is selected
            if !self.game_over && board_resp.clicked() {
                if let (Some(idx), Some((r0, c0))) = (self.selected, hover_cell) {
                    self.place_piece(idx, r0, c0, records);
                }
            }

            // Drop-to-place when dragging
            if !self.game_over
                && self.dragging.is_some()
                && ui.input(|i| i.pointer.any_released())
            {
                if let (Some(idx), Some((r0, c0))) = (self.dragging, hover_cell) {
                    self.place_piece(idx, r0, c0, records);
                }
                self.dragging = None;
            }
        });

        ui.add_space(12.0);

        // 3-piece tray
        let slot_w = (ui.available_width() - 16.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for i in 0..3 {
                let is_sel = self.selected == Some(i) || self.dragging == Some(i);
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(slot_w, 84.0), Sense::click_and_drag());
                let bg = if is_sel {
                    theme.hover_tint
                } else {
                    theme.card_l2
                };
                ui.painter().rect_filled(rect, CornerRadius::same(14), bg);

                if let Some(piece) = &self.tray[i] {
                    let (h, w) = piece.bounds();
                    let mini = 16.0;
                    let mgap = 2.0;
                    let pw = w as f32 * mini + (w - 1).max(0) as f32 * mgap;
                    let ph = h as f32 * mini + (h - 1).max(0) as f32 * mgap;
                    let start = pos2(
                        rect.center().x - pw * 0.5,
                        rect.center().y - ph * 0.5,
                    );
                    for &(dr, dc) in &piece.cells {
                        let cr = Rect::from_min_size(
                            pos2(
                                start.x + dc as f32 * (mini + mgap),
                                start.y + dr as f32 * (mini + mgap),
                            ),
                            vec2(mini, mini),
                        );
                        ui.painter()
                            .rect_filled(cr, CornerRadius::same(4), piece.color);
                    }

                    if !self.game_over {
                        if resp.drag_started() {
                            self.dragging = Some(i);
                            self.selected = Some(i);
                        } else if resp.clicked() {
                            self.selected = if self.selected == Some(i) {
                                None
                            } else {
                                Some(i)
                            };
                        }
                    }
                }
            }
        });

        // Game Over overlay
        if self.game_over {
            ui.add_space(10.0);
            nested_card(ui, theme, 14.0, 12, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Игра окончена!")
                                .font(font_body_sb(14.0))
                                .color(theme.danger),
                        );
                        ui.label(
                            RichText::new("Нет доступных ходов для оставшихся фигур.")
                                .font(font_body(11.5))
                                .color(theme.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if accent_pill_button(ui, theme, "Играть снова", vec2(130.0, 34.0))
                            .clicked()
                        {
                            self.reset();
                        }
                    });
                });
            });
        } else {
            let _ = board_rect_saved;
        }
    }
}

// ============================================================================
// 2. SNAKE (Canvas / Painter)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn opposite(self) -> Self {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

const SNAKE_GRID: i32 = 18;

struct SnakeGame {
    body: VecDeque<(i32, i32)>,
    dir: Dir,
    pending_dir: Dir,
    food: (i32, i32),
    score: u32,
    game_over: bool,
    last_tick: Option<f64>,
    rng: FastRng,
}

impl SnakeGame {
    fn new() -> Self {
        let mut s = Self {
            body: VecDeque::new(),
            dir: Dir::Right,
            pending_dir: Dir::Right,
            food: (12, 9),
            score: 0,
            game_over: false,
            last_tick: None,
            rng: FastRng::new(),
        };
        s.reset();
        s
    }

    fn reset(&mut self) {
        self.body.clear();
        self.body.push_back((9, 9));
        self.body.push_back((8, 9));
        self.body.push_back((7, 9));
        self.dir = Dir::Right;
        self.pending_dir = Dir::Right;
        self.score = 0;
        self.game_over = false;
        self.last_tick = None;
        self.spawn_food();
    }

    fn spawn_food(&mut self) {
        for _ in 0..200 {
            let x = self.rng.gen_range(SNAKE_GRID as usize) as i32;
            let y = self.rng.gen_range(SNAKE_GRID as usize) as i32;
            if !self.body.contains(&(x, y)) {
                self.food = (x, y);
                return;
            }
        }
    }

    fn set_dir(&mut self, next: Dir) {
        if next != self.dir.opposite() {
            self.pending_dir = next;
        }
    }

    fn tick(&mut self, records: &mut MinigameRecords) {
        if self.game_over {
            return;
        }
        self.dir = self.pending_dir;
        let Some(&(hx, hy)) = self.body.front() else {
            return;
        };
        let (nx, ny) = match self.dir {
            Dir::Up => (hx, hy - 1),
            Dir::Down => (hx, hy + 1),
            Dir::Left => (hx - 1, hy),
            Dir::Right => (hx + 1, hy),
        };

        // Wall or self collision
        if !(0..SNAKE_GRID).contains(&nx)
            || !(0..SNAKE_GRID).contains(&ny)
            || self.body.contains(&(nx, ny))
        {
            self.game_over = true;
            return;
        }

        self.body.push_front((nx, ny));
        if (nx, ny) == self.food {
            self.score += 10;
            if self.score > records.snake_best {
                records.snake_best = self.score;
                save_records(records);
            }
            self.spawn_food();
        } else {
            self.body.pop_back();
        }
    }

    fn render(&mut self, ui: &mut Ui, theme: &ThemePalette, records: &mut MinigameRecords) {
        // Keyboard controls (Arrows + WASD) — active ONLY while Snake modal is rendered
        ui.input(|i| {
            if i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::W) {
                self.set_dir(Dir::Up);
            } else if i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::S) {
                self.set_dir(Dir::Down);
            } else if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::A) {
                self.set_dir(Dir::Left);
            } else if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::D) {
                self.set_dir(Dir::Right);
            }
        });

        // Speed increases smoothly with score (155ms -> 70ms)
        if !self.game_over {
            let now = ui.input(|i| i.time);
            let step_sec = (0.155 - (self.score as f64 / 10.0) * 0.004).max(0.070);
            match self.last_tick {
                None => self.last_tick = Some(now),
                Some(prev) if now - prev >= step_sec => {
                    self.last_tick = Some(now);
                    self.tick(records);
                }
                _ => {}
            }
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }

        // Scoreboard
        nested_card(ui, theme, 14.0, 10, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Счёт: {}", self.score))
                        .font(font_mono_bold(14.0))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Рекорд: {}", records.snake_best))
                            .font(font_mono(13.0))
                            .color(theme.accent),
                    );
                });
            });
        });
        ui.add_space(10.0);

        // Canvas
        let cell = 19.0;
        let canvas_sz = cell * SNAKE_GRID as f32;
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(canvas_sz, canvas_sz), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(14), theme.card_l2);

            // Subtle grid dots
            let dot_col = Color32::from_rgba_unmultiplied(255, 255, 255, 16);
            for gx in 0..SNAKE_GRID {
                for gy in 0..SNAKE_GRID {
                    let cx = rect.left() + (gx as f32 + 0.5) * cell;
                    let cy = rect.top() + (gy as f32 + 0.5) * cell;
                    painter.circle_filled(pos2(cx, cy), 1.0, dot_col);
                }
            }

            // Food
            let fx = rect.left() + (self.food.0 as f32 + 0.5) * cell;
            let fy = rect.top() + (self.food.1 as f32 + 0.5) * cell;
            painter.circle_filled(pos2(fx, fy), cell * 0.36, theme.warn);

            // Snake segments
            let len = self.body.len().max(1);
            for (idx, &(sx, sy)) in self.body.iter().enumerate() {
                let seg = Rect::from_min_size(
                    pos2(rect.left() + sx as f32 * cell + 1.5, rect.top() + sy as f32 * cell + 1.5),
                    vec2(cell - 3.0, cell - 3.0),
                );
                let t = idx as f32 / len as f32;
                let col = if idx == 0 {
                    theme.accent
                } else {
                    lerp_color(theme.accent, theme.accent_dot, t * 0.55)
                };
                painter.rect_filled(seg, CornerRadius::same(5), col);
            }

            // Game Over overlay on canvas
            if self.game_over {
                painter.rect_filled(
                    rect,
                    CornerRadius::same(14),
                    Color32::from_rgba_unmultiplied(12, 14, 18, 185),
                );
                painter.text(
                    Pos2::new(rect.center().x, rect.center().y - 14.0),
                    Align2::CENTER_CENTER,
                    "Game Over",
                    font_display(22.0),
                    theme.danger,
                );
                painter.text(
                    Pos2::new(rect.center().x, rect.center().y + 14.0),
                    Align2::CENTER_CENTER,
                    format!("Счёт: {}", self.score),
                    font_mono_bold(14.0),
                    theme.text_primary,
                );
            }
        });

        ui.add_space(10.0);

        // On-screen clickable D-pad + Restart
        if self.game_over {
            ui.vertical_centered(|ui| {
                if accent_pill_button(ui, theme, "Играть снова", vec2(170.0, 36.0)).clicked() {
                    self.reset();
                }
            });
        } else {
            ui.vertical_centered(|ui| {
                if glass_pill_button(ui, theme, "↑", vec2(44.0, 30.0)).clicked() {
                    self.set_dir(Dir::Up);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let pad = ((ui.available_width() - 144.0) * 0.5).max(0.0);
                    ui.add_space(pad);
                    if glass_pill_button(ui, theme, "←", vec2(44.0, 30.0)).clicked() {
                        self.set_dir(Dir::Left);
                    }
                    if glass_pill_button(ui, theme, "↓", vec2(44.0, 30.0)).clicked() {
                        self.set_dir(Dir::Down);
                    }
                    if glass_pill_button(ui, theme, "→", vec2(44.0, 30.0)).clicked() {
                        self.set_dir(Dir::Right);
                    }
                });
            });
        }
    }
}

// ============================================================================
// 3. CALCULATOR (Mouse + Scoped Keyboard)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum CalcOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl CalcOp {
    fn symbol(self) -> &'static str {
        match self {
            CalcOp::Add => "+",
            CalcOp::Sub => "−",
            CalcOp::Mul => "×",
            CalcOp::Div => "÷",
        }
    }
}

struct CalculatorState {
    display: String,
    accumulator: Option<f64>,
    pending_op: Option<CalcOp>,
    reset_next: bool,
    history: String,
}

impl Default for CalculatorState {
    fn default() -> Self {
        Self {
            display: "0".to_string(),
            accumulator: None,
            pending_op: None,
            reset_next: false,
            history: String::new(),
        }
    }
}

impl CalculatorState {
    fn input_digit(&mut self, d: char) {
        if self.reset_next || self.display == "0" || self.display == "Ошибка" {
            self.display = d.to_string();
            self.reset_next = false;
        } else if self.display.len() < 16 {
            self.display.push(d);
        }
    }

    fn input_dot(&mut self) {
        if self.reset_next || self.display == "Ошибка" {
            self.display = "0.".to_string();
            self.reset_next = false;
        } else if !self.display.contains('.') {
            self.display.push('.');
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn backspace(&mut self) {
        if self.reset_next || self.display == "Ошибка" {
            self.display = "0".to_string();
            self.reset_next = false;
            return;
        }
        self.display.pop();
        if self.display.is_empty() || self.display == "-" {
            self.display = "0".to_string();
        }
    }

    fn toggle_sign(&mut self) {
        if let Ok(v) = self.display.parse::<f64>() {
            self.display = format_calc(-v);
        }
    }

    fn percent(&mut self) {
        if let Ok(v) = self.display.parse::<f64>() {
            self.display = format_calc(v / 100.0);
        }
    }

    fn apply_op(&mut self, op: CalcOp) {
        let cur = self.display.parse::<f64>().unwrap_or(0.0);
        if let (Some(acc), Some(prev)) = (self.accumulator, self.pending_op) {
            if !self.reset_next {
                if let Some(res) = eval_op(acc, cur, prev) {
                    self.accumulator = Some(res);
                    self.display = format_calc(res);
                } else {
                    self.display = "Ошибка".to_string();
                    self.accumulator = None;
                    self.pending_op = None;
                    self.reset_next = true;
                    return;
                }
            }
        } else {
            self.accumulator = Some(cur);
        }
        self.pending_op = Some(op);
        self.reset_next = true;
        if let Some(acc) = self.accumulator {
            self.history = format!("{} {}", format_calc(acc), op.symbol());
        }
    }

    fn equals(&mut self) {
        let cur = self.display.parse::<f64>().unwrap_or(0.0);
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            self.history = format!("{} {} {} =", format_calc(acc), op.symbol(), format_calc(cur));
            if let Some(res) = eval_op(acc, cur, op) {
                self.display = format_calc(res);
                self.accumulator = None;
                self.pending_op = None;
                self.reset_next = true;
            } else {
                self.display = "Ошибка".to_string();
                self.accumulator = None;
                self.pending_op = None;
                self.reset_next = true;
            }
        }
    }

    fn handle_keyboard(&mut self, ui: &Ui) {
        let events = ui.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    for ch in t.chars() {
                        match ch {
                            '0'..='9' => self.input_digit(ch),
                            '.' | ',' => self.input_dot(),
                            '+' => self.apply_op(CalcOp::Add),
                            '-' => self.apply_op(CalcOp::Sub),
                            '*' => self.apply_op(CalcOp::Mul),
                            '/' => self.apply_op(CalcOp::Div),
                            '%' => self.percent(),
                            '=' => self.equals(),
                            _ => {}
                        }
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    ..
                } => match key {
                    Key::Enter => self.equals(),
                    Key::Backspace => self.backspace(),
                    Key::Delete | Key::Escape => self.clear(),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn render(&mut self, ui: &mut Ui, theme: &ThemePalette) {
        // Keyboard input active ONLY while calculator modal is open
        self.handle_keyboard(ui);

        // Glass display
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.label(
                    RichText::new(if self.history.is_empty() {
                        " "
                    } else {
                        &self.history
                    })
                    .font(font_mono(11.5))
                    .color(theme.text_muted),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(&self.display)
                        .font(font_mono_bold(26.0))
                        .color(theme.text_primary),
                );
            });
        });
        ui.add_space(12.0);

        let gap = 8.0;
        let bw = ((ui.available_width() - gap * 3.0) / 4.0).floor();
        let bh = 44.0;

        let rows: [[(&str, bool); 4]; 5] = [
            [("C", false), ("⌫", false), ("%", false), ("÷", false)],
            [("7", false), ("8", false), ("9", false), ("×", false)],
            [("4", false), ("5", false), ("6", false), ("−", false)],
            [("1", false), ("2", false), ("3", false), ("+", false)],
            [("+/-", false), ("0", false), (".", false), ("=", true)],
        ];

        for (r_idx, row) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (c_idx, &(label, is_accent)) in row.iter().enumerate() {
                    let _ = (r_idx, c_idx);
                    let clicked = if is_accent {
                        accent_pill_button(ui, theme, label, vec2(bw, bh)).clicked()
                    } else {
                        glass_pill_button(ui, theme, label, vec2(bw, bh)).clicked()
                    };
                    if clicked {
                        match label {
                            "C" => self.clear(),
                            "⌫" => self.backspace(),
                            "%" => self.percent(),
                            "+/-" => self.toggle_sign(),
                            "÷" => self.apply_op(CalcOp::Div),
                            "×" => self.apply_op(CalcOp::Mul),
                            "−" => self.apply_op(CalcOp::Sub),
                            "+" => self.apply_op(CalcOp::Add),
                            "." => self.input_dot(),
                            "=" => self.equals(),
                            s if s.len() == 1 => {
                                if let Some(ch) = s.chars().next() {
                                    self.input_digit(ch);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            });
            ui.add_space(gap);
        }
    }
}

fn eval_op(a: f64, b: f64, op: CalcOp) -> Option<f64> {
    let res = match op {
        CalcOp::Add => a + b,
        CalcOp::Sub => a - b,
        CalcOp::Mul => a * b,
        CalcOp::Div => {
            if b.abs() < 1e-12 {
                return None;
            }
            a / b
        }
    };
    if res.is_finite() { Some(res) } else { None }
}

fn format_calc(v: f64) -> String {
    if v.abs() < 1e-12 {
        return "0".to_string();
    }
    let s = format!("{:.10}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}
