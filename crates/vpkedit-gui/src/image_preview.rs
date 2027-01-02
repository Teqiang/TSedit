use crate::dir_preview::format_size;
use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{
    accent_button, accent_color, backdrop_selector, border_color, legible_ink_on, ruled_button,
    safe_side_panel_max_width, segment_button, slite_bar, text_muted, text_primary,
    text_secondary, BackdropColor, HL_ACCENT, HL_BAD, HL_COOL, HL_OK, HL_PANEL, HL_WELL,
    LT_PANEL, LT_WELL,
};
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::AnimationDecoder;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use vpkedit_core::vtf::{ImageFormat, MipmapFilter, Vtf, VtfCreateOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelMode {
    Rgba,
    Rgb,
    Red,
    Green,
    Blue,
    Alpha,
}

impl ChannelMode {
    fn label(self) -> &'static str {
        match self {
            Self::Rgba => "RGBA",
            Self::Rgb => "RGB",
            Self::Red => "R",
            Self::Green => "G",
            Self::Blue => "B",
            Self::Alpha => "A",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawPixelLayout {
    Rgba8,
    Rgb8,
    Bgra8,
    Gray8,
    Gray16Le,
    F32GrayLe,
}

impl RawPixelLayout {
    fn label(self) -> &'static str {
        match self {
            Self::Rgba8 => "RGBA 8-bit",
            Self::Rgb8 => "RGB 8-bit",
            Self::Bgra8 => "BGRA 8-bit",
            Self::Gray8 => "Gray 8-bit",
            Self::Gray16Le => "Gray 16-bit LE",
            Self::F32GrayLe => "Float32 Gray LE",
        }
    }

    fn bpp(self) -> usize {
        match self {
            Self::Rgba8 | Self::Bgra8 | Self::F32GrayLe => 4,
            Self::Rgb8 => 3,
            Self::Gray16Le => 2,
            Self::Gray8 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuickVtfTarget {
    Auto,
    Dxt1,
    Dxt5,
    Bc7,
    Rgba8888,
}

impl QuickVtfTarget {
    fn label(self, es: bool) -> &'static str {
        match self {
            Self::Auto => if es { "Auto (DXT1/5)" } else { "Auto (DXT1/5)" },
            Self::Dxt1 => "DXT1",
            Self::Dxt5 => "DXT5",
            Self::Bc7 => "BC7",
            Self::Rgba8888 => "RGBA8888",
        }
    }
}

#[derive(Clone)]
struct AnimFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    delay_ms: u32,
}

#[derive(Clone)]
pub(crate) struct ImageStats {
    pub unique_colors: usize,
    pub unique_sampled: bool,
    pub transparent_pixels: usize,
    pub fully_transparent_pixels: usize,
    pub semi_transparent_pixels: usize,
    pub percent_transparent: f32,
    pub min_rgba: [u8; 4],
    pub max_rgba: [u8; 4],
    pub mean_rgba: [f32; 4],
    pub mean_luma: f32,
    pub entropy_bits: f32,
    pub hist_r: [u32; 256],
    pub hist_g: [u32; 256],
    pub hist_b: [u32; 256],
    pub hist_luma: [u32; 256],
    pub palette: Vec<(Color32, f32)>,
}

impl Default for ImageStats {
    fn default() -> Self {
        Self {
            unique_colors: 0,
            unique_sampled: false,
            transparent_pixels: 0,
            fully_transparent_pixels: 0,
            semi_transparent_pixels: 0,
            percent_transparent: 0.0,
            min_rgba: [0; 4],
            max_rgba: [0; 4],
            mean_rgba: [0.0; 4],
            mean_luma: 0.0,
            entropy_bits: 0.0,
            hist_r: [0; 256],
            hist_g: [0; 256],
            hist_b: [0; 256],
            hist_luma: [0; 256],
            palette: Vec::new(),
        }
    }
}

pub struct ImagePreview {
    source_path: String,
    raw_bytes: Vec<u8>,
    byte_len: usize,
    format_badge: String,
    color_type_desc: String,
    width: u32,
    height: u32,
    base_rgba: Vec<u8>,
    hdr_f32: Option<(u32, u32, Vec<f32>)>,
    exposure_ev: f32,
    frames: Vec<AnimFrame>,
    current_frame: usize,
    anim_playing: bool,
    anim_looping: bool,
    anim_last_step: Option<f64>,

    // SVG raster scale
    is_svg: bool,
    svg_scale: f32,

    // Binary .raw buffer mode
    is_binary_raw: bool,
    raw_layout: RawPixelLayout,
    raw_width: u32,
    raw_height: u32,

    // Display texture & transform
    display_tex: Option<TextureHandle>,
    display_rgba_cache: Vec<u8>,
    dirty_display: bool,
    nearest_filter: bool,
    channel_mode: ChannelMode,
    highlight_semi_alpha: bool,
    alpha_bleed_preview: bool,
    tiling: u8,
    backdrop: BackdropColor,

    // Pan & Zoom
    zoom: f32,
    pan: Vec2,
    fit_to_view: bool,

    // Advanced image properties & analysis
    show_properties: bool,
    hist_log_scale: bool,
    stats: ImageStats,
    metadata_kv: Vec<(String, String)>,
    copied_toast: Option<(String, f64)>,

    // Convert to VTF preservation
    vtf_target: QuickVtfTarget,
    confirm_convert_vtf_open: bool,
    pending_convert_vtf: Option<(String, Vec<u8>)>,
    last_error: Option<String>,
}

impl ImagePreview {
    pub fn new() -> Self {
        Self {
            source_path: String::new(),
            raw_bytes: Vec::new(),
            byte_len: 0,
            format_badge: "IMG".into(),
            color_type_desc: "RGBA8".into(),
            width: 0,
            height: 0,
            base_rgba: Vec::new(),
            hdr_f32: None,
            exposure_ev: 0.0,
            frames: Vec::new(),
            current_frame: 0,
            anim_playing: true,
            anim_looping: true,
            anim_last_step: None,
            is_svg: false,
            svg_scale: 1.0,
            is_binary_raw: false,
            raw_layout: RawPixelLayout::Rgba8,
            raw_width: 0,
            raw_height: 0,
            display_tex: None,
            display_rgba_cache: Vec::new(),
            dirty_display: true,
            nearest_filter: true,
            channel_mode: ChannelMode::Rgba,
            highlight_semi_alpha: false,
            alpha_bleed_preview: false,
            tiling: 1,
            backdrop: BackdropColor::Theme,
            zoom: 1.0,
            pan: Vec2::ZERO,
            fit_to_view: true,
            show_properties: true,
            hist_log_scale: false,
            stats: ImageStats::default(),
            metadata_kv: Vec::new(),
            copied_toast: None,
            vtf_target: QuickVtfTarget::Auto,
            confirm_convert_vtf_open: false,
            pending_convert_vtf: None,
            last_error: None,
        }
    }

    pub fn take_convert_vtf(&mut self) -> Option<(String, Vec<u8>)> {
        self.pending_convert_vtf.take()
    }

    pub fn reset_fullscreen_ui(&mut self) {
        self.confirm_convert_vtf_open = false;
    }

    pub fn load(&mut self, ctx: &egui::Context, path: &str, bytes: Vec<u8>) {
        self.source_path = path.to_string();
        self.byte_len = bytes.len();
        self.raw_bytes = bytes;
        self.width = 0;
        self.height = 0;
        self.base_rgba.clear();
        self.hdr_f32 = None;
        self.exposure_ev = 0.0;
        self.frames.clear();
        self.current_frame = 0;
        self.anim_playing = true;
        self.anim_last_step = None;
        self.is_svg = false;
        self.svg_scale = 1.0;
        self.is_binary_raw = false;
        self.raw_width = 0;
        self.raw_height = 0;
        self.display_tex = None;
        self.display_rgba_cache.clear();
        self.dirty_display = true;
        self.channel_mode = ChannelMode::Rgba;
        self.highlight_semi_alpha = false;
        self.alpha_bleed_preview = false;
        self.tiling = 1;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.fit_to_view = true;
        self.confirm_convert_vtf_open = false;
        self.pending_convert_vtf = None;
        self.last_error = None;
        self.metadata_kv.clear();
        self.stats = ImageStats::default();

        let lower = path.to_ascii_lowercase();
        let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");

        // 1. Metadata & EXIF extraction
        self.metadata_kv = extract_image_metadata(&self.raw_bytes, ext);

        // 2. Decode by extension/signature
        if ext == "svg" {
            self.is_svg = true;
            self.format_badge = "SVG".into();
            self.color_type_desc = "Vector RGBA8".into();
            self.rasterize_svg();
        } else if matches!(ext, "raw" | "dng" | "cr2" | "nef" | "arw") {
            self.load_raw_or_camera_raw(ext);
        } else if matches!(ext, "hdr" | "exr") {
            self.load_hdr_image(ext);
        } else {
            self.load_raster_or_animated(ext);
        }

        if self.width > 0 && self.height > 0 && !self.base_rgba.is_empty() {
            self.stats = compute_image_stats(self.width, self.height, &self.base_rgba);
            self.rebuild_display_texture(ctx);
        }
    }

    fn rasterize_svg(&mut self) {
        let opt = resvg::usvg::Options::default();
        match resvg::usvg::Tree::from_data(&self.raw_bytes, &opt) {
            Ok(tree) => {
                let sz = tree.size();
                let w = ((sz.width() * self.svg_scale).round() as u32).clamp(1, 8192);
                let h = ((sz.height() * self.svg_scale).round() as u32).clamp(1, 8192);
                if let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(w, h) {
                    let xf = resvg::tiny_skia::Transform::from_scale(self.svg_scale, self.svg_scale);
                    resvg::render(&tree, xf, &mut pixmap.as_mut());
                    self.width = w;
                    self.height = h;
                    self.base_rgba = pixmap.take();
                    self.dirty_display = true;
                }
            }
            Err(e) => {
                self.last_error = Some(format!("SVG decode failed: {e}"));
            }
        }
    }

    fn load_hdr_image(&mut self, ext: &str) {
        self.format_badge = ext.to_ascii_uppercase();
        match image::load_from_memory(&self.raw_bytes) {
            Ok(dyn_img) => {
                let rgba32f = dyn_img.to_rgba32f();
                let w = rgba32f.width();
                let h = rgba32f.height();
                let raw_f32 = rgba32f.into_raw();
                self.color_type_desc = "RGBA 32-bit Float (HDR)".into();
                self.width = w;
                self.height = h;
                self.hdr_f32 = Some((w, h, raw_f32));
                self.apply_hdr_tonemap();
            }
            Err(e) => {
                self.last_error = Some(format!("HDR/EXR decode failed: {e}"));
            }
        }
    }

    fn apply_hdr_tonemap(&mut self) {
        let Some((w, h, ref floats)) = self.hdr_f32 else { return };
        let mul = 2.0_f32.powf(self.exposure_ev);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (src, dst) in floats.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
            for c in 0..3 {
                let v = (src[c].max(0.0)) * mul;
                // Reinhard tone map + gamma 2.2
                let mapped = (v / (1.0 + v)).powf(1.0 / 2.2);
                dst[c] = (mapped * 255.0).clamp(0.0, 255.0) as u8;
            }
            dst[3] = (src[3] * 255.0).clamp(0.0, 255.0) as u8;
        }
        self.base_rgba = rgba;
        self.dirty_display = true;
    }

    fn load_raster_or_animated(&mut self, ext: &str) {
        // Attempt animated decode for GIF / WebP / APNG
        if ext == "gif" {
            if let Ok(dec) = GifDecoder::new(Cursor::new(&self.raw_bytes)) {
                if let Ok(frames_vec) = dec.into_frames().take(240).collect::<std::result::Result<Vec<_>, _>>() {
                    if !frames_vec.is_empty() {
                        self.populate_anim_frames(frames_vec, "GIF");
                        if self.frames.len() > 1 {
                            self.format_badge = format!("GIF ({}f)", self.frames.len());
                        } else {
                            self.format_badge = "GIF".into();
                        }
                        self.color_type_desc = "Indexed RGBA8".into();
                        return;
                    }
                }
            }
        } else if ext == "webp" {
            if let Ok(dec) = WebPDecoder::new(Cursor::new(&self.raw_bytes)) {
                if dec.has_animation() {
                    if let Ok(frames_vec) = dec.into_frames().take(240).collect::<std::result::Result<Vec<_>, _>>() {
                        if !frames_vec.is_empty() {
                            self.populate_anim_frames(frames_vec, "WebP");
                            self.format_badge = format!("WebP ({}f)", self.frames.len());
                            self.color_type_desc = "WebP Animated RGBA8".into();
                            return;
                        }
                    }
                }
            }
        } else if ext == "png" {
            if let Ok(dec) = PngDecoder::new(Cursor::new(&self.raw_bytes)) {
                if dec.is_apng().unwrap_or(false) {
                    if let Ok(apng) = dec.apng() {
                        if let Ok(frames_vec) = apng.into_frames().take(240).collect::<std::result::Result<Vec<_>, _>>() {
                            if !frames_vec.is_empty() {
                                self.populate_anim_frames(frames_vec, "APNG");
                                self.format_badge = format!("APNG ({}f)", self.frames.len());
                                self.color_type_desc = "APNG RGBA8".into();
                                return;
                            }
                        }
                    }
                }
            }
        }

        match image::load_from_memory(&self.raw_bytes) {
            Ok(img) => {
                self.color_type_desc = format!("{:?}", img.color());
                let rgba = img.to_rgba8();
                self.width = rgba.width();
                self.height = rgba.height();
                self.base_rgba = rgba.into_raw();
                self.format_badge = detect_format_badge(&self.raw_bytes, ext);
                self.dirty_display = true;
            }
            Err(e) => {
                self.format_badge = ext.to_ascii_uppercase();
                self.last_error = Some(format!("Image decode failed: {e}"));
            }
        }
    }

    fn populate_anim_frames(&mut self, raw_frames: Vec<image::Frame>, label: &str) {
        self.frames.clear();
        for f in raw_frames {
            let (num, den) = f.delay().numer_denom_ms();
            let delay_ms = if den > 0 { (num / den).max(16) } else { 100 };
            let buf = f.into_buffer();
            self.frames.push(AnimFrame {
                width: buf.width(),
                height: buf.height(),
                rgba: buf.into_raw(),
                delay_ms,
            });
        }
        if let Some(first) = self.frames.first() {
            self.width = first.width;
            self.height = first.height;
            self.base_rgba = first.rgba.clone();
            self.format_badge = label.to_string();
            self.dirty_display = true;
        }
    }

    fn load_raw_or_camera_raw(&mut self, ext: &str) {
        // 1. Try TIFF / direct image decode first (DNG, TIFF-based RAW)
        if let Ok(img) = image::load_from_memory(&self.raw_bytes) {
            self.format_badge = format!("RAW/{}", ext.to_ascii_uppercase());
            self.color_type_desc = format!("{:?}", img.color());
            let rgba = img.to_rgba8();
            self.width = rgba.width();
            self.height = rgba.height();
            self.base_rgba = rgba.into_raw();
            self.dirty_display = true;
            return;
        }

        // 2. Look for largest embedded JPEG preview inside camera RAW (CR2 / NEF / DNG / ARW)
        if let Some((jw, jh, jrgba)) = extract_largest_embedded_jpeg(&self.raw_bytes) {
            self.format_badge = format!("{} (Preview)", ext.to_ascii_uppercase());
            self.color_type_desc = "Embedded RAW Preview JPEG".into();
            self.width = jw;
            self.height = jh;
            self.base_rgba = jrgba;
            self.dirty_display = true;
            self.metadata_kv
                .push(("RAW Mode".into(), "Embedded JPEG preview extracted".into()));
            return;
        }

        // 3. Fallback: binary headerless .raw pixel dump interpreter
        self.is_binary_raw = true;
        self.format_badge = "RAW Buffer".into();
        let (layout, gw, gh) = guess_raw_buffer_dimensions(self.raw_bytes.len());
        self.raw_layout = layout;
        self.raw_width = gw;
        self.raw_height = gh;
        self.decode_binary_raw_buffer();
    }

    fn decode_binary_raw_buffer(&mut self) {
        let w = self.raw_width.max(1);
        let h = self.raw_height.max(1);
        let bpp = self.raw_layout.bpp();
        let px_count = (w as usize).saturating_mul(h as usize);
        let mut rgba = vec![0u8; px_count * 4];
        rgba.chunks_exact_mut(4).for_each(|c| {
            c[3] = 255;
        });

        let avail = self.raw_bytes.len() / bpp;
        let fill = px_count.min(avail);
        match self.raw_layout {
            RawPixelLayout::Rgba8 => {
                rgba[..fill * 4].copy_from_slice(&self.raw_bytes[..fill * 4]);
            }
            RawPixelLayout::Rgb8 => {
                for i in 0..fill {
                    rgba[i * 4] = self.raw_bytes[i * 3];
                    rgba[i * 4 + 1] = self.raw_bytes[i * 3 + 1];
                    rgba[i * 4 + 2] = self.raw_bytes[i * 3 + 2];
                }
            }
            RawPixelLayout::Bgra8 => {
                for i in 0..fill {
                    rgba[i * 4] = self.raw_bytes[i * 4 + 2];
                    rgba[i * 4 + 1] = self.raw_bytes[i * 4 + 1];
                    rgba[i * 4 + 2] = self.raw_bytes[i * 4];
                    rgba[i * 4 + 3] = self.raw_bytes[i * 4 + 3];
                }
            }
            RawPixelLayout::Gray8 => {
                for i in 0..fill {
                    let g = self.raw_bytes[i];
                    rgba[i * 4] = g;
                    rgba[i * 4 + 1] = g;
                    rgba[i * 4 + 2] = g;
                }
            }
            RawPixelLayout::Gray16Le => {
                for i in 0..fill {
                    let v16 = u16::from_le_bytes([self.raw_bytes[i * 2], self.raw_bytes[i * 2 + 1]]);
                    let g = (v16 >> 8) as u8;
                    rgba[i * 4] = g;
                    rgba[i * 4 + 1] = g;
                    rgba[i * 4 + 2] = g;
                }
            }
            RawPixelLayout::F32GrayLe => {
                for i in 0..fill {
                    let f = f32::from_le_bytes([
                        self.raw_bytes[i * 4],
                        self.raw_bytes[i * 4 + 1],
                        self.raw_bytes[i * 4 + 2],
                        self.raw_bytes[i * 4 + 3],
                    ]);
                    let g = if f.is_finite() {
                        (f.clamp(0.0, 1.0) * 255.0) as u8
                    } else {
                        0
                    };
                    rgba[i * 4] = g;
                    rgba[i * 4 + 1] = g;
                    rgba[i * 4 + 2] = g;
                }
            }
        }
        self.width = w;
        self.height = h;
        self.color_type_desc = self.raw_layout.label().to_string();
        self.base_rgba = rgba;
        self.stats = compute_image_stats(w, h, &self.base_rgba);
        self.dirty_display = true;
    }

    fn rebuild_display_texture(&mut self, ctx: &egui::Context) {
        if self.width == 0 || self.height == 0 || self.base_rgba.len() < (self.width * self.height * 4) as usize {
            return;
        }

        let mut rgba = self.base_rgba.clone();
        if self.alpha_bleed_preview {
            apply_alpha_bleed(self.width, self.height, &mut rgba);
        }

        match self.channel_mode {
            ChannelMode::Rgba => {}
            ChannelMode::Rgb => {
                for px in rgba.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
            ChannelMode::Red => {
                for px in rgba.chunks_exact_mut(4) {
                    px[1] = px[0];
                    px[2] = px[0];
                    px[3] = 255;
                }
            }
            ChannelMode::Green => {
                for px in rgba.chunks_exact_mut(4) {
                    px[0] = px[1];
                    px[2] = px[1];
                    px[3] = 255;
                }
            }
            ChannelMode::Blue => {
                for px in rgba.chunks_exact_mut(4) {
                    px[0] = px[2];
                    px[1] = px[2];
                    px[3] = 255;
                }
            }
            ChannelMode::Alpha => {
                for px in rgba.chunks_exact_mut(4) {
                    let a = px[3];
                    px[0] = a;
                    px[1] = a;
                    px[2] = a;
                    px[3] = 255;
                }
            }
        }

        if self.highlight_semi_alpha {
            for px in rgba.chunks_exact_mut(4) {
                if px[3] > 0 && px[3] < 255 {
                    px[0] = 255;
                    px[1] = 48;
                    px[2] = 210;
                    px[3] = 255;
                }
            }
        }

        let opts = if self.nearest_filter {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        let ci = ColorImage::from_rgba_unmultiplied([self.width as usize, self.height as usize], &rgba);
        self.display_rgba_cache = rgba;
        self.display_tex = Some(ctx.load_texture(
            format!("img_studio_{}", self.source_path),
            ci,
            opts,
        ));
        self.dirty_display = false;
    }

    fn export_or_convert_vtf(&self) -> Result<Vec<u8>, String> {
        if self.width == 0 || self.height == 0 || self.base_rgba.is_empty() {
            return Err("No decoded image available".into());
        }
        let mut opts = VtfCreateOptions::default();
        opts.generate_mipmaps = true;
        opts.mipmap_filter = MipmapFilter::CatmullRom;
        opts.format = match self.vtf_target {
            QuickVtfTarget::Auto => {
                if self.base_rgba.chunks_exact(4).any(|p| p[3] < 250) {
                    ImageFormat::Dxt5
                } else {
                    ImageFormat::Dxt1
                }
            }
            QuickVtfTarget::Dxt1 => ImageFormat::Dxt1,
            QuickVtfTarget::Dxt5 => ImageFormat::Dxt5,
            QuickVtfTarget::Bc7 => ImageFormat::Bc7,
            QuickVtfTarget::Rgba8888 => ImageFormat::Rgba8888,
        };
        let vtf = Vtf::from_rgba8888(self.width, self.height, &self.base_rgba, &opts)
            .map_err(|e| format!("VTF encoding failed: {e}"))?;
        Ok(vtf.to_bytes().to_vec())
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        lang: AppLanguage,
        read_only: bool,
        icons: &crate::icons::IconAtlas,
        entry_path: &str,
    ) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.style().visuals.dark_mode;

        // Tick animated GIF / WebP / APNG
        if self.frames.len() > 1 && self.anim_playing {
            let now = ui.input(|i| i.time);
            let delay_s = (self.frames[self.current_frame].delay_ms.max(16) as f64) / 1000.0;
            let last = *self.anim_last_step.get_or_insert(now);
            if now - last >= delay_s {
                self.anim_last_step = Some(now);
                if self.current_frame + 1 < self.frames.len() {
                    self.current_frame += 1;
                } else if self.anim_looping {
                    self.current_frame = 0;
                } else {
                    self.anim_playing = false;
                }
                let f = &self.frames[self.current_frame];
                self.width = f.width;
                self.height = f.height;
                self.base_rgba = f.rgba.clone();
                self.dirty_display = true;
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            self.anim_last_step = None;
        }

        if self.dirty_display {
            self.rebuild_display_texture(ui.ctx());
        }

        // Top bar preserving Convert to VTF button
        let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path).to_string();
        slite_bar(
            ui,
            "img_studio_top_bar",
            dark,
            Some((icons, entry_path, false, &badge_name)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                // Preserved Convert to VTF button (and optional VTF target selector)
                if !read_only && self.width > 0 && self.height > 0 {
                    if ui.add(accent_button(s.convert_to_vtf_btn)).clicked() {
                        self.confirm_convert_vtf_open = true;
                    }
                    egui::ComboBox::from_id_salt("img_studio_vtf_fmt")
                        .width(96.0)
                        .selected_text(self.vtf_target.label(es))
                        .show_ui(ui, |ui| {
                            for fmt in [
                                QuickVtfTarget::Auto,
                                QuickVtfTarget::Dxt1,
                                QuickVtfTarget::Dxt5,
                                QuickVtfTarget::Bc7,
                                QuickVtfTarget::Rgba8888,
                            ] {
                                ui.selectable_value(&mut self.vtf_target, fmt, fmt.label(es));
                            }
                        });
                    ui.separator();
                } else if self.width > 0 && self.height > 0 {
                    if ui
                        .add(ruled_button(
                            if es { "Exportar .VTF..." } else { "Export .VTF..." },
                            dark,
                        ))
                        .clicked()
                    {
                        let stem = badge_name.rsplit_once('.').map(|(b, _)| b).unwrap_or(&badge_name);
                        if let Some(dest) = rfd::FileDialog::new()
                            .set_file_name(&format!("{stem}.vtf"))
                            .save_file()
                        {
                            match self.export_or_convert_vtf() {
                                Ok(bytes) => {
                                    let _ = std::fs::write(dest, bytes);
                                }
                                Err(e) => self.last_error = Some(e),
                            }
                        }
                    }
                    ui.separator();
                }

                // Channel isolation selector (RGBA, RGB, R, G, B, A)
                for ch in [
                    ChannelMode::Rgba,
                    ChannelMode::Rgb,
                    ChannelMode::Red,
                    ChannelMode::Green,
                    ChannelMode::Blue,
                    ChannelMode::Alpha,
                ] {
                    if ui
                        .add(segment_button(ch.label(), self.channel_mode == ch, dark))
                        .clicked()
                    {
                        self.channel_mode = ch;
                        self.dirty_display = true;
                    }
                }
                ui.separator();

                // Zoom / Fit / Step +/- / Filter / Alpha inspect
                if ui
                    .add(segment_button(if es { "Ajustar" } else { "Fit" }, self.fit_to_view, dark))
                    .clicked()
                {
                    self.fit_to_view = true;
                    self.pan = Vec2::ZERO;
                }
                if ui.add(ruled_button("-", dark)).clicked() {
                    if self.fit_to_view {
                        self.fit_to_view = false;
                    }
                    self.zoom = (self.zoom / 1.15).clamp(0.05, 32.0);
                }
                if ui.add(ruled_button("1:1", dark)).clicked() {
                    self.fit_to_view = false;
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }
                if ui.add(ruled_button("+", dark)).clicked() {
                    if self.fit_to_view {
                        self.fit_to_view = false;
                    }
                    self.zoom = (self.zoom * 1.15).clamp(0.05, 32.0);
                }
                if ui
                    .add(segment_button(
                        if self.nearest_filter { "Pixel" } else { "Suave" },
                        self.nearest_filter,
                        dark,
                    ))
                    .on_hover_text(if es {
                        "Alternar muestreo Nearest / Linear"
                    } else {
                        "Toggle Nearest / Linear filtering"
                    })
                    .clicked()
                {
                    self.nearest_filter = !self.nearest_filter;
                    self.dirty_display = true;
                }
                if ui
                    .add(segment_button(&format!("{}x{}", self.tiling, self.tiling), self.tiling > 1, dark))
                    .on_hover_text(if es { "Mosaico seamless (1x / 2x / 3x)" } else { "Tile preview (1x / 2x / 3x)" })
                    .clicked()
                {
                    self.tiling = match self.tiling {
                        1 => 2,
                        2 => 3,
                        _ => 1,
                    };
                }
                if ui
                    .add(segment_button(if es { "Alfa%" } else { "Semi-A" }, self.highlight_semi_alpha, dark))
                    .on_hover_text(if es {
                        "Resaltar píxeles semitransparentes (alpha 1..254)"
                    } else {
                        "Highlight semi-transparent pixels (alpha 1..254)"
                    })
                    .clicked()
                {
                    self.highlight_semi_alpha = !self.highlight_semi_alpha;
                    self.dirty_display = true;
                }
                if ui
                    .add(segment_button("Bleed", self.alpha_bleed_preview, dark))
                    .on_hover_text(if es {
                        "Previsualizar alpha bleed (extiende RGB hacia bordes transparentes)"
                    } else {
                        "Preview alpha color bleed into transparent border pixels"
                    })
                    .clicked()
                {
                    self.alpha_bleed_preview = !self.alpha_bleed_preview;
                    self.dirty_display = true;
                }

                backdrop_selector(ui, &mut self.backdrop, "img_studio_bg", es);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let props_lbl = if es { "Propiedades de imagen" } else { "Image Properties" };
                    if ui
                        .add(segment_button(props_lbl, self.show_properties, dark))
                        .clicked()
                    {
                        self.show_properties = !self.show_properties;
                    }
                });
            },
        );

        let mut hovered_pixel: Option<(u32, u32, [u8; 4])> = None;

        // Right Advanced Properties Panel (Info + Histogram + Palette + EXIF)
        if self.show_properties {
            let max_w = safe_side_panel_max_width(ui.ctx(), 270.0, 0.36, 390.0);
            egui::SidePanel::right("img_studio_info_panel")
                .resizable(true)
                .default_width(315.0)
                .min_width(260.0)
                .max_width(max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .inner_margin(Margin::same(10)),
                )
                .show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        // Format pill + summary
                        ui.horizontal(|ui| {
                            egui::Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(111, 179, 235, 36))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(&self.format_badge).strong().size(11.0).color(HL_COOL));
                                });
                            ui.label(
                                egui::RichText::new(if es { "PROPIEDADES DE IMAGEN" } else { "IMAGE PROPERTIES" })
                                    .strong()
                                    .size(12.0)
                                    .color(accent_color(dark)),
                            );
                        });
                        ui.separator();

                        let kv = |ui: &mut egui::Ui, k: &str, v: String| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(k).size(11.5).color(text_muted(dark)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(v).size(11.5).strong().color(text_primary(dark)));
                                });
                            });
                        };

                        if self.width > 0 && self.height > 0 {
                            let (aw, ah) = aspect_gcd(self.width, self.height);
                            let mp = (self.width as f64 * self.height as f64) / 1_000_000.0;
                            kv(
                                ui,
                                if es { "Dimensiones" } else { "Dimensions" },
                                format!("{} × {} px", self.width, self.height),
                            );
                            kv(
                                ui,
                                if es { "Relación" } else { "Aspect / MP" },
                                format!("{aw}:{ah} ({:.2} MP)", mp),
                            );
                            kv(
                                ui,
                                if es { "Tipo de color" } else { "Color Depth" },
                                self.color_type_desc.clone(),
                            );
                            kv(
                                ui,
                                if es { "Tamaño archivo" } else { "Disk Size" },
                                format_size(self.byte_len as u64),
                            );
                            kv(
                                ui,
                                if es { "Decodificado RGBA" } else { "Decoded RGBA" },
                                format_size((self.width as u64) * (self.height as u64) * 4),
                            );
                        }

                        // Special format controls: SVG scale / HDR exposure / Binary RAW controls
                        if self.is_svg {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(if es { "Escala SVG:" } else { "SVG Scale:" }).size(11.5));
                                for sc in [1.0_f32, 2.0, 4.0] {
                                    if ui.add(segment_button(&format!("{sc}x"), (self.svg_scale - sc).abs() < 0.01, dark)).clicked() {
                                        self.svg_scale = sc;
                                        self.rasterize_svg();
                                        if self.width > 0 && self.height > 0 {
                                            self.stats = compute_image_stats(self.width, self.height, &self.base_rgba);
                                        }
                                    }
                                }
                            });
                        }

                        if self.hdr_f32.is_some() {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(if es { "Exposición HDR (EV)" } else { "HDR Exposure (EV)" }).size(11.5).strong());
                            if ui.add(egui::Slider::new(&mut self.exposure_ev, -4.0..=4.0).step_by(0.1)).changed() {
                                self.apply_hdr_tonemap();
                                self.stats = compute_image_stats(self.width, self.height, &self.base_rgba);
                            }
                        }

                        if self.is_binary_raw {
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(if es { "INTÉRPRETE RAW BINARIO" } else { "BINARY RAW BUFFER" })
                                    .strong()
                                    .size(11.5)
                                    .color(HL_ACCENT),
                            );
                            let mut changed = false;
                            ui.horizontal(|ui| {
                                ui.label("W:");
                                changed |= ui.add(egui::DragValue::new(&mut self.raw_width).range(1..=16384)).changed();
                                ui.label("H:");
                                changed |= ui.add(egui::DragValue::new(&mut self.raw_height).range(1..=16384)).changed();
                            });
                            egui::ComboBox::from_id_salt("raw_pixel_layout")
                                .selected_text(self.raw_layout.label())
                                .show_ui(ui, |ui| {
                                    for l in [
                                        RawPixelLayout::Rgba8,
                                        RawPixelLayout::Rgb8,
                                        RawPixelLayout::Bgra8,
                                        RawPixelLayout::Gray8,
                                        RawPixelLayout::Gray16Le,
                                        RawPixelLayout::F32GrayLe,
                                    ] {
                                        if ui.selectable_value(&mut self.raw_layout, l, l.label()).changed() {
                                            changed = true;
                                        }
                                    }
                                });
                            if changed {
                                self.decode_binary_raw_buffer();
                            }
                        }

                        // Color & Alpha Statistics
                        if self.width > 0 && self.height > 0 {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(if es { "ESTADÍSTICAS DE COLOR" } else { "COLOR ANALYSIS" })
                                    .strong()
                                    .size(11.5)
                                    .color(HL_OK),
                            );
                            ui.separator();
                            let uniq_lbl = if self.stats.unique_sampled {
                                format!("~{} (sampled)", self.stats.unique_colors)
                            } else {
                                format!("{}", self.stats.unique_colors)
                            };
                            kv(ui, if es { "Colores únicos" } else { "Unique Colors" }, uniq_lbl);
                            kv(
                                ui,
                                if es { "% Transparente" } else { "% Transparent" },
                                format!("{:.2}% ({} px)", self.stats.percent_transparent, self.stats.transparent_pixels),
                            );
                            kv(
                                ui,
                                if es { "Alfa 0 / Parcial" } else { "Zero / Semi Alpha" },
                                format!("{} / {} px", self.stats.fully_transparent_pixels, self.stats.semi_transparent_pixels),
                            );
                            kv(
                                ui,
                                if es { "Rango Min–Max RGB" } else { "Min–Max RGB" },
                                format!(
                                    "({},{},{}) – ({},{},{})",
                                    self.stats.min_rgba[0],
                                    self.stats.min_rgba[1],
                                    self.stats.min_rgba[2],
                                    self.stats.max_rgba[0],
                                    self.stats.max_rgba[1],
                                    self.stats.max_rgba[2]
                                ),
                            );
                            kv(
                                ui,
                                if es { "Promedio RGBA" } else { "Mean RGBA" },
                                format!(
                                    "{:.0}, {:.0}, {:.0}, {:.0}",
                                    self.stats.mean_rgba[0],
                                    self.stats.mean_rgba[1],
                                    self.stats.mean_rgba[2],
                                    self.stats.mean_rgba[3]
                                ),
                            );
                            kv(
                                ui,
                                if es { "Luminancia / Entropía" } else { "Luma / Entropy" },
                                format!("{:.1}  •  {:.2} bpp", self.stats.mean_luma, self.stats.entropy_bits),
                            );

                            // Histogram
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if es { "HISTOGRAMA RGB" } else { "RGB HISTOGRAM" })
                                        .strong()
                                        .size(11.5)
                                        .color(text_secondary(dark)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.toggle_value(&mut self.hist_log_scale, "Log");
                                });
                            });
                            draw_histogram(ui, &self.stats, self.hist_log_scale, dark);

                            // Dominant Color Palette
                            if !self.stats.palette.is_empty() {
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new(if es { "PALETA DOMINANTE (CLIC = COPIAR)" } else { "DOMINANT PALETTE (CLICK = COPY)" })
                                        .strong()
                                        .size(11.0)
                                        .color(text_secondary(dark)),
                                );
                                ui.separator();
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                    for (col, pct) in &self.stats.palette {
                                        let hex = format!("#{:02X}{:02X}{:02X}", col.r(), col.g(), col.b());
                                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(62.0, 28.0), Sense::click());
                                        ui.painter().rect_filled(rect, CornerRadius::same(4), *col);
                                        ui.painter().rect_stroke(
                                            rect,
                                            CornerRadius::same(4),
                                            Stroke::new(1.0_f32, if resp.hovered() { HL_ACCENT } else { border_color(dark) }),
                                            egui::StrokeKind::Inside,
                                        );
                                        let fg = legible_ink_on(*col);
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.center().y - 5.0),
                                            egui::Align2::CENTER_CENTER,
                                            &hex,
                                            egui::FontId::monospace(9.5),
                                            fg,
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.center().y + 6.5),
                                            egui::Align2::CENTER_CENTER,
                                            format!("{pct:.1}%"),
                                            egui::FontId::proportional(9.0),
                                            fg,
                                        );
                                        if resp.clicked() {
                                            ui.ctx().copy_text(hex.clone());
                                            self.copied_toast = Some((hex, ui.input(|i| i.time)));
                                        }
                                    }
                                });
                            }
                        }

                        // EXIF & Metadata section
                        if !self.metadata_kv.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("EXIF / METADATA")
                                    .strong()
                                    .size(11.5)
                                    .color(HL_COOL),
                            );
                            ui.separator();
                            for (k, v) in &self.metadata_kv {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(k).size(11.0).color(text_muted(dark)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(v).size(11.0).color(text_primary(dark)));
                                    });
                                });
                            }
                        }

                        if let Some((ref hx, t0)) = self.copied_toast {
                            if ui.input(|i| i.time) - t0 < 2.2 {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(if es {
                                        format!("Copiado: {hx}")
                                    } else {
                                        format!("Copied: {hx}")
                                    })
                                    .size(11.0)
                                    .color(HL_OK),
                                );
                            }
                        }

                        if let Some(ref err) = self.last_error {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(err).size(11.0).color(HL_BAD));
                        }
                    });
                });
        }

        // Animation bar if GIF / WebP / APNG has >1 frame
        if self.frames.len() > 1 {
            egui::TopBottomPanel::bottom("img_studio_anim_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .inner_margin(Margin::symmetric(10, 5)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add(segment_button(
                                if self.anim_playing {
                                    if es { "Pausar" } else { "Pause" }
                                } else if es {
                                    "Reproducir"
                                } else {
                                    "Play"
                                },
                                self.anim_playing,
                                dark,
                            ))
                            .clicked()
                        {
                            self.anim_playing = !self.anim_playing;
                        }
                        if ui
                            .add(segment_button(if es { "Bucle" } else { "Loop" }, self.anim_looping, dark))
                            .clicked()
                        {
                            self.anim_looping = !self.anim_looping;
                        }
                        let max_f = self.frames.len().saturating_sub(1);
                        let mut cur = self.current_frame.min(max_f);
                        if ui.add(egui::Slider::new(&mut cur, 0..=max_f).text("Frame")).changed() {
                            self.current_frame = cur;
                            self.anim_playing = false;
                            let f = &self.frames[cur];
                            self.width = f.width;
                            self.height = f.height;
                            self.base_rgba = f.rgba.clone();
                            self.dirty_display = true;
                        }
                        ui.label(
                            egui::RichText::new(format!("{} ms", self.frames[self.current_frame].delay_ms))
                                .size(11.0)
                                .color(text_muted(dark)),
                        );
                    });
                });
        }

        // Bottom live cursor probe + 9x9 Loupe bar
        let probe_bar_h = 26.0;

        // Central image viewport
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(if dark { HL_WELL } else { LT_WELL }))
            .show_inside(ui, |ui| {
                let total_rect = ui.available_rect_before_wrap();
                let canvas_rect = Rect::from_min_max(
                    total_rect.min,
                    Pos2::new(total_rect.max.x, (total_rect.max.y - probe_bar_h).max(total_rect.min.y + 40.0)),
                );
                let resp = ui.allocate_rect(canvas_rect, Sense::click_and_drag());

                // Backdrop paint
                if let Some(solid) = self.backdrop.pure_color() {
                    ui.painter().rect_filled(canvas_rect, CornerRadius::ZERO, solid);
                } else {
                    draw_checkerboard_bg(ui.painter(), canvas_rect, dark);
                }

                let mut displayed_scale = 1.0_f32;
                if let Some(ref tex) = self.display_tex {
                    let tex_sz = tex.size_vec2();
                    let tiles = self.tiling as f32;
                    let tiled_sz = tex_sz * tiles;

                    let base_scale = if self.fit_to_view {
                        ((canvas_rect.width() - 24.0) / tiled_sz.x.max(1.0))
                            .min((canvas_rect.height() - 24.0) / tiled_sz.y.max(1.0))
                            .clamp(0.05, 16.0)
                    } else {
                        self.zoom
                    };

                    if resp.double_clicked() {
                        if self.fit_to_view {
                            self.fit_to_view = false;
                            self.zoom = 1.0;
                        } else {
                            self.fit_to_view = true;
                        }
                        self.pan = Vec2::ZERO;
                    }
                    if resp.dragged() {
                        if self.fit_to_view {
                            self.zoom = base_scale;
                            self.fit_to_view = false;
                        }
                        self.pan += resp.drag_delta();
                    }
                    if resp.hovered() {
                        let (raw_y, pinch) = ui.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));
                        let zoom_factor = if (pinch - 1.0).abs() > 0.002 {
                            Some(pinch.clamp(0.85, 1.18))
                        } else if raw_y.abs() > 0.1 {
                            Some((raw_y * 0.0020).exp().clamp(0.86, 1.16))
                        } else {
                            None
                        };
                        if let Some(factor) = zoom_factor {
                            let old_scale = base_scale;
                            let new_scale = (old_scale * factor).clamp(0.05, 32.0);
                            if (new_scale - old_scale).abs() > 1e-5 {
                                if let Some(ptr) = resp.hover_pos() {
                                    let p = ptr - canvas_rect.center();
                                    let k = new_scale / old_scale;
                                    self.pan = p - (p - self.pan) * k;
                                }
                                self.zoom = new_scale;
                                self.fit_to_view = false;
                            }
                        }
                    }

                    let active_scale = if self.fit_to_view { base_scale } else { self.zoom };
                    displayed_scale = active_scale;
                    let draw_sz = tiled_sz * active_scale;
                    // Clamp pan so image always stays partially inside the viewport
                    if !self.fit_to_view {
                        let max_px = (draw_sz.x * 0.5 + canvas_rect.width() * 0.42).max(40.0);
                        let max_py = (draw_sz.y * 0.5 + canvas_rect.height() * 0.42).max(40.0);
                        self.pan.x = self.pan.x.clamp(-max_px, max_px);
                        self.pan.y = self.pan.y.clamp(-max_py, max_py);
                    }
                    let img_rect = Rect::from_center_size(canvas_rect.center() + self.pan, draw_sz);
                    let clip_painter = ui.painter().with_clip_rect(canvas_rect);
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(tiles, tiles));
                    clip_painter.image(tex.id(), img_rect, uv, Color32::WHITE);
                    clip_painter.rect_stroke(
                        img_rect,
                        CornerRadius::ZERO,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 90)),
                        egui::StrokeKind::Outside,
                    );

                    // Hover pixel readout + 9x9 loupe overlay
                    if let Some(ptr) = resp.hover_pos() {
                        if img_rect.contains(ptr) {
                            let u = ((ptr.x - img_rect.min.x) / img_rect.width() * tiles).fract();
                            let v = ((ptr.y - img_rect.min.y) / img_rect.height() * tiles).fract();
                            let px = ((u * self.width as f32).floor() as u32).min(self.width.saturating_sub(1));
                            let py = ((v * self.height as f32).floor() as u32).min(self.height.saturating_sub(1));
                            let idx = ((py * self.width + px) as usize) * 4;
                            if idx + 4 <= self.base_rgba.len() {
                                let col = [
                                    self.base_rgba[idx],
                                    self.base_rgba[idx + 1],
                                    self.base_rgba[idx + 2],
                                    self.base_rgba[idx + 3],
                                ];
                                hovered_pixel = Some((px, py, col));
                                if ui.input(|i| i.modifiers.shift) || active_scale >= 1.0 {
                                    paint_pixel_loupe(
                                        &clip_painter,
                                        canvas_rect,
                                        self.width,
                                        self.height,
                                        &self.base_rgba,
                                        px,
                                        py,
                                        dark,
                                    );
                                }
                            }
                        }
                    }
                } else if let Some(ref err) = self.last_error {
                    ui.painter().text(
                        canvas_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        err,
                        egui::FontId::proportional(13.0),
                        HL_BAD,
                    );
                }

                // Bottom probe strip
                let probe_rect = Rect::from_min_max(Pos2::new(total_rect.min.x, canvas_rect.max.y), total_rect.max);
                ui.painter().rect_filled(
                    probe_rect,
                    CornerRadius::ZERO,
                    if dark { HL_PANEL } else { LT_PANEL },
                );
                let txt = if let Some((px, py, c)) = hovered_pixel {
                    let u = px as f32 / self.width.max(1) as f32;
                    let v = py as f32 / self.height.max(1) as f32;
                    format!(
                        "X:{px}  Y:{py}   UV:({u:.3}, {v:.3})   RGBA:({},{},{},{})   #{:02X}{:02X}{:02X}{:02X}   Zoom:{:.0}%",
                        c[0], c[1], c[2], c[3], c[0], c[1], c[2], c[3],
                        displayed_scale * 100.0
                    )
                } else {
                    format!(
                        "{} × {}   •   {}   •   {}   •   Zoom: {:.0}%   •   TSedit Image Studio",
                        self.width, self.height, self.format_badge, self.color_type_desc,
                        displayed_scale * 100.0
                    )
                };
                ui.painter().text(
                    Pos2::new(probe_rect.min.x + 10.0, probe_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    txt,
                    egui::FontId::monospace(11.0),
                    text_secondary(dark),
                );
            });

        // Convert to VTF confirmation dialog
        if self.confirm_convert_vtf_open {
            let mut open = true;
            let mut do_convert = false;
            egui::Window::new(s.convert_vtf_warn_title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(390.0)
                .show(ui.ctx(), |ui| {
                    ui.label(
                        egui::RichText::new(s.convert_vtf_warn_body)
                            .size(13.0)
                            .color(text_primary(dark)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "VTF Target: {}",
                            self.vtf_target.label(es)
                        ))
                        .size(11.5)
                        .color(HL_COOL),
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
                match self.export_or_convert_vtf() {
                    Ok(bytes) => {
                        self.pending_convert_vtf = Some((self.source_path.clone(), bytes));
                    }
                    Err(e) => {
                        self.last_error = Some(e);
                    }
                }
            }
        }
    }
}

