use crate::i18n::tr;
use crate::icons::IconAtlas;
use crate::mdl_preview::{camera_speed_control, paint_expand_fullscreen_button, paint_eye_toggle_button};
use crate::options::AppLanguage;
use crate::theme::{accent_button, accent_color, backdrop_selector, border_color, cool_color, ruled_button, safe_side_panel_max_width, segment_button, slite_bar, text_muted, text_primary, text_secondary, well_frame, BackdropColor, HL_ACCENT_SOFT, HL_BAD, HL_PANEL, HL_WELL, LT_PANEL};
use crate::vtf_image_editor::{default_arial_font_index, system_fonts_catalog, BlendMode, EditorTool, ImageDocument, LayerKind, TextLayerData};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::io::Cursor;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use vpkedit_core::vtf::{
    compute_image_reflectivity, correct_gamma_rgba8888, dilate_rgba8888,
    generate_normal_map_rgba8888, parse_ttx_vtf, HeightConversionMethod, ImageFormat,
    KernelFilter, MipmapFilter, NormalAlphaResult, Ppl, ResizeMethod, Vtf, VtfCreateOptions,
    ALL_VTF_FLAGS, AUX_COMPRESSION_METHOD_DEFLATE, AUX_COMPRESSION_METHOD_ZSTD,
    TEXTUREFLAGS_CLAMPS, TEXTUREFLAGS_CLAMPT, TEXTUREFLAGS_EIGHTBITALPHA, TEXTUREFLAGS_NOLOD,
    TEXTUREFLAGS_NOMIP, TEXTUREFLAGS_NORMAL, TEXTUREFLAGS_SRGB,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TexPanelMode {
    Properties,
    Info,
    Studio,
    Editor,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorColorTab {
    Color,
    Swatches,
    Filters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorLayerTab {
    Layers,
    Channels,
}

#[derive(Debug, Clone)]
enum TransformDrag {
    MoveLayer {
        layer_idx: usize,
        start_center: [f32; 2],
        start_ptr: [f32; 2],
        pushed_hist: bool,
    },
    ResizeText {
        layer_idx: usize,
        anchor_px: [f32; 2],
        orig_diag: f32,
        orig_size: f32,
        orig_pos: [f32; 2],
        pushed_hist: bool,
    },
    RotateText {
        layer_idx: usize,
        center_px: [f32; 2],
        start_mouse_angle: f32,
        orig_angle_deg: f32,
        pushed_hist: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    Inspector,
    Config,
    Flags,
    NormalMap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelView {
    Rgba,
    Rgb,
    Red,
    Green,
    Blue,
    AlphaOnly,
}

impl ChannelView {
    fn label(self) -> &'static str {
        match self {
            ChannelView::Rgba => "RGBA",
            ChannelView::Rgb => "RGB",
            ChannelView::Red => "R",
            ChannelView::Green => "G",
            ChannelView::Blue => "B",
            ChannelView::AlphaOnly => "A",
        }
    }
}

pub struct TexturePreview {
    texture: Option<TextureHandle>,
    vtf: Option<Vtf>,
    raw_rgba: Option<(u32, u32, Vec<u8>)>,
    has_alpha: bool,
    alpha_enabled: bool,
    tile_enabled: bool,
    lay_flat: bool,
    channel: ChannelView,
    mip: u8,
    frame: u16,
    face: u16,
    slice: u16,
    zoom: f32,
    offset: Vec2,

    info_size: String,
    info_version: String,
    info_format: String,
    info_compression: String,
    error: Option<String>,

    // VTF native editor state
    tab: EditorTab,
    cfg: VtfCreateOptions,
    gamma_enabled: bool,
    gamma_value: f32,
    dilate_alpha: bool,
    normal_kernel: KernelFilter,
    normal_height: HeightConversionMethod,
    normal_alpha: NormalAlphaResult,
    normal_scale: f32,
    vtf_modified: bool,
    is_standard_image: bool,
    confirm_convert_vtf_open: bool,
    pending_convert_vtf: Option<(String, Vec<u8>)>,
    pending_save_vtf: Option<Vec<u8>>,
    pending_create_entry: Option<(String, Vec<u8>)>,
    vmt_gen_open: bool,
    vmt_shader_idx: usize,
    vmt_translucent: bool,
    vmt_alphatest: bool,
    vmt_nocull: bool,
    vmt_halflambert: bool,
    vmt_selfillum: bool,
    vmt_additive: bool,
    vmt_surfaceprop: String,
    worker_rx: Option<mpsc::Receiver<std::result::Result<(Vtf, f32), String>>>,
    worker_progress: Option<Arc<Mutex<(f32, String)>>>,
    worker_started: Option<Instant>,
    last_build_secs: Option<f32>,
    fullscreen_hide_ui: bool,
    source_path: String,
    source_byte_len: usize,

    // Top bar mode + layered VTF texture studio editor
    panel_mode: TexPanelMode,
    color_tab: EditorColorTab,
    layer_tab: EditorLayerTab,
    editor_doc: Option<ImageDocument>,
    editor_dirty: bool,
    editor_tool: EditorTool,
    auto_select_layer: bool,
    auto_center_snap: bool,
    snap_guides: [bool; 2],
    inline_text_edit: Option<usize>,
    show_transform_controls: bool,
    text_transform_rotate: bool,
    show_canvas_frame: bool,
    backdrop: BackdropColor,
    transform_drag: Option<TransformDrag>,
    renaming_layer: Option<(usize, String)>,
    dragging_layer: Option<usize>,
    applied_lock_undo: bool,
    brush_color: Color32,
    secondary_color: Color32,
    picker_hsv: [f32; 3],
    brush_size: f32,
    brush_hardness: f32,
    brush_opacity: f32,
    rect_filled: bool,
    rect_stroke: f32,
    rect_radius: f32,
    bucket_tol: u8,
    stroke_last_px: Option<[f32; 2]>,
    rect_drag_start: Option<[f32; 2]>,
    rect_drag_cur: Option<[f32; 2]>,
    text_input: String,
    text_size_px: f32,
    text_pos_px: [f32; 2],
    text_color: Color32,
    text_outline: bool,
    text_outline_color: Color32,
    text_outline_px: i32,
    text_shadow: bool,
    text_shadow_color: Color32,
    text_shadow_offset: [i32; 2],
    font_search: String,
    selected_font_idx: usize,
    flt_brightness: f32,
    flt_contrast: f32,
    flt_hue: f32,
    flt_sat: f32,
    flt_temp: f32,
    flt_tint: f32,
    flt_lvl_black: u8,
    flt_lvl_gamma: f32,
    flt_lvl_white: u8,
    flt_exposure: f32,
    flt_cb_cr: f32,
    flt_cb_mg: f32,
    flt_cb_yb: f32,
    flt_posterize: u8,
    flt_threshold: u8,
    flt_shadows: f32,
    flt_highlights: f32,
    flt_vibrance: f32,
    flt_vignette: f32,
    c2a_tol: u8,
    flt_blur_sigma: f32,
    flt_sharpen: f32,
    flt_pixelate: u32,
}

impl TexturePreview {
    pub fn new() -> Self {
        Self {
            texture: None,
            vtf: None,
            raw_rgba: None,
            has_alpha: false,
            alpha_enabled: true,
            tile_enabled: false,
            lay_flat: false,
            channel: ChannelView::Rgba,
            mip: 0,
            frame: 0,
            face: 0,
            slice: 0,
            zoom: 100.0,
            offset: Vec2::ZERO,
            info_size: String::new(),
            info_version: String::new(),
            info_format: String::new(),
            info_compression: String::new(),
            error: None,
            tab: EditorTab::Inspector,
            cfg: VtfCreateOptions::default(),
            gamma_enabled: false,
            gamma_value: 2.2,
            dilate_alpha: false,
            normal_kernel: KernelFilter::Filter3x3,
            normal_height: HeightConversionMethod::AverageRgb,
            normal_alpha: NormalAlphaResult::NoChange,
            normal_scale: 2.0,
            vtf_modified: false,
            is_standard_image: false,
            confirm_convert_vtf_open: false,
            pending_convert_vtf: None,
            pending_save_vtf: None,
            pending_create_entry: None,
            vmt_gen_open: false,
            vmt_shader_idx: 0,
            vmt_translucent: false,
            vmt_alphatest: false,
            vmt_nocull: false,
            vmt_halflambert: false,
            vmt_selfillum: false,
            vmt_additive: false,
            vmt_surfaceprop: "default".to_string(),
            worker_rx: None,
            worker_progress: None,
            worker_started: None,
            last_build_secs: None,
            fullscreen_hide_ui: false,
            source_path: String::new(),
            source_byte_len: 0,
            panel_mode: TexPanelMode::Properties,
            color_tab: EditorColorTab::Color,
            layer_tab: EditorLayerTab::Layers,
            editor_doc: None,
            editor_dirty: false,
            editor_tool: EditorTool::Move,
            auto_select_layer: true,
            auto_center_snap: true,
            snap_guides: [false, false],
            inline_text_edit: None,
            show_transform_controls: true,
            text_transform_rotate: false,
            show_canvas_frame: true,
            backdrop: BackdropColor::Theme,
            transform_drag: None,
            renaming_layer: None,
            dragging_layer: None,
            applied_lock_undo: false,
            brush_color: Color32::from_rgb(249, 251, 239),
            secondary_color: Color32::from_rgb(24, 26, 32),
            picker_hsv: [0.18, 0.05, 0.98],
            brush_size: 14.0,
            brush_hardness: 0.75,
            brush_opacity: 1.0,
            rect_filled: true,
            rect_stroke: 3.0,
            rect_radius: 0.0,
            bucket_tol: 24,
            stroke_last_px: None,
            rect_drag_start: None,
            rect_drag_cur: None,
            text_input: "TSedit".to_string(),
            text_size_px: 36.0,
            text_pos_px: [24.0, 24.0],
            text_color: Color32::WHITE,
            text_outline: true,
            text_outline_color: Color32::BLACK,
            text_outline_px: 2,
            text_shadow: true,
            text_shadow_color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            text_shadow_offset: [2, 2],
            font_search: String::new(),
            selected_font_idx: default_arial_font_index(),
            flt_brightness: 0.0,
            flt_contrast: 0.0,
            flt_hue: 0.0,
            flt_sat: 0.0,
            flt_temp: 0.0,
            flt_tint: 0.0,
            flt_lvl_black: 0,
            flt_lvl_gamma: 1.0,
            flt_lvl_white: 255,
            flt_exposure: 0.0,
            flt_cb_cr: 0.0,
            flt_cb_mg: 0.0,
            flt_cb_yb: 0.0,
            flt_posterize: 6,
            flt_threshold: 128,
            flt_shadows: 0.0,
            flt_highlights: 0.0,
            flt_vibrance: 0.0,
            flt_vignette: 0.0,
            c2a_tol: 28,
            flt_blur_sigma: 2.0,
            flt_sharpen: 1.0,
            flt_pixelate: 6,
        }
    }

    pub fn set_source_meta(&mut self, path: &str, byte_len: usize) {
        self.source_path = path.to_string();
        self.source_byte_len = byte_len;
    }

    pub fn reset_fullscreen_ui(&mut self) {
        self.fullscreen_hide_ui = false;
    }

    pub fn take_save_vtf(&mut self) -> Option<Vec<u8>> {
        self.pending_save_vtf.take()
    }

    pub fn take_convert_vtf(&mut self) -> Option<(String, Vec<u8>)> {
        self.pending_convert_vtf.take()
    }

    pub fn take_create_entry(&mut self) -> Option<(String, Vec<u8>)> {
        self.pending_create_entry.take()
    }

    pub fn has_unsaved_draft(&self) -> bool {
        self.editor_dirty || self.vtf_modified || self.pending_save_vtf.is_some() || self.worker_rx.is_some()
    }

    pub fn commit_pending_bytes_sync(&mut self) -> Option<Vec<u8>> {
        if let Some(b) = self.pending_save_vtf.take() {
            self.editor_dirty = false;
            self.vtf_modified = false;
            return Some(b);
        }
        if let Some(rx) = self.worker_rx.take() {
            self.worker_progress = None;
            self.worker_started = None;
            if let Ok(Ok((new_vtf, _))) = rx.recv() {
                let bytes = new_vtf.to_bytes().to_vec();
                self.vtf = Some(new_vtf);
                self.editor_dirty = false;
                self.vtf_modified = false;
                self.applied_lock_undo = true;
                return Some(bytes);
            }
        }
        if !self.has_unsaved_draft() {
            return None;
        }
        let is_vtf_source = self.vtf.is_some()
            || self.source_path.to_ascii_lowercase().ends_with(".vtf")
            || self.source_path.is_empty();
        if let Some(ref doc) = self.editor_doc {
            let mut base = doc.flatten();
            let (w, h) = (doc.width, doc.height);
            if is_vtf_source {
                if self.dilate_alpha {
                    dilate_rgba8888(&mut base, w, h);
                }
                let mut opts = self.cfg.clone();
                opts.gamma_correction = if self.gamma_enabled {
                    Some(self.gamma_value)
                } else {
                    None
                };
                if let Ok(vtf) = Vtf::from_rgba8888(w, h, &base, &opts) {
                    let bytes = vtf.to_bytes().to_vec();
                    self.vtf = Some(vtf);
                    self.raw_rgba = Some((w, h, base));
                    self.editor_dirty = false;
                    self.vtf_modified = false;
                    self.applied_lock_undo = true;
                    return Some(bytes);
                }
            } else if let Some(img) = image::RgbaImage::from_raw(w, h, base.clone()) {
                let mut out = Cursor::new(Vec::new());
                let low = self.source_path.to_ascii_lowercase();
                let fmt = if low.ends_with(".jpg") || low.ends_with(".jpeg") {
                    image::ImageFormat::Jpeg
                } else if low.ends_with(".tga") {
                    image::ImageFormat::Tga
                } else if low.ends_with(".bmp") {
                    image::ImageFormat::Bmp
                } else {
                    image::ImageFormat::Png
                };
                if img.write_to(&mut out, fmt).is_ok() {
                    self.raw_rgba = Some((w, h, base));
                    self.editor_dirty = false;
                    self.vtf_modified = false;
                    self.applied_lock_undo = true;
                    return Some(out.into_inner());
                }
            }
        } else if let Some(ref existing) = self.vtf {
            let mut opts = self.cfg.clone();
            opts.gamma_correction = if self.gamma_enabled {
                Some(self.gamma_value)
            } else {
                None
            };
            let rebuilt = if self.dilate_alpha {
                existing
                    .get_image_rgba8888(0, 0, 0, 0)
                    .and_then(|mut base| {
                        let (w, h, _) = existing.mip_dimensions(0);
                        dilate_rgba8888(&mut base, w, h);
                        if let Some(g) = opts.gamma_correction.take() {
                            correct_gamma_rgba8888(&mut base, g);
                        }
                        Vtf::from_rgba8888(w, h, &base, &opts)
                    })
            } else {
                existing.rebuild_with(&opts)
            };
            if let Ok(vtf) = rebuilt {
                let bytes = vtf.to_bytes().to_vec();
                self.vtf = Some(vtf);
                self.editor_dirty = false;
                self.vtf_modified = false;
                self.applied_lock_undo = true;
                return Some(bytes);
            }
        } else if let Some((w, h, ref base)) = self.raw_rgba {
            let mut px = base.clone();
            if is_vtf_source {
                if self.dilate_alpha {
                    dilate_rgba8888(&mut px, w, h);
                }
                let mut opts = self.cfg.clone();
                opts.gamma_correction = if self.gamma_enabled {
                    Some(self.gamma_value)
                } else {
                    None
                };
                if let Ok(vtf) = Vtf::from_rgba8888(w, h, &px, &opts) {
                    let bytes = vtf.to_bytes().to_vec();
                    self.vtf = Some(vtf);
                    self.editor_dirty = false;
                    self.vtf_modified = false;
                    self.applied_lock_undo = true;
                    return Some(bytes);
                }
            }
        }
        None
    }

    pub fn is_apply_undo_locked(&self) -> bool {
        self.applied_lock_undo
    }

    pub fn draft_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        if let Some(ref doc) = self.editor_doc {
            Some((doc.width, doc.height, doc.flatten()))
        } else {
            self.raw_rgba.clone()
        }
    }

    #[allow(dead_code)]
    pub fn load_image(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        self.reset_state();
        self.is_standard_image = true;
        match image::load_from_memory(bytes) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width(), rgba.height());
                let raw = rgba.into_raw();
                self.has_alpha = true;
                self.info_size = format!("{w}x{h}");
                self.info_version = "Image".into();
                self.info_format = "RGBA8888".into();
                self.cfg.reflectivity = compute_image_reflectivity(&raw, w, h);
                self.raw_rgba = Some((w, h, raw));
                self.upload_raw_texture(ctx);
            }
            Err(e) => {
                self.error = Some(format!("Failed to decode image: {e}"));
            }
        }
    }

    #[allow(dead_code)]
    pub fn load_svg(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        self.reset_state();
        self.is_standard_image = true;
        let opt = resvg::usvg::Options::default();
        match resvg::usvg::Tree::from_data(bytes, &opt) {
            Ok(tree) => {
                let size = tree.size().to_int_size();
                let w = size.width().max(1);
                let h = size.height().max(1);
                if let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(w, h) {
                    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pixmap.as_mut());
                    let raw = pixmap.take();
                    self.has_alpha = true;
                    self.info_size = format!("{w}x{h}");
                    self.info_version = "SVG".into();
                    self.info_format = "RGBA8888".into();
                    self.cfg.reflectivity = compute_image_reflectivity(&raw, w, h);
                    self.raw_rgba = Some((w, h, raw));
                    self.upload_raw_texture(ctx);
                }
            }
            Err(e) => {
                self.error = Some(format!("Failed to decode SVG: {e}"));
            }
        }
    }

    pub fn load_vtf(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        self.reset_state();
        match Vtf::parse(bytes) {
            Ok(vtf) => {
                self.set_vtf(ctx, vtf);
            }
            Err(e) => {
                self.error = Some(format!("Failed to parse VTF: {e}"));
            }
        }
    }

    pub fn load_ttx(&mut self, ctx: &egui::Context, tth: &[u8], ttz: &[u8]) {
        self.reset_state();
        match parse_ttx_vtf(tth, ttz) {
            Ok(vtf) => self.set_vtf(ctx, vtf),
            Err(e) => self.error = Some(format!("Failed to parse TTH/TTZ: {e}")),
        }
    }

    pub fn load_ppl(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        self.reset_state();
        match Ppl::parse(bytes) {
            Ok(ppl) => {
                self.has_alpha = false;
                self.info_size = format!("{}x{}", ppl.width, ppl.height);
                self.info_version = format!("PPL v{}", ppl.version);
                self.info_format = ppl.format.name().to_string();
                self.raw_rgba = Some((ppl.width, ppl.height, ppl.rgba));
                self.upload_raw_texture(ctx);
            }
            Err(e) => self.error = Some(format!("Failed to parse PPL: {e}")),
        }
    }

    fn set_vtf(&mut self, ctx: &egui::Context, vtf: Vtf) {
        self.has_alpha = vtf.format.is_transparent();
        self.info_version = format!("VTF {}.{}", vtf.version_major, vtf.version_minor);
        self.info_format = vtf.format.name().to_string();
        self.info_compression = if vtf.aux_compression != 0 {
            let m = if vtf.aux_compression_method == AUX_COMPRESSION_METHOD_ZSTD {
                "Zstd"
            } else {
                "Deflate"
            };
            format!("{m} (Lvl {})", vtf.aux_compression)
        } else {
            String::new()
        };

        // Sync VTF controls from the loaded VTF header
        self.cfg.version_minor = vtf.version_minor.clamp(0, 6);
        self.cfg.format = vtf.decode_format();
        if !ImageFormat::writable_formats().contains(&self.cfg.format) {
            self.cfg.format = if self.has_alpha {
                ImageFormat::Dxt5
            } else {
                ImageFormat::Dxt1
            };
        }
        self.cfg.flags = vtf.flags;
        self.cfg.start_frame = vtf.start_frame;
        self.cfg.bump_scale = vtf.bumpmap_scale;
        self.cfg.reflectivity = vtf.reflectivity;
        self.cfg.compute_reflectivity = false;
        self.cfg.generate_mipmaps = vtf.mipmap_count > 1 && (vtf.flags & TEXTUREFLAGS_NOMIP == 0);
        self.cfg.srgb_mips = (vtf.flags & TEXTUREFLAGS_SRGB) != 0;
        self.cfg.generate_thumbnail = vtf.low_res_format != ImageFormat::None && vtf.low_res_width > 0;
        self.cfg.aux_compression_level = vtf.aux_compression.clamp(0, 9) as i16;
        self.cfg.aux_compression_method = if vtf.aux_compression_method == AUX_COMPRESSION_METHOD_ZSTD {
            AUX_COMPRESSION_METHOD_ZSTD
        } else {
            AUX_COMPRESSION_METHOD_DEFLATE
        };
        self.cfg.lod_clamp = vtf.lod_clamp;
        self.cfg.kvd_info = vtf.kvd_info.clone();
        self.cfg.generate_spheremap = vtf.has_spheremap;

        self.vtf = Some(vtf);
        self.decode_vtf_frame(ctx);
    }

    fn decode_vtf_frame(&mut self, ctx: &egui::Context) {
        let Some(ref vtf) = self.vtf else { return };
        let (w, h, _) = vtf.mip_dimensions(self.mip);

        if self.lay_flat && (vtf.frames > 1 || vtf.face_count() > 1) {
            let faces = vtf.face_count().max(1);
            let frames = vtf.frames.max(1);
            let sheet_w = w * faces as u32;
            let sheet_h = h * frames as u32;
            let mut sheet = vec![0u8; (sheet_w * sheet_h * 4) as usize];
            for fr in 0..frames {
                for fa in 0..faces {
                    if let Ok(tile) = vtf.get_image_rgba8888(self.mip, fr, fa, self.slice) {
                        for y in 0..h {
                            let src_off = (y * w * 4) as usize;
                            let dst_x = fa as u32 * w;
                            let dst_y = fr as u32 * h + y;
                            let dst_off = ((dst_y * sheet_w + dst_x) * 4) as usize;
                            let row_bytes = (w * 4) as usize;
                            if src_off + row_bytes <= tile.len() && dst_off + row_bytes <= sheet.len() {
                                sheet[dst_off..dst_off + row_bytes]
                                    .copy_from_slice(&tile[src_off..src_off + row_bytes]);
                            }
                        }
                    }
                }
            }
            self.info_size = format!("{w}x{h} ({sheet_w}x{sheet_h} sheet)");
            self.raw_rgba = Some((sheet_w, sheet_h, sheet));
            self.error = None;
            self.upload_raw_texture(ctx);
            return;
        }

        self.info_size = format!("{w}x{h}");
        match vtf.get_image_rgba8888(self.mip, self.frame, self.face, self.slice) {
            Ok(rgba) => {
                self.raw_rgba = Some((w, h, rgba));
                self.error = None;
                self.upload_raw_texture(ctx);
            }
            Err(e) => {
                self.error = Some(format!("Decode error: {e}"));
            }
        }
    }

    fn upload_raw_texture(&mut self, ctx: &egui::Context) {
        let Some((w, h, ref rgba)) = self.raw_rgba else {
            return;
        };
        let mut pixels = rgba.clone();
        match self.channel {
            ChannelView::Rgba => {
                if !self.alpha_enabled {
                    for p in pixels.chunks_exact_mut(4) {
                        p[3] = 255;
                    }
                }
            }
            ChannelView::Rgb => {
                for p in pixels.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
            ChannelView::Red => {
                for p in pixels.chunks_exact_mut(4) {
                    p[1] = p[0];
                    p[2] = p[0];
                    p[3] = 255;
                }
            }
            ChannelView::Green => {
                for p in pixels.chunks_exact_mut(4) {
                    p[0] = p[1];
                    p[2] = p[1];
                    p[3] = 255;
                }
            }
            ChannelView::Blue => {
                for p in pixels.chunks_exact_mut(4) {
                    p[0] = p[2];
                    p[1] = p[2];
                    p[3] = 255;
                }
            }
            ChannelView::AlphaOnly => {
                for p in pixels.chunks_exact_mut(4) {
                    let a = p[3];
                    p[0] = a;
                    p[1] = a;
                    p[2] = a;
                    p[3] = 255;
                }
            }
        }
        let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
        self.texture = Some(ctx.load_texture("vpkedit_tex_preview", img, TextureOptions::NEAREST));
    }

    fn reset_state(&mut self) {
        self.texture = None;
        self.vtf = None;
        self.raw_rgba = None;
        self.error = None;
        self.mip = 0;
        self.frame = 0;
        self.face = 0;
        self.slice = 0;
        self.zoom = 100.0;
        self.offset = Vec2::ZERO;
        self.lay_flat = false;
        self.channel = ChannelView::Rgba;
        self.info_compression.clear();
        self.vtf_modified = false;
        self.is_standard_image = false;
        self.confirm_convert_vtf_open = false;
        self.pending_convert_vtf = None;
        self.pending_save_vtf = None;
        self.pending_create_entry = None;
        self.vmt_gen_open = false;
        self.gamma_enabled = false;
        self.dilate_alpha = false;
        self.worker_rx = None;
        self.worker_progress = None;
        self.worker_started = None;
        self.last_build_secs = None;
        self.editor_doc = None;
        self.editor_dirty = false;
        self.panel_mode = TexPanelMode::Properties;
        self.text_transform_rotate = false;
        self.transform_drag = None;
        self.renaming_layer = None;
        self.stroke_last_px = None;
        self.rect_drag_start = None;
        self.rect_drag_cur = None;
    }

    fn ensure_editor_doc(&mut self, es: bool) {
        if self.editor_doc.is_none() {
            if let Some((w, h, ref rgba)) = self.raw_rgba {
                self.editor_doc = Some(ImageDocument::from_rgba(
                    w,
                    h,
                    rgba.clone(),
                    if es { "Fondo VTF" } else { "VTF Base" },
                ));
                self.text_pos_px = [(w as f32 * 0.15).max(8.0), (h as f32 * 0.42).max(8.0)];
                self.text_size_px = ((h as f32) * 0.12).clamp(14.0, 96.0).round();
            }
        }
    }

    fn sync_editor_to_preview(&mut self, ctx: &egui::Context) {
        let Some(ref doc) = self.editor_doc else {
            return;
        };
        let flat = doc.flatten();
        self.has_alpha = true;
        self.info_size = format!("{}x{}", doc.width, doc.height);
        self.raw_rgba = Some((doc.width, doc.height, flat));
        self.editor_dirty = true;
        self.vtf_modified = true;
        self.applied_lock_undo = false;
        self.upload_raw_texture(ctx);
    }

    fn start_vtf_job<F>(&mut self, ctx: &egui::Context, label: &str, job: F)
    where
        F: FnOnce(&Arc<Mutex<(f32, String)>>) -> std::result::Result<Vtf, String> + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let prog = Arc::new(Mutex::new((0.08_f32, label.to_string())));
        let prog_bg = prog.clone();
        let egui_ctx = ctx.clone();
        self.worker_rx = Some(rx);
        self.worker_progress = Some(prog);
        self.worker_started = Some(Instant::now());
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let res = job(&prog_bg).map(|vtf| (vtf, t0.elapsed().as_secs_f32()));
            let _ = tx.send(res);
            egui_ctx.request_repaint();
        });
    }

    fn apply_vtf_rebuild(&mut self, ctx: &egui::Context, es: bool) {
        let mut opts = self.cfg.clone();
        opts.gamma_correction = if self.gamma_enabled {
            Some(self.gamma_value)
        } else {
            None
        };
        let dilate = self.dilate_alpha;

        if !self.editor_dirty {
            if let Some(ref existing) = self.vtf {
                let existing_clone = existing.clone();
                self.start_vtf_job(
                    ctx,
                    if es { "Preparando textura..." } else { "Preparing texture..." },
                    move |prog| {
                        if let Ok(mut p) = prog.lock() {
                            *p = (0.28, if es { "Procesando píxeles y alpha..." } else { "Processing pixels & alpha..." }.into());
                        }
                        if dilate {
                            let mut base = existing_clone
                                .get_image_rgba8888(0, 0, 0, 0)
                                .map_err(|e| e.to_string())?;
                            let (w, h, _) = existing_clone.mip_dimensions(0);
                            dilate_rgba8888(&mut base, w, h);
                            if let Some(g) = opts.gamma_correction.take() {
                                correct_gamma_rgba8888(&mut base, g);
                            }
                            if let Ok(mut p) = prog.lock() {
                                *p = (0.62, if es { "Generando mipmaps y compresión VTF..." } else { "Building mipmaps & compression..." }.into());
                            }
                            Vtf::from_rgba8888(w, h, &base, &opts).map_err(|e| e.to_string())
                        } else {
                            if let Ok(mut p) = prog.lock() {
                                *p = (0.62, if es { "Reconstruyendo mipmaps y compresión..." } else { "Rebuilding mipmaps & encoding..." }.into());
                            }
                            existing_clone.rebuild_with(&opts).map_err(|e| e.to_string())
                        }
                    },
                );
                return;
            }
        }
        if let Some((w, h, ref raw)) = self.raw_rgba {
            let mut base = raw.clone();
            self.start_vtf_job(
                ctx,
                if es { "Codificando imagen editada..." } else { "Encoding edited image..." },
                move |prog| {
                    if dilate {
                        if let Ok(mut p) = prog.lock() {
                            *p = (0.35, if es { "Dilatando bordes transparentes..." } else { "Dilating alpha edges..." }.into());
                        }
                        dilate_rgba8888(&mut base, w, h);
                    }
                    if let Ok(mut p) = prog.lock() {
                        *p = (0.68, if es { "Codificando VTF..." } else { "Encoding VTF..." }.into());
                    }
                    Vtf::from_rgba8888(w, h, &base, &opts).map_err(|e| e.to_string())
                },
            );
        }
    }

    fn apply_normal_map(&mut self, ctx: &egui::Context, es: bool) {
        let src = if let Some(ref vtf) = self.vtf {
            let (w, h, _) = vtf.mip_dimensions(0);
            vtf.get_image_rgba8888(0, self.frame, self.face, self.slice)
                .ok()
                .map(|b| (w, h, b))
        } else {
            self.raw_rgba.clone()
        };
        let Some((w, h, rgba)) = src else { return };
        self.cfg.flags |= TEXTUREFLAGS_NORMAL;
        let mut opts = self.cfg.clone();
        opts.gamma_correction = None;
        let kernel = self.normal_kernel;
        let height = self.normal_height;
        let alpha = self.normal_alpha;
        let scale = self.normal_scale;

        self.start_vtf_job(
            ctx,
            if es { "Calculando mapa normal..." } else { "Computing normal map..." },
            move |prog| {
                if let Ok(mut p) = prog.lock() {
                    *p = (0.38, if es { "Calculando normales de superficie..." } else { "Generating normal vectors..." }.into());
                }
                let normal_rgba = generate_normal_map_rgba8888(&rgba, w, h, kernel, height, alpha, scale);
                if let Ok(mut p) = prog.lock() {
                    *p = (0.74, if es { "Codificando mapa normal VTF..." } else { "Encoding normal VTF..." }.into());
                }
                Vtf::from_rgba8888(w, h, &normal_rgba, &opts).map_err(|e| e.to_string())
            },
        );
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        lang: AppLanguage,
        read_only: bool,
        camera_speed: &mut f32,
        fullscreen: &mut bool,
        icons: &IconAtlas,
    ) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        // Poll background VTF rebuild job
        if let Some(ref rx) = self.worker_rx {
            match rx.try_recv() {
                Ok(Ok((new_vtf, secs))) => {
                    self.worker_rx = None;
                    self.worker_progress = None;
                    self.worker_started = None;
                    self.last_build_secs = Some(secs);
                    self.editor_dirty = false;
                    self.applied_lock_undo = true;
                    if let Some(ref mut doc) = self.editor_doc {
                        doc.clear_history();
                    }
                    self.mip = 0;
                    self.frame = self.frame.min(new_vtf.frames.saturating_sub(1));
                    self.face = self.face.min(new_vtf.face_count().saturating_sub(1));
                    self.slice = 0;
                    if !read_only {
                        self.pending_save_vtf = Some(new_vtf.to_bytes().to_vec());
                        self.vtf_modified = false;
                    } else {
                        self.vtf_modified = true;
                    }
                    self.set_vtf(ui.ctx(), new_vtf);
                }
                Ok(Err(e)) => {
                    self.worker_rx = None;
                    self.worker_progress = None;
                    self.worker_started = None;
                    self.error = Some(format!("VTF error: {e}"));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker_rx = None;
                    self.worker_progress = None;
                    self.worker_started = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint();
                }
            }
        }

        if let Some(ref err) = self.error {
            ui.centered_and_justified(|ui| {
                ui.colored_label(HL_BAD, err);
            });
            return;
        }

        if self.is_standard_image && matches!(self.panel_mode, TexPanelMode::Info | TexPanelMode::Studio | TexPanelMode::Editor) {
            self.panel_mode = TexPanelMode::Properties;
        }

        // Global Ctrl+T inside Texture Viewer toggles text free-transform / rotation mode (VTF only)
        if !self.is_standard_image
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::T))
        {
            if self.panel_mode != TexPanelMode::Editor {
                self.panel_mode = TexPanelMode::Editor;
                self.ensure_editor_doc(es);
            }
            self.text_transform_rotate = !self.text_transform_rotate;
            if self.text_transform_rotate {
                self.editor_tool = EditorTool::Move;
                self.show_transform_controls = true;
            }
        }

        let show_overlay = !(*fullscreen && self.fullscreen_hide_ui);
        if show_overlay {
            let badge_path = self.source_path.clone();
            let badge_name = badge_path.rsplit('/').next().unwrap_or(&badge_path).to_string();
            // Single-row horizontal SLITE toolbar
            slite_bar(ui, "tex_top_mode_slite", dark, Some((icons, &badge_path, false, &badge_name)), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if self.is_standard_image && !read_only && self.raw_rgba.is_some() {
                    if ui.add(accent_button(s.convert_to_vtf_btn)).clicked() {
                        self.confirm_convert_vtf_open = true;
                    }
                    ui.separator();
                }
                if ui
                    .add(segment_button(
                        s.prop_btn,
                        self.panel_mode == TexPanelMode::Properties,
                        dark,
                    ))
                    .clicked()
                {
                    self.panel_mode = TexPanelMode::Properties;
                }
                if !self.is_standard_image {
                    if ui
                        .add(segment_button(
                            s.vtf_info_btn,
                            self.panel_mode == TexPanelMode::Info,
                            dark,
                        ))
                        .clicked()
                    {
                        self.panel_mode = TexPanelMode::Info;
                    }
                    if ui
                        .add(segment_button(s.vtf_config_tab, self.panel_mode == TexPanelMode::Studio, dark))
                        .clicked()
                    {
                        self.panel_mode = TexPanelMode::Studio;
                    }
                    if ui
                        .add(segment_button(s.vtf_editor_tab, self.panel_mode == TexPanelMode::Editor, dark))
                        .clicked()
                    {
                        self.panel_mode = TexPanelMode::Editor;
                        self.ensure_editor_doc(es);
                    }
                }
                if ui
                    .add(segment_button(s.hide_btn, self.panel_mode == TexPanelMode::Hidden, dark))
                    .clicked()
                {
                    self.panel_mode = if self.panel_mode == TexPanelMode::Hidden {
                        if self.is_standard_image { TexPanelMode::Properties } else { TexPanelMode::Studio }
                    } else {
                        TexPanelMode::Hidden
                    };
                }

                if !self.is_standard_image && self.panel_mode == TexPanelMode::Editor {
                    self.ensure_editor_doc(es);
                    ui.separator();
                    let can_u = self.editor_doc.as_ref().map(|d| d.can_undo()).unwrap_or(false);
                    let can_r = self.editor_doc.as_ref().map(|d| d.can_redo()).unwrap_or(false);
                    let mut did_hist = false;
                    if ui.add_enabled(can_u, ruled_button(if es { "Deshacer" } else { "Undo" }, dark)).clicked() {
                        if let Some(ref mut doc) = self.editor_doc {
                            did_hist = doc.undo();
                        }
                    }
                    if ui.add_enabled(can_r, ruled_button(if es { "Rehacer" } else { "Redo" }, dark)).clicked() {
                        if let Some(ref mut doc) = self.editor_doc {
                            did_hist = doc.redo();
                        }
                    }
                    if did_hist {
                        self.sync_editor_to_preview(ui.ctx());
                    }
                    let busy = self.worker_rx.is_some();
                    if self.editor_dirty && !busy {
                        if ui.add(accent_button(if es { "Aplicar" } else { "Apply" })).clicked() {
                            self.apply_vtf_rebuild(ui.ctx(), es);
                        }
                    }
                }

                ui.separator();
                backdrop_selector(ui, &mut self.backdrop, "tex_backdrop_combo", es);
                camera_speed_control(ui, lang, camera_speed);

                ui.separator();
                ui.label(
                    egui::RichText::new(format!("{:.0}% | {}", self.zoom, self.info_size))
                        .font(egui::FontId::monospace(11.0))
                        .color(cool_color(dark)),
                );
                if ui.add(ruled_button(s.vtf_fit, dark)).clicked() {
                    self.zoom = 100.0;
                    self.offset = Vec2::ZERO;
                }
            });
            ui.add_space(4.0);

            // Contextual tool options bar + left slim vertical tool dock
            if self.panel_mode == TexPanelMode::Editor {
                self.render_editor_top_options_bar(ui, lang);
                self.render_editor_left_toolbar(ui, lang, icons);
            }
        }

        let panel_max_w = safe_side_panel_max_width(ui.ctx(), 260.0, 0.42, 520.0);
        if show_overlay && self.panel_mode == TexPanelMode::Properties {
            egui::SidePanel::right("texture_properties_panel")
                .resizable(true)
                .default_width(305.0)
                .min_width(250.0)
                .max_width(panel_max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(10))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if es { "Propiedades" } else { "Properties" }).strong().size(14.5).color(text_primary(dark)));
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("vtf_props_panel_scroll").show(ui, |ui| {
                        render_vtf_properties(
                            ui,
                            lang,
                            dark,
                            &self.source_path,
                            self.source_byte_len,
                            self.vtf.as_ref(),
                            self.raw_rgba.as_ref(),
                            &self.info_version,
                            &self.info_format,
                            &self.info_compression,
                        );
                    });
                });
        } else if show_overlay && !self.is_standard_image && self.panel_mode == TexPanelMode::Info {
            egui::SidePanel::right("texture_info_panel")
                .resizable(true)
                .default_width(320.0)
                .min_width(260.0)
                .max_width(panel_max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(10))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if es { "Información VTF" } else { "VTF Info" }).strong().size(14.5).color(text_primary(dark)));
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("vtf_info_panel_scroll").show(ui, |ui| {
                        render_vtf_reference_guide(ui, lang, dark);
                    });
                });
        } else if show_overlay && self.panel_mode == TexPanelMode::Studio {
            egui::SidePanel::right("texture_controls_panel")
                .resizable(true)
                .default_width(310.0)
                .min_width(260.0)
                .max_width(panel_max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(10))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(s.vtf_title).strong().size(14.5).color(text_primary(dark)));
                        if self.vtf_modified {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.colored_label(accent_color(dark), s.text_modified);
                            });
                        }
                    });
                    ui.add_space(4.0);

                    // Clean segmented tab bar (Propiedades e Información están ahora en la fila superior como paneles propios)
                    ui.horizontal_wrapped(|ui| {
                        let tabs = [
                            (EditorTab::Inspector, s.vtf_tab_inspector),
                            (EditorTab::Config, s.vtf_tab_settings),
                            (EditorTab::Flags, s.vtf_tab_flags),
                            (EditorTab::NormalMap, s.vtf_tab_normal),
                        ];
                        for (t, label) in tabs {
                            if ui.add(segment_button(label, self.tab == t, dark)).clicked() {
                                self.tab = t;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.separator();

                let mut redecode = false;
                let mut reupload = false;

                egui::ScrollArea::vertical()
                    .id_salt("vtf_panel_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.tab {
                            EditorTab::Inspector => {
                                if let Some(ref vtf) = self.vtf {
                                    let max_mip = vtf.mipmap_count.saturating_sub(1);
                                    let max_frame = vtf.frames.saturating_sub(1);
                                    let max_face = vtf.face_count().saturating_sub(1);
                                    let (_, _, d) = vtf.mip_dimensions(self.mip);
                                    let max_slice = d.saturating_sub(1) as u16;

                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                max_frame > 0 || max_face > 0,
                                                egui::Checkbox::new(&mut self.lay_flat, s.vtf_lay_flat),
                                            )
                                            .changed()
                                        {
                                            redecode = true;
                                        }
                                        vtf_info_dot(ui, vtf_tip(lang, "lay_flat"), dark);
                                    });

                                    egui::Grid::new("vtf_nav_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                                        ui.label(format!("{}:", s.vtf_mip));
                                        if ui
                                            .add_enabled(max_mip > 0, egui::DragValue::new(&mut self.mip).range(0..=max_mip))
                                            .changed()
                                        {
                                            redecode = true;
                                        }
                                        vtf_info_dot(ui, vtf_tip(lang, "mip"), dark);
                                        ui.end_row();

                                        ui.label(format!("{}:", s.vtf_frame));
                                        if ui
                                            .add_enabled(max_frame > 0, egui::DragValue::new(&mut self.frame).range(0..=max_frame))
                                            .changed()
                                        {
                                            redecode = true;
                                        }
                                        vtf_info_dot(ui, vtf_tip(lang, "frame"), dark);
                                        ui.end_row();

                                        ui.label(format!("{}:", s.vtf_face));
                                        if ui
                                            .add_enabled(max_face > 0, egui::DragValue::new(&mut self.face).range(0..=max_face))
                                            .changed()
                                        {
                                            redecode = true;
                                        }
                                        vtf_info_dot(ui, vtf_tip(lang, "face"), dark);
                                        ui.end_row();

                                        ui.label(format!("{}:", s.vtf_slice));
                                        if ui
                                            .add_enabled(max_slice > 0, egui::DragValue::new(&mut self.slice).range(0..=max_slice))
                                            .changed()
                                        {
                                            redecode = true;
                                        }
                                        vtf_info_dot(ui, vtf_tip(lang, "slice"), dark);
                                        ui.end_row();
                                    });
                                    ui.add_space(4.0);
                                }

                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(self.has_alpha, egui::Checkbox::new(&mut self.alpha_enabled, s.vtf_alpha))
                                        .changed()
                                    {
                                        reupload = true;
                                    }
                                    vtf_info_dot(ui, vtf_tip(lang, "alpha"), dark);
                                    ui.add_space(4.0);
                                    ui.checkbox(&mut self.tile_enabled, s.vtf_tile);
                                    vtf_info_dot(ui, vtf_tip(lang, "tile"), dark);
                                });

                                ui.horizontal(|ui| {
                                    ui.label(format!("{}:", s.vtf_channel));
                                    egui::ComboBox::from_id_salt("vtf_channel_view")
                                        .selected_text(self.channel.label())
                                        .show_ui(ui, |ui| {
                                            for c in [
                                                ChannelView::Rgba,
                                                ChannelView::Rgb,
                                                ChannelView::Red,
                                                ChannelView::Green,
                                                ChannelView::Blue,
                                                ChannelView::AlphaOnly,
                                            ] {
                                                if ui.selectable_value(&mut self.channel, c, c.label()).clicked() {
                                                    reupload = true;
                                                }
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "channel"), dark);
                                });

                                ui.add_space(4.0);
                                ui.label(format!("{}:", s.vtf_zoom));
                                ui.horizontal(|ui| {
                                    ui.add(egui::Slider::new(&mut self.zoom, 10.0..=800.0).suffix("%"));
                                    if ui.add(ruled_button(s.vtf_fit, dark)).clicked() {
                                        self.zoom = 100.0;
                                        self.offset = Vec2::ZERO;
                                    }
                                });

                                ui.separator();
                                ui.label(&self.info_size);
                                ui.label(&self.info_version);
                                ui.label(&self.info_format);
                                if !self.info_compression.is_empty() {
                                    ui.label(&self.info_compression);
                                }
                                if let Some(ref vtf) = self.vtf {
                                    ui.label(format!(
                                        "Reflectivity: [{:.3}, {:.3}, {:.3}]",
                                        vtf.reflectivity[0], vtf.reflectivity[1], vtf.reflectivity[2]
                                    ));
                                    ui.label(format!("Flags: 0x{:08X} | Mips: {} | Frames: {}", vtf.flags, vtf.mipmap_count, vtf.frames));
                                    ui.label(format!("File bytes: {} b", vtf.to_bytes().len()));
                                }
                            }
                            EditorTab::Config => {
                                egui::Grid::new("vtf_cfg_grid").num_columns(3).spacing([6.0, 6.0]).show(ui, |ui| {
                                    ui.label(format!("{}:", s.vtf_version));
                                    egui::ComboBox::from_id_salt("vtf_ver_combo")
                                        .selected_text(format!("7.{}", self.cfg.version_minor))
                                        .show_ui(ui, |ui| {
                                            for ver in 0..=6u32 {
                                                ui.selectable_value(&mut self.cfg.version_minor, ver, format!("7.{ver}"));
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "version"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_format));
                                    egui::ComboBox::from_id_salt("vtf_fmt_combo")
                                        .selected_text(self.cfg.format.name())
                                        .show_ui(ui, |ui| {
                                            for &fmt in ImageFormat::writable_formats() {
                                                ui.selectable_value(&mut self.cfg.format, fmt, fmt.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "format"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_resize_method));
                                    egui::ComboBox::from_id_salt("vtf_resize_combo")
                                        .selected_text(self.cfg.resize_method.name())
                                        .show_ui(ui, |ui| {
                                            for &rm in ResizeMethod::all() {
                                                ui.selectable_value(&mut self.cfg.resize_method, rm, rm.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "resize"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_mip_filter));
                                    egui::ComboBox::from_id_salt("vtf_mipf_combo")
                                        .selected_text(self.cfg.mipmap_filter.name())
                                        .show_ui(ui, |ui| {
                                            for &mf in MipmapFilter::all() {
                                                ui.selectable_value(&mut self.cfg.mipmap_filter, mf, mf.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "mip_filter"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_bump_scale));
                                    ui.add(egui::DragValue::new(&mut self.cfg.bump_scale).speed(0.05).range(0.0..=16.0));
                                    vtf_info_dot(ui, vtf_tip(lang, "bump"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_start_frame));
                                    ui.add(egui::DragValue::new(&mut self.cfg.start_frame).range(0..=4096));
                                    vtf_info_dot(ui, vtf_tip(lang, "start_frame"), dark);
                                    ui.end_row();
                                });

                                ui.add_space(4.0);
                                if self.cfg.resize_method == ResizeMethod::Set {
                                    ui.horizontal(|ui| {
                                        ui.label(if es { "Tamaño exacto:" } else { "Explicit size:" });
                                        ui.add(egui::DragValue::new(&mut self.cfg.target_width).range(1..=8192).prefix("W:"));
                                        ui.add(egui::DragValue::new(&mut self.cfg.target_height).range(1..=8192).prefix("H:"));
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut self.cfg.resize_clamp,
                                        if es { "Limitar resolución máxima (Clamp)" } else { "Clamp maximum resolution" },
                                    );
                                });
                                if self.cfg.resize_clamp {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut self.cfg.resize_clamp_width).range(16..=8192).prefix("MaxW:"));
                                        ui.add(egui::DragValue::new(&mut self.cfg.resize_clamp_height).range(16..=8192).prefix("MaxH:"));
                                        ui.checkbox(
                                            &mut self.cfg.resize_clamp_aspect,
                                            if es { "Proporción" } else { "Aspect" },
                                        );
                                    });
                                }

                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.cfg.generate_mipmaps, s.vtf_gen_mips);
                                    vtf_info_dot(ui, vtf_tip(lang, "gen_mips"), dark);
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut self.cfg.normalize_normal_mips,
                                        if es { "Renormalizar mips de mapa normal" } else { "Renormalize normal-map mips" },
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut self.cfg.distance_field_alpha,
                                        if es { "Alpha por campo de distancia (SDF)" } else { "Distance Field Alpha (SDF)" },
                                    );
                                });
                                if self.cfg.distance_field_alpha {
                                    ui.horizontal(|ui| {
                                        ui.label(if es { "Radio SDF:" } else { "SDF radius:" });
                                        ui.add(egui::Slider::new(&mut self.cfg.distance_field_radius, 1.0..=64.0));
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut self.cfg.generate_spheremap,
                                        if es { "Generar SphereMap (7ª cara v7.0–7.4)" } else { "Generate SphereMap (7th face v7.0–7.4)" },
                                    );
                                });

                                if self.cfg.version_minor >= 6 {
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(if es { "Compresión auxiliar VTF 7.6 (AXC)" } else { "VTF 7.6 Auxiliary Compression (AXC)" })
                                            .strong()
                                            .size(11.5),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.label(if es { "Método:" } else { "Method:" });
                                        egui::ComboBox::from_id_salt("vtf_axc_method")
                                            .selected_text(if self.cfg.aux_compression_method == AUX_COMPRESSION_METHOD_ZSTD {
                                                "Zstd (93)"
                                            } else {
                                                "Deflate (8)"
                                            })
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut self.cfg.aux_compression_method, AUX_COMPRESSION_METHOD_DEFLATE, "Deflate (8)");
                                                ui.selectable_value(&mut self.cfg.aux_compression_method, AUX_COMPRESSION_METHOD_ZSTD, "Zstd (93)");
                                            });
                                        ui.label(if es { "Nivel:" } else { "Level:" });
                                        ui.add(egui::DragValue::new(&mut self.cfg.aux_compression_level).range(0..=9));
                                    });
                                }

                                if self.cfg.version_minor >= 3 {
                                    ui.separator();
                                    let mut has_lod = self.cfg.lod_clamp.is_some();
                                    if ui.checkbox(&mut has_lod, if es { "LOD Clamp (v7.3+)" } else { "LOD Clamp (v7.3+)" }).changed() {
                                        self.cfg.lod_clamp = if has_lod { Some((0, 0)) } else { None };
                                    }
                                    if let Some((ref mut lu, ref mut lv)) = self.cfg.lod_clamp {
                                        ui.horizontal(|ui| {
                                            ui.add(egui::DragValue::new(lu).range(0..=16).prefix("U:"));
                                            ui.add(egui::DragValue::new(lv).range(0..=16).prefix("V:"));
                                        });
                                    }
                                    let mut has_kvd = self.cfg.kvd_info.is_some();
                                    if ui.checkbox(&mut has_kvd, if es { "Metadatos KVD" } else { "KVD Metadata" }).changed() {
                                        self.cfg.kvd_info = if has_kvd { Some(String::new()) } else { None };
                                    }
                                    if let Some(ref mut kvd) = self.cfg.kvd_info {
                                        ui.add(egui::TextEdit::singleline(kvd).hint_text("KeyValues KVD..."));
                                    }
                                }
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut self.cfg.srgb_mips, s.vtf_srgb_mips).changed() {
                                        if self.cfg.srgb_mips {
                                            self.cfg.flags |= TEXTUREFLAGS_SRGB;
                                        } else {
                                            self.cfg.flags &= !TEXTUREFLAGS_SRGB;
                                        }
                                    }
                                    vtf_info_dot(ui, vtf_tip(lang, "srgb"), dark);
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.cfg.generate_thumbnail, s.vtf_gen_thumb);
                                    vtf_info_dot(ui, vtf_tip(lang, "thumb"), dark);
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.cfg.compute_reflectivity, s.vtf_compute_refl);
                                    vtf_info_dot(ui, vtf_tip(lang, "reflectivity"), dark);
                                });
                                ui.add_enabled_ui(!self.cfg.compute_reflectivity, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(s.vtf_reflectivity);
                                        ui.add(egui::DragValue::new(&mut self.cfg.reflectivity[0]).speed(0.01).range(0.0..=1.0));
                                        ui.add(egui::DragValue::new(&mut self.cfg.reflectivity[1]).speed(0.01).range(0.0..=1.0));
                                        ui.add(egui::DragValue::new(&mut self.cfg.reflectivity[2]).speed(0.01).range(0.0..=1.0));
                                    });
                                });

                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.gamma_enabled, s.vtf_gamma_enable);
                                    vtf_info_dot(ui, vtf_tip(lang, "gamma"), dark);
                                });
                                if self.gamma_enabled {
                                    ui.horizontal(|ui| {
                                        ui.label(s.vtf_gamma_value);
                                        ui.add(egui::Slider::new(&mut self.gamma_value, 0.2..=4.0));
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.dilate_alpha, s.vtf_dilate_alpha);
                                    vtf_info_dot(ui, vtf_tip(lang, "dilate"), dark);
                                });

                                ui.add_space(6.0);
                                let is_busy = self.worker_rx.is_some();
                                if ui.add_enabled(!is_busy, accent_button(s.vtf_apply_rebuild)).clicked() {
                                    self.apply_vtf_rebuild(ui.ctx(), es);
                                }
                            }
                            EditorTab::Flags => {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.add(ruled_button(s.vtf_flags_preset_none, dark)).clicked() {
                                        self.cfg.flags = 0;
                                    }
                                    if ui.add(ruled_button(s.vtf_flags_preset_sprite, dark)).clicked() {
                                        self.cfg.flags = TEXTUREFLAGS_NOMIP
                                            | TEXTUREFLAGS_NOLOD
                                            | TEXTUREFLAGS_CLAMPS
                                            | TEXTUREFLAGS_CLAMPT
                                            | TEXTUREFLAGS_EIGHTBITALPHA;
                                    }
                                    if ui.add(ruled_button(s.vtf_flags_preset_normal, dark)).clicked() {
                                        self.cfg.flags = TEXTUREFLAGS_NORMAL;
                                    }
                                });
                                ui.separator();
                                for &(bit, name) in ALL_VTF_FLAGS {
                                    ui.horizontal(|ui| {
                                        let mut checked = (self.cfg.flags & bit) != 0;
                                        if ui.checkbox(&mut checked, name).changed() {
                                            if checked {
                                                self.cfg.flags |= bit;
                                            } else {
                                                self.cfg.flags &= !bit;
                                            }
                                        }
                                        if let Some(help) = vtf_flag_doc(lang, name) {
                                            vtf_info_dot(ui, help, dark);
                                        }
                                    });
                                }
                                ui.add_space(6.0);
                                let is_busy = self.worker_rx.is_some();
                                if ui.add_enabled(!is_busy, accent_button(s.vtf_apply_rebuild)).clicked() {
                                    self.apply_vtf_rebuild(ui.ctx(), es);
                                }
                            }
                            EditorTab::NormalMap => {
                                egui::Grid::new("vtf_norm_grid").num_columns(3).spacing([6.0, 6.0]).show(ui, |ui| {
                                    ui.label(format!("{}:", s.vtf_normal_kernel));
                                    egui::ComboBox::from_id_salt("vtf_norm_kernel")
                                        .selected_text(self.normal_kernel.name())
                                        .show_ui(ui, |ui| {
                                            for &k in KernelFilter::all() {
                                                ui.selectable_value(&mut self.normal_kernel, k, k.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "normal_kernel"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_normal_height));
                                    egui::ComboBox::from_id_salt("vtf_norm_height")
                                        .selected_text(self.normal_height.name())
                                        .show_ui(ui, |ui| {
                                            for &h in HeightConversionMethod::all() {
                                                ui.selectable_value(&mut self.normal_height, h, h.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "normal_height"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_normal_alpha));
                                    egui::ComboBox::from_id_salt("vtf_norm_alpha")
                                        .selected_text(self.normal_alpha.name())
                                        .show_ui(ui, |ui| {
                                            for &a in NormalAlphaResult::all() {
                                                ui.selectable_value(&mut self.normal_alpha, a, a.name());
                                            }
                                        });
                                    vtf_info_dot(ui, vtf_tip(lang, "normal_alpha"), dark);
                                    ui.end_row();

                                    ui.label(format!("{}:", s.vtf_normal_scale));
                                    ui.add(egui::Slider::new(&mut self.normal_scale, 0.1..=20.0));
                                    vtf_info_dot(ui, vtf_tip(lang, "normal_scale"), dark);
                                    ui.end_row();
                                });
                                ui.add_space(6.0);
                                let is_busy = self.worker_rx.is_some();
                                if ui.add_enabled(!is_busy, accent_button(s.vtf_normal_generate)).clicked() {
                                    self.apply_normal_map(ui.ctx(), es);
                                }
                            }
                        }

                        ui.separator();
                        // I/O Actions: Import Image -> VTF, Save to Pack, Export VTF, Export PNG
                        ui.horizontal_wrapped(|ui| {
                            if !read_only {
                                if let Some(ref vtf) = self.vtf {
                                    if ui
                                        .add_enabled(self.vtf_modified, accent_button(s.vtf_save_to_pack))
                                        .clicked()
                                    {
                                        self.pending_save_vtf = Some(vtf.to_bytes().to_vec());
                                        self.vtf_modified = false;
                                    }
                                }
                            }
                            if ui.add(ruled_button(s.vtf_import_image, dark)).clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Images", &["png", "jpg", "jpeg", "tga", "bmp", "webp"])
                                    .pick_file()
                                {
                                    if let Ok(bytes) = std::fs::read(&path) {
                                        if let Ok(img) = image::load_from_memory(&bytes) {
                                            let rgba = img.to_rgba8();
                                            let (w, h) = (rgba.width(), rgba.height());
                                            let mut opts = self.cfg.clone();
                                            opts.gamma_correction = if self.gamma_enabled {
                                                Some(self.gamma_value)
                                            } else {
                                                None
                                            };
                                            match Vtf::from_rgba8888(w, h, rgba.as_raw(), &opts) {
                                                Ok(vtf) => {
                                                    if !read_only {
                                                        self.pending_save_vtf = Some(vtf.to_bytes().to_vec());
                                                        self.vtf_modified = false;
                                                    } else {
                                                        self.vtf_modified = true;
                                                    }
                                                    self.set_vtf(ui.ctx(), vtf);
                                                }
                                                Err(e) => {
                                                    self.error = Some(format!("Import VTF error: {e}"));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(ref vtf) = self.vtf {
                                if ui.add(ruled_button(s.vtf_export_vtf, dark)).clicked() {
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .add_filter("Valve Texture", &["vtf"])
                                        .set_file_name("texture.vtf")
                                        .save_file()
                                    {
                                        let _ = std::fs::write(dest, vtf.to_bytes());
                                    }
                                }
                            }
                                    if let Some((w, h, ref rgba)) = self.raw_rgba {
                                if ui.add(ruled_button(s.vtf_export_png, dark)).clicked() {
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .add_filter("PNG Image", &["png"])
                                        .set_file_name("texture.png")
                                        .save_file()
                                    {
                                        if let Some(img) = image::RgbaImage::from_raw(w, h, rgba.clone()) {
                                            let mut out = Cursor::new(Vec::new());
                                            if img.write_to(&mut out, image::ImageFormat::Png).is_ok() {
                                                let _ = std::fs::write(dest, out.into_inner());
                                            }
                                        }
                                    }
                                }
                            }
                            if !read_only && self.vtf.is_some() && !self.source_path.is_empty() {
                                if ui
                                    .add(ruled_button(
                                        if self.vmt_gen_open {
                                            if es { "Cerrar .VMT" } else { "Close .VMT" }
                                        } else if es {
                                            "Generar .VMT"
                                        } else {
                                            "Generate .VMT"
                                        },
                                        dark,
                                    ))
                                    .clicked()
                                {
                                    self.vmt_gen_open = !self.vmt_gen_open;
                                    if self.vmt_gen_open {
                                        let low = self.source_path.to_ascii_lowercase();
                                        self.vmt_shader_idx = if low.contains("models/") { 1 } else { 0 };
                                        self.vmt_translucent = self.has_alpha;
                                    }
                                }
                            }
                        });

                        // Generate companion .vmt material descriptor
                        if self.vmt_gen_open && !read_only && !self.source_path.is_empty() {
                            const VMT_SHADERS: &[&str] = &[
                                "LightmappedGeneric",
                                "VertexLitGeneric",
                                "UnlitGeneric",
                            ];
                            let (vmt_target, base_tex) = derive_vmt_and_basetexture_paths(&self.source_path);
                            ui.add_space(4.0);
                            well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(if es { "Generador .VMT" } else { ".VMT Generator" })
                                        .strong()
                                        .size(11.5)
                                        .color(accent_color(dark)),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{} -> {vmt_target}", "$basetexture"))
                                        .size(10.0)
                                        .monospace()
                                        .color(text_muted(dark)),
                                );
                                ui.horizontal(|ui| {
                                    ui.label("Shader:");
                                    egui::ComboBox::from_id_salt("vmt_shader_combo")
                                        .selected_text(VMT_SHADERS[self.vmt_shader_idx.min(2)])
                                        .show_ui(ui, |ui| {
                                            for (i, &sh) in VMT_SHADERS.iter().enumerate() {
                                                ui.selectable_value(&mut self.vmt_shader_idx, i, sh);
                                            }
                                        });
                                });
                                ui.horizontal(|ui| {
                                    ui.label("$surfaceprop:");
                                    ui.add(egui::TextEdit::singleline(&mut self.vmt_surfaceprop).desired_width(110.0));
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut self.vmt_translucent, "$translucent");
                                    ui.checkbox(&mut self.vmt_alphatest, "$alphatest");
                                    ui.checkbox(&mut self.vmt_nocull, "$nocull");
                                    ui.checkbox(&mut self.vmt_halflambert, "$halflambert");
                                    ui.checkbox(&mut self.vmt_selfillum, "$selfillum");
                                    ui.checkbox(&mut self.vmt_additive, "$additive");
                                });
                                ui.add_space(4.0);
                                if ui.add(accent_button(if es { "Crear .VMT en VPK" } else { "Create .VMT in VPK" })).clicked() {
                                    let shader = VMT_SHADERS[self.vmt_shader_idx.min(2)];
                                    let mut lines = vec![
                                        format!("\"{shader}\""),
                                        "{".to_string(),
                                        format!("\t\"$basetexture\" \"{base_tex}\""),
                                    ];
                                    let sp = self.vmt_surfaceprop.trim();
                                    if !sp.is_empty() && sp != "default" {
                                        lines.push(format!("\t\"$surfaceprop\" \"{sp}\""));
                                    }
                                    if self.vmt_translucent {
                                        lines.push("\t\"$translucent\" 1".to_string());
                                    }
                                    if self.vmt_alphatest {
                                        lines.push("\t\"$alphatest\" 1".to_string());
                                    }
                                    if self.vmt_nocull {
                                        lines.push("\t\"$nocull\" 1".to_string());
                                    }
                                    if self.vmt_halflambert {
                                        lines.push("\t\"$halflambert\" 1".to_string());
                                    }
                                    if self.vmt_selfillum {
                                        lines.push("\t\"$selfillum\" 1".to_string());
                                    }
                                    if self.vmt_additive {
                                        lines.push("\t\"$additive\" 1".to_string());
                                    }
                                    lines.push("}".to_string());
                                    let body = lines.join("\r\n");
                                    self.pending_create_entry = Some((vmt_target, body.into_bytes()));
                                    self.vmt_gen_open = false;
                                }
                            });
                        }

                        if self.vtf_modified {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(s.vtf_unsaved_vtf).size(11.0).color(text_muted(dark)));
                        }
                        if let Some(secs) = self.last_build_secs {
                            ui.label(
                                egui::RichText::new(if es {
                                    format!("Última compilación: {secs:.2}s")
                                } else {
                                    format!("Last rebuild: {secs:.2}s")
                                })
                                .font(egui::FontId::monospace(10.5))
                                .color(cool_color(dark)),
                            );
                        }
                    });

                if redecode {
                    self.decode_vtf_frame(ui.ctx());
                } else if reupload {
                    self.upload_raw_texture(ui.ctx());
                }
            });
        } else if show_overlay && self.panel_mode == TexPanelMode::Editor {
            self.render_editor_side_panel(ui, lang, read_only);
        }

        // Quick Photoshop-style tool hotkeys inside EditorVTF when not typing
        if self.panel_mode == TexPanelMode::Editor
            && self.editor_doc.is_some()
            && !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            ui.input(|i| {
                if i.key_pressed(egui::Key::V) {
                    self.editor_tool = EditorTool::Move;
                } else if i.key_pressed(egui::Key::B) {
                    self.editor_tool = EditorTool::Brush;
                } else if i.key_pressed(egui::Key::E) {
                    self.editor_tool = EditorTool::Eraser;
                } else if i.key_pressed(egui::Key::I) {
                    self.editor_tool = EditorTool::Eyedropper;
                } else if i.key_pressed(egui::Key::G) {
                    self.editor_tool = EditorTool::Bucket;
                } else if i.key_pressed(egui::Key::T) {
                    self.editor_tool = EditorTool::Text;
                } else if i.key_pressed(egui::Key::U) {
                    self.editor_tool = EditorTool::Rect;
                }
            });
        }

        // Main Texture Canvas
        let avail = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(avail.max(Vec2::splat(64.0)), Sense::click_and_drag());
        let corner_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, rect.bottom() - 40.0),
            Vec2::splat(30.0),
        );
        let corner_btn_resp = if rect.width() > 90.0 && rect.height() > 90.0 {
            let tip = if *fullscreen { s.eye_hide_tip } else { s.fullscreen_tip };
            Some(
                ui.interact(corner_btn_rect, ui.id().with("tex_corner_fs"), Sense::click())
                    .on_hover_text(tip),
            )
        } else {
            None
        };
        let corner_active = corner_btn_resp
            .as_ref()
            .map(|e| e.hovered() || e.is_pointer_button_down_on())
            .unwrap_or(false);
        let speed_mult = camera_speed.clamp(0.1, 10.0);

        let editing_canvas_active = self.panel_mode == TexPanelMode::Editor && self.editor_doc.is_some() && !corner_active;

        if editing_canvas_active {
            // Right-drag or Middle-drag always pans the canvas smoothly while painting/moving/resizing
            if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
                self.offset += response.drag_delta() * speed_mult;
            }
        } else if response.dragged() && !corner_active {
            self.offset += response.drag_delta() * speed_mult;
        }

        if editing_canvas_active {
            let tex_dims = self.editor_doc.as_ref().map(|d| (d.width, d.height));
            if let Some((tw, th)) = tex_dims {
                let ptr_pos = response.interact_pointer_pos();
                let mut editor_changed = false;

                // Corner resize handle hit-test on active Text layer when transform controls are active
                let active_text_bounds = self
                    .editor_doc
                    .as_ref()
                    .and_then(|d| d.layers.get(d.active_layer))
                    .and_then(|l| l.text_data().map(|td| td.bounds));

                // Auto-select & direct click-to-edit on clicked Text layer (plus auto-center magnetic snap drag)
                if response.secondary_clicked() {
                    if let Some(hp) = response.hover_pos() {
                        let [hx, hy] = screen_to_tex_px(hp, rect, self.offset, self.zoom, tw, th);
                        if let Some(ref mut doc) = self.editor_doc {
                            if let Some(hit_idx) = doc.hit_test_text_layer(hx, hy) {
                                doc.active_layer = hit_idx;
                            }
                        }
                    }
                }

                if matches!(self.editor_tool, EditorTool::Move | EditorTool::Text) {
                    if response.drag_started_by(egui::PointerButton::Primary) || response.clicked_by(egui::PointerButton::Primary) {
                        if let Some(p) = ptr_pos {
                            let [px, py] = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                            // Check if user grabbed the top rotation knob (Ctrl+T / active Text) or a corner resize handle
                            let mut hit_rotate = false;
                            let mut hit_corner = None;
                            if self.show_transform_controls || self.text_transform_rotate {
                                if let Some([bx, by, bw, bh]) = active_text_bounds {
                                    let cx_px = bx + bw * 0.5;
                                    let cy_px = by + bh * 0.5;
                                    let ang = self
                                        .editor_doc
                                        .as_ref()
                                        .and_then(|d| d.layers.get(d.active_layer))
                                        .and_then(|l| l.text_data().map(|td| td.angle_deg))
                                        .unwrap_or(0.0);
                                    let rot_rad = ang.to_radians();
                                    let top_mid = Pos2::new(
                                        cx_px + (bh * 0.5) * rot_rad.sin(),
                                        cy_px - (bh * 0.5) * rot_rad.cos(),
                                    );
                                    let top_mid_scr = tex_px_to_screen([top_mid.x, top_mid.y], rect, self.offset, self.zoom, tw, th);
                                    let up_scr = Vec2::new(rot_rad.sin(), -rot_rad.cos()).normalized();
                                    let knob_scr = top_mid_scr + up_scr * 24.0;
                                    if knob_scr.distance(p) <= 13.0 {
                                        hit_rotate = true;
                                    } else {
                                        let corners = [
                                            ([bx, by], [bx + bw, by + bh]),             // TL -> anchor BR
                                            ([bx + bw, by], [bx, by + bh]),             // TR -> anchor BL
                                            ([bx, by + bh], [bx + bw, by]),             // BL -> anchor TR
                                            ([bx + bw, by + bh], [bx, by]),             // BR -> anchor TL
                                        ];
                                        for (ci, (c_px, opp_px)) in corners.iter().enumerate() {
                                            let sp = tex_px_to_screen(*c_px, rect, self.offset, self.zoom, tw, th);
                                            if sp.distance(p) <= 12.0 {
                                                hit_corner = Some((ci, *opp_px, [bx, by, bw, bh]));
                                                break;
                                            }
                                        }
                                    }
                                }
                            }

                            if hit_rotate {
                                self.inline_text_edit = None;
                                if let Some(ref doc) = self.editor_doc {
                                    let act = doc.active_layer;
                                    if let Some(td) = doc.layers.get(act).and_then(|l| l.text_data()) {
                                        let [bx, by, bw, bh] = td.bounds;
                                        let cpx = [bx + bw * 0.5, by + bh * 0.5];
                                        let a0 = (py - cpx[1]).atan2(px - cpx[0]);
                                        self.transform_drag = Some(TransformDrag::RotateText {
                                            layer_idx: act,
                                            center_px: cpx,
                                            start_mouse_angle: a0,
                                            orig_angle_deg: td.angle_deg,
                                            pushed_hist: false,
                                        });
                                    }
                                }
                            } else if let Some((_, anchor_px, orig_b)) = hit_corner {
                                self.inline_text_edit = None;
                                if let Some(ref doc) = self.editor_doc {
                                    let act = doc.active_layer;
                                    if let Some(td) = doc.layers.get(act).and_then(|l| l.text_data()) {
                                        let orig_diag = (orig_b[2].hypot(orig_b[3])).max(12.0);
                                        self.transform_drag = Some(TransformDrag::ResizeText {
                                            layer_idx: act,
                                            anchor_px,
                                            orig_diag,
                                            orig_size: td.size_px,
                                            orig_pos: td.pos_xy,
                                            pushed_hist: false,
                                        });
                                    }
                                }
                            } else {
                                // Auto-select clicked Text layer (exact Photoshop "Selección automática")
                                let mut hit_text_layer = None;
                                if self.auto_select_layer {
                                    if let Some(ref mut doc) = self.editor_doc {
                                        if let Some(hit_idx) = doc.hit_test_text_layer(px, py) {
                                            doc.active_layer = hit_idx;
                                            hit_text_layer = Some(hit_idx);
                                        }
                                    }
                                } else if active_text_bounds
                                    .map(|[bx, by, bw, bh]| px >= bx - 6.0 && px <= bx + bw + 6.0 && py >= by - 6.0 && py <= by + bh + 6.0)
                                    .unwrap_or(false)
                                {
                                    hit_text_layer = self.editor_doc.as_ref().map(|d| d.active_layer);
                                }

                                if let Some(idx) = hit_text_layer {
                                    if response.clicked_by(egui::PointerButton::Primary) {
                                        // Direct click on Text activates live inline text editing right on canvas!
                                        self.inline_text_edit = Some(idx);
                                    } else if response.drag_started_by(egui::PointerButton::Primary) {
                                        self.inline_text_edit = None;
                                        let start_c = self
                                            .editor_doc
                                            .as_ref()
                                            .and_then(|d| d.layer_center_px(idx))
                                            .unwrap_or([px, py]);
                                        self.transform_drag = Some(TransformDrag::MoveLayer {
                                            layer_idx: idx,
                                            start_center: start_c,
                                            start_ptr: [px, py],
                                            pushed_hist: false,
                                        });
                                    }
                                } else if self.editor_tool == EditorTool::Text && response.clicked_by(egui::PointerButton::Primary) {
                                    // Clicking open space with Text tool creates a new movable/resizable/inline-editable Text layer right there
                                    let fonts = system_fonts_catalog();
                                    let fentry = fonts.get(self.selected_font_idx);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        let new_idx = doc.add_text_layer(TextLayerData {
                                            text: if self.text_input.trim().is_empty() { "Nuevo texto".into() } else { self.text_input.clone() },
                                            font_path: fentry.map(|f| f.path.clone()),
                                            font_name: fentry.map(|f| f.display_name.clone()).unwrap_or_else(|| "Default".into()),
                                            size_px: self.text_size_px,
                                            pos_xy: [px.clamp(0.0, tw as f32), py.clamp(0.0, th as f32)],
                                            color: self.text_color,
                                            outline: self.text_outline,
                                            outline_color: self.text_outline_color,
                                            outline_px: self.text_outline_px,
                                            shadow: self.text_shadow,
                                            shadow_color: self.text_shadow_color,
                                            shadow_offset: self.text_shadow_offset,
                                            angle_deg: 0.0,
                                            bounds: [0.0; 4],
                                        });
                                        self.inline_text_edit = Some(new_idx);
                                        editor_changed = true;
                                    }
                                } else if self.editor_tool == EditorTool::Move && response.drag_started_by(egui::PointerButton::Primary) {
                                    self.inline_text_edit = None;
                                    if let Some(ref doc) = self.editor_doc {
                                        let act = doc.active_layer;
                                        if self.text_transform_rotate {
                                            if let Some(td) = doc.layers.get(act).and_then(|l| l.text_data()) {
                                                let [bx, by, bw, bh] = td.bounds;
                                                let cpx = [bx + bw * 0.5, by + bh * 0.5];
                                                let a0 = (py - cpx[1]).atan2(px - cpx[0]);
                                                self.transform_drag = Some(TransformDrag::RotateText {
                                                    layer_idx: act,
                                                    center_px: cpx,
                                                    start_mouse_angle: a0,
                                                    orig_angle_deg: td.angle_deg,
                                                    pushed_hist: false,
                                                });
                                            }
                                        } else {
                                            let start_c = doc.layer_center_px(act).unwrap_or([px, py]);
                                            self.transform_drag = Some(TransformDrag::MoveLayer {
                                                layer_idx: act,
                                                start_center: start_c,
                                                start_ptr: [px, py],
                                                pushed_hist: false,
                                            });
                                        }
                                    }
                                } else if response.clicked_by(egui::PointerButton::Primary) {
                                    self.inline_text_edit = None;
                                }
                            }
                        }
                    } else if response.dragged_by(egui::PointerButton::Primary) {
                        if let (Some(p), Some(mut drag)) = (ptr_pos, self.transform_drag.take()) {
                            let [px, py] = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                            match &mut drag {
                                TransformDrag::MoveLayer {
                                    layer_idx,
                                    start_center,
                                    start_ptr,
                                    pushed_hist,
                                } => {
                                    let raw_cx = start_center[0] + (px - start_ptr[0]);
                                    let raw_cy = start_center[1] + (py - start_ptr[1]);
                                    let canvas_cx = tw as f32 * 0.5;
                                    let canvas_cy = th as f32 * 0.5;
                                    let snap_tx = (tw as f32 * 0.035).clamp(6.0, 18.0);
                                    let snap_ty = (th as f32 * 0.035).clamp(6.0, 18.0);
                                    let snap_x = self.auto_center_snap && (raw_cx - canvas_cx).abs() <= snap_tx;
                                    let snap_y = self.auto_center_snap && (raw_cy - canvas_cy).abs() <= snap_ty;
                                    let target_cx = if snap_x { canvas_cx } else { raw_cx };
                                    let target_cy = if snap_y { canvas_cy } else { raw_cy };
                                    self.snap_guides = [snap_x, snap_y];
                                    if let Some(ref mut doc) = self.editor_doc {
                                        if !*pushed_hist {
                                            doc.push_history();
                                            *pushed_hist = true;
                                        }
                                        if doc.move_layer_center_to(*layer_idx, target_cx, target_cy) {
                                            editor_changed = true;
                                        }
                                    }
                                }
                                TransformDrag::ResizeText {
                                    layer_idx,
                                    anchor_px,
                                    orig_diag,
                                    orig_size,
                                    orig_pos,
                                    pushed_hist,
                                } => {
                                    let cur_diag = (px - anchor_px[0]).hypot(py - anchor_px[1]).max(6.0);
                                    let ratio = (cur_diag / (*orig_diag).max(1.0)).clamp(0.15, 10.0);
                                    let new_size = (*orig_size * ratio).clamp(6.0, 512.0);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        if !*pushed_hist {
                                            doc.push_history();
                                            *pushed_hist = true;
                                        }
                                        if let Some(layer) = doc.layers.get_mut(*layer_idx) {
                                            if let LayerKind::Text(ref mut td) = layer.kind {
                                                td.size_px = new_size;
                                                td.pos_xy = [
                                                    anchor_px[0] + (orig_pos[0] - anchor_px[0]) * (new_size / (*orig_size).max(1.0)),
                                                    anchor_px[1] + (orig_pos[1] - anchor_px[1]) * (new_size / (*orig_size).max(1.0)),
                                                ];
                                            }
                                        }
                                        if doc.rerender_text_layer(*layer_idx) {
                                            editor_changed = true;
                                        }
                                    }
                                }
                                TransformDrag::RotateText {
                                    layer_idx,
                                    center_px,
                                    start_mouse_angle,
                                    orig_angle_deg,
                                    pushed_hist,
                                } => {
                                    let cur_a = (py - center_px[1]).atan2(px - center_px[0]);
                                    let mut delta_deg = (cur_a - *start_mouse_angle).to_degrees();
                                    let mut next_deg = *orig_angle_deg + delta_deg;
                                    if ui.input(|i| i.modifiers.shift) {
                                        next_deg = (next_deg / 15.0).round() * 15.0;
                                    }
                                    while next_deg > 180.0 {
                                        next_deg -= 360.0;
                                    }
                                    while next_deg < -180.0 {
                                        next_deg += 360.0;
                                    }
                                    if (delta_deg).abs() > 0.1 {
                                        if let Some(ref mut doc) = self.editor_doc {
                                            if !*pushed_hist {
                                                doc.push_history();
                                                *pushed_hist = true;
                                            }
                                            if let Some(layer) = doc.layers.get_mut(*layer_idx) {
                                                if let LayerKind::Text(ref mut td) = layer.kind {
                                                    td.angle_deg = next_deg;
                                                }
                                            }
                                            if doc.rerender_text_layer(*layer_idx) {
                                                editor_changed = true;
                                            }
                                        }
                                    }
                                    let _ = &mut delta_deg;
                                }
                            }
                            self.transform_drag = Some(drag);
                        }
                    } else if response.drag_stopped_by(egui::PointerButton::Primary) || !response.is_pointer_button_down_on() {
                        self.transform_drag = None;
                        self.snap_guides = [false, false];
                    }
                } else {
                    match self.editor_tool {
                        EditorTool::Move | EditorTool::Text => {}
                        EditorTool::Brush | EditorTool::Eraser => {
                            let erase = self.editor_tool == EditorTool::Eraser;
                            if response.drag_started_by(egui::PointerButton::Primary) {
                                if let Some(ref mut doc) = self.editor_doc {
                                    doc.push_history();
                                }
                                if let Some(p) = ptr_pos {
                                    let px = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    self.stroke_last_px = Some(px);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        doc.paint_brush_segment(
                                            px,
                                            px,
                                            self.brush_size * 0.5,
                                            self.brush_hardness,
                                            self.brush_opacity,
                                            self.brush_color,
                                            erase,
                                        );
                                        editor_changed = true;
                                    }
                                }
                            } else if response.dragged_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    let cur = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    let prev = self.stroke_last_px.unwrap_or(cur);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        doc.paint_brush_segment(
                                            prev,
                                            cur,
                                            self.brush_size * 0.5,
                                            self.brush_hardness,
                                            self.brush_opacity,
                                            self.brush_color,
                                            erase,
                                        );
                                        editor_changed = true;
                                    }
                                    self.stroke_last_px = Some(cur);
                                }
                            } else if response.clicked_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    let px = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        doc.push_history();
                                        doc.paint_brush_segment(
                                            px,
                                            px,
                                            self.brush_size * 0.5,
                                            self.brush_hardness,
                                            self.brush_opacity,
                                            self.brush_color,
                                            erase,
                                        );
                                        editor_changed = true;
                                    }
                                }
                                self.stroke_last_px = None;
                            } else {
                                self.stroke_last_px = None;
                            }
                        }
                        EditorTool::Rect => {
                            if response.drag_started_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    let px = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    self.rect_drag_start = Some(px);
                                    self.rect_drag_cur = Some(px);
                                }
                            } else if response.dragged_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    self.rect_drag_cur = Some(screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th));
                                }
                            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                                if let (Some(a), Some(b)) = (self.rect_drag_start.take(), self.rect_drag_cur.take()) {
                                    if let Some(ref mut doc) = self.editor_doc {
                                        doc.draw_rectangle(
                                            a[0],
                                            a[1],
                                            b[0],
                                            b[1],
                                            self.brush_color,
                                            self.rect_filled,
                                            self.rect_stroke,
                                            self.rect_radius,
                                            self.brush_opacity,
                                        );
                                        editor_changed = true;
                                    }
                                }
                            }
                        }
                        EditorTool::Bucket => {
                            if response.clicked_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    let px = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    if let Some(ref mut doc) = self.editor_doc {
                                        doc.flood_fill(px[0].floor() as i32, px[1].floor() as i32, self.brush_color, self.bucket_tol);
                                        editor_changed = true;
                                    }
                                }
                            }
                        }
                        EditorTool::Eyedropper => {
                            if response.clicked_by(egui::PointerButton::Primary) || response.dragged_by(egui::PointerButton::Primary) {
                                if let Some(p) = ptr_pos {
                                    let px = screen_to_tex_px(p, rect, self.offset, self.zoom, tw, th);
                                    if let Some(ref doc) = self.editor_doc {
                                        if let Some(c) = doc.sample_pixel(px[0].floor() as i32, px[1].floor() as i32) {
                                            self.brush_color = c;
                                            self.text_color = c;
                                            self.picker_hsv = rgb_to_hsv(c);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if editor_changed {
                    self.sync_editor_to_preview(ui.ctx());
                }
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(10.0, 800.0);
            }
        }
        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let mult = if ui.input(|i| i.modifiers.shift) { 2.2 } else { 1.0 };
            let speed = 520.0 * dt * mult * speed_mult;
            let mut delta = Vec2::ZERO;
            ui.input(|i| {
                if i.key_down(egui::Key::W) {
                    delta.y += speed;
                }
                if i.key_down(egui::Key::S) {
                    delta.y -= speed;
                }
                if i.key_down(egui::Key::A) {
                    delta.x += speed;
                }
                if i.key_down(egui::Key::D) {
                    delta.x -= speed;
                }
            });
            if delta != Vec2::ZERO {
                self.offset += delta;
                ui.ctx().request_repaint();
            }
        }

        let painter = ui.painter_at(rect);
        let canvas_bg = self.backdrop.pure_color().unwrap_or(crate::theme::STUDIO_GRAY_BG);
        painter.rect_filled(rect, CornerRadius::same(4), canvas_bg);
        if let Some(ref tex) = self.texture {
            let scale = self.zoom / 100.0;
            let tex_sz = tex.size_vec2() * scale;
            let center = rect.center() + self.offset;
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

            if self.tile_enabled {
                for ix in -1..=1 {
                    for iy in -1..=1 {
                        let c = center + Vec2::new(ix as f32 * tex_sz.x, iy as f32 * tex_sz.y);
                        let img_rect = Rect::from_center_size(c, tex_sz);
                        painter.image(tex.id(), img_rect, uv, Color32::WHITE);
                    }
                }
            } else {
                let img_rect = Rect::from_center_size(center, tex_sz);
                if self.backdrop == BackdropColor::Theme {
                    draw_checkerboard(&painter, img_rect.intersect(rect), dark);
                }
                painter.image(tex.id(), img_rect, uv, Color32::WHITE);
            }
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "...",
                egui::FontId::proportional(14.0),
                text_secondary(dark),
            );
        }

        // EditorVTF interactive canvas guides (transform box + resize handles for Text, brush ring, rect drag box)
        if editing_canvas_active {
            if let Some(ref doc) = self.editor_doc {
                let tw = doc.width;
                let th = doc.height;
                let scale = (self.zoom / 100.0).max(0.01);

                // Auto-center alignment crosshairs when snapped cleanly onto horizontal/vertical center
                if self.snap_guides[0] || self.snap_guides[1] {
                    let ftl = tex_px_to_screen([0.0, 0.0], rect, self.offset, self.zoom, tw, th);
                    let fbr = tex_px_to_screen([tw as f32, th as f32], rect, self.offset, self.zoom, tw, th);
                    let frame_r = Rect::from_min_max(ftl, fbr);
                    let snap_stroke = Stroke::new(1.4_f32, Color32::from_rgb(72, 224, 255));
                    if self.snap_guides[0] {
                        let cx_scr = tex_px_to_screen([tw as f32 * 0.5, 0.0], rect, self.offset, self.zoom, tw, th).x;
                        painter.line_segment(
                            [Pos2::new(cx_scr, frame_r.top()), Pos2::new(cx_scr, frame_r.bottom())],
                            snap_stroke,
                        );
                    }
                    if self.snap_guides[1] {
                        let cy_scr = tex_px_to_screen([0.0, th as f32 * 0.5], rect, self.offset, self.zoom, tw, th).y;
                        painter.line_segment(
                            [Pos2::new(frame_r.left(), cy_scr), Pos2::new(frame_r.right(), cy_scr)],
                            snap_stroke,
                        );
                    }
                }

                // Canvas Frame Guide ("Marco") so users see exact texture bounds while moving textures
                if self.show_canvas_frame {
                    let ftl = tex_px_to_screen([0.0, 0.0], rect, self.offset, self.zoom, tw, th);
                    let fbr = tex_px_to_screen([tw as f32, th as f32], rect, self.offset, self.zoom, tw, th);
                    let frame_r = Rect::from_min_max(ftl, fbr);
                    painter.rect_stroke(
                        frame_r,
                        CornerRadius::ZERO,
                        Stroke::new(2.2_f32, Color32::from_rgba_unmultiplied(15, 18, 24, 200)),
                        egui::StrokeKind::Outside,
                    );
                    painter.rect_stroke(
                        frame_r,
                        CornerRadius::ZERO,
                        Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(245, 248, 255, 225)),
                        egui::StrokeKind::Outside,
                    );
                    let tick = 10.0;
                    let c_stroke = Stroke::new(2.0_f32, accent_color(dark));
                    for (cx, cy, sx, sy) in [
                        (frame_r.left(), frame_r.top(), 1.0, 1.0),
                        (frame_r.right(), frame_r.top(), -1.0, 1.0),
                        (frame_r.left(), frame_r.bottom(), 1.0, -1.0),
                        (frame_r.right(), frame_r.bottom(), -1.0, -1.0),
                    ] {
                        let corner = Pos2::new(cx, cy);
                        painter.line_segment([corner, corner + Vec2::new(tick * sx, 0.0)], c_stroke);
                        painter.line_segment([corner, corner + Vec2::new(0.0, tick * sy)], c_stroke);
                    }
                }

                // Transform bounding box, corner resize handles, & Ctrl+T rotation knob for active Text layer
                if self.show_transform_controls || self.text_transform_rotate || matches!(self.editor_tool, EditorTool::Move | EditorTool::Text) {
                    if let Some(td) = doc.layers.get(doc.active_layer).and_then(|l| l.text_data()) {
                        let [bx, by, bw, bh] = td.bounds;
                        let tl = tex_px_to_screen([bx, by], rect, self.offset, self.zoom, tw, th);
                        let br = tex_px_to_screen([bx + bw, by + bh], rect, self.offset, self.zoom, tw, th);
                        let box_r = Rect::from_min_max(tl, br);
                        let box_col = if self.text_transform_rotate { accent_color(dark) } else { cool_color(dark) };
                        painter.rect_stroke(
                            box_r,
                            CornerRadius::ZERO,
                            Stroke::new(1.4_f32, box_col),
                            egui::StrokeKind::Outside,
                        );
                        for cp in [
                            box_r.left_top(),
                            box_r.right_top(),
                            box_r.left_bottom(),
                            box_r.right_bottom(),
                            Pos2::new(box_r.center().x, box_r.top()),
                            Pos2::new(box_r.center().x, box_r.bottom()),
                            Pos2::new(box_r.left(), box_r.center().y),
                            Pos2::new(box_r.right(), box_r.center().y),
                        ] {
                            let hr = Rect::from_center_size(cp, Vec2::splat(7.0));
                            painter.rect_filled(hr, CornerRadius::same(1), Color32::WHITE);
                            painter.rect_stroke(hr, CornerRadius::same(1), Stroke::new(1.1_f32, box_col), egui::StrokeKind::Inside);
                        }
                        // Top rotation stem & knob (always visible in Ctrl+T mode or when rotated)
                        if self.text_transform_rotate || td.angle_deg.abs() > 0.05 {
                            let rot_rad = td.angle_deg.to_radians();
                            let cx_px = bx + bw * 0.5;
                            let cy_px = by + bh * 0.5;
                            let top_mid = Pos2::new(
                                cx_px + (bh * 0.5) * rot_rad.sin(),
                                cy_px - (bh * 0.5) * rot_rad.cos(),
                            );
                            let top_scr = tex_px_to_screen([top_mid.x, top_mid.y], rect, self.offset, self.zoom, tw, th);
                            let up_scr = Vec2::new(rot_rad.sin(), -rot_rad.cos()).normalized();
                            let knob = top_scr + up_scr * 24.0;
                            painter.line_segment([top_scr, knob], Stroke::new(1.6_f32, accent_color(dark)));
                            painter.circle_filled(knob, 6.0, accent_color(dark));
                            painter.circle_stroke(knob, 6.0, Stroke::new(1.4_f32, Color32::WHITE));
                        }
                    }
                }

                if let (Some(a), Some(b)) = (self.rect_drag_start, self.rect_drag_cur) {
                    let sa = tex_px_to_screen(a, rect, self.offset, self.zoom, tw, th);
                    let sb = tex_px_to_screen(b, rect, self.offset, self.zoom, tw, th);
                    let preview_r = Rect::from_two_pos(sa, sb);
                    painter.rect_stroke(
                        preview_r,
                        CornerRadius::same((self.rect_radius * scale).clamp(0.0, 32.0) as u8),
                        Stroke::new(2.0_f32, accent_color(dark)),
                        egui::StrokeKind::Inside,
                    );
                }
                if matches!(self.editor_tool, EditorTool::Brush | EditorTool::Eraser) {
                    if let Some(hp) = response.hover_pos() {
                        let r_screen = (self.brush_size * 0.5 * scale).max(2.0);
                        let col = if self.editor_tool == EditorTool::Eraser {
                            Color32::WHITE
                        } else {
                            self.brush_color
                        };
                        painter.circle_stroke(hp, r_screen, Stroke::new(1.3_f32, col));
                    }
                }
            }
            let mut inline_dirty_idx: Option<usize> = None;
            if let Some((tw, th)) = self.editor_doc.as_ref().map(|d| (d.width, d.height)) {
                if let Some(ref mut doc) = self.editor_doc {
                    if let Some(tidx) = self.inline_text_edit {
                        if let Some(bounds) = doc.layers.get(tidx).and_then(|l| l.text_data().map(|td| td.bounds)) {
                            let tl = tex_px_to_screen([bounds[0], bounds[1]], rect, self.offset, self.zoom, tw, th);
                            let mut inline_dirty = false;
                            let mut close_inline = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            egui::Area::new(ui.id().with(("vtf_inline_text_editor", tidx)))
                                .fixed_pos(Pos2::new(
                                    tl.x.clamp(rect.left() + 6.0, (rect.right() - 210.0).max(rect.left() + 6.0)),
                                    (tl.y - 34.0).clamp(rect.top() + 6.0, (rect.bottom() - 40.0).max(rect.top() + 6.0)),
                                ))
                                .constrain_to(rect)
                                .order(egui::Order::Middle)
                                .show(ui.ctx(), |ui| {
                                    egui::Frame::new()
                                        .fill(if dark { Color32::from_rgb(24, 28, 36) } else { Color32::WHITE })
                                        .stroke(Stroke::new(1.5_f32, accent_color(dark)))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(6, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                if let Some(LayerKind::Text(ref mut td)) = doc.layers.get_mut(tidx).map(|l| &mut l.kind) {
                                                    let te_resp = ui.add(
                                                        egui::TextEdit::singleline(&mut td.text)
                                                            .desired_width(180.0)
                                                            .hint_text(if es { "Escribe texto..." } else { "Type text..." }),
                                                    );
                                                    te_resp.request_focus();
                                                    if te_resp.changed() {
                                                        inline_dirty = true;
                                                    }
                                                    if te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                        close_inline = true;
                                                    }
                                                } else {
                                                    close_inline = true;
                                                }
                                                if ui.small_button("OK").clicked() {
                                                    close_inline = true;
                                                }
                                            });
                                        });
                                });
                            if inline_dirty {
                                doc.rerender_text_layer(tidx);
                                inline_dirty_idx = Some(tidx);
                            }
                            if close_inline {
                                self.inline_text_edit = None;
                            }
                        } else {
                            self.inline_text_edit = None;
                        }
                    }
                }
            }
            if inline_dirty_idx.is_some() {
                self.sync_editor_to_preview(ui.ctx());
            }

            // Rich right-click context menu on EditorVTF canvas (Duplicate, Delete, Rotate, Flip, Center, Layer order)
            let mut ctx_changed = false;
            response.context_menu(|ui| {
                ui.set_min_width(195.0);
                if let Some(ref mut doc) = self.editor_doc {
                    let act = doc.active_layer;
                    let is_txt = doc.layers.get(act).map(|l| l.is_text()).unwrap_or(false);
                    if is_txt {
                        if ui.button(if es { "Editar texto" } else { "Edit Text" }).clicked() {
                            self.inline_text_edit = Some(act);
                            ui.close_menu();
                        }
                        if ui.button(if es { "Rasterizar texto" } else { "Rasterize Text" }).clicked() {
                            doc.rasterize_active_layer();
                            ctx_changed = true;
                            ui.close_menu();
                        }
                        ui.separator();
                    }
                    if ui.button(if es { "Centrar en lienzo" } else { "Center on Canvas" }).clicked() {
                        if doc.center_active_layer() {
                            ctx_changed = true;
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button(if self.text_transform_rotate {
                            if es { "Desactivar rotación (Ctrl+T)" } else { "Disable Rotate (Ctrl+T)" }
                        } else {
                            if es { "Rotar libremente (Ctrl+T)" } else { "Free Rotate (Ctrl+T)" }
                        })
                        .clicked()
                    {
                        self.text_transform_rotate = !self.text_transform_rotate;
                        if self.text_transform_rotate {
                            self.editor_tool = EditorTool::Move;
                            self.show_transform_controls = true;
                        }
                        ui.close_menu();
                    }
                    if ui.button(if es { "Rotar 90°" } else { "Rotate 90°" }).clicked() {
                        doc.rotate_90_cw();
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Voltear horizontal" } else { "Flip Horizontal" }).clicked() {
                        doc.flip_horizontal();
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Voltear vertical" } else { "Flip Vertical" }).clicked() {
                        doc.flip_vertical();
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(if es { "Duplicar capa" } else { "Duplicate Layer" }).clicked() {
                        doc.duplicate_active_layer(if es { "copia" } else { "copy" });
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    let can_del = doc.layers.len() > 1;
                    if ui.add_enabled(can_del, egui::Button::new(if es { "Eliminar capa" } else { "Delete Layer" })).clicked() {
                        doc.delete_active_layer();
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    if act + 1 < doc.layers.len() && ui.button(if es { "Subir capa" } else { "Move Layer Up" }).clicked() {
                        if doc.move_layer_to(act, act + 1) {
                            ctx_changed = true;
                        }
                        ui.close_menu();
                    }
                    if act > 0 && ui.button(if es { "Bajar capa" } else { "Move Layer Down" }).clicked() {
                        if doc.move_layer_to(act, act - 1) {
                            ctx_changed = true;
                        }
                        ui.close_menu();
                    }
                    if act > 0 && ui.button(if es { "Unir hacia abajo" } else { "Merge Down" }).clicked() {
                        doc.merge_active_down();
                        ctx_changed = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(!self.applied_lock_undo && doc.can_undo(), egui::Button::new(if es { "Deshacer (Ctrl+Z)" } else { "Undo (Ctrl+Z)" }))
                        .clicked()
                    {
                        if doc.undo() {
                            ctx_changed = true;
                        }
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(!self.applied_lock_undo && doc.can_redo(), egui::Button::new(if es { "Rehacer (Ctrl+Y)" } else { "Redo (Ctrl+Y)" }))
                        .clicked()
                    {
                        if doc.redo() {
                            ctx_changed = true;
                        }
                        ui.close_menu();
                    }
                }
            });
            if ctx_changed {
                self.sync_editor_to_preview(ui.ctx());
            }
        }

        if *fullscreen && show_overlay {
            let hud_bg = if dark {
                Color32::from_rgba_unmultiplied(20, 22, 26, 210)
            } else {
                Color32::from_rgba_unmultiplied(244, 246, 248, 220)
            };
            let hud_text = format!("{}  |  {}  |  {}", self.info_size, self.info_version, self.info_format);
            let hud_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                Vec2::new((hud_text.len() as f32 * 7.2 + 20.0).min(rect.width() - 20.0), 26.0),
            );
            painter.rect_filled(hud_rect, CornerRadius::same(4), hud_bg);
            painter.rect_stroke(hud_rect, CornerRadius::same(4), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
            painter.text(
                Pos2::new(hud_rect.left() + 10.0, hud_rect.center().y),
                egui::Align2::LEFT_CENTER,
                hud_text,
                egui::FontId::monospace(11.5),
                cool_color(dark),
            );

            let hint_str = if es {
                "Arrastrar: mover | Rueda: zoom | AWSD: mover | ESC: salir"
            } else {
                "Drag: Pan | Scroll: Zoom | AWSD: Move | ESC: Exit"
            };
            let hint_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.bottom() - 32.0),
                Vec2::new((hint_str.len() as f32 * 6.4 + 18.0).min(rect.width() - 62.0), 22.0),
            );
            painter.rect_filled(hint_rect, CornerRadius::same(4), hud_bg);
            painter.text(
                Pos2::new(hint_rect.left() + 9.0, hint_rect.center().y),
                egui::Align2::LEFT_CENTER,
                hint_str,
                egui::FontId::proportional(11.0),
                text_muted(dark),
            );
        }
        if let Some(ref cbtn) = corner_btn_resp {
            if *fullscreen {
                if paint_eye_toggle_button(&painter, corner_btn_rect, cbtn, self.fullscreen_hide_ui, dark) {
                    self.fullscreen_hide_ui = !self.fullscreen_hide_ui;
                }
            } else if paint_expand_fullscreen_button(&painter, corner_btn_rect, cbtn, dark) {
                self.fullscreen_hide_ui = false;
                *fullscreen = true;
            }
        }

        // Loading / Applying VTF settings floating card with thin progress bar + elapsed time
        if let (Some(ref prog_arc), Some(started)) = (&self.worker_progress, self.worker_started) {
            let elapsed = started.elapsed().as_secs_f32();
            let (base_p, stage) = prog_arc
                .lock()
                .map(|g| (g.0, g.1.clone()))
                .unwrap_or((0.3, String::new()));
            // Smooth visual creep toward 95% while working so user sees active progress
            let anim_p = (base_p + (1.0 - base_p) * (elapsed * 0.25).min(0.85)).clamp(0.05, 0.96);

            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(14, 16, 20, 150),
            );

            let card_w = 340.0_f32.min(rect.width() - 32.0);
            let card_rect = Rect::from_center_size(rect.center(), Vec2::new(card_w, 96.0));
            painter.rect_filled(
                card_rect,
                CornerRadius::same(5),
                if dark { HL_PANEL } else { LT_PANEL },
            );
            painter.rect_stroke(
                card_rect,
                CornerRadius::same(5),
                Stroke::new(1.0_f32, accent_color(dark)),
                egui::StrokeKind::Inside,
            );

            painter.text(
                Pos2::new(card_rect.left() + 16.0, card_rect.top() + 22.0),
                egui::Align2::LEFT_CENTER,
                if es {
                    "Cargando, aplicando configuraciones..."
                } else {
                    "Applying VTF settings..."
                },
                egui::FontId::proportional(13.5),
                text_primary(dark),
            );

            painter.text(
                Pos2::new(card_rect.left() + 16.0, card_rect.top() + 44.0),
                egui::Align2::LEFT_CENTER,
                &stage,
                egui::FontId::proportional(11.5),
                text_secondary(dark),
            );
            painter.text(
                Pos2::new(card_rect.right() - 16.0, card_rect.top() + 44.0),
                egui::Align2::RIGHT_CENTER,
                format!("{:.0}%  |  {elapsed:.1}s", anim_p * 100.0),
                egui::FontId::monospace(11.0),
                cool_color(dark),
            );

            // Thin 5px progress bar track & fill
            let bar_rect = Rect::from_min_max(
                Pos2::new(card_rect.left() + 16.0, card_rect.bottom() - 24.0),
                Pos2::new(card_rect.right() - 16.0, card_rect.bottom() - 19.0),
            );
            painter.rect_filled(
                bar_rect,
                CornerRadius::same(2),
                if dark { HL_WELL } else { Color32::from_rgb(206, 212, 222) },
            );
            let fill_w = (bar_rect.width() * anim_p).max(6.0);
            let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
            painter.rect_filled(fill_rect, CornerRadius::same(2), accent_color(dark));
        }

        if self.confirm_convert_vtf_open {
            let mut open = true;
            let mut do_convert = false;
            egui::Window::new(s.convert_vtf_warn_title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(380.0)
                .show(ui.ctx(), |ui| {
                    ui.label(
                        egui::RichText::new(s.convert_vtf_warn_body)
                            .size(13.0)
                            .color(text_primary(dark)),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(accent_button(s.convert_to_vtf_btn)).clicked() {
                            do_convert = true;
                        }
                        if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                            self.confirm_convert_vtf_open = false;
                        }
                    });
                });
            if !open {
                self.confirm_convert_vtf_open = false;
            }
            if do_convert {
                self.confirm_convert_vtf_open = false;
                if let Some((w, h, ref px)) = self.raw_rgba {
                    let mut opts = VtfCreateOptions::default();
                    opts.format = if px.chunks_exact(4).any(|p| p[3] < 250) {
                        ImageFormat::Dxt5
                    } else {
                        ImageFormat::Dxt1
                    };
                    match Vtf::from_rgba8888(w, h, px, &opts) {
                        Ok(vtf) => {
                            self.pending_convert_vtf =
                                Some((self.source_path.clone(), vtf.to_bytes().to_vec()));
                        }
                        Err(e) => {
                            self.error = Some(format!("VTF conversion failed: {e}"));
                        }
                    }
                }
            }
        }
    }

    fn render_editor_top_options_bar(&mut self, ui: &mut egui::Ui, lang: AppLanguage) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        // Single-key tool shortcuts + Ctrl+Z / Ctrl+Y inside EditorVTF
        if !ui.ctx().wants_keyboard_input() {
            let mut did_hist = false;
            ui.input(|i| {
                if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                    if let Some(ref mut doc) = self.editor_doc {
                        did_hist = doc.undo();
                    }
                } else if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) {
                    if let Some(ref mut doc) = self.editor_doc {
                        did_hist = doc.redo();
                    }
                } else if !i.modifiers.any() {
                    if i.key_pressed(egui::Key::V) {
                        self.editor_tool = EditorTool::Move;
                    } else if i.key_pressed(egui::Key::B) {
                        self.editor_tool = EditorTool::Brush;
                    } else if i.key_pressed(egui::Key::E) {
                        self.editor_tool = EditorTool::Eraser;
                    } else if i.key_pressed(egui::Key::I) {
                        self.editor_tool = EditorTool::Eyedropper;
                    } else if i.key_pressed(egui::Key::G) {
                        self.editor_tool = EditorTool::Bucket;
                    } else if i.key_pressed(egui::Key::T) {
                        self.editor_tool = EditorTool::Text;
                    } else if i.key_pressed(egui::Key::U) {
                        self.editor_tool = EditorTool::Rect;
                    }
                }
            });
            if did_hist {
                self.sync_editor_to_preview(ui.ctx());
            }
        }

        egui::TopBottomPanel::top("editor_top_options_strip")
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_WELL } else { Color32::from_rgb(238, 241, 246) })
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(Stroke::new(1.0_f32, border_color(dark))),
            )
            .show_inside(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let tool_name = match self.editor_tool {
                        EditorTool::Move => if es { "Mover (V)" } else { "Move (V)" },
                        EditorTool::Brush => if es { "Pincel (B)" } else { "Brush (B)" },
                        EditorTool::Eraser => if es { "Borrador (E)" } else { "Eraser (E)" },
                        EditorTool::Eyedropper => if es { "Gotero (I)" } else { "Eyedropper (I)" },
                        EditorTool::Bucket => if es { "Bote (G)" } else { "Fill (G)" },
                        EditorTool::Text => if es { "Texto (T)" } else { "Text (T)" },
                        EditorTool::Rect => if es { "Cuadro (U)" } else { "Shape (U)" },
                    };
                    ui.label(
                        egui::RichText::new(tool_name)
                            .strong()
                            .size(11.5)
                            .color(accent_color(dark)),
                    );
                    ui.separator();
                    ui.checkbox(
                        &mut self.auto_select_layer,
                        if es { "Selección automática" } else { "Auto-Select" },
                    );
                    ui.checkbox(
                        &mut self.show_transform_controls,
                        if es { "Mostrar controles de transformación" } else { "Show Transform Controls" },
                    );
                    ui.checkbox(
                        &mut self.show_canvas_frame,
                        if es { "Marco" } else { "Frame" },
                    );
                    if ui
                        .add(segment_button(
                            if es { "Rotar (Ctrl+T)" } else { "Rotate (Ctrl+T)" },
                            self.text_transform_rotate,
                            dark,
                        ))
                        .clicked()
                    {
                        self.text_transform_rotate = !self.text_transform_rotate;
                        if self.text_transform_rotate {
                            self.editor_tool = EditorTool::Move;
                            self.show_transform_controls = true;
                        }
                    }
                    ui.separator();

                    match self.editor_tool {
                        EditorTool::Move => {
                            ui.label(
                                egui::RichText::new(if es {
                                    "Arrastra texto o capa en el lienzo; esquinas escalan texto"
                                } else {
                                    "Drag layer/text on canvas; corner handles resize text"
                                })
                                .size(11.0)
                                .color(text_secondary(dark)),
                            );
                        }
                        EditorTool::Brush | EditorTool::Eraser => {
                            ui.label(if es { "Tam:" } else { "Size:" });
                            ui.add(egui::DragValue::new(&mut self.brush_size).range(1.0..=120.0).suffix("px"));
                            ui.label(if es { "Dureza:" } else { "Hard:" });
                            let mut hard_pct = (self.brush_hardness * 100.0).round();
                            if ui.add(egui::DragValue::new(&mut hard_pct).range(0.0..=100.0).suffix("%")).changed() {
                                self.brush_hardness = (hard_pct / 100.0).clamp(0.0, 1.0);
                            }
                            ui.label(if es { "Opac:" } else { "Opac:" });
                            let mut op_pct = (self.brush_opacity * 100.0).round();
                            if ui.add(egui::DragValue::new(&mut op_pct).range(5.0..=100.0).suffix("%")).changed() {
                                self.brush_opacity = (op_pct / 100.0).clamp(0.05, 1.0);
                            }
                        }
                        EditorTool::Rect => {
                            ui.checkbox(&mut self.rect_filled, if es { "Relleno" } else { "Fill" });
                            if !self.rect_filled {
                                ui.label(if es { "Borde:" } else { "Stroke:" });
                                ui.add(egui::DragValue::new(&mut self.rect_stroke).range(1.0..=24.0).suffix("px"));
                            }
                            ui.label(if es { "Radio:" } else { "Radius:" });
                            ui.add(egui::DragValue::new(&mut self.rect_radius).range(0.0..=48.0).suffix("px"));
                        }
                        EditorTool::Bucket => {
                            ui.label(if es { "Tolerancia:" } else { "Tolerance:" });
                            ui.add(egui::DragValue::new(&mut self.bucket_tol).range(0..=128));
                        }
                        EditorTool::Eyedropper => {
                            let c = self.brush_color;
                            ui.label(
                                egui::RichText::new(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))
                                    .font(egui::FontId::monospace(11.0))
                                    .color(text_primary(dark)),
                            );
                        }
                        EditorTool::Text => {
                            ui.label(if es { "Tamaño:" } else { "Size:" });
                            ui.add(egui::DragValue::new(&mut self.text_size_px).range(6.0..=240.0).suffix("px"));
                            ui.checkbox(&mut self.text_outline, if es { "Contorno" } else { "Outline" });
                            ui.label(
                                egui::RichText::new(if es {
                                    "Clic en lienzo para crear texto nuevo o arrastrar uno existente"
                                } else {
                                    "Click canvas to create new text or drag an existing text layer"
                                })
                                .size(11.0)
                                .color(text_secondary(dark)),
                            );
                        }
                    }
                });
            });
    }

    fn render_editor_left_toolbar(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &IconAtlas) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        egui::SidePanel::left("editor_left_tools_dock")
            .resizable(false)
            .exact_width(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .inner_margin(Margin::symmetric(6, 8))
                    .stroke(Stroke::new(1.0_f32, border_color(dark))),
            )
            .show_inside(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let tools = [
                        (EditorTool::Move, "pc_move", if es { "Mover / Transformar (V)" } else { "Move / Transform (V)" }),
                        (EditorTool::Brush, "pc_brush", if es { "Pincel (B)" } else { "Brush (B)" }),
                        (EditorTool::Eraser, "pc_eraser", if es { "Borrador (E)" } else { "Eraser (E)" }),
                        (EditorTool::Eyedropper, "pc_pipette", if es { "Cuentagotas (I)" } else { "Eyedropper (I)" }),
                        (EditorTool::Bucket, "pc_bucket", if es { "Bote de pintura (G)" } else { "Paint Bucket (G)" }),
                        (EditorTool::Text, "pc_type", if es { "Texto editable (T)" } else { "Editable Text (T)" }),
                        (EditorTool::Rect, "pc_rect", if es { "Cuadro / Forma (U)" } else { "Rectangle (U)" }),
                    ];
                    for (tool, icon_key, tip) in tools {
                        let active = self.editor_tool == tool;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        let fill = if active {
                            if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 232, 206) }
                        } else if resp.hovered() {
                            if dark { Color32::from_rgb(44, 50, 62) } else { Color32::from_rgb(228, 234, 242) }
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if active {
                            Stroke::new(1.2_f32, accent_color(dark))
                        } else {
                            Stroke::new(1.0_f32, if resp.hovered() { border_color(dark) } else { Color32::TRANSPARENT })
                        };
                        ui.painter().rect(rect, CornerRadius::same(7), fill, stroke, egui::StrokeKind::Inside);
                        let icon_col = if active { accent_color(dark) } else { text_primary(dark) };
                        if icons.ui_icon(icon_key).is_some() {
                            icons.paint_ui_icon(ui.painter(), icon_key, rect.shrink(6.0), icon_col, dark);
                        } else {
                            paint_editor_tool_icon(ui.painter(), rect, tool, icon_col);
                        }
                        if resp.clicked() {
                            self.editor_tool = tool;
                        }
                        resp.on_hover_text(tip);
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    // Photoshop Foreground / Background Color Squares + Swap
                    let (sw_area, sw_resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                    let bg_rect = Rect::from_min_size(sw_area.min + Vec2::new(12.0, 12.0), Vec2::splat(20.0));
                    let fg_rect = Rect::from_min_size(sw_area.min + Vec2::new(2.0, 2.0), Vec2::splat(21.0));
                    let p = ui.painter();
                    p.rect_filled(bg_rect, CornerRadius::same(4), self.secondary_color);
                    p.rect_stroke(bg_rect, CornerRadius::same(4), Stroke::new(1.2_f32, border_color(dark)), egui::StrokeKind::Outside);
                    p.rect_filled(fg_rect, CornerRadius::same(4), self.brush_color);
                    p.rect_stroke(fg_rect, CornerRadius::same(4), Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Outside);
                    // Tiny swap indicator in top-right corner
                    let arc_pt = sw_area.min + Vec2::new(30.0, 5.0);
                    p.line_segment([arc_pt + Vec2::new(-4.0, 0.0), arc_pt + Vec2::new(2.0, 0.0)], Stroke::new(1.2_f32, text_secondary(dark)));
                    p.line_segment([arc_pt + Vec2::new(2.0, 0.0), arc_pt + Vec2::new(2.0, 5.0)], Stroke::new(1.2_f32, text_secondary(dark)));
                    if sw_resp.clicked() {
                        std::mem::swap(&mut self.brush_color, &mut self.secondary_color);
                        self.text_color = self.brush_color;
                        self.picker_hsv = rgb_to_hsv(self.brush_color);
                    }
                    sw_resp.on_hover_text(if es {
                        "Colores frontal/fondo (clic para intercambiar)"
                    } else {
                        "Foreground/Background colors (click to swap)"
                    });
                });
            });
    }

    fn render_editor_side_panel(
        &mut self,
        ui: &mut egui::Ui,
        lang: AppLanguage,
        read_only: bool,
    ) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;
        let s = tr(lang);
        self.ensure_editor_doc(es);

        let mut changed = false;

        egui::SidePanel::right("vtf_image_editor_panel")
            .resizable(true)
            .default_width(316.0)
            .min_width(278.0)
            .max_width(safe_side_panel_max_width(ui.ctx(), 278.0, 0.42, 520.0))
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(8)),
            )
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("editor_vtf_photoshop_dock_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // -------------------------------------------------------------
                        // STACK 1: Color | Muestras | Filtros (Photoshop-style top panel)
                        // -------------------------------------------------------------
                        well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (ct, lbl) in [
                                    (EditorColorTab::Color, "Color"),
                                    (EditorColorTab::Swatches, if es { "Muestras" } else { "Swatches" }),
                                    (EditorColorTab::Filters, if es { "Filtros" } else { "Filters" }),
                                ] {
                                    if ui.add(segment_button(lbl, self.color_tab == ct, dark)).clicked() {
                                        self.color_tab = ct;
                                    }
                                }
                                if self.editor_dirty {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.colored_label(accent_color(dark), "*");
                                    });
                                }
                            });
                            ui.add_space(6.0);

                            match self.color_tab {
                                EditorColorTab::Color => {
                                    let avail_w = ui.available_width().max(180.0);
                                    let hue_w = 18.0;
                                    let gap = 8.0;
                                    let sv_w = (avail_w - hue_w - gap).max(110.0);
                                    let box_h = 112.0;

                                    let mut color_edited = false;
                                    ui.horizontal(|ui| {
                                        // 2D Saturation / Value gradient mesh
                                        let (sv_rect, sv_resp) = ui.allocate_exact_size(Vec2::new(sv_w, box_h), Sense::click_and_drag());
                                        paint_sv_picker(ui.painter(), sv_rect, self.picker_hsv[0]);
                                        if sv_resp.dragged() || sv_resp.clicked() {
                                            if let Some(pos) = sv_resp.interact_pointer_pos() {
                                                self.picker_hsv[1] = ((pos.x - sv_rect.left()) / sv_rect.width()).clamp(0.0, 1.0);
                                                self.picker_hsv[2] = (1.0 - (pos.y - sv_rect.top()) / sv_rect.height()).clamp(0.0, 1.0);
                                                color_edited = true;
                                            }
                                        }
                                        let dot = Pos2::new(
                                            sv_rect.left() + self.picker_hsv[1] * sv_rect.width(),
                                            sv_rect.top() + (1.0 - self.picker_hsv[2]) * sv_rect.height(),
                                        );
                                        ui.painter().circle_stroke(dot, 5.5, Stroke::new(1.8_f32, Color32::WHITE));
                                        ui.painter().circle_stroke(dot, 6.8, Stroke::new(1.0_f32, Color32::BLACK));

                                        ui.add_space(gap);

                                        // Vertical Rainbow Hue Bar
                                        let (h_rect, h_resp) = ui.allocate_exact_size(Vec2::new(hue_w, box_h), Sense::click_and_drag());
                                        paint_hue_bar(ui.painter(), h_rect);
                                        if h_resp.dragged() || h_resp.clicked() {
                                            if let Some(pos) = h_resp.interact_pointer_pos() {
                                                self.picker_hsv[0] = ((pos.y - h_rect.top()) / h_rect.height()).clamp(0.0, 0.9999);
                                                color_edited = true;
                                            }
                                        }
                                        let hy = h_rect.top() + (self.picker_hsv[0] * h_rect.height()).clamp(0.0, h_rect.height());
                                        ui.painter().rect_stroke(
                                            Rect::from_center_size(Pos2::new(h_rect.center().x, hy), Vec2::new(hue_w + 2.0, 5.0)),
                                            CornerRadius::same(2),
                                            Stroke::new(1.6_f32, Color32::WHITE),
                                            egui::StrokeKind::Outside,
                                        );
                                    });

                                    if color_edited {
                                        let rgb = hsv_to_rgb(self.picker_hsv);
                                        self.brush_color = Color32::from_rgba_unmultiplied(rgb.r(), rgb.g(), rgb.b(), self.brush_color.a());
                                        self.text_color = self.brush_color;
                                        if self.editor_tool == EditorTool::Text {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                let act = doc.active_layer;
                                                if let Some(LayerKind::Text(ref mut td)) = doc.layers.get_mut(act).map(|l| &mut l.kind) {
                                                    td.color = self.brush_color;
                                                    doc.rerender_text_layer(act);
                                                    changed = true;
                                                }
                                            }
                                        }
                                    }

                                    ui.add_space(6.0);
                                    // #HEX  R  G  B compact bar like Photoshop
                                    let mut r = self.brush_color.r();
                                    let mut g = self.brush_color.g();
                                    let mut b = self.brush_color.b();
                                    let mut rgb_edited = false;
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("#{:02X}{:02X}{:02X}", r, g, b))
                                                .font(egui::FontId::monospace(11.0))
                                                .color(text_primary(dark)),
                                        );
                                        ui.separator();
                                        ui.label("R");
                                        if ui.add(egui::DragValue::new(&mut r).range(0..=255)).changed() {
                                            rgb_edited = true;
                                        }
                                        ui.label("G");
                                        if ui.add(egui::DragValue::new(&mut g).range(0..=255)).changed() {
                                            rgb_edited = true;
                                        }
                                        ui.label("B");
                                        if ui.add(egui::DragValue::new(&mut b).range(0..=255)).changed() {
                                            rgb_edited = true;
                                        }
                                    });
                                    if rgb_edited {
                                        self.brush_color = Color32::from_rgba_unmultiplied(r, g, b, self.brush_color.a());
                                        self.text_color = self.brush_color;
                                        self.picker_hsv = rgb_to_hsv(self.brush_color);
                                    }
                                }

                                EditorColorTab::Swatches => {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                                        let palette = [
                                            Color32::WHITE,
                                            Color32::from_rgb(200, 205, 212),
                                            Color32::from_rgb(120, 126, 136),
                                            Color32::BLACK,
                                            Color32::from_rgb(235, 145, 50),
                                            Color32::from_rgb(228, 72, 72),
                                            Color32::from_rgb(76, 195, 138),
                                            Color32::from_rgb(75, 155, 235),
                                            Color32::from_rgb(245, 215, 70),
                                            Color32::from_rgb(176, 132, 245),
                                            Color32::from_rgb(240, 110, 175),
                                            Color32::from_rgb(48, 210, 200),
                                            Color32::from_rgb(142, 92, 52),
                                            Color32::from_rgb(28, 62, 112),
                                            Color32::from_rgb(112, 24, 34),
                                            Color32::from_rgb(36, 94, 58),
                                        ];
                                        for c in palette {
                                            let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            ui.painter().rect_filled(sr, CornerRadius::same(4), c);
                                            ui.painter().rect_stroke(
                                                sr,
                                                CornerRadius::same(4),
                                                Stroke::new(
                                                    if self.brush_color == c { 2.0_f32 } else { 1.0_f32 },
                                                    if self.brush_color == c { accent_color(dark) } else { border_color(dark) },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                            if sresp.clicked() {
                                                self.brush_color = c;
                                                self.text_color = c;
                                                self.picker_hsv = rgb_to_hsv(c);
                                            }
                                        }
                                    });
                                }

                                EditorColorTab::Filters => {
                                    ui.add(egui::Slider::new(&mut self.flt_brightness, -60.0..=60.0).text(if es { "Brillo" } else { "Bright" }));
                                    ui.add(egui::Slider::new(&mut self.flt_contrast, -80.0..=80.0).text(if es { "Contraste" } else { "Contrast" }));
                                    ui.add(egui::Slider::new(&mut self.flt_hue, -180.0..=180.0).text(if es { "Tono (°)" } else { "Hue" }));
                                    ui.add(egui::Slider::new(&mut self.flt_sat, -100.0..=100.0).text(if es { "Saturac." } else { "Sat" }));
                                    if ui.add(accent_button(if es { "Aplicar color" } else { "Apply Color" })).clicked() {
                                        if let Some(ref mut doc) = self.editor_doc {
                                            doc.apply_brightness_contrast_hsl(self.flt_brightness, self.flt_contrast, self.flt_hue, self.flt_sat);
                                            self.flt_brightness = 0.0;
                                            self.flt_contrast = 0.0;
                                            self.flt_hue = 0.0;
                                            self.flt_sat = 0.0;
                                            changed = true;
                                        }
                                    }
                                    ui.add_space(4.0);
                                    ui.add(egui::Slider::new(&mut self.flt_temp, -100.0..=100.0).text(if es { "Temp." } else { "Temp" }));
                                    ui.add(egui::Slider::new(&mut self.flt_tint, -100.0..=100.0).text(if es { "Matiz" } else { "Tint" }));
                                    if ui.add(ruled_button(if es { "Aplicar Temp/Matiz" } else { "Temp / Tint" }, dark)).clicked() {
                                        if let Some(ref mut doc) = self.editor_doc {
                                            doc.apply_temperature_tint(self.flt_temp, self.flt_tint);
                                            self.flt_temp = 0.0;
                                            self.flt_tint = 0.0;
                                            changed = true;
                                        }
                                    }
                                    ui.add_space(4.0);
                                    ui.add(egui::Slider::new(&mut self.flt_shadows, -60.0..=60.0).text(if es { "Sombras" } else { "Shadows" }));
                                    ui.add(egui::Slider::new(&mut self.flt_highlights, -60.0..=60.0).text(if es { "Luces" } else { "Highlt" }));
                                    ui.add(egui::Slider::new(&mut self.flt_vibrance, -100.0..=100.0).text("Vibrance"));
                                    ui.horizontal(|ui| {
                                        if ui.add(ruled_button(if es { "Aplicar tono" } else { "Tone" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_shadows_highlights_vibrance(self.flt_shadows, self.flt_highlights, self.flt_vibrance);
                                                self.flt_shadows = 0.0;
                                                self.flt_highlights = 0.0;
                                                self.flt_vibrance = 0.0;
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button(if es { "Auto Niveles" } else { "Auto Levels" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_auto_levels();
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Slider::new(&mut self.flt_vignette, 0.0..=1.0));
                                        if ui.add(ruled_button(if es { "Viñeta" } else { "Vignette" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_vignette(self.flt_vignette);
                                                self.flt_vignette = 0.0;
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut self.c2a_tol).range(1..=128).prefix("Tol:"));
                                        if ui.add(ruled_button(if es { "Color -> Alfa" } else { "Color->Alpha" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_color_to_alpha(self.brush_color, self.c2a_tol);
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Slider::new(&mut self.flt_blur_sigma, 0.5..=12.0).suffix("px"));
                                        if ui.add(ruled_button(if es { "Blur" } else { "Blur" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_gaussian_blur(self.flt_blur_sigma);
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Slider::new(&mut self.flt_sharpen, 0.2..=2.5));
                                        if ui.add(ruled_button(if es { "Nitidez" } else { "Sharpen" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_sharpen(self.flt_sharpen);
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Slider::new(&mut self.flt_pixelate, 2..=32).suffix("px"));
                                        if ui.add(ruled_button(if es { "Pixelar" } else { "Pixel" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_pixelate(self.flt_pixelate);
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.add(ruled_button(if es { "Grises" } else { "Gray" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_grayscale();
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button(if es { "Invertir" } else { "Invert" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_invert();
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button(if es { "Voltear H" } else { "Flip H" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.flip_horizontal();
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button(if es { "Voltear V" } else { "Flip V" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.flip_vertical();
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button("90°", dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.rotate_90_cw();
                                                changed = true;
                                            }
                                        }
                                        if ui.add(ruled_button(if es { "Centrar" } else { "Center" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                if doc.center_active_layer() {
                                                    changed = true;
                                                }
                                            }
                                        }
                                        ui.checkbox(
                                            &mut self.auto_center_snap,
                                            if es { "Centrado auto" } else { "Auto-center" },
                                        );
                                    });
                                    ui.separator();
                                    ui.label(egui::RichText::new(if es { "Niveles / Exposición (Photoshop)" } else { "Levels / Exposure (Photoshop)" }).strong().size(11.0).color(text_secondary(dark)));
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut self.flt_lvl_black).range(0..=245).prefix(if es { "N:" } else { "B:" }));
                                        ui.add(egui::DragValue::new(&mut self.flt_lvl_gamma).range(0.2..=3.0).speed(0.05).fixed_decimals(2).prefix("γ:"));
                                        ui.add(egui::DragValue::new(&mut self.flt_lvl_white).range(10..=255).prefix(if es { "B:" } else { "W:" }));
                                        if ui.add(ruled_button(if es { "Niveles" } else { "Levels" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_levels(self.flt_lvl_black, self.flt_lvl_gamma, self.flt_lvl_white);
                                                self.flt_lvl_black = 0;
                                                self.flt_lvl_gamma = 1.0;
                                                self.flt_lvl_white = 255;
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Slider::new(&mut self.flt_exposure, -3.0..=3.0).suffix(" EV"));
                                        if ui.add(ruled_button("EV", dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_exposure(self.flt_exposure);
                                                self.flt_exposure = 0.0;
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.add(egui::Slider::new(&mut self.flt_cb_cr, -100.0..=100.0).text(if es { "Cian-Rojo" } else { "Cyan-Red" }));
                                    ui.add(egui::Slider::new(&mut self.flt_cb_mg, -100.0..=100.0).text(if es { "Mag-Verde" } else { "Mag-Grn" }));
                                    ui.add(egui::Slider::new(&mut self.flt_cb_yb, -100.0..=100.0).text(if es { "Amar-Azul" } else { "Yel-Blue" }));
                                    if ui.add(ruled_button(if es { "Balance Color" } else { "Color Balance" }, dark)).clicked() {
                                        if let Some(ref mut doc) = self.editor_doc {
                                            doc.apply_color_balance([self.flt_cb_cr, self.flt_cb_mg, self.flt_cb_yb], true);
                                            self.flt_cb_cr = 0.0;
                                            self.flt_cb_mg = 0.0;
                                            self.flt_cb_yb = 0.0;
                                            changed = true;
                                        }
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut self.flt_posterize).range(2..=32));
                                        if ui.add(ruled_button(if es { "Posterizar" } else { "Posterize" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_posterize(self.flt_posterize);
                                                changed = true;
                                            }
                                        }
                                        ui.add(egui::DragValue::new(&mut self.flt_threshold).range(0..=255));
                                        if ui.add(ruled_button(if es { "Umbral" } else { "Threshold" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.apply_threshold(self.flt_threshold);
                                                changed = true;
                                            }
                                        }
                                    });
                                }
                            }
                        });

                        ui.add_space(6.0);

                        // -------------------------------------------------------------
                        // STACK 2: Propiedades (Live Text Layer editor or Document info)
                        // -------------------------------------------------------------
                        well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                            let is_active_text = self
                                .editor_doc
                                .as_ref()
                                .and_then(|d| d.layers.get(d.active_layer))
                                .map(|l| l.is_text())
                                .unwrap_or(false);

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if es { "Propiedades" } else { "Properties" })
                                        .strong()
                                        .size(12.5)
                                        .color(text_primary(dark)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_active_text {
                                        if ui.add(ruled_button(if es { "Rasterizar" } else { "Rasterize" }, dark)).clicked() {
                                            if let Some(ref mut doc) = self.editor_doc {
                                                doc.rasterize_active_layer();
                                                changed = true;
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(if es { "Texto editable (T)" } else { "Editable Text (T)" })
                                                .size(10.5)
                                                .color(accent_color(dark)),
                                        );
                                    } else {
                                        ui.label(
                                            egui::RichText::new(if es { "Documento" } else { "Document" })
                                                .size(10.5)
                                                .color(text_muted(dark)),
                                        );
                                    }
                                });
                            });
                            ui.add_space(4.0);

                            if is_active_text {
                                let fonts = system_fonts_catalog();
                                let mut rerender_act = false;
                                if let Some(ref mut doc) = self.editor_doc {
                                    let act = doc.active_layer;
                                    if let Some(LayerKind::Text(ref mut td)) = doc.layers.get_mut(act).map(|l| &mut l.kind) {
                                        if ui
                                            .add(
                                                egui::TextEdit::multiline(&mut td.text)
                                                    .desired_rows(2)
                                                    .desired_width(f32::INFINITY),
                                            )
                                            .changed()
                                        {
                                            rerender_act = true;
                                        }
                                        ui.add_space(3.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.font_search)
                                                .hint_text(if es { "Buscar fuente del PC..." } else { "Search PC font..." })
                                                .desired_width(f32::INFINITY),
                                        );
                                        let q = self.font_search.trim().to_ascii_lowercase();
                                        egui::ComboBox::from_id_salt(("prop_pc_font", act))
                                            .selected_text(&td.font_name)
                                            .width(ui.available_width())
                                            .show_ui(ui, |ui| {
                                                for (fi, entry) in fonts.iter().enumerate() {
                                                    if !q.is_empty() && !entry.display_name.to_ascii_lowercase().contains(&q) {
                                                        continue;
                                                    }
                                                    let sel = td.font_path.as_ref() == Some(&entry.path);
                                                    if ui.selectable_label(sel, &entry.display_name).clicked() {
                                                        td.font_path = Some(entry.path.clone());
                                                        td.font_name = entry.display_name.clone();
                                                        self.selected_font_idx = fi;
                                                        rerender_act = true;
                                                    }
                                                }
                                            });
                                        ui.add_space(3.0);
                                        ui.horizontal(|ui| {
                                            ui.label(if es { "Tam:" } else { "Size:" });
                                            if ui.add(egui::DragValue::new(&mut td.size_px).range(6.0..=260.0).suffix("px")).changed() {
                                                rerender_act = true;
                                            }
                                            ui.label("X:");
                                            if ui.add(egui::DragValue::new(&mut td.pos_xy[0]).speed(1.0)).changed() {
                                                rerender_act = true;
                                            }
                                            ui.label("Y:");
                                            if ui.add(egui::DragValue::new(&mut td.pos_xy[1]).speed(1.0)).changed() {
                                                rerender_act = true;
                                            }
                                            ui.label(if es { "Rot:" } else { "Rot:" });
                                            if ui.add(egui::DragValue::new(&mut td.angle_deg).range(-180.0..=180.0).speed(1.0).suffix("°")).changed() {
                                                rerender_act = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(if es { "Color:" } else { "Color:" });
                                            if ui.color_edit_button_srgba(&mut td.color).changed() {
                                                self.brush_color = td.color;
                                                self.text_color = td.color;
                                                self.picker_hsv = rgb_to_hsv(td.color);
                                                rerender_act = true;
                                            }
                                            if ui.checkbox(&mut td.outline, if es { "Contorno" } else { "Outline" }).changed() {
                                                rerender_act = true;
                                            }
                                            if td.outline {
                                                if ui.color_edit_button_srgba(&mut td.outline_color).changed() {
                                                    rerender_act = true;
                                                }
                                                if ui.add(egui::DragValue::new(&mut td.outline_px).range(1..=10).suffix("px")).changed() {
                                                    rerender_act = true;
                                                }
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            if ui.checkbox(&mut td.shadow, if es { "Sombra" } else { "Shadow" }).changed() {
                                                rerender_act = true;
                                            }
                                            if td.shadow {
                                                if ui.color_edit_button_srgba(&mut td.shadow_color).changed() {
                                                    rerender_act = true;
                                                }
                                                if ui.add(egui::DragValue::new(&mut td.shadow_offset[0]).prefix("X:")).changed() {
                                                    rerender_act = true;
                                                }
                                                if ui.add(egui::DragValue::new(&mut td.shadow_offset[1]).prefix("Y:")).changed() {
                                                    rerender_act = true;
                                                }
                                            }
                                        });
                                    }
                                    if rerender_act {
                                        doc.rerender_text_layer(act);
                                        changed = true;
                                    }
                                }
                            } else {
                                if let Some(ref doc) = self.editor_doc {
                                    ui.horizontal(|ui| {
                                        ui.label(if es { "Ancho:" } else { "W:" });
                                        ui.strong(format!("{} px", doc.width));
                                        ui.add_space(10.0);
                                        ui.label(if es { "Alto:" } else { "H:" });
                                        ui.strong(format!("{} px", doc.height));
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.label(if es { "Formato:" } else { "Format:" });
                                    ui.label(
                                        egui::RichText::new(format!("{} | {}", self.info_format, self.info_version))
                                            .font(egui::FontId::monospace(10.5))
                                            .color(text_secondary(dark)),
                                    );
                                });
                            }
                        });

                        ui.add_space(6.0);

                        // -------------------------------------------------------------
                        // STACK 3: Capas | Canales (Photoshop-style bottom stack)
                        // -------------------------------------------------------------
                        well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (lt, lbl) in [
                                    (EditorLayerTab::Layers, if es { "Capas" } else { "Layers" }),
                                    (EditorLayerTab::Channels, if es { "Canales" } else { "Channels" }),
                                ] {
                                    if ui.add(segment_button(lbl, self.layer_tab == lt, dark)).clicked() {
                                        self.layer_tab = lt;
                                    }
                                }
                            });
                            ui.add_space(5.0);

                            match self.layer_tab {
                                EditorLayerTab::Layers => {
                                    let fonts = system_fonts_catalog();
                                    let fentry = fonts.get(self.selected_font_idx).cloned();
                                    if let Some(ref mut doc) = self.editor_doc {
                                        let act = doc.active_layer;
                                        if let Some(al) = doc.layers.get_mut(act) {
                                            ui.horizontal(|ui| {
                                                egui::ComboBox::from_id_salt(("dock_layer_blend", act))
                                                    .selected_text(al.blend.label(es))
                                                    .width(105.0)
                                                    .show_ui(ui, |ui| {
                                                        for &bm in BlendMode::all() {
                                                            if ui.selectable_value(&mut al.blend, bm, bm.label(es)).changed() {
                                                                changed = true;
                                                            }
                                                        }
                                                    });
                                                ui.label(if es { "Op:" } else { "Op:" });
                                                if ui
                                                    .add(egui::Slider::new(&mut al.opacity, 0.0..=1.0).show_value(false))
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                                ui.label(format!("{:.0}%", al.opacity * 100.0));
                                                let lock_lbl = if al.locked {
                                                    if es { "Bloq" } else { "Lock" }
                                                } else if es {
                                                    "Libre"
                                                } else {
                                                    "Free"
                                                };
                                                if ui.add(segment_button(lock_lbl, al.locked, dark)).clicked() {
                                                    al.locked = !al.locked;
                                                }
                                            });
                                        }
                                        ui.add_space(4.0);

                                        if self.dragging_layer.is_some() && !ui.input(|i| i.pointer.primary_down()) {
                                            self.dragging_layer = None;
                                        }
                                        let ptr_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
                                        egui::ScrollArea::vertical()
                                            .id_salt("editor_layers_list_scroll")
                                            .max_height(185.0)
                                            .show(ui, |ui| {
                                                let mut move_pair: Option<(usize, usize)> = None;
                                                for idx in (0..doc.layers.len()).rev() {
                                                    let is_act = doc.active_layer == idx;
                                                    let is_dragged = self.dragging_layer == Some(idx);
                                                    let is_text = doc.layers[idx].is_text();
                                                    let locked = doc.layers[idx].locked;
                                                    let fill = if is_dragged {
                                                        if dark { Color32::from_rgb(56, 48, 36) } else { Color32::from_rgb(245, 226, 200) }
                                                    } else if is_act {
                                                        if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) }
                                                    } else if dark {
                                                        Color32::from_rgb(24, 28, 36)
                                                    } else {
                                                        Color32::from_rgb(232, 236, 242)
                                                    };
                                                    let row_fr = egui::Frame::NONE
                                                        .fill(fill)
                                                        .stroke(Stroke::new(
                                                            if is_dragged || is_act { 1.4_f32 } else { 1.0_f32 },
                                                            if is_dragged || is_act { accent_color(dark) } else { border_color(dark) },
                                                        ))
                                                        .corner_radius(CornerRadius::same(6))
                                                        .inner_margin(Margin::symmetric(6, 4))
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                // Vertical drag-reorder grip handle (arriba/abajo para dar prioridad)
                                                                let (grip_r, grip_resp) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::click_and_drag());
                                                                let gcol = if is_dragged || grip_resp.hovered() { accent_color(dark) } else { text_muted(dark) };
                                                                for row_y in [-4.0_f32, 0.0, 4.0] {
                                                                    ui.painter().circle_filled(grip_r.center() + Vec2::new(-2.0, row_y), 1.2, gcol);
                                                                    ui.painter().circle_filled(grip_r.center() + Vec2::new(2.5, row_y), 1.2, gcol);
                                                                }
                                                                if grip_resp.drag_started_by(egui::PointerButton::Primary) {
                                                                    self.dragging_layer = Some(idx);
                                                                    doc.active_layer = idx;
                                                                }
                                                                grip_resp.on_hover_text(if es { "Arrastra arriba/abajo para reordenar prioridad" } else { "Drag up/down to reorder layer priority" });

                                                                // Crisp almond Eye visibility toggle icon
                                                                let vis = doc.layers[idx].visible;
                                                                let (eye_r, eye_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                                                let ec = eye_r.center();
                                                                let e_col = if vis { accent_color(dark) } else { text_muted(dark) };
                                                                let e_st = Stroke::new(1.3_f32, e_col);
                                                                let upper: Vec<Pos2> = (-3..=3)
                                                                    .map(|k| {
                                                                        let t = k as f32 / 3.0;
                                                                        Pos2::new(ec.x + t * 7.0, ec.y - (1.0 - t * t) * 4.4)
                                                                    })
                                                                    .collect();
                                                                let lower: Vec<Pos2> = (-3..=3)
                                                                    .map(|k| {
                                                                        let t = k as f32 / 3.0;
                                                                        Pos2::new(ec.x + t * 7.0, ec.y + (1.0 - t * t) * 4.4)
                                                                    })
                                                                    .collect();
                                                                ui.painter().add(egui::Shape::line(upper, e_st));
                                                                ui.painter().add(egui::Shape::line(lower, e_st));
                                                                ui.painter().circle_stroke(ec, 2.7, e_st);
                                                                if vis {
                                                                    ui.painter().circle_filled(ec, 1.3, e_col);
                                                                } else {
                                                                    ui.painter().line_segment(
                                                                        [ec + Vec2::new(-6.0, 5.5), ec + Vec2::new(6.0, -5.5)],
                                                                        Stroke::new(1.5_f32, e_col),
                                                                    );
                                                                }
                                                                if eye_resp.clicked() {
                                                                    doc.layers[idx].visible = !vis;
                                                                    changed = true;
                                                                }
                                                                eye_resp.on_hover_text(if vis {
                                                                    if es { "Ocultar capa" } else { "Hide layer" }
                                                                } else if es {
                                                                    "Mostrar capa"
                                                                } else {
                                                                    "Show layer"
                                                                });

                                                                // Thumbnail badge: Photoshop "T" square or swatch
                                                                let (tb_r, tb_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click_and_drag());
                                                                if is_text {
                                                                    ui.painter().rect_filled(tb_r, CornerRadius::same(3), Color32::WHITE);
                                                                    ui.painter().rect_stroke(tb_r, CornerRadius::same(3), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
                                                                    ui.painter().text(
                                                                        tb_r.center(),
                                                                        egui::Align2::CENTER_CENTER,
                                                                        "T",
                                                                        egui::FontId::proportional(13.0),
                                                                        Color32::from_rgb(24, 28, 36),
                                                                    );
                                                                } else {
                                                                    let sample = doc.layers[idx].rgba.get(0..4).map(|px| Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3].max(80))).unwrap_or(Color32::GRAY);
                                                                    ui.painter().rect_filled(tb_r, CornerRadius::same(3), sample);
                                                                    ui.painter().rect_stroke(tb_r, CornerRadius::same(3), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
                                                                }
                                                                if tb_resp.drag_started_by(egui::PointerButton::Primary) {
                                                                    self.dragging_layer = Some(idx);
                                                                    doc.active_layer = idx;
                                                                } else if tb_resp.clicked() {
                                                                    doc.active_layer = idx;
                                                                    if is_text {
                                                                        self.editor_tool = EditorTool::Text;
                                                                    }
                                                                }

                                                                // Layer name or inline rename
                                                                let editing_this = self.renaming_layer.as_ref().map(|(ri, _)| *ri == idx).unwrap_or(false);
                                                                if editing_this {
                                                                    if let Some((_, ref mut buf)) = self.renaming_layer {
                                                                        let te = ui.add(egui::TextEdit::singleline(buf).desired_width(110.0));
                                                                        if te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                                            let trimmed = buf.trim().to_string();
                                                                            if !trimmed.is_empty() {
                                                                                doc.layers[idx].name = trimmed;
                                                                            }
                                                                            self.renaming_layer = None;
                                                                        }
                                                                    }
                                                                } else {
                                                                    let lbl_resp = ui.add(
                                                                        egui::Button::new(&doc.layers[idx].name)
                                                                            .selected(is_act)
                                                                            .frame(false)
                                                                            .sense(Sense::click_and_drag()),
                                                                    );
                                                                    if lbl_resp.drag_started_by(egui::PointerButton::Primary) {
                                                                        self.dragging_layer = Some(idx);
                                                                        doc.active_layer = idx;
                                                                    } else if lbl_resp.clicked() {
                                                                        doc.active_layer = idx;
                                                                    }
                                                                    if lbl_resp.double_clicked() {
                                                                        self.renaming_layer = Some((idx, doc.layers[idx].name.clone()));
                                                                    }
                                                                }

                                                                if locked {
                                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                        ui.label(egui::RichText::new("B").size(10.0).color(text_muted(dark)));
                                                                    });
                                                                }
                                                            });
                                                        })
                                                        .response;
                                                    if let Some(drag_i) = self.dragging_layer {
                                                        if drag_i != idx && ptr_pos.map(|p| row_fr.rect.contains(p)).unwrap_or(false) {
                                                            move_pair = Some((drag_i, idx));
                                                        }
                                                    }
                                                    ui.add_space(3.0);
                                                }
                                                if let Some((from, to)) = move_pair {
                                                    if doc.move_layer_to(from, to) {
                                                        self.dragging_layer = Some(to);
                                                        changed = true;
                                                        ui.ctx().request_repaint();
                                                    }
                                                }
                                            });

                                        ui.add_space(4.0);
                                        // Bottom Photoshop layer action toolbar
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                                            if ui.add(ruled_button(if es { "+ Capa" } else { "+ Layer" }, dark)).clicked() {
                                                let n = doc.layers.len() + 1;
                                                doc.add_empty_layer(if es { format!("Capa {n}") } else { format!("Layer {n}") });
                                                changed = true;
                                            }
                                            if ui.add(ruled_button("+ T", dark)).clicked() {
                                                let cx = (doc.width as f32 * 0.25).max(8.0);
                                                let cy = (doc.height as f32 * 0.42).max(8.0);
                                                doc.add_text_layer(TextLayerData {
                                                    text: if self.text_input.trim().is_empty() { "Nuevo texto".into() } else { self.text_input.clone() },
                                                    font_path: fentry.as_ref().map(|f| f.path.clone()),
                                                    font_name: fentry.as_ref().map(|f| f.display_name.clone()).unwrap_or_else(|| "Default".into()),
                                                    size_px: self.text_size_px,
                                                    pos_xy: [cx, cy],
                                                    color: self.text_color,
                                                    outline: self.text_outline,
                                                    outline_color: self.text_outline_color,
                                                    outline_px: self.text_outline_px,
                                                    shadow: self.text_shadow,
                                                    shadow_color: self.text_shadow_color,
                                                    shadow_offset: self.text_shadow_offset,
                                                    angle_deg: 0.0,
                                                    bounds: [0.0; 4],
                                                });
                                                self.editor_tool = EditorTool::Move;
                                                changed = true;
                                            }
                                            if ui.add(ruled_button(if es { "Dup" } else { "Dup" }, dark)).clicked() {
                                                doc.duplicate_active_layer(if es { "(copia)" } else { "(copy)" });
                                                changed = true;
                                            }
                                            if ui.add_enabled(doc.active_layer > 0, ruled_button(if es { "Unir" } else { "Merge" }, dark)).clicked() {
                                                doc.merge_active_down();
                                                changed = true;
                                            }
                                            if ui.add_enabled(doc.layers.len() > 1, ruled_button(if es { "Elim" } else { "Del" }, dark)).clicked() {
                                                doc.delete_active_layer();
                                                changed = true;
                                            }
                                        });
                                    }
                                }

                                EditorLayerTab::Channels => {
                                    for (cv, name) in [
                                        (ChannelView::Rgba, "RGBA"),
                                        (ChannelView::Rgb, "RGB"),
                                        (ChannelView::Red, if es { "Rojo (R)" } else { "Red (R)" }),
                                        (ChannelView::Green, if es { "Verde (G)" } else { "Green (G)" }),
                                        (ChannelView::Blue, if es { "Azul (B)" } else { "Blue (B)" }),
                                        (ChannelView::AlphaOnly, if es { "Alfa (A)" } else { "Alpha (A)" }),
                                    ] {
                                        if ui.selectable_label(self.channel == cv, name).clicked() {
                                            self.channel = cv;
                                            changed = true;
                                        }
                                    }
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some((w, h, ref rgba)) = self.raw_rgba {
                                if ui.add(ruled_button(s.vtf_export_png, dark)).clicked() {
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .add_filter("PNG Image", &["png"])
                                        .set_file_name("edited_texture.png")
                                        .save_file()
                                    {
                                        if let Some(img) = image::RgbaImage::from_raw(w, h, rgba.clone()) {
                                            let mut out = Cursor::new(Vec::new());
                                            if img.write_to(&mut out, image::ImageFormat::Png).is_ok() {
                                                let _ = std::fs::write(dest, out.into_inner());
                                            }
                                        }
                                    }
                                }
                            }
                        });
                        let _ = read_only;
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(if es {
                                "Clic der. / medio o AWSD: pan | Rueda: zoom"
                            } else {
                                "Right/Middle drag or AWSD: Pan | Scroll: Zoom"
                            })
                            .size(10.5)
                            .color(text_muted(dark)),
                        );
                    });
            });

        if changed {
            self.sync_editor_to_preview(ui.ctx());
        }
    }
}

