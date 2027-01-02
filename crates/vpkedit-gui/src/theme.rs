use crate::options::{AppOptions, AppTheme};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Style, Vec2, Visuals};
use std::cell::Cell;

thread_local! {
    static IN_SLITE_BAR: Cell<bool> = const { Cell::new(false) };
}

/// Registers Noto Sans Mono fonts (`static/` + variable font) cleanly into egui's font system.
pub fn install_program_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_mono_regular".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "noto_mono_medium".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono-Medium.ttf")).into(),
    );
    fonts.font_data.insert(
        "noto_mono_bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono-Bold.ttf")).into(),
    );
    fonts.font_data.insert(
        "noto_mono_var".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono-VariableFont_wdth,wght.ttf")).into(),
    );

    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "noto_mono_regular".to_owned());
        mono.push("noto_mono_medium".to_owned());
        mono.push("noto_mono_bold".to_owned());
        mono.push("noto_mono_var".to_owned());
    }
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.push("noto_mono_regular".to_owned());
        prop.push("noto_mono_var".to_owned());
    }

    // Load OS system fonts: prioritize native proportional UI fonts first so accented Latin/UTF-8 text
    // never drops into fixed-width monospace metrics, and append CJK/Indic scripts cleanly as fallbacks.
    #[cfg(windows)]
    let sys_fonts: &[(&str, &str, bool)] = &[
        ("win_segoe", r"C:\Windows\Fonts\segoeui.ttf", true),
        ("win_arial", r"C:\Windows\Fonts\arial.ttf", true),
        ("win_tahoma", r"C:\Windows\Fonts\tahoma.ttf", false),
        ("win_nirmala", r"C:\Windows\Fonts\Nirmala.ttc", false),
        ("win_msyh", r"C:\Windows\Fonts\msyh.ttc", false),
        ("win_meiryo", r"C:\Windows\Fonts\meiryo.ttc", false),
        ("win_malgun", r"C:\Windows\Fonts\malgun.ttf", false),
    ];
    #[cfg(target_os = "linux")]
    let sys_fonts: &[(&str, &str, bool)] = &[
        ("lnx_noto", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", true),
        ("lnx_dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", true),
        ("lnx_dejavu2", "/usr/share/fonts/TTF/DejaVuSans.ttf", true),
        ("lnx_liberation", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", true),
        ("lnx_noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", false),
        ("lnx_noto_cjk2", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", false),
    ];
    #[cfg(not(any(windows, target_os = "linux")))]
    let sys_fonts: &[(&str, &str, bool)] = &[];

    let mut primary_inserts = 0usize;
    for &(id, path, primary_ui) in sys_fonts {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(id.to_owned(), egui::FontData::from_owned(bytes).into());
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                if primary_ui {
                    prop.insert(primary_inserts.min(prop.len()), id.to_owned());
                    primary_inserts += 1;
                } else {
                    prop.push(id.to_owned());
                }
            }
            if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                mono.push(id.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
}

/// Perceptual OKLab color mixing and contrast-aware ink palette.
mod oklab {
    use eframe::egui::Color32;

    fn srgb_to_linear(u: u8) -> f32 {
        let c = u as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn linear_to_srgb(c: f32) -> u8 {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn to_oklab(col: Color32) -> [f32; 3] {
        let r = srgb_to_linear(col.r());
        let g = srgb_to_linear(col.g());
        let b = srgb_to_linear(col.b());
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        [
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        ]
    }

    pub fn from_oklab(lab: [f32; 3], a_alpha: u8) -> Color32 {
        let [l_big, a, b] = lab;
        let l = (l_big + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (l_big - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (l_big - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        let r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
        let g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
        let bl = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
        Color32::from_rgba_unmultiplied(
            linear_to_srgb(r),
            linear_to_srgb(g),
            linear_to_srgb(bl),
            a_alpha,
        )
    }

    pub fn mix(c0: Color32, c1: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let a = to_oklab(c0);
        let b = to_oklab(c1);
        let lab = [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ];
        let alpha = (c0.a() as f32 + (c1.a() as f32 - c0.a() as f32) * t).round() as u8;
        from_oklab(lab, alpha)
    }
}

pub fn oklab_mix(c0: Color32, c1: Color32, t: f32) -> Color32 {
    oklab::mix(c0, c1, t)
}

pub fn legible_ink_on(bg: Color32) -> Color32 {
    let l = oklab::to_oklab(bg)[0];
    if l > 0.62 {
        Color32::from_rgb(20, 24, 30)
    } else {
        Color32::from_rgb(244, 247, 252)
    }
}

// Source Particle Editor / Studio Flat Dark tokens (--back #1d1f21, --panel #26292c, --field #181a1c, --line #3a3e42, --accent #e0853a)
pub const HL_PAPER: Color32 = Color32::from_rgb(29, 31, 33);         // #1D1F21 base canvas
pub const HL_PANEL: Color32 = Color32::from_rgb(38, 41, 44);         // #26292C panel surface
pub const HL_WELL: Color32 = Color32::from_rgb(24, 26, 28);          // #181A1C input/button field
pub const HL_HOVER: Color32 = Color32::from_rgb(47, 51, 56);         // #2F3338 hover state
pub const HL_RULE: Color32 = Color32::from_rgb(58, 62, 66);          // #3A3E42 crisp 1px rule
pub const HL_RULE_STRONG: Color32 = Color32::from_rgb(88, 94, 100);   // #585E64 hover/strong rule
pub const HL_INK: Color32 = Color32::from_rgb(217, 220, 222);        // #D9DCDE primary text
pub const HL_INK_2: Color32 = Color32::from_rgb(184, 190, 196);      // #B8BEC4 secondary text
pub const HL_MUTED: Color32 = Color32::from_rgb(151, 157, 163);      // #979DA3 quiet labels
pub const HL_ACCENT: Color32 = Color32::from_rgb(224, 133, 58);      // #E0853A studio orange accent
pub const HL_ACCENT_SOFT: Color32 = Color32::from_rgb(66, 46, 30);   // #422E1E subtle accent tint on field
pub const HL_ACCENT_INK: Color32 = Color32::from_rgb(20, 16, 12);    // #14100C dark ink on amber
pub const HL_COOL: Color32 = Color32::from_rgb(112, 184, 242);       // #70B8F2 sky accent
pub const HL_OK: Color32 = Color32::from_rgb(76, 198, 142);          // #4CC68E verification pass
pub const HL_BAD: Color32 = Color32::from_rgb(232, 104, 88);         // #E86858 error / fail
pub const HL_DISCORD: Color32 = Color32::from_rgb(88, 101, 242);     // #5865F2 Discord action

// Studio Light tokens (matching crisp 4px Studio geometry)
pub const LT_PAPER: Color32 = Color32::from_rgb(244, 246, 249);      // #F4F6F9 clean light surface
pub const LT_PANEL: Color32 = Color32::from_rgb(234, 237, 242);      // #EAEDF2 elevated panel
pub const LT_WELL: Color32 = Color32::from_rgb(252, 253, 255);       // #FCFDFF input/button field
pub const LT_HOVER: Color32 = Color32::from_rgb(222, 227, 235);
pub const LT_RULE: Color32 = Color32::from_rgb(198, 205, 216);       // #C6CDD8
pub const LT_RULE_STRONG: Color32 = Color32::from_rgb(144, 154, 170);
pub const LT_INK: Color32 = Color32::from_rgb(26, 31, 40);           // #1A1F28 clean dark ink
pub const LT_INK_2: Color32 = Color32::from_rgb(66, 76, 92);
pub const LT_MUTED: Color32 = Color32::from_rgb(106, 118, 136);
pub const LT_ACCENT: Color32 = Color32::from_rgb(212, 110, 26);
pub const LT_COOL: Color32 = Color32::from_rgb(37, 99, 235);
/// Neutral gray canvas background used in visualizers regardless of Dark/Light theme.
pub const STUDIO_GRAY_BG: Color32 = Color32::from_rgb(38, 41, 44);

pub fn is_dark_theme(_ctx: &egui::Context, options: &AppOptions) -> bool {
    matches!(options.theme, AppTheme::ConsoleDark)
}

struct ThemePalette {
    dark: bool,
    paper: Color32,
    panel: Color32,
    well: Color32,
    hover: Color32,
    rule: Color32,
    rule_strong: Color32,
    ink: Color32,
    ink_2: Color32,
    accent: Color32,
    accent_soft: Color32,
    #[allow(dead_code)]
    accent_ink: Color32,
    cool: Color32,
    radius_widget: u8,
    radius_window: u8,
}

fn palette_for(_ctx: &egui::Context, options: &AppOptions) -> ThemePalette {
    match options.theme {
        AppTheme::ConsoleDark => {
            // Perceptual OKLab stepping for crisp dark hierarchy without harsh transitions
            let paper = HL_PAPER;
            let panel = oklab::mix(HL_PANEL, Color32::from_rgb(44, 48, 54), 0.22);
            let hover = oklab::mix(panel, HL_ACCENT, 0.08);
            ThemePalette {
                dark: true,
                paper,
                panel,
                well: HL_WELL,
                hover,
                rule: HL_RULE,
                rule_strong: oklab::mix(HL_RULE_STRONG, HL_INK_2, 0.14),
                ink: HL_INK,
                ink_2: HL_INK_2,
                accent: HL_ACCENT,
                accent_soft: HL_ACCENT_SOFT,
                accent_ink: HL_ACCENT_INK,
                cool: HL_COOL,
                radius_widget: 5,
                radius_window: 7,
            }
        }
        AppTheme::StudioLight => {
            let paper = LT_PAPER;
            let panel = oklab::mix(LT_PANEL, Color32::from_rgb(228, 232, 240), 0.20);
            let hover = oklab::mix(panel, LT_ACCENT, 0.06);
            ThemePalette {
                dark: false,
                paper,
                panel,
                well: LT_WELL,
                hover,
                rule: LT_RULE,
                rule_strong: LT_RULE_STRONG,
                ink: LT_INK,
                ink_2: LT_INK_2,
                accent: LT_ACCENT,
                accent_soft: Color32::from_rgba_unmultiplied(212, 110, 26, 36),
                accent_ink: Color32::WHITE,
                cool: LT_COOL,
                radius_widget: 5,
                radius_window: 7,
            }
        }
    }
}

pub fn text_primary(dark: bool) -> Color32 {
    if dark { HL_INK } else { LT_INK }
}

pub fn text_secondary(dark: bool) -> Color32 {
    if dark { HL_INK_2 } else { LT_INK_2 }
}

pub fn text_muted(dark: bool) -> Color32 {
    if dark { HL_MUTED } else { LT_MUTED }
}

pub fn border_color(dark: bool) -> Color32 {
    if dark { HL_RULE } else { LT_RULE }
}

pub fn accent_color(dark: bool) -> Color32 {
    if dark { HL_ACCENT } else { LT_ACCENT }
}

pub fn cool_color(dark: bool) -> Color32 {
    if dark { HL_COOL } else { LT_COOL }
}

pub fn apply_theme(ctx: &egui::Context, options: &AppOptions) {
    let mut style = Style::default();
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size = egui::vec2(26.0, 26.0);
    style.spacing.indent = 16.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 2.0;

    let p = palette_for(ctx, options);
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.paper;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.well;
    v.faint_bg_color = p.panel;
    v.code_bg_color = p.well;

    v.override_text_color = Some(p.ink);
    v.hyperlink_color = p.cool;
    v.warn_fg_color = p.accent;
    v.error_fg_color = HL_BAD;

    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.paper;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.rule);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink_2);

    v.widgets.inactive.bg_fill = p.well;
    v.widgets.inactive.weak_bg_fill = p.panel;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.rule);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink);

    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.rule_strong);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink);

    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.ink);

    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);

    v.window_stroke = Stroke::new(1.0_f32, p.rule_strong);
    v.window_corner_radius = CornerRadius::same(p.radius_window);
    v.menu_corner_radius = CornerRadius::same(p.radius_widget);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(p.radius_widget);
    v.widgets.inactive.corner_radius = CornerRadius::same(p.radius_widget);
    v.widgets.hovered.corner_radius = CornerRadius::same(p.radius_widget);
    v.widgets.active.corner_radius = CornerRadius::same(p.radius_widget);

    style.visuals = v;
    ctx.set_style(style);
}

