use crate::asset_context::{read_pack_ci, LinkedAssetContext};
use crate::i18n::tr;
use crate::mdl_preview::{
    paint_expand_fullscreen_button, paint_eye_toggle_button, resolve_vmt_texture_with,
};
use crate::options::AppLanguage;
use crate::theme::{
    accent_button, accent_color, border_color, cool_color, ruled_button,
    safe_side_panel_max_width, segment_button, slite_bar, small_eye_icon_button, text_muted,
    text_primary, text_secondary, well_frame, HL_ACCENT, HL_ACCENT_SOFT, HL_BAD, HL_COOL,
    HL_OK, HL_PANEL, LT_PANEL, LT_WELL,
};
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use vpkedit_core::PackFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ResAspectRatio {
    Classic4x3,
    #[default]
    Wide16x9,
    Wide16x10,
    UltraWide21x9,
}

impl ResAspectRatio {
    pub fn all() -> &'static [Self] {
        &[
            Self::Classic4x3,
            Self::Wide16x9,
            Self::Wide16x10,
            Self::UltraWide21x9,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic4x3 => "4:3",
            Self::Wide16x9 => "16:9",
            Self::Wide16x10 => "16:10",
            Self::UltraWide21x9 => "21:9",
        }
    }

    pub fn tag_suffix(self) -> &'static str {
        match self {
            Self::Classic4x3 => "4x3",
            Self::Wide16x9 => "16x9",
            Self::Wide16x10 => "16x10",
            Self::UltraWide21x9 => "21x9",
        }
    }

    /// Source Engine VGUI uses 480 virtual lines of vertical resolution.
    pub fn virtual_dims(self) -> (f32, f32) {
        match self {
            Self::Classic4x3 => (640.0, 480.0),
            Self::Wide16x9 => (854.0, 480.0),
            Self::Wide16x10 => (768.0, 480.0),
            Self::UltraWide21x9 => (1120.0, 480.0),
        }
    }

    pub fn resolutions(self) -> &'static [(u32, u32, bool)] {
        match self {
            Self::Wide16x9 => &[
                (1920, 1080, true),
                (1760, 990, false),
                (1600, 900, false),
                (1366, 768, false),
                (1280, 720, false),
                (1128, 634, false),
            ],
            Self::Wide16x10 => &[
                (1920, 1200, true),
                (1680, 1050, false),
                (1440, 900, false),
                (1280, 800, false),
            ],
            Self::Classic4x3 => &[
                (1600, 1200, false),
                (1280, 1024, false),
                (1280, 960, false),
                (1024, 768, true),
                (800, 600, false),
                (640, 480, false),
            ],
            Self::UltraWide21x9 => &[
                (3440, 1440, true),
                (2560, 1080, false),
                (1920, 810, false),
            ],
        }
    }

    pub fn default_resolution(self) -> [u32; 2] {
        let list = self.resolutions();
        let found = list.iter().find(|r| r.2).unwrap_or(&list[0]);
        [found.0, found.1]
    }
}

/// Native Left 4 Dead 2 localization languages (12 core Source resource languages)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum L4d2GameLang {
    English,
    #[default]
    Spanish,
    Latam,
    French,
    German,
    Italian,
    Portuguese,
    Russian,
    Polish,
    Japanese,
    Korean,
    Schinese,
}

