use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Id, Order, Pos2, Rect, Response, ScrollArea,
    Sense, Shape, TextEdit, Ui, Vec2, pos2, vec2,
};

use crate::icons::{IconKind, paint_icon};
use crate::theme::{ThemePalette, font_body, font_body_sb, font_display_bold, font_mono, font_mono_bold};

#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| -> u8 {
        ((x as f32) + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}

/// Level-1 dense frosted glass container (`rgba(22, 24, 29, 0.86)`), single filled rect (`Stroke::NONE`).
pub fn frosted_card<R>(
    ui: &mut Ui,
    theme: &ThemePalette,
    radius: f32,
    padding: i8,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    glass_surface(ui, theme.card_l1, radius, padding, add_contents)
}

/// Level-2 nested frosted glass container (`rgba(30, 33, 40, 0.90)`), single filled rect (`Stroke::NONE`).
pub fn nested_card<R>(
    ui: &mut Ui,
    theme: &ThemePalette,
    radius: f32,
    padding: i8,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    glass_surface(ui, theme.card_l2, radius, padding, add_contents)
}

fn glass_surface<R>(
    ui: &mut Ui,
    fill: Color32,
    radius: f32,
    padding: i8,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let bg_idx = ui.painter().add(Shape::Noop);
    let resp = egui::Frame::NONE
        .inner_margin(egui::Margin::same(padding))
        .show(ui, |ui| add_contents(ui));

    let cr = CornerRadius::same(radius.round() as u8);
    ui.painter()
        .set(bg_idx, Shape::rect_filled(resp.response.rect, cr, fill));
    resp.inner
}

/// Emerald pill button (`#10B981`, `#05140E` text), smooth hover animation, `Stroke::NONE`.
pub fn accent_pill_button(
    ui: &mut Ui,
    theme: &ThemePalette,
    label: &str,
    size: Vec2,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.14);
    let bg = lerp_color(theme.accent, theme.accent_dot, hover_t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_body_sb(14.0),
        theme.on_accent,
    );
    resp
}

/// Muted emerald pill button (`#1D4D3E`, `#ECFDF5` text), smooth hover, `Stroke::NONE` (`Отключить` / `ОК`).
pub fn muted_pill_button(
    ui: &mut Ui,
    theme: &ThemePalette,
    label: &str,
    font: FontId,
    size: Vec2,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.14);
    let bg = lerp_color(theme.muted_btn_bg, theme.muted_btn_hover, hover_t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        theme.muted_btn_fg,
    );
    resp
}

/// Dense frosted glass pill button (`rgba(36, 40, 48, 0.92)`), smooth hover, `Stroke::NONE`.
pub fn glass_pill_button(
    ui: &mut Ui,
    theme: &ThemePalette,
    label: &str,
    size: Vec2,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.14);
    let bg = lerp_color(theme.control_bg, theme.card_hover, hover_t);
    let fg = lerp_color(theme.text_secondary, theme.text_primary, hover_t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_body(12.5),
        fg,
    );
    resp
}

/// Circular frosted glass icon button with smooth hover color interpolation (`Stroke::NONE`).
pub fn circle_glass_button(
    ui: &mut Ui,
    theme: &ThemePalette,
    id: Id,
    diameter: f32,
    icon: IconKind,
    icon_color: Color32,
    base_fill: Option<Color32>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), resp.hovered(), 0.14);
    let normal = base_fill.unwrap_or(theme.control_bg);
    let fill = lerp_color(normal, theme.card_hover, hover_t);
    ui.painter()
        .circle_filled(rect.center(), diameter * 0.5, fill);
    let inset = (diameter * 0.27).round();
    paint_icon(ui.painter(), rect.shrink(inset), icon, icon_color);
    resp
}

/// Borderless dark-glass singleline input (`rgba(14, 16, 20, 0.85)`, `radius: 12`, `Stroke::NONE`).
pub fn glass_text_edit(
    ui: &mut Ui,
    theme: &ThemePalette,
    text: &mut String,
    hint: &str,
    width: f32,
    height: f32,
) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let resp = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let inner_w = (width - 24.0).max(60.0);
            let inner_h = (height - 16.0).max(18.0);
            ui.add_sized(
                [inner_w, inner_h],
                TextEdit::singleline(text)
                    .frame(false)
                    .hint_text(hint)
                    .font(font_body(13.0))
                    .text_color(theme.text_primary),
            );
        });
    let r = resp.response.rect;
    ui.painter().set(
        bg_idx,
        Shape::rect_filled(r, CornerRadius::same(12), theme.input_bg),
    );
}