pub fn panel_frame(ctx: &egui::Context, options: &AppOptions) -> egui::Frame {
    let p = palette_for(ctx, options);
    egui::Frame::NONE
        .fill(p.paper)
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.rule))
}

pub fn sidebar_frame(ctx: &egui::Context, options: &AppOptions) -> egui::Frame {
    let p = palette_for(ctx, options);
    egui::Frame::NONE
        .fill(p.panel)
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.rule))
}

pub fn well_frame(dark: bool) -> egui::Frame {
    egui::Frame::NONE
        .fill(if dark { HL_WELL } else { LT_WELL })
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, border_color(dark)))
}

pub fn topbar_frame(ctx: &egui::Context, options: &AppOptions) -> egui::Frame {
    let p = palette_for(ctx, options);
    egui::Frame::NONE
        .fill(p.panel)
        .inner_margin(Margin::symmetric(12, 6))
        .stroke(Stroke::new(1.0_f32, p.rule))
}

pub fn bottombar_frame(ctx: &egui::Context, options: &AppOptions) -> egui::Frame {
    let p = palette_for(ctx, options);
    egui::Frame::NONE
        .fill(p.well)
        .inner_margin(Margin::symmetric(12, 5))
        .stroke(Stroke::new(1.0_f32, p.rule))
}