impl L4d2GameLang {
    pub fn all() -> &'static [Self] {
        &[
            Self::English,
            Self::Spanish,
            Self::Latam,
            Self::French,
            Self::German,
            Self::Italian,
            Self::Portuguese,
            Self::Russian,
            Self::Polish,
            Self::Japanese,
            Self::Korean,
            Self::Schinese,
        ]
    }

    pub fn source_code(self) -> &'static str {
        match self {
            Self::English => "english",
            Self::Spanish => "spanish",
            Self::Latam => "latam",
            Self::French => "french",
            Self::German => "german",
            Self::Italian => "italian",
            Self::Portuguese => "portuguese",
            Self::Russian => "russian",
            Self::Polish => "polish",
            Self::Japanese => "japanese",
            Self::Korean => "koreana",
            Self::Schinese => "schinese",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::Latam => "Español (Latam)",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Italian => "Italiano",
            Self::Portuguese => "Português",
            Self::Russian => "Русский",
            Self::Polish => "Polski",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
            Self::Schinese => "简体中文",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ResRightPanel {
    #[default]
    Inspect,
    Edit,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResNewElementKind {
    Text,
    Image,
    Button,
    Panel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ResViewMode {
    #[default]
    VisualVgui,
    SourceCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ResPlatformTag {
    #[default]
    Win32,
    Xbox360,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResUiCategory {
    Hud,
    HudLayout,
    VguiMenu,
    UiDialog,
}

impl ResUiCategory {
    pub fn detect(path: &str, root_key: &str) -> Self {
        let lp = path.to_ascii_lowercase();
        let rk = root_key.to_ascii_lowercase();
        if lp.contains("hudlayout") || rk == "hudlayout" {
            Self::HudLayout
        } else if lp.contains("/hud/") || lp.contains("hud") || rk.contains("hud") {
            Self::Hud
        } else if lp.contains("mainmenu") || lp.contains("l4d360ui") || rk.contains("menu") {
            Self::VguiMenu
        } else {
            Self::UiDialog
        }
    }

    pub fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (Self::Hud, _) => "HUD In-Game",
            (Self::HudLayout, true) => "Layout HUD",
            (Self::HudLayout, false) => "HUD Layout",
            (Self::VguiMenu, true) => "Menú VGUI",
            (Self::VguiMenu, false) => "VGUI Menu",
            (Self::UiDialog, true) => "Interfaz UI",
            (Self::UiDialog, false) => "UI Panel",
        }
    }
}

#[derive(Clone, Debug)]
struct KvNode {
    key: String,
    value: Option<String>,
    cond: Option<String>,
    children: Vec<KvNode>,
}

#[derive(Clone, Debug)]
pub struct AspectLayoutOverride {
    pub xpos: f32,
    pub ypos: f32,
    pub wide: f32,
    pub tall: f32,
    pub angle_deg: f32,
}

#[derive(Clone, Debug)]
pub struct ResControl {
    pub id: usize,
    pub depth: usize,
    pub parent_id: Option<usize>,
    pub stable_key: String,
    pub name: String,
    pub field_name: String,
    pub control_name: String,
    pub label_text: String,
    pub command: String,
    pub url_link: String,
    pub tooltip_text: String,
    pub sound_armed: String,
    pub texture_ref: String,
    pub resolved_texture_path: Option<String>,
    pub raw_xpos: String,
    pub raw_ypos: String,
    pub raw_wide: String,
    pub raw_tall: String,
    pub zpos: i32,
    pub visible: bool,
    pub enabled: bool,
    pub auto_scale_image: bool,
    pub draw_color: Option<Color32>,
    pub fg_color: Option<Color32>,
    pub bg_color: Option<Color32>,
    pub armed_fg_color: Option<Color32>,
    pub armed_bg_color: Option<Color32>,
    pub is_button: bool,
    pub props: BTreeMap<String, String>,
    pub children: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct ResTextureLink {
    pub raw_ref: String,
    pub resolved_vmt: Option<String>,
    pub found: bool,
    pub size_px: Option<[u32; 2]>,
}

#[derive(Clone, Debug)]
struct LastClickFeedback {
    control_name: String,
    command: String,
    url: String,
    summary: String,
}

#[derive(Clone, Debug)]
enum ResCanvasDrag {
    Move {
        ctrl_idx: usize,
        start_vx: f32,
        start_vy: f32,
        orig_xpos: f32,
        orig_ypos: f32,
    },
    Resize {
        ctrl_idx: usize,
        corner: usize,
        start_vx: f32,
        start_vy: f32,
        orig_xpos: f32,
        orig_ypos: f32,
        orig_wide: f32,
        orig_tall: f32,
    },
    Rotate {
        ctrl_idx: usize,
        center_vx: f32,
        center_vy: f32,
        start_ang: f32,
        orig_deg: f32,
    },
}

pub struct ResPreview {
    path: String,
    raw_text: String,
    original_text: String,
    read_only: bool,
    mode: ResViewMode,
    right_panel: ResRightPanel,
    aspect: ResAspectRatio,
    active_resolution: [u32; 2],
    platform: ResPlatformTag,
    game_lang: L4d2GameLang,
    show_hidden: bool,
    hide_textures: bool,
    edit_mode: bool,
    per_aspect_mode: bool,
    rotate_mode: bool,
    show_wireframes: bool,
    show_grid: bool,
    fullscreen_hide_ui: bool,
    zoom: f32,
    pan: Vec2,
    category: ResUiCategory,
    base_files: Vec<String>,
    controls: Vec<ResControl>,
    root_controls: Vec<usize>,
    texture_links: BTreeMap<String, ResTextureLink>,
    textures: HashMap<String, TextureHandle>,
    game_tokens: HashMap<String, String>,
    loaded_token_lang: Option<L4d2GameLang>,
    /// User-hidden HUD/UI/VGUI elements via the eye icon button (keyed by lowercase stable_key)
    user_hidden: HashSet<String>,
    /// Per-(control_key, aspect) position/size/rotation overrides (e.g. different X/Y in 16:9 vs 4:3)
    aspect_overrides: HashMap<(String, ResAspectRatio), AspectLayoutOverride>,
    /// Global layout overrides when per_aspect_mode is off
    shared_overrides: HashMap<String, AspectLayoutOverride>,
    /// Custom localization overrides per control_key & L4D2 language
    custom_i18n: HashMap<String, BTreeMap<L4d2GameLang, String>>,
    /// Edited command / URL / texture / color / zpos / alignment / font per control_key
    edited_commands: HashMap<String, String>,
    edited_urls: HashMap<String, String>,
    edited_textures: HashMap<String, String>,
    edited_fg_colors: HashMap<String, Color32>,
    edited_bg_colors: HashMap<String, Color32>,
    edited_zpos: HashMap<String, i32>,
    edited_aligns: HashMap<String, String>,
    edited_fonts: HashMap<String, String>,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    applied_lock_undo: bool,
    has_applied_draft: bool,
    ctx_spawn_pos: [f32; 2],
    new_elem_counter: usize,
    canvas_drag: Option<ResCanvasDrag>,
    selected_ctrl: Option<usize>,
    last_click: Option<LastClickFeedback>,
    pending_save: Option<Vec<u8>>,
    pending_jump_entry: Option<String>,
    jump_to_code_line: Option<usize>,
    highlighted_code_line: Option<usize>,
    layout_dirty: bool,
    parse_error: Option<String>,
}

impl ResPreview {
    pub fn new() -> Self {
        let aspect = ResAspectRatio::Wide16x9;
        Self {
            path: String::new(),
            raw_text: String::new(),
            original_text: String::new(),
            read_only: true,
            mode: ResViewMode::VisualVgui,
            right_panel: ResRightPanel::Inspect,
            aspect,
            active_resolution: aspect.default_resolution(),
            platform: ResPlatformTag::Win32,
            game_lang: L4d2GameLang::Spanish,
            show_hidden: false,
            hide_textures: false,
            edit_mode: false,
            per_aspect_mode: true,
            rotate_mode: false,
            show_wireframes: true,
            show_grid: true,
            fullscreen_hide_ui: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            category: ResUiCategory::UiDialog,
            base_files: Vec::new(),
            controls: Vec::new(),
            root_controls: Vec::new(),
            texture_links: BTreeMap::new(),
            textures: HashMap::new(),
            game_tokens: HashMap::new(),
            loaded_token_lang: None,
            user_hidden: HashSet::new(),
            aspect_overrides: HashMap::new(),
            shared_overrides: HashMap::new(),
            custom_i18n: HashMap::new(),
            edited_commands: HashMap::new(),
            edited_urls: HashMap::new(),
            edited_textures: HashMap::new(),
            edited_fg_colors: HashMap::new(),
            edited_bg_colors: HashMap::new(),
            edited_zpos: HashMap::new(),
            edited_aligns: HashMap::new(),
            edited_fonts: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            applied_lock_undo: false,
            has_applied_draft: false,
            ctx_spawn_pos: [120.0, 120.0],
            new_elem_counter: 1,
            canvas_drag: None,
            selected_ctrl: None,
            last_click: None,
            pending_save: None,
            pending_jump_entry: None,
            jump_to_code_line: None,
            highlighted_code_line: None,
            layout_dirty: false,
            parse_error: None,
        }
    }

    pub fn reset_fullscreen_ui(&mut self) {
        self.fullscreen_hide_ui = false;
    }

    pub fn has_unsaved_draft(&self) -> bool {
        self.has_applied_draft || self.layout_dirty || self.raw_text != self.original_text || !self.user_hidden.is_empty()
    }

    pub fn is_apply_undo_locked(&self) -> bool {
        self.applied_lock_undo
    }

    pub fn commit_pending_bytes(&mut self) -> Option<Vec<u8>> {
        if let Some(b) = self.pending_save.take() {
            return Some(b);
        }
        if self.has_unsaved_draft() {
            self.apply_edits_to_raw_text();
            self.has_applied_draft = false;
            self.original_text = self.raw_text.clone();
            return Some(self.raw_text.as_bytes().to_vec());
        }
        None
    }

    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        self.pending_save.take()
    }

    pub fn take_jump_to_entry(&mut self) -> Option<String> {
        self.pending_jump_entry.take()
    }

    pub fn load(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        text: String,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        read_only: bool,
    ) {
        self.path = path.to_string();
        self.raw_text = text.clone();
        self.original_text = text;
        self.read_only = read_only;
        self.right_panel = ResRightPanel::Inspect;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.last_click = None;
        self.pending_save = None;
        self.pending_jump_entry = None;
        self.canvas_drag = None;
        self.rotate_mode = false;
        self.user_hidden.clear();
        self.aspect_overrides.clear();
        self.shared_overrides.clear();
        self.custom_i18n.clear();
        self.edited_commands.clear();
        self.edited_urls.clear();
        self.edited_textures.clear();
        self.edited_fg_colors.clear();
        self.edited_bg_colors.clear();
        self.edited_zpos.clear();
        self.edited_aligns.clear();
        self.edited_fonts.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.applied_lock_undo = false;
        self.has_applied_draft = false;
        self.layout_dirty = false;
        self.jump_to_code_line = None;
        self.highlighted_code_line = None;
        self.textures.clear();
        self.game_tokens.clear();
        self.loaded_token_lang = None;
        self.rebuild_parsed(Some(ctx), pack, linked);
    }

    fn ensure_language_tokens(&mut self, pack: Option<&PackFile>, linked: Option<&LinkedAssetContext>) {
        if self.loaded_token_lang == Some(self.game_lang) {
            return;
        }
        self.loaded_token_lang = Some(self.game_lang);
        self.game_tokens = load_l4d2_lang_tokens(self.game_lang, pack, linked);
    }

    fn rebuild_parsed(
        &mut self,
        ctx: Option<&egui::Context>,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
    ) {
        let prev_sel_key = self
            .selected_ctrl
            .and_then(|id| self.controls.get(id))
            .map(|c| c.stable_key.clone());

        self.controls.clear();
        self.root_controls.clear();
        self.base_files.clear();
        self.texture_links.clear();
        self.parse_error = None;
        self.selected_ctrl = None;
        self.ensure_language_tokens(pack, linked);

        let read_text_fn = |rel_path: &str| -> Option<String> {
            let norm = rel_path.trim_start_matches('/').replace('\\', "/");
            if let Some(lctx) = linked {
                if let Some((b, _)) = lctx.read_asset(&norm, pack, None) {
                    return Some(decode_kv_text(&b));
                }
            } else if let Some(p) = pack {
                if let Some(b) = read_pack_ci(p, &norm) {
                    return Some(decode_kv_text(&b));
                }
            }
            None
        };

        let mut visited = HashSet::new();
        let doc = load_res_with_bases(&self.path, &self.raw_text, &read_text_fn, &mut visited, &mut self.base_files);

        if doc.children.is_empty() && doc.key.is_empty() {
            self.parse_error = Some("No se encontraron bloques KeyValues en el archivo .RES".into());
            return;
        }

        self.category = ResUiCategory::detect(&self.path, &doc.key);
        let plat = self.platform;
        build_controls_from_kv(&doc, 0, None, "", plat, &mut self.controls, &mut self.root_controls);

        // Seed per-aspect overrides from native Source aspect keys like `xpos_4x3` / `ypos_16x9` if present in .RES
        for c in &self.controls {
            for &ar in ResAspectRatio::all() {
                let sfx = ar.tag_suffix();
                if c.props.contains_key(&format!("xpos_{sfx}"))
                    || c.props.contains_key(&format!("ypos_{sfx}"))
                    || c.props.contains_key(&format!("wide_{sfx}"))
                    || c.props.contains_key(&format!("tall_{sfx}"))
                    || c.props.contains_key(&format!("rotation_{sfx}"))
                {
                    let (vw, vh) = ar.virtual_dims();
                    let lx = parse_vgui_coord(
                        c.props.get(&format!("xpos_{sfx}")).map(|s| s.as_str()).unwrap_or(&c.raw_xpos),
                        vw,
                        0.0,
                    );
                    let ly = parse_vgui_coord(
                        c.props.get(&format!("ypos_{sfx}")).map(|s| s.as_str()).unwrap_or(&c.raw_ypos),
                        vh,
                        0.0,
                    );
                    let lw = parse_vgui_extent(
                        c.props.get(&format!("wide_{sfx}")).map(|s| s.as_str()).unwrap_or(&c.raw_wide),
                        lx,
                        vw,
                        if c.id == 0 { vw } else { 110.0 },
                    );
                    let lh = parse_vgui_extent(
                        c.props.get(&format!("tall_{sfx}")).map(|s| s.as_str()).unwrap_or(&c.raw_tall),
                        ly,
                        vh,
                        if c.id == 0 { vh } else { 24.0 },
                    );
                    let rot = c
                        .props
                        .get(&format!("rotation_{sfx}"))
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    self.aspect_overrides
                        .entry((c.stable_key.clone(), ar))
                        .or_insert(AspectLayoutOverride {
                            xpos: lx,
                            ypos: ly,
                            wide: lw,
                            tall: lh,
                            angle_deg: rot,
                        });
                }
            }
        }

        if let Some(sk) = prev_sel_key {
            self.selected_ctrl = self.controls.iter().position(|c| c.stable_key == sk);
        }
        if self.selected_ctrl.is_none() && !self.root_controls.is_empty() {
            self.selected_ctrl = Some(self.root_controls[0]);
        }

        let read_bytes_fn = |rel_path: &str| -> Option<Vec<u8>> {
            let norm = rel_path.trim_start_matches('/').replace('\\', "/");
            if let Some(lctx) = linked {
                if let Some((b, _)) = lctx.read_asset(&norm, pack, None) {
                    return Some(b);
                }
            } else if let Some(p) = pack {
                if let Some(b) = read_pack_ci(p, &norm) {
                    return Some(b);
                }
            }
            None
        };

        let hud_sprites = load_hud_texture_atlas(&read_bytes_fn);

        for ctrl in &mut self.controls {
            if ctrl.texture_ref.is_empty() {
                continue;
            }
            let key = ctrl.texture_ref.clone();
            if !self.texture_links.contains_key(&key) {
                let mut found_link = ResTextureLink {
                    raw_ref: key.clone(),
                    resolved_vmt: None,
                    found: false,
                    size_px: None,
                };
                if let Some((resolved_path, w, h, rgba)) =
                    resolve_vgui_texture_with_atlas(&key, &hud_sprites, &read_bytes_fn)
                {
                    found_link.resolved_vmt = Some(resolved_path);
                    found_link.found = true;
                    found_link.size_px = Some([w, h]);
                    if let Some(c) = ctx {
                        let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                        let tex = c.load_texture(format!("res_tex_{key}"), ci, TextureOptions::LINEAR);
                        self.textures.insert(key.clone(), tex);
                    }
                }
                self.texture_links.insert(key.clone(), found_link);
            }
            if let Some(link) = self.texture_links.get(&key) {
                ctrl.resolved_texture_path = link.resolved_vmt.clone();
            }
        }
    }

    pub fn get_layout_override(&self, stable_key: &str, aspect: ResAspectRatio) -> Option<&AspectLayoutOverride> {
        if self.per_aspect_mode {
            self.aspect_overrides
                .get(&(stable_key.to_string(), aspect))
                .or_else(|| self.shared_overrides.get(stable_key))
        } else {
            self.shared_overrides
                .get(stable_key)
                .or_else(|| self.aspect_overrides.get(&(stable_key.to_string(), aspect)))
        }
    }

    pub fn set_layout_override(&mut self, stable_key: &str, aspect: ResAspectRatio, ov: AspectLayoutOverride) {
        self.applied_lock_undo = false;
        if self.per_aspect_mode {
            self.aspect_overrides.insert((stable_key.to_string(), aspect), ov);
        } else {
            self.shared_overrides.insert(stable_key.to_string(), ov);
        }
        self.layout_dirty = true;
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.raw_text.clone());
        self.redo_stack.clear();
        self.applied_lock_undo = false;
    }

    fn undo(&mut self, ctx: Option<&egui::Context>, pack: Option<&PackFile>, linked: Option<&LinkedAssetContext>) -> bool {
        if self.applied_lock_undo {
            return false;
        }
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.raw_text.clone());
        self.raw_text = prev;
        self.aspect_overrides.clear();
        self.shared_overrides.clear();
        self.layout_dirty = self.raw_text != self.original_text;
        self.rebuild_parsed(ctx, pack, linked);
        true
    }

    fn redo(&mut self, ctx: Option<&egui::Context>, pack: Option<&PackFile>, linked: Option<&LinkedAssetContext>) -> bool {
        if self.applied_lock_undo {
            return false;
        }
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.raw_text.clone());
        self.raw_text = next;
        self.aspect_overrides.clear();
        self.shared_overrides.clear();
        self.layout_dirty = self.raw_text != self.original_text;
        self.rebuild_parsed(ctx, pack, linked);
        true
    }

    pub fn create_new_element(
        &mut self,
        kind: ResNewElementKind,
        pos_v: [f32; 2],
        ctx: Option<&egui::Context>,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
    ) {
        if self.layout_dirty {
            self.apply_edits_to_raw_text();
        }
        self.push_undo();
        let n = self.new_elem_counter;
        self.new_elem_counter += 1;
        let x = pos_v[0].round().max(0.0);
        let y = pos_v[1].round().max(0.0);
        let (key_name, block) = match kind {
            ResNewElementKind::Text => {
                let k = format!("CustomLabel{n}");
                let b = format!(
                    "\t\"{k}\"\n\t{{\n\t\t\"ControlName\"\t\t\"Label\"\n\t\t\"fieldName\"\t\t\"{k}\"\n\t\t\"xpos\"\t\t\"{x:.0}\"\n\t\t\"ypos\"\t\t\"{y:.0}\"\n\t\t\"wide\"\t\t\"180\"\n\t\t\"tall\"\t\t\"28\"\n\t\t\"zpos\"\t\t\"5\"\n\t\t\"visible\"\t\t\"1\"\n\t\t\"enabled\"\t\t\"1\"\n\t\t\"labelText\"\t\t\"Nuevo Texto {n}\"\n\t\t\"textAlignment\"\t\t\"center\"\n\t\t\"fgcolor_override\"\t\t\"255 255 255 255\"\n\t}}"
                );
                (k, b)
            }
            ResNewElementKind::Image => {
                let k = format!("CustomImage{n}");
                let sample_tex = self.texture_links.keys().next().cloned().unwrap_or_else(|| "vgui/white".into());
                let b = format!(
                    "\t\"{k}\"\n\t{{\n\t\t\"ControlName\"\t\t\"ImagePanel\"\n\t\t\"fieldName\"\t\t\"{k}\"\n\t\t\"xpos\"\t\t\"{x:.0}\"\n\t\t\"ypos\"\t\t\"{y:.0}\"\n\t\t\"wide\"\t\t\"96\"\n\t\t\"tall\"\t\t\"96\"\n\t\t\"zpos\"\t\t\"4\"\n\t\t\"visible\"\t\t\"1\"\n\t\t\"enabled\"\t\t\"1\"\n\t\t\"scaleImage\"\t\t\"1\"\n\t\t\"image\"\t\t\"{sample_tex}\"\n\t}}"
                );
                (k, b)
            }
            ResNewElementKind::Button => {
                let k = format!("CustomButton{n}");
                let b = format!(
                    "\t\"{k}\"\n\t{{\n\t\t\"ControlName\"\t\t\"Button\"\n\t\t\"fieldName\"\t\t\"{k}\"\n\t\t\"xpos\"\t\t\"{x:.0}\"\n\t\t\"ypos\"\t\t\"{y:.0}\"\n\t\t\"wide\"\t\t\"160\"\n\t\t\"tall\"\t\t\"30\"\n\t\t\"zpos\"\t\t\"6\"\n\t\t\"visible\"\t\t\"1\"\n\t\t\"enabled\"\t\t\"1\"\n\t\t\"labelText\"\t\t\"Botón {n}\"\n\t\t\"textAlignment\"\t\t\"center\"\n\t\t\"command\"\t\t\"engine echo TSedit Button {n}\"\n\t\t\"fgcolor_override\"\t\t\"255 255 255 255\"\n\t\t\"bgcolor_override\"\t\t\"48 56 72 220\"\n\t}}"
                );
                (k, b)
            }
            ResNewElementKind::Panel => {
                let k = format!("CustomPanel{n}");
                let b = format!(
                    "\t\"{k}\"\n\t{{\n\t\t\"ControlName\"\t\t\"EditablePanel\"\n\t\t\"fieldName\"\t\t\"{k}\"\n\t\t\"xpos\"\t\t\"{x:.0}\"\n\t\t\"ypos\"\t\t\"{y:.0}\"\n\t\t\"wide\"\t\t\"220\"\n\t\t\"tall\"\t\t\"120\"\n\t\t\"zpos\"\t\t\"2\"\n\t\t\"visible\"\t\t\"1\"\n\t\t\"enabled\"\t\t\"1\"\n\t\t\"bgcolor_override\"\t\t\"28 32 42 210\"\n\t}}"
                );
                (k, b)
            }
        };

        self.raw_text = insert_res_child_block(&self.raw_text, &block);
        self.layout_dirty = true;
        self.edit_mode = true;
        self.rebuild_parsed(ctx, pack, linked);
        if let Some(pos) = self.controls.iter().position(|c| c.name.eq_ignore_ascii_case(&key_name)) {
            self.selected_ctrl = Some(pos);
        }
    }

    pub fn delete_selected_control(&mut self, ctx: Option<&egui::Context>, pack: Option<&PackFile>, linked: Option<&LinkedAssetContext>) -> bool {
        let Some(cid) = self.selected_ctrl else { return false };
        if cid == 0 || cid >= self.controls.len() {
            return false;
        }
        let name = self.controls[cid].name.clone();
        let fname = self.controls[cid].field_name.clone();
        if self.layout_dirty {
            self.apply_edits_to_raw_text();
        }
        self.push_undo();
        self.raw_text = remove_res_block(&self.raw_text, &name, &fname);
        self.layout_dirty = true;
        self.selected_ctrl = None;
        self.rebuild_parsed(ctx, pack, linked);
        true
    }

    pub fn duplicate_selected_control(&mut self, ctx: Option<&egui::Context>, pack: Option<&PackFile>, linked: Option<&LinkedAssetContext>) -> bool {
        let Some(cid) = self.selected_ctrl else { return false };
        if cid == 0 || cid >= self.controls.len() {
            return false;
        }
        let c = self.controls[cid].clone();
        if self.layout_dirty {
            self.apply_edits_to_raw_text();
        }
        self.push_undo();
        let n = self.new_elem_counter;
        self.new_elem_counter += 1;
        let new_name = format!("{}_copy{n}", c.name);
        let ov = self.effective_local_layout(cid, [0.0, 0.0, self.aspect.virtual_dims().0, self.aspect.virtual_dims().1]);
        let block = format!(
            "\t\"{new_name}\"\n\t{{\n\t\t\"ControlName\"\t\t\"{}\"\n\t\t\"fieldName\"\t\t\"{new_name}\"\n\t\t\"xpos\"\t\t\"{:.0}\"\n\t\t\"ypos\"\t\t\"{:.0}\"\n\t\t\"wide\"\t\t\"{:.0}\"\n\t\t\"tall\"\t\t\"{:.0}\"\n\t\t\"zpos\"\t\t\"{}\"\n\t\t\"visible\"\t\t\"1\"\n\t\t\"enabled\"\t\t\"1\"\n\t\t\"labelText\"\t\t\"{}\"\n\t\t\"command\"\t\t\"{}\"\n\t}}",
            c.control_name,
            ov.xpos + 16.0,
            ov.ypos + 16.0,
            ov.wide,
            ov.tall,
            c.zpos,
            c.label_text,
            c.command
        );
        self.raw_text = insert_res_child_block(&self.raw_text, &block);
        self.layout_dirty = true;
        self.rebuild_parsed(ctx, pack, linked);
        if let Some(pos) = self.controls.iter().position(|x| x.name.eq_ignore_ascii_case(&new_name)) {
            self.selected_ctrl = Some(pos);
        }
        true
    }

    fn effective_local_layout(&self, cid: usize, parent_vrect: [f32; 4]) -> AspectLayoutOverride {
        let c = &self.controls[cid];
        if let Some(ov) = self.get_layout_override(&c.stable_key, self.aspect) {
            return ov.clone();
        }
        let [_px, _py, pw, ph] = parent_vrect;
        let lx = parse_vgui_coord(&c.raw_xpos, pw, 0.0);
        let ly = parse_vgui_coord(&c.raw_ypos, ph, 0.0);
        let lw = parse_vgui_extent(&c.raw_wide, lx, pw, if cid == 0 { pw } else { 110.0 });
        let lh = parse_vgui_extent(&c.raw_tall, ly, ph, if cid == 0 { ph } else { 24.0 });
        let angle = c.props.get("rotation").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        AspectLayoutOverride { xpos: lx, ypos: ly, wide: lw, tall: lh, angle_deg: angle }
    }

    fn resolve_label_for_control<'a>(&'a self, c: &'a ResControl) -> Option<&'a str> {
        if let Some(map) = self.custom_i18n.get(&c.stable_key) {
            if let Some(txt) = map.get(&self.game_lang) {
                if !txt.is_empty() {
                    return Some(txt.as_str());
                }
            }
            if let Some(txt) = map.get(&L4d2GameLang::English) {
                if !txt.is_empty() {
                    return Some(txt.as_str());
                }
            }
        }
        if c.label_text.is_empty() {
            return if c.is_button { Some(c.name.as_str()) } else { None };
        }
        if let Some(tok) = c.label_text.strip_prefix('#') {
            if let Some(found) = self.game_tokens.get(&tok.to_ascii_lowercase()) {
                return Some(found.as_str());
            }
        }
        Some(c.label_text.as_str())
    }

    fn jump_selected_to_code(&mut self) {
        self.mode = ResViewMode::SourceCode;
        if let Some(cid) = self.selected_ctrl {
            if let Some(c) = self.controls.get(cid) {
                if let Some(ln) = find_res_block_line(&self.raw_text, &c.name, &c.field_name) {
                    self.jump_to_code_line = Some(ln);
                    self.highlighted_code_line = Some(ln);
                }
            }
        }
    }

    fn apply_edits_to_raw_text(&mut self) {
        let mut text = self.raw_text.clone();
        for c in &self.controls {
            let mut kv_updates: Vec<(String, String)> = Vec::new();
            if self.user_hidden.contains(&c.stable_key) {
                kv_updates.push(("visible".into(), "0".into()));
            }
            if let Some(ov) = self.shared_overrides.get(&c.stable_key) {
                kv_updates.push(("xpos".into(), format!("{:.0}", ov.xpos)));
                kv_updates.push(("ypos".into(), format!("{:.0}", ov.ypos)));
                kv_updates.push(("wide".into(), format!("{:.0}", ov.wide)));
                kv_updates.push(("tall".into(), format!("{:.0}", ov.tall)));
                if ov.angle_deg.abs() > 0.1 {
                    kv_updates.push(("rotation".into(), format!("{:.1}", ov.angle_deg)));
                }
            }
            for &ar in ResAspectRatio::all() {
                if let Some(ov) = self.aspect_overrides.get(&(c.stable_key.clone(), ar)) {
                    let sfx = ar.tag_suffix();
                    if ar == self.aspect {
                        kv_updates.push(("xpos".into(), format!("{:.0}", ov.xpos)));
                        kv_updates.push(("ypos".into(), format!("{:.0}", ov.ypos)));
                        kv_updates.push(("wide".into(), format!("{:.0}", ov.wide)));
                        kv_updates.push(("tall".into(), format!("{:.0}", ov.tall)));
                    }
                    kv_updates.push((format!("xpos_{sfx}"), format!("{:.0}", ov.xpos)));
                    kv_updates.push((format!("ypos_{sfx}"), format!("{:.0}", ov.ypos)));
                    kv_updates.push((format!("wide_{sfx}"), format!("{:.0}", ov.wide)));
                    kv_updates.push((format!("tall_{sfx}"), format!("{:.0}", ov.tall)));
                    if ov.angle_deg.abs() > 0.1 {
                        kv_updates.push((format!("rotation_{sfx}"), format!("{:.1}", ov.angle_deg)));
                    }
                }
            }
            if let Some(cmd) = self.edited_commands.get(&c.stable_key) {
                kv_updates.push(("command".into(), cmd.clone()));
            }
            if let Some(url) = self.edited_urls.get(&c.stable_key) {
                kv_updates.push(("url".into(), url.clone()));
            }
            if let Some(tex) = self.edited_textures.get(&c.stable_key) {
                kv_updates.push(("image".into(), tex.clone()));
            }
            if let Some(fg) = self.edited_fg_colors.get(&c.stable_key) {
                kv_updates.push(("fgcolor_override".into(), format!("{} {} {} {}", fg.r(), fg.g(), fg.b(), fg.a())));
            }
            if let Some(bg) = self.edited_bg_colors.get(&c.stable_key) {
                kv_updates.push(("bgcolor_override".into(), format!("{} {} {} {}", bg.r(), bg.g(), bg.b(), bg.a())));
            }
            if let Some(&zp) = self.edited_zpos.get(&c.stable_key) {
                kv_updates.push(("zpos".into(), format!("{zp}")));
            }
            if let Some(al) = self.edited_aligns.get(&c.stable_key) {
                kv_updates.push(("textAlignment".into(), al.clone()));
            }
            if let Some(fnt) = self.edited_fonts.get(&c.stable_key) {
                kv_updates.push(("font".into(), fnt.clone()));
            }
            if let Some(map) = self.custom_i18n.get(&c.stable_key) {
                if let Some(lbl) = map.get(&self.game_lang).or_else(|| map.get(&L4d2GameLang::English)) {
                    kv_updates.push(("labelText".into(), lbl.clone()));
                }
            }
            if !kv_updates.is_empty() {
                text = patch_res_block_keys(&text, &c.name, &c.field_name, &kv_updates);
            }
        }
        self.raw_text = text;
        self.layout_dirty = false;
    }

    pub fn apply_temporary_commit(&mut self) {
        if self.layout_dirty {
            self.apply_edits_to_raw_text();
        }
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.applied_lock_undo = true;
        self.has_applied_draft = true;
        self.original_text = self.raw_text.clone();
        self.pending_save = Some(self.raw_text.clone().into_bytes());
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        lang: AppLanguage,
        fullscreen: &mut bool,
        icons: &crate::icons::IconAtlas,
        entry_path: &str,
    ) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;
        let dirty = self.raw_text != self.original_text || self.layout_dirty;
        let show_overlay = !(*fullscreen && self.fullscreen_hide_ui);

        let mut need_reparse = false;
        let mut need_apply_now = false;

        // Keyboard shortcuts: Ctrl+T rotate, Ctrl+Z/Ctrl+Y (locked after Aplicar), Ctrl+D duplicate
        if !ui.ctx().wants_keyboard_input() {
            let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
            if ctrl && ui.input(|i| i.key_pressed(egui::Key::T)) {
                self.edit_mode = true;
                self.rotate_mode = !self.rotate_mode;
                self.right_panel = ResRightPanel::Edit;
            } else if ctrl && ui.input(|i| i.key_pressed(egui::Key::Z)) && !self.applied_lock_undo {
                self.undo(Some(ui.ctx()), pack, linked);
            } else if ctrl && ui.input(|i| i.key_pressed(egui::Key::Y)) && !self.applied_lock_undo {
                self.redo(Some(ui.ctx()), pack, linked);
            } else if ctrl && ui.input(|i| i.key_pressed(egui::Key::D)) {
                self.duplicate_selected_control(Some(ui.ctx()), pack, linked);
            }
        }

        if show_overlay {
            let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
            slite_bar(ui, "res_slite_toolbar", dark, Some((icons, entry_path, false, badge_name)), |ui| {
                ui.label(
                    egui::RichText::new(self.category.label(es))
                        .strong()
                        .size(12.5),
                );
                ui.separator();
                if ui.add(segment_button("Visual VGUI / HUD", self.mode == ResViewMode::VisualVgui, dark)).clicked() {
                    self.mode = ResViewMode::VisualVgui;
                }
                if ui.add(segment_button(if es { "Código .RES" } else { ".RES Code" }, self.mode == ResViewMode::SourceCode, dark)).clicked() {
                    if self.layout_dirty {
                        self.apply_edits_to_raw_text();
                    }
                    self.jump_selected_to_code();
                }

                ui.separator();
                for &ar in ResAspectRatio::all() {
                    let popup_id = ui.make_persistent_id(("res_aspect_resolutions", ar));
                    let lbl = if self.aspect == ar {
                        format!("{} ({}×{})", ar.label(), self.active_resolution[0], self.active_resolution[1])
                    } else {
                        ar.label().to_string()
                    };
                    let resp = ui
                        .add(segment_button(&lbl, self.aspect == ar, dark))
                        .on_hover_text(if es {
                            "Clic izq.: formato | Clic der.: resoluciones disponibles"
                        } else {
                            "Left-click: aspect | Right-click: resolutions"
                        });
                    if resp.clicked() {
                        self.aspect = ar;
                        self.active_resolution = ar.default_resolution();
                    }
                    if resp.secondary_clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(215.0);
                            egui::Frame::NONE
                                .fill(Color32::from_rgb(32, 34, 38))
                                .inner_margin(Margin::symmetric(4, 4))
                                .show(ui, |ui| {
                                    for &(rw, rh, rec) in ar.resolutions() {
                                        let is_cur = self.aspect == ar && self.active_resolution == [rw, rh];
                                        let text = if rec {
                                            format!("{rw} × {rh} ({})", if es { "recomendada" } else { "recommended" })
                                        } else {
                                            format!("{rw} × {rh}")
                                        };
                                        let (rr, rresp) = ui.allocate_exact_size(Vec2::new(205.0, 26.0), Sense::click());
                                        let bg = if is_cur {
                                            Color32::from_rgb(56, 60, 68)
                                        } else if rresp.hovered() {
                                            Color32::from_rgb(46, 50, 58)
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        ui.painter().rect_filled(rr, CornerRadius::same(4), bg);
                                        if is_cur {
                                            let bar = Rect::from_min_size(Pos2::new(rr.left() + 3.0, rr.top() + 4.0), Vec2::new(3.0, rr.height() - 8.0));
                                            ui.painter().rect_filled(bar, CornerRadius::same(2), Color32::from_rgb(96, 178, 255));
                                        }
                                        ui.painter().text(
                                            Pos2::new(rr.left() + 14.0, rr.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            text,
                                            egui::FontId::proportional(13.0),
                                            Color32::WHITE,
                                        );
                                        if rresp.clicked() {
                                            self.aspect = ar;
                                            self.active_resolution = [rw, rh];
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    }
                                });
                        },
                    );
                }

                ui.separator();
                if ui.add(segment_button(if es { "Editar UI" } else { "Edit UI" }, self.edit_mode, dark)).clicked() {
                    self.edit_mode = !self.edit_mode;
                    if self.edit_mode {
                        self.right_panel = ResRightPanel::Edit;
                    }
                }
                if ui.add(segment_button(if es { "Ocultar texturas" } else { "Hide Textures" }, self.hide_textures, dark)).clicked() {
                    self.hide_textures = !self.hide_textures;
                }

                ui.separator();
                let prev_plat = self.platform;
                ui.selectable_value(&mut self.platform, ResPlatformTag::Win32, "$WIN32");
                ui.selectable_value(&mut self.platform, ResPlatformTag::Xbox360, "$X360");
                if self.platform != prev_plat {
                    need_reparse = true;
                }

                ui.separator();
                ui.checkbox(&mut self.show_wireframes, if es { "Bordes UI" } else { "Outlines" });
                ui.checkbox(&mut self.show_hidden, if es { "Ocultos" } else { "Hidden" });
                ui.checkbox(&mut self.show_grid, if es { "Cuadrícula" } else { "Grid" });
                if !self.user_hidden.is_empty() && ui.add(ruled_button(if es { "Mostrar todos" } else { "Show All" }, dark)).clicked() {
                    self.user_hidden.clear();
                }
                if ui.add(ruled_button(s.vtf_fit, dark)).clicked() {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }

                ui.separator();
                // Two mutually exclusive right panels: Inspeccionar vs Editar
                if ui.add(segment_button(if es { "Inspeccionar" } else { "Inspect" }, self.right_panel == ResRightPanel::Inspect, dark)).clicked() {
                    self.right_panel = if self.right_panel == ResRightPanel::Inspect {
                        ResRightPanel::Hidden
                    } else {
                        ResRightPanel::Inspect
                    };
                }
                if ui.add(segment_button(if es { "Editar" } else { "Edit" }, self.right_panel == ResRightPanel::Edit, dark)).clicked() {
                    self.right_panel = if self.right_panel == ResRightPanel::Edit {
                        ResRightPanel::Hidden
                    } else {
                        self.edit_mode = true;
                        ResRightPanel::Edit
                    };
                }

                if dirty {
                    ui.separator();
                    if ui.add(accent_button(if es { "Aplicar" } else { "Apply" })).clicked() {
                        need_apply_now = true;
                    }
                    if !self.applied_lock_undo && ui.add(ruled_button(if es { "Descartar" } else { "Discard" }, dark)).clicked() {
                        self.raw_text = self.original_text.clone();
                        self.aspect_overrides.clear();
                        self.shared_overrides.clear();
                        self.edited_commands.clear();
                        self.edited_urls.clear();
                        self.edited_textures.clear();
                        self.edited_fg_colors.clear();
                        self.edited_bg_colors.clear();
                        self.edited_zpos.clear();
                        self.edited_aligns.clear();
                        self.edited_fonts.clear();
                        self.custom_i18n.clear();
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.layout_dirty = false;
                        need_reparse = true;
                    }
                }
            });
            ui.add_space(4.0);
        }

        self.ensure_language_tokens(pack, linked);

        if need_apply_now {
            self.apply_temporary_commit();
            need_reparse = true;
        }
        if need_reparse {
            self.rebuild_parsed(Some(ui.ctx()), pack, linked);
        }

        if show_overlay && self.right_panel != ResRightPanel::Hidden {
            let max_w = safe_side_panel_max_width(ui.ctx(), 275.0, 0.42, 520.0);
            let panel_id = match self.right_panel {
                ResRightPanel::Inspect => "res_vgui_inspect_panel",
                ResRightPanel::Edit => "res_vgui_edit_panel",
                ResRightPanel::Hidden => "res_vgui_hidden_panel",
            };
            egui::SidePanel::right(panel_id)
                .resizable(true)
                .default_width(340.0)
                .min_width(270.0)
                .max_width(max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(10))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(8)),
                )
                .show_inside(ui, |ui| match self.right_panel {
                    ResRightPanel::Inspect => self.render_inspect_panel(ui, lang, dark),
                    ResRightPanel::Edit => self.render_edit_panel(ui, pack, linked, lang, dark),
                    ResRightPanel::Hidden => {}
                });
        }

        match self.mode {
            ResViewMode::VisualVgui => {
                self.render_visual_screen(ui, pack, linked, lang, dark, fullscreen);
            }
            ResViewMode::SourceCode => {
                self.render_code_editor(ui, pack, linked, es, dark);
            }
        }
    }

    fn render_code_editor(
        &mut self,
        ui: &mut egui::Ui,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        es: bool,
        dark: bool,
    ) {
        let line_count = self.raw_text.split('\n').count().max(1);
        let row_h = 16.5_f32;
        let jump_line = self.jump_to_code_line.take();

        well_frame(dark).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(hl) = self.highlighted_code_line {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            if es { "Línea bloque seleccionado" } else { "Selected control line" },
                            hl + 1
                        ))
                        .monospace()
                        .size(11.5)
                        .color(accent_color(dark)),
                    );
                }
                ui.label(
                    egui::RichText::new(format!("{} líneas", line_count))
                        .monospace()
                        .size(11.5)
                        .color(text_muted(dark)),
                );
            });
        });
        ui.add_space(4.0);

        let mut scroll = egui::ScrollArea::both().id_salt("res_code_editor_scroll");
        if let Some(ln) = jump_line {
            scroll = scroll.vertical_scroll_offset((ln as f32 * row_h - 40.0).max(0.0));
        }

        scroll.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Crisp Notepad++-style line number gutter highlighting the synced control's block
                let gutter_w = ((line_count.to_string().len() as f32) * 8.5 + 16.0).max(38.0);
                let total_h = (line_count as f32 * row_h + 12.0).max(ui.available_height());
                let (grect, _) = ui.allocate_exact_size(Vec2::new(gutter_w, total_h), Sense::hover());
                let gp = ui.painter_at(grect);
                gp.rect_filled(
                    grect,
                    CornerRadius::same(4),
                    if dark { Color32::from_rgb(16, 18, 23) } else { LT_WELL },
                );
                for ln in 0..line_count {
                    let y = grect.top() + 4.0 + ln as f32 * row_h + row_h * 0.5;
                    let is_hl = self.highlighted_code_line == Some(ln);
                    if is_hl {
                        let hl_r = Rect::from_min_size(Pos2::new(grect.left() + 2.0, y - row_h * 0.5), Vec2::new(grect.width() - 4.0, row_h));
                        gp.rect_filled(hl_r, CornerRadius::same(2), HL_ACCENT_SOFT);
                    }
                    gp.text(
                        Pos2::new(grect.right() - 6.0, y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{}", ln + 1),
                        egui::FontId::monospace(12.0),
                        if is_hl { HL_ACCENT } else { text_muted(dark) },
                    );
                }
                ui.add_space(6.0);

                let resp = ui.add_enabled(
                    !self.read_only,
                    egui::TextEdit::multiline(&mut self.raw_text)
                        .font(egui::FontId::monospace(12.5))
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(line_count.max(30)),
                );
                if resp.changed() {
                    self.rebuild_parsed(Some(ui.ctx()), pack, linked);
                }
            });
        });
    }

    fn render_visual_screen(
        &mut self,
        ui: &mut egui::Ui,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        lang: AppLanguage,
        dark: bool,
        fullscreen: &mut bool,
    ) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let (vw, vh) = self.aspect.virtual_dims();

        if let Some(ref err) = self.parse_error {
            ui.centered_and_justified(|ui| {
                ui.colored_label(HL_BAD, err);
            });
            return;
        }

        let avail = ui.available_size().max(Vec2::new(320.0, 220.0));
        let (outer_rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        let painter = ui.painter_at(outer_rect);

        painter.rect_filled(
            outer_rect,
            CornerRadius::same(6),
            crate::theme::STUDIO_GRAY_BG,
        );

        let corner_btn_rect = Rect::from_min_size(
            Pos2::new(outer_rect.right() - 40.0, outer_rect.bottom() - 40.0),
            Vec2::splat(30.0),
        );
        let corner_btn_resp = if outer_rect.width() > 90.0 && outer_rect.height() > 90.0 {
            let tip = if *fullscreen { s.eye_hide_tip } else { s.fullscreen_tip };
            Some(
                ui.interact(corner_btn_rect, ui.id().with("res_corner_fs"), Sense::click())
                    .on_hover_text(tip),
            )
        } else {
            None
        };
        let over_fs_btn = corner_btn_resp
            .as_ref()
            .map(|r| r.hovered() || r.is_pointer_button_down_on())
            .unwrap_or(false);

        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.0018)).clamp(0.4, 3.0);
            }
        }
        if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
            self.pan += response.drag_delta();
        }

        let pad = 28.0;
        let fit_scale = ((outer_rect.width() - pad * 2.0) / vw)
            .min((outer_rect.height() - pad * 2.0) / vh)
            .max(0.2);
        let scale = fit_scale * self.zoom;
        let screen_sz = Vec2::new(vw * scale, vh * scale);
        let screen_rect = Rect::from_center_size(outer_rect.center() + self.pan, screen_sz);

        // Draw Simulated Game Screen Viewport Backdrop
        let screen_bg = match self.category {
            ResUiCategory::Hud | ResUiCategory::HudLayout => Color32::from_rgb(20, 26, 32),
            ResUiCategory::VguiMenu => Color32::from_rgb(18, 17, 22),
            ResUiCategory::UiDialog => Color32::from_rgb(24, 27, 33),
        };
        painter.rect_filled(screen_rect, CornerRadius::same(3), screen_bg);

        if self.show_grid {
            let step = 40.0 * scale;
            let grid_c = Color32::from_rgba_unmultiplied(120, 140, 165, 22);
            let mut gx = screen_rect.left() + step;
            while gx < screen_rect.right() {
                painter.line_segment([Pos2::new(gx, screen_rect.top()), Pos2::new(gx, screen_rect.bottom())], Stroke::new(1.0_f32, grid_c));
                gx += step;
            }
            let mut gy = screen_rect.top() + step;
            while gy < screen_rect.bottom() {
                painter.line_segment([Pos2::new(screen_rect.left(), gy), Pos2::new(screen_rect.right(), gy)], Stroke::new(1.0_f32, grid_c));
                gy += step;
            }
            painter.line_segment(
                [Pos2::new(screen_rect.center().x - 8.0, screen_rect.center().y), Pos2::new(screen_rect.center().x + 8.0, screen_rect.center().y)],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(235, 160, 62, 55)),
            );
            painter.line_segment(
                [Pos2::new(screen_rect.center().x, screen_rect.center().y - 8.0), Pos2::new(screen_rect.center().x, screen_rect.center().y + 8.0)],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(235, 160, 62, 55)),
            );
        }

        // Solve VGUI layout rectangles hierarchically (respecting eye hides + per-aspect overrides!)
        let mut solved: Vec<Option<SolvedRect>> = vec![None; self.controls.len()];
        let root_ids = self.root_controls.clone();
        let parent_vrect = [0.0, 0.0, vw, vh];
        let mut draw_order: Vec<usize> = Vec::new();
        for rid in root_ids {
            self.solve_tree_with_overrides(rid, parent_vrect, screen_rect, scale, &mut solved, &mut draw_order);
        }

        // AWSD movement: moves selected UI/HUD element if one is selected; otherwise pans the camera!
        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            let shift = ui.input(|i| i.modifiers.shift);
            if let Some(cid) = self.selected_ctrl {
                if cid < self.controls.len() {
                    let step = if shift { 8.0 } else { 1.0 };
                    let mut dx = 0.0_f32;
                    let mut dy = 0.0_f32;
                    ui.input(|i| {
                        if i.key_pressed(egui::Key::A) { dx -= step; }
                        if i.key_pressed(egui::Key::D) { dx += step; }
                        if i.key_pressed(egui::Key::W) { dy -= step; }
                        if i.key_pressed(egui::Key::S) { dy += step; }
                    });
                    if dx != 0.0 || dy != 0.0 {
                        let p_vr = self.controls[cid]
                            .parent_id
                            .and_then(|pid| solved.get(pid).and_then(|s| s.as_ref().map(|x| x.parent_vrect)))
                            .unwrap_or(parent_vrect);
                        let mut ov = self.effective_local_layout(cid, p_vr);
                        ov.xpos += dx;
                        ov.ypos += dy;
                        let sk = self.controls[cid].stable_key.clone();
                        let ar = self.aspect;
                        self.set_layout_override(&sk, ar, ov);
                        self.edit_mode = true;
                        ui.ctx().request_repaint();
                    }
                }
            } else {
                let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
                let spd = 420.0 * dt * if shift { 2.0 } else { 1.0 };
                let mut delta = Vec2::ZERO;
                ui.input(|i| {
                    if i.key_down(egui::Key::W) { delta.y += spd; }
                    if i.key_down(egui::Key::S) { delta.y -= spd; }
                    if i.key_down(egui::Key::A) { delta.x += spd; }
                    if i.key_down(egui::Key::D) { delta.x -= spd; }
                });
                if delta != Vec2::ZERO {
                    self.pan += delta;
                    ui.ctx().request_repaint();
                }
            }
        }

        // Mouse drag handling in Edit UI mode (Move, Corner Resize, Ctrl+T Rotate knob)
        let ptr_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let mut hovered_id: Option<usize> = None;
        if !over_fs_btn {
            if let Some(pp) = ptr_pos {
                if outer_rect.contains(pp) {
                    for &cid in draw_order.iter().rev() {
                        if let Some(ref sr) = solved[cid] {
                            if point_in_rotated_rect(pp, sr.screen_rect, sr.angle_deg) {
                                hovered_id = Some(cid);
                                break;
                            }
                        }
                    }
                }
            }
        }

        if self.edit_mode && !over_fs_btn {
            if response.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pp) = ptr_pos {
                    let vx = (pp.x - screen_rect.left()) / scale;
                    let vy = (pp.y - screen_rect.top()) / scale;

                    // 1. Check active selected control's rotation knob or corner resize handles first
                    let mut started_handle = false;
                    if let Some(sel_id) = self.selected_ctrl {
                        if let Some(Some(ref sr)) = solved.get(sel_id) {
                            let cr = sr.screen_rect;
                            let rad = sr.angle_deg.to_radians();
                            let up = Vec2::new(rad.sin(), -rad.cos());
                            let top_mid = cr.center() + up * (cr.height() * 0.5);
                            let knob = top_mid + up * 22.0;
                            if (self.rotate_mode || sr.angle_deg.abs() > 0.1) && knob.distance(pp) <= 13.0 {
                                let p_vr = sr.parent_vrect;
                                let ov = self.effective_local_layout(sel_id, p_vr);
                                let cx = sr.vx + ov.wide * 0.5;
                                let cy = sr.vy + ov.tall * 0.5;
                                self.canvas_drag = Some(ResCanvasDrag::Rotate {
                                    ctrl_idx: sel_id,
                                    center_vx: cx,
                                    center_vy: cy,
                                    start_ang: (vy - cy).atan2(vx - cx),
                                    orig_deg: ov.angle_deg,
                                });
                                started_handle = true;
                            } else {
                                let corners = rotated_corners(cr, sr.angle_deg);
                                for (ci, cp) in corners.iter().enumerate() {
                                    if cp.distance(pp) <= 11.0 {
                                        let ov = self.effective_local_layout(sel_id, sr.parent_vrect);
                                        self.canvas_drag = Some(ResCanvasDrag::Resize {
                                            ctrl_idx: sel_id,
                                            corner: ci,
                                            start_vx: vx,
                                            start_vy: vy,
                                            orig_xpos: ov.xpos,
                                            orig_ypos: ov.ypos,
                                            orig_wide: ov.wide,
                                            orig_tall: ov.tall,
                                        });
                                        started_handle = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }

                    // 2. Otherwise drag hovered element (Rotate if rotate_mode, or Move)
                    if !started_handle {
                        if let Some(cid) = hovered_id.or(self.selected_ctrl) {
                            self.selected_ctrl = Some(cid);
                            if let Some(Some(ref sr)) = solved.get(cid) {
                                let ov = self.effective_local_layout(cid, sr.parent_vrect);
                                if self.rotate_mode {
                                    let cx = sr.vx + ov.wide * 0.5;
                                    let cy = sr.vy + ov.tall * 0.5;
                                    self.canvas_drag = Some(ResCanvasDrag::Rotate {
                                        ctrl_idx: cid,
                                        center_vx: cx,
                                        center_vy: cy,
                                        start_ang: (vy - cy).atan2(vx - cx),
                                        orig_deg: ov.angle_deg,
                                    });
                                } else {
                                    self.canvas_drag = Some(ResCanvasDrag::Move {
                                        ctrl_idx: cid,
                                        start_vx: vx,
                                        start_vy: vy,
                                        orig_xpos: ov.xpos,
                                        orig_ypos: ov.ypos,
                                    });
                                }
                            }
                        }
                    }
                }
            } else if response.dragged_by(egui::PointerButton::Primary) {
                if let (Some(pp), Some(drag)) = (ptr_pos, self.canvas_drag.clone()) {
                    let vx = (pp.x - screen_rect.left()) / scale;
                    let vy = (pp.y - screen_rect.top()) / scale;
                    match drag {
                        ResCanvasDrag::Move { ctrl_idx, start_vx, start_vy, orig_xpos, orig_ypos } => {
                            if let Some(Some(ref sr)) = solved.get(ctrl_idx) {
                                let mut ov = self.effective_local_layout(ctrl_idx, sr.parent_vrect);
                                ov.xpos = (orig_xpos + (vx - start_vx)).round();
                                ov.ypos = (orig_ypos + (vy - start_vy)).round();
                                let sk = self.controls[ctrl_idx].stable_key.clone();
                                let ar = self.aspect;
                                self.set_layout_override(&sk, ar, ov);
                            }
                        }
                        ResCanvasDrag::Resize { ctrl_idx, corner, start_vx, start_vy, orig_xpos, orig_ypos, orig_wide, orig_tall } => {
                            if let Some(Some(ref sr)) = solved.get(ctrl_idx) {
                                let dx = vx - start_vx;
                                let dy = vy - start_vy;
                                let mut ov = self.effective_local_layout(ctrl_idx, sr.parent_vrect);
                                match corner {
                                    0 => {
                                        ov.xpos = (orig_xpos + dx).round();
                                        ov.ypos = (orig_ypos + dy).round();
                                        ov.wide = (orig_wide - dx).max(8.0).round();
                                        ov.tall = (orig_tall - dy).max(8.0).round();
                                    }
                                    1 => {
                                        ov.ypos = (orig_ypos + dy).round();
                                        ov.wide = (orig_wide + dx).max(8.0).round();
                                        ov.tall = (orig_tall - dy).max(8.0).round();
                                    }
                                    2 => {
                                        ov.wide = (orig_wide + dx).max(8.0).round();
                                        ov.tall = (orig_tall + dy).max(8.0).round();
                                    }
                                    _ => {
                                        ov.xpos = (orig_xpos + dx).round();
                                        ov.wide = (orig_wide - dx).max(8.0).round();
                                        ov.tall = (orig_tall + dy).max(8.0).round();
                                    }
                                }
                                let sk = self.controls[ctrl_idx].stable_key.clone();
                                let ar = self.aspect;
                                self.set_layout_override(&sk, ar, ov);
                            }
                        }
                        ResCanvasDrag::Rotate { ctrl_idx, center_vx, center_vy, start_ang, orig_deg } => {
                            if let Some(Some(ref sr)) = solved.get(ctrl_idx) {
                                let cur_a = (vy - center_vy).atan2(vx - center_vx);
                                let mut deg = orig_deg + (cur_a - start_ang).to_degrees();
                                if ui.input(|i| i.modifiers.shift) {
                                    deg = (deg / 15.0).round() * 15.0;
                                }
                                while deg > 180.0 { deg -= 360.0; }
                                while deg < -180.0 { deg += 360.0; }
                                let mut ov = self.effective_local_layout(ctrl_idx, sr.parent_vrect);
                                ov.angle_deg = deg;
                                let sk = self.controls[ctrl_idx].stable_key.clone();
                                let ar = self.aspect;
                                self.set_layout_override(&sk, ar, ov);
                            }
                        }
                    }
                }
            } else if response.drag_stopped_by(egui::PointerButton::Primary) || !response.is_pointer_button_down_on() {
                self.canvas_drag = None;
            }
        } else {
            self.canvas_drag = None;
        }

        // Capture secondary click spawn coordinates for the right-click Crear/Añadir menu
        if response.secondary_clicked() {
            if let Some(pp) = response.interact_pointer_pos() {
                self.ctx_spawn_pos = [
                    ((pp.x - screen_rect.left()) / scale).clamp(0.0, vw - 24.0),
                    ((pp.y - screen_rect.top()) / scale).clamp(0.0, vh - 24.0),
                ];
            }
        }

        // Paint VGUI controls (supporting rotated quads + hidden texture toggle + live color/texture/label edits!)
        let sc_painter = painter.with_clip_rect(screen_rect);
        for &cid in &draw_order {
            let Some(ref sr) = solved[cid] else { continue };
            let cr = sr.screen_rect;
            let ang = sr.angle_deg;
            let ctrl = &self.controls[cid];
            let is_hov = hovered_id == Some(cid);
            let is_sel = self.selected_ctrl == Some(cid);
            let eff_cmd = self.edited_commands.get(&ctrl.stable_key).map(|s| s.as_str()).unwrap_or(&ctrl.command);
            let eff_url = self.edited_urls.get(&ctrl.stable_key).map(|s| s.as_str()).unwrap_or(&ctrl.url_link);
            let eff_tex = self.edited_textures.get(&ctrl.stable_key).map(|s| s.as_str()).unwrap_or(&ctrl.texture_ref);
            let custom_bg = self.edited_bg_colors.get(&ctrl.stable_key).copied();
            let custom_fg = self.edited_fg_colors.get(&ctrl.stable_key).copied();

            // In VGUI, `drawcolor` tints an ImagePanel texture; only `bgcolor` / `fillcolor` paints a solid rect fill!
            let bg_col = if is_hov && ctrl.is_button {
                ctrl.armed_bg_color.or(custom_bg).or(ctrl.bg_color).or(Some(Color32::from_rgba_unmultiplied(235, 160, 62, 42)))
            } else {
                custom_bg.or(ctrl.bg_color)
            };
            if let Some(fill) = bg_col {
                if fill.a() > 0 {
                    draw_rotated_filled_rect(&sc_painter, cr, ang, fill);
                }
            } else if ctrl.is_button {
                draw_rotated_filled_rect(
                    &sc_painter,
                    cr,
                    ang,
                    if is_hov {
                        Color32::from_rgba_unmultiplied(235, 160, 62, 50)
                    } else {
                        Color32::from_rgba_unmultiplied(46, 54, 68, 175)
                    },
                );
            }

            // Anchored Texture (unless hidden by SLITE "Ocultar texturas")
            if !self.hide_textures && !eff_tex.is_empty() {
                if let Some(tex) = self.textures.get(eff_tex) {
                    let img_rect = if ctrl.auto_scale_image {
                        cr
                    } else {
                        let tsz = tex.size_vec2() * scale;
                        Rect::from_min_size(cr.min, Vec2::new(tsz.x.min(cr.width()), tsz.y.min(cr.height())))
                    };
                    let tint = ctrl.draw_color.unwrap_or(Color32::WHITE);
                    draw_rotated_textured_rect(&sc_painter, img_rect, ang, tex.id(), tint);
                } else {
                    draw_rotated_stroke_rect(&sc_painter, cr, ang, Stroke::new(1.0_f32, HL_BAD.gamma_multiply(0.6)));
                }
            }

            if let Some(txt) = self.resolve_label_for_control(ctrl) {
                let txt_col = if is_hov && ctrl.is_button {
                    ctrl.armed_fg_color.or(custom_fg).unwrap_or(HL_ACCENT)
                } else {
                    custom_fg.or(ctrl.fg_color).unwrap_or(Color32::from_rgb(235, 238, 245))
                };
                let font_px = (cr.height() * 0.48).clamp(8.5, 16.0);
                sc_painter.text(
                    cr.center(),
                    egui::Align2::CENTER_CENTER,
                    txt,
                    egui::FontId::proportional(font_px),
                    txt_col,
                );
            }

            if ctrl.is_button {
                let b_stroke = if is_sel {
                    Stroke::new(2.0_f32, HL_ACCENT)
                } else if is_hov {
                    Stroke::new(1.8_f32, HL_OK)
                } else {
                    Stroke::new(1.2_f32, HL_ACCENT.gamma_multiply(0.75))
                };
                draw_rotated_stroke_rect(&sc_painter, cr, ang, b_stroke);
                if cr.width() > 26.0 && cr.height() > 14.0 {
                    let dot_pos = Pos2::new(cr.right() - 6.0, cr.top() + 6.0);
                    let dot_c = if !eff_url.is_empty() {
                        HL_COOL
                    } else if !eff_cmd.is_empty() {
                        HL_OK
                    } else {
                        HL_ACCENT
                    };
                    sc_painter.circle_filled(dot_pos, 3.0, dot_c);
                }
            } else if is_sel {
                let col = if self.rotate_mode { HL_ACCENT } else { HL_COOL };
                draw_rotated_stroke_rect(&sc_painter, cr, ang, Stroke::new(1.8_f32, col));
            } else if is_hov {
                draw_rotated_stroke_rect(&sc_painter, cr, ang, Stroke::new(1.3_f32, HL_COOL.gamma_multiply(0.75)));
            } else if self.show_wireframes {
                draw_rotated_stroke_rect(
                    &sc_painter,
                    cr,
                    ang,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(112, 184, 242, 42)),
                );
            }

            // Edit UI transform handles & Ctrl+T rotation knob
            if self.edit_mode && is_sel {
                let handle_col = if self.rotate_mode { HL_ACCENT } else { HL_COOL };
                for cp in rotated_corners(cr, ang) {
                    let hr = Rect::from_center_size(cp, Vec2::splat(7.0));
                    sc_painter.rect_filled(hr, CornerRadius::same(1), Color32::WHITE);
                    sc_painter.rect_stroke(hr, CornerRadius::same(1), Stroke::new(1.1_f32, handle_col), egui::StrokeKind::Inside);
                }
                if self.rotate_mode || ang.abs() > 0.1 {
                    let rad = ang.to_radians();
                    let up = Vec2::new(rad.sin(), -rad.cos());
                    let top_mid = cr.center() + up * (cr.height() * 0.5);
                    let knob = top_mid + up * 22.0;
                    painter.line_segment([top_mid, knob], Stroke::new(1.6_f32, HL_ACCENT));
                    painter.circle_filled(knob, 5.5, HL_ACCENT);
                    painter.circle_stroke(knob, 5.5, Stroke::new(1.3_f32, Color32::WHITE));
                }
            }
        }

        // Screen border & Aspect HUD pill
        painter.rect_stroke(screen_rect, CornerRadius::same(3), Stroke::new(1.6_f32, HL_COOL.gamma_multiply(0.8)), egui::StrokeKind::Outside);
        let awsd_hint = if self.selected_ctrl.is_some() {
            if es { "AWSD: mover elemento" } else { "AWSD: move element" }
        } else if es {
            "AWSD: mover vista"
        } else {
            "AWSD: pan camera"
        };
        let top_hud = format!(
            "{}  |  {} ({}×{} · VGUI {:.0}×{:.0})  |  {}  |  {}  |  Zoom {:.0}%",
            self.category.label(es),
            self.aspect.label(),
            self.active_resolution[0],
            self.active_resolution[1],
            vw,
            vh,
            self.game_lang.display_name(),
            awsd_hint,
            self.zoom * 100.0
        );
        painter.text(
            Pos2::new(screen_rect.left() + 4.0, screen_rect.top() - 12.0),
            egui::Align2::LEFT_CENTER,
            top_hud,
            egui::FontId::monospace(11.0),
            text_secondary(dark),
        );

        // Handle Clicks: select control, trigger button command/URL simulation, or deselect empty space
        if response.clicked() && !over_fs_btn {
            if let Some(cid) = hovered_id {
                self.selected_ctrl = Some(cid);
                let c = &self.controls[cid];
                let eff_cmd = self.edited_commands.get(&c.stable_key).cloned().unwrap_or_else(|| c.command.clone());
                let eff_url = self.edited_urls.get(&c.stable_key).cloned().unwrap_or_else(|| c.url_link.clone());
                if c.is_button || !eff_cmd.is_empty() || !eff_url.is_empty() {
                    let action_desc = describe_vgui_command(&eff_cmd, &eff_url, &c.sound_armed, es);
                    if !self.edit_mode && !eff_url.is_empty() && (eff_url.starts_with("http://") || eff_url.starts_with("https://")) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(eff_url.clone()));
                    }
                    self.last_click = Some(LastClickFeedback {
                        control_name: if c.field_name.is_empty() { c.name.clone() } else { c.field_name.clone() },
                        command: eff_cmd,
                        url: eff_url,
                        summary: action_desc,
                    });
                }
            } else {
                // Clicking empty space deselects so AWSD switches seamlessly to camera pan!
                self.selected_ctrl = None;
            }
        }

        let response = if let Some(cid) = hovered_id {
            let c = &self.controls[cid];
            let eff_cmd = self.edited_commands.get(&c.stable_key).map(|s| s.as_str()).unwrap_or(&c.command);
            let eff_url = self.edited_urls.get(&c.stable_key).map(|s| s.as_str()).unwrap_or(&c.url_link);
            let mut tip = format!("{} [{}]", c.name, c.control_name);
            if !c.enabled {
                tip.push_str(" (disabled)");
            }
            if !eff_cmd.is_empty() {
                tip.push_str(&format!("\nCommand: {eff_cmd}"));
            }
            if !eff_url.is_empty() {
                tip.push_str(&format!("\nURL: {eff_url}"));
            }
            if !c.tooltip_text.is_empty() {
                tip.push_str(&format!("\nTooltip: {}", c.tooltip_text));
            }
            if !c.texture_ref.is_empty() {
                tip.push_str(&format!("\nTexture: {}", c.texture_ref));
            }
            response.on_hover_text(tip)
        } else {
            response
        };

        if let Some(ref fb) = self.last_click {
            let toast_rect = Rect::from_min_max(
                Pos2::new(outer_rect.left() + 12.0, outer_rect.bottom() - 46.0),
                Pos2::new((outer_rect.right() - 56.0).max(outer_rect.left() + 260.0), outer_rect.bottom() - 10.0),
            );
            painter.rect_filled(toast_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(18, 22, 29, 232));
            painter.rect_stroke(toast_rect, CornerRadius::same(6), Stroke::new(1.2_f32, HL_OK), egui::StrokeKind::Inside);
            let tag = if !fb.url.is_empty() {
                &fb.url
            } else if !fb.command.is_empty() {
                &fb.command
            } else {
                "UI Button"
            };
            let msg = format!("{} -> [{}]  {}", fb.control_name, tag, fb.summary);
            painter.text(
                Pos2::new(toast_rect.left() + 12.0, toast_rect.center().y),
                egui::Align2::LEFT_CENTER,
                msg,
                egui::FontId::proportional(12.0),
                HL_OK,
            );
        }

        // Right-Click Context Menu on UI Canvas ("Crear / Añadir -> Texto, Imagen, Botón, Panel", Duplicar, ZPos, Centrar, Ocultar, Eliminar)
        let mut ctx_create: Option<ResNewElementKind> = None;
        let mut ctx_dup = false;
        let mut ctx_del = false;
        let mut ctx_goto_code = false;
        let mut ctx_toggle_hide = false;
        let mut ctx_center_h = false;
        let mut ctx_center_v = false;
        let mut ctx_z_delta: i32 = 0;

        response.context_menu(|ui| {
            ui.set_min_width(210.0);
            ui.menu_button(if es { "Crear / Añadir  ▸" } else { "Create / Add  ▸" }, |ui| {
                if ui.button(if es { "Añadir Texto (Label)" } else { "Add Text (Label)" }).clicked() {
                    ctx_create = Some(ResNewElementKind::Text);
                    ui.close_menu();
                }
                if ui.button(if es { "Añadir Imagen (ImagePanel)" } else { "Add Image (ImagePanel)" }).clicked() {
                    ctx_create = Some(ResNewElementKind::Image);
                    ui.close_menu();
                }
                if ui.button(if es { "Añadir Botón (Button)" } else { "Add Button (Button)" }).clicked() {
                    ctx_create = Some(ResNewElementKind::Button);
                    ui.close_menu();
                }
                if ui.button(if es { "Añadir Panel / Fondo (EditablePanel)" } else { "Add Panel / Box (EditablePanel)" }).clicked() {
                    ctx_create = Some(ResNewElementKind::Panel);
                    ui.close_menu();
                }
            });

            if let Some(sel_id) = self.selected_ctrl {
                if let Some(c) = self.controls.get(sel_id) {
                    ui.separator();
                    ui.label(egui::RichText::new(&c.name).strong().size(11.5).color(accent_color(dark)));
                    if ui.button(if es { "Editar en panel derecho" } else { "Open in Edit panel" }).clicked() {
                        self.right_panel = ResRightPanel::Edit;
                        self.edit_mode = true;
                        ui.close_menu();
                    }
                    if sel_id > 0 && ui.button(if es { "Duplicar elemento (Ctrl+D)" } else { "Duplicate (Ctrl+D)" }).clicked() {
                        ctx_dup = true;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Traer al frente (zpos +1)" } else { "Bring Forward (zpos +1)" }).clicked() {
                        ctx_z_delta = 1;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Enviar atrás (zpos -1)" } else { "Send Backward (zpos -1)" }).clicked() {
                        ctx_z_delta = -1;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Centrar horizontal" } else { "Center Horizontally" }).clicked() {
                        ctx_center_h = true;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Centrar vertical" } else { "Center Vertically" }).clicked() {
                        ctx_center_v = true;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Ocultar / Mostrar (Ojo)" } else { "Hide / Show (Eye)" }).clicked() {
                        ctx_toggle_hide = true;
                        ui.close_menu();
                    }
                    if ui.button("Rotar (Ctrl+T)").clicked() {
                        self.edit_mode = true;
                        self.rotate_mode = !self.rotate_mode;
                        ui.close_menu();
                    }
                    if ui.button(if es { "Ver en Código .RES" } else { "Go to .RES Code" }).clicked() {
                        ctx_goto_code = true;
                        ui.close_menu();
                    }
                    if sel_id > 0 {
                        ui.separator();
                        if ui.button(egui::RichText::new(if es { "Eliminar elemento" } else { "Delete Element" }).color(HL_BAD)).clicked() {
                            ctx_del = true;
                            ui.close_menu();
                        }
                    }
                }
            }
        });

        if let Some(kind) = ctx_create {
            let spawn = self.ctx_spawn_pos;
            self.create_new_element(kind, spawn, Some(ui.ctx()), pack, linked);
            self.right_panel = ResRightPanel::Edit;
        }
        if ctx_dup {
            self.duplicate_selected_control(Some(ui.ctx()), pack, linked);
        }
        if ctx_del {
            self.delete_selected_control(Some(ui.ctx()), pack, linked);
        }
        if ctx_goto_code {
            if self.layout_dirty {
                self.apply_edits_to_raw_text();
            }
            self.jump_selected_to_code();
        }
        if let Some(sel_id) = self.selected_ctrl {
            if let Some(c) = self.controls.get(sel_id).cloned() {
                if ctx_toggle_hide {
                    if self.user_hidden.contains(&c.stable_key) {
                        self.user_hidden.remove(&c.stable_key);
                    } else {
                        self.user_hidden.insert(c.stable_key.clone());
                    }
                    self.layout_dirty = true;
                }
                if ctx_z_delta != 0 {
                    let cur_z = self.edited_zpos.get(&c.stable_key).copied().unwrap_or(c.zpos);
                    self.edited_zpos.insert(c.stable_key.clone(), cur_z + ctx_z_delta);
                    self.layout_dirty = true;
                }
                if ctx_center_h || ctx_center_v {
                    let mut ov = self.effective_local_layout(sel_id, [0.0, 0.0, vw, vh]);
                    if ctx_center_h {
                        ov.xpos = ((vw - ov.wide) * 0.5).round();
                    }
                    if ctx_center_v {
                        ov.ypos = ((vh - ov.tall) * 0.5).round();
                    }
                    let ar = self.aspect;
                    self.set_layout_override(&c.stable_key, ar, ov);
                }
            }
        }

        // Bottom-right Square Fullscreen Expand / Fullscreen Eye button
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
    }

    fn solve_tree_with_overrides(
        &self,
        cid: usize,
        parent_vrect: [f32; 4],
        screen_rect: Rect,
        scale: f32,
        solved: &mut [Option<SolvedRect>],
        draw_order: &mut Vec<usize>,
    ) {
        let c = &self.controls[cid];
        if self.user_hidden.contains(&c.stable_key) {
            return;
        }
        if !c.visible && !self.show_hidden {
            return;
        }
        let [px, py, _pw, _ph] = parent_vrect;
        let ov = self.effective_local_layout(cid, parent_vrect);
        let vx = px + ov.xpos;
        let vy = py + ov.ypos;
        let scr = Rect::from_min_size(
            Pos2::new(screen_rect.left() + vx * scale, screen_rect.top() + vy * scale),
            Vec2::new(ov.wide * scale, ov.tall * scale),
        );
        solved[cid] = Some(SolvedRect {
            screen_rect: scr,
            vx,
            vy,
            parent_vrect,
            angle_deg: ov.angle_deg,
        });
        draw_order.push(cid);

        let mut kids = c.children.clone();
        kids.sort_by_key(|&k| {
            let kc = &self.controls[k];
            self.edited_zpos.get(&kc.stable_key).copied().unwrap_or(kc.zpos)
        });
        for kid in kids {
            self.solve_tree_with_overrides(
                kid,
                [vx, vy, ov.wide, ov.tall],
                screen_rect,
                scale,
                solved,
                draw_order,
            );
        }
    }

    fn render_inspect_panel(&mut self, ui: &mut egui::Ui, lang: AppLanguage, dark: bool) {
        let es = lang.resolve() == AppLanguage::Spanish;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if es { "Inspeccionar VGUI / .RES" } else { "Inspect VGUI / .RES" })
                    .strong()
                    .size(14.0)
                    .color(text_primary(dark)),
            );
        });
        ui.add_space(4.0);

        if !self.base_files.is_empty() {
            well_frame(dark).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("#base ({}):", self.base_files.len()))
                        .size(11.0)
                        .strong()
                        .color(cool_color(dark)),
                );
                for b in &self.base_files {
                    if ui.small_button(b).clicked() {
                        self.pending_jump_entry = Some(b.clone());
                    }
                }
            });
            ui.add_space(6.0);
        }

        let buttons: Vec<(usize, String, String, String)> = self
            .controls
            .iter()
            .filter(|c| c.is_button || !c.command.is_empty() || self.edited_urls.contains_key(&c.stable_key))
            .map(|c| {
                let lbl = if !c.label_text.is_empty() {
                    format!("{} — \"{}\"", c.name, c.label_text)
                } else {
                    c.name.clone()
                };
                let cmd = self.edited_commands.get(&c.stable_key).cloned().unwrap_or_else(|| c.command.clone());
                let url = self.edited_urls.get(&c.stable_key).cloned().unwrap_or_else(|| c.url_link.clone());
                (c.id, lbl, cmd, url)
            })
            .collect();

        if !buttons.is_empty() {
            egui::CollapsingHeader::new(format!(
                "{} ({})",
                if es { "Botones programados" } else { "Programmed Buttons" },
                buttons.len()
            ))
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("res_btn_list").max_height(130.0).show(ui, |ui| {
                    for (cid, lbl, cmd, url) in buttons {
                        let sel = self.selected_ctrl == Some(cid);
                        ui.horizontal(|ui| {
                            if ui.selectable_label(sel, &lbl).clicked() {
                                self.selected_ctrl = Some(cid);
                                let c = &self.controls[cid];
                                self.last_click = Some(LastClickFeedback {
                                    control_name: c.name.clone(),
                                    command: cmd.clone(),
                                    url: url.clone(),
                                    summary: describe_vgui_command(&cmd, &url, &c.sound_armed, es),
                                });
                            }
                            if !url.is_empty() {
                                ui.label(egui::RichText::new("URL").monospace().size(10.0).color(HL_COOL));
                            } else if !cmd.is_empty() {
                                ui.label(egui::RichText::new(&cmd).monospace().size(10.0).color(HL_OK));
                            }
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }

        if !self.texture_links.is_empty() {
            egui::CollapsingHeader::new(format!(
                "{} ({})",
                if es { "Texturas ancladas" } else { "Anchored Textures" },
                self.texture_links.len()
            ))
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("res_tex_links_scroll").max_height(120.0).show(ui, |ui| {
                    let links: Vec<ResTextureLink> = self.texture_links.values().cloned().collect();
                    for lk in links {
                        ui.horizontal(|ui| {
                            if !self.hide_textures {
                                if let Some(tex) = self.textures.get(&lk.raw_ref) {
                                    ui.image(egui::load::SizedTexture::new(tex.id(), Vec2::splat(22.0)));
                                }
                            }
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(&lk.raw_ref).monospace().size(11.0).color(if lk.found { HL_OK } else { HL_BAD }));
                                if let Some(ref rp) = lk.resolved_vmt {
                                    if ui.small_button(rp).clicked() {
                                        self.pending_jump_entry = Some(rp.clone());
                                    }
                                }
                            });
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }

        self.render_controls_tree_list(ui, es, dark);

        if let Some(cid) = self.selected_ctrl {
            if let Some(c) = self.controls.get(cid).cloned() {
                ui.add_space(6.0);
                well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} [{}]", c.name, c.control_name))
                                .strong()
                                .size(12.5)
                                .color(accent_color(dark)),
                        );
                        if ui.small_button(if es { "Ver código" } else { "Go to code" }).clicked() {
                            if self.layout_dirty {
                                self.apply_edits_to_raw_text();
                            }
                            self.jump_selected_to_code();
                        }
                    });
                    if !self.hide_textures {
                        if let Some(tex) = self.textures.get(&c.texture_ref) {
                            ui.horizontal(|ui| {
                                ui.image(egui::load::SizedTexture::new(tex.id(), Vec2::splat(40.0)));
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&c.texture_ref).monospace().size(11.0));
                                    if let Some(ref rp) = c.resolved_texture_path {
                                        if ui.small_button(rp).clicked() {
                                            self.pending_jump_entry = Some(rp.clone());
                                        }
                                    }
                                });
                            });
                        }
                    }
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().id_salt("res_inspect_props").show(ui, |ui| {
                        egui::Grid::new("res_inspect_props_grid").num_columns(2).spacing([8.0, 3.0]).striped(true).show(ui, |ui| {
                            for (k, v) in &c.props {
                                ui.label(egui::RichText::new(k).strong().size(11.0).color(text_muted(dark)));
                                ui.label(egui::RichText::new(v).monospace().size(11.0).color(text_secondary(dark)));
                                ui.end_row();
                            }
                        });
                    });
                });
            }
        }
    }

    fn render_controls_tree_list(&mut self, ui: &mut egui::Ui, es: bool, dark: bool) {
        ui.label(egui::RichText::new(if es { "Elementos HUD / VGUI (Ojo: ocultar)" } else { "HUD / VGUI Elements (Eye: hide)" }).strong().size(12.0));
        let items: Vec<(usize, usize, String, String, bool, bool)> = self
            .controls
            .iter()
            .map(|c| {
                let tag = if c.is_button || !c.command.is_empty() {
                    "[BTN] "
                } else if !c.texture_ref.is_empty() {
                    "[IMG] "
                } else {
                    ""
                };
                (
                    c.id,
                    c.depth,
                    c.stable_key.clone(),
                    format!("{tag}{} ({})", c.name, c.control_name),
                    self.user_hidden.contains(&c.stable_key),
                    c.visible,
                )
            })
            .collect();

        egui::ScrollArea::vertical()
            .id_salt("res_tree_scroll")
            .max_height(175.0)
            .show(ui, |ui| {
                for (cid, depth, skey, line, is_user_hidden, base_vis) in items {
                    let indent = depth as f32 * 8.0;
                    ui.horizontal(|ui| {
                        let eye_tip = if is_user_hidden {
                            if es { "Mostrar elemento" } else { "Show element" }
                        } else if es {
                            "Ocultar elemento"
                        } else {
                            "Hide element"
                        };
                        if small_eye_icon_button(ui, dark, is_user_hidden || !base_vis, eye_tip).clicked() {
                            if is_user_hidden {
                                self.user_hidden.remove(&skey);
                            } else {
                                self.user_hidden.insert(skey.clone());
                            }
                            self.layout_dirty = true;
                        }
                        ui.add_space(indent);
                        let sel = self.selected_ctrl == Some(cid);
                        let txt = if is_user_hidden {
                            egui::RichText::new(line).strikethrough().color(text_muted(dark))
                        } else {
                            egui::RichText::new(line)
                        };
                        if ui.selectable_label(sel, txt).clicked() {
                            self.selected_ctrl = Some(cid);
                        }
                    });
                }
            });
    }

    fn render_edit_panel(
        &mut self,
        ui: &mut egui::Ui,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        lang: AppLanguage,
        dark: bool,
    ) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dirty = self.raw_text != self.original_text || self.layout_dirty;

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if es { "Editar UI / VGUI" } else { "Edit UI / VGUI" })
                    .strong()
                    .size(14.0)
                    .color(accent_color(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if dirty && ui.add(accent_button(if es { "Aplicar" } else { "Apply" })).clicked() {
                    self.apply_temporary_commit();
                    self.rebuild_parsed(Some(ui.ctx()), pack, linked);
                }
            });
        });
        ui.add_space(4.0);

        // Quick Crear / Añadir bar
        well_frame(dark).inner_margin(Margin::same(7)).show(ui, |ui| {
            ui.label(egui::RichText::new(if es { "Crear / Añadir elemento" } else { "Create / Add Element" }).strong().size(11.5).color(cool_color(dark)));
            ui.add_space(3.0);
            let mut add_kind = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                if ui.add(ruled_button(if es { "+ Texto" } else { "+ Text" }, dark)).clicked() { add_kind = Some(ResNewElementKind::Text); }
                if ui.add(ruled_button(if es { "+ Imagen" } else { "+ Image" }, dark)).clicked() { add_kind = Some(ResNewElementKind::Image); }
                if ui.add(ruled_button(if es { "+ Botón" } else { "+ Button" }, dark)).clicked() { add_kind = Some(ResNewElementKind::Button); }
                if ui.add(ruled_button("+ Panel", dark)).clicked() { add_kind = Some(ResNewElementKind::Panel); }
            });
            if let Some(k) = add_kind {
                let (vw, vh) = self.aspect.virtual_dims();
                self.create_new_element(k, [(vw * 0.35).round(), (vh * 0.35).round()], Some(ui.ctx()), pack, linked);
            }
        });
        ui.add_space(5.0);

        // 12 Native Left 4 Dead 2 Languages strictly in Edit Panel
        well_frame(dark).inner_margin(Margin::same(7)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if es { "Idioma L4D2 (12):" } else { "L4D2 Language (12):" }).strong().size(11.5).color(HL_COOL));
                egui::ComboBox::from_id_salt("res_edit_l4d2_lang")
                    .selected_text(self.game_lang.display_name())
                    .width(ui.available_width().max(120.0))
                    .show_ui(ui, |ui| {
                        for &gl in L4d2GameLang::all() {
                            if ui.selectable_value(&mut self.game_lang, gl, gl.display_name()).changed() {
                                self.loaded_token_lang = None;
                            }
                        }
                    });
            });
            self.ensure_language_tokens(pack, linked);
        });
        ui.add_space(5.0);

        self.render_controls_tree_list(ui, es, dark);

        if let Some(cid) = self.selected_ctrl {
            if let Some(c) = self.controls.get(cid).cloned() {
                let parent_lbl: String = c
                    .parent_id
                    .and_then(|pid| self.controls.get(pid))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Root".to_string());
                let (vw, vh) = self.aspect.virtual_dims();
                let mut ov = self.effective_local_layout(cid, [0.0, 0.0, vw, vh]);
                let mut ov_changed = false;

                ui.add_space(6.0);
                egui::ScrollArea::vertical().id_salt("res_sel_editor_scroll").show(ui, |ui| {
                    well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{} [{}] · < {}", c.name, c.control_name, parent_lbl))
                                    .strong()
                                    .size(12.5)
                                    .color(accent_color(dark)),
                            );
                            if ui.small_button(if es { "Ver código" } else { "Go to code" }).clicked() {
                                if self.layout_dirty {
                                    self.apply_edits_to_raw_text();
                                }
                                self.jump_selected_to_code();
                            }
                        });

                        ui.checkbox(
                            &mut self.per_aspect_mode,
                            if es {
                                format!("Posición independiente en {}", self.aspect.label())
                            } else {
                                format!("Independent layout for {}", self.aspect.label())
                            },
                        );
                        ui.horizontal(|ui| {
                            ui.label("X:");
                            if ui.add(egui::DragValue::new(&mut ov.xpos).speed(1.0)).changed() { ov_changed = true; }
                            ui.label("Y:");
                            if ui.add(egui::DragValue::new(&mut ov.ypos).speed(1.0)).changed() { ov_changed = true; }
                            ui.label("W:");
                            if ui.add(egui::DragValue::new(&mut ov.wide).range(2.0..=2000.0).speed(1.0)).changed() { ov_changed = true; }
                            ui.label("H:");
                            if ui.add(egui::DragValue::new(&mut ov.tall).range(2.0..=2000.0).speed(1.0)).changed() { ov_changed = true; }
                        });
                        ui.horizontal(|ui| {
                            ui.label(if es { "Giro (°):" } else { "Rotate (°):" });
                            if ui.add(egui::DragValue::new(&mut ov.angle_deg).range(-180.0..=180.0).speed(1.0).suffix("°")).changed() {
                                ov_changed = true;
                            }
                            if ui.add(segment_button("Ctrl+T", self.rotate_mode, dark)).clicked() {
                                self.edit_mode = true;
                                self.rotate_mode = !self.rotate_mode;
                            }
                            let cur_z = self.edited_zpos.entry(c.stable_key.clone()).or_insert(c.zpos);
                            ui.label("Z:");
                            if ui.add(egui::DragValue::new(cur_z).range(-50..=500)).changed() {
                                self.layout_dirty = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button(if es { "Centrar H" } else { "Center H" }).clicked() {
                                ov.xpos = ((vw - ov.wide) * 0.5).round();
                                ov_changed = true;
                            }
                            if ui.small_button(if es { "Centrar V" } else { "Center V" }).clicked() {
                                ov.ypos = ((vh - ov.tall) * 0.5).round();
                                ov_changed = true;
                            }
                            if cid > 0 && ui.small_button(if es { "Duplicar" } else { "Duplicate" }).clicked() {
                                self.duplicate_selected_control(Some(ui.ctx()), pack, linked);
                            }
                            if cid > 0 && ui.small_button(if es { "Eliminar" } else { "Delete" }).clicked() {
                                self.delete_selected_control(Some(ui.ctx()), pack, linked);
                            }
                        });
                        if ov_changed {
                            self.set_layout_override(&c.stable_key, self.aspect, ov);
                            self.edit_mode = true;
                        }

                        // Colors & Visual Appearance
                        ui.separator();
                        ui.horizontal(|ui| {
                            let fg_c = self.edited_fg_colors.entry(c.stable_key.clone()).or_insert_with(|| c.fg_color.unwrap_or(Color32::WHITE));
                            ui.label(if es { "Color texto:" } else { "Text color:" });
                            if ui.color_edit_button_srgba(fg_c).changed() {
                                self.layout_dirty = true;
                            }
                            let bg_c = self.edited_bg_colors.entry(c.stable_key.clone()).or_insert_with(|| c.bg_color.unwrap_or(Color32::from_rgba_unmultiplied(32, 36, 44, 180)));
                            ui.label(if es { "Fondo:" } else { "Bg:" });
                            if ui.color_edit_button_srgba(bg_c).changed() {
                                self.layout_dirty = true;
                            }
                        });
                        let tex_ref = self.edited_textures.entry(c.stable_key.clone()).or_insert_with(|| c.texture_ref.clone());
                        ui.horizontal(|ui| {
                            ui.label(if es { "Textura:" } else { "Texture:" });
                            if ui.add(egui::TextEdit::singleline(tex_ref).desired_width(f32::INFINITY).hint_text("vgui/...")).changed() {
                                self.layout_dirty = true;
                            }
                        });
                        let al_ref = self.edited_aligns.entry(c.stable_key.clone()).or_insert_with(|| c.props.get("textalignment").cloned().unwrap_or_else(|| "center".into()));
                        ui.horizontal(|ui| {
                            ui.label(if es { "Alineación:" } else { "Align:" });
                            egui::ComboBox::from_id_salt(("res_align_c", cid))
                                .selected_text(al_ref.as_str())
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    for a in ["west", "center", "east", "north-west", "north", "south-west"] {
                                        if ui.selectable_label(al_ref.eq_ignore_ascii_case(a), a).clicked() {
                                            *al_ref = a.into();
                                            self.layout_dirty = true;
                                        }
                                    }
                                });
                        });

                        // Action & URL Link
                        ui.separator();
                        let cmd_entry = self.edited_commands.entry(c.stable_key.clone()).or_insert_with(|| c.command.clone());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Cmd:").size(11.0).color(text_muted(dark)));
                            if ui.add(egui::TextEdit::singleline(cmd_entry).desired_width(f32::INFINITY).hint_text("engine / command...")).changed() {
                                self.layout_dirty = true;
                            }
                        });
                        let url_entry = self.edited_urls.entry(c.stable_key.clone()).or_insert_with(|| c.url_link.clone());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("URL:").size(11.0).color(HL_COOL));
                            if ui.add(egui::TextEdit::singleline(url_entry).desired_width(f32::INFINITY).hint_text("https://...")).changed() {
                                self.layout_dirty = true;
                            }
                        });
                        if !url_entry.is_empty() && ui.small_button(if es { "Abrir URL asignado" } else { "Open Assigned URL" }).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url_entry.clone()));
                        }

                        // Localized Label Text Editor for the active L4D2 Language
                        ui.separator();
                        ui.label(
                            egui::RichText::new(if es {
                                format!("Texto en {}:", self.game_lang.display_name())
                            } else {
                                format!("Text in {}:", self.game_lang.display_name())
                            })
                            .strong()
                            .size(11.5)
                            .color(HL_COOL),
                        );
                        let i18n_map = self.custom_i18n.entry(c.stable_key.clone()).or_default();
                        let fallback_val = if let Some(tok) = c.label_text.strip_prefix('#') {
                            self.game_tokens.get(&tok.to_ascii_lowercase()).cloned().unwrap_or_else(|| c.label_text.clone())
                        } else {
                            c.label_text.clone()
                        };
                        let cur_txt = i18n_map.entry(self.game_lang).or_insert(fallback_val);
                        if ui.add(egui::TextEdit::singleline(cur_txt).desired_width(f32::INFINITY).hint_text(if es { "Texto traducido en este idioma..." } else { "Localized text for this language..." })).changed() {
                            self.layout_dirty = true;
                        }
                        if i18n_map.len() > 1 {
                            ui.horizontal_wrapped(|ui| {
                                for (&gl, val) in i18n_map.iter() {
                                    if !val.trim().is_empty() {
                                        let active = gl == self.game_lang;
                                        if ui.add(segment_button(&format!("{}: {}", gl.source_code(), val), active, dark)).clicked() {
                                            self.game_lang = gl;
                                            self.loaded_token_lang = None;
                                        }
                                    }
                                }
                            });
                        }
                    });
                });
            }
        }
    }
}

