use crate::asset_context::LinkedAssetContext;
use crate::audio_preview::AudioPreview;
use crate::bsp_preview::BspPreview;
use crate::dialogs::{
    default_pack_dialog, render_dialogs, CreateFolderDialogState, DeleteVpkPromptState,
    DialogOutcome, DialogsState, EntryDialogState, MdlExtractDialogState, PackFileDialogOptions,
    RenameDialogState, SaveVpkPromptState, URL_DISCORD, URL_KOFI, URL_PAYPAL,
};
use crate::dir_preview::{DirAction, DirPreview};
use crate::discord_rpc::{format_discord_details, format_discord_idle_state, DiscordRpcClient, DiscordRpcStatus};
use crate::dll_preview::DllPreview;
use crate::dmx_preview::DmxPreview;
use crate::hex_preview::HexPreview;
use crate::i18n::tr;
use crate::icons::{IconAtlas, IconKind};
use crate::image_preview::ImagePreview;
use crate::mdl_preview::MdlPreview;
use crate::options::{AppLanguage, AppOptions, AppTheme, DiscordLocale, DiscordPrivacyMode};
use crate::pcf_preview::PcfPreview;
use crate::res_preview::ResPreview;
use crate::steam_art::{draw_steam_library_card, SteamArtCache, SteamCardAction};
use crate::text_preview::TextPreview;
use crate::texture_preview::TexturePreview;
use crate::theme::{
    accent_color, apply_theme, border_color, bottombar_frame, cool_color,
    draw_chevron_left, draw_chevron_right, draw_home_glyph, hamburger_menu_icon_button,
    install_program_fonts, is_dark_theme, nav_tool_button, panel_frame, ruled_button,
    safe_side_panel_max_width, segment_button, sidebar_frame, text_muted, text_primary,
    text_secondary, topbar_frame, well_frame, HL_ACCENT_SOFT, HL_HOVER, HL_OK, HL_PANEL,
    HL_WELL, LT_HOVER, LT_PANEL, LT_WELL,
};
use crate::tree::{EntryTree, ExplorerFilterSet, ExplorerFormat};
use crate::updater::{UpdateCheckState, UpdateChecker, CURRENT_VERSION_STR, GITHUB_RELEASES_PAGE};
use crate::vcrypt_preview::{VCryptAction, VCryptPreview};
use crate::video_preview::VideoPreview;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use vpkedit_core::pack::vpk::generate_keypair_files;
use vpkedit_core::steam::{scan_source_games, SteamGame};
use vpkedit_core::{openable_extensions, BakeOptions, EntryOptions, PackFile, PackFileKind, VPK_DIR_INDEX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePreview {
    Empty,
    Info,
    Dir,
    Text,
    Res,
    Texture,
    Image,
    Mdl,
    Bsp,
    Hex,
    Dll,
    Audio,
    Video,
    Dmx,
    Pcf,
    VCrypt,
}

#[derive(Clone)]
struct EntrySnapshot {
    path: String,
    data: Option<(Vec<u8>, EntryOptions)>,
}

#[derive(Clone)]
struct PackUndoStep {
    prev_modified: bool,
    entries: Vec<EntrySnapshot>,
    vpk_version: Option<u32>,
    chunk_size: Option<u32>,
}

#[derive(Clone)]
struct ClipboardEntry {
    rel_path: String,
    data: Vec<u8>,
    options: EntryOptions,
}

struct WorkspaceTab {
    id: u64,
    pack: Option<PackFile>,
    linked_assets: Option<LinkedAssetContext>,
    modified: bool,
    undo_stack: Vec<PackUndoStep>,
    search_query: String,
    tree: EntryTree,
    dir_preview: DirPreview,
    text_preview: TextPreview,
    res_preview: ResPreview,
    texture_preview: TexturePreview,
    image_preview: ImagePreview,
    current_entry_path: String,
    saved_texture_drafts: HashMap<String, TexturePreview>,
    saved_res_drafts: HashMap<String, ResPreview>,
    draft_vtf_bytes: HashMap<String, Vec<u8>>,
    mdl_preview: MdlPreview,
    bsp_preview: BspPreview,
    hex_preview: HexPreview,
    dll_preview: DllPreview,
    audio_preview: AudioPreview,
    video_preview: VideoPreview,
    dmx_preview: DmxPreview,
    pcf_preview: PcfPreview,
    vcrypt_preview: VCryptPreview,
    active_preview: ActivePreview,
    info_text: String,
    nav_history: Vec<String>,
    nav_index: usize,
    nav_path_input: String,
    format_filter: ExplorerFilterSet,
    status_text: String,
}

impl WorkspaceTab {
    fn new(id: u64) -> Self {
        Self {
            id,
            pack: None,
            linked_assets: None,
            modified: false,
            undo_stack: Vec::new(),
            search_query: String::new(),
            tree: EntryTree::new(),
            dir_preview: DirPreview::new(),
            text_preview: TextPreview::new(),
            res_preview: ResPreview::new(),
            texture_preview: TexturePreview::new(),
            image_preview: ImagePreview::new(),
            current_entry_path: String::new(),
            saved_texture_drafts: HashMap::new(),
            saved_res_drafts: HashMap::new(),
            draft_vtf_bytes: HashMap::new(),
            mdl_preview: MdlPreview::new(),
            bsp_preview: BspPreview::new(),
            hex_preview: HexPreview::new(),
            dll_preview: DllPreview::new(),
            audio_preview: AudioPreview::new(),
            video_preview: VideoPreview::new(),
            dmx_preview: DmxPreview::new(),
            pcf_preview: PcfPreview::new(),
            vcrypt_preview: VCryptPreview::new(),
            active_preview: ActivePreview::Empty,
            info_text: String::new(),
            nav_history: vec![String::new()],
            nav_index: 0,
            nav_path_input: String::new(),
            format_filter: ExplorerFilterSet::default(),
            status_text: String::new(),
        }
    }

    fn is_read_only(&self) -> bool {
        self.pack.as_ref().map(|p| p.is_read_only()).unwrap_or(true)
    }

    fn close_pack(&mut self) {
        self.audio_preview.stop();
        self.pack = None;
        self.linked_assets = None;
        self.modified = false;
        self.undo_stack.clear();
        self.search_query.clear();
        self.tree.clear();
        self.active_preview = ActivePreview::Empty;
        self.current_entry_path.clear();
        self.saved_texture_drafts.clear();
        self.saved_res_drafts.clear();
        self.draft_vtf_bytes.clear();
        self.nav_history = vec![String::new()];
        self.nav_index = 0;
        self.nav_path_input.clear();
        self.format_filter.clear_all();
        self.status_text.clear();
    }

    fn is_pack_read_only(&self) -> bool {
        self.pack.as_ref().map(|p| p.is_read_only()).unwrap_or(true)
    }

    fn has_unsaved_changes(&self) -> bool {
        if self.is_pack_read_only() {
            return false;
        }
        let non_empty_neutral = self
            .pack
            .as_ref()
            .map(|p| !p.is_unsaved_neutral() || !p.entries().is_empty())
            .unwrap_or(false);
        (self.modified && non_empty_neutral)
            || self.texture_preview.has_unsaved_draft()
            || !self.saved_texture_drafts.is_empty()
            || !self.draft_vtf_bytes.is_empty()
            || self.res_preview.has_unsaved_draft()
            || !self.saved_res_drafts.is_empty()
            || (self.active_preview == ActivePreview::Text && self.text_preview.is_dirty())
            || (self.active_preview == ActivePreview::Dll && self.dll_preview.is_dirty())
    }

    fn flush_pending_editor_drafts_into_pack(&mut self) {
        let Some(ref mut pack) = self.pack else { return };
        if pack.is_read_only() {
            return;
        }

        let resolve_entry_key = |pk: &PackFile, lower_path: &str| -> String {
            pk.entries()
                .keys()
                .find(|k| k.eq_ignore_ascii_case(lower_path))
                .cloned()
                .unwrap_or_else(|| lower_path.to_string())
        };

        let cur = self.current_entry_path.clone();
        if self.active_preview == ActivePreview::Texture && !cur.is_empty() {
            if let Some(bytes) = self.texture_preview.commit_pending_bytes_sync() {
                let target = resolve_entry_key(pack, &cur);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
                self.draft_vtf_bytes.remove(&target.to_ascii_lowercase());
            }
        }
        for (lower_p, mut draft_tp) in std::mem::take(&mut self.saved_texture_drafts) {
            self.draft_vtf_bytes.remove(&lower_p);
            if let Some(bytes) = draft_tp.commit_pending_bytes_sync() {
                let target = resolve_entry_key(pack, &lower_p);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
            }
        }
        for (lower_p, bytes) in std::mem::take(&mut self.draft_vtf_bytes) {
            let target = resolve_entry_key(pack, &lower_p);
            let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
            if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                self.modified = true;
            }
        }

        if self.active_preview == ActivePreview::Res && !cur.is_empty() {
            if let Some(bytes) = self.res_preview.commit_pending_bytes() {
                let target = resolve_entry_key(pack, &cur);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
            }
        }
        for (lower_p, mut draft_rp) in std::mem::take(&mut self.saved_res_drafts) {
            if let Some(bytes) = draft_rp.commit_pending_bytes() {
                let target = resolve_entry_key(pack, &lower_p);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
            }
        }

        if self.active_preview == ActivePreview::Text && !cur.is_empty() {
            if let Some(bytes) = self.text_preview.commit_pending_bytes() {
                let target = resolve_entry_key(pack, &cur);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
            }
        }
        if self.active_preview == ActivePreview::Dll && !cur.is_empty() {
            if let Some(bytes) = self.dll_preview.commit_pending_bytes() {
                let target = resolve_entry_key(pack, &cur);
                let opts = pack.find_entry(&target).map(|e| e.options.clone()).unwrap_or_default();
                if pack.add_entry_bytes(&target, bytes, opts).is_ok() {
                    self.modified = true;
                }
            }
        }
    }

    fn show_error_preview(&mut self, msg: &str) {
        self.info_text = msg.to_string();
        self.active_preview = ActivePreview::Info;
    }

    fn nav_back(&mut self, ctx: &egui::Context) {
        while self.nav_index > 0 {
            self.nav_index -= 1;
            let p = self.nav_history[self.nav_index].clone();
            if self.tree.root.has_path(&p) {
                self.select_path(ctx, &p, false);
                break;
            }
        }
    }

    fn nav_next(&mut self, ctx: &egui::Context) {
        while self.nav_index + 1 < self.nav_history.len() {
            self.nav_index += 1;
            let p = self.nav_history[self.nav_index].clone();
            if self.tree.root.has_path(&p) {
                self.select_path(ctx, &p, false);
                break;
            }
        }
    }

    fn nav_up(&mut self, ctx: &egui::Context) {
        let cur = self.nav_history.get(self.nav_index).cloned().unwrap_or_default();
        if cur.is_empty() {
            return;
        }
        let parent = cur.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        self.select_path(ctx, parent, true);
    }

    fn select_path(&mut self, ctx: &egui::Context, path: &str, add_history: bool) {
        let Some(ref pack) = self.pack else { return };
        let clean = path.trim_matches('/').to_string();

        // Preserve any edited/pre-saved texture (layers, movable text, EditorVTF state) when switching to a 3D model or another file
        let prev_key = self.current_entry_path.to_ascii_lowercase();
        let next_key = clean.to_ascii_lowercase();
        if self.active_preview == ActivePreview::Texture && !prev_key.is_empty() && prev_key != next_key {
            if self.texture_preview.has_unsaved_draft() {
                if prev_key.ends_with(".vtf") || prev_key.ends_with(".xtf") {
                    if let Some((w, h, rgba)) = self.texture_preview.draft_rgba() {
                        let opts = vpkedit_core::vtf::VtfCreateOptions {
                            format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                            generate_mipmaps: false,
                            ..Default::default()
                        };
                        if let Ok(vtf) = vpkedit_core::vtf::Vtf::from_rgba8888(w, h, &rgba, &opts) {
                            self.draft_vtf_bytes.insert(prev_key.clone(), vtf.to_bytes().to_vec());
                        }
                    }
                }
                let draft_tp = std::mem::replace(&mut self.texture_preview, TexturePreview::new());
                self.saved_texture_drafts.insert(prev_key.clone(), draft_tp);
            }
        } else if self.active_preview == ActivePreview::Res && !prev_key.is_empty() && prev_key != next_key {
            if self.res_preview.has_unsaved_draft() {
                let draft_rp = std::mem::replace(&mut self.res_preview, ResPreview::new());
                self.saved_res_drafts.insert(prev_key, draft_rp);
            }
        }
        self.current_entry_path = clean.clone();

        if add_history && self.nav_history.get(self.nav_index).map(|s| s.as_str()) != Some(&clean) {
            self.nav_history.truncate(self.nav_index + 1);
            self.nav_history.push(clean.clone());
            if self.nav_history.len() > 512 {
                self.nav_history.remove(0);
            }
            self.nav_index = self.nav_history.len() - 1;
        }
        self.nav_path_input = clean.clone();
        self.tree.set_single_selection(&clean);

        if let Some(dir_node) = self.tree.root.find_dir(&clean) {
            self.audio_preview.stop();
            self.dir_preview.set_dir(ctx, &clean, dir_node, pack);
            self.active_preview = ActivePreview::Dir;
            return;
        }

        // File entry preview
        let ext = Path::new(&clean)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_ascii_lowercase()))
            .unwrap_or_default();
        let fname_lower = Path::new(&clean)
            .file_name()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        if !matches!(ext.as_str(), ".wav" | ".mp3" | ".ogg" | ".flac") {
            self.audio_preview.stop();
        }

        if matches!(ext.as_str(), ".mdl" | ".vtx" | ".vvd" | ".phy" | ".ani" | ".vta") {
            self.mdl_preview.set_draft_vtf_overrides(self.draft_vtf_bytes.clone());
            self.mdl_preview.load(&clean, pack, self.linked_assets.as_ref());
            self.active_preview = ActivePreview::Mdl;
            return;
        }

        if ext == ".bsp" {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.bsp_preview.load_bytes(&clean, &bytes, Some(pack), self.linked_assets.as_ref());
                    self.active_preview = ActivePreview::Bsp;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load BSP map: {e}")),
            }
            return;
        }

        if matches!(
            ext.as_str(),
            ".bik"
                | ".bk2"
                | ".webm"
                | ".mp4"
                | ".m4v"
                | ".avi"
                | ".mov"
                | ".mkv"
                | ".wmv"
                | ".flv"
                | ".ogv"
                | ".mpg"
                | ".mpeg"
        ) {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.video_preview.load(ctx, &clean, bytes);
                    self.active_preview = ActivePreview::Video;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load video: {e}")),
            }
            return;
        }

        if matches!(ext.as_str(), ".wav" | ".mp3" | ".ogg" | ".flac") {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.audio_preview.load(&clean, bytes);
                    self.active_preview = ActivePreview::Audio;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load audio: {e}")),
            }
            return;
        }

        if ext == ".pcf" {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.pcf_preview.load(
                        &clean,
                        &bytes,
                        pack.is_read_only(),
                        Some(pack),
                        self.linked_assets.as_ref(),
                        Some(ctx),
                    );
                    self.active_preview = ActivePreview::Pcf;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load PCF: {e}")),
            }
            return;
        }

        if matches!(
            ext.as_str(),
            ".dmx"
                | ".movieobjects"
                | ".sfm"
                | ".sfm_settings"
                | ".sfm_session"
                | ".sfm_trackgroup"
                | ".gui"
                | ".schema"
                | ".preset"
                | ".facial_animation"
                | ".model"
                | ".ved"
                | ".mks"
                | ".vmks"
                | ".tex"
                | ".world"
                | ".worldnode"
        ) {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.dmx_preview.load(&bytes);
                    self.active_preview = ActivePreview::Dmx;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load DMX: {e}")),
            }
            return;
        }

        if matches!(ext.as_str(), ".ctx" | ".ekv" | ".nuc" | ".vfont") {
            self.active_preview = ActivePreview::VCrypt;
            return;
        }

        if ext == ".vtf" || ext == ".xtf" {
            if let Some(restored) = self.saved_texture_drafts.remove(&clean.to_ascii_lowercase()) {
                self.texture_preview = restored;
                self.active_preview = ActivePreview::Texture;
                return;
            }
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.texture_preview.load_vtf(ctx, &bytes);
                    self.texture_preview.set_source_meta(&clean, bytes.len());
                    self.active_preview = ActivePreview::Texture;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load VTF: {e}")),
            }
            return;
        }

        if ext == ".ppl" {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.texture_preview.load_ppl(ctx, &bytes);
                    self.texture_preview.set_source_meta(&clean, bytes.len());
                    self.active_preview = ActivePreview::Texture;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load PPL: {e}")),
            }
            return;
        }

        if ext == ".tth" || ext == ".ttz" {
            let base = clean.rsplit_once('.').map(|(b, _)| b).unwrap_or(&clean);
            if let Ok(tth) = pack.read_entry(&format!("{base}.tth")) {
                let ttz = pack.read_entry(&format!("{base}.ttz")).unwrap_or_default();
                let total_len = tth.len() + ttz.len();
                self.texture_preview.load_ttx(ctx, &tth, &ttz);
                self.texture_preview.set_source_meta(&clean, total_len);
                self.active_preview = ActivePreview::Texture;
            } else {
                self.show_error_preview("Failed to load TTH/TTZ texture.");
            }
            return;
        }

        if matches!(
            ext.as_str(),
            ".png"
                | ".jpg"
                | ".jpeg"
                | ".jfif"
                | ".tga"
                | ".bmp"
                | ".gif"
                | ".webp"
                | ".hdr"
                | ".exr"
                | ".ico"
                | ".svg"
                | ".tif"
                | ".tiff"
                | ".raw"
                | ".dng"
                | ".cr2"
                | ".nef"
                | ".arw"
                | ".qoi"
                | ".ppm"
                | ".pgm"
                | ".pnm"
        ) {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.image_preview.load(ctx, &clean, bytes);
                    self.active_preview = ActivePreview::Image;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load image: {e}")),
            }
            return;
        }

        if ext == ".res" {
            if let Some(restored) = self.saved_res_drafts.remove(&clean.to_ascii_lowercase()) {
                self.res_preview = restored;
                self.active_preview = ActivePreview::Res;
                return;
            }
            match pack.read_text_entry(&clean) {
                Ok(text) => {
                    self.res_preview.load(
                        ctx,
                        &clean,
                        text,
                        Some(pack),
                        self.linked_assets.as_ref(),
                        pack.is_read_only(),
                    );
                    self.active_preview = ActivePreview::Res;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load .RES file: {e}")),
            }
            return;
        }

        if TextPreview::is_keyvalues_ext(&ext)
            || matches!(
                ext.as_str(),
                ".txt"
                    | ".md"
                    | ".nut"
                    | ".gnut"
                    | ".lua"
                    | ".gm"
                    | ".py"
                    | ".js"
                    | ".ts"
                    | ".map"
                    | ".qci"
                    | ".qcx"
                    | ".gam"
                    | ".ini"
                    | ".yml"
                    | ".yaml"
                    | ".toml"
                    | ".json"
                    | ".html"
                    | ".htm"
                    | ".xml"
                    | ".css"
                    | ".scss"
                    | ".sass"
                    | ".gd"
                    | ".gdshader"
                    | ".tscn"
                    | ".tres"
                    | ".import"
                    | ".remap"
                    | ".pop"
                    | ".set"
                    | ".vfe"
                    | ".tbl"
                    | ".gitignore"
                    | ".gitattributes"
                    | ".gitmodules"
            )
            || matches!(fname_lower.as_str(), "authors" | "credits" | "license" | "readme")
        {
            match pack.read_text_entry(&clean) {
                Ok(text) => {
                    self.text_preview.set_text(text, ext, pack.is_read_only());
                    self.active_preview = ActivePreview::Text;
                }
                Err(e) => self.show_error_preview(&format!("Failed to read text file: {e}")),
            }
            return;
        }

        if matches!(ext.as_str(), ".dll" | ".exe" | ".asi" | ".so") {
            match pack.read_entry(&clean) {
                Ok(bytes) => {
                    self.dll_preview.load(&clean, bytes, pack.is_read_only());
                    self.active_preview = ActivePreview::Dll;
                }
                Err(e) => self.show_error_preview(&format!("Failed to load DLL/PE: {e}")),
            }
            return;
        }

        match pack.read_entry(&clean) {
            Ok(bytes) => {
                self.hex_preview.load(&clean, bytes);
                self.active_preview = ActivePreview::Hex;
            }
            Err(_) => {
                self.show_error_preview("No available preview.");
            }
        }
    }
}

pub struct VpkEditApp {
    options: AppOptions,
    tabs: Vec<WorkspaceTab>,
    active_tab: usize,
    next_tab_id: u64,
    dialogs: DialogsState,
    icons: IconAtlas,
    steam_art: SteamArtCache,
    steam_games: Vec<SteamGame>,
    steam_rx: Option<Receiver<Vec<SteamGame>>>,
    viewer_fullscreen: bool,
    app_fullscreen: bool,
    explorer_filter_menu_open: bool,
    prev_camera_speed: f32,
    pack_clipboard: Vec<ClipboardEntry>,
    dragging_tab: Option<usize>,
    dragging_tab_grab_dx: f32,
    tab_anim_x: HashMap<u64, f32>,
    tabs_scroll_x: f32,
    pending_quit_after_close: bool,
    pending_pack_load: Option<PendingPackLoad>,
    pending_open_queue: std::collections::VecDeque<PathBuf>,
    discord_rpc: DiscordRpcClient,
    last_discord_presence: (bool, String, String, String),
    discord_config_open: bool,
    discord_client_id_draft: String,
    updater: UpdateChecker,
}

struct LoadedPackPayload {
    pack: PackFile,
    tree: EntryTree,
    linked_assets: LinkedAssetContext,
    bsp_bytes: Option<Vec<u8>>,
}

struct PendingPackLoad {
    file_name: String,
    rx: Receiver<Result<LoadedPackPayload, String>>,
    progress: Arc<Mutex<(f32, String)>>,
    started: Instant,
}