fn draw_checkerboard_bg(painter: &egui::Painter, rect: Rect, dark: bool) {
    let c1 = if dark {
        Color32::from_rgb(26, 28, 32)
    } else {
        Color32::from_rgb(218, 222, 228)
    };
    let c2 = if dark {
        Color32::from_rgb(35, 38, 44)
    } else {
        Color32::from_rgb(238, 240, 244)
    };
    painter.rect_filled(rect, CornerRadius::ZERO, c1);
    let step = 18.0_f32;
    let cols = (rect.width() / step).ceil() as i32;
    let rows = (rect.height() / step).ceil() as i32;
    let clip = painter.with_clip_rect(rect);
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 0 {
                let x = rect.min.x + c as f32 * step;
                let y = rect.min.y + r as f32 * step;
                clip.rect_filled(
                    Rect::from_min_size(Pos2::new(x, y), Vec2::splat(step)),
                    CornerRadius::ZERO,
                    c2,
                );
            }
        }
    }
}

fn paint_pixel_loupe(
    painter: &egui::Painter,
    canvas_rect: Rect,
    w: u32,
    h: u32,
    rgba: &[u8],
    cx: u32,
    cy: u32,
    dark: bool,
) {
    let cell = 11.0_f32;
    let grid_sz = 9.0 * cell;
    let box_rect = Rect::from_min_size(
        Pos2::new(canvas_rect.min.x + 10.0, canvas_rect.max.y - grid_sz - 10.0),
        Vec2::splat(grid_sz),
    );
    painter.rect_filled(
        box_rect.expand(3.0),
        CornerRadius::same(6),
        if dark { HL_PANEL } else { LT_PANEL },
    );
    painter.rect_stroke(
        box_rect.expand(3.0),
        CornerRadius::same(6),
        Stroke::new(1.0_f32, HL_ACCENT),
        egui::StrokeKind::Inside,
    );
    for dy in -4_i32..=4 {
        for dx in -4_i32..=4 {
            let sx = cx as i32 + dx;
            let sy = cy as i32 + dy;
            let cell_r = Rect::from_min_size(
                Pos2::new(
                    box_rect.min.x + (dx + 4) as f32 * cell,
                    box_rect.min.y + (dy + 4) as f32 * cell,
                ),
                Vec2::splat(cell),
            );
            let col = if sx >= 0 && sy >= 0 && (sx as u32) < w && (sy as u32) < h {
                let idx = ((sy as u32 * w + sx as u32) as usize) * 4;
                Color32::from_rgba_unmultiplied(rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3])
            } else {
                Color32::from_rgb(20, 20, 22)
            };
            painter.rect_filled(cell_r, CornerRadius::ZERO, col);
        }
    }
    let center_r = Rect::from_min_size(
        Pos2::new(box_rect.min.x + 4.0 * cell, box_rect.min.y + 4.0 * cell),
        Vec2::splat(cell),
    );
    painter.rect_stroke(
        center_r,
        CornerRadius::ZERO,
        Stroke::new(1.5_f32, HL_ACCENT),
        egui::StrokeKind::Inside,
    );
}