#[derive(Clone, Debug)]
struct SolvedRect {
    screen_rect: Rect,
    vx: f32,
    vy: f32,
    parent_vrect: [f32; 4],
    angle_deg: f32,
}

fn rotated_corners(rect: Rect, angle_deg: f32) -> [Pos2; 4] {
    let c = rect.center();
    let rad = angle_deg.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let rot = |p: Pos2| -> Pos2 {
        let d = p - c;
        Pos2::new(c.x + d.x * cos_a - d.y * sin_a, c.y + d.x * sin_a + d.y * cos_a)
    };
    [
        rot(rect.left_top()),
        rot(rect.right_top()),
        rot(rect.right_bottom()),
        rot(rect.left_bottom()),
    ]
}

fn point_in_rotated_rect(p: Pos2, rect: Rect, angle_deg: f32) -> bool {
    if angle_deg.abs() < 0.05 {
        return rect.contains(p);
    }
    let c = rect.center();
    let rad = (-angle_deg).to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let d = p - c;
    let local = Pos2::new(c.x + d.x * cos_a - d.y * sin_a, c.y + d.x * sin_a + d.y * cos_a);
    rect.contains(local)
}

fn draw_rotated_filled_rect(painter: &egui::Painter, rect: Rect, angle_deg: f32, fill: Color32) {
    if angle_deg.abs() < 0.05 {
        painter.rect_filled(rect, CornerRadius::same(2), fill);
    } else {
        painter.add(egui::Shape::convex_polygon(
            rotated_corners(rect, angle_deg).to_vec(),
            fill,
            Stroke::NONE,
        ));
    }
}