pub fn accent_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .color(HL_ACCENT)
            .strong(),
    )
    .fill(oklab::mix(HL_WELL, HL_ACCENT, 0.16))
    .stroke(Stroke::new(1.1_f32, HL_ACCENT))
    .corner_radius(CornerRadius::same(5))
}

pub fn ruled_button(text: &str, dark: bool) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(text_primary(dark)))
        .fill(if dark { HL_WELL } else { LT_WELL })
        .stroke(Stroke::new(1.0_f32, if dark { HL_RULE } else { LT_RULE }))
        .corner_radius(CornerRadius::same(5))
}

pub fn discord_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .color(Color32::from_rgb(245, 246, 255))
            .strong(),
    )
    .fill(HL_DISCORD)
    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(114, 125, 248)))
    .corner_radius(CornerRadius::same(5))
}

pub fn segment_button(text: &str, active: bool, dark: bool) -> egui::Button<'_> {
    let _in_slite = IN_SLITE_BAR.with(|c| c.get());
    let (fill, fg, stroke) = if active {
        if dark {
            (oklab::mix(HL_WELL, HL_ACCENT, 0.14), HL_ACCENT, Stroke::new(1.2_f32, HL_ACCENT))
        } else {
            (oklab::mix(LT_WELL, LT_ACCENT, 0.10), LT_ACCENT, Stroke::new(1.2_f32, LT_ACCENT))
        }
    } else if dark {
        (HL_WELL, HL_INK, Stroke::new(1.0_f32, HL_RULE))
    } else {
        (LT_WELL, LT_INK_2, Stroke::new(1.0_f32, LT_RULE))
    };
    egui::Button::new(egui::RichText::new(text).size(12.0).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
}