fn hsv_to_rgb(hsv: [f32; 3]) -> Color32 {
    let h = (hsv[0].rem_euclid(1.0)) * 6.0;
    let s = hsv[1].clamp(0.0, 1.0);
    let v = hsv[2].clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color32::from_rgb(
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn rgb_to_hsv(c: Color32) -> [f32; 3] {
    let r = c.r() as f32 / 255.0;
    let g = c.g() as f32 / 255.0;
    let b = c.b() as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    [h, s, max]
}

fn paint_sv_picker(painter: &egui::Painter, rect: Rect, hue: f32) {
    let pure = hsv_to_rgb([hue, 1.0, 1.0]);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), Color32::WHITE);
    mesh.colored_vertex(rect.right_top(), pure);
    mesh.colored_vertex(rect.right_bottom(), Color32::BLACK);
    mesh.colored_vertex(rect.left_bottom(), Color32::BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_gray(75)), egui::StrokeKind::Inside);
}

fn paint_hue_bar(painter: &egui::Painter, rect: Rect) {
    let stops = [
        (0.0 / 6.0, Color32::from_rgb(255, 0, 0)),
        (1.0 / 6.0, Color32::from_rgb(255, 255, 0)),
        (2.0 / 6.0, Color32::from_rgb(0, 255, 0)),
        (3.0 / 6.0, Color32::from_rgb(0, 255, 255)),
        (4.0 / 6.0, Color32::from_rgb(0, 0, 255)),
        (5.0 / 6.0, Color32::from_rgb(255, 0, 255)),
        (1.0, Color32::from_rgb(255, 0, 0)),
    ];
    let mut mesh = egui::Mesh::default();
    for (i, (t, col)) in stops.iter().enumerate() {
        let y = rect.top() + t * rect.height();
        let base = (i * 2) as u32;
        mesh.colored_vertex(Pos2::new(rect.left(), y), *col);
        mesh.colored_vertex(Pos2::new(rect.right(), y), *col);
        if i > 0 {
            mesh.add_triangle(base - 2, base - 1, base + 1);
            mesh.add_triangle(base - 2, base + 1, base);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_gray(75)), egui::StrokeKind::Inside);
}

