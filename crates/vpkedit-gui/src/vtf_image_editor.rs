use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use eframe::egui::Color32;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    Move,
    Brush,
    Eraser,
    Rect,
    Bucket,
    Eyedropper,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    HardLight,
    Darken,
    Lighten,
    Difference,
    Add,
}

impl BlendMode {
    pub fn all() -> &'static [BlendMode] {
        &[
            BlendMode::Normal,
            BlendMode::Multiply,
            BlendMode::Screen,
            BlendMode::Overlay,
            BlendMode::SoftLight,
            BlendMode::HardLight,
            BlendMode::Darken,
            BlendMode::Lighten,
            BlendMode::Difference,
            BlendMode::Add,
        ]
    }

    pub fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (BlendMode::Normal, _) => "Normal",
            (BlendMode::Multiply, true) => "Multiplicar",
            (BlendMode::Multiply, false) => "Multiply",
            (BlendMode::Screen, true) => "Trama",
            (BlendMode::Screen, false) => "Screen",
            (BlendMode::Overlay, true) => "Superponer",
            (BlendMode::Overlay, false) => "Overlay",
            (BlendMode::SoftLight, true) => "Luz suave",
            (BlendMode::SoftLight, false) => "Soft Light",
            (BlendMode::HardLight, true) => "Luz fuerte",
            (BlendMode::HardLight, false) => "Hard Light",
            (BlendMode::Darken, true) => "Oscurecer",
            (BlendMode::Darken, false) => "Darken",
            (BlendMode::Lighten, true) => "Aclarar",
            (BlendMode::Lighten, false) => "Lighten",
            (BlendMode::Difference, true) => "Diferencia",
            (BlendMode::Difference, false) => "Difference",
            (BlendMode::Add, true) => "Añadir",
            (BlendMode::Add, false) => "Add",
        }
    }
}

#[derive(Clone)]
pub struct TextLayerData {
    pub text: String,
    pub font_path: Option<PathBuf>,
    pub font_name: String,
    pub size_px: f32,
    pub pos_xy: [f32; 2],
    pub color: Color32,
    pub outline: bool,
    pub outline_color: Color32,
    pub outline_px: i32,
    pub shadow: bool,
    pub shadow_color: Color32,
    pub shadow_offset: [i32; 2],
    /// Free-transform rotation in degrees (clockwise on canvas), toggled via Ctrl+T
    pub angle_deg: f32,
    /// `[min_x, min_y, width, height]` in image pixel coordinates
    pub bounds: [f32; 4],
}

#[derive(Clone)]
pub enum LayerKind {
    Raster,
    Text(TextLayerData),
}

#[derive(Clone)]
pub struct EditorLayer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub rgba: Vec<u8>,
    pub kind: LayerKind,
    /// Non-destructive drag translation offset (in canvas pixels) for Raster layers
    pub raster_offset: [f32; 2],
    /// Uncropped pixel buffer snapshot taken when dragging a Raster layer so edges never crop/disappear
    pub raster_origin: Option<Vec<u8>>,
}

impl EditorLayer {
    pub fn is_text(&self) -> bool {
        matches!(self.kind, LayerKind::Text(_))
    }

    pub fn text_data(&self) -> Option<&TextLayerData> {
        match &self.kind {
            LayerKind::Text(t) => Some(t),
            LayerKind::Raster => None,
        }
    }

    pub fn bake_raster_transform(&mut self) {
        self.raster_origin = None;
        self.raster_offset = [0.0, 0.0];
    }
}

#[derive(Clone)]
pub struct SystemFontEntry {
    pub display_name: String,
    pub path: PathBuf,
}

static SYSTEM_FONT_CATALOG: OnceLock<Vec<SystemFontEntry>> = OnceLock::new();

pub fn system_fonts_catalog() -> &'static [SystemFontEntry] {
    SYSTEM_FONT_CATALOG.get_or_init(scan_installed_pc_fonts)
}

pub fn default_arial_font_index() -> usize {
    let fonts = system_fonts_catalog();
    fonts
        .iter()
        .position(|f| f.display_name.eq_ignore_ascii_case("arial"))
        .or_else(|| {
            fonts.iter().position(|f| {
                f.path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("arial"))
                    .unwrap_or(false)
            })
        })
        .or_else(|| fonts.iter().position(|f| f.display_name.to_ascii_lowercase().starts_with("arial")))
        .unwrap_or(0)
}

fn collect_font_files_recursive(dir: &PathBuf, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_font_files_recursive(&p, depth - 1, out);
        } else {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "ttf" | "otf") {
                out.push(p);
            }
        }
    }
}

fn scan_installed_pc_fonts() -> Vec<SystemFontEntry> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(win_dir) = std::env::var("WINDIR") {
            dirs.push(PathBuf::from(win_dir).join("Fonts"));
        } else {
            dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        }
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local_app).join(r"Microsoft\Windows\Fonts"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        dirs.push(PathBuf::from("/usr/share/fonts"));
        dirs.push(PathBuf::from("/usr/local/share/fonts"));
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            dirs.push(h.join(".local/share/fonts"));
            dirs.push(h.join(".fonts"));
        }
    }

    let mut font_paths = Vec::new();
    for dir in dirs {
        collect_font_files_recursive(&dir, 4, &mut font_paths);
    }

    let mut seen: HashMap<String, SystemFontEntry> = HashMap::new();
    for p in font_paths {
        let display_name = read_ttf_display_name(&p).unwrap_or_else(|| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Font")
                .to_string()
        });
        let key = display_name.to_ascii_lowercase();
        seen.entry(key).or_insert(SystemFontEntry {
            display_name,
            path: p,
        });
    }
    let mut out: Vec<SystemFontEntry> = seen.into_values().collect();
    out.sort_by(|a, b| a.display_name.to_ascii_lowercase().cmp(&b.display_name.to_ascii_lowercase()));
    out
}

fn read_ttf_display_name(path: &PathBuf) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let face = ttf_parser::Face::parse(&bytes, 0).ok()?;
    let mut family = None;
    for rec in face.names() {
        if rec.name_id == ttf_parser::name_id::FULL_NAME && rec.is_unicode() {
            if let Some(s) = rec.to_string() {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
        }
        if family.is_none() && rec.name_id == ttf_parser::name_id::FAMILY && rec.is_unicode() {
            if let Some(s) = rec.to_string() {
                if !s.trim().is_empty() {
                    family = Some(s.trim().to_string());
                }
            }
        }
    }
    family
}

pub struct ImageDocument {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<EditorLayer>,
    pub active_layer: usize,
    undo_stack: Vec<(u32, u32, Vec<EditorLayer>, usize)>,
    redo_stack: Vec<(u32, u32, Vec<EditorLayer>, usize)>,
    font_cache: HashMap<PathBuf, Arc<FontArc>>,
}