/// Slim emerald toggle switch (`42x24px`, `#10B981` active / `#323640` inactive, smooth knob, `Stroke::NONE`).
pub fn toggle_switch(ui: &mut Ui, id: Id, theme: &ThemePalette, on: bool) -> Response {
    let size = vec2(42.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let pos_t = ui.ctx().animate_bool_with_time(id, on, 0.18);

    let track = lerp_color(theme.toggle_off, theme.accent, pos_t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), track);

    let knob_x = rect.left() + 12.0 + pos_t * (size.x - 24.0);
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), 8.5, Color32::WHITE);
    resp
}

/// Borderless animated multi-option glass pill slider (`Stroke::NONE`).
pub fn pill_switch<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: Id,
    theme: &ThemePalette,
    options: &[(T, &str)],
    current: T,
    width: f32,
) -> Option<T> {
    if options.is_empty() {
        return None;
    }
    let height = 34.0;
    let w = width.min(ui.available_width()).max(160.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());

    let selected_idx = options
        .iter()
        .position(|(v, _)| *v == current)
        .unwrap_or(0);
    // Exponential smoothing with real frame dt; repaint every frame until it settles.
    let pos_id = id.with("pill-pos");
    let target_pos = selected_idx as f32;
    let ctx = ui.ctx().clone();
    let mut cur_pos = ctx.data(|d| d.get_temp::<f32>(pos_id)).unwrap_or(target_pos);
    let frame_dt = ctx.input(|i| i.unstable_dt).min(0.05);
    if (target_pos - cur_pos).abs() > 0.001 {
        cur_pos += (target_pos - cur_pos) * (1.0 - (-frame_dt * 22.0).exp());
        if (target_pos - cur_pos).abs() > 0.001 {
            ctx.request_repaint();
        } else {
            cur_pos = target_pos;
        }
    } else {
        cur_pos = target_pos;
    }
    ctx.data_mut(|d| d.insert_temp(pos_id, cur_pos));
    let anim_idx = cur_pos;

    let radius = CornerRadius::same((height * 0.5) as u8);
    ui.painter().rect_filled(rect, radius, theme.pill_track);

    let pad = 3.0;
    let seg_w = (rect.width() - pad * 2.0) / options.len() as f32;
    let thumb_rect = Rect::from_min_size(
        pos2(rect.left() + pad + anim_idx * seg_w, rect.top() + pad),
        vec2(seg_w, height - pad * 2.0),
    );
    ui.painter()
        .rect_filled(thumb_rect, CornerRadius::same(255), theme.accent);

    let mut chosen = None;
    for (i, (val, label)) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            pos2(rect.left() + pad + i as f32 * seg_w, rect.top()),
            vec2(seg_w, height),
        );
        let resp = ui.interact(seg_rect, id.with(i), Sense::click());
        if resp.clicked() && *val != current {
            chosen = Some(*val);
        }
        let text_col = if i == selected_idx {
            theme.on_accent
        } else if resp.hovered() {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            font_body_sb(12.5),
            text_col,
        );
    }
    chosen
}

/// Frosted Glass rounded slider with emerald progress fill and percentage badge (`Stroke::NONE`).
pub fn frosted_slider(
    ui: &mut Ui,
    id: Id,
    theme: &ThemePalette,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    width: f32,
) -> bool {
    let mut changed = false;
    let total_w = width.min(ui.available_width()).max(140.0);
    let badge_w = 48.0;
    let gap = 10.0;
    let track_w = (total_w - badge_w - gap).max(72.0);
    let min_v = *range.start() as f32;
    let max_v = (*range.end()).max(*range.start() + 1) as f32;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let (rect, resp) = ui.allocate_exact_size(vec2(track_w, 26.0), Sense::click_and_drag());

        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let t = ((pos.x - rect.left() - 8.0) / (track_w - 16.0)).clamp(0.0, 1.0);
                let next = (min_v + t * (max_v - min_v)).round().clamp(min_v, max_v) as u8;
                if next != *value {
                    *value = next;
                    changed = true;
                }
            }
        }

        let norm = ((*value as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
        let cy = rect.center().y;
        let bar_rect =
            Rect::from_min_max(pos2(rect.left(), cy - 4.0), pos2(rect.right(), cy + 4.0));
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(4), theme.pill_track);

        let knob_x = rect.left() + 8.0 + norm * (track_w - 16.0);
        let fill_rect = Rect::from_min_max(
            bar_rect.min,
            pos2(knob_x.clamp(bar_rect.left() + 4.0, bar_rect.right()), bar_rect.max.y),
        );
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(4), theme.accent);

        let active_t = ui.ctx().animate_bool_with_time(
            id.with("thumb-hover"),
            resp.hovered() || resp.dragged(),
            0.12,
        );
        let knob_r = 7.2 + 1.4 * active_t;
        ui.painter()
            .circle_filled(pos2(knob_x, cy), knob_r, Color32::WHITE);

        let (badge_rect, _) = ui.allocate_exact_size(vec2(badge_w, 26.0), Sense::hover());
        ui.painter()
            .rect_filled(badge_rect, CornerRadius::same(13), theme.control_bg);
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            format!("{}%", *value),
            font_mono(12.0),
            theme.text_primary,
        );
    });
    changed
}