fn paint_editor_tool_icon(painter: &egui::Painter, rect: Rect, tool: EditorTool, color: Color32) {
    // 24x24 vector icon mapper centered cleanly inside the toolbar button
    let s = (rect.width().min(rect.height()) * 0.72) / 24.0;
    let origin = rect.center() - Vec2::splat(12.0 * s);
    let pt = |x: f32, y: f32| Pos2::new(origin.x + x * s, origin.y + y * s);
    let st = Stroke::new((1.8_f32 * s).max(1.4), color);

    match tool {
        EditorTool::Move => {
            // 4-way Move arrows matching Move tool
            painter.line_segment([pt(12.0, 3.0), pt(12.0, 21.0)], st);
            painter.line_segment([pt(3.0, 12.0), pt(21.0, 12.0)], st);
            painter.line_segment([pt(9.0, 6.0), pt(12.0, 3.0)], st);
            painter.line_segment([pt(15.0, 6.0), pt(12.0, 3.0)], st);
            painter.line_segment([pt(9.0, 18.0), pt(12.0, 21.0)], st);
            painter.line_segment([pt(15.0, 18.0), pt(12.0, 21.0)], st);
            painter.line_segment([pt(6.0, 9.0), pt(3.0, 12.0)], st);
            painter.line_segment([pt(6.0, 15.0), pt(3.0, 12.0)], st);
            painter.line_segment([pt(18.0, 9.0), pt(21.0, 12.0)], st);
            painter.line_segment([pt(18.0, 15.0), pt(21.0, 12.0)], st);
        }
        EditorTool::Brush => {
            // Vector Paintbrush icon
            painter.line_segment([pt(9.0, 12.5), pt(18.8, 3.2)], Stroke::new((2.4 * s).max(1.8), color));
            painter.line_segment([pt(7.5, 11.0), pt(11.5, 15.0)], st);
            painter.add(egui::Shape::convex_polygon(
                vec![pt(8.0, 12.0), pt(11.0, 15.0), pt(7.8, 19.2), pt(3.0, 21.0), pt(4.8, 16.0)],
                color,
                Stroke::NONE,
            ));
        }
        EditorTool::Eraser => {
            // Vector tilted Eraser icon
            painter.add(egui::Shape::convex_polygon(
                vec![pt(14.0, 4.5), pt(20.0, 10.5), pt(11.5, 19.0), pt(5.5, 13.0)],
                Color32::TRANSPARENT,
                st,
            ));
            painter.line_segment([pt(9.0, 9.5), pt(15.0, 15.5)], st);
            painter.line_segment([pt(5.5, 19.0), pt(19.0, 19.0)], st);
        }
        EditorTool::Eyedropper => {
            // Vector Eyedropper / Pipette icon
            // Tube m 12 9 -> (3.6, 17.4) -> (3, 19) -> (5, 20.5) -> (15, 12)
            painter.line_segment([pt(12.0, 9.0), pt(4.0, 17.0)], st);
            painter.line_segment([pt(4.0, 17.0), pt(3.2, 20.2)], st);
            painter.line_segment([pt(3.2, 20.2), pt(6.5, 19.6)], st);
            painter.line_segment([pt(6.5, 19.6), pt(15.0, 12.0)], st);
            // Collar + top rubber bulb (m18 9 ... diagonal grip)
            painter.line_segment([pt(11.2, 8.2), pt(15.8, 12.8)], Stroke::new((2.1 * s).max(1.6), color));
            painter.line_segment([pt(14.5, 9.5), pt(19.2, 4.8)], Stroke::new((3.8 * s).max(2.6), color));
            painter.circle_filled(pt(19.2, 4.8), (1.9 * s).max(1.5), color);
            // Tip droplet m 2 22 .414 -.414
            painter.circle_filled(pt(2.3, 21.7), (1.1 * s).max(1.0), color);
        }
        EditorTool::Bucket => {
            // Tilted Paint Bucket + Falling Drop
            painter.line_segment([pt(6.0, 11.0), pt(12.0, 5.0)], st);
            painter.line_segment([pt(12.0, 5.0), pt(17.5, 10.5)], st);
            painter.line_segment([pt(17.5, 10.5), pt(11.5, 16.5)], st);
            painter.line_segment([pt(11.5, 16.5), pt(6.0, 11.0)], st);
            painter.line_segment([pt(9.0, 4.0), pt(9.0, 8.0)], st);
            painter.add(egui::Shape::convex_polygon(
                vec![pt(19.0, 13.5), pt(21.0, 17.8), pt(19.0, 19.5), pt(17.0, 17.8)],
                color,
                Stroke::NONE,
            ));
        }
        EditorTool::Text => {
            // Vector Type / Text icon
            painter.line_segment([pt(12.0, 4.0), pt(12.0, 20.0)], st);
            painter.line_segment([pt(4.0, 7.2), pt(4.0, 4.5)], st);
            painter.line_segment([pt(4.0, 4.5), pt(20.0, 4.5)], st);
            painter.line_segment([pt(20.0, 4.5), pt(20.0, 7.2)], st);
            painter.line_segment([pt(8.5, 20.0), pt(15.5, 20.0)], st);
        }
        EditorTool::Rect => {
            // Vector Rectangle Shape icon
            let rr = Rect::from_min_max(pt(3.0, 6.0), pt(21.0, 18.0));
            painter.rect_stroke(rr, CornerRadius::same(2), st, egui::StrokeKind::Inside);
        }
    }
}