fn draw_histogram(ui: &mut egui::Ui, stats: &ImageStats, log_scale: bool, dark: bool) {
    let w = ui.available_width().max(180.0);
    let h = 88.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), if dark { HL_WELL } else { LT_WELL });
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border_color(dark)),
        egui::StrokeKind::Inside,
    );

    let max_val = stats
        .hist_r
        .iter()
        .chain(stats.hist_g.iter())
        .chain(stats.hist_b.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1) as f32;

    let norm_h = |v: u32| -> f32 {
        if log_scale {
            ((v as f32 + 1.0).ln() / (max_val + 1.0).ln()).clamp(0.0, 1.0)
        } else {
            (v as f32 / max_val).clamp(0.0, 1.0)
        }
    };

    let inner = rect.shrink(4.0);
    let draw_curve = |bins: &[u32; 256], color: Color32| {
        let mut pts = Vec::with_capacity(256);
        for (i, &val) in bins.iter().enumerate() {
            let t = i as f32 / 255.0;
            let x = inner.min.x + t * inner.width();
            let y = inner.max.y - norm_h(val) * inner.height();
            pts.push(Pos2::new(x, y));
        }
        p.add(egui::Shape::line(pts, Stroke::new(1.2_f32, color)));
    };
    draw_curve(&stats.hist_luma, Color32::from_rgba_unmultiplied(210, 210, 210, 110));
    draw_curve(&stats.hist_r, Color32::from_rgba_unmultiplied(240, 82, 82, 195));
    draw_curve(&stats.hist_g, Color32::from_rgba_unmultiplied(78, 210, 110, 195));
    draw_curve(&stats.hist_b, Color32::from_rgba_unmultiplied(86, 152, 245, 195));
}