fn draw_rotated_stroke_rect(painter: &egui::Painter, rect: Rect, angle_deg: f32, stroke: Stroke) {
    if angle_deg.abs() < 0.05 {
        painter.rect_stroke(rect, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    } else {
        painter.add(egui::Shape::closed_line(
            rotated_corners(rect, angle_deg).to_vec(),
            stroke,
        ));
    }
}

fn draw_rotated_textured_rect(
    painter: &egui::Painter,
    rect: Rect,
    angle_deg: f32,
    tex_id: egui::TextureId,
    tint: Color32,
) {
    if angle_deg.abs() < 0.05 {
        painter.image(tex_id, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
        return;
    }
    let pts = rotated_corners(rect, angle_deg);
    let mut mesh = egui::Mesh::with_texture(tex_id);
    mesh.uv_rect(pts, tint);
    painter.add(egui::Shape::mesh(mesh));
}

trait MeshUvExt {
    fn uv_rect(&mut self, corners: [Pos2; 4], color: Color32);
}

impl MeshUvExt for egui::Mesh {
    fn uv_rect(&mut self, corners: [Pos2; 4], color: Color32) {
        let uvs = [
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
        ];
        for i in 0..4 {
            self.vertices.push(egui::epaint::Vertex {
                pos: corners[i],
                uv: uvs[i],
                color,
            });
        }
        self.add_triangle(0, 1, 2);
        self.add_triangle(0, 2, 3);
    }
}

fn load_l4d2_lang_tokens(
    lang: L4d2GameLang,
    pack: Option<&PackFile>,
    linked: Option<&LinkedAssetContext>,
) -> HashMap<String, String> {
    let mut tokens = HashMap::new();
    let code = lang.source_code();
    let candidates = [
        format!("resource/l4d360ui_{code}.txt"),
        format!("resource/l4d360ui_tu_{code}.txt"),
        format!("resource/left4dead2_{code}.txt"),
        format!("resource/gameui_{code}.txt"),
        format!("resource/chat_{code}.txt"),
        format!("resource/vgui_{code}.txt"),
        format!("resource/valve_{code}.txt"),
    ];
    for path in candidates {
        let bytes = if let Some(lctx) = linked {
            lctx.read_asset(&path, pack, None).map(|(b, _)| b)
        } else if let Some(p) = pack {
            read_pack_ci(p, &path)
        } else {
            None
        };
        if let Some(b) = bytes {
            let txt = decode_kv_text(&b);
            extract_kv_tokens(&txt, &mut tokens);
        }
    }
    tokens
}

fn extract_kv_tokens(text: &str, out: &mut HashMap<String, String>) {
    let (_, doc) = parse_kv_document(text);
    fn walk(n: &KvNode, out: &mut HashMap<String, String>, in_tokens: bool) {
        let now_tokens = in_tokens || n.key.eq_ignore_ascii_case("tokens");
        if now_tokens {
            if let Some(ref v) = n.value {
                out.insert(n.key.to_ascii_lowercase(), v.clone());
            }
        }
        for ch in &n.children {
            walk(ch, out, now_tokens);
        }
    }
    walk(&doc, out, false);
}

pub fn find_res_block_line(text: &str, name: &str, field_name: &str) -> Option<usize> {
    let targets: Vec<String> = [name, field_name]
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{}\"", s.to_ascii_lowercase()))
        .collect();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim().to_ascii_lowercase();
        for t in &targets {
            if trimmed == *t || trimmed.starts_with(&format!("{t} ")) || trimmed.starts_with(&format!("{t}\t")) {
                return Some(idx);
            }
        }
    }
    None
}