fn screen_to_tex_px(pos: Pos2, rect: Rect, offset: Vec2, zoom: f32, tex_w: u32, tex_h: u32) -> [f32; 2] {
    let scale = (zoom / 100.0).max(0.01);
    let center = rect.center() + offset;
    let top_left = center - Vec2::new(tex_w as f32 * scale * 0.5, tex_h as f32 * scale * 0.5);
    [(pos.x - top_left.x) / scale, (pos.y - top_left.y) / scale]
}

fn tex_px_to_screen(px: [f32; 2], rect: Rect, offset: Vec2, zoom: f32, tex_w: u32, tex_h: u32) -> Pos2 {
    let scale = (zoom / 100.0).max(0.01);
    let center = rect.center() + offset;
    let top_left = center - Vec2::new(tex_w as f32 * scale * 0.5, tex_h as f32 * scale * 0.5);
    Pos2::new(top_left.x + px[0] * scale, top_left.y + px[1] * scale)
}

fn vtf_info_dot(ui: &mut egui::Ui, text: &str, dark: bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let c = rect.center();
    let hot = resp.hovered();
    let bg = if hot {
        accent_color(dark)
    } else if dark {
        Color32::from_rgb(44, 50, 62)
    } else {
        Color32::from_rgb(218, 224, 232)
    };
    let fg = if hot {
        Color32::from_rgb(16, 18, 22)
    } else {
        cool_color(dark)
    };
    ui.painter().circle_filled(c, 7.2, bg);
    ui.painter().circle_stroke(
        c,
        7.2,
        Stroke::new(1.0_f32, if hot { accent_color(dark) } else { border_color(dark) }),
    );
    ui.painter().text(c, egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(10.5), fg);
    resp.on_hover_text(text);
}