impl VpkEditApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_paths: Vec<PathBuf>) -> Self {
        let options = AppOptions::load();
        let prev_camera_speed = options.camera_speed;
        install_program_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, &options);
        let icons = IconAtlas::new(&cc.egui_ctx);

        let (steam_tx, steam_rx) = mpsc::channel();
        if !options.disable_steam_scanner {
            std::thread::spawn(move || {
                let _ = steam_tx.send(scan_source_games());
            });
        }

        let discord_rpc = DiscordRpcClient::start(
            options.discord_rpc_enabled,
            options.discord_client_id.clone(),
        );
        let discord_client_id_draft = options.discord_client_id.clone();

        let mut app = Self {
            options,
            tabs: vec![WorkspaceTab::new(1)],
            active_tab: 0,
            next_tab_id: 2,
            dialogs: DialogsState::new(),
            icons,
            steam_art: SteamArtCache::new(),
            steam_games: Vec::new(),
            steam_rx: Some(steam_rx),
            viewer_fullscreen: false,
            app_fullscreen: false,
            explorer_filter_menu_open: false,
            prev_camera_speed,
            pack_clipboard: Vec::new(),
            dragging_tab: None,
            dragging_tab_grab_dx: 0.0,
            tab_anim_x: HashMap::new(),
            tabs_scroll_x: 0.0,
            pending_quit_after_close: false,
            pending_pack_load: None,
            pending_open_queue: std::collections::VecDeque::new(),
            discord_rpc,
            last_discord_presence: (false, String::new(), String::new(), String::new()),
            discord_config_open: false,
            discord_client_id_draft,
            updater: UpdateChecker::new(),
        };

        for p in initial_paths {
            if p.exists() {
                app.load_path(&cc.egui_ctx, &p, None);
            }
        }
        app
    }

    fn tab(&self) -> &WorkspaceTab {
        &self.tabs[self.active_tab]
    }

    fn tab_mut(&mut self) -> &mut WorkspaceTab {
        &mut self.tabs[self.active_tab]
    }

    fn is_read_only(&self) -> bool {
        self.tab().is_read_only()
    }

    fn switch_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() && idx != self.active_tab {
            self.tabs[self.active_tab].audio_preview.stop();
            self.active_tab = idx;
        }
    }

    fn add_empty_tab(&mut self) {
        self.tabs[self.active_tab].audio_preview.stop();
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(WorkspaceTab::new(id));
        self.active_tab = self.tabs.len() - 1;
    }

    fn push_undo(&mut self, step: PackUndoStep) {
        let tab = self.tab_mut();
        if tab.undo_stack.len() >= 40 {
            tab.undo_stack.remove(0);
        }
        tab.undo_stack.push(step);
    }

    fn snapshot_entry(pack: &PackFile, path: &str) -> EntrySnapshot {
        if let Some(entry) = pack.find_entry(path) {
            if let Ok(bytes) = pack.read_entry(path) {
                return EntrySnapshot {
                    path: path.to_string(),
                    data: Some((
                        bytes,
                        EntryOptions {
                            zip_compression_type: entry.options.zip_compression_type,
                            zip_compression_strength: entry.options.zip_compression_strength,
                            vpk_preload_bytes: entry.extra_data.len().min(u16::MAX as usize) as u16,
                            vpk_save_to_directory: entry.archive_index == VPK_DIR_INDEX as u32,
                        },
                    )),
                };
            }
        }
        EntrySnapshot {
            path: path.to_string(),
            data: None,
        }
    }

    fn snapshot_dir(pack: &PackFile, dir: &str) -> Vec<EntrySnapshot> {
        let prefix = format!("{}/", dir.trim_matches('/'));
        let keys: Vec<String> = pack
            .entries()
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect();
        keys.into_iter()
            .map(|k| Self::snapshot_entry(pack, &k))
            .collect()
    }

    fn unique_pack_path(pack: &PackFile, candidate: &str) -> String {
        let clean = candidate.trim_matches('/').to_string();
        if pack.find_entry(&clean).is_none() {
            return clean;
        }
        let (dir, fname) = match clean.rsplit_once('/') {
            Some((d, f)) => (d, f),
            None => ("", clean.as_str()),
        };
        let (stem, ext) = match fname.rsplit_once('.') {
            Some((s, e)) => (s, format!(".{e}")),
            None => (fname, String::new()),
        };
        for i in 1..=999 {
            let suffix = if i == 1 {
                "_copy".to_string()
            } else {
                format!("_copy{i}")
            };
            let next_name = format!("{stem}{suffix}{ext}");
            let full = if dir.is_empty() {
                next_name
            } else {
                format!("{dir}/{next_name}")
            };
            if pack.find_entry(&full).is_none() {
                return full;
            }
        }
        clean
    }

    fn copy_selected_entries(&mut self) {
        let tab = self.tab();
        let Some(ref pack) = tab.pack else { return };
        let mut items = tab.dir_preview.selected_items();
        if items.is_empty() && tab.active_preview != ActivePreview::Dir {
            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
            if !cur.is_empty() && pack.find_entry(&cur).is_some() {
                items.push((cur, false));
            }
        }
        if items.is_empty() {
            return;
        }
        let mut copied = Vec::new();
        for (path, is_dir) in items {
            if is_dir {
                let prefix = format!("{}/", path.trim_matches('/'));
                let dir_name = path.rsplit('/').next().unwrap_or(&path);
                for (k, entry) in pack.entries() {
                    if let Some(sub) = k.strip_prefix(&prefix) {
                        if let Ok(bytes) = pack.read_entry(k) {
                            copied.push(ClipboardEntry {
                                rel_path: format!("{dir_name}/{sub}"),
                                data: bytes,
                                options: EntryOptions {
                                    zip_compression_type: entry.options.zip_compression_type,
                                    zip_compression_strength: entry.options.zip_compression_strength,
                                    vpk_preload_bytes: entry.extra_data.len().min(u16::MAX as usize) as u16,
                                    vpk_save_to_directory: entry.archive_index == VPK_DIR_INDEX as u32,
                                },
                            });
                        }
                    }
                }
            } else if let Some(entry) = pack.find_entry(&path) {
                if let Ok(bytes) = pack.read_entry(&path) {
                    let fname = path.rsplit('/').next().unwrap_or(&path).to_string();
                    copied.push(ClipboardEntry {
                        rel_path: fname,
                        data: bytes,
                        options: EntryOptions {
                            zip_compression_type: entry.options.zip_compression_type,
                            zip_compression_strength: entry.options.zip_compression_strength,
                            vpk_preload_bytes: entry.extra_data.len().min(u16::MAX as usize) as u16,
                            vpk_save_to_directory: entry.archive_index == VPK_DIR_INDEX as u32,
                        },
                    });
                }
            }
        }
        if !copied.is_empty() {
            self.pack_clipboard = copied;
        }
    }

    fn paste_clipboard_entries(&mut self, ctx: &egui::Context) {
        if self.pack_clipboard.is_empty() || self.is_read_only() {
            return;
        }
        let items = self.pack_clipboard.clone();
        let target_dir = self.tab().dir_preview.current_path.clone();
        let mut undo_snaps = Vec::new();
        let prev_mod = self.tab().modified;
        let tab = self.tab_mut();
        if let Some(ref mut pack) = tab.pack {
            for item in items {
                let raw_dest = if target_dir.is_empty() {
                    item.rel_path.clone()
                } else {
                    format!("{target_dir}/{}", item.rel_path)
                };
                let dest = Self::unique_pack_path(pack, &raw_dest);
                undo_snaps.push(EntrySnapshot {
                    path: dest.clone(),
                    data: None,
                });
                let _ = pack.add_entry_bytes(&dest, item.data, item.options);
            }
            tab.modified = true;
            tab.tree.rebuild(pack);
            tab.select_path(ctx, &target_dir, false);
        }
        if !undo_snaps.is_empty() {
            self.push_undo(PackUndoStep {
                prev_modified: prev_mod,
                entries: undo_snaps,
                vpk_version: None,
                chunk_size: None,
            });
        }
    }

    fn undo_last_action(&mut self, ctx: &egui::Context) {
        if self.is_read_only() {
            return;
        }
        let Some(step) = self.tab_mut().undo_stack.pop() else {
            return;
        };
        let tab = self.tab_mut();
        if let Some(ref mut pack) = tab.pack {
            for snap in step.entries {
                let _ = pack.remove_entry(&snap.path);
                if let Some((bytes, opts)) = snap.data {
                    let _ = pack.add_entry_bytes(&snap.path, bytes, opts);
                }
            }
            if let Some(v) = step.vpk_version {
                let _ = pack.set_vpk_version(v);
            }
            if let Some(cs) = step.chunk_size {
                pack.set_chunk_size(cs);
            }
            tab.modified = step.prev_modified;
            tab.tree.rebuild(pack);
            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
            if tab.tree.root.has_path(&cur) {
                tab.select_path(ctx, &cur, false);
            } else {
                tab.select_path(ctx, "", false);
            }
        }
    }

    fn force_close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.tabs[0].close_pack();
            return;
        }
        self.tabs[idx].audio_preview.stop();
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].has_unsaved_changes() {
            let name = self.tabs[idx]
                .pack
                .as_ref()
                .map(|p| p.truncated_filename())
                .unwrap_or_else(|| "VPK".to_string());
            self.dialogs.confirm_save_vpk = Some(SaveVpkPromptState {
                detail: name,
                close_tab_idx: Some(idx),
            });
            return;
        }
        self.force_close_tab(idx);
    }

    fn load_path(&mut self, ctx: &egui::Context, path: &Path, key: Option<&[u8]>) {
        if self.pending_pack_load.is_some() {
            if key.is_none() && !self.pending_open_queue.iter().any(|p| p == path) {
                self.pending_open_queue.push_back(path.to_path_buf());
            }
            return;
        }
        let wanted = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
        if let Some(existing_idx) = self.tabs.iter().position(|t| {
            t.pack
                .as_ref()
                .map(|p| p.file_path().to_string_lossy().replace('\\', "/").to_ascii_lowercase() == wanted)
                .unwrap_or(false)
        }) {
            self.switch_tab(existing_idx);
            return;
        }

        let path_owned = path.to_path_buf();
        let key_owned = key.map(|k| k.to_vec());
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archive.vpk")
            .to_string();
        let s = tr(self.options.language);
        let es = self.options.language.resolve() == AppLanguage::Spanish;
        let prog = Arc::new(Mutex::new((
            0.10_f32,
            s.loading_vpk_title.to_string(),
        )));
        let prog_bg = prog.clone();
        let (tx, rx) = mpsc::channel();
        let egui_ctx = ctx.clone();

        std::thread::spawn(move || {
            let res = (|| -> Result<LoadedPackPayload, String> {
                let pack = PackFile::open(&path_owned, key_owned.as_deref()).map_err(|e| e.to_string())?;
                if let Ok(mut p) = prog_bg.lock() {
                    *p = (
                        0.48,
                        if es {
                            "CARGANDO ARCHIVO VPK, CARGANDO ELEMENTOS..."
                        } else {
                            "LOADING VPK ARCHIVE, INDEXING ELEMENTS..."
                        }
                        .into(),
                    );
                }
                let mut tree = EntryTree::new();
                tree.rebuild(&pack);
                if let Ok(mut p) = prog_bg.lock() {
                    *p = (
                        0.82,
                        if es {
                            "CARGANDO RECURSOS VINCULADOS..."
                        } else {
                            "DISCOVERING LINKED RESOURCES..."
                        }
                        .into(),
                    );
                }
                let linked_assets = LinkedAssetContext::discover_for_pack(Some(pack.file_path()), Some(&pack));
                let bsp_bytes = if pack.kind() == PackFileKind::Bsp {
                    std::fs::read(&path_owned).ok()
                } else {
                    None
                };
                Ok(LoadedPackPayload {
                    pack,
                    tree,
                    linked_assets,
                    bsp_bytes,
                })
            })();
            let _ = tx.send(res);
            egui_ctx.request_repaint();
        });

        self.pending_pack_load = Some(PendingPackLoad {
            file_name,
            rx,
            progress: prog,
            started: Instant::now(),
        });
        ctx.request_repaint();
    }

    fn save_pack(&mut self, save_as: bool) {
        let is_neutral = self.tab().pack.as_ref().map(|p| p.is_unsaved_neutral()).unwrap_or(false);
        let is_vpk_kind = self
            .tab()
            .pack
            .as_ref()
            .map(|p| matches!(p.kind(), PackFileKind::Vpk | PackFileKind::Fpx))
            .unwrap_or(false);
        let target = if is_neutral || (save_as && is_vpk_kind) {
            let def_name = self
                .tab()
                .pack
                .as_ref()
                .map(|p| p.truncated_filename())
                .unwrap_or_else(|| "pak01_000.vpk".to_string());
            let mut fd = rfd::FileDialog::new()
                .add_filter("VPK", &["vpk"])
                .set_file_name(&def_name);
            if let Some(p) = self.tab().pack.as_ref().and_then(|pk| pk.file_path().parent()) {
                if !p.as_os_str().is_empty() && p.is_dir() {
                    fd = fd.set_directory(p);
                }
            }
            fd.save_file()
        } else if save_as {
            rfd::FileDialog::new().pick_folder()
        } else {
            None
        };
        if (is_neutral || save_as) && target.is_none() {
            return;
        }
        let gen_md5 = self.options.vpk_generate_md5_on_save;
        let tab = self.tab_mut();
        tab.flush_pending_editor_drafts_into_pack();
        let Some(ref mut pack) = tab.pack else { return };
        let bake_opts = BakeOptions {
            vpk_generate_md5_entries: gen_md5,
            ..Default::default()
        };
        match pack.bake(target.as_deref(), &bake_opts, &mut |_, _, _| {}) {
            Ok(()) => {
                tab.modified = false;
                tab.tree.rebuild(pack);
                tab.status_text = format!("Loaded {}", pack.status_summary());
                let saved_path = pack.file_path().to_string_lossy().to_string();
                self.options.push_recent(&saved_path);
            }
            Err(e) => {
                self.dialogs.info_message = Some(("Save Error".into(), format!("Could not save: {e}")));
            }
        }
    }

    fn open_neutral_vpk_tab(&mut self, ctx: &egui::Context) {
        if self.tab().pack.is_some() {
            self.add_empty_tab();
        }
        let pack = PackFile::new_neutral_vpk(2, true, "pak01_000.vpk");
        let linked_assets = LinkedAssetContext::discover_for_pack(None, Some(&pack));
        let tab = self.tab_mut();
        tab.pack = Some(pack);
        tab.linked_assets = Some(linked_assets);
        if let Some(ref pk) = tab.pack {
            tab.tree.rebuild(pk);
            tab.dir_preview.set_dir(ctx, "", &tab.tree.root, pk);
            tab.status_text = pk.status_summary();
        }
        tab.modified = false;
        tab.active_preview = ActivePreview::Dir;
        tab.current_entry_path.clear();
        tab.nav_history = vec![String::new()];
        tab.nav_index = 0;
        tab.nav_path_input.clear();
    }

    fn merge_vpk_files_flow(&mut self, ctx: &egui::Context) {
        let es = self.options.language.resolve() == AppLanguage::Spanish;
        let Some(files) = rfd::FileDialog::new()
            .set_title(if es {
                "Seleccionar archivos VPK para combinar"
            } else {
                "Select VPK Files to Merge"
            })
            .add_filter("Valve VPK", &["vpk"])
            .pick_files()
        else {
            return;
        };
        if files.is_empty() {
            return;
        }
        let mut save_dlg = rfd::FileDialog::new()
            .set_title(if es {
                "Guardar VPK combinado"
            } else {
                "Save Merged VPK"
            })
            .add_filter("Valve VPK", &["vpk"])
            .set_file_name("pak01_dir.vpk");
        if let Some(dir) = files.first().and_then(|p| p.parent()) {
            save_dlg = save_dlg.set_directory(dir);
        }
        let Some(out_path) = save_dlg.save_file() else {
            return;
        };

        match vpkedit_core::pack::vpk::merge_vpk_files(&files, &out_path) {
            Ok(rep) => {
                self.load_path(ctx, &rep.output_path, None);
                self.dialogs.info_message = Some((
                    if es { "Combinación VPK completada" } else { "VPK Merge Complete" }.into(),
                    if es {
                        format!(
                            "Se combinaron {} archivos VPK en:\n{}\n\n• Entradas finales: {}\n• Sobreescritos por mayor peso: {}\n• Duplicados igual peso con _copy: {}",
                            rep.total_source_vpks,
                            rep.output_path.display(),
                            rep.total_written_entries,
                            rep.overwritten_by_larger_count,
                            rep.equal_size_copy_count,
                        )
                    } else {
                        format!(
                            "Merged {} VPK archives into:\n{}\n\n• Final entries: {}\n• Overwritten by larger size: {}\n• Equal-size _copy duplicates: {}",
                            rep.total_source_vpks,
                            rep.output_path.display(),
                            rep.total_written_entries,
                            rep.overwritten_by_larger_count,
                            rep.equal_size_copy_count,
                        )
                    },
                ));
            }
            Err(e) => {
                self.dialogs.info_message = Some(("Error".into(), format!("VPK merge failed: {e}")));
            }
        }
    }

    fn create_pack_from_dialog(&mut self, ctx: &egui::Context, opts: PackFileDialogOptions) {
        let ext = opts.kind.extension();
        let dir_to_pack = if opts.from_dir {
            let Some(d) = rfd::FileDialog::new().set_title("Use This Folder").pick_folder() else {
                return;
            };
            Some(d)
        } else {
            None
        };

        let mut fd = rfd::FileDialog::new()
            .set_title("Save New Pack File")
            .add_filter(opts.kind.display_name(), &[ext.trim_start_matches('.')]);
        if let Some(ref d) = dir_to_pack {
            let stem = d.file_name().and_then(|s| s.to_str()).unwrap_or("pack");
            let suffix = if matches!(opts.kind, PackFileKind::Vpk | PackFileKind::Fpx)
                && !opts.vpk_save_single_file
                && !stem.ends_with("_dir")
            {
                "_dir"
            } else {
                ""
            };
            fd = fd.set_file_name(format!("{stem}{suffix}{ext}"));
        }
        let Some(save_path) = fd.save_file() else {
            return;
        };

        let chunk_bytes = opts.vpk_chunk_size_mb.saturating_mul(1024 * 1024);
        match PackFile::create(&save_path, opts.kind, opts.vpk_version, chunk_bytes) {
            Ok(mut pack) => {
                if let Some(src_dir) = dir_to_pack {
                    let eopts = EntryOptions {
                        zip_compression_type: opts.compression_type,
                        zip_compression_strength: opts.compression_strength,
                        vpk_preload_bytes: 0,
                        vpk_save_to_directory: opts.vpk_save_single_file,
                    };
                    if let Err(e) = pack.add_directory("", &src_dir, |_| eopts.clone()) {
                        self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                        return;
                    }
                    let bake_opts = BakeOptions {
                        zip_compression_type_override: opts.compression_type,
                        zip_compression_strength: opts.compression_strength,
                        vpk_generate_md5_entries: false,
                    };
                    if let Err(e) = pack.bake(None, &bake_opts, &mut |_, _, _| {}) {
                        self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                        return;
                    }
                }
                self.load_path(ctx, pack.file_path(), None);
            }
            Err(e) => {
                self.dialogs.info_message = Some(("Error".into(), format!("Failed to create pack: {e}")));
            }
        }
    }

    fn move_entries_into_dir(&mut self, ctx: &egui::Context, src_paths: &[String], dst_dir: &str) {
        if src_paths.is_empty() {
            return;
        }
        let prev_mod = self.tab().modified;
        let mut snaps = Vec::new();
        let mut moved_last: Option<String> = None;
        {
            let tab = self.tab_mut();
            if let Some(ref mut pack) = tab.pack {
                let mut any_moved = false;
                for src_path in src_paths {
                    let base_name = src_path.rsplit('/').next().unwrap_or(src_path).to_string();
                    let new_base = if dst_dir.is_empty() {
                        base_name
                    } else {
                        format!("{dst_dir}/{base_name}")
                    };
                    if new_base == *src_path {
                        continue;
                    }
                    let dir_prefix = format!("{src_path}/");
                    if dst_dir == src_path.as_str() || dst_dir.starts_with(&dir_prefix) {
                        continue;
                    }
                    let dir_children: Vec<String> = pack
                        .entries()
                        .keys()
                        .filter(|k| k.starts_with(&dir_prefix))
                        .cloned()
                        .collect();
                    if !dir_children.is_empty() {
                        for old_p in dir_children {
                            let suffix = &old_p[src_path.len()..];
                            let new_p = format!("{new_base}{suffix}");
                            snaps.push(Self::snapshot_entry(pack, &old_p));
                            if new_p != old_p {
                                snaps.push(Self::snapshot_entry(pack, &new_p));
                            }
                            if pack.rename_entry(&old_p, &new_p).is_ok() {
                                any_moved = true;
                            }
                            if let Some(d) = tab.saved_texture_drafts.remove(&old_p.to_ascii_lowercase()) {
                                tab.saved_texture_drafts.insert(new_p.to_ascii_lowercase(), d);
                            }
                            if let Some(b) = tab.draft_vtf_bytes.remove(&old_p.to_ascii_lowercase()) {
                                tab.draft_vtf_bytes.insert(new_p.to_ascii_lowercase(), b);
                            }
                        }
                        moved_last = Some(new_base);
                    } else if pack.find_entry(src_path).is_some() {
                        snaps.push(Self::snapshot_entry(pack, src_path));
                        snaps.push(Self::snapshot_entry(pack, &new_base));
                        if pack.rename_entry(src_path, &new_base).is_ok() {
                            any_moved = true;
                        }
                        if let Some(d) = tab.saved_texture_drafts.remove(&src_path.to_ascii_lowercase()) {
                            tab.saved_texture_drafts.insert(new_base.to_ascii_lowercase(), d);
                        }
                        if let Some(b) = tab.draft_vtf_bytes.remove(&src_path.to_ascii_lowercase()) {
                            tab.draft_vtf_bytes.insert(new_base.to_ascii_lowercase(), b);
                        }
                        moved_last = Some(new_base);
                    } else {
                        let had_vdir = tab.tree.virtual_dirs.contains(src_path)
                            || tab.tree.virtual_dirs.iter().any(|v| v.starts_with(&dir_prefix));
                        if had_vdir {
                            let updated: std::collections::BTreeSet<String> = tab
                                .tree
                                .virtual_dirs
                                .iter()
                                .map(|v| {
                                    if v == src_path {
                                        new_base.clone()
                                    } else if let Some(suf) = v.strip_prefix(&dir_prefix) {
                                        format!("{new_base}/{suf}")
                                    } else {
                                        v.clone()
                                    }
                                })
                                .collect();
                            tab.tree.virtual_dirs = updated;
                            any_moved = true;
                            moved_last = Some(new_base);
                        }
                    }
                }
                if any_moved {
                    tab.modified = true;
                    tab.tree.rebuild(pack);
                    let select_target = if src_paths.len() == 1 {
                        moved_last
                            .filter(|p| tab.tree.root.has_path(p))
                            .unwrap_or_else(|| dst_dir.to_string())
                    } else {
                        dst_dir.to_string()
                    };
                    tab.select_path(ctx, &select_target, true);
                }
            }
        }
        if !snaps.is_empty() {
            self.push_undo(PackUndoStep {
                prev_modified: prev_mod,
                entries: snaps,
                vpk_version: None,
                chunk_size: None,
            });
        }
    }

    fn handle_dir_actions(&mut self, ctx: &egui::Context, actions: Vec<DirAction>) {
        for act in actions {
            match act {
                DirAction::OpenItem(p) => self.tab_mut().select_path(ctx, &p, true),
                DirAction::ExtractFile(p) => {
                    if p.to_ascii_lowercase().ends_with(".mdl") {
                        self.open_mdl_extract_modal(&p);
                    } else if let Some(ref pack) = self.tab().pack {
                        let es = self.options.language.resolve() == AppLanguage::Spanish;
                        let opts = vpkedit_core::archive_ops::ArchiveExtractOptions {
                            overwrite_existing: self.options.extract_overwrite_existing,
                            preserve_hierarchy: self.options.extract_preserve_hierarchy,
                            validate_crc32: self.options.validate_crc_on_extract,
                        };
                        let fname = Path::new(&p).file_name().and_then(|s| s.to_str()).unwrap_or("file");
                        if let Some(dest) = rfd::FileDialog::new().set_file_name(fname).save_file() {
                            match vpkedit_core::archive_ops::extract_single_with_options(pack, &p, &dest, opts) {
                                Ok(rep) => {
                                    if !rep.crc_mismatches.is_empty() || rep.failed_files > 0 {
                                        self.dialogs.info_message = Some((
                                            if es { "Extracción con avisos" } else { "Extraction Notice" }.into(),
                                            if es {
                                                format!(
                                                    "Extraídos: {} | Omitidos: {} | Fallos: {} | Errores CRC32: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            } else {
                                                format!(
                                                    "Extracted: {} | Skipped: {} | Failed: {} | CRC32 errors: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            },
                                        ));
                                    }
                                }
                                Err(e) => {
                                    self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                                }
                            }
                        }
                    }
                }
                DirAction::ExtractDir(d) => {
                    if let Some(ref pack) = self.tab().pack {
                        let es = self.options.language.resolve() == AppLanguage::Spanish;
                        let opts = vpkedit_core::archive_ops::ArchiveExtractOptions {
                            overwrite_existing: self.options.extract_overwrite_existing,
                            preserve_hierarchy: self.options.extract_preserve_hierarchy,
                            validate_crc32: self.options.validate_crc_on_extract,
                        };
                        if let Some(dest) = rfd::FileDialog::new().pick_folder() {
                            let target_root = if d.is_empty() {
                                dest.join(pack.file_stem())
                            } else {
                                dest
                            };
                            match vpkedit_core::archive_ops::extract_directory_with_options(pack, &d, &target_root, opts) {
                                Ok(rep) => {
                                    if !rep.crc_mismatches.is_empty() || rep.skipped_existing > 0 || rep.failed_files > 0 {
                                        self.dialogs.info_message = Some((
                                            if es { "Extracción completada" } else { "Extraction Complete" }.into(),
                                            if es {
                                                format!(
                                                    "Extraídos: {} archivo(s)\nOmitidos (ya existentes): {}\nFallidos: {}\nErrores CRC32: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            } else {
                                                format!(
                                                    "Extracted: {} file(s)\nSkipped (existing): {}\nFailed: {}\nCRC32 errors: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            },
                                        ));
                                    }
                                }
                                Err(e) => {
                                    self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                                }
                            }
                        }
                    }
                }
                DirAction::ExtractSelected(paths) => {
                    let es = self.options.language.resolve() == AppLanguage::Spanish;
                    let opts = vpkedit_core::archive_ops::ArchiveExtractOptions {
                        overwrite_existing: self.options.extract_overwrite_existing,
                        preserve_hierarchy: self.options.extract_preserve_hierarchy,
                        validate_crc32: self.options.validate_crc_on_extract,
                    };
                    if let Some(ref pack) = self.tab().pack {
                        if let Some(dest) = rfd::FileDialog::new().pick_folder() {
                            match vpkedit_core::archive_ops::extract_selection_with_options(pack, &paths, &dest, opts) {
                                Ok(rep) => {
                                    if !rep.crc_mismatches.is_empty() || rep.skipped_existing > 0 || rep.extracted_files > 0 || rep.failed_files > 0 {
                                        self.dialogs.info_message = Some((
                                            if es { "Extracción completada" } else { "Extraction Complete" }.into(),
                                            if es {
                                                format!(
                                                    "Extraídos: {} archivo(s)\nOmitidos (ya existentes): {}\nFallidos: {}\nErrores CRC32: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            } else {
                                                format!(
                                                    "Extracted: {} file(s)\nSkipped (existing): {}\nFailed: {}\nCRC32 errors: {}",
                                                    rep.extracted_files, rep.skipped_existing, rep.failed_files, rep.crc_mismatches.len()
                                                )
                                            },
                                        ));
                                    }
                                }
                                Err(e) => {
                                    self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                                }
                            }
                        }
                    }
                }
                DirAction::CopyPath(p) => {
                    ctx.copy_text(p);
                }
                DirAction::AddFilesToDir(dir) => {
                    if let Some(files) = rfd::FileDialog::new().pick_files() {
                        let prev_mod = self.tab().modified;
                        let mut snaps = Vec::new();
                        let tab = self.tab_mut();
                        if let Some(ref mut pack) = tab.pack {
                            for f in files {
                                let fname = f.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                                let entry_path = if dir.is_empty() {
                                    fname.to_string()
                                } else {
                                    format!("{dir}/{fname}")
                                };
                                snaps.push(Self::snapshot_entry(pack, &entry_path));
                                let _ = pack.add_entry_file(&entry_path, &f, EntryOptions::default());
                            }
                            tab.modified = true;
                            tab.tree.rebuild(pack);
                            let cur = tab.dir_preview.current_path.clone();
                            tab.select_path(ctx, &cur, false);
                        }
                        if !snaps.is_empty() {
                            self.push_undo(PackUndoStep {
                                prev_modified: prev_mod,
                                entries: snaps,
                                vpk_version: None,
                                chunk_size: None,
                            });
                        }
                    }
                }
                DirAction::AddDirToDir(dir) => {
                    if let Some(src) = rfd::FileDialog::new().pick_folder() {
                        let kind = self.tab().pack.as_ref().map(|p| p.kind()).unwrap_or(PackFileKind::Vpk);
                        let name = src.file_name().and_then(|s| s.to_str()).unwrap_or("folder");
                        let dest_dir = if dir.is_empty() {
                            name.to_string()
                        } else {
                            format!("{dir}/{name}")
                        };
                        if self.options.advanced_file_props {
                            self.dialogs.entry_options_dialog = Some(EntryDialogState {
                                editing: false,
                                is_dir: true,
                                old_path: String::new(),
                                path: dest_dir,
                                kind,
                                options: EntryOptions::default(),
                                _local_source_files: Vec::new(),
                                local_source_dir: Some(src),
                            });
                        } else {
                            let prev_mod = self.tab().modified;
                            let mut snaps = Vec::new();
                            let tab = self.tab_mut();
                            if let Some(ref mut pack) = tab.pack {
                                let before_keys: std::collections::HashSet<String> =
                                    pack.entries().keys().cloned().collect();
                                let _ = pack.add_directory(&dest_dir, &src, |_| EntryOptions::default());
                                for k in pack.entries().keys() {
                                    if !before_keys.contains(k) {
                                        snaps.push(EntrySnapshot {
                                            path: k.clone(),
                                            data: None,
                                        });
                                    }
                                }
                                tab.modified = true;
                                tab.tree.rebuild(pack);
                                let cur = tab.dir_preview.current_path.clone();
                                tab.select_path(ctx, &cur, false);
                            }
                            if !snaps.is_empty() {
                                self.push_undo(PackUndoStep {
                                    prev_modified: prev_mod,
                                    entries: snaps,
                                    vpk_version: None,
                                    chunk_size: None,
                                });
                            }
                        }
                    }
                }
                DirAction::CreateFolder(parent_dir) => {
                    if self.tab().pack.is_some() {
                        let default_name = if self.options.language.resolve() == AppLanguage::Spanish {
                            "nueva_carpeta"
                        } else {
                            "new_folder"
                        };
                        self.dialogs.create_folder_dialog = Some(CreateFolderDialogState {
                            parent_dir: parent_dir.trim_matches('/').to_string(),
                            folder_name: default_name.to_string(),
                        });
                    }
                }
                DirAction::DeleteActiveVpk => {
                    if let Some(ref pack) = self.tab().pack {
                        let filename = pack.truncated_filename();
                        if pack.is_unsaved_neutral() || !pack.file_path().exists() {
                            self.dialogs.confirm_delete_vpk = Some(DeleteVpkPromptState {
                                filename,
                                disk_path: None,
                                has_sibling_chunks: false,
                            });
                        } else {
                            let path = pack.file_path().to_path_buf();
                            let has_sibling_chunks = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .map(|n| n.to_ascii_lowercase().ends_with("_dir.vpk"))
                                .unwrap_or(false)
                                && !find_vpk_sibling_chunks(&path).is_empty();
                            self.dialogs.confirm_delete_vpk = Some(DeleteVpkPromptState {
                                filename,
                                disk_path: Some(path),
                                has_sibling_chunks,
                            });
                        }
                    }
                }
                DirAction::EditEntry(p) => {
                    if let Some(ref pack) = self.tab().pack {
                        if let Some(entry) = pack.find_entry(&p) {
                            self.dialogs.entry_options_dialog = Some(EntryDialogState {
                                editing: true,
                                is_dir: false,
                                old_path: p.clone(),
                                path: p,
                                kind: pack.kind(),
                                options: EntryOptions {
                                    zip_compression_type: entry.options.zip_compression_type,
                                    zip_compression_strength: entry.options.zip_compression_strength,
                                    vpk_preload_bytes: entry.extra_data.len().min(u16::MAX as usize) as u16,
                                    vpk_save_to_directory: entry.archive_index == VPK_DIR_INDEX as u32,
                                },
                                _local_source_files: Vec::new(),
                                local_source_dir: None,
                            });
                        }
                    }
                }
                DirAction::RenameFile(p) => {
                    self.dialogs.rename_dialog = Some(RenameDialogState {
                        is_dir: false,
                        old_path: p.clone(),
                        new_path: p,
                    });
                }
                DirAction::RenameDir(p) => {
                    self.dialogs.rename_dialog = Some(RenameDialogState {
                        is_dir: true,
                        old_path: p.clone(),
                        new_path: p,
                    });
                }
                DirAction::MoveEntry { src_path, dst_dir } => {
                    self.move_entries_into_dir(ctx, &[src_path], &dst_dir);
                }
                DirAction::MoveEntries { src_paths, dst_dir } => {
                    self.move_entries_into_dir(ctx, &src_paths, &dst_dir);
                }
                DirAction::RemoveFiles(paths, confirm) => {
                    if confirm {
                        self.dialogs.confirm_remove = Some((paths, false));
                    } else {
                        self.delete_entries(ctx, &paths, false);
                    }
                }
                DirAction::RemoveDir(d, confirm) => {
                    if confirm {
                        self.dialogs.confirm_remove = Some((vec![d], true));
                    } else {
                        self.delete_entries(ctx, &[d], true);
                    }
                }
                DirAction::VCryptIce { path, encrypt } => {
                    self.tab_mut().vcrypt_preview.open_vice_dialog(path, encrypt);
                }
                DirAction::VCryptFont { path, encrypt } => {
                    let prev_mod = self.tab().modified;
                    let mut snaps = Vec::new();
                    let tab = self.tab_mut();
                    if let Some(ref mut pack) = tab.pack {
                        if let Ok(bytes) = pack.read_entry(&path) {
                            if let Some(VCryptAction::RenameAndWrite {
                                old_path,
                                new_path,
                                data,
                            }) = VCryptPreview::run_vfont(&path, encrypt, &bytes)
                            {
                                snaps.push(Self::snapshot_entry(pack, &old_path));
                                if new_path != old_path {
                                    snaps.push(Self::snapshot_entry(pack, &new_path));
                                }
                                let _ = pack.remove_entry(&old_path);
                                let _ = pack.add_entry_bytes(&new_path, data, EntryOptions::default());
                                tab.modified = true;
                                tab.tree.rebuild(pack);
                                let cur = tab.dir_preview.current_path.clone();
                                tab.select_path(ctx, &cur, false);
                            }
                        }
                    }
                    if !snaps.is_empty() {
                        self.push_undo(PackUndoStep {
                            prev_modified: prev_mod,
                            entries: snaps,
                            vpk_version: None,
                            chunk_size: None,
                        });
                    }
                }
            }
        }
    }

    fn delete_entries(&mut self, ctx: &egui::Context, paths: &[String], is_dir: bool) {
        let prev_mod = self.tab().modified;
        let mut snaps = Vec::new();
        let tab = self.tab_mut();
        let mut any_virtual_removed = false;
        if let Some(ref mut pack) = tab.pack {
            for p in paths {
                let clean_p = p.trim_matches('/');
                let prefix = format!("{clean_p}/");
                if is_dir || tab.tree.virtual_dirs.iter().any(|v| v == clean_p || v.starts_with(&prefix)) {
                    let before_len = tab.tree.virtual_dirs.len();
                    tab.tree
                        .virtual_dirs
                        .retain(|v| v != clean_p && !v.starts_with(&prefix));
                    if tab.tree.virtual_dirs.len() != before_len {
                        any_virtual_removed = true;
                    }
                }
                if pack.find_entry(p).is_some() && !is_dir {
                    snaps.push(Self::snapshot_entry(pack, p));
                    let _ = pack.remove_entry(p);
                } else {
                    let has_dir = pack.entries().keys().any(|k| k.starts_with(&prefix));
                    if has_dir {
                        snaps.extend(Self::snapshot_dir(pack, p));
                        let _ = pack.remove_directory(p);
                    } else if pack.find_entry(p).is_some() {
                        snaps.push(Self::snapshot_entry(pack, p));
                        let _ = pack.remove_entry(p);
                    }
                }
            }
            if !snaps.is_empty() || any_virtual_removed {
                tab.modified = true;
                tab.tree.rebuild(pack);
                let cur = tab.dir_preview.current_path.clone();
                if tab.tree.root.has_path(&cur) {
                    tab.select_path(ctx, &cur, false);
                } else {
                    tab.select_path(ctx, "", false);
                }
            }
        }
        if !snaps.is_empty() {
            self.push_undo(PackUndoStep {
                prev_modified: prev_mod,
                entries: snaps,
                vpk_version: None,
                chunk_size: None,
            });
        }
    }
}

impl eframe::App for VpkEditApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Poll async VPK/archive loader
        if let Some(loader) = self.pending_pack_load.take() {
            match loader.rx.try_recv() {
                Ok(Ok(payload)) => {
                    let path_str = payload.pack.file_path().to_string_lossy().replace('\\', "/");
                    self.options.push_recent(&path_str);
                    if self.tabs[self.active_tab].pack.is_some() {
                        self.add_empty_tab();
                    } else {
                        self.tabs[self.active_tab].audio_preview.stop();
                    }
                    let tab = self.tab_mut();
                    tab.tree = payload.tree;
                    tab.status_text = format!("Loaded {}", payload.pack.status_summary());
                    tab.modified = false;
                    tab.nav_history = vec![String::new()];
                    tab.nav_index = 0;
                    tab.nav_path_input.clear();
                    tab.format_filter.clear_all();
                    let is_bsp_pack = payload.pack.kind() == PackFileKind::Bsp;
                    tab.linked_assets = Some(payload.linked_assets);
                    tab.pack = Some(payload.pack);
                    if is_bsp_pack {
                        if let Some(bytes) = payload.bsp_bytes {
                            let pack_ref = tab.pack.as_ref();
                            tab.bsp_preview.load_bytes(&loader.file_name, &bytes, pack_ref, tab.linked_assets.as_ref());
                            tab.active_preview = ActivePreview::Bsp;
                        } else {
                            tab.select_path(ctx, "", false);
                        }
                    } else {
                        tab.select_path(ctx, "", false);
                    }
                }
                Ok(Err(e)) => {
                    self.dialogs.info_message = Some((
                        "Error".into(),
                        format!("Unable to load \"{}\":\n{e}", loader.file_name),
                    ));
                }
                Err(mpsc::TryRecvError::Disconnected) => {}
                Err(mpsc::TryRecvError::Empty) => {
                    self.pending_pack_load = Some(loader);
                    ctx.request_repaint();
                }
            }
        }
        if self.pending_pack_load.is_none() {
            if let Some(next_p) = self.pending_open_queue.pop_front() {
                self.load_path(ctx, &next_p, None);
            }
        }

        // Poll async Steam scan & update checker
        if let Some(ref rx) = self.steam_rx {
            if let Ok(games) = rx.try_recv() {
                self.steam_games = games;
                self.steam_rx = None;
            }
        }
        self.updater.poll();

        let lang = self.options.language;
        let s = tr(lang);
        let dark = is_dark_theme(ctx, &self.options);
        self.dialogs.ensure_logo(ctx);
        let modal_open = self.dialogs.any_modal_open() || self.updater.show_dialog || self.discord_config_open;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("tsedit_modal_open"), modal_open));

        // Drag & Drop handling
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            if self.tab().pack.is_none() || self.tab().active_preview != ActivePreview::Dir || self.is_read_only() {
                for p in dropped {
                    self.load_path(ctx, &p, None);
                }
            } else {
                let target_dir = self.tab().dir_preview.current_path.clone();
                let prev_mod = self.tab().modified;
                let mut snaps = Vec::new();
                let tab = self.tab_mut();
                if let Some(ref mut pack) = tab.pack {
                    let before_keys: std::collections::HashSet<String> =
                        pack.entries().keys().cloned().collect();
                    for p in dropped {
                        if p.is_file() {
                            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                            let dest = if target_dir.is_empty() {
                                fname.to_string()
                            } else {
                                format!("{target_dir}/{fname}")
                            };
                            snaps.push(Self::snapshot_entry(pack, &dest));
                            let _ = pack.add_entry_file(&dest, &p, EntryOptions::default());
                        } else if p.is_dir() {
                            let dname = p.file_name().and_then(|s| s.to_str()).unwrap_or("folder");
                            let dest = if target_dir.is_empty() {
                                dname.to_string()
                            } else {
                                format!("{target_dir}/{dname}")
                            };
                            let _ = pack.add_directory(&dest, &p, |_| EntryOptions::default());
                        }
                    }
                    for k in pack.entries().keys() {
                        if !before_keys.contains(k) && !snaps.iter().any(|s| s.path == *k) {
                            snaps.push(EntrySnapshot {
                                path: k.clone(),
                                data: None,
                            });
                        }
                    }
                    tab.modified = true;
                    tab.tree.rebuild(pack);
                    tab.select_path(ctx, &target_dir, false);
                }
                if !snaps.is_empty() {
                    self.push_undo(PackUndoStep {
                        prev_modified: prev_mod,
                        entries: snaps,
                        vpk_version: None,
                        chunk_size: None,
                    });
                }
            }
        }

        // Intercept OS window close if any tab has unsaved VPK / texture / editor edits
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Some(dirty_idx) = self.tabs.iter().position(|t| t.has_unsaved_changes()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending_quit_after_close = true;
                self.switch_tab(dirty_idx);
                self.close_tab(dirty_idx);
            }
        }

        // Global F11 App Fullscreen toggle (works anywhere in TSedit)
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.app_fullscreen = !self.app_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.app_fullscreen));
            if !self.app_fullscreen {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            }
        }

        // Handle ESC to exit viewer fullscreen mode
        if self.viewer_fullscreen {
            let valid_preview = matches!(
                self.tab().active_preview,
                ActivePreview::Mdl
                    | ActivePreview::Bsp
                    | ActivePreview::Texture
                    | ActivePreview::Image
                    | ActivePreview::Video
                    | ActivePreview::Res
            );
            if !valid_preview || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.viewer_fullscreen = false;
                let t = self.tab_mut();
                t.mdl_preview.reset_fullscreen_ui();
                t.bsp_preview.reset_fullscreen_ui();
                t.texture_preview.reset_fullscreen_ui();
                t.image_preview.reset_fullscreen_ui();
                t.res_preview.reset_fullscreen_ui();
                if !self.app_fullscreen {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
        }

        // Global shortcuts
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);
        let alt = ctx.input(|i| i.modifiers.alt);
        if !self.viewer_fullscreen && !ctx.wants_keyboard_input() {
            if (!ctrl && !shift && !alt && ctx.input(|i| i.key_pressed(egui::Key::Z)))
                || (ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::Z)))
            {
                let bone_undone = if self.tab().active_preview == ActivePreview::Mdl {
                    self.tab_mut().mdl_preview.undo_bone_if_active()
                } else {
                    false
                };
                let tex_undo_locked = self.tab().active_preview == ActivePreview::Texture
                    && self.tab().texture_preview.is_apply_undo_locked();
                let res_undo_locked = self.tab().active_preview == ActivePreview::Res
                    && self.tab().res_preview.is_apply_undo_locked();
                if !bone_undone && !tex_undo_locked && !res_undo_locked {
                    self.undo_last_action(ctx);
                }
            } else if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::C)) {
                self.copy_selected_entries();
            } else if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::V)) {
                self.paste_clipboard_entries(ctx);
            } else if ctrl
                && !shift
                && ctx.input(|i| i.key_pressed(egui::Key::T))
                && !matches!(self.tab().active_preview, ActivePreview::Texture | ActivePreview::Res)
            {
                self.add_empty_tab();
            } else if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Tab)) && self.tabs.len() > 1 {
                let len = self.tabs.len();
                let next = if shift {
                    (self.active_tab + len - 1) % len
                } else {
                    (self.active_tab + 1) % len
                };
                self.switch_tab(next);
            } else if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::O)) {
                self.open_file_dialog(ctx);
            } else if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::O)) {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    self.load_path(ctx, &d, None);
                }
            } else if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::S)) && !self.is_read_only() {
                self.save_pack(false);
            } else if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::S)) && !self.is_read_only() {
                self.save_pack(true);
            } else if ctrl && ctx.input(|i| i.key_pressed(egui::Key::W))
                && (self.tab().pack.is_some() || self.tabs.len() > 1)
            {
                let cur = self.active_tab;
                self.close_tab(cur);
            } else if ctrl && ctx.input(|i| i.key_pressed(egui::Key::E)) && self.tab().pack.is_some() {
                self.handle_dir_actions(ctx, vec![DirAction::ExtractDir(String::new())]);
            } else if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
                self.dialogs.show_about = true;
            } else if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
                self.dialogs.show_controls = true;
            } else if alt && ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.tab_mut().nav_back(ctx);
            } else if alt && ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.tab_mut().nav_next(ctx);
            } else if (alt && ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)))
                || ctx.input(|i| i.key_pressed(egui::Key::Backspace))
            {
                self.tab_mut().nav_up(ctx);
            } else if ctx.input(|i| i.key_pressed(egui::Key::Home)) {
                self.tab_mut().select_path(ctx, "", true);
            }
        }

        // Update window title
        let title = if let Some(ref p) = self.tab().pack {
            let star = if self.tab().has_unsaved_changes() { "*" } else { "" };
            format!("TSedit v0.7 - {}{star}", p.truncated_filename())
        } else {
            "TSedit v0.7".to_string()
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        // Top Workbench Bar (Hallmark Console / Studio Header; hidden in fullscreen viewer mode)
        if !self.viewer_fullscreen {
            egui::TopBottomPanel::top("menu_bar")
            .frame(topbar_frame(ctx, &self.options))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.dialogs.logo_small_texture.is_some() || self.dialogs.logo_texture.is_some() {
                        let (lrect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                        crate::dialogs::paint_program_logo(
                            ui.painter(),
                            self.dialogs.logo_small_texture.as_ref(),
                            self.dialogs.logo_texture.as_ref(),
                            lrect,
                            dark,
                        );
                    }
                    ui.add_space(4.0);

                    egui::menu::bar(ui, |ui| {
                        let icons = &self.icons.clone();
                        ui.menu_button(s.menu_file, |ui| {
                            ui.set_min_width(240.0);
                            if color_submenu_row(ui, s.menu_new, MenuColorIcon::New, icons, |ui| {
                                for kind in [
                                    PackFileKind::Bmz,
                                    PackFileKind::Fgp,
                                    PackFileKind::Fpx,
                                    PackFileKind::Pak,
                                    PackFileKind::Pck,
                                    PackFileKind::Vpk,
                                    PackFileKind::VpkVtmb,
                                    PackFileKind::Wad3,
                                    PackFileKind::Zip,
                                ] {
                                    if color_menu_btn(ui, true, kind.display_name(), MenuColorIcon::Pack, icons).clicked() {
                                        ui.close_menu();
                                        if kind == PackFileKind::Vpk {
                                            self.open_neutral_vpk_tab(ctx);
                                        } else {
                                            let d = default_pack_dialog(kind, false);
                                            if matches!(kind, PackFileKind::Fpx | PackFileKind::Zip | PackFileKind::Bmz) {
                                                self.dialogs.pack_options_dialog = Some(d);
                                            } else {
                                                self.create_pack_from_dialog(ctx, d);
                                            }
                                        }
                                    }
                                }
                            }) {}
                            if color_submenu_row(ui, s.menu_create_from_folder, MenuColorIcon::PackFolder, icons, |ui| {
                                for kind in [
                                    PackFileKind::Bmz,
                                    PackFileKind::Fgp,
                                    PackFileKind::Fpx,
                                    PackFileKind::Pak,
                                    PackFileKind::Pck,
                                    PackFileKind::Vpk,
                                    PackFileKind::VpkVtmb,
                                    PackFileKind::Wad3,
                                    PackFileKind::Zip,
                                ] {
                                    if color_menu_btn(ui, true, kind.display_name(), MenuColorIcon::PackFolder, icons).clicked() {
                                        ui.close_menu();
                                        let d = default_pack_dialog(kind, true);
                                        if matches!(kind, PackFileKind::Vpk | PackFileKind::Fpx | PackFileKind::Zip | PackFileKind::Bmz) {
                                            self.dialogs.pack_options_dialog = Some(d);
                                        } else {
                                            self.create_pack_from_dialog(ctx, d);
                                        }
                                    }
                                }
                            }) {}
                            if color_menu_btn(ui, true, s.welcome_merge_vpk_btn, MenuColorIcon::PackFolder, icons).clicked() {
                                ui.close_menu();
                                self.merge_vpk_files_flow(ctx);
                            }
                            if color_menu_btn(ui, true, &format!("{} (Ctrl+O)", s.menu_open), MenuColorIcon::Open, icons).clicked() {
                                ui.close_menu();
                                self.open_file_dialog(ctx);
                            }
                            if color_menu_btn(ui, true, &format!("{} (Ctrl+Shift+O)", s.welcome_folder_btn), MenuColorIcon::OpenFolder, icons).clicked() {
                                ui.close_menu();
                                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                    self.load_path(ctx, &d, None);
                                }
                            }
                            color_submenu_row(ui, s.menu_open_in_folder, MenuColorIcon::Steam, icons, |ui| {
                                if self.steam_games.is_empty() {
                                    ui.label(s.welcome_steam_empty);
                                } else {
                                    let games = self.steam_games.clone();
                                    for g in games {
                                        if color_menu_btn(ui, true, &g.name, MenuColorIcon::Steam, icons).clicked() {
                                            ui.close_menu();
                                            let exts: Vec<&str> = openable_extensions()
                                                .iter()
                                                .map(|e| e.trim_start_matches('.'))
                                                .collect();
                                            if let Some(files) = rfd::FileDialog::new()
                                                .set_directory(&g.install_dir)
                                                .add_filter("Supported Files", &exts)
                                                .pick_files()
                                            {
                                                for f in files {
                                                    self.load_path(ctx, &f, None);
                                                }
                                            }
                                        }
                                    }
                                }
                            });
                            color_submenu_row(ui, s.menu_open_recent, MenuColorIcon::Recent, icons, |ui| {
                                ui.set_min_width(330.0);
                                ui.set_max_width(430.0);
                                if self.options.open_recent.is_empty() {
                                    ui.label(s.menu_no_recent);
                                } else {
                                    let recents = self.options.open_recent.clone();
                                    for (idx, p) in recents.iter().enumerate() {
                                        let disp = format!("{}: {}", idx + 1, elide_recent_path(p, 52));
                                        let r = color_menu_btn(ui, true, &disp, MenuColorIcon::Pack, icons)
                                            .on_hover_text(p);
                                        if r.clicked() {
                                            ui.close_menu();
                                            self.load_path(ctx, Path::new(p), None);
                                        }
                                    }
                                    ui.separator();
                                    if color_menu_btn(ui, true, s.menu_clear_recent, MenuColorIcon::Close, icons).clicked() {
                                        self.options.open_recent.clear();
                                        self.options.save();
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.separator();
                            let has_pack = self.tab().pack.is_some();
                            let can_save = has_pack && self.tab().has_unsaved_changes();
                            if color_menu_btn(ui, can_save, &format!("{} (Ctrl+S)", s.menu_save), MenuColorIcon::Save, icons).clicked() {
                                ui.close_menu();
                                self.save_pack(false);
                            }
                            if color_menu_btn(ui, has_pack && !self.is_read_only(), &format!("{} (Ctrl+Shift+S)", s.menu_save_as), MenuColorIcon::SaveAs, icons).clicked() {
                                ui.close_menu();
                                self.save_pack(true);
                            }
                            if color_menu_btn(ui, has_pack, &format!("{} (Ctrl+W)", s.menu_close), MenuColorIcon::Close, icons).clicked() {
                                ui.close_menu();
                                let cur = self.active_tab;
                                self.close_tab(cur);
                            }
                            ui.separator();
                            if color_menu_btn(ui, true, &format!("{} (Alt+F4)", s.menu_quit), MenuColorIcon::Exit, icons).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });

                        ui.menu_button(s.menu_edit, |ui| {
                            ui.set_min_width(220.0);
                            let has_pack = self.tab().pack.is_some();
                            let ro = self.is_read_only();
                            let can_undo = has_pack && !ro && !self.tab().undo_stack.is_empty();
                            if color_menu_btn(ui, can_undo, &format!("{} (Z / Ctrl+Z)", s.menu_undo), MenuColorIcon::Undo, icons).clicked() {
                                ui.close_menu();
                                self.undo_last_action(ctx);
                            }
                            if color_menu_btn(ui, has_pack, &format!("{} (Ctrl+C)", s.menu_copy), MenuColorIcon::Copy, icons).clicked() {
                                ui.close_menu();
                                self.copy_selected_entries();
                            }
                            let can_paste = has_pack && !ro && !self.pack_clipboard.is_empty();
                            if color_menu_btn(ui, can_paste, &format!("{} (Ctrl+V)", s.menu_paste), MenuColorIcon::Paste, icons).clicked() {
                                ui.close_menu();
                                self.paste_clipboard_entries(ctx);
                            }
                            ui.separator();
                            if color_menu_btn(ui, has_pack, &format!("{} (Ctrl+E)", s.menu_extract_all), MenuColorIcon::Extract, icons).clicked() {
                                ui.close_menu();
                                self.handle_dir_actions(ctx, vec![DirAction::ExtractDir(String::new())]);
                            }
                            ui.separator();
                            if color_menu_btn(ui, has_pack && !ro, s.menu_new_folder, MenuColorIcon::Steam, icons).clicked() {
                                ui.close_menu();
                                let cur = self.tab().dir_preview.current_path.clone();
                                self.handle_dir_actions(ctx, vec![DirAction::CreateFolder(cur)]);
                            }
                            if color_menu_btn(ui, has_pack && !ro, s.menu_add_file, MenuColorIcon::Import, icons).clicked() {
                                ui.close_menu();
                                let cur = self.tab().dir_preview.current_path.clone();
                                self.handle_dir_actions(ctx, vec![DirAction::AddFilesToDir(cur)]);
                            }
                            if color_menu_btn(ui, has_pack && !ro, s.menu_add_folder, MenuColorIcon::Steam, icons).clicked() {
                                ui.close_menu();
                                let cur = self.tab().dir_preview.current_path.clone();
                                self.handle_dir_actions(ctx, vec![DirAction::AddDirToDir(cur)]);
                            }
                            if color_menu_btn(ui, has_pack && !ro, s.menu_mark_modified, MenuColorIcon::Star, icons).clicked() {
                                ui.close_menu();
                                self.tab_mut().modified = true;
                            }
                            ui.separator();
                            if color_menu_btn(ui, has_pack && !ro, s.tree_properties, MenuColorIcon::Settings, icons).clicked() {
                                ui.close_menu();
                                if let Some(ref pack) = self.tab().pack {
                                    let mut d = default_pack_dialog(pack.kind(), false);
                                    d.editing = true;
                                    d.vpk_version = pack.vpk_version().unwrap_or(2);
                                    d.vpk_chunk_size_mb = pack.chunk_size().unwrap_or(200 * 1024 * 1024) / (1024 * 1024);
                                    self.dialogs.pack_options_dialog = Some(d);
                                }
                            }
                        });

                        ui.menu_button(s.menu_options, |ui| {
                            ui.set_min_width(250.0);
                            if color_check_menu_btn(
                                ui,
                                self.options.advanced_file_props,
                                s.opt_advanced_props,
                                MenuColorIcon::AppLogo,
                                icons,
                            )
                            .clicked()
                            {
                                self.options.advanced_file_props = !self.options.advanced_file_props;
                                self.options.save();
                            }
                            if color_check_menu_btn(
                                ui,
                                self.options.disable_steam_scanner,
                                s.opt_disable_steam_scanner,
                                MenuColorIcon::Steam,
                                icons,
                            )
                            .clicked()
                            {
                                self.options.disable_steam_scanner = !self.options.disable_steam_scanner;
                                self.options.save();
                            }
                            ui.separator();
                            if color_check_menu_btn(
                                ui,
                                self.options.discord_rpc_enabled,
                                s.drpc_plugin_toggle,
                                MenuColorIcon::Discord,
                                icons,
                            )
                            .clicked()
                            {
                                self.options.discord_rpc_enabled = !self.options.discord_rpc_enabled;
                                self.options.save();
                            }
                            if color_menu_btn(ui, true, s.drpc_cfg_id, MenuColorIcon::Discord, icons).clicked() {
                                self.discord_client_id_draft = self.options.discord_client_id.clone();
                                self.discord_config_open = true;
                                ui.close_menu();
                            }
                            color_submenu_row(ui, s.drpc_privacy, MenuColorIcon::Discord, icons, |ui| {
                                let lang_now = self.options.language;
                                for &pm in DiscordPrivacyMode::all() {
                                    if ui
                                        .selectable_value(&mut self.options.discord_privacy, pm, pm.label(lang_now))
                                        .clicked()
                                    {
                                        self.options.save();
                                    }
                                }
                            });
                            color_submenu_row(ui, s.drpc_lang, MenuColorIcon::Language, icons, |ui| {
                                let lang_now = self.options.language;
                                for &dl in DiscordLocale::all() {
                                    if ui
                                        .selectable_value(&mut self.options.discord_locale, dl, dl.label(lang_now))
                                        .clicked()
                                    {
                                        self.options.save();
                                    }
                                }
                            });
                            ui.separator();
                            let es_pkg = self.options.language.resolve() == AppLanguage::Spanish;
                            let pkg_title = if es_pkg {
                                "Paquetes y Extracción"
                            } else {
                                "Packages & Extraction"
                            };
                            color_submenu_row(ui, pkg_title, MenuColorIcon::Settings, icons, |ui| {
                                if ui
                                    .checkbox(
                                        &mut self.options.extract_overwrite_existing,
                                        if es_pkg {
                                            "Sobreescribir archivos existentes al extraer"
                                        } else {
                                            "Overwrite existing files on extract"
                                        },
                                    )
                                    .changed()
                                {
                                    self.options.save();
                                }
                                if ui
                                    .checkbox(
                                        &mut self.options.extract_preserve_hierarchy,
                                        if es_pkg {
                                            "Conservar subcarpetas en extracción múltiple"
                                        } else {
                                            "Preserve folder hierarchy for multi-extract"
                                        },
                                    )
                                    .changed()
                                {
                                    self.options.save();
                                }
                                if ui
                                    .checkbox(
                                        &mut self.options.validate_crc_on_extract,
                                        if es_pkg {
                                            "Verificar CRC32 durante la extracción"
                                        } else {
                                            "Validate CRC32 checksums on extract"
                                        },
                                    )
                                    .changed()
                                {
                                    self.options.save();
                                }
                                if ui
                                    .checkbox(
                                        &mut self.options.vpk_generate_md5_on_save,
                                        if es_pkg {
                                            "Generar tabla MD5 al guardar VPK v2"
                                        } else {
                                            "Generate chunk MD5 table when saving VPK v2"
                                        },
                                    )
                                    .changed()
                                {
                                    self.options.save();
                                }
                            });
                            ui.separator();
                            color_submenu_row(ui, s.menu_language, MenuColorIcon::Language, icons, |ui| {
                                ui.set_min_width(210.0);
                                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                                    for &opt_lang in AppLanguage::all() {
                                        if ui.selectable_value(&mut self.options.language, opt_lang, opt_lang.label()).clicked() {
                                            self.options.save();
                                        }
                                    }
                                });
                            });
                            color_submenu_row(ui, s.menu_theme, MenuColorIcon::Theme, icons, |ui| {
                                for &theme in AppTheme::all() {
                                    if ui.selectable_value(&mut self.options.theme, theme, theme.label(self.options.language)).clicked() {
                                        apply_theme(ctx, &self.options);
                                        self.options.save();
                                    }
                                }
                            });
                            color_submenu_row(ui, s.menu_entry_tree, MenuColorIcon::EntryTree, icons, |ui| {
                                if ui.checkbox(&mut self.options.entry_tree_auto_expand, s.opt_auto_expand).changed() {
                                    self.options.save();
                                }
                                if ui.checkbox(&mut self.options.entry_tree_auto_collapse, s.opt_auto_collapse).changed() {
                                    self.options.save();
                                }
                                if ui.checkbox(&mut self.options.entry_tree_hide_icons, s.opt_hide_icons).changed() {
                                    self.options.save();
                                }
                            });
                            ui.separator();
                            if color_menu_btn(ui, true, s.opt_fullscreen_f11, MenuColorIcon::Fullscreen, icons).clicked() {
                                ui.close_menu();
                                self.app_fullscreen = !self.app_fullscreen;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.app_fullscreen));
                                if !self.app_fullscreen {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                                }
                            }
                        });

                        ui.menu_button(s.menu_tools, |ui| {
                            ui.set_min_width(220.0);
                            let es = self.options.language.resolve() == crate::options::AppLanguage::Spanish;
                            let has_pack = self.tab().pack.is_some();
                            let is_dirty = self.tab().modified;
                            if color_menu_btn(ui, has_pack, s.menu_verify_checksums, MenuColorIcon::Verify, icons).clicked() {
                                ui.close_menu();
                                if let Some(ref pack) = self.tab().pack {
                                    let mut rep = String::new();
                                    if is_dirty {
                                        rep.push_str(if es {
                                            "AVISO: Hay cambios sin guardar en memoria; las sumas de paquete verifican el archivo guardado en disco.\n\n"
                                        } else {
                                            "WARNING: Unsaved edits exist in memory; pack checksum verifies the file saved on disk.\n\n"
                                        });
                                    }
                                    if !pack.has_pack_checksum() {
                                        rep.push_str(if es {
                                            "No hay suma de comprobación global en el paquete.\n\n"
                                        } else {
                                            "No overall file checksum present.\n\n"
                                        });
                                    } else if pack.verify_pack_checksum() {
                                        rep.push_str(if es {
                                            "OK: La suma de comprobación global del paquete coincide.\n\n"
                                        } else {
                                            "OK: Overall pack checksum matches.\n\n"
                                        });
                                    } else {
                                        rep.push_str(if es {
                                            "ERROR: ¡La suma de comprobación global del paquete no coincide!\n\n"
                                        } else {
                                            "FAIL: Overall pack checksum mismatch!\n\n"
                                        });
                                    }
                                    if !pack.has_entry_checksums() {
                                        rep.push_str(if es {
                                            "Este formato no almacena sumas de comprobación individuales por archivo."
                                        } else {
                                            "This format does not store per-file checksums."
                                        });
                                    } else {
                                        let bad = pack.verify_entry_checksums();
                                        if bad.is_empty() {
                                            rep.push_str(if es {
                                                "OK: Todas las sumas de comprobación de los archivos coinciden."
                                            } else {
                                                "OK: All file checksums match."
                                            });
                                        } else {
                                            rep.push_str(&format!(
                                                "{} {}:\n{}",
                                                if es { "ERROR: Fallaron archivos:" } else { "FAIL: file(s) failed:" },
                                                bad.len(),
                                                bad.join("\n")
                                            ));
                                        }
                                    }
                                    self.dialogs.checksums_report = Some(rep);
                                }
                            }
                            if color_menu_btn(ui, has_pack, s.menu_verify_signature, MenuColorIcon::Verify, icons).clicked() {
                                ui.close_menu();
                                if let Some(ref pack) = self.tab().pack {
                                    let msg = if !pack.has_signature() {
                                        if es {
                                            "El archivo no contiene una firma digital."
                                        } else {
                                            "File does not have a signature."
                                        }
                                        .into()
                                    } else if pack.verify_signature() {
                                        if es {
                                            "OK: La firma digital del archivo es válida."
                                        } else {
                                            "OK: File signature is valid."
                                        }
                                        .into()
                                    } else {
                                        if es {
                                            "ERROR: ¡La firma digital del archivo no es válida!"
                                        } else {
                                            "FAIL: File signature is invalid!"
                                        }
                                        .into()
                                    };
                                    self.dialogs.signature_report = Some(msg);
                                }
                            }
                            ui.separator();
                            if color_menu_btn(ui, true, s.menu_generate_keypair, MenuColorIcon::Key, icons).clicked() {
                                ui.close_menu();
                                if let Some(base) = rfd::FileDialog::new()
                                    .set_title(if es { "Nombre base del par de claves" } else { "Keypair Base Name" })
                                    .save_file()
                                {
                                    match generate_keypair_files(&base) {
                                        Ok((priv_p, pub_p)) => {
                                            self.dialogs.info_message = Some((
                                                if es { "Par de claves generado".into() } else { "Keypair Generated".into() },
                                                format!(
                                                    "{}\n{}\n{}",
                                                    if es { "Archivos creados:" } else { "Created:" },
                                                    priv_p.display(),
                                                    pub_p.display()
                                                ),
                                            ));
                                        }
                                        Err(e) => {
                                            self.dialogs.info_message = Some((s.dlg_error_title.into(), e.to_string()));
                                        }
                                    }
                                }
                            }
                            let can_sign_vpk = self
                                .tab()
                                .pack
                                .as_ref()
                                .map(|p| p.kind() == PackFileKind::Vpk && p.vpk_version() == Some(2))
                                .unwrap_or(false);
                            if color_menu_btn(ui, can_sign_vpk, s.menu_sign_vpk, MenuColorIcon::Key, icons).clicked() {
                                ui.close_menu();
                                if let Some(key_file) = rfd::FileDialog::new()
                                    .add_filter(if es { "Clave privada" } else { "Private Key" }, &["vdf", "pem"])
                                    .pick_file()
                                {
                                    let sign_res = {
                                        let tab = self.tab_mut();
                                        match tab.pack {
                                            Some(ref mut pack) => match pack.sign_with_key(&key_file) {
                                                Ok(()) => {
                                                    tab.modified = false;
                                                    tab.tree.rebuild(pack);
                                                    tab.status_text = format!("Loaded {}", pack.status_summary());
                                                    Ok(())
                                                }
                                                Err(e) => Err(e.to_string()),
                                            },
                                            None => Ok(()),
                                        }
                                    };
                                    match sign_res {
                                        Ok(()) => {
                                            self.dialogs.info_message = Some((
                                                s.dlg_ok.into(),
                                                if es {
                                                    "Paquete VPK firmado correctamente.".into()
                                                } else {
                                                    "Signed pack file.".into()
                                                },
                                            ));
                                        }
                                        Err(err) => {
                                            self.dialogs.info_message = Some((s.dlg_error_title.into(), err));
                                        }
                                    }
                                }
                            }
                        });

                        ui.menu_button(s.menu_help, |ui| {
                            ui.set_min_width(210.0);
                            if color_menu_btn(ui, true, &format!("{} (F1)", s.menu_about), MenuColorIcon::About, icons).clicked() {
                                ui.close_menu();
                                self.dialogs.show_about = true;
                            }
                            if color_menu_btn(ui, true, &format!("{} (F2)", s.menu_controls), MenuColorIcon::Controls, icons).clicked() {
                                ui.close_menu();
                                self.dialogs.show_controls = true;
                            }
                            if color_menu_btn(ui, true, s.menu_check_updates, MenuColorIcon::Verify, icons).clicked() {
                                ui.close_menu();
                                self.updater.start_check(ctx);
                            }
                            ui.separator();
                            if color_menu_btn(ui, true, s.link_discord, MenuColorIcon::Discord, icons).clicked() {
                                ui.close_menu();
                                ctx.open_url(egui::OpenUrl::new_tab(URL_DISCORD));
                            }
                            if color_menu_btn(ui, true, s.link_kofi, MenuColorIcon::Kofi, icons).clicked() {
                                ui.close_menu();
                                ctx.open_url(egui::OpenUrl::new_tab(URL_KOFI));
                            }
                            if color_menu_btn(ui, true, s.link_paypal, MenuColorIcon::PayPal, icons).clicked() {
                                ui.close_menu();
                                ctx.open_url(egui::OpenUrl::new_tab(URL_PAYPAL));
                            }
                        });
                    });

                    ui.add_space(10.0);
                    let mut top_open_file = false;
                    let mut top_save_file = false;
                    {
                        let tab = &mut self.tabs[self.active_tab];
                        let can_back = tab.nav_index > 0;
                        let can_next = tab.nav_index + 1 < tab.nav_history.len();
                        let cur_path = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                        let at_root = cur_path.is_empty();
                        let has_pack = tab.pack.is_some();

                        if let Some(l_tex) = self.icons.ui_icon("left") {
                            let tint = nav_glyph_tint(dark, can_back);
                            let r = ui.add_enabled(
                                can_back,
                                egui::Button::image(
                                    egui::Image::new(egui::load::SizedTexture::new(l_tex.id(), egui::vec2(14.0, 14.0)))
                                        .tint(tint),
                                )
                                .min_size(egui::vec2(26.0, 24.0)),
                            ).on_hover_text(s.nav_back_tip);
                            if r.clicked() && can_back {
                                tab.nav_back(ctx);
                            }
                        } else if nav_tool_button(ui, 26.0, can_back, dark, s.nav_back_tip, draw_chevron_left).clicked() && can_back {
                            tab.nav_back(ctx);
                        }
                        if let Some(r_tex) = self.icons.ui_icon("right") {
                            let tint = nav_glyph_tint(dark, can_next);
                            let r = ui.add_enabled(
                                can_next,
                                egui::Button::image(
                                    egui::Image::new(egui::load::SizedTexture::new(r_tex.id(), egui::vec2(14.0, 14.0)))
                                        .tint(tint),
                                )
                                .min_size(egui::vec2(26.0, 24.0)),
                            ).on_hover_text(s.nav_forward_tip);
                            if r.clicked() && can_next {
                                tab.nav_next(ctx);
                            }
                        } else if nav_tool_button(ui, 26.0, can_next, dark, s.nav_forward_tip, draw_chevron_right).clicked() && can_next {
                            tab.nav_next(ctx);
                        }
                        if let Some(h_tex) = self.icons.ui_icon("home") {
                            let tint = nav_glyph_tint(dark, has_pack && !at_root);
                            let r = ui.add_enabled(
                                has_pack && !at_root,
                                egui::Button::image(
                                    egui::Image::new(egui::load::SizedTexture::new(h_tex.id(), egui::vec2(14.0, 14.0)))
                                        .tint(tint),
                                )
                                .min_size(egui::vec2(26.0, 24.0)),
                            ).on_hover_text(s.nav_home_tip);
                            if r.clicked() && has_pack {
                                tab.select_path(ctx, "", true);
                            }
                        } else if nav_tool_button(ui, 26.0, has_pack && !at_root, dark, s.nav_home_tip, draw_home_glyph).clicked() && has_pack {
                            tab.select_path(ctx, "", true);
                        }

                        // Recessed Workbench Search Well
                        let search_w = (ui.available_width() - 320.0).clamp(150.0, 360.0);
                        well_frame(dark)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.set_width(search_w);
                                ui.horizontal(|ui| {
                                    let (mr, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                                    let mc = mr.center();
                                    let fg = text_muted(dark);
                                    ui.painter().circle_stroke(mc - egui::vec2(1.5, 1.5), 4.2, egui::Stroke::new(1.4_f32, fg));
                                    ui.painter().line_segment([mc + egui::vec2(1.8, 1.8), mc + egui::vec2(5.2, 5.2)], egui::Stroke::new(1.5_f32, fg));

                                    let edit_w = (search_w - if tab.search_query.is_empty() { 22.0 } else { 64.0 }).max(80.0);
                                    ui.add_enabled(
                                        has_pack,
                                        egui::TextEdit::singleline(&mut tab.search_query)
                                            .frame(false)
                                            .hint_text(s.search_hint)
                                            .desired_width(edit_w),
                                    );
                                    if !tab.search_query.is_empty() && ui.small_button(s.clear_btn).clicked() {
                                        tab.search_query.clear();
                                    }
                                });
                            });

                        // Right-side Discord + Quick Actions (with vivid color icons)
                        let can_quick_save = tab.has_unsaved_changes();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if can_quick_save {
                                if color_pill_btn(ui, true, s.menu_save, MenuColorIcon::Save, true, &self.icons).clicked() {
                                    top_save_file = true;
                                }
                            } else if color_pill_btn(ui, true, s.welcome_open_btn, MenuColorIcon::Open, true, &self.icons).clicked() {
                                top_open_file = true;
                            }
                            if color_pill_btn(ui, true, s.link_discord, MenuColorIcon::Discord, false, &self.icons).clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(URL_DISCORD));
                            }
                            let lang_now = self.options.language;
                            ui.menu_button(lang_now.short_code(), |ui| {
                                ui.set_min_width(210.0);
                                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                                    for &opt_lang in AppLanguage::all() {
                                        if ui.selectable_value(&mut self.options.language, opt_lang, opt_lang.label()).clicked() {
                                            self.options.save();
                                            ui.close_menu();
                                        }
                                    }
                                });
                            });
                        });
                    }
                    if top_save_file {
                        self.save_pack(false);
                    } else if top_open_file {
                        self.open_file_dialog(ctx);
                    }
                });
            });
        }

        // Multi-Archive Tab Strip (Hallmark Console / Studio Ruled Tabs)
        let mut switch_to_tab: Option<usize> = None;
        let mut close_tab_idx: Option<usize> = None;
        let mut trigger_add_tab = false;
        let mut tab_rects: Vec<egui::Rect> = Vec::new();
        let tab_dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let tab_slide_k = (tab_dt * 18.0).min(1.0);
        let pointer_x_opt = ctx.input(|i| i.pointer.interact_pos()).map(|p| p.x);
        struct DragTabOverlay {
            rect: egui::Rect,
            label: String,
            show_close: bool,
            has_pack: bool,
        }
        let mut drag_overlay: Option<DragTabOverlay> = None;

        if !self.viewer_fullscreen {
            egui::TopBottomPanel::top("tab_bar")
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_WELL } else { LT_WELL })
                    .stroke(egui::Stroke::new(1.0_f32, border_color(dark)))
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                let row_rect = ui.max_rect();
                if ui.rect_contains_pointer(row_rect) {
                    let dy = ui.input(|i| {
                        if i.smooth_scroll_delta.y.abs() > 0.05 {
                            i.smooth_scroll_delta.y
                        } else {
                            i.raw_scroll_delta.y
                        }
                    });
                    if dy.abs() > 0.05 {
                        self.tabs_scroll_x = (self.tabs_scroll_x - dy * 1.6).max(0.0);
                    }
                }
                ui.horizontal(|ui| {
                    let tab_count = self.tabs.len();
                    if ui
                        .add(ruled_button("+", dark))
                        .on_hover_text(s.tab_new_tip)
                        .clicked()
                    {
                        trigger_add_tab = true;
                    }
                    if ui
                        .add(ruled_button("<", dark))
                        .on_hover_text(s.nav_back_tip)
                        .clicked()
                    {
                        self.tabs_scroll_x = (self.tabs_scroll_x - 190.0).max(0.0);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clear_all_resp = if let Some(trash_tex) = self.icons.ui_icon("ico_trash") {
                            ui.add(
                                egui::Button::image(egui::Image::new(egui::load::SizedTexture::new(
                                    trash_tex.id(),
                                    egui::vec2(14.0, 14.0),
                                )))
                                .min_size(egui::vec2(24.0, 22.0)),
                            )
                            .on_hover_text(s.tab_close_all_tip)
                        } else {
                            ui.add(ruled_button("🗑", dark)).on_hover_text(s.tab_close_all_tip)
                        };
                        if clear_all_resp.clicked() {
                            self.dialogs.confirm_close_all_tabs = true;
                        }
                        if ui
                            .add(ruled_button(">", dark))
                            .on_hover_text(s.nav_forward_tip)
                            .clicked()
                        {
                            self.tabs_scroll_x += 190.0;
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let scroll_out = egui::ScrollArea::horizontal()
                                .id_salt("vpk_tabs_scroll")
                                .horizontal_scroll_offset(self.tabs_scroll_x)
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .show(ui, |ui| {
                                    let clip_bar = ui.clip_rect();
                                    ui.horizontal(|ui| {
                                for (idx, tab) in self.tabs.iter().enumerate() {
                                    let is_active = idx == self.active_tab;
                                    let label_title = if let Some(ref pk) = tab.pack {
                                        let star = if tab.has_unsaved_changes() { "*" } else { "" };
                                        let base = tab
                                            .dir_preview
                                            .active_addon_title()
                                            .filter(|t| !t.is_empty())
                                            .map(|t| t.to_string())
                                            .unwrap_or_else(|| pk.truncated_filename());
                                        format!("{base}{star}")
                                    } else {
                                        s.tab_home.to_string()
                                    };
                                    let show_close = tab_count > 1 || tab.pack.is_some();
                                    let est_w = (label_title.chars().count() as f32 * 7.2 + if show_close { 52.0 } else { 34.0 })
                                        .clamp(92.0, 230.0);

                                    let (trect, tresp) = ui.allocate_exact_size(
                                        egui::vec2(est_w, 26.0),
                                        egui::Sense::click_and_drag(),
                                    );
                                    tab_rects.push(trect);
                                    let is_dragging = self.dragging_tab == Some(idx);

                                    // Smooth spring slide for tab slots when neighboring tabs swap
                                    let target_x = trect.left();
                                    let vis_x = self.tab_anim_x.entry(tab.id).or_insert(target_x);
                                    *vis_x += (target_x - *vis_x) * tab_slide_k;
                                    if (*vis_x - target_x).abs() > 0.35 {
                                        ctx.request_repaint();
                                    }
                                    let draw_rect = trect.translate(egui::vec2(*vis_x - trect.left(), 0.0));

                                    if is_dragging {
                                        // Recessed slot placeholder under the lifted dragged tab
                                        let slot_bg = if dark {
                                            egui::Color32::from_rgba_unmultiplied(18, 20, 25, 180)
                                        } else {
                                            egui::Color32::from_rgba_unmultiplied(216, 222, 230, 180)
                                        };
                                        ui.painter().rect_filled(trect, egui::CornerRadius::same(3), slot_bg);
                                        ui.painter().rect_stroke(
                                            trect,
                                            egui::CornerRadius::same(3),
                                            egui::Stroke::new(
                                                1.0_f32,
                                                egui::Color32::from_rgba_unmultiplied(
                                                    accent_color(dark).r(),
                                                    accent_color(dark).g(),
                                                    accent_color(dark).b(),
                                                    110,
                                                ),
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        let raw_x = pointer_x_opt
                                            .map(|px| px - self.dragging_tab_grab_dx)
                                            .unwrap_or(trect.left());
                                        let clamped_x = raw_x.clamp(
                                            clip_bar.left() + 2.0,
                                            (clip_bar.right() - est_w - 2.0).max(clip_bar.left() + 2.0),
                                        );
                                        let float_rect = trect.translate(egui::vec2(clamped_x - trect.left(), -3.0));
                                        *vis_x = clamped_x;
                                        drag_overlay = Some(DragTabOverlay {
                                            rect: float_rect,
                                            label: label_title.clone(),
                                            show_close,
                                            has_pack: tab.pack.is_some(),
                                        });
                                        ctx.request_repaint();
                                    } else {
                                        let tbg = if is_active {
                                            if dark { HL_PANEL } else { LT_PANEL }
                                        } else if tresp.hovered() {
                                            if dark { HL_HOVER } else { LT_HOVER }
                                        } else if dark {
                                            HL_WELL
                                        } else {
                                            LT_WELL
                                        };
                                        ui.painter().rect_filled(draw_rect, egui::CornerRadius::same(3), tbg);
                                        ui.painter().rect_stroke(
                                            draw_rect,
                                            egui::CornerRadius::same(3),
                                            egui::Stroke::new(
                                                1.0_f32,
                                                if is_active { accent_color(dark) } else { border_color(dark) },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        if is_active {
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(draw_rect.left() + 2.0, draw_rect.top() + 1.0),
                                                    egui::pos2(draw_rect.right() - 2.0, draw_rect.top() + 1.0),
                                                ],
                                                egui::Stroke::new(2.0_f32, accent_color(dark)),
                                            );
                                        }

                                        let irec = egui::Rect::from_center_size(
                                            egui::pos2(draw_rect.left() + 13.0, draw_rect.center().y),
                                            egui::Vec2::splat(15.0),
                                        );
                                        let ticon = if tab.pack.is_some() {
                                            IconKind::Pack
                                        } else {
                                            IconKind::FolderOpen
                                        };
                                        self.icons.paint(ui.painter(), ticon, irec, dark);

                                        let close_draw_rect = egui::Rect::from_center_size(
                                            egui::pos2(draw_rect.right() - 12.0, draw_rect.center().y),
                                            egui::Vec2::splat(16.0),
                                        );
                                        let close_hit_rect = egui::Rect::from_center_size(
                                            egui::pos2(trect.right() - 12.0, trect.center().y),
                                            egui::Vec2::splat(16.0),
                                        );
                                        let text_right = if show_close {
                                            close_draw_rect.left() - 4.0
                                        } else {
                                            draw_rect.right() - 6.0
                                        };
                                        let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                                            egui::pos2(irec.right() + 5.0, draw_rect.top()),
                                            egui::pos2(text_right.max(irec.right() + 20.0), draw_rect.bottom()),
                                        ));
                                        clipped.text(
                                            egui::pos2(irec.right() + 5.0, draw_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            &label_title,
                                            egui::FontId::proportional(12.0),
                                            if is_active { text_primary(dark) } else { text_secondary(dark) },
                                        );

                                        let mut close_clicked = false;
                                        if show_close {
                                            let cresp = ui.interact(
                                                close_hit_rect,
                                                ui.make_persistent_id(("tab_close", tab.id)),
                                                egui::Sense::click(),
                                            );
                                            let c_hot = cresp.hovered();
                                            let c_col = if c_hot {
                                                accent_color(dark)
                                            } else {
                                                text_muted(dark)
                                            };
                                            ui.painter().text(
                                                close_draw_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "×",
                                                egui::FontId::proportional(13.0),
                                                c_col,
                                            );
                                            if cresp.clicked() {
                                                close_clicked = true;
                                                close_tab_idx = Some(idx);
                                            }
                                            cresp.on_hover_text(s.tab_close_tip);
                                        }

                                        if !close_clicked {
                                            if tresp.drag_started_by(egui::PointerButton::Primary) {
                                                self.dragging_tab = Some(idx);
                                                self.dragging_tab_grab_dx = pointer_x_opt
                                                    .map(|px| (px - trect.left()).clamp(8.0, est_w - 8.0))
                                                    .unwrap_or(est_w * 0.5);
                                                switch_to_tab = Some(idx);
                                            } else if tresp.clicked() {
                                                switch_to_tab = Some(idx);
                                            } else if tresp.middle_clicked() && show_close {
                                                close_tab_idx = Some(idx);
                                            }
                                        }
                                        if let Some(ref pk) = tab.pack {
                                            tresp.on_hover_text(pk.file_path().display().to_string());
                                        }
                                    }
                                }
                            });
                        });
                        let max_scroll = (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
                        self.tabs_scroll_x = scroll_out.state.offset.x.clamp(0.0, max_scroll);
                        });
                    });
                });
            });

        // Paint lifted floating dragged tab over the tab bar so it tracks the cursor smoothly
        if let Some(ov) = drag_overlay {
            let fg_painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("vpk_drag_tab_overlay"),
            ));
            let shadow_rect = ov.rect.translate(egui::vec2(0.0, 3.0));
            fg_painter.rect_filled(
                shadow_rect,
                egui::CornerRadius::same(4),
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 105),
            );
            let tbg = if dark { HL_PANEL } else { LT_PANEL };
            fg_painter.rect_filled(ov.rect, egui::CornerRadius::same(3), tbg);
            fg_painter.rect_stroke(
                ov.rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.5_f32, accent_color(dark)),
                egui::StrokeKind::Inside,
            );
            fg_painter.line_segment(
                [
                    egui::pos2(ov.rect.left() + 2.0, ov.rect.top() + 1.0),
                    egui::pos2(ov.rect.right() - 2.0, ov.rect.top() + 1.0),
                ],
                egui::Stroke::new(2.2_f32, accent_color(dark)),
            );
            let irec = egui::Rect::from_center_size(
                egui::pos2(ov.rect.left() + 13.0, ov.rect.center().y),
                egui::Vec2::splat(15.0),
            );
            let ticon = if ov.has_pack {
                IconKind::Pack
            } else {
                IconKind::FolderOpen
            };
            self.icons.paint(&fg_painter, ticon, irec, dark);
            let close_x = ov.rect.right() - 12.0;
            let text_right = if ov.show_close { close_x - 10.0 } else { ov.rect.right() - 6.0 };
            let clipped = fg_painter.with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(irec.right() + 5.0, ov.rect.top()),
                egui::pos2(text_right.max(irec.right() + 20.0), ov.rect.bottom()),
            ));
            clipped.text(
                egui::pos2(irec.right() + 5.0, ov.rect.center().y),
                egui::Align2::LEFT_CENTER,
                &ov.label,
                egui::FontId::proportional(12.0),
                text_primary(dark),
            );
            if ov.show_close {
                fg_painter.text(
                    egui::pos2(close_x, ov.rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    "×",
                    egui::FontId::proportional(13.0),
                    text_muted(dark),
                );
            }
        }

        // Drag-reorder tabs horizontally
        if let Some(drag_idx) = self.dragging_tab {
            if !ctx.input(|i| i.pointer.primary_down()) || drag_idx >= self.tabs.len() {
                self.dragging_tab = None;
            } else if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if drag_idx > 0 {
                    if let Some(left_r) = tab_rects.get(drag_idx - 1) {
                        if pos.x < left_r.center().x {
                            self.tabs.swap(drag_idx, drag_idx - 1);
                            if self.active_tab == drag_idx {
                                self.active_tab = drag_idx - 1;
                            } else if self.active_tab == drag_idx - 1 {
                                self.active_tab = drag_idx;
                            }
                            self.dragging_tab = Some(drag_idx - 1);
                        }
                    }
                }
                if let Some(cur_drag) = self.dragging_tab {
                    if cur_drag + 1 < tab_rects.len() && cur_drag + 1 < self.tabs.len() {
                        if let Some(right_r) = tab_rects.get(cur_drag + 1) {
                            if pos.x > right_r.center().x {
                                self.tabs.swap(cur_drag, cur_drag + 1);
                                if self.active_tab == cur_drag {
                                    self.active_tab = cur_drag + 1;
                                } else if self.active_tab == cur_drag + 1 {
                                    self.active_tab = cur_drag;
                                }
                                self.dragging_tab = Some(cur_drag + 1);
                            }
                        }
                    }
                }
            }
        }

        if trigger_add_tab {
            self.add_empty_tab();
        } else if let Some(idx) = close_tab_idx {
            self.close_tab(idx);
        } else if let Some(idx) = switch_to_tab {
            self.switch_tab(idx);
        }
        }

        // Bottom Instrument Readout Strip
        if !self.viewer_fullscreen {
            egui::TopBottomPanel::bottom("status_bar")
            .frame(bottombar_frame(ctx, &self.options))
            .show(ctx, |ui| {
                let mut open_drpc_cfg = false;
                let tab = self.tab();
                ui.horizontal(|ui| {
                    let cur_entry = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                    let active_icon = if tab.pack.is_none() || cur_entry.is_empty() {
                        IconKind::Pack
                    } else if tab.tree.root.find_dir(&cur_entry).is_some() {
                        IconKind::Folder
                    } else {
                        IconKind::from_extension(&cur_entry)
                    };

                    let (irec, _) = ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::hover());
                    self.icons.paint_entry(ui.painter(), &cur_entry, active_icon, irec, dark);
                    ui.add_space(6.0);

                    ui.vertical(|ui| {
                        let primary_name = if let Some(ref pack) = tab.pack {
                            if cur_entry.is_empty() {
                                pack.truncated_filename()
                            } else {
                                cur_entry.rsplit('/').next().unwrap_or(&cur_entry).to_string()
                            }
                        } else {
                            s.status_no_pack.to_string()
                        };
                        let secondary_meta = if let Some(ref pack) = tab.pack {
                            let kind_str = active_icon.label(lang);
                            format!(
                                "{kind_str}  |  {} {}  |  {}",
                                pack.entries().len(),
                                s.status_entries,
                                crate::dir_preview::format_size(tab.tree.root.size)
                            )
                        } else {
                            s.welcome_formats_desc.to_string()
                        };
                        ui.label(egui::RichText::new(primary_name).strong().color(text_primary(dark)));
                        ui.label(egui::RichText::new(secondary_meta).size(11.5).color(text_secondary(dark)));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}  |  {}",
                                self.options.language.label(),
                                self.options.theme.label(self.options.language)
                            ))
                            .size(11.5)
                            .color(text_muted(dark)),
                        );
                        ui.separator();
                        let es_r = lang.resolve() == AppLanguage::Spanish;
                        let (drpc_label, drpc_col) = match self.discord_rpc.status() {
                            DiscordRpcStatus::Connected => (
                                if es_r {
                                    "Discord: Activo".to_string()
                                } else {
                                    "Discord: Active".to_string()
                                },
                                HL_OK,
                            ),
                            DiscordRpcStatus::InvalidClientId(_) => (
                                if es_r {
                                    "Discord: App ID inválido (clic)".to_string()
                                } else {
                                    "Discord: Invalid App ID (click)".to_string()
                                },
                                accent_color(dark),
                            ),
                            DiscordRpcStatus::WaitingForDiscord => (
                                if es_r {
                                    "Discord: esperando cliente...".to_string()
                                } else {
                                    "Discord: waiting...".to_string()
                                },
                                text_muted(dark),
                            ),
                            DiscordRpcStatus::Disabled => (
                                "Discord: Off".to_string(),
                                text_muted(dark),
                            ),
                        };
                        if ui
                            .add(egui::Button::new(egui::RichText::new(drpc_label).size(11.0).color(drpc_col)).frame(false))
                            .on_hover_text(s.drpc_plugin_toggle)
                            .clicked()
                        {
                            open_drpc_cfg = true;
                        }
                        if tab.has_unsaved_changes() {
                            ui.separator();
                            ui.label(
                                egui::RichText::new(s.status_modified)
                                    .size(11.5)
                                    .strong()
                                    .color(accent_color(dark)),
                            );
                        } else if let Some(ref pack) = tab.pack {
                            if pack.is_read_only() {
                                ui.separator();
                                ui.label(egui::RichText::new(s.status_read_only_pack).size(11.5).color(cool_color(dark)));
                            } else {
                                ui.separator();
                                ui.label(egui::RichText::new("RW").size(11.0).monospace().color(HL_OK));
                            }
                        }
                    });
                });
                if open_drpc_cfg {
                    self.discord_client_id_draft = self.options.discord_client_id.clone();
                    self.discord_config_open = true;
                }
            });
        }

        // Left Pane: File Explorer Sidebar
        let mut open_recent_path: Option<PathBuf> = None;
        let mut pick_from_game_dir: Option<PathBuf> = None;
        let mut sidebar_actions: Vec<DirAction> = Vec::new();
        let mut sidebar_select: Option<String> = None;

        if !self.viewer_fullscreen && (!self.options.entry_tree_auto_collapse || self.tab().pack.is_some()) {
            let max_sidebar_w = safe_side_panel_max_width(ctx, 240.0, 0.42, 540.0);
            egui::SidePanel::left("entry_tree_pane")
                .resizable(true)
                .default_width(290.0)
                .min_width(220.0)
                .max_width(max_sidebar_w)
                .frame(sidebar_frame(ctx, &self.options))
                .show(ctx, |ui| {
                    let tab_id = self.tabs[self.active_tab].id;
                    let has_pack = self.tabs[self.active_tab].pack.is_some();
                    let ro = self.tabs[self.active_tab].is_read_only();
                    let tab = &mut self.tabs[self.active_tab];

                    let mut filter_btn_rect: Option<egui::Rect> = None;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(s.sidebar_library).strong().size(13.5).color(text_primary(dark)));
                        if has_pack {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let tip = if lang.resolve() == AppLanguage::Spanish {
                                    "Filtrar por formatos de archivo (múltiple)"
                                } else {
                                    "Filter by file formats (multi-select)"
                                };
                                let btn_r = hamburger_menu_icon_button(
                                    ui,
                                    dark,
                                    self.explorer_filter_menu_open || !tab.format_filter.is_all(),
                                    tip,
                                );
                                filter_btn_rect = Some(btn_r.rect);
                                if btn_r.clicked() {
                                    self.explorer_filter_menu_open = !self.explorer_filter_menu_open;
                                }
                            });
                        }
                    });
                    ui.add_space(4.0);

                    if has_pack {
                        // Always-pinned Explorer search bar
                        ui.horizontal(|ui| {
                            let clear_w = if tab.search_query.is_empty() { 0.0 } else { 26.0 };
                            let edit_w = (ui.available_width() - clear_w).max(90.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut tab.search_query)
                                    .desired_width(edit_w)
                                    .hint_text(s.explorer_search_hint),
                            );
                            if !tab.search_query.is_empty() && ui.small_button("X").on_hover_text(s.clear_btn).clicked() {
                                tab.search_query.clear();
                            }
                        });
                        ui.add_space(3.0);

                        // Multi-select Format Filter Window opened from the 3-bars button
                        if self.explorer_filter_menu_open {
                            if let Some(btn_r) = filter_btn_rect {
                                let popup_pos = egui::pos2((btn_r.right() - 210.0).max(8.0), btn_r.bottom() + 4.0);
                                let area_resp = egui::Area::new(ui.id().with("explorer_format_filter_popup"))
                                    .fixed_pos(popup_pos)
                                    .order(egui::Order::Foreground)
                                    .show(ctx, |ui| {
                                        egui::Frame::NONE
                                            .fill(if dark { HL_PANEL } else { LT_PANEL })
                                            .stroke(egui::Stroke::new(1.0_f32, border_color(dark)))
                                            .corner_radius(egui::CornerRadius::same(7))
                                            .inner_margin(egui::Margin::same(8))
                                            .show(ui, |ui| {
                                                ui.set_min_width(196.0);
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 4.0;
                                                    let all_lbl = s.dmx_show_all_btn;
                                                    let all_on = tab.format_filter.is_all();
                                                    let all_btn = egui::Button::new(
                                                        egui::RichText::new(all_lbl)
                                                            .size(12.0)
                                                            .strong()
                                                            .color(if all_on { accent_color(dark) } else { text_primary(dark) }),
                                                    )
                                                    .fill(if all_on {
                                                        if dark { HL_ACCENT_SOFT } else { egui::Color32::from_rgb(252, 237, 220) }
                                                    } else if dark {
                                                        HL_WELL
                                                    } else {
                                                        LT_WELL
                                                    })
                                                    .stroke(egui::Stroke::new(
                                                        1.0_f32,
                                                        if all_on { accent_color(dark) } else { border_color(dark) },
                                                    ))
                                                    .min_size(egui::vec2(190.0, 22.0));
                                                    if ui.add(all_btn).clicked() {
                                                        tab.format_filter.clear_all();
                                                    }

                                                    egui::Grid::new("explorer_fmt_grid")
                                                        .num_columns(2)
                                                        .spacing([4.0, 4.0])
                                                        .show(ui, |ui| {
                                                            for (i, &fmt) in ExplorerFormat::ALL_FORMATS.iter().enumerate() {
                                                                let on = tab.format_filter.contains(fmt);
                                                                let b = egui::Button::new(
                                                                    egui::RichText::new(fmt.label_for(lang))
                                                                        .size(11.5)
                                                                        .color(if on { accent_color(dark) } else { text_primary(dark) }),
                                                                )
                                                                .fill(if on {
                                                                    if dark { HL_ACCENT_SOFT } else { egui::Color32::from_rgb(252, 237, 220) }
                                                                } else if dark {
                                                                    HL_WELL
                                                                } else {
                                                                    LT_WELL
                                                                })
                                                                .stroke(egui::Stroke::new(
                                                                    1.0_f32,
                                                                    if on { accent_color(dark) } else { border_color(dark) },
                                                                ))
                                                                .min_size(egui::vec2(92.0, 22.0));
                                                                if ui.add(b).clicked() {
                                                                    tab.format_filter.toggle(fmt);
                                                                }
                                                                if i % 2 == 1 {
                                                                    ui.end_row();
                                                                }
                                                            }
                                                        });
                                                });
                                            });
                                    });
                                let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                let clicked_elsewhere = ui.input(|i| i.pointer.any_pressed())
                                    && ui
                                        .input(|i| i.pointer.interact_pos())
                                        .map(|p| !area_resp.response.rect.contains(p) && !btn_r.contains(p))
                                        .unwrap_or(false);
                                if esc || clicked_elsewhere {
                                    self.explorer_filter_menu_open = false;
                                }
                            }
                        }
                    } else {
                        self.explorer_filter_menu_open = false;
                    }
                    ui.separator();
                    ui.add_space(4.0);

                    if has_pack {
                        let (clicked, actions) = ui.push_id(tab_id, |ui| {
                            tab.tree.ui(
                                ui,
                                &tab.search_query,
                                &tab.format_filter,
                                self.options.entry_tree_hide_icons,
                                ro,
                                lang,
                                &self.icons,
                            )
                        }).inner;
                        if let Some(p) = clicked {
                            sidebar_select = Some(p);
                        }
                        if !actions.is_empty() {
                            sidebar_actions.extend(actions);
                        }
                    } else {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            if !self.options.open_recent.is_empty() {
                                ui.label(egui::RichText::new(s.welcome_recent_title).size(11.5).strong().color(text_secondary(dark)));
                                ui.add_space(4.0);
                                for p in self.options.open_recent.clone() {
                                    let name = Path::new(&p).file_name().and_then(|n| n.to_str()).unwrap_or(&p);
                                    let resp = draw_workbench_library_row(ui, name, &p, IconKind::Pack, &self.icons, dark);
                                    if resp.clicked() {
                                        open_recent_path = Some(PathBuf::from(p));
                                    }
                                }
                            }
                        });
                    }
                });
        }
        if let Some(p) = sidebar_select {
            self.tab_mut().select_path(ctx, &p, true);
        }
        if !sidebar_actions.is_empty() {
            self.handle_dir_actions(ctx, sidebar_actions);
        }

        // Right Main Stage (Hallmark Console / Studio Surface)
        let mut trigger_open_file = false;
        let mut trigger_neutral_vpk = false;
        let mut trigger_merge_vpk = false;
        let mut center_actions: Vec<DirAction> = Vec::new();
        let mut center_jump_entry: Option<String> = None;
        let mut pending_text_save: Option<(EntrySnapshot, Vec<u8>)> = None;
        let mut pending_vtf_save: Option<(EntrySnapshot, Vec<u8>, Option<String>)> = None;
        let prev_fullscreen = self.viewer_fullscreen;
        let central_frame = if self.viewer_fullscreen {
            egui::Frame::NONE.fill(if dark { HL_WELL } else { egui::Color32::from_rgb(220, 224, 232) })
        } else {
            panel_frame(ctx, &self.options)
        };

        egui::CentralPanel::default()
            .frame(central_frame)
            .show(ctx, |ui| {
                let ro = self.tabs[self.active_tab].is_read_only();
                let has_pack = self.tabs[self.active_tab].pack.is_some();
                let tab = &mut self.tabs[self.active_tab];

                let is_bsp_pack = tab.pack.as_ref().map(|p| p.kind() == PackFileKind::Bsp).unwrap_or(false);
                if has_pack && !self.viewer_fullscreen {
                    ui.horizontal(|ui| {
                        let cur_path = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                        let at_root = cur_path.is_empty();
                        let can_back = tab.nav_index > 0;
                        let can_next = tab.nav_index + 1 < tab.nav_history.len();
                        let back_tip = s.nav_back_tip;
                        let fwd_tip = s.nav_forward_tip;
                        if let Some(l_tex) = self.icons.ui_icon("left") {
                            let tint = nav_glyph_tint(dark, can_back);
                            let r = ui.add_enabled(
                                can_back,
                                egui::Button::image(
                                    egui::Image::new(egui::load::SizedTexture::new(l_tex.id(), egui::vec2(14.0, 14.0)))
                                        .tint(tint),
                                )
                                .min_size(egui::vec2(26.0, 22.0)),
                            ).on_hover_text(back_tip);
                            if r.clicked() && can_back {
                                tab.nav_back(ctx);
                            }
                        } else if nav_tool_button(ui, 26.0, can_back, dark, back_tip, draw_chevron_left).clicked() && can_back {
                            tab.nav_back(ctx);
                        }
                        if let Some(r_tex) = self.icons.ui_icon("right") {
                            let tint = nav_glyph_tint(dark, can_next);
                            let r = ui.add_enabled(
                                can_next,
                                egui::Button::image(
                                    egui::Image::new(egui::load::SizedTexture::new(r_tex.id(), egui::vec2(14.0, 14.0)))
                                        .tint(tint),
                                )
                                .min_size(egui::vec2(26.0, 22.0)),
                            ).on_hover_text(fwd_tip);
                            if r.clicked() && can_next {
                                tab.nav_next(ctx);
                            }
                        } else if nav_tool_button(ui, 26.0, can_next, dark, fwd_tip, draw_chevron_right).clicked() && can_next {
                            tab.nav_next(ctx);
                        }
                        if let Some(home_tex) = self.icons.ui_icon("home") {
                            let tint = nav_glyph_tint(dark, !at_root);
                            let resp = ui.add_enabled(
                                !at_root,
                                egui::Button::image_and_text(
                                    egui::Image::new(egui::load::SizedTexture::new(home_tex.id(), egui::vec2(13.0, 13.0)))
                                        .tint(tint),
                                    s.tree_root,
                                ),
                            );
                            if resp.clicked() && !at_root {
                                tab.select_path(ctx, "", true);
                            }
                        } else if ui.add_enabled(!at_root, ruled_button(s.tree_root, dark)).clicked() {
                            tab.select_path(ctx, "", true);
                        }
                        if is_bsp_pack {
                            let is_3d = tab.active_preview == ActivePreview::Bsp;
                            let bsp_btn_lbl = if is_3d {
                                s.view_pakfile_btn
                            } else {
                                s.view_3d_map_btn
                            };
                            if ui.add(segment_button(bsp_btn_lbl, is_3d, dark)).clicked() {
                                if is_3d {
                                    tab.select_path(ctx, "", false);
                                } else if let Some(ref pk) = tab.pack {
                                    if let Ok(bytes) = std::fs::read(pk.file_path()) {
                                        let name = pk.truncated_filename();
                                        tab.bsp_preview.load_bytes(&name, &bytes, Some(pk), tab.linked_assets.as_ref());
                                        tab.active_preview = ActivePreview::Bsp;
                                    }
                                }
                            }
                        }
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut tab.nav_path_input)
                                .hint_text(s.nav_path_hint)
                                .desired_width(f32::INFINITY),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let candidate = tab.nav_path_input.trim_matches('/').to_string();
                            if tab.tree.root.has_path(&candidate) {
                                tab.select_path(ctx, &candidate, true);
                            } else {
                                tab.nav_path_input = cur_path;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }

                match tab.active_preview {
                    ActivePreview::Empty => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            // Structured Workbench Header Card
                            well_frame(dark)
                                .inner_margin(egui::Margin::symmetric(16, 14))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if self.dialogs.logo_texture.is_some() || self.dialogs.logo_small_texture.is_some() {
                                            let (logo_rect, _) = ui.allocate_exact_size(egui::vec2(62.0, 62.0), egui::Sense::hover());
                                            crate::dialogs::paint_program_logo(
                                                ui.painter(),
                                                self.dialogs.logo_small_texture.as_ref(),
                                                self.dialogs.logo_texture.as_ref(),
                                                logo_rect,
                                                dark,
                                            );
                                            ui.add_space(12.0);
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(s.welcome_title)
                                                    .size(22.0)
                                                    .strong()
                                                    .color(text_primary(dark)),
                                            );
                                            ui.add_space(2.0);
                                            ui.label(
                                                egui::RichText::new(s.welcome_subtitle)
                                                    .size(12.5)
                                                    .strong()
                                                    .monospace()
                                                    .color(accent_color(dark)),
                                            );
                                            ui.add_space(3.0);
                                            ui.label(
                                                egui::RichText::new(s.welcome_desc)
                                                    .size(12.2)
                                                    .color(text_secondary(dark)),
                                            );
                                            ui.add_space(3.0);
                                            ui.label(
                                                egui::RichText::new(s.creator_line)
                                                    .size(12.0)
                                                    .color(cool_color(dark)),
                                            );
                                        });
                                    });
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if color_pill_btn(ui, true, s.link_discord, MenuColorIcon::Discord, false, &self.icons).clicked() {
                                            ctx.open_url(egui::OpenUrl::new_tab(URL_DISCORD));
                                        }
                                        if color_pill_btn(ui, true, s.link_kofi, MenuColorIcon::Kofi, false, &self.icons).clicked() {
                                            ctx.open_url(egui::OpenUrl::new_tab(URL_KOFI));
                                        }
                                        if color_pill_btn(ui, true, s.link_paypal, MenuColorIcon::PayPal, false, &self.icons).clicked() {
                                            ctx.open_url(egui::OpenUrl::new_tab(URL_PAYPAL));
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(s.welcome_formats_title)
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(text_muted(dark)),
                                            );
                                        });
                                    });
                                });

                            ui.add_space(12.0);
                            ui.columns(3, |cols| {
                                if draw_workbench_action_tile(&mut cols[0], s.welcome_open_btn, IconKind::Pack, None, &self.icons, dark).clicked() {
                                    trigger_open_file = true;
                                }
                                if draw_workbench_action_tile(&mut cols[1], s.welcome_create_vpk_btn, IconKind::Script, None, &self.icons, dark).clicked() {
                                    trigger_neutral_vpk = true;
                                }
                                if draw_workbench_action_tile(&mut cols[2], s.welcome_merge_vpk_btn, IconKind::Folder, Some("vpk_merge"), &self.icons, dark).clicked() {
                                    trigger_merge_vpk = true;
                                }
                            });

                            ui.add_space(14.0);
                            if !self.steam_games.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(s.welcome_steam_title).strong().size(13.5).color(text_primary(dark)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(s.steam_library_tag).size(10.5).monospace().color(cool_color(dark)));
                                    });
                                });
                                ui.add_space(8.0);
                                let use_two_cols = ui.available_width() > 600.0;
                                if use_two_cols {
                                    ui.columns(2, |cols| {
                                        for (i, g) in self.steam_games.iter().enumerate() {
                                            let col = i % 2;
                                            self.steam_art.ensure(ctx, g);
                                            let art = self.steam_art.get(g.app_id);
                                            match draw_steam_library_card(&mut cols[col], g, art, s.steam_workshop_btn, dark) {
                                                SteamCardAction::OpenGameDir => {
                                                    pick_from_game_dir = Some(g.install_dir.clone());
                                                }
                                                SteamCardAction::OpenWorkshopDir => {
                                                    if let Some(app_id) = g.app_id {
                                                        ctx.open_url(egui::OpenUrl::new_tab(format!(
                                                            "https://steamcommunity.com/app/{app_id}/workshop/"
                                                        )));
                                                    }
                                                }
                                                SteamCardAction::None => {}
                                            }
                                            cols[col].add_space(8.0);
                                        }
                                    });
                                } else {
                                    for g in &self.steam_games {
                                        self.steam_art.ensure(ctx, g);
                                        let art = self.steam_art.get(g.app_id);
                                        match draw_steam_library_card(ui, g, art, s.steam_workshop_btn, dark) {
                                            SteamCardAction::OpenGameDir => {
                                                pick_from_game_dir = Some(g.install_dir.clone());
                                            }
                                            SteamCardAction::OpenWorkshopDir => {
                                                if let Some(app_id) = g.app_id {
                                                    ctx.open_url(egui::OpenUrl::new_tab(format!(
                                                        "https://steamcommunity.com/app/{app_id}/workshop/"
                                                    )));
                                                }
                                            }
                                            SteamCardAction::None => {}
                                        }
                                        ui.add_space(8.0);
                                    }
                                }
                            }
                        });
                    }
                    ActivePreview::Info => {
                        ui.centered_and_justified(|ui| {
                            ui.label(&tab.info_text);
                        });
                    }
                    ActivePreview::Dir => {
                        let prev_view = self.options.dir_view_mode;
                        let actions = tab.dir_preview.ui(
                            ui,
                            &mut tab.search_query,
                            &tab.format_filter,
                            &mut self.options.dir_view_mode,
                            ro,
                            lang,
                            &self.icons,
                        );
                        if self.options.dir_view_mode != prev_view {
                            self.options.save();
                        }
                        if !actions.is_empty() {
                            center_actions.extend(actions);
                        }
                    }
                    ActivePreview::Text => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.text_preview.ui(ui, lang, &self.icons, &entry_p);
                        if let Some(new_text) = tab.text_preview.take_save() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            if let Some(ref pack) = tab.pack {
                                let snap = Self::snapshot_entry(pack, &cur);
                                pending_text_save = Some((snap, new_text.into_bytes()));
                            }
                        }
                        if tab.text_preview.take_reload() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            tab.select_path(ctx, &cur, false);
                        }
                    }
                    ActivePreview::Res => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.res_preview.ui(
                            ui,
                            tab.pack.as_ref(),
                            tab.linked_assets.as_ref(),
                            lang,
                            &mut self.viewer_fullscreen,
                            &self.icons,
                            &entry_p,
                        );
                        if let Some(new_res_bytes) = tab.res_preview.take_save() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            if let Some(ref pack) = tab.pack {
                                let snap = Self::snapshot_entry(pack, &cur);
                                pending_vtf_save = Some((snap, new_res_bytes, None));
                            }
                        }
                        if let Some(jump_path) = tab.res_preview.take_jump_to_entry() {
                            center_jump_entry = Some(jump_path);
                        }
                    }
                    ActivePreview::Texture => {
                        tab.texture_preview.ui(
                            ui,
                            lang,
                            ro,
                            &mut self.options.camera_speed,
                            &mut self.viewer_fullscreen,
                            &self.icons,
                        );
                        if let Some((old_img_path, new_vtf_bytes)) = tab.texture_preview.take_convert_vtf() {
                            let new_vtf_path = match old_img_path.rsplit_once('.') {
                                Some((stem, _)) => format!("{stem}.vtf"),
                                None => format!("{old_img_path}.vtf"),
                            };
                            if let Some(ref mut pack) = tab.pack {
                                if !old_img_path.eq_ignore_ascii_case(&new_vtf_path) {
                                    let _ = pack.remove_entry(&old_img_path);
                                }
                                let _ = pack.add_entry_bytes(&new_vtf_path, new_vtf_bytes, EntryOptions::default());
                                tab.saved_texture_drafts.remove(&old_img_path.to_ascii_lowercase());
                                tab.draft_vtf_bytes.remove(&old_img_path.to_ascii_lowercase());
                                tab.undo_stack.clear();
                                tab.modified = true;
                                tab.tree.rebuild(pack);
                                tab.status_text = format!("{} ({})", pack.status_summary(), s.status_modified);
                                tab.select_path(ctx, &new_vtf_path, true);
                            }
                        }
                        if let Some(new_vtf_bytes) = tab.texture_preview.take_save_vtf() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            if let Some(ref pack) = tab.pack {
                                let snap = Self::snapshot_entry(pack, &cur);
                                pending_vtf_save = Some((snap, new_vtf_bytes, None));
                            }
                        }
                        if let Some((vmt_path, vmt_bytes)) = tab.texture_preview.take_create_entry() {
                            if let Some(ref mut pack) = tab.pack {
                                let prev_mod = tab.modified;
                                let snap = Self::snapshot_entry(pack, &vmt_path);
                                if pack
                                    .add_entry_bytes(&vmt_path, vmt_bytes, EntryOptions::default())
                                    .is_ok()
                                {
                                    tab.modified = true;
                                    tab.tree.rebuild(pack);
                                    tab.status_text = format!("{} ({})", pack.status_summary(), s.status_modified);
                                    self.push_undo(PackUndoStep {
                                        prev_modified: prev_mod,
                                        entries: vec![snap],
                                        vpk_version: None,
                                        chunk_size: None,
                                    });
                                }
                            }
                        }
                    }
                    ActivePreview::Image => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.image_preview.ui(ui, lang, ro, &self.icons, &entry_p);
                        if let Some((old_img_path, new_vtf_bytes)) = tab.image_preview.take_convert_vtf() {
                            let new_vtf_path = match old_img_path.rsplit_once('.') {
                                Some((stem, _)) => format!("{stem}.vtf"),
                                None => format!("{old_img_path}.vtf"),
                            };
                            if let Some(ref mut pack) = tab.pack {
                                if !old_img_path.eq_ignore_ascii_case(&new_vtf_path) {
                                    let _ = pack.remove_entry(&old_img_path);
                                }
                                let _ = pack.add_entry_bytes(&new_vtf_path, new_vtf_bytes, EntryOptions::default());
                                tab.saved_texture_drafts.remove(&old_img_path.to_ascii_lowercase());
                                tab.draft_vtf_bytes.remove(&old_img_path.to_ascii_lowercase());
                                tab.undo_stack.clear();
                                tab.modified = true;
                                tab.tree.rebuild(pack);
                                tab.status_text = format!("{} ({})", pack.status_summary(), s.status_modified);
                                tab.select_path(ctx, &new_vtf_path, true);
                            }
                        }
                    }
                    ActivePreview::Mdl => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.mdl_preview.ui(
                            ui,
                            frame,
                            tab.pack.as_ref(),
                            tab.linked_assets.as_ref(),
                            lang,
                            &mut self.options.camera_speed,
                            &mut self.viewer_fullscreen,
                            &self.icons,
                            &entry_p,
                        );
                        if let Some(vmt_path) = tab.mdl_preview.take_jump_to_entry() {
                            center_jump_entry = Some(vmt_path);
                        }
                    }
                    ActivePreview::Bsp => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.bsp_preview.ui(
                            ui,
                            frame,
                            tab.pack.as_ref(),
                            tab.linked_assets.as_ref(),
                            lang,
                            &mut self.options.camera_speed,
                            &mut self.viewer_fullscreen,
                            &self.icons,
                            &entry_p,
                        );
                    }
                    ActivePreview::Hex => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.hex_preview.ui(ui, lang, &self.icons, &entry_p);
                    }
                    ActivePreview::Dll => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.dll_preview.ui(ui, lang, &self.icons, &entry_p);
                        if let Some(patched_bytes) = tab.dll_preview.take_save() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            if let Some(ref pack) = tab.pack {
                                let snap = Self::snapshot_entry(pack, &cur);
                                pending_text_save = Some((snap, patched_bytes));
                            }
                        }
                    }
                    ActivePreview::Audio => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.audio_preview.ui(ui, lang, &self.icons, &entry_p);
                    }
                    ActivePreview::Video => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.video_preview.ui(ui, lang, &self.icons, &entry_p);
                    }
                    ActivePreview::Dmx => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.dmx_preview.ui(ui, lang, &self.icons, &entry_p);
                    }
                    ActivePreview::Pcf => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.pcf_preview.ui(
                            ui,
                            lang,
                            &self.icons,
                            tab.pack.as_ref(),
                            tab.linked_assets.as_ref(),
                            &entry_p,
                        );
                        if let Some(pcf_bytes) = tab.pcf_preview.take_save() {
                            let cur = tab.nav_history.get(tab.nav_index).cloned().unwrap_or_default();
                            if let Some(ref pack) = tab.pack {
                                let snap = Self::snapshot_entry(pack, &cur);
                                pending_text_save = Some((snap, pcf_bytes));
                            }
                        }
                    }
                    ActivePreview::VCrypt => {
                        let entry_p = tab.current_entry_path.clone();
                        tab.vcrypt_preview.ui(ui, lang, &self.icons, &entry_p);
                    }
                }
            });

        // Isolate per-tab 3D dance music so background VPK tabs never keep playing over the active tab
        let cur_tab = self.active_tab;
        for (ti, t) in self.tabs.iter_mut().enumerate() {
            let mdl_visible = ti == cur_tab && t.active_preview == ActivePreview::Mdl;
            t.mdl_preview.sync_tab_active(mdl_visible);
        }

        if !prev_fullscreen && self.viewer_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }

        // Sync Discord Rich Presence plugin
        {
            let d_locale = self.options.discord_locale;
            let details_base = format_discord_details(d_locale, lang).to_string();
            let idle_state = format_discord_idle_state(d_locale, lang).to_string();
            let effective_enabled = self.options.discord_rpc_enabled
                && self.options.discord_privacy != DiscordPrivacyMode::Hidden;

            let (active_vpk_name, active_file_name) = if let Some(ref pack) = self.tabs[self.active_tab].pack {
                let t = &self.tabs[self.active_tab];
                let addon_title = t.dir_preview.active_addon_title().map(|s| s.to_string());
                let cur_entry = t.current_entry_path.trim();
                let vpk_label = addon_title.unwrap_or_else(|| pack.truncated_filename());
                let fname_opt = if t.active_preview != ActivePreview::Dir && !cur_entry.is_empty() {
                    Some(cur_entry.rsplit('/').next().unwrap_or(cur_entry).to_string())
                } else {
                    None
                };
                (Some(vpk_label), fname_opt)
            } else {
                (None, None)
            };

            let (details_str, state_str) = if let Some(ref vpk_label) = active_vpk_name {
                let state = match self.options.discord_privacy {
                    DiscordPrivacyMode::VpkAndFile => match active_file_name.as_deref() {
                        Some(fname) => format!("{vpk_label} · {fname}"),
                        None => vpk_label.clone(),
                    },
                    DiscordPrivacyMode::FileOnly => active_file_name.clone().unwrap_or_else(|| idle_state.clone()),
                    DiscordPrivacyMode::VpkOnly => vpk_label.clone(),
                    DiscordPrivacyMode::Hidden => String::new(),
                };
                (details_base, state)
            } else {
                (details_base, idle_state)
            };
            let desired = (
                effective_enabled,
                self.options.discord_client_id.clone(),
                details_str,
                state_str,
            );
            if desired != self.last_discord_presence {
                self.discord_rpc
                    .update(desired.0, &desired.1, &desired.2, &desired.3);
                self.last_discord_presence = desired;
            }
        }

        if self.discord_config_open {
            let es = lang.resolve() == AppLanguage::Spanish;
            let (status_txt, status_col) = match self.discord_rpc.status() {
                DiscordRpcStatus::Connected => (
                    if es { "Conectado a Discord Rich Presence".into() } else { "Connected to Discord Rich Presence".into() },
                    HL_OK,
                ),
                DiscordRpcStatus::InvalidClientId(ref err) => (
                    if es { format!("Rechazado por Discord ({err})") } else { format!("Rejected by Discord ({err})") },
                    egui::Color32::from_rgb(241, 94, 108),
                ),
                DiscordRpcStatus::WaitingForDiscord => (
                    if es { "Esperando cliente de Discord abierto...".into() } else { "Waiting for Discord client...".into() },
                    cool_color(dark),
                ),
                DiscordRpcStatus::Disabled => (
                    if es { "Desactivado".into() } else { "Disabled".into() },
                    text_muted(dark),
                ),
            };
            let mut open = self.discord_config_open;
            egui::Window::new(if es { "Plugin Discord Rich Presence (TSedit)" } else { "Discord Rich Presence Plugin" })
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label(
                        egui::RichText::new(format!("{}: {status_txt}", if es { "Estado" } else { "Status" }))
                            .strong()
                            .color(status_col),
                    );
                    ui.add_space(6.0);
                    ui.label(if es {
                        "Para que Discord muestre \"Jugando a TSedit\" junto a \"Analizando o editando archivo\", crea una App llamada TSedit en el portal de Discord y pega aquí su Application ID:"
                    } else {
                        "Create a Discord Developer application named TSedit and paste its Application ID below:"
                    });
                    ui.hyperlink_to(
                        if es { "Abrir Discord Developer Portal" } else { "Open Discord Developer Portal" },
                        "https://discord.com/developers/applications",
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.discord_client_id_draft)
                            .desired_width(320.0),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(if es { "Guardar y reconectar" } else { "Save & Reconnect" }).clicked() {
                            let clean = self.discord_client_id_draft.trim().to_string();
                            if !clean.is_empty() {
                                self.options.discord_client_id = clean;
                                self.options.discord_rpc_enabled = true;
                                self.options.save();
                                self.discord_rpc.update(
                                    self.options.discord_rpc_enabled,
                                    &self.options.discord_client_id,
                                    &self.last_discord_presence.2,
                                    &self.last_discord_presence.3,
                                );
                            }
                            self.discord_config_open = false;
                        }
                        if ui.button(if es { "Restablecer" } else { "Reset" }).clicked() {
                            self.discord_client_id_draft = crate::discord_rpc::DEFAULT_DISCORD_APP_ID.to_string();
                            self.options.discord_client_id = self.discord_client_id_draft.clone();
                            self.options.save();
                        }
                    });
                });
            if !open {
                self.discord_config_open = false;
            }
        }
        if (self.options.camera_speed - self.prev_camera_speed).abs() > 1e-4 {
            self.prev_camera_speed = self.options.camera_speed;
            self.options.save();
        }

        if !center_actions.is_empty() {
            self.handle_dir_actions(ctx, center_actions);
        }
        if let Some((snap, data)) = pending_text_save {
            let prev_mod = self.tab().modified;
            let cur = snap.path.clone();
            let tab = self.tab_mut();
            if let Some(ref mut pack) = tab.pack {
                let opts = pack.find_entry(&cur).map(|e| e.options.clone()).unwrap_or_default();
                let _ = pack.add_entry_bytes(&cur, data, opts);
                tab.modified = true;
                self.push_undo(PackUndoStep {
                    prev_modified: prev_mod,
                    entries: vec![snap],
                    vpk_version: None,
                    chunk_size: None,
                });
            }
        }
        if let Some((snap, data, _)) = pending_vtf_save {
            let cur = snap.path.clone();
            let mut err_msg: Option<String> = None;
            let tab = self.tab_mut();
            if let Some(ref mut pack) = tab.pack {
                let opts = pack.find_entry(&cur).map(|e| e.options.clone()).unwrap_or_default();
                match pack.add_entry_bytes(&cur, data, opts) {
                    Ok(_) => {
                        tab.draft_vtf_bytes.remove(&cur.to_ascii_lowercase());
                        tab.modified = true;
                        tab.status_text = format!("{} ({})", pack.status_summary(), s.status_modified);
                    }
                    Err(e) => err_msg = Some(e.to_string()),
                }
            }
            // Do NOT push onto undo_stack: once "Aplicar" is pressed, Ctrl+Z cannot revert committed texture edits
            if let Some(msg) = err_msg {
                self.dialogs.info_message = Some((s.dlg_error_title.into(), msg));
            }
        }
        if let Some(vmt_path) = center_jump_entry {
            self.tab_mut().select_path(ctx, &vmt_path, true);
        }

        if trigger_open_file {
            self.open_file_dialog(ctx);
        }
        if trigger_neutral_vpk {
            self.open_neutral_vpk_tab(ctx);
        }
        if trigger_merge_vpk {
            self.merge_vpk_files_flow(ctx);
        }
        if let Some(p) = open_recent_path {
            self.load_path(ctx, &p, None);
        }
        if let Some(dir) = pick_from_game_dir {
            let exts: Vec<&str> = openable_extensions()
                .iter()
                .map(|e| e.trim_start_matches('.'))
                .collect();
            if let Some(files) = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter("Supported Files", &exts)
                .pick_files()
            {
                for f in files {
                    self.load_path(ctx, &f, None);
                }
            }
        }

        // VCrypt ICE dialog
        {
            let prev_mod = self.tab().modified;
            let mut snaps = Vec::new();
            {
                let tab = &mut self.tabs[self.active_tab];
                let pack_ref = tab.pack.as_ref();
                let vcrypt_act = tab.vcrypt_preview.show_dialog(ctx, lang, &|p| {
                    pack_ref.and_then(|pk| pk.read_entry(p).ok())
                });
                if let Some(VCryptAction::RenameAndWrite {
                    old_path,
                    new_path,
                    data,
                }) = vcrypt_act
                {
                    if let Some(ref mut pack) = tab.pack {
                        snaps.push(Self::snapshot_entry(pack, &old_path));
                        if new_path != old_path {
                            snaps.push(Self::snapshot_entry(pack, &new_path));
                        }
                        let _ = pack.remove_entry(&old_path);
                        let _ = pack.add_entry_bytes(&new_path, data, EntryOptions::default());
                        tab.modified = true;
                        tab.tree.rebuild(pack);
                        let cur = tab.dir_preview.current_path.clone();
                        tab.select_path(ctx, &cur, false);
                    }
                }
            }
                if !snaps.is_empty() {
                self.push_undo(PackUndoStep {
                    prev_modified: prev_mod,
                    entries: snaps,
                    vpk_version: None,
                    chunk_size: None,
                });
            }
        }

        // OpenUI / Android-style Async VPK Loading Screen Overlay
        if let Some(ref loader) = self.pending_pack_load {
            let s = tr(lang);
            let elapsed = loader.started.elapsed().as_secs_f32();
            let (base_p, stage) = loader
                .progress
                .lock()
                .map(|g| (g.0, g.1.clone()))
                .unwrap_or((0.2, String::new()));
            let prog_val = (base_p + (1.0 - base_p) * (elapsed * 0.18).min(0.82)).clamp(0.08, 0.96);

            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("vpk_async_loading_overlay"))
                .fixed_pos(screen.min)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let painter = ui.painter_at(screen);
                    painter.rect_filled(
                        screen,
                        egui::CornerRadius::ZERO,
                        egui::Color32::from_rgba_unmultiplied(12, 14, 18, 185),
                    );
                    let card_w = 430.0_f32.min(screen.width() - 40.0);
                    let card_r = egui::Rect::from_center_size(screen.center(), egui::vec2(card_w, 168.0));
                    painter.rect_filled(card_r, egui::CornerRadius::same(16), if dark { HL_PANEL } else { LT_PANEL });
                    painter.rect_stroke(
                        card_r,
                        egui::CornerRadius::same(16),
                        egui::Stroke::new(1.0_f32, accent_color(dark)),
                        egui::StrokeKind::Inside,
                    );

                    // Animated Material arc spinner
                    let spin_c = egui::pos2(card_r.center().x, card_r.top() + 34.0);
                    let spin_r = 15.0_f32;
                    painter.circle_stroke(
                        spin_c,
                        spin_r,
                        egui::Stroke::new(2.5_f32, border_color(dark)),
                    );
                    let a0 = elapsed * 4.5;
                    let segs = 16usize;
                    let arc_pts: Vec<egui::Pos2> = (0..=segs)
                        .map(|k| {
                            let a = a0 + (k as f32 / segs as f32) * std::f32::consts::PI * 1.25;
                            egui::pos2(spin_c.x + a.cos() * spin_r, spin_c.y + a.sin() * spin_r)
                        })
                        .collect();
                    painter.add(egui::Shape::line(
                        arc_pts,
                        egui::Stroke::new(3.0_f32, accent_color(dark)),
                    ));

                    painter.text(
                        egui::pos2(card_r.center().x, card_r.top() + 68.0),
                        egui::Align2::CENTER_CENTER,
                        s.loading_vpk_title,
                        egui::FontId::proportional(14.5),
                        text_primary(dark),
                    );
                    painter.text(
                        egui::pos2(card_r.center().x, card_r.top() + 92.0),
                        egui::Align2::CENTER_CENTER,
                        &loader.file_name,
                        egui::FontId::monospace(12.0),
                        cool_color(dark),
                    );
                    painter.text(
                        egui::pos2(card_r.center().x, card_r.top() + 114.0),
                        egui::Align2::CENTER_CENTER,
                        format!("{stage}  ({elapsed:.1}s)"),
                        egui::FontId::proportional(11.5),
                        text_secondary(dark),
                    );

                    // Rounded thin Material linear progress bar
                    let bar_r = egui::Rect::from_min_max(
                        egui::pos2(card_r.left() + 24.0, card_r.bottom() - 28.0),
                        egui::pos2(card_r.right() - 24.0, card_r.bottom() - 21.0),
                    );
                    painter.rect_filled(bar_r, egui::CornerRadius::same(4), if dark { HL_WELL } else { LT_WELL });
                    let fill_r = egui::Rect::from_min_size(bar_r.min, egui::vec2((bar_r.width() * prog_val).max(12.0), bar_r.height()));
                    painter.rect_filled(fill_r, egui::CornerRadius::same(4), accent_color(dark));
                });
            ctx.request_repaint();
        }

        // General dialogs
        match render_dialogs(ctx, &mut self.dialogs, &mut self.options) {
            DialogOutcome::None => {}
            DialogOutcome::CreatePack(opts) => self.create_pack_from_dialog(ctx, opts),
            DialogOutcome::ApplyPackProps(opts) => {
                let prev_mod = self.tab().modified;
                let mut prev_ver = None;
                let mut prev_cs = None;
                let tab = self.tab_mut();
                if let Some(ref mut pack) = tab.pack {
                    prev_ver = pack.vpk_version();
                    prev_cs = pack.chunk_size();
                    let _ = pack.set_vpk_version(opts.vpk_version);
                    pack.set_chunk_size(opts.vpk_chunk_size_mb.saturating_mul(1024 * 1024));
                    tab.modified = true;
                    tab.status_text = format!("Loaded {}", pack.status_summary());
                }
                if prev_ver.is_some() || prev_cs.is_some() {
                    self.push_undo(PackUndoStep {
                        prev_modified: prev_mod,
                        entries: Vec::new(),
                        vpk_version: prev_ver,
                        chunk_size: prev_cs,
                    });
                }
            }
            DialogOutcome::ConfirmEntry(dlg) => {
                let prev_mod = self.tab().modified;
                let mut snaps = Vec::new();
                let tab = self.tab_mut();
                if let Some(ref mut pack) = tab.pack {
                    if dlg.editing {
                        snaps.push(Self::snapshot_entry(pack, &dlg.old_path));
                        if dlg.path != dlg.old_path {
                            snaps.push(Self::snapshot_entry(pack, &dlg.path));
                        }
                        if let Ok(bytes) = pack.read_entry(&dlg.old_path) {
                            let _ = pack.remove_entry(&dlg.old_path);
                            let _ = pack.add_entry_bytes(&dlg.path, bytes, dlg.options);
                        }
                    } else if let Some(ref dir) = dlg.local_source_dir {
                        let before_keys: std::collections::HashSet<String> =
                            pack.entries().keys().cloned().collect();
                        let _ = pack.add_directory(&dlg.path, dir, |_| dlg.options.clone());
                        for k in pack.entries().keys() {
                            if !before_keys.contains(k) {
                                snaps.push(EntrySnapshot {
                                    path: k.clone(),
                                    data: None,
                                });
                            }
                        }
                    }
                    tab.modified = true;
                    tab.tree.rebuild(pack);
                    let cur = tab.dir_preview.current_path.clone();
                    tab.select_path(ctx, &cur, false);
                }
                if !snaps.is_empty() {
                    self.push_undo(PackUndoStep {
                        prev_modified: prev_mod,
                        entries: snaps,
                        vpk_version: None,
                        chunk_size: None,
                    });
                }
            }
            DialogOutcome::ConfirmRename(dlg) => {
                let prev_mod = self.tab().modified;
                let mut snaps = Vec::new();
                let tab = self.tab_mut();
                if let Some(ref mut pack) = tab.pack {
                    if dlg.is_dir {
                        let prefix = format!("{}/", dlg.old_path);
                        let targets: Vec<String> = pack
                            .entries()
                            .keys()
                            .filter(|k| k.starts_with(&prefix))
                            .cloned()
                            .collect();
                        for old_p in targets {
                            let suffix = &old_p[dlg.old_path.len()..];
                            let new_p = format!("{}{}", dlg.new_path, suffix);
                            snaps.push(Self::snapshot_entry(pack, &old_p));
                            if new_p != old_p {
                                snaps.push(Self::snapshot_entry(pack, &new_p));
                            }
                            let _ = pack.rename_entry(&old_p, &new_p);
                        }
                        let new_vdirs: std::collections::BTreeSet<String> = tab
                            .tree
                            .virtual_dirs
                            .iter()
                            .map(|v| {
                                if v == &dlg.old_path {
                                    dlg.new_path.clone()
                                } else if let Some(suf) = v.strip_prefix(&prefix) {
                                    format!("{}/{suf}", dlg.new_path)
                                } else {
                                    v.clone()
                                }
                            })
                            .collect();
                        tab.tree.virtual_dirs = new_vdirs;
                    } else {
                        snaps.push(Self::snapshot_entry(pack, &dlg.old_path));
                        if dlg.new_path != dlg.old_path {
                            snaps.push(Self::snapshot_entry(pack, &dlg.new_path));
                        }
                        let _ = pack.rename_entry(&dlg.old_path, &dlg.new_path);
                    }
                    tab.modified = true;
                    tab.tree.rebuild(pack);
                    let cur = tab.dir_preview.current_path.clone();
                    tab.select_path(ctx, &cur, false);
                }
                if !snaps.is_empty() {
                    self.push_undo(PackUndoStep {
                        prev_modified: prev_mod,
                        entries: snaps,
                        vpk_version: None,
                        chunk_size: None,
                    });
                }
            }
            DialogOutcome::ConfirmCreateFolder { parent_dir, folder_name } => {
                let norm_name: String = folder_name
                    .split(|c| c == '/' || c == '\\')
                    .map(|p| p.trim())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
                    .join("/");
                if !norm_name.is_empty() {
                    let full_dir = if parent_dir.is_empty() {
                        norm_name
                    } else {
                        format!("{}/{norm_name}", parent_dir.trim_matches('/'))
                    };
                    let tab = self.tab_mut();
                    tab.tree.virtual_dirs.insert(full_dir.clone());
                    if let Some(ref pack) = tab.pack {
                        tab.tree.rebuild(pack);
                        tab.select_path(ctx, &full_dir, true);
                    }
                }
            }
            DialogOutcome::ConfirmDeleteActiveVpk => {
                let idx = self.active_tab;
                let delete_target = self.tabs.get(idx).and_then(|t| {
                    t.pack.as_ref().and_then(|p| {
                        if !p.is_unsaved_neutral() && p.file_path().exists() {
                            Some(p.file_path().to_path_buf())
                        } else {
                            None
                        }
                    })
                });
                // Close tab first so any open OS file handle/memmap to the .vpk is released before deleting.
                self.force_close_tab(idx);
                if let Some(disk_path) = delete_target {
                    let chunks = find_vpk_sibling_chunks(&disk_path);
                    let mut failed: Vec<String> = Vec::new();
                    if let Err(e) = std::fs::remove_file(&disk_path) {
                        failed.push(format!("{}: {e}", disk_path.display()));
                    } else {
                        for chunk in chunks {
                            if let Err(e) = std::fs::remove_file(&chunk) {
                                failed.push(format!("{}: {e}", chunk.display()));
                            }
                        }
                        let norm = disk_path.to_string_lossy().replace('\\', "/");
                        self.options.open_recent.retain(|r| r != &norm);
                        self.options.save();
                    }
                    if failed.is_empty() {
                        let es = self.options.language.resolve() == AppLanguage::Spanish;
                        self.tab_mut().status_text = if es {
                            format!("Eliminado: {}", disk_path.display())
                        } else {
                            format!("Deleted: {}", disk_path.display())
                        };
                    } else {
                        let es = self.options.language.resolve() == AppLanguage::Spanish;
                        self.dialogs.info_message = Some((
                            if es { "Error al eliminar archivo" } else { "Failed to Delete File" }.into(),
                            failed.join("\n"),
                        ));
                    }
                }
            }
            DialogOutcome::OpenGcfWithKey(p, key_hex) => {
                let bytes: Vec<u8> = (0..key_hex.len() / 2)
                    .filter_map(|i| u8::from_str_radix(&key_hex[i * 2..i * 2 + 2], 16).ok())
                    .collect();
                self.load_path(ctx, &p, Some(&bytes));
            }
            DialogOutcome::ConfirmDelete(paths, is_dir) => {
                self.delete_entries(ctx, &paths, is_dir);
            }
            DialogOutcome::ConfirmSaveVpk(close_idx) => {
                if let Some(idx) = close_idx {
                    if idx < self.tabs.len() {
                        self.active_tab = idx;
                    }
                }
                self.save_pack(false);
                if let Some(idx) = close_idx {
                    if idx < self.tabs.len() && !self.tabs[idx].has_unsaved_changes() {
                        self.force_close_tab(idx);
                    }
                }
                if self.pending_quit_after_close {
                    if let Some(next_dirty) = self.tabs.iter().position(|t| t.has_unsaved_changes()) {
                        self.switch_tab(next_dirty);
                        self.close_tab(next_dirty);
                    } else {
                        self.pending_quit_after_close = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            DialogOutcome::DiscardAndCloseTab(idx) => {
                self.force_close_tab(idx);
                if self.pending_quit_after_close {
                    if let Some(next_dirty) = self.tabs.iter().position(|t| t.has_unsaved_changes()) {
                        self.switch_tab(next_dirty);
                        self.close_tab(next_dirty);
                    } else {
                        self.pending_quit_after_close = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            DialogOutcome::ConfirmCloseAllTabs => {
                for t in &mut self.tabs {
                    t.close_pack();
                }
                let nid = self.next_tab_id;
                self.next_tab_id += 1;
                self.tabs = vec![WorkspaceTab::new(nid)];
                self.active_tab = 0;
                self.dragging_tab = None;
                self.tab_anim_x.clear();
                self.tabs_scroll_x = 0.0;
                self.pending_open_queue.clear();
                self.viewer_fullscreen = false;
            }
            DialogOutcome::CheckForUpdates => {
                self.updater.start_check(ctx);
            }
            DialogOutcome::ExtractMdlDirect(dlg) => {
                let es = self.options.language == AppLanguage::Spanish;
                let fname = Path::new(&dlg.mdl_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("model.mdl")
                    .to_string();
                let stem_name = fname
                    .rsplit_once('.')
                    .map(|(b, _)| b)
                    .unwrap_or(&fname)
                    .to_string();
                if !dlg.direct_include_companions {
                    if let Some(dest) = rfd::FileDialog::new().set_file_name(&fname).save_file() {
                        match std::fs::write(&dest, &dlg.mdl_bytes) {
                            Ok(()) => {
                                self.dialogs.info_message = Some((
                                    if es { "Extracción completada" } else { "Extraction Complete" }.into(),
                                    format!("{}", dest.display()),
                                ));
                            }
                            Err(e) => {
                                self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                            }
                        }
                    } else {
                        self.dialogs.mdl_extract_dialog = Some(*dlg);
                    }
                } else if let Some(dest_dir) = rfd::FileDialog::new().pick_folder() {
                    let mut count = 0usize;
                    let mut write_bin = |ext: &str, data: &[u8]| {
                        let p = dest_dir.join(format!("{stem_name}{ext}"));
                        if std::fs::write(p, data).is_ok() {
                            count += 1;
                        }
                    };
                    write_bin(".mdl", &dlg.mdl_bytes);
                    if let Some(ref b) = dlg.vvd_bytes {
                        write_bin(".vvd", b);
                    }
                    if let Some(ref b) = dlg.vtx_bytes {
                        write_bin(&dlg.vtx_ext, b);
                    }
                    if let Some(ref b) = dlg.phy_bytes {
                        write_bin(".phy", b);
                    }
                    if let Some(ref b) = dlg.ani_bytes {
                        write_bin(".ani", b);
                    }
                    self.dialogs.info_message = Some((
                        if es { "Extracción directa completada" } else { "Direct Extraction Complete" }.into(),
                        if es {
                            format!("Se extrajeron {count} archivos binarios en:\n{}", dest_dir.display())
                        } else {
                            format!("Extracted {count} binary files into:\n{}", dest_dir.display())
                        },
                    ));
                } else {
                    self.dialogs.mdl_extract_dialog = Some(*dlg);
                }
            }
            DialogOutcome::ExtractMdlEditable(dlg) => {
                let es = self.options.language == AppLanguage::Spanish;
                if let Some(dest_dir) = rfd::FileDialog::new().pick_folder() {
                    match vpkedit_core::mdl_decompile::decompile_mdl_to_files(
                        &dlg.mdl_path,
                        &dlg.mdl_bytes,
                        dlg.vvd_bytes.as_deref(),
                        dlg.vtx_bytes.as_deref(),
                        dlg.phy_bytes.as_deref(),
                        dlg.ani_bytes.as_deref(),
                        &dlg.decompile_opts,
                    ) {
                        Ok(files) => {
                            let mut written = 0usize;
                            for f in &files {
                                let out_path = dest_dir.join(f.rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
                                if let Some(parent) = out_path.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                if std::fs::write(&out_path, &f.contents).is_ok() {
                                    written += 1;
                                }
                            }
                            self.dialogs.info_message = Some((
                                if es { "Decompilación MDL completada" } else { "MDL Decompile Complete" }.into(),
                                if es {
                                    format!(
                                        "Se extrajeron {written} archivos editables (.qc / .smd / físicas / anims / .vta / .vrd) en:\n{}",
                                        dest_dir.display()
                                    )
                                } else {
                                    format!(
                                        "Extracted {written} editable files (.qc / .smd / physics / anims / .vta / .vrd) into:\n{}",
                                        dest_dir.display()
                                    )
                                },
                            ));
                        }
                        Err(e) => {
                            self.dialogs.info_message = Some(("Error".into(), e.to_string()));
                        }
                    }
                } else {
                    self.dialogs.mdl_extract_dialog = Some(*dlg);
                }
            }
        }
        if self.updater.show_dialog {
            let mut open = self.updater.show_dialog;
            let mut recheck = false;
            egui::Window::new(s.upd_title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_size([410.0, 180.0])
                .show(ctx, |ui| {
                    ui.set_min_width(380.0);
                    match &self.updater.state {
                        UpdateCheckState::Idle | UpdateCheckState::Checking => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new(s.upd_checking).color(text_primary(dark)));
                            });
                            ctx.request_repaint();
                        }
                        UpdateCheckState::UpToDate { current, latest_tag } => {
                            ui.label(
                                egui::RichText::new(format!("{}: {current} ({latest_tag})", s.upd_uptodate))
                                    .strong()
                                    .color(HL_OK),
                            );
                        }
                        UpdateCheckState::UpdateAvailable {
                            latest_tag,
                            html_url,
                            notes,
                        } => {
                            ui.label(
                                egui::RichText::new(format!("{}: {latest_tag} (actual: v{CURRENT_VERSION_STR})", s.upd_available))
                                    .strong()
                                    .color(accent_color(dark)),
                            );
                            if !notes.is_empty() {
                                ui.add_space(4.0);
                                egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                                    ui.label(egui::RichText::new(notes).size(11.5).color(text_secondary(dark)));
                                });
                            }
                            ui.add_space(6.0);
                            if ui.add(crate::theme::accent_button(s.upd_download_btn)).clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(html_url));
                            }
                        }
                        UpdateCheckState::Error(err) => {
                            ui.label(
                                egui::RichText::new(format!("{} {err}", s.upd_error_prefix))
                                    .color(cool_color(dark)),
                            );
                            ui.add_space(4.0);
                            ui.hyperlink_to(GITHUB_RELEASES_PAGE, GITHUB_RELEASES_PAGE);
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add(ruled_button(s.upd_recheck_btn, dark)).clicked() {
                            recheck = true;
                        }
                        if ui.add(ruled_button(s.dlg_close, dark)).clicked() {
                            self.updater.show_dialog = false;
                        }
                    });
                });
            if !open {
                self.updater.show_dialog = false;
            }
            if recheck {
                self.updater.start_check(ctx);
            }
        }
        if self.dialogs.confirm_save_vpk.is_none() && self.tabs.iter().any(|t| t.has_unsaved_changes()) {
            // Reset pending_quit_after_close only if user clicked Retroceder on the dialog
            if self.pending_quit_after_close {
                // Keep false when user cancelled close dialog (unless ConfirmSaveVpk/Discard handled above)
                // Actually: ConfirmSaveVpk/Discard already loop cleanly above, so reaching None means Retroceder!
                self.pending_quit_after_close = false;
            }
        }
    }
}