pub fn patch_res_block_keys(
    text: &str,
    name: &str,
    field_name: &str,
    updates: &[(String, String)],
) -> String {
    let Some(start_ln) = find_res_block_line(text, name, field_name) else {
        return text.to_string();
    };
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    // Find opening '{' and matching closing '}'
    let mut brace_open_ln = None;
    let mut depth = 0i32;
    let mut brace_close_ln = None;
    for ln in start_ln..lines.len() {
        let t = lines[ln].trim();
        if t.contains('{') {
            if brace_open_ln.is_none() {
                brace_open_ln = Some(ln);
            }
            depth += t.matches('{').count() as i32;
        }
        if t.contains('}') {
            depth -= t.matches('}').count() as i32;
            if depth <= 0 && brace_open_ln.is_some() {
                brace_close_ln = Some(ln);
                break;
            }
        }
    }
    let (Some(open_ln), Some(close_ln)) = (brace_open_ln, brace_close_ln) else {
        return text.to_string();
    };

    let mut inserted: Vec<String> = Vec::new();
    for (k, v) in updates {
        let k_low = k.to_ascii_lowercase();
        let mut found_ln = None;
        let mut sub_depth = 0i32;
        for ln in (open_ln + 1)..close_ln {
            let trimmed = lines[ln].trim();
            if trimmed.contains('{') { sub_depth += 1; }
            if sub_depth == 0 {
                let t_low = trimmed.to_ascii_lowercase();
                if t_low.starts_with(&format!("\"{k_low}\"")) {
                    found_ln = Some(ln);
                    break;
                }
            }
            if trimmed.contains('}') { sub_depth = (sub_depth - 1).max(0); }
        }
        if let Some(ln) = found_ln {
            let indent: String = lines[ln].chars().take_while(|ch| ch.is_whitespace()).collect();
            lines[ln] = format!("{indent}\"{k}\"\t\t\"{v}\"");
        } else {
            inserted.push(format!("\t\t\"{k}\"\t\t\"{v}\""));
        }
    }
    if !inserted.is_empty() {
        let mut pos = close_ln;
        for new_line in inserted {
            lines.insert(pos, new_line);
            pos += 1;
        }
    }
    let mut joined = lines.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

pub fn insert_res_child_block(text: &str, block: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    if let Some(last_brace) = lines.iter().rposition(|l| l.trim() == "}" || l.trim().ends_with('}')) {
        for (offset, b_line) in block.lines().enumerate() {
            lines.insert(last_brace + offset, b_line.to_string());
        }
    } else {
        for b_line in block.lines() {
            lines.push(b_line.to_string());
        }
    }
    let mut joined = lines.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

pub fn remove_res_block(text: &str, name: &str, field_name: &str) -> String {
    let Some(start_ln) = find_res_block_line(text, name, field_name) else {
        return text.to_string();
    };
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    let mut brace_open_ln = None;
    let mut depth = 0i32;
    let mut brace_close_ln = None;
    for ln in start_ln..lines.len() {
        let t = lines[ln].trim();
        if t.contains('{') {
            if brace_open_ln.is_none() {
                brace_open_ln = Some(ln);
            }
            depth += t.matches('{').count() as i32;
        }
        if t.contains('}') {
            depth -= t.matches('}').count() as i32;
            if depth <= 0 && brace_open_ln.is_some() {
                brace_close_ln = Some(ln);
                break;
            }
        }
    }
    if let Some(end_ln) = brace_close_ln {
        lines.drain(start_ln..=end_ln);
    }
    let mut joined = lines.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn describe_vgui_command(cmd: &str, url: &str, sound: &str, es: bool) -> String {
    if !url.is_empty() {
        return if es {
            format!("Enlace URL asignado al botón: {url}")
        } else {
            format!("URL link assigned to button: {url}")
        };
    }
    let lc = cmd.trim().to_ascii_lowercase();
    let base = if lc.is_empty() {
        if es {
            "Botón interactivo VGUI sin comando directo (controlado por C++/Script del motor)".into()
        } else {
            "Interactive VGUI button without explicit command string".into()
        }
    } else if lc.contains("addon") {
        if es { "Abre o gestiona la ventana de Addons / Workshop del juego.".into() } else { "Opens or manages the in-game Addons / Workshop panel.".into() }
    } else if lc.contains("quit") || lc.contains("exit") {
        if es { "Solicita salir / cerrar el juego o ventana actual.".into() } else { "Requests quitting/closing the game or active menu.".into() }
    } else if lc.contains("disconnect") {
        if es { "Desconecta de la partida actual y regresa al menú principal.".into() } else { "Disconnects from current session back to main menu.".into() }
    } else if lc.contains("openoptions") || lc.contains("options") {
        if es { "Abre el panel de configuración y ajustes del motor Source.".into() } else { "Opens Source Engine settings/options dialog.".into() }
    } else if lc.starts_with("engine ") {
        let c = cmd.trim()[7..].trim();
        if es { format!("Ejecuta comando de consola en el motor: `{c}`") } else { format!("Executes engine console command: `{c}`") }
    } else if lc.starts_with("gamemenucommand ") {
        let c = cmd.trim()[16..].trim();
        if es { format!("Dispara acción nativa del menú del juego: `{c}`") } else { format!("Triggers native game menu action: `{c}`") }
    } else if es {
        format!("Ejecuta señal/comando VGUI: `{cmd}`")
    } else {
        format!("Executes VGUI action/command: `{cmd}`")
    };
    if sound.is_empty() {
        base
    } else if es {
        format!("{base} (Sonido hover: {sound})")
    } else {
        format!("{base} (Hover sound: {sound})")
    }
}

fn decode_kv_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn load_res_with_bases(
    file_path: &str,
    text: &str,
    read_text: &dyn Fn(&str) -> Option<String>,
    visited: &mut HashSet<String>,
    base_list: &mut Vec<String>,
) -> KvNode {
    visited.insert(file_path.replace('\\', "/").to_ascii_lowercase());
    let (bases, main_node) = parse_kv_document(text);

    let mut merged = KvNode {
        key: main_node.key.clone(),
        value: None,
        cond: None,
        children: Vec::new(),
    };
    let parent_dir = file_path.replace('\\', "/").rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();

    for b in bases {
        let cand = resolve_base_path(&parent_dir, &b);
        let key_l = cand.to_ascii_lowercase();
        if visited.contains(&key_l) {
            continue;
        }
        base_list.push(cand.clone());
        let resolved_text = read_text(&cand).or_else(|| read_text(b.trim_start_matches('/')));
        if let Some(bt) = resolved_text {
            let sub = load_res_with_bases(&cand, &bt, read_text, visited, base_list);
            merge_kv_children(&mut merged, &sub);
        }
    }
    merge_kv_children(&mut merged, &main_node);
    merged
}

fn resolve_base_path(parent_dir: &str, raw_base: &str) -> String {
    let clean = raw_base.trim().trim_matches('"').replace('\\', "/");
    if clean.contains('/') || parent_dir.is_empty() {
        clean.trim_start_matches('/').to_string()
    } else {
        format!("{}/{}", parent_dir.trim_end_matches('/'), clean)
    }
}

fn merge_kv_children(dst: &mut KvNode, src: &KvNode) {
    if dst.key.is_empty() && !src.key.is_empty() {
        dst.key = src.key.clone();
    }
    for ch in &src.children {
        if let Some(existing) = dst.children.iter_mut().find(|d| d.key.eq_ignore_ascii_case(&ch.key)) {
            if ch.value.is_some() {
                existing.value = ch.value.clone();
            }
            merge_kv_children(existing, ch);
        } else {
            dst.children.push(ch.clone());
        }
    }
}

fn tokenize_kv(text: &str) -> (Vec<String>, Vec<String>) {
    let mut base_includes = Vec::new();
    let mut tokens = Vec::new();
    let clean = text.strip_prefix('\u{FEFF}').unwrap_or(text);

    for raw_line in clean.lines() {
        let mut line = raw_line;
        let mut in_q = false;
        let bytes = raw_line.as_bytes();
        for idx in 0..bytes.len() {
            if bytes[idx] == b'"' {
                in_q = !in_q;
            } else if !in_q && bytes[idx] == b'/' && idx + 1 < bytes.len() && bytes[idx + 1] == b'/' {
                line = &raw_line[..idx];
                break;
            }
        }
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#base") {
            let p = rest.trim().trim_matches('"').to_string();
            if !p.is_empty() {
                base_includes.push(p);
            }
            continue;
        }
        if trimmed.starts_with("#include") {
            let rest = trimmed.trim_start_matches("#include").trim().trim_matches('"');
            if !rest.is_empty() {
                base_includes.push(rest.to_string());
            }
            continue;
        }

        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '{' || c == '}' {
                tokens.push(c.to_string());
                i += 1;
                continue;
            }
            if c == '"' {
                i += 1;
                let mut buf = String::new();
                while i < chars.len() && chars[i] != '"' {
                    buf.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
                tokens.push(buf);
                continue;
            }
            let mut buf = String::new();
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' && chars[i] != '}' {
                buf.push(chars[i]);
                i += 1;
            }
            tokens.push(buf);
        }
    }
    (base_includes, tokens)
}