pub fn nav_tool_button(
    ui: &mut egui::Ui,
    size: f32,
    enabled: bool,
    dark: bool,
    tip: &str,
    paint_glyph: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let bg = if !enabled {
        if dark { HL_WELL } else { LT_WELL }
    } else if resp.hovered() {
        if dark { HL_HOVER } else { LT_HOVER }
    } else if dark {
        HL_PANEL
    } else {
        LT_PAPER
    };
    let stroke_col = if enabled && resp.hovered() {
        if dark { HL_RULE_STRONG } else { LT_RULE_STRONG }
    } else {
        border_color(dark)
    };
    let fg = if !enabled {
        if dark { Color32::from_rgb(76, 82, 92) } else { Color32::from_rgb(168, 174, 184) }
    } else {
        text_primary(dark)
    };

    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    paint_glyph(ui.painter(), rect, fg);
    resp.on_hover_text(tip)
}

pub fn draw_chevron_left(p: &egui::Painter, rect: Rect, fg: Color32) {
    let c = rect.center();
    let d = 4.2;
    p.line_segment([Pos2::new(c.x + 2.0, c.y - d), Pos2::new(c.x - 2.5, c.y)], Stroke::new(1.7_f32, fg));
    p.line_segment([Pos2::new(c.x - 2.5, c.y), Pos2::new(c.x + 2.0, c.y + d)], Stroke::new(1.7_f32, fg));
}