fn vtf_tip(lang: AppLanguage, key: &str) -> &'static str {
    let es = lang.resolve() == AppLanguage::Spanish;
    match (key, es) {
        ("lay_flat", true) => "Despliega todos los cuadros animados y caras de cubemap en una sola sábana horizontal/vertical para inspeccionarlos a la vez.",
        ("lay_flat", false) => "Unfolds all animated frames and cubemap faces onto a single flat contact sheet.",
        ("mip", true) => "Nivel de detalle (Mipmap). Mip 0 es la resolución completa; cada nivel siguiente reduce ancho y alto a la mitad para renderizado lejano.",
        ("mip", false) => "Mipmap LOD level. Mip 0 is full resolution; each higher level halves width and height for distant rendering.",
        ("frame", true) => "Índice de cuadro actual si el archivo .vtf contiene una textura animada (multicuadro).",
        ("frame", false) => "Current animation frame index if this VTF is animated.",
        ("face", true) => "Cara del Cubemap en Source: 0=+X (Derecha), 1=-X (Izquierda), 2=+Y (Atrás), 3=-Y (Frente), 4=+Z (Arriba), 5=-Z (Abajo).",
        ("face", false) => "Cubemap face index in Source: 0=+X Right, 1=-X Left, 2=+Y Back, 3=-Y Front, 4=+Z Up, 5=-Z Down.",
        ("slice", true) => "Corte de profundidad Z (0..depth-1) en texturas volumétricas 3D.",
        ("slice", false) => "Depth slice index (0..depth-1) for 3D volumetric textures.",
        ("alpha", true) => "Activa o desactiva la transparencia (canal Alfa) en la vista previa. Desactívalo para ver el RGB oculto bajo píxeles transparentes.",
        ("alpha", false) => "Toggles alpha blending in the preview. Disable to inspect hidden RGB pixels in transparent regions.",
        ("tile", true) => "Repite la textura en una cuadrícula 3x3 para comprobar si encaja sin costuras (seamless / mosaico).",
        ("tile", false) => "Tiles the texture 3x3 to check seamless edge wrapping.",
        ("channel", true) => "Aísla RGBA completo, RGB opaco, Rojo (R), Verde (G), Azul (B) o solo la máscara Alfa (A) en escala de grises.",
        ("channel", false) => "Isolates full RGBA, opaque RGB, Red, Green, Blue, or grayscale Alpha mask.",
        ("version", true) => "Versión de cabecera VTF: 7.2 (HL2 clásico, añade texturas 3D), 7.3/7.4 (Orange Box / L4D2, añade diccionario de recursos), 7.5 (Portal 2 / Alien Swarm, elimina spheremap obsoleto), 7.6 (AXC Zstd/Deflate).",
        ("version", false) => "VTF header version: 7.2 (HL2 volume textures), 7.3/7.4 (Orange Box/L4D2 resources), 7.5 (Portal 2/ASW drops legacy spheremap), 7.6 (AXC Zstd/Deflate).",
        ("format", true) => "Formato de píxel VTF: DXT1 (4 bpp, opaco o alfa 1-bit, el más ligero), DXT3 (8 bpp, alfa explícito 4 bits), DXT5 (8 bpp, alfa interpolado suave 8 bits, estándar para transparencia y máscaras), BGR888 (24 bpp sin alfa ni compresión), BGRA8888 / RGBA8888 (32 bpp sin pérdida ni compresión).",
        ("format", false) => "VTF pixel format: DXT1 (4 bpp opaque/1-bit alpha), DXT3 (8 bpp explicit alpha), DXT5 (8 bpp smooth interpolated alpha), BGR888 (24 bpp uncompressed), BGRA8888/RGBA8888 (32 bpp lossless uncompressed).",
        ("resize", true) => "Cómo ajustar dimensiones que no son potencia de 2 (256, 512, 1024...): Nearest (más cercano), Biggest (redondea arriba), Smallest (redondea abajo) o Set (mantener exacto). Source exige potencias de 2 en texturas con mipmaps.",
        ("resize", false) => "Non-power-of-two resize policy (Nearest, Biggest, Smallest power of 2, or keep exact). Source requires power-of-two dimensions for mipmapped textures.",
        ("mip_filter", true) => "Filtro de reescalado al crear Mipmaps (Point, Box, Triangle, Quadratic, Cubic, Catrom, Mitchell, Gaussian, Sinc, Bessel, Hanning, Hamming, Blackman, NICE, Kaiser). Kaiser/Catrom/NICE conservan mayor nitidez.",
        ("mip_filter", false) => "Resampling kernel used to generate mipmap levels (Box, Triangle, Catrom, Mitchell, Sinc, Bessel, NICE, Kaiser, etc.).",
        ("bump", true) => "Factor de altura (Bumpmap Scale) guardado en la cabecera VTF cuando la textura es usada como mapa normal / relieve ($bumpmap).",
        ("bump", false) => "Height scale factor stored in VTF header for tangent-space bump/normal mapping.",
        ("start_frame", true) => "Cuadro inicial mostrado al comenzar la reproducción de una textura animada en Source.",
        ("start_frame", false) => "First frame displayed for animated textures.",
        ("gen_mips", true) => "Genera toda la cadena de mipmaps (hasta 1x1). Mejora rendimiento en GPU y evita parpadeo lejano (aliasing). Desactívalo en HUD/VGUI y menús.",
        ("gen_mips", false) => "Generates full mipmap pyramid down to 1x1. Disable for crisp UI/VGUI menus and HUD icons.",
        ("srgb", true) => "Activa la bandera TEXTUREFLAGS_SRGB (0x40). Úsalo en texturas de color visibles (albedo/difuso); NUNCA en mapas normales, SSBump ni máscaras de brillo/especular.",
        ("srgb", false) => "Sets TEXTUREFLAGS_SRGB (0x40) for gamma-encoded color textures; NEVER enable for normal maps, SSBump, or data masks.",
        ("thumb", true) => "Genera una miniatura DXT1 de baja resolución (hasta 16x16) en cabecera usada por Hammer Editor para vistas previas y cálculos rápidos.",
        ("thumb", false) => "Embeds a <=16x16 DXT1 low-res thumbnail image used by Hammer and quick lookups.",
        ("reflectivity", true) => "Color RGB promedio normalizado que VRAD utiliza al compilar iluminación radiosity de un mapa (rebote de luz desde la superficie).",
        ("reflectivity", false) => "Normalized average RGB bounce light stored in VTF header and sampled by VRAD during map lighting compile.",
        ("gamma", true) => "Aplica corrección gamma lineal antes de comprimir/reconstruir los píxeles (por defecto 2.2 estándar de monitor).",
        ("gamma", false) => "Applies gamma correction (2.2 standard) to pixel data before compression.",
        ("dilate", true) => "Extiende el color RGB de los bordes opacos hacia píxeles transparentes (alfa = 0) para eliminar contornos negros o blancos al filtrar mipmaps.",
        ("dilate", false) => "Bleeds opaque RGB colors into alpha=0 pixels to eliminate dark/white border halos during mipmap filtering.",
        ("normal_kernel", true) => "Kernel de derivada para calcular normales desde altura: 4x (rápido), 3x3, 5x5, 7x7, 9x9 (pendientes más suaves) o DuDv (mapa de refracción/desplazamiento).",
        ("normal_kernel", false) => "Edge-detection kernel for normal map generation (4x, 3x3, 5x5, 7x7, 9x9, or DuDv).",
        ("normal_height", true) => "Fuente de altura por píxel: Alpha, Promedio RGB, Biased RGB, Rojo, Verde, Azul, Max RGB o Espacio de Color (luminancia).",
        ("normal_height", false) => "Height evaluation source from input pixels (Alpha, Average/Biased/Max RGB, R/G/B, or perceptual Colorspace).",
        ("normal_alpha", true) => "Contenido del canal Alfa en el normal map generado: Sin cambios, Altura (útil para parallax), Negro o Blanco.",
        ("normal_alpha", false) => "Alpha channel output for normal maps: No Change, Height map, Black (0), or White (255).",
        ("normal_scale", true) => "Multiplicador de profundidad del mapa normal (controla qué tan pronunciado se calcula el relieve).",
        ("normal_scale", false) => "Normal vector slope/intensity multiplier.",
        _ => "",
    }
}