impl VpkEditApp {
    fn open_mdl_extract_modal(&mut self, mdl_path: &str) {
        let es = self.options.language == AppLanguage::Spanish;
        let clean = mdl_path.replace('\\', "/").trim_start_matches('/').to_string();
        let stem = if clean.len() >= 4 && clean[clean.len() - 4..].eq_ignore_ascii_case(".mdl") {
            &clean[..clean.len() - 4]
        } else {
            &clean
        };

        let read_rel = |rel: &str| -> Option<Vec<u8>> {
            let tab = self.tab();
            if let Some(ref linked) = tab.linked_assets {
                if let Some((b, _)) = linked.read_asset(rel, tab.pack.as_ref(), None) {
                    return Some(b);
                }
            }
            if let Some(ref pack) = tab.pack {
                if let Some(b) = crate::asset_context::read_pack_ci(pack, rel) {
                    return Some(b);
                }
            }
            let p = Path::new(rel);
            if p.is_file() {
                if let Ok(b) = std::fs::read(p) {
                    return Some(b);
                }
            }
            None
        };

        let Some(mdl_bytes) = read_rel(&clean) else {
            self.dialogs.info_message = Some((
                "Error".into(),
                if es {
                    format!("No se pudo leer el archivo MDL: {clean}")
                } else {
                    format!("Failed to read MDL file: {clean}")
                },
            ));
            return;
        };

        let vvd_bytes = read_rel(&format!("{stem}.vvd"));
        let mut vtx_ext = ".dx90.vtx".to_string();
        let mut vtx_bytes = None;
        for ext in [".dx90.vtx", ".dx11.vtx", ".dx80.vtx", ".sw.vtx", ".vtx"] {
            if let Some(b) = read_rel(&format!("{stem}{ext}")) {
                vtx_ext = ext.to_string();
                vtx_bytes = Some(b);
                break;
            }
        }
        let phy_bytes = read_rel(&format!("{stem}.phy"));
        let ani_bytes = read_rel(&format!("{stem}.ani"));

        let decompile_opts = vpkedit_core::mdl_decompile::DecompileMdlOptions::default();
        match vpkedit_core::mdl_decompile::inspect_mdl_decompile_inventory(
            &clean,
            &mdl_bytes,
            vvd_bytes.as_deref(),
            vtx_bytes.as_deref(),
            phy_bytes.as_deref(),
            ani_bytes.as_deref(),
            &decompile_opts,
        ) {
            Ok(inventory) => {
                self.dialogs.mdl_extract_dialog = Some(MdlExtractDialogState {
                    mdl_path: clean,
                    mdl_bytes,
                    vvd_bytes,
                    vtx_ext,
                    vtx_bytes,
                    phy_bytes,
                    ani_bytes,
                    inventory,
                    decompile_opts,
                    direct_include_companions: true,
                });
            }
            Err(e) => {
                self.dialogs.info_message = Some((
                    if es { "MDL inválido" } else { "Invalid MDL" }.into(),
                    format!("{clean}: {e}"),
                ));
            }
        }
    }