/// Borderless Frosted Glass dropdown menu (`Stroke::NONE`, `Shadow::NONE`, guaranteed visible item labels).
pub fn frosted_dropdown<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: Id,
    theme: &ThemePalette,
    current: T,
    options: &[(T, &str)],
    width: f32,
) -> Option<T> {
    if options.is_empty() {
        return None;
    }
    let w = width.min(ui.available_width()).max(140.0);
    let current_label = options
        .iter()
        .find(|(v, _)| *v == current)
        .map(|(_, l)| *l)
        .unwrap_or(options[0].1);

    let (btn_rect, btn_resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let open_id = id.with("open");
    let mut is_open = ui.ctx().data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let mut just_opened = false;
    if btn_resp.clicked() {
        is_open = !is_open;
        if is_open {
            just_opened = true;
        }
    }

    let hover_t = ui.ctx().animate_bool_with_time(
        id.with("btn-hover"),
        btn_resp.hovered() || is_open,
        0.14,
    );
    let btn_bg = lerp_color(theme.control_bg, theme.card_hover, hover_t);
    ui.painter()
        .rect_filled(btn_rect, CornerRadius::same(12), btn_bg);

    let text_rect = Rect::from_min_max(
        pos2(btn_rect.left() + 12.0, btn_rect.top()),
        pos2((btn_rect.right() - 28.0).max(btn_rect.left() + 20.0), btn_rect.bottom()),
    );
    ui.painter().with_clip_rect(text_rect).text(
        pos2(text_rect.left(), btn_rect.center().y),
        Align2::LEFT_CENTER,
        current_label,
        font_body_sb(12.5),
        theme.text_primary,
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(btn_rect.right() - 16.0, btn_rect.center().y), vec2(12.0, 12.0)),
        IconKind::ChevronDown,
        theme.text_muted,
    );

    let mut chosen = None;
    if is_open {
        let item_h = 32.0;
        let pad = 6.0;
        let content_h = (options.len() as f32) * item_h + ((options.len().saturating_sub(1)) as f32) * 2.0;
        let pop_h = (content_h + pad * 2.0).min(260.0 + pad * 2.0);
        let screen = ui.ctx().screen_rect();
        let open_above = btn_rect.bottom() + 6.0 + pop_h > screen.bottom() - 12.0
            && btn_rect.top() - 6.0 - pop_h >= screen.top() + 12.0;
        let pop_y = if open_above {
            btn_rect.top() - 6.0 - pop_h
        } else {
            btn_rect.bottom() + 6.0
        };
        let pop_x = btn_rect.left().min(screen.right() - w - 12.0).max(screen.left() + 12.0);
        let mut popup_rect = Rect::from_min_size(pos2(pop_x, pop_y), vec2(w, pop_h));

        let area_resp = egui::Area::new(id.with("popup-area"))
            .order(Order::Foreground)
            .fixed_pos(pos2(pop_x, pop_y))
            .show(ui.ctx(), |ui| {
                let bg_idx = ui.painter().add(Shape::Noop);
                let frame_resp = egui::Frame::NONE
                    .inner_margin(egui::Margin::same(pad as i8))
                    .show(ui, |ui| {
                        ui.set_width((w - pad * 2.0).max(120.0));
                        ScrollArea::vertical()
                            .id_salt(id.with("popup-scroll"))
                            .max_height(260.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (idx, (val, label)) in options.iter().enumerate() {
                                    let is_sel = *val == current;
                                    let row_w = ui.available_width();
                                    let (row_r, row_resp) =
                                        ui.allocate_exact_size(vec2(row_w, item_h), Sense::click());
                                    let row_hover = ui.ctx().animate_bool_with_time(
                                        id.with(("opt-hover", idx)),
                                        row_resp.hovered(),
                                        0.12,
                                    );
                                    let row_bg = if is_sel {
                                        lerp_color(theme.row_selected, theme.card_hover, row_hover * 0.4)
                                    } else {
                                        lerp_color(Color32::TRANSPARENT, theme.card_hover, row_hover)
                                    };
                                    ui.painter()
                                        .rect_filled(row_r, CornerRadius::same(10), row_bg);

                                    if is_sel {
                                        ui.painter().circle_filled(
                                            pos2(row_r.left() + 12.0, row_r.center().y),
                                            3.0,
                                            theme.accent,
                                        );
                                    }
                                    ui.painter().text(
                                        pos2(row_r.left() + if is_sel { 22.0 } else { 12.0 }, row_r.center().y),
                                        Align2::LEFT_CENTER,
                                        *label,
                                        if is_sel {
                                            font_body_sb(12.5)
                                        } else {
                                            font_body(12.5)
                                        },
                                        theme.text_primary,
                                    );

                                    if row_resp.clicked() {
                                        chosen = Some(*val);
                                    }
                                }
                            });
                    });
                popup_rect = frame_resp.response.rect;
                ui.painter().set(
                    bg_idx,
                    Shape::rect_filled(popup_rect, CornerRadius::same(14), theme.modal_bg),
                );
            });
        popup_rect = area_resp.response.rect;

        let close_requested = chosen.is_some()
            || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
            || (!just_opened
                && ui.ctx().input(|i| {
                    if i.pointer.any_pressed() {
                        i.pointer
                            .interact_pos()
                            .is_some_and(|p| !popup_rect.contains(p) && !btn_rect.contains(p))
                    } else {
                        false
                    }
                }));
        if close_requested {
            is_open = false;
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(open_id, is_open));
    chosen
}