pub fn draw_chevron_right(p: &egui::Painter, rect: Rect, fg: Color32) {
    let c = rect.center();
    let d = 4.2;
    p.line_segment([Pos2::new(c.x - 2.0, c.y - d), Pos2::new(c.x + 2.5, c.y)], Stroke::new(1.7_f32, fg));
    p.line_segment([Pos2::new(c.x + 2.5, c.y), Pos2::new(c.x - 2.0, c.y + d)], Stroke::new(1.7_f32, fg));
}

#[allow(dead_code)]
pub fn draw_chevron_up(p: &egui::Painter, rect: Rect, fg: Color32) {
    let c = rect.center();
    let d = 4.2;
    p.line_segment([Pos2::new(c.x - d, c.y + 2.0), Pos2::new(c.x, c.y - 2.5)], Stroke::new(1.7_f32, fg));
    p.line_segment([Pos2::new(c.x, c.y - 2.5), Pos2::new(c.x + d, c.y + 2.0)], Stroke::new(1.7_f32, fg));
}

pub fn draw_home_glyph(p: &egui::Painter, rect: Rect, fg: Color32) {
    let c = rect.center();
    p.line_segment([Pos2::new(c.x - 5.5, c.y), Pos2::new(c.x, c.y - 5.0)], Stroke::new(1.7_f32, fg));
    p.line_segment([Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x + 5.5, c.y)], Stroke::new(1.7_f32, fg));
    p.rect_stroke(
        Rect::from_min_max(Pos2::new(c.x - 3.8, c.y), Pos2::new(c.x + 3.8, c.y + 5.0)),
        CornerRadius::same(1),
        Stroke::new(1.5_f32, fg),
        egui::StrokeKind::Inside,
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackdropColor {
    #[default]
    Theme,
    Studio,
    DarkRoom,
    Dark,
    Green,
    Purple,
    Blue,
    White,
}

impl BackdropColor {
    pub fn all() -> &'static [BackdropColor] {
        &[
            BackdropColor::Theme,
            BackdropColor::Studio,
            BackdropColor::DarkRoom,
            BackdropColor::Dark,
            BackdropColor::Green,
            BackdropColor::Purple,
            BackdropColor::Blue,
            BackdropColor::White,
        ]
    }

    pub fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (BackdropColor::Theme, true) => "Fondo: Normal",
            (BackdropColor::Theme, false) => "Bg: Default",
            (BackdropColor::Studio, true) => "Estudio",
            (BackdropColor::Studio, false) => "Studio",
            (BackdropColor::DarkRoom, true) => "Cuarto Oscuro",
            (BackdropColor::DarkRoom, false) => "Dark Room",
            (BackdropColor::Dark, true) => "Negro",
            (BackdropColor::Dark, false) => "Black",
            (BackdropColor::Green, true) => "Verde",
            (BackdropColor::Green, false) => "Green",
            (BackdropColor::Purple, true) => "Morado",
            (BackdropColor::Purple, false) => "Purple",
            (BackdropColor::Blue, true) => "Azul",
            (BackdropColor::Blue, false) => "Blue",
            (BackdropColor::White, true) => "Blanco",
            (BackdropColor::White, false) => "White",
        }
    }

    pub fn pure_color(self) -> Option<Color32> {
        match self {
            BackdropColor::Theme | BackdropColor::Studio => None,
            BackdropColor::DarkRoom | BackdropColor::Dark => Some(Color32::BLACK),
            BackdropColor::Green => Some(Color32::from_rgb(0, 255, 0)),
            BackdropColor::Purple => Some(Color32::from_rgb(128, 0, 255)),
            BackdropColor::Blue => Some(Color32::from_rgb(0, 0, 255)),
            BackdropColor::White => Some(Color32::WHITE),
        }
    }
}