    fn open_file_dialog(&mut self, ctx: &egui::Context) {
        let exts: Vec<&str> = openable_extensions()
            .iter()
            .map(|e| e.trim_start_matches('.'))
            .collect();
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Supported Files", &exts)
            .add_filter("All Files", &["*"])
            .pick_files()
        {
            for path in paths {
                self.load_path(ctx, &path, None);
            }
        }
    }
}

fn draw_workbench_action_tile(
    ui: &mut egui::Ui,
    title: &str,
    icon_kind: IconKind,
    custom_ui_icon: Option<&str>,
    icons: &IconAtlas,
    dark: bool,
) -> egui::Response {
    let w = ui.available_width().max(160.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 48.0), egui::Sense::click());
    let bg = if resp.hovered() {
        if dark { HL_HOVER } else { LT_HOVER }
    } else if dark {
        HL_PANEL
    } else {
        LT_PANEL
    };
    let rule = if resp.hovered() { accent_color(dark) } else { border_color(dark) };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(3), bg);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0_f32, rule),
        egui::StrokeKind::Inside,
    );

    let well_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
        egui::Vec2::splat(36.0),
    );
    ui.painter().rect_filled(
        well_rect,
        egui::CornerRadius::same(2),
        if dark { HL_WELL } else { LT_WELL },
    );
    ui.painter().rect_stroke(
        well_rect,
        egui::CornerRadius::same(2),
        egui::Stroke::new(1.0_f32, border_color(dark)),
        egui::StrokeKind::Inside,
    );
    if let Some(ui_name) = custom_ui_icon {
        icons.paint_ui_icon(ui.painter(), ui_name, well_rect.shrink(5.0), egui::Color32::WHITE, dark);
    } else {
        icons.paint(ui.painter(), icon_kind, well_rect.shrink(6.0), dark);
    }

    let text_x = well_rect.right() + 10.0;
    let max_text_x = rect.right() - 28.0;
    let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(text_x, rect.top()),
        egui::pos2(max_text_x.max(text_x + 20.0), rect.bottom()),
    ));
    clipped.text(
        egui::pos2(text_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.0),
        text_primary(dark),
    );

    draw_chevron_right(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - 14.0, rect.center().y),
            egui::Vec2::splat(10.0),
        ),
        if resp.hovered() { accent_color(dark) } else { text_muted(dark) },
    );

    resp
}