#[derive(Clone)]
struct OdoSlotState {
    prev_text: String,
    curr_text: String,
    prev_val: u64,
    curr_val: u64,
    dir: f32,
    changed_at: f64,
}

static ODO_STATE: OnceLock<Mutex<HashMap<Id, OdoSlotState>>> = OnceLock::new();

/// Frame-rate independent EMA interpolator for numeric counters (latency ms, speeds, byte totals).
pub fn smooth_u64(ctx: &egui::Context, id: Id, target: u64, speed: f64) -> u64 {
    let dt = ctx.input(|i| i.unstable_dt).min(0.05) as f64;
    let target_f = target as f64;
    let mut cur = ctx.data(|d| d.get_temp::<f64>(id)).unwrap_or(target_f);
    if (target_f - cur).abs() > 0.8 {
        cur += (target_f - cur) * (1.0 - (-dt * speed).exp());
        ctx.request_repaint();
    } else {
        cur = target_f;
    }
    ctx.data_mut(|d| d.insert_temp(id, cur));
    cur.round().max(0.0) as u64
}

#[allow(dead_code)]
pub fn odometer_text(
    ui: &mut Ui,
    id: Id,
    text: &str,
    numeric_val: u64,
    font: FontId,
    color: Color32,
) {
    let now = ui.ctx().input(|i| i.time);
    const ANIM_DUR: f64 = 0.24;

    let map = ODO_STATE.get_or_init(|| Mutex::new(HashMap::new()));
    let (prev_text, dir, t_norm) = {
        let mut guard = map.lock().expect("odometer mutex");
        let st = guard.entry(id).or_insert_with(|| OdoSlotState {
            prev_text: text.to_string(),
            curr_text: text.to_string(),
            prev_val: numeric_val,
            curr_val: numeric_val,
            dir: -1.0,
            changed_at: -10.0,
        });
        if st.curr_text != text {
            st.prev_text = st.curr_text.clone();
            st.prev_val = st.curr_val;
            st.curr_text = text.to_string();
            st.curr_val = numeric_val;
            st.dir = if numeric_val >= st.prev_val { -1.0 } else { 1.0 };
            st.changed_at = now;
        }
        let elapsed = (now - st.changed_at).max(0.0);
        let progress = (elapsed / ANIM_DUR).clamp(0.0, 1.0) as f32;
        (st.prev_text.clone(), st.dir, progress)
    };

    if t_norm < 1.0 {
        ui.ctx().request_repaint();
    }
    let ease = 1.0 - (1.0 - t_norm).powi(3);

    let char_w = font.size * 0.60;
    let line_h = font.size * 1.30;
    let total_w = (text.chars().count() as f32 * char_w).max(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, line_h), Sense::hover());

    let prev_chars: Vec<char> = prev_text.chars().collect();
    let curr_chars: Vec<char> = text.chars().collect();
    let prev_offset = prev_chars.len() as isize - curr_chars.len() as isize;

    for (idx, &ch) in curr_chars.iter().enumerate() {
        let p_idx = idx as isize + prev_offset;
        let prev_ch = if p_idx >= 0 && (p_idx as usize) < prev_chars.len() {
            prev_chars[p_idx as usize]
        } else {
            ch
        };

        let cell = Rect::from_min_size(
            pos2(rect.left() + idx as f32 * char_w, rect.top()),
            vec2(char_w + 1.0, line_h),
        );

        if prev_ch == ch || t_norm >= 1.0 || !ch.is_ascii_digit() {
            ui.painter().text(
                cell.center(),
                Align2::CENTER_CENTER,
                ch.to_string(),
                font.clone(),
                color,
            );
        } else {
            let clipped = ui.painter().with_clip_rect(cell);
            let slide = line_h * 0.85;
            let old_y = cell.center().y + dir * ease * slide;
            let new_y = cell.center().y - dir * (1.0 - ease) * slide;
            let old_alpha = ((color.a() as f32) * (1.0 - ease)) as u8;
            let new_alpha = ((color.a() as f32) * (0.25 + 0.75 * ease)).min(255.0) as u8;

            clipped.text(
                pos2(cell.center().x, old_y),
                Align2::CENTER_CENTER,
                prev_ch.to_string(),
                font.clone(),
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), old_alpha),
            );
            clipped.text(
                pos2(cell.center().x, new_y),
                Align2::CENTER_CENTER,
                ch.to_string(),
                font.clone(),
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), new_alpha),
            );
        }
    }
}