pub(crate) fn compute_image_stats(w: u32, h: u32, rgba: &[u8]) -> ImageStats {
    let total = (w as usize).saturating_mul(h as usize);
    if total == 0 || rgba.len() < total * 4 {
        return ImageStats::default();
    }

    let step = if total > 2_000_000 { total / 1_000_000 } else { 1 };
    let unique_sampled = step > 1;
    let mut unique_set: HashSet<u32> = HashSet::with_capacity(65536.min(total));
    let mut buckets: HashMap<u32, (u64, u64, u64, u64)> = HashMap::new();

    let mut min_rgba = [255u8; 4];
    let mut max_rgba = [0u8; 4];
    let mut sum = [0u64; 4];
    let mut sum_luma = 0.0_f64;
    let mut transparent = 0usize;
    let mut fully_transparent = 0usize;
    let mut semi_transparent = 0usize;
    let mut hist_r = [0u32; 256];
    let mut hist_g = [0u32; 256];
    let mut hist_b = [0u32; 256];
    let mut hist_luma = [0u32; 256];

    for (idx, px) in rgba.chunks_exact(4).enumerate() {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        for c in 0..4 {
            min_rgba[c] = min_rgba[c].min(px[c]);
            max_rgba[c] = max_rgba[c].max(px[c]);
            sum[c] += px[c] as u64;
        }
        if a < 255 {
            transparent += 1;
            if a == 0 {
                fully_transparent += 1;
            } else {
                semi_transparent += 1;
            }
        }
        let lum = (0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64).clamp(0.0, 255.0);
        sum_luma += lum;
        hist_r[r as usize] += 1;
        hist_g[g as usize] += 1;
        hist_b[b as usize] += 1;
        hist_luma[(lum as usize).min(255)] += 1;

        if idx % step == 0 {
            let key = u32::from_le_bytes([r, g, b, a]);
            unique_set.insert(key);
            if a > 16 {
                // Quantize into 5-bit/channel clusters for dominant palette
                let qr = (r >> 3) as u32;
                let qg = (g >> 3) as u32;
                let qb = (b >> 3) as u32;
                let qk = (qr << 10) | (qg << 5) | qb;
                let ent = buckets.entry(qk).or_insert((0, 0, 0, 0));
                ent.0 += r as u64;
                ent.1 += g as u64;
                ent.2 += b as u64;
                ent.3 += 1;
            }
        }
    }

    let mut entropy = 0.0_f64;
    let tf = total as f64;
    for &cnt in &hist_luma {
        if cnt > 0 {
            let p = cnt as f64 / tf;
            entropy -= p * p.log2();
        }
    }

    let sampled_total = buckets.values().map(|v| v.3).sum::<u64>().max(1) as f32;
    let mut ranked: Vec<_> = buckets.into_values().collect();
    ranked.sort_by(|a, b| b.3.cmp(&a.3));
    let palette = ranked
        .into_iter()
        .take(8)
        .map(|(sr, sg, sb, cnt)| {
            let c = Color32::from_rgb(
                (sr / cnt).min(255) as u8,
                (sg / cnt).min(255) as u8,
                (sb / cnt).min(255) as u8,
            );
            (c, (cnt as f32 / sampled_total) * 100.0)
        })
        .collect();

    ImageStats {
        unique_colors: unique_set.len(),
        unique_sampled,
        transparent_pixels: transparent,
        fully_transparent_pixels: fully_transparent,
        semi_transparent_pixels: semi_transparent,
        percent_transparent: (transparent as f32 / total as f32) * 100.0,
        min_rgba,
        max_rgba,
        mean_rgba: [
            (sum[0] as f64 / tf) as f32,
            (sum[1] as f64 / tf) as f32,
            (sum[2] as f64 / tf) as f32,
            (sum[3] as f64 / tf) as f32,
        ],
        mean_luma: (sum_luma / tf) as f32,
        entropy_bits: entropy as f32,
        hist_r,
        hist_g,
        hist_b,
        hist_luma,
        palette,
    }
}