fn draw_workbench_library_row(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    icon_kind: IconKind,
    icons: &IconAtlas,
    dark: bool,
) -> egui::Response {
    let w = ui.available_width().max(150.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(2),
            if dark { HL_HOVER } else { LT_HOVER },
        );
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0_f32, border_color(dark)),
            egui::StrokeKind::Inside,
        );
    }

    let art_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
        egui::Vec2::splat(30.0),
    );
    ui.painter().rect_filled(
        art_rect,
        egui::CornerRadius::same(2),
        if dark { HL_WELL } else { LT_WELL },
    );
    icons.paint(ui.painter(), icon_kind, art_rect.shrink(4.0), dark);

    let tx = art_rect.right() + 9.0;
    let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(tx, rect.top()),
        egui::pos2(rect.right() - 8.0, rect.bottom()),
    ));
    clipped.text(
        egui::pos2(tx, rect.top() + 7.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(12.5),
        text_primary(dark),
    );
    clipped.text(
        egui::pos2(tx, rect.top() + 23.0),
        egui::Align2::LEFT_TOP,
        subtitle,
        egui::FontId::proportional(10.5),
        text_muted(dark),
    );

    resp.on_hover_text(subtitle)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuColorIcon {
    AppLogo,
    New,
    Pack,
    PackFolder,
    Open,
    OpenFolder,
    Steam,
    Recent,
    Save,
    SaveAs,
    Close,
    Exit,
    Undo,
    Copy,
    Paste,
    Extract,
    Import,
    Star,
    Settings,
    Language,
    Theme,
    EntryTree,
    Fullscreen,
    Verify,
    Key,
    About,
    Controls,
    Discord,
    Kofi,
    PayPal,
}

fn nav_glyph_tint(dark: bool, enabled: bool) -> egui::Color32 {
    match (dark, enabled) {
        (true, true) => text_primary(true),
        (true, false) => egui::Color32::from_rgb(108, 118, 134),
        (false, true) => egui::Color32::from_rgb(24, 30, 42),
        (false, false) => egui::Color32::from_rgb(138, 148, 166),
    }
}

fn elide_recent_path(path: &str, max_chars: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max_chars || max_chars < 14 {
        return path.to_string();
    }
    let keep_head = 12usize.min(max_chars / 3);
    let keep_tail = max_chars.saturating_sub(keep_head + 3);
    let head: String = chars[..keep_head].iter().collect();
    let tail: String = chars[chars.len() - keep_tail..].iter().collect();
    format!("{head}...{tail}")
}

fn split_menu_shortcut(label: &str) -> (&str, Option<&str>) {
    if let Some(open_idx) = label.rfind(" (") {
        if label.ends_with(')') {
            let sc = &label[open_idx + 2..label.len() - 1];
            let is_shortcut = sc.contains("Ctrl")
                || sc.contains("Control")
                || sc.contains("Alt")
                || sc.contains("Shift")
                || sc == "Z"
                || (sc.starts_with('F') && sc[1..].chars().all(|c| c.is_ascii_digit()));
            if is_shortcut {
                return (&label[..open_idx], Some(sc));
            }
        }
    }
    (label, None)
}

fn color_menu_btn(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    kind: MenuColorIcon,
    icons: &IconAtlas,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let row_h = 24.0;
    let desired_w = ui.available_width().max(220.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, row_h), sense);
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(5), if dark { HL_HOVER } else { LT_HOVER });
    }
    let ico_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 14.0, rect.center().y), egui::vec2(16.0, 16.0));
    paint_menu_color_icon(ui.painter(), ico_rect, kind, enabled, icons, dark);
    let col = if !enabled {
        text_muted(dark)
    } else if resp.hovered() {
        accent_color(dark)
    } else {
        text_primary(dark)
    };
    let (main_lbl, shortcut) = split_menu_shortcut(label);
    let max_text_x = if shortcut.is_some() { rect.right() - 78.0 } else { rect.right() - 10.0 };
    let text_clip = ui.painter().with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(ico_rect.right() + 6.0, rect.top()),
        egui::pos2(max_text_x.max(ico_rect.right() + 24.0), rect.bottom()),
    ));
    text_clip.text(
        egui::pos2(ico_rect.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        main_lbl,
        egui::FontId::proportional(13.0),
        col,
    );
    if let Some(sc) = shortcut {
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            sc,
            egui::FontId::proportional(11.5),
            text_muted(dark),
        );
    }
    resp
}