pub fn smooth_progress_bar(
    ui: &mut Ui,
    id: Id,
    theme: &ThemePalette,
    fraction: f32,
    fill_color: Color32,
    height: f32,
) {
    let w = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    let f = ui
        .ctx()
        .animate_value_with_time(id, fraction.clamp(0.0, 1.0), 0.25);

    let rad = CornerRadius::same((height * 0.5).round() as u8);
    ui.painter().rect_filled(rect, rad, theme.item_surface);
    if f > 0.005 {
        let fill_w = (rect.width() * f).max(height);
        let fill_rect = Rect::from_min_size(rect.min, vec2(fill_w.min(rect.width()), height));
        ui.painter().rect_filled(fill_rect, rad, fill_color);
    }
}

pub fn format_rate(bps: u64) -> String {
    if bps >= 1024 * 1024 {
        format!("{:.1} МБ/с", bps as f64 / (1024.0 * 1024.0))
    } else if bps >= 1024 {
        format!("{:.0} КБ/с", bps as f64 / 1024.0)
    } else {
        format!("{bps} Б/с")
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} ГБ", b / GB)
    } else if b >= MB {
        format!("{:.1} МБ", b / MB)
    } else if b >= KB {
        format!("{:.0} КБ", b / KB)
    } else {
        format!("{bytes} Б")
    }
}

pub fn format_duration(secs: i64) -> String {
    let s = secs.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    format!("{h:02}:{m:02}:{sec:02}")
}

#[derive(Clone)]
pub struct AnnouncementData {
    pub id: String,
    pub eyebrow: String,
    pub title: String,
    pub description: String,
    pub items: Vec<String>,
    pub footer_version: String,
}

impl Default for AnnouncementData {
    fn default() -> Self {
        Self {
            id: "v2.0.3-support".to_string(),
            eyebrow: "ДОБРО ПОЖАЛОВАТЬ • V2.0.3 (SUPPORT)".to_string(),
            title: "Remontyash Relay v2.0.3 (support)".to_string(),
            description: "Стабильность, скорость и автообновление (support): универсальные подписки, точный трафик приложений, мгновенный пинг узла и автоустановка релизов.".to_string(),
            items: vec![
                "Совместимость с панелями Mikan, Marzban, Remnawave, 3x-ui, Sing-Box и протоколами TUIC, WireGuard, AnyTLS, SOCKS5.".to_string(),
                "Непрерывный контроль пинга, авто-переключение при сбое и накопительный трафик реальных процессов без потерь.".to_string(),
                "Автоматическое скачивание обновлений внутри приложения с установкой в один клик и быстрый автозапуск Windows.".to_string(),
                "Шестиконечные снежинки и 5-часовые сугробы без сбоев при ресайзе/сворачивании, скользящий сайдбар и безопасный выход из трея.".to_string(),
            ],
            footer_version: "BUILD 2.0.3 (SUPPORT) • THEFUNDER".to_string(),
        }
    }
}