fn parse_kv_document(text: &str) -> (Vec<String>, KvNode) {
    let (bases, tokens) = tokenize_kv(text);
    let mut pos = 0usize;
    let mut roots = Vec::new();
    while pos < tokens.len() {
        if tokens[pos] == "{" || tokens[pos] == "}" {
            pos += 1;
            continue;
        }
        let key = tokens[pos].clone();
        pos += 1;
        let mut cond = None;
        if pos < tokens.len() && tokens[pos].starts_with('[') && tokens[pos].ends_with(']') {
            cond = Some(tokens[pos].clone());
            pos += 1;
        }
        if pos < tokens.len() && tokens[pos] == "{" {
            pos += 1;
            let children = parse_kv_block(&tokens, &mut pos);
            roots.push(KvNode { key, value: None, cond, children });
        } else if pos < tokens.len() && tokens[pos] != "}" {
            let val = tokens[pos].clone();
            pos += 1;
            let mut c2 = cond;
            if pos < tokens.len() && tokens[pos].starts_with('[') && tokens[pos].ends_with(']') {
                c2 = Some(tokens[pos].clone());
                pos += 1;
            }
            roots.push(KvNode { key, value: Some(val), cond: c2, children: Vec::new() });
        }
    }
    if roots.len() == 1 {
        (bases, roots.remove(0))
    } else {
        let key = roots.first().map(|r| r.key.clone()).unwrap_or_else(|| "VGUI".into());
        (bases, KvNode { key, value: None, cond: None, children: roots })
    }
}