impl ImageDocument {
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>, base_name: &str) -> Self {
        let expected = (width as usize) * (height as usize) * 4;
        let mut buf = rgba;
        buf.resize(expected, 0);
        Self {
            width: width.max(1),
            height: height.max(1),
            layers: vec![EditorLayer {
                name: base_name.to_string(),
                visible: true,
                locked: false,
                opacity: 1.0,
                blend: BlendMode::Normal,
                rgba: buf,
                kind: LayerKind::Raster,
                raster_offset: [0.0, 0.0],
                raster_origin: None,
            }],
            active_layer: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            font_cache: HashMap::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn move_layer_to(&mut self, from: usize, to: usize) -> bool {
        if from >= self.layers.len() || to >= self.layers.len() || from == to {
            return false;
        }
        self.push_history();
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        self.active_layer = to;
        true
    }

    pub fn push_history(&mut self) {
        if self.undo_stack.len() >= 28 {
            self.undo_stack.remove(0);
        }
        self.undo_stack
            .push((self.width, self.height, self.layers.clone(), self.active_layer));
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some((w, h, layers, act)) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack
            .push((self.width, self.height, self.layers.clone(), self.active_layer));
        self.width = w;
        self.height = h;
        self.layers = layers;
        self.active_layer = act.min(self.layers.len().saturating_sub(1));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((w, h, layers, act)) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack
            .push((self.width, self.height, self.layers.clone(), self.active_layer));
        self.width = w;
        self.height = h;
        self.layers = layers;
        self.active_layer = act.min(self.layers.len().saturating_sub(1));
        true
    }

    pub fn add_empty_layer(&mut self, name: String) {
        self.push_history();
        let len = (self.width as usize) * (self.height as usize) * 4;
        self.layers.push(EditorLayer {
            name,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend: BlendMode::Normal,
            rgba: vec![0u8; len],
            kind: LayerKind::Raster,
            raster_offset: [0.0, 0.0],
            raster_origin: None,
        });
        self.active_layer = self.layers.len() - 1;
    }

    pub fn duplicate_active_layer(&mut self, suffix: &str) {
        if self.layers.is_empty() {
            return;
        }
        self.push_history();
        let mut copy = self.layers[self.active_layer].clone();
        copy.name = format!("{} {suffix}", copy.name);
        let idx = (self.active_layer + 1).min(self.layers.len());
        self.layers.insert(idx, copy);
        self.active_layer = idx;
    }

    pub fn delete_active_layer(&mut self) {
        if self.layers.len() <= 1 {
            return;
        }
        self.push_history();
        self.layers.remove(self.active_layer);
        if self.active_layer >= self.layers.len() {
            self.active_layer = self.layers.len() - 1;
        }
    }

    pub fn merge_active_down(&mut self) {
        if self.active_layer == 0 || self.active_layer >= self.layers.len() {
            return;
        }
        self.push_history();
        let top = self.layers.remove(self.active_layer);
        let base_idx = self.active_layer - 1;
        if top.visible && top.opacity > 0.0 {
            composite_layer_over(&mut self.layers[base_idx].rgba, &top);
        }
        self.layers[base_idx].kind = LayerKind::Raster;
        self.active_layer = base_idx;
    }

    pub fn rasterize_active_layer(&mut self) {
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            if layer.is_text() {
                self.push_history();
                if let Some(l) = self.layers.get_mut(self.active_layer) {
                    l.kind = LayerKind::Raster;
                }
            }
        }
    }

    pub fn active_layer_locked(&self) -> bool {
        self.layers.get(self.active_layer).map(|l| l.locked).unwrap_or(false)
    }

    pub fn hit_test_text_layer(&self, px: f32, py: f32) -> Option<usize> {
        for idx in (0..self.layers.len()).rev() {
            let l = &self.layers[idx];
            if !l.visible || l.locked {
                continue;
            }
            if let LayerKind::Text(ref t) = l.kind {
                let [bx, by, bw, bh] = t.bounds;
                if px >= bx - 6.0 && px <= bx + bw + 6.0 && py >= by - 6.0 && py <= by + bh + 6.0 {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Computes the visual center `[cx, cy]` of a layer in canvas pixel coordinates.
    pub fn layer_center_px(&self, layer_idx: usize) -> Option<[f32; 2]> {
        let layer = self.layers.get(layer_idx)?;
        match layer.kind {
            LayerKind::Text(ref td) => Some([
                td.bounds[0] + td.bounds[2] * 0.5,
                td.bounds[1] + td.bounds[3] * 0.5,
            ]),
            LayerKind::Raster => {
                let w = self.width as usize;
                let h = self.height as usize;
                let mut min_x = usize::MAX;
                let mut min_y = usize::MAX;
                let mut max_x = 0usize;
                let mut max_y = 0usize;
                let mut any = false;
                for y in 0..h {
                    let row = y * w * 4;
                    for x in 0..w {
                        if layer.rgba[row + x * 4 + 3] > 6 {
                            min_x = min_x.min(x);
                            max_x = max_x.max(x);
                            min_y = min_y.min(y);
                            max_y = max_y.max(y);
                            any = true;
                        }
                    }
                }
                if any {
                    Some([
                        (min_x as f32 + max_x as f32 + 1.0) * 0.5,
                        (min_y as f32 + max_y as f32 + 1.0) * 0.5,
                    ])
                } else {
                    Some([
                        self.width as f32 * 0.5 + layer.raster_offset[0],
                        self.height as f32 * 0.5 + layer.raster_offset[1],
                    ])
                }
            }
        }
    }

    pub fn move_layer_center_to(&mut self, layer_idx: usize, target_cx: f32, target_cy: f32) -> bool {
        let Some(cur) = self.layer_center_px(layer_idx) else {
            return false;
        };
        let dx = target_cx - cur[0];
        let dy = target_cy - cur[1];
        if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
            return false;
        }
        self.move_layer_by(layer_idx, dx, dy)
    }

    pub fn center_active_layer(&mut self) -> bool {
        if self.active_layer >= self.layers.len() || self.active_layer_locked() {
            return false;
        }
        let target_cx = self.width as f32 * 0.5;
        let target_cy = self.height as f32 * 0.5;
        let Some(cur) = self.layer_center_px(self.active_layer) else {
            return false;
        };
        if (target_cx - cur[0]).abs() < 0.25 && (target_cy - cur[1]).abs() < 0.25 {
            return false;
        }
        self.push_history();
        self.move_layer_center_to(self.active_layer, target_cx, target_cy)
    }

    pub fn move_layer_by(&mut self, layer_idx: usize, dx: f32, dy: f32) -> bool {
        let Some(layer) = self.layers.get(layer_idx) else {
            return false;
        };
        if layer.locked {
            return false;
        }
        match layer.kind {
            LayerKind::Text(_) => {
                if let Some(LayerKind::Text(ref mut td)) = self.layers.get_mut(layer_idx).map(|l| &mut l.kind) {
                    td.pos_xy[0] += dx;
                    td.pos_xy[1] += dy;
                }
                self.rerender_text_layer(layer_idx)
            }
            LayerKind::Raster => {
                let w = self.width as i32;
                let h = self.height as i32;
                let layer = &mut self.layers[layer_idx];
                if layer.raster_origin.is_none() {
                    layer.raster_origin = Some(layer.rgba.clone());
                }
                let prev_ix = layer.raster_offset[0].round() as i32;
                let prev_iy = layer.raster_offset[1].round() as i32;
                layer.raster_offset[0] += dx;
                layer.raster_offset[1] += dy;
                let ix = layer.raster_offset[0].round() as i32;
                let iy = layer.raster_offset[1].round() as i32;
                if ix == prev_ix && iy == prev_iy {
                    return false;
                }
                let Some(ref origin) = layer.raster_origin else {
                    return false;
                };
                let mut dst = vec![0u8; origin.len()];
                for y in 0..h {
                    let sy = y - iy;
                    if sy < 0 || sy >= h {
                        continue;
                    }
                    for x in 0..w {
                        let sx = x - ix;
                        if sx < 0 || sx >= w {
                            continue;
                        }
                        let si = ((sy as usize) * (w as usize) + (sx as usize)) * 4;
                        let di = ((y as usize) * (w as usize) + (x as usize)) * 4;
                        dst[di..di + 4].copy_from_slice(&origin[si..si + 4]);
                    }
                }
                layer.rgba = dst;
                true
            }
        }
    }

    pub fn flatten(&self) -> Vec<u8> {
        let len = (self.width as usize) * (self.height as usize) * 4;
        let mut out = vec![0u8; len];
        for layer in &self.layers {
            if !layer.visible || layer.opacity <= 0.001 {
                continue;
            }
            composite_layer_over(&mut out, layer);
        }
        out
    }

    /// Soft-edged circular brush dab with radial hardness falloff and smooth opacity blending.
    pub fn paint_brush_segment(
        &mut self,
        p0: [f32; 2],
        p1: [f32; 2],
        radius: f32,
        hardness: f32,
        opacity: f32,
        color: Color32,
        erase: bool,
    ) {
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.locked {
            return;
        }
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        layer.bake_raster_transform();
        let w = self.width as i32;
        let h = self.height as i32;
        let r = radius.max(0.5);
        let step = (r * 0.30).clamp(0.5, 6.0);
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        let dist = (dx * dx + dy * dy).sqrt();
        let steps = (dist / step).ceil().max(1.0) as usize;
        let hard = hardness.clamp(0.0, 0.99);
        let base_op = opacity.clamp(0.0, 1.0);
        let cr = color.r() as f32 / 255.0;
        let cg = color.g() as f32 / 255.0;
        let cb = color.b() as f32 / 255.0;

        for s in 0..=steps {
            let t = if steps == 0 { 1.0 } else { s as f32 / steps as f32 };
            let cx = p0[0] + dx * t;
            let cy = p0[1] + dy * t;
            let min_x = (cx - r - 1.0).floor().max(0.0) as i32;
            let max_x = (cx + r + 1.0).ceil().min((w - 1) as f32) as i32;
            let min_y = (cy - r - 1.0).floor().max(0.0) as i32;
            let max_y = (cy + r + 1.0).ceil().min((h - 1) as f32) as i32;

            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let pd = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / r;
                    if pd >= 1.0 {
                        continue;
                    }
                    let falloff = if pd <= hard {
                        1.0
                    } else {
                        let u = ((pd - hard) / (1.0 - hard)).clamp(0.0, 1.0);
                        1.0 - u * u * (3.0 - 2.0 * u)
                    };
                    let strength = (falloff * base_op).clamp(0.0, 1.0);
                    let i = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
                    if erase {
                        let cur_a = layer.rgba[i + 3] as f32 / 255.0;
                        let new_a = (cur_a * (1.0 - strength)).clamp(0.0, 1.0);
                        layer.rgba[i + 3] = (new_a * 255.0).round() as u8;
                    } else {
                        blend_pixel_src_over(&mut layer.rgba[i..i + 4], cr, cg, cb, strength);
                    }
                }
            }
        }
    }

    pub fn draw_rectangle(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        color: Color32,
        filled: bool,
        stroke_px: f32,
        corner_radius: f32,
        opacity: f32,
    ) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let min_x = x0.min(x1);
        let max_x = x0.max(x1).max(min_x + 1.0);
        let min_y = y0.min(y1);
        let max_y = y0.max(y1).max(min_y + 1.0);
        let half_w = (max_x - min_x) * 0.5;
        let half_h = (max_y - min_y) * 0.5;
        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        let rad = corner_radius.clamp(0.0, half_w.min(half_h));
        let thick = stroke_px.max(1.0);
        let op = opacity.clamp(0.0, 1.0);
        let cr = color.r() as f32 / 255.0;
        let cg = color.g() as f32 / 255.0;
        let cb = color.b() as f32 / 255.0;

        let bx0 = (min_x - 2.0).floor().max(0.0) as i32;
        let bx1 = (max_x + 2.0).ceil().min(((self.width as i32) - 1) as f32) as i32;
        let by0 = (min_y - 2.0).floor().max(0.0) as i32;
        let by1 = (max_y + 2.0).ceil().min(((self.height as i32) - 1) as f32) as i32;

        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let px = (x as f32 + 0.5 - cx).abs() - (half_w - rad);
                let py = (y as f32 + 0.5 - cy).abs() - (half_h - rad);
                let out_d = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
                let cov = if filled {
                    (0.5 - out_d).clamp(0.0, 1.0)
                } else {
                    let ring = (thick * 0.5) - (out_d + thick * 0.5).abs();
                    (ring + 0.5).clamp(0.0, 1.0)
                };
                if cov > 0.001 {
                    let i = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
                    blend_pixel_src_over(&mut layer.rgba[i..i + 4], cr, cg, cb, cov * op);
                }
            }
        }
    }

    pub fn flood_fill(&mut self, start_x: i32, start_y: i32, fill: Color32, tolerance: u8) {
        if self.active_layer_locked() {
            return;
        }
        let w = self.width as i32;
        let h = self.height as i32;
        if start_x < 0 || start_y < 0 || start_x >= w || start_y >= h {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let si = ((start_y as usize) * (self.width as usize) + (start_x as usize)) * 4;
        let seed = [layer.rgba[si], layer.rgba[si + 1], layer.rgba[si + 2], layer.rgba[si + 3]];
        let tol = tolerance as i32;
        let mut visited = vec![false; (self.width as usize) * (self.height as usize)];
        let mut stack = vec![(start_x, start_y)];
        let fr = fill.r();
        let fg = fill.g();
        let fb = fill.b();
        let fa = fill.a();

        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            if visited[idx] {
                continue;
            }
            let pi = idx * 4;
            let dr = (layer.rgba[pi] as i32 - seed[0] as i32).abs();
            let dg = (layer.rgba[pi + 1] as i32 - seed[1] as i32).abs();
            let db = (layer.rgba[pi + 2] as i32 - seed[2] as i32).abs();
            let da = (layer.rgba[pi + 3] as i32 - seed[3] as i32).abs();
            if dr.max(dg).max(db).max(da) > tol {
                continue;
            }
            visited[idx] = true;
            layer.rgba[pi] = fr;
            layer.rgba[pi + 1] = fg;
            layer.rgba[pi + 2] = fb;
            layer.rgba[pi + 3] = fa;
            stack.push((x + 1, y));
            stack.push((x - 1, y));
            stack.push((x, y + 1));
            stack.push((x, y - 1));
        }
    }

    pub fn sample_pixel(&self, x: i32, y: i32) -> Option<Color32> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let flat = self.flatten();
        let i = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some(Color32::from_rgba_unmultiplied(flat[i], flat[i + 1], flat[i + 2], flat[i + 3]))
    }

    fn load_font(&mut self, font_path: Option<&PathBuf>) -> Option<Arc<FontArc>> {
        if let Some(p) = font_path {
            if let Some(f) = self.font_cache.get(p) {
                return Some(f.clone());
            }
            if let Ok(bytes) = std::fs::read(p) {
                if let Ok(arc) = FontArc::try_from_vec(bytes) {
                    let shared = Arc::new(arc);
                    self.font_cache.insert(p.clone(), shared.clone());
                    return Some(shared);
                }
            }
        }
        for entry in system_fonts_catalog() {
            let low = entry.display_name.to_ascii_lowercase();
            if low.contains("arial") || low.contains("segoe ui") || low.contains("consolas") {
                if let Ok(bytes) = std::fs::read(&entry.path) {
                    if let Ok(arc) = FontArc::try_from_vec(bytes) {
                        return Some(Arc::new(arc));
                    }
                }
            }
        }
        if let Some(first) = system_fonts_catalog().first() {
            if let Ok(bytes) = std::fs::read(&first.path) {
                if let Ok(arc) = FontArc::try_from_vec(bytes) {
                    return Some(Arc::new(arc));
                }
            }
        }
        None
    }

    /// Adds a non-destructive editable Text layer (`T`) that can be moved & resized with mouse handles.
    pub fn add_text_layer(&mut self, data: TextLayerData) -> usize {
        self.push_history();
        let len = (self.width as usize) * (self.height as usize) * 4;
        let label = if data.text.trim().is_empty() {
            "Texto".to_string()
        } else {
            data.text.chars().take(18).collect::<String>()
        };
        self.layers.push(EditorLayer {
            name: label,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend: BlendMode::Normal,
            rgba: vec![0u8; len],
            kind: LayerKind::Text(data),
            raster_offset: [0.0, 0.0],
            raster_origin: None,
        });
        let idx = self.layers.len() - 1;
        self.active_layer = idx;
        self.rerender_text_layer(idx);
        idx
    }

    /// Re-rasterizes a `LayerKind::Text` layer crisply at its current `size_px`, `pos_xy`, `font_path`, and `color`.
    pub fn rerender_text_layer(&mut self, layer_idx: usize) -> bool {
        let Some(layer) = self.layers.get(layer_idx) else {
            return false;
        };
        let LayerKind::Text(ref td) = layer.kind else {
            return false;
        };
        let td = td.clone();
        let font = self.load_font(td.font_path.as_ref());
        let w = self.width as usize;
        let h = self.height as usize;
        let mut new_rgba = vec![0u8; w * h * 4];
        let size = td.size_px.clamp(6.0, 512.0);
        let pad = if td.outline { td.outline_px.clamp(1, 10) as f32 } else { 0.0 };

        let mut min_bx = f32::MAX;
        let mut min_by = f32::MAX;
        let mut max_bx = f32::MIN;
        let mut max_by = f32::MIN;

        if let Some(font) = font {
            let mut glyph_mask = vec![0.0f32; w * h];
            let scale = PxScale::from(size);
            let scaled = font.as_scaled(scale);
            let line_step = (scaled.height() + scaled.line_gap()).max(size * 1.05);

            for (li, line) in td.text.lines().enumerate() {
                let mut caret_x = td.pos_xy[0];
                let baseline_y = td.pos_xy[1] + scaled.ascent() + li as f32 * line_step;
                let mut prev_id = None;
                for ch in line.chars() {
                    let gid = scaled.glyph_id(ch);
                    if let Some(prev) = prev_id {
                        caret_x += scaled.kern(prev, gid);
                    }
                    let qg = gid.with_scale_and_position(scale, ab_glyph::point(caret_x, baseline_y));
                    if let Some(outlined) = font.outline_glyph(qg) {
                        let bounds = outlined.px_bounds();
                        min_bx = min_bx.min(bounds.min.x);
                        min_by = min_by.min(bounds.min.y);
                        max_bx = max_bx.max(bounds.max.x);
                        max_by = max_by.max(bounds.max.y);
                        let bx = bounds.min.x.floor() as i32;
                        let by = bounds.min.y.floor() as i32;
                        outlined.draw(|gx, gy, cov| {
                            let px = bx + gx as i32;
                            let py = by + gy as i32;
                            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                                let idx = (py as usize) * w + (px as usize);
                                glyph_mask[idx] = glyph_mask[idx].max(cov);
                            }
                        });
                    }
                    caret_x += scaled.h_advance(gid);
                    prev_id = Some(gid);
                }
            }

            if td.shadow {
                let ox = td.shadow_offset[0].clamp(-32, 32);
                let oy = td.shadow_offset[1].clamp(-32, 32);
                let sr = td.shadow_color.r() as f32 / 255.0;
                let sg = td.shadow_color.g() as f32 / 255.0;
                let sb = td.shadow_color.b() as f32 / 255.0;
                let sa = (td.shadow_color.a() as f32 / 255.0) * 0.82;
                let ry0 = (min_by.floor() as i32).max(0).min(h as i32);
                let ry1 = (max_by.ceil() as i32).min((h as i32) - 1).max(-1);
                let rx0 = (min_bx.floor() as i32).max(0).min(w as i32);
                let rx1 = (max_bx.ceil() as i32).min((w as i32) - 1).max(-1);
                for y in ry0..=ry1 {
                    for x in rx0..=rx1 {
                        let m = glyph_mask[(y as usize) * w + (x as usize)];
                        if m > 0.002 {
                            let dx = x + ox;
                            let dy = y + oy;
                            if dx >= 0 && dy >= 0 && (dx as usize) < w && (dy as usize) < h {
                                let di = ((dy as usize) * w + (dx as usize)) * 4;
                                blend_pixel_src_over(&mut new_rgba[di..di + 4], sr, sg, sb, m * sa);
                            }
                        }
                    }
                }
            }

            if td.outline && td.outline_px > 0 {
                let r = td.outline_px.clamp(1, 10);
                let ocr = td.outline_color.r() as f32 / 255.0;
                let ocg = td.outline_color.g() as f32 / 255.0;
                let ocb = td.outline_color.b() as f32 / 255.0;
                let oca = td.outline_color.a() as f32 / 255.0;
                let mut out_mask = vec![0.0f32; w * h];
                let ry0 = ((min_by - r as f32).floor().max(0.0) as i32).min(h as i32);
                let ry1 = ((max_by + r as f32).ceil().min((h as i32 - 1) as f32) as i32).max(-1);
                let rx0 = ((min_bx - r as f32).floor().max(0.0) as i32).min(w as i32);
                let rx1 = ((max_bx + r as f32).ceil().min((w as i32 - 1) as f32) as i32).max(-1);
                for y in ry0..=ry1 {
                    for x in rx0..=rx1 {
                        let mut m = 0.0f32;
                        for dy in -r..=r {
                            for dx in -r..=r {
                                if dx * dx + dy * dy <= r * r {
                                    let nx = x + dx;
                                    let ny = y + dy;
                                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                                        m = m.max(glyph_mask[(ny as usize) * w + (nx as usize)]);
                                    }
                                }
                            }
                        }
                        out_mask[(y as usize) * w + (x as usize)] = m;
                    }
                }
                for idx in 0..w * h {
                    let a = out_mask[idx] * oca;
                    if a > 0.002 {
                        blend_pixel_src_over(&mut new_rgba[idx * 4..idx * 4 + 4], ocr, ocg, ocb, a);
                    }
                }
            }

            let cr = td.color.r() as f32 / 255.0;
            let cg = td.color.g() as f32 / 255.0;
            let cb = td.color.b() as f32 / 255.0;
            let ca = td.color.a() as f32 / 255.0;
            for idx in 0..w * h {
                let a = glyph_mask[idx] * ca;
                if a > 0.002 {
                    blend_pixel_src_over(&mut new_rgba[idx * 4..idx * 4 + 4], cr, cg, cb, a);
                }
            }
        }

        let bounds = if min_bx < max_bx && min_by < max_by {
            [
                min_bx - pad,
                min_by - pad,
                (max_bx - min_bx + pad * 2.0).max(16.0),
                (max_by - min_by + pad * 2.0).max(16.0),
            ]
        } else {
            let est_w = (td.text.chars().count().max(2) as f32 * size * 0.55).max(24.0);
            [td.pos_xy[0], td.pos_xy[1], est_w, size.max(16.0)]
        };

        let final_rgba = if td.angle_deg.abs() >= 0.05 && w > 0 && h > 0 {
            let cx = bounds[0] + bounds[2] * 0.5;
            let cy = bounds[1] + bounds[3] * 0.5;
            let theta = td.angle_deg.to_radians();
            let cos_t = theta.cos();
            let sin_t = theta.sin();
            let hw = bounds[2] * 0.5 + 4.0;
            let hh = bounds[3] * 0.5 + 4.0;
            let mut r_min_x = f32::MAX;
            let mut r_min_y = f32::MAX;
            let mut r_max_x = f32::MIN;
            let mut r_max_y = f32::MIN;
            for &(dx, dy) in &[(-hw, -hh), (hw, -hh), (-hw, hh), (hw, hh)] {
                let rx = cx + dx * cos_t - dy * sin_t;
                let ry = cy + dx * sin_t + dy * cos_t;
                r_min_x = r_min_x.min(rx);
                r_min_y = r_min_y.min(ry);
                r_max_x = r_max_x.max(rx);
                r_max_y = r_max_y.max(ry);
            }
            let x0 = (r_min_x.floor() as i32).max(0).min(w as i32 - 1);
            let x1 = (r_max_x.ceil() as i32).max(0).min(w as i32 - 1);
            let y0 = (r_min_y.floor() as i32).max(0).min(h as i32 - 1);
            let y1 = (r_max_y.ceil() as i32).max(0).min(h as i32 - 1);

            let mut rot_buf = vec![0u8; w * h * 4];
            let sample_bilerp = |fx: f32, fy: f32| -> [u8; 4] {
                if fx < 0.0 || fy < 0.0 || fx >= (w as f32 - 1.0) || fy >= (h as f32 - 1.0) {
                    let xi = fx.round() as i32;
                    let yi = fy.round() as i32;
                    if xi < 0 || yi < 0 || xi >= w as i32 || yi >= h as i32 {
                        return [0, 0, 0, 0];
                    }
                    let idx = ((yi as usize) * w + (xi as usize)) * 4;
                    return [new_rgba[idx], new_rgba[idx + 1], new_rgba[idx + 2], new_rgba[idx + 3]];
                }
                let x_a = fx.floor() as usize;
                let y_a = fy.floor() as usize;
                let tx = fx - x_a as f32;
                let ty = fy - y_a as f32;
                let idx00 = (y_a * w + x_a) * 4;
                let idx10 = (y_a * w + x_a + 1) * 4;
                let idx01 = ((y_a + 1) * w + x_a) * 4;
                let idx11 = ((y_a + 1) * w + x_a + 1) * 4;
                let mut px = [0u8; 4];
                for c in 0..4 {
                    let top = new_rgba[idx00 + c] as f32 * (1.0 - tx) + new_rgba[idx10 + c] as f32 * tx;
                    let bot = new_rgba[idx01 + c] as f32 * (1.0 - tx) + new_rgba[idx11 + c] as f32 * tx;
                    px[c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
                }
                px
            };

            for y in y0..=y1 {
                let dy = y as f32 + 0.5 - cy;
                for x in x0..=x1 {
                    let dx = x as f32 + 0.5 - cx;
                    let sx = cx + dx * cos_t + dy * sin_t;
                    let sy = cy - dx * sin_t + dy * cos_t;
                    let px = sample_bilerp(sx - 0.5, sy - 0.5);
                    if px[3] > 0 {
                        let di = ((y as usize) * w + (x as usize)) * 4;
                        rot_buf[di..di + 4].copy_from_slice(&px);
                    }
                }
            }
            rot_buf
        } else {
            new_rgba
        };

        if let Some(layer) = self.layers.get_mut(layer_idx) {
            layer.rgba = final_rgba;
            if let LayerKind::Text(ref mut inner) = layer.kind {
                inner.bounds = bounds;
            }
            if !td.text.trim().is_empty() {
                layer.name = td.text.chars().take(18).collect::<String>();
            }
            true
        } else {
            false
        }
    }

    // ---- Non-destructive Filters & Adjustments ----

    pub fn apply_brightness_contrast_hsl(
        &mut self,
        brightness: f32,
        contrast: f32,
        hue_deg: f32,
        sat_pct: f32,
    ) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let b_shift = brightness / 100.0;
        let c_val = contrast.clamp(-100.0, 100.0);
        let c_factor = (259.0 * (c_val * 2.55 + 255.0)) / (255.0 * (259.0 - c_val * 2.55).max(1.0));
        let h_shift = hue_deg / 360.0;
        let s_pct = sat_pct / 100.0;

        for px in layer.rgba.chunks_exact_mut(4) {
            let mut r = px[0] as f32 / 255.0;
            let mut g = px[1] as f32 / 255.0;
            let mut b = px[2] as f32 / 255.0;

            r = ((r - 0.5) * c_factor + 0.5 + b_shift).clamp(0.0, 1.0);
            g = ((g - 0.5) * c_factor + 0.5 + b_shift).clamp(0.0, 1.0);
            b = ((b - 0.5) * c_factor + 0.5 + b_shift).clamp(0.0, 1.0);

            if h_shift.abs() > 0.001 || s_pct.abs() > 0.001 {
                let [hh, ss, ll] = rgb_to_hsl([r, g, b]);
                let new_s = if s_pct >= 0.0 {
                    ss + (1.0 - ss) * s_pct
                } else {
                    ss * (1.0 + s_pct)
                };
                let [nr, ng, nb] = hsl_to_rgb([(hh + h_shift).rem_euclid(1.0), new_s.clamp(0.0, 1.0), ll]);
                r = nr;
                g = ng;
                b = nb;
            }
            px[0] = (r * 255.0).round() as u8;
            px[1] = (g * 255.0).round() as u8;
            px[2] = (b * 255.0).round() as u8;
        }
    }

    /// Temperature & Tint adjustment: shifts warm/cool (R vs B) and green/magenta balance.
    pub fn apply_temperature_tint(&mut self, temperature: f32, tint: f32) {
        if self.active_layer_locked() || (temperature.abs() < 0.01 && tint.abs() < 0.01) {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let temp_n = (temperature / 100.0).clamp(-1.0, 1.0);
        let tint_n = (tint / 100.0).clamp(-1.0, 1.0);
        let r_scale = 1.0 + temp_n * 0.24 + tint_n * 0.10;
        let g_scale = 1.0 - tint_n * 0.18 + temp_n * 0.04;
        let b_scale = 1.0 - temp_n * 0.26 + tint_n * 0.10;

        for px in layer.rgba.chunks_exact_mut(4) {
            let luma_before = 0.2126 * (px[0] as f32) + 0.7152 * (px[1] as f32) + 0.0722 * (px[2] as f32);
            let mut r = px[0] as f32 * r_scale;
            let mut g = px[1] as f32 * g_scale;
            let mut b = px[2] as f32 * b_scale;
            let luma_after = (0.2126 * r + 0.7152 * g + 0.0722 * b).max(0.001);
            let luma_corr = (luma_before / luma_after).clamp(0.7, 1.35);
            // Soft luminance preservation
            let blend = 0.65;
            let k = 1.0 * (1.0 - blend) + luma_corr * blend;
            r = (r * k).clamp(0.0, 255.0);
            g = (g * k).clamp(0.0, 255.0);
            b = (b * k).clamp(0.0, 255.0);
            px[0] = r.round() as u8;
            px[1] = g.round() as u8;
            px[2] = b.round() as u8;
        }
    }

    /// Tone Levels curve adjustment with gamma midpoint interpolation.
    pub fn apply_levels(&mut self, in_black: u8, gamma: f32, in_white: u8) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let ib = (in_black as f32 / 255.0).clamp(0.0, 0.98);
        let iw = (in_white as f32 / 255.0).clamp(ib + (1.0 / 255.0), 1.0);
        let range = (iw - ib).max(1e-6);
        let g = gamma.clamp(0.1, 4.0);
        let c = 1.0 / g;
        let eval_gamma = |u: f32| -> f32 {
            if g <= 1.0 {
                return u.powf(c);
            }
            let a = 2f32.powf(g);
            let q = 2.2f32;
            let u1 = ((1.0 - c / q) / (a * (1.0 - 1.0 / q))).powf(1.0 / (1.0 - c));
            if u >= u1 || u1 <= 0.0 || !u1.is_finite() {
                return u.powf(c);
            }
            let b = (a * u1 - u1.powf(c)) / u1.powf(q);
            if !b.is_finite() { u.powf(c) } else { a * u - b * u.powf(q) }
        };
        for px in layer.rgba.chunks_exact_mut(4) {
            for k in 0..3 {
                let v = px[k] as f32 / 255.0;
                let u = ((v - ib) / range).clamp(0.0, 1.0);
                let out = (eval_gamma(u).clamp(0.0, 1.0) * 255.0 + 0.5).floor().clamp(0.0, 255.0);
                px[k] = out as u8;
            }
        }
    }

    /// Exposure adjustment in photographic EV stops (`2^ev` gain in linear light).
    pub fn apply_exposure(&mut self, ev: f32) {
        if self.active_layer_locked() || ev.abs() < 0.005 {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let gain = 2f32.powf(ev.clamp(-5.0, 5.0));
        for px in layer.rgba.chunks_exact_mut(4) {
            for k in 0..3 {
                let lin = (px[k] as f32 / 255.0).powf(2.2) * gain;
                let srgb = lin.clamp(0.0, 1.0).powf(1.0 / 2.2);
                px[k] = (srgb * 255.0).round() as u8;
            }
        }
    }

    /// Color Balance tonal curve with Luminosity preservation.
    pub fn apply_color_balance(&mut self, midtones: [f32; 3], preserve_luma: bool) {
        if self.active_layer_locked() || midtones.iter().all(|v| v.abs() < 0.1) {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let m = midtones.map(|v| v.clamp(-100.0, 100.0));
        let max_m = m[0].max(m[1]).max(m[2]);
        let min_m = m[0].min(m[1]).min(m[2]);
        let eff: [f32; 3] = std::array::from_fn(|ch| {
            if preserve_luma {
                m[ch] - (max_m + min_m) * 0.5
            } else {
                m[ch]
            }
        });
        let gammas = eff.map(|v| 2f32.powf(v / 100.0).max(0.05));
        for px in layer.rgba.chunks_exact_mut(4) {
            for ch in 0..3 {
                let v = (px[ch] as f32 / 255.0).clamp(0.0, 1.0);
                let out = v.powf(1.0 / gammas[ch]);
                px[ch] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    /// Photoshop Posterize: quantizes RGB channels cleanly to `levels` discrete steps.
    pub fn apply_posterize(&mut self, levels: u8) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let n = (levels.max(2) - 1) as f32;
        for px in layer.rgba.chunks_exact_mut(4) {
            for k in 0..3 {
                let v = px[k] as f32 / 255.0;
                px[k] = (((v * n).round() / n).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }

    /// Luminance Threshold filter using 30R + 59G + 11B channel weighting.
    pub fn apply_threshold(&mut self, threshold: u8) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let rhs = 100.0 * (threshold as f32) - 50.0;
        for px in layer.rgba.chunks_exact_mut(4) {
            let sum = 30.0 * (px[0] as f32) + 59.0 * (px[1] as f32) + 11.0 * (px[2] as f32);
            let v = if sum > rhs { 255u8 } else { 0u8 };
            px[0] = v;
            px[1] = v;
            px[2] = v;
        }
    }

    pub fn apply_gaussian_blur(&mut self, sigma: f32) {
        if self.active_layer_locked() {
            return;
        }
        let s = sigma.clamp(0.3, 18.0);
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        layer.rgba = gaussian_blur_rgba(&layer.rgba, w, h, s);
    }

    pub fn apply_sharpen(&mut self, amount: f32) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let blurred = gaussian_blur_rgba(&layer.rgba, w, h, 1.2);
        let amt = amount.clamp(0.1, 3.0);
        for (p, bp) in layer.rgba.chunks_exact_mut(4).zip(blurred.chunks_exact(4)) {
            for k in 0..3 {
                let orig = p[k] as f32;
                let diff = orig - bp[k] as f32;
                p[k] = (orig + diff * amt).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    pub fn apply_pixelate(&mut self, block_px: u32) {
        if self.active_layer_locked() {
            return;
        }
        let bs = block_px.clamp(2, 64) as usize;
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let src = layer.rgba.clone();
        for by in (0..h).step_by(bs) {
            for bx in (0..w).step_by(bs) {
                let ey = (by + bs).min(h);
                let ex = (bx + bs).min(w);
                let mut sum = [0u64; 4];
                let mut cnt = 0u64;
                for y in by..ey {
                    for x in bx..ex {
                        let i = (y * w + x) * 4;
                        sum[0] += src[i] as u64;
                        sum[1] += src[i + 1] as u64;
                        sum[2] += src[i + 2] as u64;
                        sum[3] += src[i + 3] as u64;
                        cnt += 1;
                    }
                }
                let avg = [
                    (sum[0] / cnt) as u8,
                    (sum[1] / cnt) as u8,
                    (sum[2] / cnt) as u8,
                    (sum[3] / cnt) as u8,
                ];
                for y in by..ey {
                    for x in bx..ex {
                        let i = (y * w + x) * 4;
                        layer.rgba[i..i + 4].copy_from_slice(&avg);
                    }
                }
            }
        }
    }

    pub fn apply_grayscale(&mut self) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            if layer.is_text() {
                layer.kind = LayerKind::Raster;
            }
            for px in layer.rgba.chunks_exact_mut(4) {
                let y = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                px[0] = y;
                px[1] = y;
                px[2] = y;
            }
        }
    }

    pub fn apply_invert(&mut self) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            if layer.is_text() {
                layer.kind = LayerKind::Raster;
            }
            for px in layer.rgba.chunks_exact_mut(4) {
                px[0] = 255 - px[0];
                px[1] = 255 - px[1];
                px[2] = 255 - px[2];
            }
        }
    }

    pub fn apply_vignette(&mut self, strength: f32) {
        if self.active_layer_locked() {
            return;
        }
        let s = strength.clamp(0.0, 1.0);
        if s <= 0.001 {
            return;
        }
        self.push_history();
        let w = self.width.max(1) as f32;
        let h = self.height.max(1) as f32;
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        for y in 0..self.height as usize {
            for x in 0..self.width as usize {
                let nx = (x as f32 + 0.5) / w * 2.0 - 1.0;
                let ny = (y as f32 + 0.5) / h * 2.0 - 1.0;
                let r2 = ((nx * nx + ny * ny) * 0.5).clamp(0.0, 1.5);
                let factor = (1.0 - s * (r2 - 0.18).max(0.0) * 0.95).clamp(0.12, 1.0);
                let i = (y * (self.width as usize) + x) * 4;
                layer.rgba[i] = (layer.rgba[i] as f32 * factor).round().clamp(0.0, 255.0) as u8;
                layer.rgba[i + 1] = (layer.rgba[i + 1] as f32 * factor).round().clamp(0.0, 255.0) as u8;
                layer.rgba[i + 2] = (layer.rgba[i + 2] as f32 * factor).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    pub fn apply_auto_levels(&mut self) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let mut hist = [[0u32; 256]; 3];
        let mut count = 0u32;
        for px in layer.rgba.chunks_exact(4) {
            if px[3] > 8 {
                hist[0][px[0] as usize] += 1;
                hist[1][px[1] as usize] += 1;
                hist[2][px[2] as usize] += 1;
                count += 1;
            }
        }
        if count < 4 {
            return;
        }
        let lo_cut = (count as f32 * 0.005) as u32;
        let hi_cut = (count as f32 * 0.995) as u32;
        let mut min_c = [0u8; 3];
        let mut max_c = [255u8; 3];
        for ch in 0..3 {
            let mut acc = 0u32;
            for v in 0..256 {
                acc += hist[ch][v];
                if acc >= lo_cut {
                    min_c[ch] = v as u8;
                    break;
                }
            }
            acc = 0;
            for v in 0..256 {
                acc += hist[ch][v];
                if acc >= hi_cut {
                    max_c[ch] = v as u8;
                    break;
                }
            }
        }
        for px in layer.rgba.chunks_exact_mut(4) {
            for ch in 0..3 {
                let lo = min_c[ch] as f32;
                let span = (max_c[ch] as f32 - lo).max(1.0);
                px[ch] = (((px[ch] as f32 - lo) / span) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    pub fn apply_shadows_highlights_vibrance(&mut self, shadows: f32, highlights: f32, vibrance: f32) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let sh = (shadows / 100.0).clamp(-1.0, 1.0);
        let hi = (highlights / 100.0).clamp(-1.0, 1.0);
        let vib = (vibrance / 100.0).clamp(-1.0, 1.0);
        for px in layer.rgba.chunks_exact_mut(4) {
            let mut r = px[0] as f32 / 255.0;
            let mut g = px[1] as f32 / 255.0;
            let mut b = px[2] as f32 / 255.0;
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            let sh_w = (1.0 - lum).powi(2);
            let hi_w = lum.powi(2);
            let dl = sh * 0.38 * sh_w - hi * 0.38 * hi_w;
            r = (r + dl).clamp(0.0, 1.0);
            g = (g + dl).clamp(0.0, 1.0);
            b = (b + dl).clamp(0.0, 1.0);
            if vib.abs() > 0.001 {
                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                let cur_sat = max_c - min_c;
                let boost = vib * (1.0 - cur_sat);
                let avg = (r + g + b) / 3.0;
                r = (r + (r - avg) * boost).clamp(0.0, 1.0);
                g = (g + (g - avg) * boost).clamp(0.0, 1.0);
                b = (b + (b - avg) * boost).clamp(0.0, 1.0);
            }
            px[0] = (r * 255.0).round() as u8;
            px[1] = (g * 255.0).round() as u8;
            px[2] = (b * 255.0).round() as u8;
        }
    }

    pub fn apply_color_to_alpha(&mut self, target: Color32, tolerance: u8) {
        if self.active_layer_locked() {
            return;
        }
        self.push_history();
        let Some(layer) = self.layers.get_mut(self.active_layer) else {
            return;
        };
        if layer.is_text() {
            layer.kind = LayerKind::Raster;
        }
        layer.bake_raster_transform();
        let tr = target.r() as f32;
        let tg = target.g() as f32;
        let tb = target.b() as f32;
        let max_d = (tolerance.max(1) as f32) * 1.732;
        for px in layer.rgba.chunks_exact_mut(4) {
            let dr = px[0] as f32 - tr;
            let dg = px[1] as f32 - tg;
            let db = px[2] as f32 - tb;
            let d = (dr * dr + dg * dg + db * db).sqrt();
            let keep = (d / max_d).clamp(0.0, 1.0);
            px[3] = ((px[3] as f32) * keep).round().clamp(0.0, 255.0) as u8;
        }
    }

    pub fn flip_horizontal(&mut self) {
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        for layer in &mut self.layers {
            for y in 0..h {
                for x in 0..w / 2 {
                    let a = (y * w + x) * 4;
                    let b = (y * w + (w - 1 - x)) * 4;
                    for k in 0..4 {
                        layer.rgba.swap(a + k, b + k);
                    }
                }
            }
        }
    }

    pub fn flip_vertical(&mut self) {
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        let row_bytes = w * 4;
        for layer in &mut self.layers {
            for y in 0..h / 2 {
                let r1 = y * row_bytes;
                let r2 = (h - 1 - y) * row_bytes;
                for i in 0..row_bytes {
                    layer.rgba.swap(r1 + i, r2 + i);
                }
            }
        }
    }

    pub fn rotate_90_cw(&mut self) {
        self.push_history();
        let w = self.width as usize;
        let h = self.height as usize;
        let new_w = h;
        let new_h = w;
        for layer in &mut self.layers {
            let mut dst = vec![0u8; new_w * new_h * 4];
            for y in 0..h {
                for x in 0..w {
                    let si = (y * w + x) * 4;
                    let nx = h - 1 - y;
                    let ny = x;
                    let di = (ny * new_w + nx) * 4;
                    dst[di..di + 4].copy_from_slice(&layer.rgba[si..si + 4]);
                }
            }
            layer.rgba = dst;
            if layer.is_text() {
                layer.kind = LayerKind::Raster;
            }
        }
        self.width = new_w as u32;
        self.height = new_h as u32;
    }
}

fn blend_pixel_src_over(dst: &mut [u8], sr: f32, sg: f32, sb: f32, sa: f32) {
    if sa <= 0.0001 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    let dr = dst[0] as f32 / 255.0;
    let dg = dst[1] as f32 / 255.0;
    let db = dst[2] as f32 / 255.0;
    let rr = (sr * sa + dr * da * (1.0 - sa)) / out_a;
    let rg = (sg * sa + dg * da * (1.0 - sa)) / out_a;
    let rb = (sb * sa + db * da * (1.0 - sa)) / out_a;
    dst[0] = (rr * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[1] = (rg * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[2] = (rb * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn composite_layer_over(dst: &mut [u8], layer: &EditorLayer) {
    let op = layer.opacity.clamp(0.0, 1.0);
    for (d, s) in dst.chunks_exact_mut(4).zip(layer.rgba.chunks_exact(4)) {
        let sa = (s[3] as f32 / 255.0) * op;
        if sa <= 0.0001 {
            continue;
        }
        let dr = d[0] as f32 / 255.0;
        let dg = d[1] as f32 / 255.0;
        let db = d[2] as f32 / 255.0;
        let da = d[3] as f32 / 255.0;

        let sr = s[0] as f32 / 255.0;
        let sg = s[1] as f32 / 255.0;
        let sb = s[2] as f32 / 255.0;

        let (br, bg, bb) = match layer.blend {
            BlendMode::Normal => (sr, sg, sb),
            BlendMode::Multiply => (dr * sr, dg * sg, db * sb),
            BlendMode::Screen => (1.0 - (1.0 - dr) * (1.0 - sr), 1.0 - (1.0 - dg) * (1.0 - sg), 1.0 - (1.0 - db) * (1.0 - sb)),
            BlendMode::Overlay => {
                let ov = |a: f32, b: f32| if a < 0.5 { 2.0 * a * b } else { 1.0 - 2.0 * (1.0 - a) * (1.0 - b) };
                (ov(dr, sr), ov(dg, sg), ov(db, sb))
            }
            BlendMode::SoftLight => {
                let sl = |d: f32, s: f32| {
                    if s <= 0.5 {
                        d - (1.0 - 2.0 * s) * d * (1.0 - d)
                    } else {
                        let g = if d <= 0.25 { ((16.0 * d - 12.0) * d + 4.0) * d } else { d.sqrt() };
                        d + (2.0 * s - 1.0) * (g - d)
                    }
                };
                (sl(dr, sr), sl(dg, sg), sl(db, sb))
            }
            BlendMode::HardLight => {
                let hl = |d: f32, s: f32| if s < 0.5 { 2.0 * d * s } else { 1.0 - 2.0 * (1.0 - d) * (1.0 - s) };
                (hl(dr, sr), hl(dg, sg), hl(db, sb))
            }
            BlendMode::Darken => (dr.min(sr), dg.min(sg), db.min(sb)),
            BlendMode::Lighten => (dr.max(sr), dg.max(sg), db.max(sb)),
            BlendMode::Difference => ((dr - sr).abs(), (dg - sg).abs(), (db - sb).abs()),
            BlendMode::Add => ((dr + sr).min(1.0), (dg + sg).min(1.0), (db + sb).min(1.0)),
        };

        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-5 {
            continue;
        }
        let rr = (sa * ((1.0 - da) * sr + da * br) + (1.0 - sa) * da * dr) / out_a;
        let rg = (sa * ((1.0 - da) * sg + da * bg) + (1.0 - sa) * da * dg) / out_a;
        let rb = (sa * ((1.0 - da) * sb + da * bb) + (1.0 - sa) * da * db) / out_a;

        d[0] = (rr * 255.0).round().clamp(0.0, 255.0) as u8;
        d[1] = (rg * 255.0).round().clamp(0.0, 255.0) as u8;
        d[2] = (rb * 255.0).round().clamp(0.0, 255.0) as u8;
        d[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    if sigma < 0.1 {
        return vec![1.0];
    }
    let r = (sigma * 3.0).ceil() as i32;
    let k: Vec<f32> = (-r..=r)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let s: f32 = k.iter().sum();
    k.into_iter().map(|v| v / s).collect()
}

fn gaussian_blur_rgba(src: &[u8], w: usize, h: usize, sigma: f32) -> Vec<u8> {
    if w == 0 || h == 0 || src.len() < w * h * 4 {
        return src.to_vec();
    }
    let k = gaussian_kernel(sigma);
    let r = (k.len() / 2) as isize;
    let mut prem = vec![0.0f32; w * h * 4];
    for i in 0..w * h {
        let p = &src[i * 4..i * 4 + 4];
        let a = p[3] as f32 / 255.0;
        prem[i * 4] = (p[0] as f32 / 255.0) * a;
        prem[i * 4 + 1] = (p[1] as f32 / 255.0) * a;
        prem[i * 4 + 2] = (p[2] as f32 / 255.0) * a;
        prem[i * 4 + 3] = a;
    }
    let mut tmp = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (ki, &kv) in k.iter().enumerate() {
                let sx = (x as isize + ki as isize - r).clamp(0, (w - 1) as isize) as usize;
                let si = (y * w + sx) * 4;
                for c in 0..4 {
                    acc[c] += prem[si + c] * kv;
                }
            }
            let di = (y * w + x) * 4;
            tmp[di..di + 4].copy_from_slice(&acc);
        }
    }
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (ki, &kv) in k.iter().enumerate() {
                let sy = (y as isize + ki as isize - r).clamp(0, (h - 1) as isize) as usize;
                let si = (sy * w + x) * 4;
                for c in 0..4 {
                    acc[c] += tmp[si + c] * kv;
                }
            }
            let a = acc[3].clamp(0.0, 1.0);
            let di = (y * w + x) * 4;
            if a > 1e-4 {
                out[di] = ((acc[0] / a) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = ((acc[1] / a) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = ((acc[2] / a) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[di + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    out
}

pub fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-5 {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if (max - r).abs() < 1e-5 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-5 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    [h, s, l]
}

pub fn hsl_to_rgb(hsl: [f32; 3]) -> [f32; 3] {
    let [h, s, l] = hsl;
    if s <= 1e-5 {
        return [l, l, l];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hue2rgb = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [hue2rgb(h + 1.0 / 3.0), hue2rgb(h), hue2rgb(h - 1.0 / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_editor_layers_brush_rect_blur_and_undo() {
        let bg = vec![255u8; 32 * 32 * 4];
        let mut doc = ImageDocument::from_rgba(32, 32, bg, "Base");
        doc.add_empty_layer("Capa".into());
        assert_eq!(doc.layers.len(), 2);
        doc.paint_brush_segment([8.0, 8.0], [20.0, 20.0], 4.0, 0.8, 1.0, Color32::from_rgb(200, 40, 40), false);
        doc.draw_rectangle(2.0, 2.0, 12.0, 12.0, Color32::from_rgb(40, 120, 240), true, 2.0, 2.0, 1.0);
        doc.apply_gaussian_blur(1.0);
        let flat = doc.flatten();
        assert_eq!(flat.len(), 32 * 32 * 4);
        assert!(doc.undo());
        assert!(doc.redo());
    }

    #[test]
    fn system_pc_fonts_catalog_and_editable_text_move_resize() {
        let fonts = system_fonts_catalog();
        assert!(!fonts.is_empty(), "expected installed Windows fonts");
        let bg = vec![30u8; 160 * 96 * 4];
        let mut doc = ImageDocument::from_rgba(160, 96, bg, "BG");
        let fpath = fonts.first().map(|f| f.path.clone());
        let fname = fonts.first().map(|f| f.display_name.clone()).unwrap_or_default();
        let idx = doc.add_text_layer(TextLayerData {
            text: "LIBERTY".into(),
            font_path: fpath,
            font_name: fname,
            size_px: 26.0,
            pos_xy: [16.0, 20.0],
            color: Color32::WHITE,
            outline: true,
            outline_color: Color32::BLACK,
            outline_px: 2,
            shadow: true,
            shadow_color: Color32::from_rgba_unmultiplied(0, 0, 0, 180),
            shadow_offset: [2, 2],
            angle_deg: 0.0,
            bounds: [0.0; 4],
        });
        assert!(doc.layers[idx].is_text());
        assert!(doc.move_layer_by(idx, 12.0, 8.0));
        if let LayerKind::Text(ref mut td) = doc.layers[idx].kind {
            td.size_px = 42.0;
            td.angle_deg = 30.0;
        }
        assert!(doc.rerender_text_layer(idx));
        let bounds = doc.layers[idx].text_data().unwrap().bounds;
        assert!(bounds[2] > 20.0 && bounds[3] > 20.0);
        doc.apply_auto_levels();
        doc.apply_shadows_highlights_vibrance(15.0, 10.0, 20.0);
        doc.apply_vignette(0.25);
        doc.apply_color_to_alpha(Color32::BLACK, 12);
        doc.add_empty_layer("Extra".into());
        assert!(doc.move_layer_to(0, 2));
        assert!(doc.can_undo());
        // Verify moving a raster layer completely off-edge and back preserves 100% of original pixels (no crop!)
        let mut rdoc = ImageDocument::from_rgba(16, 16, vec![200u8; 16 * 16 * 4], "Base");
        assert!(rdoc.move_layer_by(0, 24.0, 0.0));
        assert!(rdoc.move_layer_by(0, -24.0, 0.0));
        assert_eq!(rdoc.layers[0].rgba[0], 200);
        doc.clear_history();
        assert!(!doc.can_undo());
        let _ = default_arial_font_index();
    }

    #[test]
    fn center_active_layer_centers_sticker_on_canvas() {
        let bg = vec![0u8; 64 * 64 * 4];
        let mut doc = ImageDocument::from_rgba(64, 64, bg, "Sticker");
        doc.draw_rectangle(4.0, 6.0, 14.0, 16.0, Color32::WHITE, true, 1.0, 0.0, 1.0);
        let c_before = doc.layer_center_px(0).unwrap();
        assert!(c_before[0] < 16.0 && c_before[1] < 16.0);
        assert!(doc.center_active_layer());
        let c_after = doc.layer_center_px(0).unwrap();
        assert!((c_after[0] - 32.0).abs() <= 1.0);
        assert!((c_after[1] - 32.0).abs() <= 1.0);
    }

    #[test]
    fn photoshop_levels_exposure_balance_and_blend_modes() {
        let mut doc = ImageDocument::from_rgba(2, 2, vec![60, 128, 220, 255].repeat(4), "Base");
        doc.apply_levels(40, 1.2, 230);
        assert!(doc.layers[0].rgba[0] < 60);
        assert!(doc.layers[0].rgba[2] > 235);

        doc.apply_exposure(1.0);
        assert!(doc.layers[0].rgba[0] > 40);

        doc.apply_color_balance([50.0, -25.0, -25.0], true);
        doc.apply_posterize(4);
        for &c in &doc.layers[0].rgba[..3] {
            assert!(c == 0 || c == 85 || c == 170 || c == 255, "posterized value {c}");
        }

        doc.apply_threshold(128);
        assert!(doc.layers[0].rgba[0] == 0 || doc.layers[0].rgba[0] == 255);
        assert!(BlendMode::all().contains(&BlendMode::SoftLight));
        assert!(BlendMode::all().contains(&BlendMode::HardLight));
    }
}