/// Renders the universal Frosted Glass `AnnouncementModal` (`width: 620`, `radius: 26`, `Stroke::NONE`).
pub fn show_announcement_modal(
    ctx: &Context,
    theme: &ThemePalette,
    data: &AnnouncementData,
    open: bool,
) -> bool {
    let anim = ctx.animate_bool_with_time(Id::new("rc-announcement-anim"), open, 0.18);
    if !open && anim <= 0.01 {
        return false;
    }

    let screen = ctx.screen_rect();
    let overlay_col = Color32::from_rgba_unmultiplied(
        theme.modal_overlay.r(),
        theme.modal_overlay.g(),
        theme.modal_overlay.b(),
        ((theme.modal_overlay.a() as f32) * anim) as u8,
    );

    let mut dismissed = false;

    egui::Area::new(Id::new("rc-announcement-overlay"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (ov_rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(ov_rect, CornerRadius::ZERO, overlay_col);

            let scale = 0.96 + 0.04 * anim;
            let card_w = (620.0 * scale).min(screen.width() - 48.0);
            let approx_center = screen.center();

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(Rect::from_center_size(
                    approx_center,
                    vec2(card_w, screen.height() - 48.0),
                )),
                |ui| {
                    ui.vertical_centered(|ui| {
                        let modal_alpha = (theme.modal_bg.a() as f32 * anim).clamp(0.0, 255.0) as u8;
                        let bg = Color32::from_rgba_unmultiplied(
                            theme.modal_bg.r(),
                            theme.modal_bg.g(),
                            theme.modal_bg.b(),
                            modal_alpha,
                        );
                        ui.add_space(((screen.height() - 420.0) * 0.45).max(16.0));

                        let bg_idx = ui.painter().add(Shape::Noop);
                        let resp = egui::Frame::NONE
                            .inner_margin(egui::Margin {
                                left: 36,
                                right: 36,
                                top: 32,
                                bottom: 28,
                            })
                            .show(ui, |ui| {
                                ui.set_width((card_w - 72.0).max(240.0));
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.label(
                                        egui::RichText::new(&data.eyebrow)
                                            .font(font_mono(11.0))
                                            .color(theme.text_modal_meta),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(&data.title)
                                            .font(font_display_bold(26.0))
                                            .color(theme.text_primary),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(&data.description)
                                            .font(font_body(14.0))
                                            .color(theme.text_secondary),
                                    );
                                    ui.add_space(16.0);

                                    for item in &data.items {
                                        let item_idx = ui.painter().add(Shape::Noop);
                                        let item_resp = egui::Frame::NONE
                                            .inner_margin(egui::Margin::symmetric(16, 11))
                                            .show(ui, |ui| {
                                                ui.set_width((card_w - 72.0 - 32.0).max(200.0));
                                                ui.label(
                                                    egui::RichText::new(item)
                                                        .font(font_body(13.0))
                                                        .color(theme.text_primary),
                                                );
                                            });
                                        ui.painter().set(
                                            item_idx,
                                            Shape::rect_filled(
                                                item_resp.response.rect,
                                                CornerRadius::same(14),
                                                theme.item_surface,
                                            ),
                                        );
                                        ui.add_space(8.0);
                                    }

                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&data.footer_version)
                                                .font(font_mono(11.0))
                                                .color(theme.text_modal_footer),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if muted_pill_button(
                                                    ui,
                                                    theme,
                                                    "ОК",
                                                    font_mono_bold(13.0),
                                                    vec2(112.0, 40.0),
                                                )
                                                .clicked()
                                                {
                                                    dismissed = true;
                                                }
                                            },
                                        );
                                    });
                                });
                            });

                        let card_rect = resp.response.rect;
                        ui.painter().set(
                            bg_idx,
                            Shape::rect_filled(card_rect, CornerRadius::same(26), bg),
                        );
                    });
                },
            );
        });

    dismissed
}

pub fn status_dot(ui: &mut Ui, color: Color32) -> Pos2 {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, color);
    r.center()
}