fn parse_kv_block(tokens: &[String], pos: &mut usize) -> Vec<KvNode> {
    let mut list = Vec::new();
    while *pos < tokens.len() {
        if tokens[*pos] == "}" {
            *pos += 1;
            break;
        }
        if tokens[*pos] == "{" {
            *pos += 1;
            continue;
        }
        let key = tokens[*pos].clone();
        *pos += 1;
        let mut cond = None;
        if *pos < tokens.len() && tokens[*pos].starts_with('[') && tokens[*pos].ends_with(']') {
            cond = Some(tokens[*pos].clone());
            *pos += 1;
        }
        if *pos < tokens.len() && tokens[*pos] == "{" {
            *pos += 1;
            let children = parse_kv_block(tokens, pos);
            list.push(KvNode { key, value: None, cond, children });
        } else if *pos < tokens.len() && tokens[*pos] != "}" {
            let val = tokens[*pos].clone();
            *pos += 1;
            if *pos < tokens.len() && tokens[*pos].starts_with('[') && tokens[*pos].ends_with(']') {
                cond = Some(tokens[*pos].clone());
                *pos += 1;
            }
            list.push(KvNode { key, value: Some(val), cond, children: Vec::new() });
        }
    }
    list
}

fn eval_cond(cond: Option<&str>, platform: ResPlatformTag) -> bool {
    let Some(c) = cond else { return true };
    let lc = c.trim_matches(|ch| ch == '[' || ch == ']').trim().to_ascii_lowercase();
    if lc.is_empty() {
        return true;
    }
    let check_atom = |atom: &str| -> bool {
        let neg = atom.starts_with('!');
        let tag = atom.trim_start_matches('!');
        let matched = match tag {
            "$win32" | "$pc" => platform == ResPlatformTag::Win32,
            "$x360" | "$console" | "$gameconsole" | "$ps3" | "$osx" | "$linux" => {
                platform == ResPlatformTag::Xbox360 && tag == "$x360"
            }
            "$english" | "$spanish" => true,
            _ => true,
        };
        if neg { !matched } else { matched }
    };
    if lc.contains("||") {
        lc.split("||").any(|p| check_atom(p.trim()))
    } else if lc.contains("&&") {
        lc.split("&&").all(|p| check_atom(p.trim()))
    } else {
        check_atom(&lc)
    }
}