fn color_check_menu_btn(
    ui: &mut egui::Ui,
    checked: bool,
    label: &str,
    kind: MenuColorIcon,
    icons: &IconAtlas,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let row_h = 24.0;
    let desired_w = ui.available_width().max(240.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, row_h), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(5), if dark { HL_HOVER } else { LT_HOVER });
    }
    let ico_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 14.0, rect.center().y), egui::vec2(16.0, 16.0));
    paint_menu_color_icon(ui.painter(), ico_rect, kind, true, icons, dark);
    let col = if resp.hovered() { accent_color(dark) } else { text_primary(dark) };
    ui.painter().text(
        egui::pos2(ico_rect.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        col,
    );
    let chk_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 14.0, rect.center().y), egui::vec2(13.0, 13.0));
    ui.painter().rect_filled(
        chk_rect,
        egui::CornerRadius::same(3),
        if checked { accent_color(dark) } else if dark { HL_WELL } else { LT_WELL },
    );
    ui.painter().rect_stroke(
        chk_rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0_f32, if checked { accent_color(dark) } else { border_color(dark) }),
        egui::StrokeKind::Inside,
    );
    if checked {
        let p = chk_rect.center();
        ui.painter().line_segment(
            [p + egui::vec2(-3.5, 0.2), p + egui::vec2(-0.8, 3.0)],
            egui::Stroke::new(1.7_f32, egui::Color32::from_rgb(16, 16, 16)),
        );
        ui.painter().line_segment(
            [p + egui::vec2(-0.8, 3.0), p + egui::vec2(4.0, -2.8)],
            egui::Stroke::new(1.7_f32, egui::Color32::from_rgb(16, 16, 16)),
        );
    }
    resp
}