pub fn backdrop_selector(ui: &mut egui::Ui, current: &mut BackdropColor, id_salt: &str, es: bool) {
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(current.label(es))
        .width(126.0)
        .show_ui(ui, |ui| {
            for &opt in BackdropColor::all() {
                ui.selectable_value(current, opt, opt.label(es));
            }
        });
}

/// Renders the unified single-row horizontal toolbar across all viewers in crisp Studio Charcoal style
/// (--panel #26292C, 1px #3A3E42 border, #181A1C controls, #E0853A active outline) with outer scrollbar.
pub fn slite_bar<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    dark: bool,
    _file_badge: Option<(&crate::icons::IconAtlas, &str, bool, &str)>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut out = None;
    let bar_fill = if dark { HL_PANEL } else { LT_PANEL };
    let bar_border = if dark { HL_RULE } else { LT_RULE };

    egui::ScrollArea::horizontal()
        .id_salt(("slite_outer_scroll", id_salt))
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let prev_slite = IN_SLITE_BAR.with(|c| {
                let old = c.get();
                c.set(true);
                old
            });
            egui::Frame::new()
                .fill(bar_fill)
                .stroke(Stroke::new(1.0_f32, bar_border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let prev_vis = ui.visuals().clone();
                    {
                        let v = ui.visuals_mut();
                        v.override_text_color = Some(text_primary(dark));
                        v.widgets.inactive.bg_fill = if dark { HL_WELL } else { LT_WELL };
                        v.widgets.inactive.weak_bg_fill = if dark { HL_WELL } else { LT_WELL };
                        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, bar_border);
                        v.widgets.hovered.bg_fill = if dark { HL_HOVER } else { LT_HOVER };
                        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, if dark { HL_RULE_STRONG } else { LT_RULE_STRONG });
                        v.widgets.active.bg_fill = if dark { HL_WELL } else { LT_WELL };
                        v.widgets.active.bg_stroke = Stroke::new(1.2_f32, accent_color(dark));
                        v.widgets.active.fg_stroke = Stroke::new(1.2_f32, accent_color(dark));
                    }
                    ui.horizontal(|ui| {
                        out = Some(add_contents(ui));
                    });
                    *ui.visuals_mut() = prev_vis;
                });
            IN_SLITE_BAR.with(|c| c.set(prev_slite));
            ui.add_space(4.0);
        });
    out.expect("slite_bar closure executed")
}