fn apply_alpha_bleed(w: u32, h: u32, rgba: &mut [u8]) {
    let wi = w as i32;
    let hi = h as i32;
    let src = rgba.to_vec();
    for y in 0..hi {
        for x in 0..wi {
            let idx = ((y * wi + x) as usize) * 4;
            if src[idx + 3] > 0 {
                continue;
            }
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            let mut cnt = 0u32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < wi && ny < hi {
                        let nidx = ((ny * wi + nx) as usize) * 4;
                        if src[nidx + 3] > 16 {
                            sr += src[nidx] as u32;
                            sg += src[nidx + 1] as u32;
                            sb += src[nidx + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
            }
            if cnt > 0 {
                rgba[idx] = (sr / cnt) as u8;
                rgba[idx + 1] = (sg / cnt) as u8;
                rgba[idx + 2] = (sb / cnt) as u8;
            }
        }
    }
}

fn aspect_gcd(w: u32, h: u32) -> (u32, u32) {
    fn gcd(mut a: u32, mut b: u32) -> u32 {
        while b != 0 {
            let t = b;
            b = a % b;
            a = t;
        }
        a.max(1)
    }
    let g = gcd(w, h);
    (w / g, h / g)
}

fn detect_format_badge(bytes: &[u8], ext: &str) -> String {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "PNG".into()
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "JPEG".into()
    } else if bytes.starts_with(b"GIF8") {
        "GIF".into()
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "WebP".into()
    } else if bytes.starts_with(b"qoif") {
        "QOI".into()
    } else if bytes.starts_with(b"BM") {
        "BMP".into()
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        "TIFF".into()
    } else if ext.is_empty() {
        "IMAGE".into()
    } else {
        ext.to_ascii_uppercase()
    }
}

pub(crate) fn extract_image_metadata(bytes: &[u8], _ext: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let reader = exif::Reader::new();
    if let Ok(ex) = reader.read_from_container(&mut Cursor::new(bytes)) {
        for f in ex.fields().take(28) {
            let k = f.tag.to_string();
            let v = f.display_value().with_unit(&ex).to_string();
            if !v.trim().is_empty() {
                out.push((k, v));
            }
        }
    }

    // PNG chunks (pHYs, sRGB, gAMA, tEXt/iCCP)
    if bytes.len() > 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut pos = 8usize;
        while pos + 12 <= bytes.len() {
            let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
            let ctype = &bytes[pos + 4..pos + 8];
            let data_start = pos + 8;
            let Some(data_end) = data_start.checked_add(len) else { break };
            if data_end + 4 > bytes.len() {
                break;
            }
            let data = &bytes[data_start..data_end];
            if ctype == b"pHYs" && data.len() == 9 {
                let x_ppu = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let y_ppu = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                if data[8] == 1 {
                    let dpi_x = (x_ppu as f32 / 39.3701).round() as u32;
                    let dpi_y = (y_ppu as f32 / 39.3701).round() as u32;
                    out.push(("PNG DPI".into(), format!("{dpi_x} × {dpi_y}")));
                }
            } else if ctype == b"sRGB" && !data.is_empty() {
                out.push(("PNG sRGB Intent".into(), format!("{}", data[0])));
            } else if ctype == b"iCCP" {
                if let Some(nul) = data.iter().position(|&b| b == 0) {
                    out.push(("ICC Profile".into(), String::from_utf8_lossy(&data[..nul]).to_string()));
                }
            } else if ctype == b"tEXt" {
                if let Some(nul) = data.iter().position(|&b| b == 0) {
                    let key = String::from_utf8_lossy(&data[..nul]).to_string();
                    let val = String::from_utf8_lossy(&data[nul + 1..]).to_string();
                    out.push((format!("PNG:{key}"), val));
                }
            } else if ctype == b"IEND" {
                break;
            }
            pos = data_end + 4;
            if out.len() >= 36 {
                break;
            }
        }
    }
    out
}