fn vtf_flag_doc(lang: AppLanguage, flag_name: &str) -> Option<&'static str> {
    let es = lang.resolve() == AppLanguage::Spanish;
    let upper = flag_name.to_ascii_uppercase();
    let msg = if upper.contains("POINTSAMPLE") {
        if es { "0x00000001 — Desactiva filtrado bilineal: los píxeles se renderizan nítidos y duros (estilo pixel-art / retro)." } else { "0x00000001 — Disables bilinear filtering; renders crisp nearest-neighbor pixels." }
    } else if upper.contains("TRILINEAR") {
        if es { "0x00000002 — Interpola suavemente entre niveles Mipmap vecinos evitando cortes visibles al acercarse/alejarse." } else { "0x00000002 — Smoothly blends between adjacent mipmap levels." }
    } else if upper.contains("CLAMP S") || upper.contains("CLAMPS") {
        if es { "0x00000004 — Clamp S (eje U horizontal): sujeta los bordes izquierdo y derecho para que NO se repitan en mosaico. Obligatorio en sprites, UI y decals." } else { "0x00000004 — Clamp S (horizontal U): prevents wrapping across left/right edges on HUD icons, sprites, and decals." }
    } else if upper.contains("CLAMP T") || upper.contains("CLAMPT") {
        if es { "0x00000008 — Clamp T (eje V vertical): sujeta los bordes superior e inferior para evitar líneas fantasma por repetición." } else { "0x00000008 — Clamp T (vertical V): prevents wrapping across top/bottom edges." }
    } else if upper.contains("ANISOTROPIC") {
        if es { "0x00000010 — Habilita muestreo anisotrópico de hardware para conservar nitidez en suelos y paredes vistos en ángulo." } else { "0x00000010 — Enables anisotropic filtering for sharp oblique surfaces." }
    } else if upper.contains("HINT DXT5") || upper.contains("HINT_DXT5") {
        if es { "0x00000020 — Sugerencia usada al compilar VTF para preferir DXT5 (alfa suave de 8 bits) frente a DXT1 cuando hay degradados en alfa." } else { "0x00000020 — Compiler hint indicating DXT5 compression should be used over DXT1." }
    } else if upper.contains("SRGB") {
        if es { "0x00000040 — Marca la textura en espacio sRGB (corrección gamma). Úsalo en colores difusos; desactívalo en normal maps y máscaras." } else { "0x00000040 — Gamma-encoded sRGB color space (diffuse/albedo only; disable for normal/data maps)." }
    } else if upper.contains("NORMAL") {
        if es { "0x00000080 — Indica al motor Source que almacena normales de superficie en espacio tangente ($bumpmap)." } else { "0x00000080 — Declares texture as a tangent-space normal map." }
    } else if upper.contains("NO MIPMAP") || upper.contains("NOMIP") {
        if es { "0x00000100 — Desactiva los Mipmaps y fuerza siempre Mip 0 a máxima resolución (ideal para HUD, pantallas de carga y VGUI)." } else { "0x00000100 — Disables mipmaps and always renders full-res mip 0 (ideal for HUD/VGUI)." }
    } else if upper.contains("NO LEVEL") || upper.contains("NOLOD") {
        if es { "0x00000200 — No LOD: ignora el control de calidad del usuario (mat_picmip) para que iconos/sprites nunca se vean borrosos." } else { "0x00000200 — Ignores mat_picmip texture quality settings." }
    } else if upper.contains("MINIMUM MIPMAP") || upper.contains("MINMIP") || upper.contains("ALL_MIPS") {
        if es { "0x00000400 — No Minimum Mipmap (ALL_MIPS): impide descartar los niveles pequeños de mipmap al usar texture streaming." } else { "0x00000400 — Prevents dropping lower mip levels during texture streaming." }
    } else if upper.contains("PROCEDURAL") {
        if es { "0x00000800 — Textura generada o actualizada por código en tiempo real en memoria." } else { "0x00000800 — Texture generated/updated dynamically by engine code." }
    } else if upper.contains("ONE BIT ALPHA") || upper.contains("ONEBITALPHA") {
        if es { "0x00001000 — Alfa binario de 1 bit (100% opaco o 100% invisible), usado automáticamente en recortes DXT1 ($alphatest)." } else { "0x00001000 — Binary 1-bit cutout alpha transparency (DXT1a / $alphatest)." }
    } else if upper.contains("EIGHT BIT ALPHA") || upper.contains("EIGHTBITALPHA") {
        if es { "0x00002000 — Alfa completo de 8 bits (256 niveles suaves), usado por DXT5, DXT3 y BGRA8888." } else { "0x00002000 — Full 8-bit smooth alpha channel (DXT5 / DXT3 / BGRA8888)." }
    } else if upper.contains("ENVIRONMENT") || upper.contains("ENVMAP") {
        if es { "0x00004000 — Mapa de entorno / Cubemap (6 caras) para reflejos $envmap." } else { "0x00004000 — 6-face environment cubemap for reflections." }
    } else if upper.contains("DEPTH RENDER TARGET") || upper.contains("DEPTHRENDERTARGET") {
        if es { "0x00010000 — Render Target reservado como buffer de profundidad en GPU." } else { "0x00010000 — GPU depth render target buffer." }
    } else if upper.contains("RENDER TARGET") || upper.contains("RENDERTARGET") {
        if es { "0x00008000 — Render Target dinámico en GPU (usado para monitores, cámaras y reflejos de agua)." } else { "0x00008000 — Dynamic GPU render target surface (cameras, water, monitors)." }
    } else if upper.contains("NO DEBUG") || upper.contains("NODEBUGOVERRIDE") {
        if es { "0x00020000 — No Debug Override: protege esta textura contra comandos como mat_fullbright 2 o mat_showlowresimage." } else { "0x00020000 — Prevents debug commands like mat_fullbright 2 from overriding this texture." }
    } else if upper.contains("SINGLE COPY") || upper.contains("SINGLECOPY") {
        if es { "0x00040000 — Mantiene una única copia en VRAM compartida entre materiales." } else { "0x00040000 — Shares a single GPU copy across instances." }
    } else if upper.contains("NO DEPTH BUFFER") || upper.contains("NODEPTHBUFFER") {
        if es { "0x00800000 — Render target sin z-buffer adjunto (ahorra memoria en pases de post-proceso)." } else { "0x00800000 — Render target without an attached depth buffer." }
    } else if upper.contains("CLAMP U") || upper.contains("CLAMPU") {
        if es { "0x02000000 — Clamp U (eje W/Z): limita el muestreo en profundidad para texturas volumétricas 3D." } else { "0x02000000 — Clamp U (depth W): clamps 3D texture depth axis." }
    } else if upper.contains("VERTEX") {
        if es { "0x04000000 — Textura accesible desde Vertex Shaders (desplazamiento / partículas)." } else { "0x04000000 — Texture sampled inside vertex shaders." }
    } else if upper.contains("SSBUMP") {
        if es { "0x08000000 — Self-Shadowed Bump Map ($ssbump 1): mapa de relieve direccional en basis HL2 para autosombreado con luz ambiental (distinto a un normal map RGB estándar)." } else { "0x08000000 — Self-Shadowed Bump Map ($ssbump 1) storing directional Half-Life 2 radiosity basis occlusion." }
    } else if upper.contains("BORDER") {
        if es { "0x20000000 — Usa color fijo de borde cuando las coordenadas UV salen de 0..1 en vez de repetir o estirar." } else { "0x20000000 — Samples a constant border color outside UV 0..1." }
    } else {
        return None;
    };
    Some(msg)
}