/// Crisp eye icon matching the 3D Model Viewer style for toggling HUD/UI/VGUI elements visible/hidden.
pub fn small_eye_icon_button(ui: &mut egui::Ui, dark: bool, hidden: bool, tooltip: &str) -> egui::Response {
    let size = Vec2::new(24.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        let bg = if hot {
            if dark { Color32::from_rgba_unmultiplied(54, 62, 74, 235) } else { Color32::from_rgba_unmultiplied(222, 228, 238, 240) }
        } else if hidden {
            Color32::from_rgba_unmultiplied(232, 104, 88, 36)
        } else if dark {
            Color32::from_rgba_unmultiplied(24, 27, 33, 180)
        } else {
            Color32::from_rgba_unmultiplied(238, 241, 246, 200)
        };
        let border = if hot {
            HL_ACCENT
        } else if hidden {
            HL_BAD
        } else {
            border_color(dark)
        };
        p.rect_filled(rect, CornerRadius::same(4), bg);
        p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

        let icon_col = if hot {
            HL_ACCENT
        } else if hidden {
            Color32::from_rgba_unmultiplied(225, 160, 152, 195)
        } else {
            text_primary(dark)
        };
        let c = rect.center();
        let st = Stroke::new(1.4_f32, icon_col);
        let mut top_pts = Vec::with_capacity(9);
        let mut bot_pts = Vec::with_capacity(9);
        for step in 0..=8 {
            let t = (step as f32 / 8.0) * 2.0 - 1.0;
            let x = c.x + t * 7.2;
            let arch = (1.0 - t * t).max(0.0) * 4.2;
            top_pts.push(Pos2::new(x, c.y - arch));
            bot_pts.push(Pos2::new(x, c.y + arch));
        }
        p.add(egui::Shape::line(top_pts, st));
        p.add(egui::Shape::line(bot_pts, st));
        p.circle_filled(c, 2.2, if hidden { icon_col } else { accent_color(dark) });
        if hidden {
            p.line_segment(
                [Pos2::new(c.x - 6.8, c.y + 5.2), Pos2::new(c.x + 6.8, c.y - 5.2)],
                Stroke::new(1.6_f32, HL_BAD),
            );
        }
    }
    resp.on_hover_text(tooltip)
}

/// Draws a crisp 3-bar hamburger button (`≡`) for the Explorer View menu.
pub fn hamburger_menu_icon_button(ui: &mut egui::Ui, dark: bool, open: bool, tooltip: &str) -> egui::Response {
    let size = Vec2::new(30.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if open {
            if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 236, 212) }
        } else if resp.hovered() {
            if dark { HL_HOVER } else { LT_HOVER }
        } else {
            if dark { HL_PANEL } else { LT_PANEL }
        };
        let border = if open {
            accent_color(dark)
        } else if dark {
            HL_RULE
        } else {
            LT_RULE
        };
        p.rect_filled(rect, CornerRadius::same(6), bg);
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        let fg = if open { accent_color(dark) } else { text_primary(dark) };
        let c = rect.center();
        for dy in [-4.5_f32, 0.0, 4.5] {
            p.line_segment(
                [Pos2::new(c.x - 6.5, c.y + dy), Pos2::new(c.x + 6.5, c.y + dy)],
                Stroke::new(1.9_f32, fg),
            );
        }
    }
    resp.on_hover_text(tooltip)
}

/// Computes a Steam-style safe maximum width for resizable side panels so they can never swallow
/// the entire application window.
pub fn safe_side_panel_max_width(ctx: &egui::Context, min_w: f32, max_frac: f32, abs_max: f32) -> f32 {
    let screen_w = ctx.screen_rect().width().max(1024.0);
    (screen_w * max_frac).clamp(min_w, abs_max)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_mix_and_legible_ink_behave_perceptually() {
        assert_eq!(oklab_mix(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
        assert_eq!(oklab_mix(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
        assert_eq!(legible_ink_on(Color32::from_rgb(245, 245, 245)), Color32::from_rgb(20, 24, 30));
        assert_eq!(legible_ink_on(Color32::from_rgb(20, 22, 26)), Color32::from_rgb(244, 247, 252));
    }
}