fn extract_largest_embedded_jpeg(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut best: Option<(u32, u32, Vec<u8>)> = None;
    let mut best_area = 0usize;
    let mut i = 0usize;
    while i + 4 < bytes.len() {
        if bytes[i] == 0xFF && bytes[i + 1] == 0xD8 && bytes[i + 2] == 0xFF {
            let start = i;
            if let Some(rel_end) = bytes[start + 2..].windows(2).position(|w| w == [0xFF, 0xD9]) {
                let end = start + 2 + rel_end + 2;
                if let Ok(img) = image::load_from_memory_with_format(&bytes[start..end], image::ImageFormat::Jpeg) {
                    let area = img.width() as usize * img.height() as usize;
                    if area > best_area {
                        let rgba = img.to_rgba8();
                        best_area = area;
                        best = Some((rgba.width(), rgba.height(), rgba.into_raw()));
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    best
}

pub(crate) fn guess_raw_buffer_dimensions(len: usize) -> (RawPixelLayout, u32, u32) {
    if len == 0 {
        return (RawPixelLayout::Rgba8, 1, 1);
    }
    for (layout, bpp) in [
        (RawPixelLayout::Rgba8, 4usize),
        (RawPixelLayout::Rgb8, 3usize),
        (RawPixelLayout::Gray16Le, 2usize),
        (RawPixelLayout::Gray8, 1usize),
    ] {
        if len % bpp == 0 {
            let px = len / bpp;
            let root = (px as f64).sqrt().round() as usize;
            if root > 0 && root * root == px {
                return (layout, root as u32, root as u32);
            }
        }
    }
    if len % 4 == 0 {
        let px = len / 4;
        for w in [2048usize, 1024, 512, 256, 128, 64] {
            if px >= w && px % w == 0 {
                return (RawPixelLayout::Rgba8, w as u32, (px / w) as u32);
            }
        }
    }
    let w = (len as f64).sqrt().ceil().max(1.0) as u32;
    let h = ((len as f32) / w as f32).ceil().max(1.0) as u32;
    (RawPixelLayout::Gray8, w, h)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_stats_and_raw_guess_compute_accurately() {
        // 2x2 image: 2 red opaque pixels, 1 green semi-transparent, 1 fully transparent black
        let rgba = vec![
            255, 0, 0, 255,
            255, 0, 0, 255,
            0, 255, 0, 128,
            0, 0, 0, 0,
        ];
        let st = compute_image_stats(2, 2, &rgba);
        assert_eq!(st.unique_colors, 3);
        assert_eq!(st.transparent_pixels, 2);
        assert_eq!(st.fully_transparent_pixels, 1);
        assert_eq!(st.semi_transparent_pixels, 1);
        assert!((st.percent_transparent - 50.0).abs() < 0.01);
        assert!(!st.palette.is_empty());

        assert_eq!(guess_raw_buffer_dimensions(512 * 512 * 4), (RawPixelLayout::Rgba8, 512, 512));
        assert_eq!(guess_raw_buffer_dimensions(256 * 256 * 2), (RawPixelLayout::Gray16Le, 256, 256));
    }
}