fn format_exact_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{bytes} bytes ({:.2} MB)", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{bytes} bytes ({:.2} KB)", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} bytes")
    }
}

#[allow(clippy::too_many_arguments)]
fn render_vtf_properties(
    ui: &mut egui::Ui,
    lang: AppLanguage,
    dark: bool,
    source_path: &str,
    source_bytes: usize,
    vtf: Option<&Vtf>,
    raw_rgba: Option<&(u32, u32, Vec<u8>)>,
    info_version: &str,
    info_format: &str,
    info_compression: &str,
) {
    let es = lang.resolve() == AppLanguage::Spanish;
    let file_name = std::path::Path::new(source_path)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("-");

    well_frame(dark)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(if es { "Propiedades de la textura" } else { "Texture Properties" })
                    .strong()
                    .size(13.0)
                    .color(accent_color(dark)),
            );
            ui.add_space(6.0);
            egui::Grid::new("vtf_props_detail_grid")
                .num_columns(2)
                .spacing([10.0, 5.0])
                .striped(true)
                .show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.label(egui::RichText::new(k).strong().size(11.5).color(text_secondary(dark)));
                        ui.label(egui::RichText::new(v).monospace().size(11.5).color(text_primary(dark)));
                        ui.end_row();
                    };
                    row(ui, if es { "Archivo:" } else { "File:" }, file_name.to_string());
                    row(
                        ui,
                        if es { "Ruta:" } else { "Path:" },
                        if source_path.is_empty() { "-".into() } else { source_path.to_string() },
                    );
                    let current_vtf_bytes = vtf.map(|t| t.to_bytes().len()).unwrap_or(source_bytes);
                    row(
                        ui,
                        if es { "Peso exacto:" } else { "Exact size:" },
                        format_exact_bytes(if source_bytes > 0 { source_bytes } else { current_vtf_bytes }),
                    );
                    if let Some(t) = vtf {
                        if source_bytes > 0 && t.to_bytes().len() != source_bytes {
                            row(
                                ui,
                                if es { "Peso actual (mem):" } else { "Current (mem):" },
                                format_exact_bytes(t.to_bytes().len()),
                            );
                        }
                        row(
                            ui,
                            if es { "Resolución:" } else { "Resolution:" },
                            format!("{} × {} × {} px", t.width, t.height, t.depth.max(1)),
                        );
                        row(
                            ui,
                            if es { "Formato exacto:" } else { "Exact format:" },
                            format!(
                                "{} (alpha: {})",
                                t.format.name(),
                                if t.format.is_transparent() {
                                    if es { "Sí" } else { "Yes" }
                                } else {
                                    "No"
                                }
                            ),
                        );
                        row(
                            ui,
                            if es { "Versión VTF:" } else { "VTF version:" },
                            format!("{}.{}", t.version_major, t.version_minor),
                        );
                        if !info_compression.is_empty() {
                            row(ui, if es { "Compresión aux.:" } else { "Aux compression:" }, info_compression.to_string());
                        }
                        row(ui, "Mipmaps:", format!("{}", t.mipmap_count));
                        row(ui, if es { "Cuadros:" } else { "Frames:" }, format!("{}", t.frames));
                        row(
                            ui,
                            if es { "Caras (Cubemap):" } else { "Cubemap faces:" },
                            if t.has_spheremap {
                                format!("{} (+ SphereMap)", t.face_count())
                            } else {
                                format!("{}", t.face_count())
                            },
                        );
                        row(ui, if es { "Cuadro inicial:" } else { "Start frame:" }, format!("{}", t.start_frame));
                        row(ui, "Bump scale:", format!("{:.3}", t.bumpmap_scale));
                        row(
                            ui,
                            if es { "Reflectividad:" } else { "Reflectivity:" },
                            format!("[{:.3}, {:.3}, {:.3}]", t.reflectivity[0], t.reflectivity[1], t.reflectivity[2]),
                        );
                        row(
                            ui,
                            "Thumbnail:",
                            if t.low_res_width > 0 && t.low_res_height > 0 {
                                format!("{}×{} ({})", t.low_res_width, t.low_res_height, t.low_res_format.name())
                            } else if es {
                                "Ninguno".into()
                            } else {
                                "None".into()
                            },
                        );
                        row(ui, "Flags (hex):", format!("0x{:08X}", t.flags));
                        if !t.aux_chunk_sizes.is_empty() {
                            row(ui, "AXC Chunks:", format!("{}", t.aux_chunk_sizes.len()));
                        }
                        if let Some(tso) = t.tso_flags {
                            row(ui, "TSO Flags:", format!("0x{tso:08X}"));
                        }
                        if let Some(ref sh) = t.sheet_resource {
                            row(ui, "Sheet (0x10):", format!("{} bytes", sh.len()));
                        }
                        if let Some(ref pcc) = t.pcc_resource {
                            row(ui, "PCC (CRC/Sys):", format!("{} bytes", pcc.len()));
                        }
                        if let Some((u, v)) = t.lod_clamp {
                            row(ui, "LOD Clamp (U/V):", format!("{u} / {v}"));
                        }
                        if let Some(crc) = t.crc {
                            row(ui, "CRC32 (VTF):", format!("0x{crc:08X}"));
                        }
                        if let Some(ref kvd) = t.kvd_info {
                            let preview: String = kvd.chars().take(64).collect();
                            row(ui, "KVD Metadata:", preview);
                        }
                    } else if let Some((w, h, rgba)) = raw_rgba {
                        row(ui, if es { "Resolución:" } else { "Resolution:" }, format!("{w} × {h} px"));
                        row(ui, if es { "Formato exacto:" } else { "Exact format:" }, format!("{info_format} ({info_version})"));
                        row(ui, if es { "Buffer decodificado:" } else { "Decoded buffer:" }, format_exact_bytes(rgba.len()));
                    }
                });

            if let Some(t) = vtf {
                let active: Vec<&str> = ALL_VTF_FLAGS
                    .iter()
                    .filter(|&&(bit, _)| (t.flags & bit) != 0)
                    .map(|&(_, name)| name)
                    .collect();
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(if es {
                        format!("Flags activas ({}):", active.len())
                    } else {
                        format!("Active flags ({}):", active.len())
                    })
                    .strong()
                    .size(11.5)
                    .color(text_secondary(dark)),
                );
                ui.label(
                    egui::RichText::new(if active.is_empty() {
                        if es { "Ninguna".to_string() } else { "None".to_string() }
                    } else {
                        active.join(", ")
                    })
                    .size(11.0)
                    .color(cool_color(dark)),
                );
            }
        });
}