fn build_controls_from_kv(
    node: &KvNode,
    depth: usize,
    parent_id: Option<usize>,
    parent_key: &str,
    platform: ResPlatformTag,
    out: &mut Vec<ResControl>,
    root_ids: &mut Vec<usize>,
) {
    if !eval_cond(node.cond.as_deref(), platform) {
        return;
    }
    let mut props: BTreeMap<String, String> = BTreeMap::new();
    let mut sub_blocks: Vec<&KvNode> = Vec::new();
    for ch in &node.children {
        if !eval_cond(ch.cond.as_deref(), platform) {
            continue;
        }
        if let Some(ref val) = ch.value {
            props.insert(ch.key.to_ascii_lowercase(), val.clone());
        } else if !ch.children.is_empty() {
            sub_blocks.push(ch);
        }
    }

    let get_s = |k: &str| props.get(k).cloned().unwrap_or_default();
    let get_b = |k: &str, default: bool| match props.get(k).map(|s| s.trim().to_ascii_lowercase()) {
        Some(v) => !matches!(v.as_str(), "0" | "false" | "no"),
        None => default,
    };

    let field_name = get_s("fieldname");
    let control_name = get_s("controlname");
    let command = get_s("command");
    let url_link = get_s("url");
    let label_text = get_s("labeltext");
    let tooltip_text = get_s("tooltiptext");
    let sound_armed = get_s("sound_armed");
    let texture_ref = [
        "image",
        "icon",
        "icon_texture",
        "fgimage",
        "bgimage",
        "healthbar_image_high",
        "healthbar_image_medium",
        "healthbar_image_low",
        "healthbar_image_grey",
        "healthbar_image_high_ticks",
        "image_active",
        "image_inactive",
    ]
    .iter()
    .find_map(|k| props.get(*k).filter(|v| !v.is_empty()).cloned())
    .unwrap_or_default();

    let cname_l = control_name.to_ascii_lowercase();
    let name_l = node.key.to_ascii_lowercase();
    let is_button = !command.is_empty()
        || !url_link.is_empty()
        || cname_l.contains("button")
        || name_l.contains("button")
        || name_l.starts_with("btn");

    let parse_opt_col = |keys: &[&str]| -> Option<Color32> {
        keys.iter().find_map(|k| props.get(*k).and_then(|v| parse_vgui_color(v)))
    };

    let stable_key = if parent_key.is_empty() {
        name_l
    } else {
        format!("{parent_key}/{name_l}")
    };

    let id = out.len();
    let ctrl = ResControl {
        id,
        depth,
        parent_id,
        stable_key: stable_key.clone(),
        name: node.key.clone(),
        field_name: if field_name.is_empty() { node.key.clone() } else { field_name },
        control_name: if control_name.is_empty() { "Panel".into() } else { control_name },
        label_text,
        command,
        url_link,
        tooltip_text,
        sound_armed,
        texture_ref,
        resolved_texture_path: None,
        raw_xpos: get_s("xpos"),
        raw_ypos: get_s("ypos"),
        raw_wide: get_s("wide"),
        raw_tall: get_s("tall"),
        zpos: props.get("zpos").and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0),
        visible: get_b("visible", true),
        enabled: get_b("enabled", true),
        auto_scale_image: get_b("scaleimage", true),
        draw_color: parse_opt_col(&["drawcolor", "drawcolor_override"]),
        fg_color: parse_opt_col(&["fgcolor_override", "fgcolor"]),
        bg_color: parse_opt_col(&["bgcolor_override", "bgcolor", "fillcolor"]),
        armed_fg_color: parse_opt_col(&["armedfgcolor_override", "armedfgcolor"]),
        armed_bg_color: parse_opt_col(&["armedbgcolor_override", "armedbgcolor"]),
        is_button,
        props,
        children: Vec::new(),
    };
    out.push(ctrl);

    if let Some(pid) = parent_id {
        out[pid].children.push(id);
    } else {
        root_ids.push(id);
    }

    for sub in sub_blocks {
        build_controls_from_kv(sub, depth + 1, Some(id), &stable_key, platform, out, root_ids);
    }
}

pub fn parse_vgui_coord(raw: &str, parent_extent: f32, default: f32) -> f32 {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return default;
    }
    if s == "c" {
        return parent_extent * 0.5;
    }
    if let Some(rest) = s.strip_prefix("c") {
        let off = rest.parse::<f32>().unwrap_or(0.0);
        return parent_extent * 0.5 + off;
    }
    if s == "r" {
        return parent_extent;
    }
    if let Some(rest) = s.strip_prefix("r") {
        let off = rest.parse::<f32>().unwrap_or(0.0);
        return parent_extent - off.abs();
    }
    s.parse::<f32>().unwrap_or(default)
}

pub fn parse_vgui_extent(raw: &str, pos: f32, parent_extent: f32, default: f32) -> f32 {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return default;
    }
    if let Some(rest) = s.strip_prefix("f") {
        let margin = rest.parse::<f32>().unwrap_or(0.0);
        return (parent_extent - pos - margin).max(4.0);
    }
    if let Some(rest) = s.strip_prefix("p") {
        let pct = rest.parse::<f32>().unwrap_or(100.0) / 100.0;
        return (parent_extent * pct).max(4.0);
    }
    s.parse::<f32>().map(|v| v.max(2.0)).unwrap_or(default)
}

fn parse_vgui_color(raw: &str) -> Option<Color32> {
    let t = raw.trim();
    let parts: Vec<f32> = t
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if parts.len() >= 3 {
        let r = parts[0].clamp(0.0, 255.0) as u8;
        let g = parts[1].clamp(0.0, 255.0) as u8;
        let b = parts[2].clamp(0.0, 255.0) as u8;
        let a = if parts.len() >= 4 { parts[3].clamp(0.0, 255.0) as u8 } else { 255 };
        return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
    }
    match t.to_ascii_lowercase().as_str() {
        "white" => Some(Color32::WHITE),
        "black" => Some(Color32::BLACK),
        "blank" | "none" | "transparentblack" => Some(Color32::from_rgba_unmultiplied(0, 0, 0, 0)),
        "orange" | "tanlight" => Some(HL_ACCENT),
        "tandark" => Some(Color32::from_rgb(36, 34, 32)),
        "red" => Some(HL_BAD),
        "green" => Some(HL_OK),
        _ => None,
    }
}

#[derive(Clone, Debug)]
struct HudSpriteEntry {
    file: String,
    rect: Option<[u32; 4]>,
}

fn load_hud_texture_atlas(read_fn: &dyn Fn(&str) -> Option<Vec<u8>>) -> HashMap<String, HudSpriteEntry> {
    let mut map = HashMap::new();
    for path in ["scripts/mod_textures.txt", "scripts/hud_textures.txt"] {
        let Some(bytes) = read_fn(path) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let kv = vpkedit_core::kv1::KV1::parse(&text);
        let Some(root) = kv.children.first() else { continue };
        let Some(tex_data) = root.get("TextureData") else { continue };
        for child in &tex_data.children {
            let Some(file_node) = child.get("file") else { continue };
            let file = file_node.value.trim().to_string();
            if file.is_empty() {
                continue;
            }
            let x = child.get("x").and_then(|n| n.value.trim().parse::<u32>().ok());
            let y = child.get("y").and_then(|n| n.value.trim().parse::<u32>().ok());
            let w = child.get("width").and_then(|n| n.value.trim().parse::<u32>().ok());
            let h = child.get("height").and_then(|n| n.value.trim().parse::<u32>().ok());
            let rect = match (x, y, w, h) {
                (Some(x), Some(y), Some(w), Some(h)) if w > 0 && h > 0 => Some([x, y, w, h]),
                _ => None,
            };
            map.insert(child.key.to_ascii_lowercase(), HudSpriteEntry { file, rect });
        }
    }
    map
}

fn crop_rgba_subrect(src: &[u8], sw: u32, sh: u32, rect: [u32; 4]) -> Option<(u32, u32, Vec<u8>)> {
    let [rx, ry, rw, rh] = rect;
    if rx >= sw || ry >= sh || rw == 0 || rh == 0 {
        return None;
    }
    let cw = rw.min(sw - rx);
    let ch = rh.min(sh - ry);
    let mut out = vec![0u8; (cw * ch * 4) as usize];
    for row in 0..ch {
        let src_start = (((ry + row) * sw + rx) * 4) as usize;
        let dst_start = (row * cw * 4) as usize;
        let len = (cw * 4) as usize;
        if src_start + len <= src.len() {
            out[dst_start..dst_start + len].copy_from_slice(&src[src_start..src_start + len]);
        }
    }
    Some((cw, ch, out))
}

fn resolve_vgui_texture_with_atlas(
    raw_ref: &str,
    atlas: &HashMap<String, HudSpriteEntry>,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<(String, u32, u32, Vec<u8>)> {
    let low = raw_ref.trim().to_ascii_lowercase();
    if let Some(entry) = atlas.get(&low) {
        if let Some((path, w, h, rgba)) = resolve_vgui_texture(&entry.file, read_fn) {
            if let Some(sub) = entry.rect {
                if let Some((cw, ch, cropped)) = crop_rgba_subrect(&rgba, w, h, sub) {
                    return Some((path, cw, ch, cropped));
                }
            }
            return Some((path, w, h, rgba));
        }
    }
    resolve_vgui_texture(raw_ref, read_fn)
}

fn resolve_vgui_texture(
    raw_ref: &str,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<(String, u32, u32, Vec<u8>)> {
    let mut clean = raw_ref.trim().replace('\\', "/");
    while clean.starts_with("../") || clean.starts_with("./") {
        if let Some(rest) = clean.strip_prefix("../") {
            clean = rest.to_string();
        } else if let Some(rest) = clean.strip_prefix("./") {
            clean = rest.to_string();
        }
    }
    let mut clean = clean.trim_start_matches('/').to_string();
    if let Some(rest) = clean.to_ascii_lowercase().strip_prefix("materials/") {
        let _ = rest;
        clean = clean["materials/".len()..].to_string();
    }
    let no_ext = clean.strip_suffix(".vmt").or_else(|| clean.strip_suffix(".vtf")).unwrap_or(&clean);

    let mut vmt_cands = vec![
        format!("materials/vgui/{no_ext}.vmt"),
        format!("materials/{no_ext}.vmt"),
        format!("{no_ext}.vmt"),
    ];
    if no_ext.to_ascii_lowercase().starts_with("vgui/") {
        vmt_cands.insert(0, format!("materials/{no_ext}.vmt"));
    }
    for cand in &vmt_cands {
        if let Some(res) = resolve_vmt_texture_with(cand, read_fn) {
            return Some((cand.clone(), res.width, res.height, res.rgba));
        }
    }

    let vtf_cands = [
        format!("materials/vgui/{no_ext}.vtf"),
        format!("materials/{no_ext}.vtf"),
        format!("{no_ext}.vtf"),
    ];
    for cand in &vtf_cands {
        if let Some(bytes) = read_fn(cand) {
            if let Ok(vtf) = vpkedit_core::vtf::Vtf::parse(&bytes) {
                let (w, h, _) = vtf.mip_dimensions(0);
                if let Ok(rgba) = vtf.get_image_rgba8888(0, 0, 0, 0) {
                    return Some((cand.clone(), w, h, rgba));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn res_aspects_resolutions_and_no_3x3_3x4() {
        let all = ResAspectRatio::all();
        assert_eq!(all.len(), 4);
        assert!(all.iter().all(|a| a.label() != "3:3" && a.label() != "3:4"));
        assert_eq!(ResAspectRatio::Wide16x9.default_resolution(), [1920, 1080]);
        assert_eq!(ResAspectRatio::Classic4x3.default_resolution(), [1024, 768]);
        assert!((parse_vgui_coord("c-100", 854.0, 0.0) - 327.0).abs() < 0.01);
        assert!((parse_vgui_coord("r-50", 854.0, 0.0) - 804.0).abs() < 0.01);
        assert!((parse_vgui_extent("f0", 12.0, 480.0, 100.0) - 468.0).abs() < 0.01);
    }

    #[test]
    fn res_per_aspect_coords_languages_url_and_code_line_sync() {
        let main = r#"
        "HudLayout"
        {
            "HudDamageIndicator"
            {
                "fieldName" "HudDamageIndicator"
                "ControlName" "Panel"
                "xpos" "200"
                "ypos" "50"
                "wide" "64"
                "tall" "64"
            }
            "bottonreset"
            {
                "ControlName" "Button"
                "fieldName" "ChatFiltersButton"
                "xpos" "225"
                "ypos" "2"
                "wide" "45"
                "tall" "15"
                "labelText" "My friends"
                "url" "https://discord.gg/test"
            }
        }"#;
        let mut prev = ResPreview::new();
        prev.raw_text = main.to_string();
        prev.original_text = main.to_string();
        prev.rebuild_parsed(None, None, None);

        // Verify eye toggle hides HudDamageIndicator
        let dmg_key = "hudlayout/huddamageindicator";
        prev.user_hidden.insert(dmg_key.into());
        assert!(prev.user_hidden.contains(dmg_key));

        // Verify independent 16:9 vs 4:3 positions
        let btn_key = "hudlayout/bottonreset";
        prev.aspect = ResAspectRatio::Wide16x9;
        prev.set_layout_override(btn_key, ResAspectRatio::Wide16x9, AspectLayoutOverride {
            xpos: 200.0, ypos: 50.0, wide: 80.0, tall: 24.0, angle_deg: 15.0,
        });
        prev.aspect = ResAspectRatio::Classic4x3;
        prev.set_layout_override(btn_key, ResAspectRatio::Classic4x3, AspectLayoutOverride {
            xpos: 60.0, ypos: 90.0, wide: 70.0, tall: 24.0, angle_deg: 0.0,
        });
        assert_eq!(prev.get_layout_override(btn_key, ResAspectRatio::Wide16x9).unwrap().xpos, 200.0);
        assert_eq!(prev.get_layout_override(btn_key, ResAspectRatio::Classic4x3).unwrap().xpos, 60.0);

        // Verify 12 L4D2 languages + custom translation lookup
        assert_eq!(L4d2GameLang::all().len(), 12);
        let mut i18n = BTreeMap::new();
        i18n.insert(L4d2GameLang::English, "My friends".into());
        i18n.insert(L4d2GameLang::Spanish, "Estos son mis amigos".into());
        i18n.insert(L4d2GameLang::Italian, "I miei amici".into());
        prev.custom_i18n.insert(btn_key.into(), i18n);
        prev.game_lang = L4d2GameLang::Spanish;
        let btn = prev.controls.iter().find(|c| c.stable_key == btn_key).unwrap();
        assert_eq!(prev.resolve_label_for_control(btn), Some("Estos son mis amigos"));

        // Verify jumping directly to "bottonreset" line in .res code + patching
        let ln = find_res_block_line(&prev.raw_text, "bottonreset", "ChatFiltersButton").unwrap();
        assert!(prev.raw_text.lines().nth(ln).unwrap().contains("bottonreset"));

        // Verify creating elements via right-click/Add menu + Ctrl+Z works before Apply and locks after Apply
        prev.create_new_element(ResNewElementKind::Text, [120.0, 80.0], None, None, None);
        assert!(prev.controls.iter().any(|c| c.name == "CustomLabel1"));
        assert!(!prev.is_apply_undo_locked());
        prev.apply_temporary_commit();
        assert!(prev.raw_text.contains("xpos_16x9"));
        assert!(prev.raw_text.contains("xpos_4x3"));
        assert!(prev.is_apply_undo_locked());
        assert!(prev.has_unsaved_draft());
        assert!(!prev.undo(None, None, None));
        assert!(prev.take_save().is_some());
    }

    #[test]
    fn res_relative_paths_healthbar_and_hud_atlas_crop() {
        let mut sheet = vec![20u8; 4 * 4 * 4];
        // Paint bottom-right 2x2 quadrant red
        for y in 2..4 {
            for x in 2..4 {
                let i = (y * 4 + x) * 4;
                sheet[i] = 240;
                sheet[i + 1] = 30;
                sheet[i + 2] = 30;
                sheet[i + 3] = 255;
            }
        }
        let vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            4,
            4,
            &sheet,
            &vpkedit_core::vtf::VtfCreateOptions {
                format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                generate_mipmaps: false,
                generate_thumbnail: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();

        let mod_txt = br#"
        "sprites/640_hud"
        {
            TextureData
            {
                "icon_skull"
                {
                    "file" "vgui/hud/iconsheet"
                    "x" "2"
                    "y" "2"
                    "width" "2"
                    "height" "2"
                }
            }
        }"#
        .to_vec();

        let read_fn = |p: &str| -> Option<Vec<u8>> {
            if p.eq_ignore_ascii_case("scripts/mod_textures.txt") {
                Some(mod_txt.clone())
            } else if p.eq_ignore_ascii_case("materials/vgui/hud/iconsheet.vtf")
                || p.eq_ignore_ascii_case("materials/vgui/s_panel_background.vtf")
            {
                Some(vtf.clone())
            } else {
                None
            }
        };

        let rel = resolve_vgui_texture("../vgui/s_panel_background", &read_fn)
            .expect("../vgui/ prefix must resolve");
        assert_eq!((rel.1, rel.2), (4, 4));

        let atlas = load_hud_texture_atlas(&read_fn);
        let (_, cw, ch, cropped) = resolve_vgui_texture_with_atlas("icon_skull", &atlas, &read_fn)
            .expect("atlas icon_skull must resolve & crop");
        assert_eq!((cw, ch), (2, 2));
        assert_eq!(cropped[0], 240);

        let mut prev = ResPreview::new();
        let hud_txt = r#""Resource/UI/HUD/TeammatePanel.res"
            {
                "CustomCrosshair" { "ControlName" "ImagePanel" "drawcolor" "255 255 255 255" "image" "gfx\vgui\defaultweapon" }
                "Health" { "ControlName" "HealthBar" "healthbar_image_high" "vgui/hud/avhud2/avhud2_health_green" }
            }"#;
        prev.raw_text = hud_txt.to_string();
        prev.original_text = hud_txt.to_string();
        prev.rebuild_parsed(None, None, None);
        let ch_ctrl = prev.controls.iter().find(|c| c.name == "CustomCrosshair").unwrap();
        assert_eq!(ch_ctrl.draw_color, Some(Color32::WHITE));
        assert_eq!(ch_ctrl.bg_color, None);
        let hp_ctrl = prev.controls.iter().find(|c| c.name == "Health").unwrap();
        assert_eq!(hp_ctrl.texture_ref, "vgui/hud/avhud2/avhud2_health_green");
    }
}