fn color_submenu_row(
    ui: &mut egui::Ui,
    label: &str,
    kind: MenuColorIcon,
    icons: &IconAtlas,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut clicked = false;
    let dark = ui.visuals().dark_mode;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_space(6.0);
        let (ir, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        paint_menu_color_icon(ui.painter(), ir, kind, true, icons, dark);
        let r = ui.menu_button(label, add_contents);
        clicked = r.response.clicked();
    });
    clicked
}

fn color_pill_btn(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    kind: MenuColorIcon,
    accented: bool,
    icons: &IconAtlas,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let font = egui::FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), egui::Color32::WHITE);
    let w = (16.0 + 6.0 + galley.size().x + 18.0).max(60.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 26.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let bg = match (kind, accented) {
        (MenuColorIcon::Discord, _) => if resp.hovered() { egui::Color32::from_rgb(56, 64, 92) } else { egui::Color32::from_rgb(38, 44, 62) },
        (MenuColorIcon::Kofi, _) => if resp.hovered() { egui::Color32::from_rgb(255, 110, 105) } else { egui::Color32::from_rgb(46, 52, 66) },
        (MenuColorIcon::PayPal, _) => if resp.hovered() { egui::Color32::from_rgb(0, 130, 206) } else { egui::Color32::from_rgb(36, 46, 66) },
        (_, true) => if resp.hovered() { egui::Color32::from_rgb(245, 170, 82) } else { accent_color(dark) },
        _ => if resp.hovered() { if dark { HL_HOVER } else { LT_HOVER } } else if dark { HL_WELL } else { LT_WELL },
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(7), bg);
    ui.painter().rect_stroke(rect, egui::CornerRadius::same(7), egui::Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
    let ico_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 16.0, rect.center().y), egui::vec2(16.0, 16.0));
    paint_menu_color_icon(ui.painter(), ico_rect, kind, enabled, icons, dark);
    let txt_col = if matches!(kind, MenuColorIcon::Discord | MenuColorIcon::Kofi | MenuColorIcon::PayPal) || accented {
        if accented { egui::Color32::from_rgb(18, 20, 26) } else { egui::Color32::WHITE }
    } else {
        text_primary(dark)
    };
    ui.painter().text(
        egui::pos2(ico_rect.right() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        txt_col,
    );
    resp
}

