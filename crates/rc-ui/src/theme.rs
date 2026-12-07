use std::fs;
use std::sync::Arc;

use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId};

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub dark: bool,
    pub bg_base: Color32,
    /// Level-1 dense frosted card (`rgba(22, 24, 29, 0.86)` in Dark).
    pub card_l1: Color32,
    /// Level-2 nested frosted surface (`rgba(30, 33, 40, 0.90)` in Dark).
    pub card_l2: Color32,
    /// Borderless secondary pill buttons / chips / controls (`rgba(36, 40, 48, 0.92)` in Dark).
    pub control_bg: Color32,
    pub card_hover: Color32,
    /// Text inputs surface (`rgba(14, 16, 20, 0.85)` in Dark).
    pub input_bg: Color32,
    /// Protocol pill capsule (`rgba(38, 42, 51, 0.95)` in Dark).
    pub chip_bg: Color32,
    pub chip_fg: Color32,
    /// Selected server row fill (`rgba(16, 185, 129, 0.18)`).
    pub row_selected: Color32,
    /// Sidebar logo container (`#20232A` matte dark).
    pub logo_tile_bg: Color32,
    /// Modal frosted surface (`rgba(22, 24, 29, 0.92)` in Dark).
    pub modal_bg: Color32,
    /// Modal overlay backdrop dim (`rgba(8, 9, 12, 0.68)`).
    pub modal_overlay: Color32,
    /// Bullet row & internal separator surface (`rgba(255, 255, 255, 0.04)`).
    pub item_surface: Color32,
    pub pill_track: Color32,
    pub toggle_off: Color32,
    pub hover_tint: Color32,
    pub close_hover_bg: Color32,
    pub close_icon: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_modal_meta: Color32,
    pub text_modal_footer: Color32,
    pub accent: Color32,
    pub accent_dot: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub muted_btn_bg: Color32,
    pub muted_btn_fg: Color32,
    pub muted_btn_hover: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