fn render_vtf_reference_guide(ui: &mut egui::Ui, lang: AppLanguage, dark: bool) {
    let es = lang.resolve() == AppLanguage::Spanish;
    let sections: &[(&str, &str)] = if es {
        &[
            (
                "1. Qué es Alpha (Canal Alfa) y Transparencia",
                "El canal Alfa guarda la opacidad de cada píxel (de 0 = invisible a 255 = sólido). Para transparencia suave con degradados usa DXT5 + flag EIGHTBITALPHA. Para rejillas o cortes duros (rejas, hojas) puedes usar DXT1 (1 bit) + ONEBITALPHA. Activar 'Dilatar bordes RGB' evita halos oscuros/blancos en las orillas transparentes."
            ),
            (
                "2. Qué es Clamp (CLAMP S / CLAMP T / CLAMP U)",
                "Cuando una textura llega al borde (coordenada UV < 0 o > 1), normalmente se repite en mosaico (Wrap/Tile). Activar CLAMP S (eje horizontal) y CLAMP T (eje vertical) bloquea el borde para que NO se repita ni aparezca una línea fantasma del lado opuesto. Es obligatorio en iconos HUD, sprays, sprites y decals."
            ),
            (
                "3. Formatos de Compresión (DXT1, DXT5, BGRA8888)",
                "• DXT1: compresión 6:1 sin alfa suave. Más ligero; ideal para paredes, props opacos y suelos.\n• DXT5: compresión 4:1 con alfa interpolado de 8 bits. Estándar para cristales, sangre, HUD, partículas y máscaras especulares.\n• BGRA8888: sin compresión ni pérdida (4x más pesado que DXT5). Úsalo solo en UI con degradados muy delicados o textos pequeños."
            ),
            (
                "4. Mipmaps, No Mipmap y No LOD",
                "Los Mipmaps son copias pre-escaladas (512 -> 256 -> 128...) que evitan ruido visual (moiré) a distancia y ahorran GPU. Activa NO_MIPMAP y NO_LOD únicamente en pantallas de menú, VGUI/HUD, o sprites pequeños que no deben pixelarse al bajar gráficos (mat_picmip)."
            ),
            (
                "5. Filtros (Point Sample, Trilinear, Anisotropic)",
                "• POINT SAMPLE: píxeles duros sin difuminado (ideal para pixel-art).\n• TRILINEAR: mezcla suave entre mipmaps según la distancia.\n• ANISOTROPIC: mantiene textura nítida al verla muy inclinada (suelos/carreteras)."
            ),
            (
                "6. sRGB, Gamma, Normal Maps y Reflectividad",
                "• sRGB: debe estar ACTIVO en texturas de color/albedo y DESACTIVADO en mapas normales ($bumpmap), máscaras ($phongexponenttexture) y alturas.\n• Bump Scale: controla la fuerza de relieve de un normal map en el motor.\n• Reflectividad: indica a VRAD el color promedio que rebota en la iluminación estática del mapa."
            ),
        ]
    } else {
        &[
            (
                "1. Alpha Channel & Transparency",
                "Alpha stores per-pixel opacity (0 = transparent, 255 = opaque). Use DXT5 + EIGHTBITALPHA for smooth gradients/HUD/glass, or DXT1 + ONEBITALPHA for hard binary cutouts. Enable 'Dilate RGB edges' to stop dark/white fringes around cutouts."
            ),
            (
                "2. What Clamp Means (CLAMP S / CLAMP T / CLAMP U)",
                "By default textures wrap/tile at edges (UV outside 0..1). Enabling CLAMP S (horizontal) and CLAMP T (vertical) stretches/clamps the edge pixel instead of wrapping from the opposite side—preventing edge seam artifacts on HUD icons, sprites, and decals."
            ),
            (
                "3. Formats (DXT1, DXT5, BGRA8888)",
                "• DXT1: 6:1 opaque or 1-bit cutout alpha, smallest memory footprint.\n• DXT5: 4:1 smooth 8-bit alpha, standard for glass, UI, and specular/alpha masks.\n• BGRA8888: uncompressed lossless RGBA (4x larger than DXT5), for delicate UI gradients."
            ),
            (
                "4. Mipmaps, No Mipmap & No LOD",
                "Mipmaps are downscaled chains (512 -> 256 -> 128...) reducing shimmering and GPU cost at distance. Set NOMIP + NOLOD only for UI/VGUI menus or HUD sprites."
            ),
            (
                "5. Sampling Filters (Point, Trilinear, Anisotropic)",
                "• POINT SAMPLE: crisp pixel-art nearest sampling.\n• TRILINEAR: smooth mipmap blending.\n• ANISOTROPIC: keeps oblique floors/walls sharp."
            ),
            (
                "6. sRGB, Normal Maps & Reflectivity",
                "Keep SRGB enabled for color/albedo textures and DISABLED for tangent-space normal maps or roughness/exponent masks. Reflectivity sets the bounce-light RGB used by VRAD when compiling maps."
            ),
        ]
    };

    for &(title, body) in sections {
        well_frame(dark)
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(title).strong().size(12.5).color(accent_color(dark)));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).size(11.5).color(text_secondary(dark)));
            });
        ui.add_space(6.0);
    }
}

fn draw_checkerboard(painter: &egui::Painter, rect: Rect, dark: bool) {
    if !rect.is_positive() {
        return;
    }
    let cell = 12.0_f32;
    let c0 = if dark {
        Color32::from_rgb(36, 40, 48)
    } else {
        Color32::from_rgb(208, 214, 222)
    };
    let c1 = if dark {
        Color32::from_rgb(26, 29, 36)
    } else {
        Color32::from_rgb(232, 236, 242)
    };
    painter.rect_filled(rect, CornerRadius::ZERO, c0);
    let cols = ((rect.width() / cell).ceil() as usize).min(240);
    let rows = ((rect.height() / cell).ceil() as usize).min(240);
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 1 {
                let x0 = rect.left() + c as f32 * cell;
                let y0 = rect.top() + r as f32 * cell;
                let sub = Rect::from_min_max(
                    Pos2::new(x0, y0),
                    Pos2::new((x0 + cell).min(rect.right()), (y0 + cell).min(rect.bottom())),
                );
                painter.rect_filled(sub, CornerRadius::ZERO, c1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unapplied_brush_edit_triggers_unsaved_draft_and_commits_valid_vtf() {
        let px = vec![120u8; 8 * 8 * 4];
        let vtf = Vtf::from_rgba8888(
            8,
            8,
            &px,
            &VtfCreateOptions {
                format: ImageFormat::Rgba8888,
                generate_mipmaps: false,
                ..Default::default()
            },
        )
        .unwrap();
        let mut tp = TexturePreview::new();
        tp.vtf = Some(vtf);
        tp.raw_rgba = Some((8, 8, px));
        tp.source_path = "materials/test_brush.vtf".into();
        tp.ensure_editor_doc(true);
        assert!(!tp.has_unsaved_draft());

        // Simulate brush stroke on canvas
        if let Some(ref mut doc) = tp.editor_doc {
            doc.paint_brush_segment(
                [4.0, 4.0],
                [4.0, 4.0],
                3.0,
                1.0,
                1.0,
                Color32::from_rgb(255, 40, 20),
                false,
            );
        }
        tp.editor_dirty = true;
        assert!(tp.has_unsaved_draft());

        let committed = tp
            .commit_pending_bytes_sync()
            .expect("brush stroke must flush into valid VTF bytes before VPK save");
        let parsed = Vtf::parse(&committed).expect("committed bytes must parse as valid VTF");
        let decoded = parsed.get_image_rgba8888(0, 0, 0, 0).unwrap();
        let center_idx = (4 * 8 + 4) * 4;
        assert!(decoded[center_idx] > 180, "painted red channel must be preserved in saved VTF");
        assert!(!tp.has_unsaved_draft());
    }

    #[test]
    fn derive_vmt_path_extracts_materials_relative_basetexture() {
        let (vmt, base) = derive_vmt_and_basetexture_paths("materials\\models\\survivors\\coach_head.vtf");
        assert_eq!(vmt, "materials/models/survivors/coach_head.vmt");
        assert_eq!(base, "models/survivors/coach_head");
    }
}

fn derive_vmt_and_basetexture_paths(vtf_path: &str) -> (String, String) {
    let norm = vtf_path.replace('\\', "/").trim_matches('/').to_string();
    let vmt_path = if norm.to_ascii_lowercase().ends_with(".vtf") {
        format!("{}.vmt", &norm[..norm.len() - 4])
    } else {
        format!("{norm}.vmt")
    };
    let mut base = if norm.to_ascii_lowercase().ends_with(".vtf") {
        norm[..norm.len() - 4].to_string()
    } else {
        norm.clone()
    };
    let low = base.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("materials/") {
        let skip = "materials/".len();
        let _ = rest;
        base = base[skip..].to_string();
    }
    (vmt_path, base)
}