fn paint_menu_color_icon(
    p: &egui::Painter,
    rect: egui::Rect,
    kind: MenuColorIcon,
    enabled: bool,
    icons: &IconAtlas,
    dark: bool,
) {
    if kind == MenuColorIcon::Pack {
        icons.paint(p, IconKind::Pack, rect, dark);
        return;
    }
    let key = match kind {
        MenuColorIcon::AppLogo => "app_logo",
        MenuColorIcon::New => "ico_new",
        MenuColorIcon::Pack => "ico_pack",
        MenuColorIcon::PackFolder => "ico_pack_folder",
        MenuColorIcon::Open => "ico_open",
        MenuColorIcon::OpenFolder => "ico_folder",
        MenuColorIcon::Steam => "ico_steam",
        MenuColorIcon::Recent => "ico_recent",
        MenuColorIcon::Save => "ico_save",
        MenuColorIcon::SaveAs => "ico_save_as",
        MenuColorIcon::Close => "ico_close",
        MenuColorIcon::Exit => "ico_exit",
        MenuColorIcon::Undo => "ico_undo",
        MenuColorIcon::Copy => "ico_copy",
        MenuColorIcon::Paste => "ico_paste",
        MenuColorIcon::Extract => "ico_extract",
        MenuColorIcon::Import => "ico_import",
        MenuColorIcon::Star => "ico_star",
        MenuColorIcon::Settings => "ico_settings",
        MenuColorIcon::Language => "ico_language",
        MenuColorIcon::Theme => "ico_theme",
        MenuColorIcon::EntryTree => "ico_entry_tree",
        MenuColorIcon::Fullscreen => "ico_fullscreen",
        MenuColorIcon::Verify => "ico_verify",
        MenuColorIcon::Key => "ico_key",
        MenuColorIcon::About => "ico_about",
        MenuColorIcon::Controls => "ico_controls",
        MenuColorIcon::Discord => "discord",
        MenuColorIcon::Kofi => "kofi",
        MenuColorIcon::PayPal => "ico_paypal",
    };
    let tint = if enabled {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 195)
    };
    icons.paint_ui_icon(p, key, rect, tint, dark);
}

fn find_vpk_sibling_chunks(dir_vpk_path: &Path) -> Vec<PathBuf> {
    let Some(fname) = dir_vpk_path.file_name().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let lower = fname.to_ascii_lowercase();
    let Some(prefix_len) = lower.strip_suffix("_dir.vpk").map(|s| s.len()) else {
        return Vec::new();
    };
    let prefix = format!("{}_", &fname[..prefix_len]);
    let Some(parent) = dir_vpk_path.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut chunks = Vec::new();
    for ent in entries.flatten() {
        let p = ent.path();
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            let n_low = name.to_ascii_lowercase();
            let p_low = prefix.to_ascii_lowercase();
            if let Some(rest) = n_low.strip_prefix(&p_low).and_then(|r| r.strip_suffix(".vpk")) {
                if rest.len() == 3 && rest.chars().all(|c| c.is_ascii_digit()) {
                    chunks.push(p);
                }
            }
        }
    }
    chunks.sort();
    chunks
}

#[cfg(test)]
mod app_tests {
    use super::*;

    #[test]
    fn find_vpk_sibling_chunks_matches_only_three_digit_vpk_chunks() {
        let tmp = std::env::temp_dir().join("tsedit_chunk_probe_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let dir_vpk = tmp.join("pak01_dir.vpk");
        let c0 = tmp.join("pak01_000.vpk");
        let c1 = tmp.join("pak01_001.vpk");
        let other = tmp.join("pak02_000.vpk");
        let bad = tmp.join("pak01_extra.vpk");
        for f in [&dir_vpk, &c0, &c1, &other, &bad] {
            std::fs::write(f, b"vpk").unwrap();
        }
        let chunks = find_vpk_sibling_chunks(&dir_vpk);
        assert_eq!(chunks.len(), 2);
        assert!(chunks.contains(&c0));
        assert!(chunks.contains(&c1));
        assert!(find_vpk_sibling_chunks(&tmp.join("single.vpk")).is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