impl ThemePalette {
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg_base: Color32::from_rgb(19, 20, 22),
                card_l1: Color32::from_rgba_unmultiplied(22, 24, 29, 219),     // 0.86
                card_l2: Color32::from_rgba_unmultiplied(30, 33, 40, 230),     // 0.90
                control_bg: Color32::from_rgba_unmultiplied(36, 40, 48, 235),  // 0.92
                card_hover: Color32::from_rgba_unmultiplied(44, 49, 58, 242),  // 0.95
                input_bg: Color32::from_rgba_unmultiplied(14, 16, 20, 217),    // 0.85
                chip_bg: Color32::from_rgba_unmultiplied(38, 42, 51, 242),     // 0.95
                chip_fg: Color32::from_rgb(209, 213, 219),                     // #D1D5DB
                row_selected: Color32::from_rgba_unmultiplied(16, 185, 129, 46), // 0.18
                logo_tile_bg: Color32::from_rgb(32, 35, 42),                   // #20232A
                modal_bg: Color32::from_rgba_unmultiplied(22, 24, 29, 235),    // 0.92
                modal_overlay: Color32::from_rgba_unmultiplied(8, 9, 12, 173), // 0.68
                item_surface: Color32::from_rgba_unmultiplied(255, 255, 255, 10), // 0.04
                pill_track: Color32::from_rgba_unmultiplied(20, 22, 28, 230),
                toggle_off: Color32::from_rgb(50, 54, 64),                     // #323640
                hover_tint: Color32::from_rgba_unmultiplied(255, 255, 255, 20), // 0.08
                close_hover_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 56), // 0.22
                close_icon: Color32::from_rgb(248, 113, 113),                  // #F87171
                text_primary: Color32::from_rgb(248, 250, 252),                // #F8FAFC
                text_secondary: Color32::from_rgb(156, 163, 175),              // #9CA3AF
                text_muted: Color32::from_rgb(138, 147, 162),                  // #8A93A2
                text_modal_meta: Color32::from_rgb(138, 147, 162),             // #8A93A2
                text_modal_footer: Color32::from_rgb(107, 114, 128),           // #6B7280
                accent: Color32::from_rgb(16, 185, 129),                       // #10B981
                accent_dot: Color32::from_rgb(52, 211, 153),                   // #34D399
                on_accent: Color32::from_rgb(5, 20, 14),                       // #05140E
                accent_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 36),
                muted_btn_bg: Color32::from_rgb(29, 77, 62),                   // #1D4D3E
                muted_btn_fg: Color32::from_rgb(236, 253, 245),                // #ECFDF5
                muted_btn_hover: Color32::from_rgb(35, 94, 76),
                warn: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(248, 113, 113),
            }
        } else {
            Self {
                dark: false,
                bg_base: Color32::from_rgb(228, 237, 245),
                card_l1: Color32::from_rgba_unmultiplied(248, 250, 252, 224),  // 0.88
                card_l2: Color32::from_rgba_unmultiplied(241, 245, 249, 235),  // 0.92
                control_bg: Color32::from_rgba_unmultiplied(226, 232, 240, 235),
                card_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
                input_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                chip_bg: Color32::from_rgba_unmultiplied(226, 232, 240, 242),
                chip_fg: Color32::from_rgb(51, 65, 85),
                row_selected: Color32::from_rgba_unmultiplied(16, 185, 129, 41),
                logo_tile_bg: Color32::from_rgb(32, 35, 42),
                modal_bg: Color32::from_rgba_unmultiplied(248, 250, 252, 240),
                modal_overlay: Color32::from_rgba_unmultiplied(15, 23, 42, 130),
                item_surface: Color32::from_rgba_unmultiplied(15, 23, 42, 14),
                pill_track: Color32::from_rgba_unmultiplied(203, 213, 225, 220),
                toggle_off: Color32::from_rgb(203, 213, 225),
                hover_tint: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                close_hover_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 44),
                close_icon: Color32::from_rgb(220, 38, 38),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(71, 85, 105),
                text_muted: Color32::from_rgb(100, 116, 139),
                text_modal_meta: Color32::from_rgb(100, 116, 139),
                text_modal_footer: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(16, 185, 129),
                accent_dot: Color32::from_rgb(52, 211, 153),
                on_accent: Color32::from_rgb(5, 20, 14),
                accent_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 32),
                muted_btn_bg: Color32::from_rgb(29, 77, 62),
                muted_btn_fg: Color32::from_rgb(236, 253, 245),
                muted_btn_hover: Color32::from_rgb(35, 94, 76),
                warn: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
            }
        }
    }
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "rc_unbounded_sb".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Unbounded-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "rc_unbounded_b".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Unbounded-Bold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "rc_golos_r".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/GolosText-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "rc_golos_sb".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/GolosText-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "rc_jb_r".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "rc_jb_b".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Bold.ttf"
        ))),
    );

    let mut sys_prop_fallbacks = Vec::new();
    let mut sys_mono_fallbacks = Vec::new();
    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("win_segoeui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        sys_prop_fallbacks.push("win_segoeui".to_owned());
    }
    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("win_consola".to_owned(), Arc::new(FontData::from_owned(bytes)));
        sys_mono_fallbacks.push("win_consola".to_owned());
    }

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut prop_list = vec!["rc_golos_r".to_owned(), "rc_golos_sb".to_owned()];
    prop_list.extend(sys_prop_fallbacks.clone());
    prop_list.extend(default_prop.clone());
    fonts.families.insert(FontFamily::Proportional, prop_list);

    let mut body_sb_list = vec!["rc_golos_sb".to_owned(), "rc_golos_r".to_owned()];
    body_sb_list.extend(sys_prop_fallbacks.clone());
    body_sb_list.extend(default_prop.clone());
    fonts
        .families
        .insert(FontFamily::Name("body_sb".into()), body_sb_list);

    let mut disp_list = vec!["rc_unbounded_sb".to_owned(), "rc_golos_sb".to_owned()];
    disp_list.extend(sys_prop_fallbacks.clone());
    disp_list.extend(default_prop.clone());
    fonts
        .families
        .insert(FontFamily::Name("display".into()), disp_list);

    let mut disp_b_list = vec!["rc_unbounded_b".to_owned(), "rc_unbounded_sb".to_owned()];
    disp_b_list.extend(sys_prop_fallbacks);
    disp_b_list.extend(default_prop);
    fonts
        .families
        .insert(FontFamily::Name("display_bold".into()), disp_b_list);

    let mut mono_list = vec!["rc_jb_r".to_owned(), "rc_golos_r".to_owned()];
    mono_list.extend(sys_mono_fallbacks.clone());
    mono_list.extend(default_mono.clone());
    fonts.families.insert(FontFamily::Monospace, mono_list);

    let mut mono_b_list = vec!["rc_jb_b".to_owned(), "rc_jb_r".to_owned(), "rc_golos_sb".to_owned()];
    mono_b_list.extend(sys_mono_fallbacks);
    mono_b_list.extend(default_mono);
    fonts
        .families
        .insert(FontFamily::Name("mono_bold".into()), mono_b_list);

    ctx.set_fonts(fonts);
}

pub fn font_display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn font_display_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display_bold".into()))
}

pub fn font_body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_body_sb(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("body_sb".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_mono_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono_bold".into()))
}
