use crate::i18n::tr;
use crate::icons::{IconAtlas, IconKind};
use crate::options::{AppLanguage, DirViewMode};
use crate::theme::{
    accent_button, accent_color, border_color, cool_color, hamburger_menu_icon_button,
    ruled_button, segment_button, slite_bar, text_muted, text_primary, text_secondary, well_frame,
    HL_ACCENT_SOFT, HL_HOVER, HL_PANEL, HL_WELL, LT_HOVER, LT_PANEL, LT_WELL,
};
use crate::tree::TreeNode;
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use image::AnimationDecoder;
use std::collections::BTreeSet;
use std::io::Cursor;
use std::time::Duration;
use vpkedit_core::addoninfo::{addon_appid_name, find_addonimage_path, find_addoninfo_path, find_addonvideo_path, AddonInfo};
use vpkedit_core::vtf::Vtf;
use vpkedit_core::{Attribute, Entry, PackFile};

#[derive(Debug, Clone)]
pub enum DirAction {
    OpenItem(String),
    ExtractFile(String),
    ExtractDir(String),
    ExtractSelected(Vec<String>),
    EditEntry(String),
    AddFilesToDir(String),
    AddDirToDir(String),
    CreateFolder(String),
    DeleteActiveVpk,
    RenameFile(String),
    RenameDir(String),
    MoveEntry { src_path: String, dst_dir: String },
    MoveEntries { src_paths: Vec<String>, dst_dir: String },
    CopyPath(String),
    RemoveFiles(Vec<String>, bool),
    RemoveDir(String, bool),
    VCryptIce { path: String, encrypt: bool },
    VCryptFont { path: String, encrypt: bool },
}

#[derive(Clone, Default)]
pub struct ExplorerDragPayload {
    pub items: Vec<(String, bool)>,
    pub from_tree: bool,
}

const DRAG_PAYLOAD_SALT: &str = "tsedit_explorer_drag_payload";

pub fn read_drag_payload(ctx: &egui::Context) -> Option<ExplorerDragPayload> {
    ctx.data(|d| d.get_temp::<ExplorerDragPayload>(egui::Id::new(DRAG_PAYLOAD_SALT)))
        .filter(|p| !p.items.is_empty())
}

pub fn write_drag_payload(ctx: &egui::Context, payload: ExplorerDragPayload) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(DRAG_PAYLOAD_SALT), payload));
}

pub fn clear_drag_payload(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<ExplorerDragPayload>(egui::Id::new(DRAG_PAYLOAD_SALT)));
}

pub fn is_valid_drop_folder(items: &[(String, bool)], dst_dir: &str) -> bool {
    if items.is_empty() {
        return false;
    }
    items.iter().any(|(src_path, src_is_dir)| {
        let src_parent = src_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        src_path != dst_dir
            && src_parent != dst_dir
            && !(*src_is_dir && dst_dir.starts_with(&format!("{src_path}/")))
    }) && !items.iter().any(|(src_path, src_is_dir)| {
        src_path == dst_dir || (*src_is_dir && dst_dir.starts_with(&format!("{src_path}/")))
    })
}

pub fn paint_drag_ghost_card(ctx: &egui::Context, label: &str, drop_target: Option<&str>, dark: bool) {
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos())) else {
        return;
    };
    let lift_t = ctx.animate_bool_with_time(egui::Id::new("tsedit_drag_lift"), true, 0.16);
    let arrow_hint = drop_target
        .map(|d| if d.is_empty() { "/".to_string() } else { d.to_string() })
        .unwrap_or_default();
    let full_lbl = if arrow_hint.is_empty() {
        label.to_string()
    } else {
        format!("{label}  ->  {arrow_hint}")
    };
    let float_pos = pos + Vec2::new(14.0, 10.0 - 6.0 * lift_t);
    let est_w = (full_lbl.chars().count() as f32 * 6.8 + 26.0).clamp(100.0, 340.0);
    egui::Area::new(egui::Id::new("tsedit_explorer_drag_ghost"))
        .fixed_pos(float_pos)
        .interactable(false)
        .order(egui::Order::Tooltip)
        .show(ctx, |ui| {
            let sh_rect = egui::Rect::from_min_size(
                float_pos + Vec2::new(3.0, 5.0 * lift_t + 2.0),
                Vec2::new(est_w, 26.0),
            );
            ui.painter().rect_filled(
                sh_rect,
                CornerRadius::same(7),
                Color32::from_rgba_unmultiplied(0, 0, 0, (115.0 * lift_t) as u8),
            );
            egui::Frame::NONE
                .fill(if dark { Color32::from_rgb(32, 37, 48) } else { Color32::from_rgb(248, 250, 252) })
                .stroke(Stroke::new(1.5_f32, accent_color(dark)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(9, 5))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(full_lbl).size(11.8).strong().color(text_primary(dark)));
                });
        });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortCol {
    #[default]
    Name,
    Type,
    Size,
}

#[derive(Clone)]
struct DirRow {
    name: String,
    full_path: String,
    is_dir: bool,
    icon: IconKind,
    ext: String,
    length: u64,
    crc32: u32,
}

struct GifFrameTex {
    tex: TextureHandle,
    delay_secs: f32,
}

enum AddonMedia {
    Static(TextureHandle),
    AnimatedGif {
        frames: Vec<GifFrameTex>,
        frame_idx: usize,
        elapsed_secs: f32,
    },
}

pub struct DirPreview {
    pub current_path: String,
    rows: Vec<DirRow>,
    selected: BTreeSet<String>,
    last_clicked_idx: Option<usize>,
    sort_col: SortCol,
    sort_asc: bool,
    show_length: bool,
    show_crc32: bool,
    pack_title: String,
    pack_meta: String,
    total_file_count: usize,
    addon_info: Option<AddonInfo>,
    addon_media: Option<AddonMedia>,
    addon_image_sig: Option<(String, usize)>,
}

impl DirPreview {
    pub fn new() -> Self {
        Self {
            current_path: String::new(),
            rows: Vec::new(),
            selected: BTreeSet::new(),
            last_clicked_idx: None,
            sort_col: SortCol::Name,
            sort_asc: true,
            show_length: true,
            show_crc32: false,
            pack_title: String::new(),
            pack_meta: String::new(),
            total_file_count: 0,
            addon_info: None,
            addon_media: None,
            addon_image_sig: None,
        }
    }

    pub fn active_addon_title(&self) -> Option<&str> {
        self.addon_info
            .as_ref()
            .and_then(|a| a.title.as_deref())
            .filter(|t| !t.is_empty())
    }

    pub fn selected_items(&self) -> Vec<(String, bool)> {
        self.rows
            .iter()
            .filter(|r| self.selected.contains(&r.full_path))
            .map(|r| (r.full_path.clone(), r.is_dir))
            .collect()
    }

    pub fn set_dir(&mut self, ctx: &egui::Context, dir_path: &str, dir_node: &TreeNode, pack: &PackFile) {
        self.current_path = dir_path.to_string();
        self.selected.clear();
        self.last_clicked_idx = None;
        self.rows.clear();
        self.pack_title = pack.truncated_filename();
        self.pack_meta = pack.status_summary();
        self.total_file_count = if dir_path.is_empty() {
            pack.entry_count().max(dir_node.total_files())
        } else {
            dir_node.total_files()
        };

        self.addon_info = find_addoninfo_path(pack)
            .and_then(|p| pack.read_entry(&p).ok())
            .and_then(|bytes| AddonInfo::parse_bytes(&bytes));

        let media_path_opt = find_addonvideo_path(pack).or_else(|| find_addonimage_path(pack));
        if let Some(media_path) = media_path_opt {
            let entry_len = pack.find_entry(&media_path).map(|e| e.length as usize).unwrap_or(0);
            let sig = (media_path.clone(), entry_len);
            if self.addon_image_sig.as_ref() != Some(&sig) {
                self.addon_media = pack
                    .read_entry(&media_path)
                    .ok()
                    .and_then(|bytes| decode_addon_media(ctx, &media_path, &bytes));
                self.addon_image_sig = Some(sig);
            }
        } else {
            self.addon_media = None;
            self.addon_image_sig = None;
        }

        let attrs = pack.supported_attributes();
        self.show_length = attrs.contains(Attribute::LENGTH);
        self.show_crc32 = attrs.contains(Attribute::CRC32);

        for (sub, sub_node) in &dir_node.dirs {
            let full = if dir_path.is_empty() {
                sub.clone()
            } else {
                format!("{dir_path}/{sub}")
            };
            self.rows.push(DirRow {
                name: sub.clone(),
                full_path: full,
                is_dir: true,
                icon: IconKind::Folder,
                ext: String::new(),
                length: sub_node.size,
                crc32: 0,
            });
        }

        for file_node in dir_node.files.values() {
            if let Some(entry) = pack.find_entry(&file_node.full_path) {
                self.rows.push(row_from_entry(&file_node.full_path, entry));
            }
        }
        self.apply_sort();
    }

    fn apply_sort(&mut self) {
        let col = self.sort_col;
        let asc = self.sort_asc;
        self.rows.sort_by(|a, b| {
            // Windows 11 rule: folders stay grouped above files
            match (a.is_dir, b.is_dir) {
                (true, false) => return std::cmp::Ordering::Less,
                (false, true) => return std::cmp::Ordering::Greater,
                _ => {}
            }
            let ord = match col {
                SortCol::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                SortCol::Type => a
                    .ext
                    .cmp(&b.ext)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())),
                SortCol::Size => a
                    .length
                    .cmp(&b.length)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())),
            };
            if asc {
                ord
            } else {
                ord.reverse()
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        search_query: &mut String,
        fmt_filter: &crate::tree::ExplorerFilterSet,
        view_mode: &mut DirViewMode,
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
    ) -> Vec<DirAction> {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        let mut actions = Vec::new();
        let words: Vec<String> = search_query
            .split_whitespace()
            .map(|w| w.to_ascii_lowercase())
            .collect();

        // Build filtered snapshot indices
        let filtered_indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                if !fmt_filter.is_all() && (row.is_dir || !fmt_filter.matches_file(&row.name)) {
                    return false;
                }
                if !words.is_empty() {
                    let lower = row.name.to_ascii_lowercase();
                    if !words.iter().all(|w| lower.contains(w)) {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        // Keyboard shortcuts: Ctrl+A, Esc, Delete, Ctrl+Shift+1..7
        if !ui.ctx().wants_keyboard_input() {
            let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
            let shift = ui.input(|i| i.modifiers.shift);
            if ctrl && !shift && ui.input(|i| i.key_pressed(egui::Key::A)) {
                self.selected.clear();
                for &idx in &filtered_indices {
                    self.selected.insert(self.rows[idx].full_path.clone());
                }
            } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.selected.clear();
                self.last_clicked_idx = None;
            } else if !read_only && ui.input(|i| i.key_pressed(egui::Key::Delete)) && !self.selected.is_empty() {
                let sel: Vec<String> = self.selected.iter().cloned().collect();
                actions.push(DirAction::RemoveFiles(sel, !shift));
            } else if ctrl && shift {
                if ui.input(|i| i.key_pressed(egui::Key::Num1)) {
                    *view_mode = DirViewMode::ExtraLargeIcons;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num2)) {
                    *view_mode = DirViewMode::LargeIcons;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num3)) {
                    *view_mode = DirViewMode::MediumIcons;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num4)) {
                    *view_mode = DirViewMode::SmallIcons;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num5)) {
                    *view_mode = DirViewMode::List;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num6)) {
                    *view_mode = DirViewMode::Details;
                } else if ui.input(|i| i.key_pressed(egui::Key::Num7)) {
                    *view_mode = DirViewMode::Tiles;
                }
            }
        }

        let total_bytes: u64 = self.rows.iter().map(|r| r.length).sum();
        let at_root = self.current_path.is_empty();
        let es = lang.resolve() == AppLanguage::Spanish;

        // Advance animated addonvideo.gif frames when viewing root
        let dt_media = ui.input(|i| i.stable_dt).clamp(0.001, 0.1);
        let active_media_tex: Option<TextureHandle> = if at_root {
            match self.addon_media {
                Some(AddonMedia::Static(ref tex)) => Some(tex.clone()),
                Some(AddonMedia::AnimatedGif {
                    ref frames,
                    ref mut frame_idx,
                    ref mut elapsed_secs,
                }) => {
                    if !frames.is_empty() {
                        *elapsed_secs += dt_media;
                        let delay = frames[*frame_idx].delay_secs.max(0.02);
                        if *elapsed_secs >= delay {
                            *elapsed_secs %= delay;
                            *frame_idx = (*frame_idx + 1) % frames.len();
                        }
                        let rem = (frames[*frame_idx].delay_secs - *elapsed_secs).max(0.016);
                        ui.ctx().request_repaint_after(Duration::from_secs_f32(rem));
                        Some(frames[*frame_idx].tex.clone())
                    } else {
                        None
                    }
                }
                None => None,
            }
        } else {
            None
        };

        let addon_ref = if at_root { self.addon_info.as_ref() } else { None };
        let addon_title_opt = addon_ref.and_then(|a| a.title.as_deref()).filter(|t| !t.is_empty());
        let has_addon_card = at_root
            && (addon_ref.map(|a| a.has_any_metadata()).unwrap_or(false) || active_media_tex.is_some());
        let title_str = if let Some(t) = addon_title_opt {
            t.to_string()
        } else if at_root {
            self.pack_title.clone()
        } else {
            format!("/{}", self.current_path)
        };
        let header_icon = if at_root {
            IconKind::Pack
        } else {
            IconKind::Folder
        };

        // Strip VPK filename/code from summary metadata whenever addontitle is present
        let summary_meta: String = if addon_title_opt.is_some() {
            let trimmed = self
                .pack_meta
                .strip_prefix(&self.pack_title)
                .map(|rest| rest.trim_start_matches([' ', '|']).trim().to_string())
                .unwrap_or_else(|| self.pack_meta.clone());
            trimmed
        } else {
            self.pack_meta.clone()
        };

        // Top Header Card: pure WHITE when AddonInfo / addonvideo.gif / addonimage is detected at root; classic otherwise.
        // Right-pane search bar removed so only the left EXPLORADOR search bar exists.
        let card_frame = if has_addon_card {
            egui::Frame::new()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.2_f32, Color32::from_rgb(206, 212, 222)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
        } else {
            well_frame(dark)
        };

        let card_ink = if has_addon_card { Color32::from_rgb(18, 22, 30) } else { text_primary(dark) };
        let card_ink2 = if has_addon_card { Color32::from_rgb(66, 76, 92) } else { text_secondary(dark) };
        let card_muted = if has_addon_card { Color32::from_rgb(104, 114, 130) } else { text_muted(dark) };
        let card_cool = if has_addon_card { Color32::from_rgb(20, 102, 194) } else { cool_color(dark) };
        let card_sep = if has_addon_card { Color32::from_rgb(210, 216, 224) } else { border_color(dark) };
        let btn_dark = if has_addon_card { false } else { dark };

        card_frame.show(ui, |ui| {
            let card_inner_w = ui.available_width().max(240.0);
            ui.set_min_width(card_inner_w);
            ui.set_max_width(card_inner_w);
            let prev_vis = if has_addon_card { Some(ui.visuals().clone()) } else { None };
            if has_addon_card {
                *ui.visuals_mut() = egui::Visuals::light();
            }

            let top_right_url = addon_ref.and_then(|info| {
                info.urls
                    .iter()
                    .find(|(_, u)| u.starts_with("http://") || u.starts_with("https://"))
                    .map(|(_, u)| u.as_str())
            });
            let wide_header = card_inner_w >= 620.0;
            let media_h = if card_inner_w < 560.0 { 88.0_f32 } else { 112.0_f32 };
            let media_w = active_media_tex
                .as_ref()
                .map(|t| (media_h * t.aspect_ratio().clamp(0.75, 2.2)).clamp(media_h, 210.0))
                .unwrap_or(40.0);
            let link_col_w = if wide_header && top_right_url.is_some() { 168.0_f32 } else { 0.0 };
            let meta_col_w = (card_inner_w - media_w - link_col_w - 22.0).max(160.0);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    if let Some(ref tex) = active_media_tex {
                        let aspect = tex.aspect_ratio().clamp(0.75, 2.2);
                        let h = media_h;
                        let w = (h * aspect).clamp(h, 210.0);
                        let (img_rect, img_resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                        ui.painter().rect_filled(img_rect, CornerRadius::same(7), Color32::from_rgb(240, 243, 248));
                        ui.painter().image(
                            tex.id(),
                            img_rect.shrink(1.5),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        ui.painter().rect_stroke(
                            img_rect,
                            CornerRadius::same(7),
                            Stroke::new(1.2_f32, Color32::from_rgb(196, 204, 216)),
                            egui::StrokeKind::Inside,
                        );
                        if let Some((ref img_p, _)) = self.addon_image_sig {
                            if img_resp.on_hover_text(img_p).clicked() {
                                actions.push(DirAction::OpenItem(img_p.clone()));
                            }
                        }
                    } else {
                        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        icons.paint(ui.painter(), header_icon, icon_rect, dark);
                    }
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(meta_col_w);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title_str)
                                    .size(if card_inner_w < 540.0 { 16.5 } else { 18.5 })
                                    .strong()
                                    .color(card_ink),
                            )
                            .wrap(),
                        );

                        if let Some(info) = addon_ref {
                            if let Some(ref author) = info.author {
                                let author_url = info.primary_author_url();
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                                    ui.label(
                                        egui::RichText::new(s.created_by_caps)
                                            .size(12.0)
                                            .strong()
                                            .color(card_ink2),
                                    );
                                    if let Some(ref aurl) = author_url {
                                        ui.hyperlink_to(
                                            egui::RichText::new(author).size(12.0).strong(),
                                            aurl,
                                        )
                                        .on_hover_text(aurl);
                                    } else {
                                        ui.label(
                                            egui::RichText::new(author)
                                                .size(12.0)
                                                .strong()
                                                .color(card_ink),
                                        );
                                    }
                                });
                            }
                            if !info.collaborators.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                                    ui.label(
                                        egui::RichText::new(s.collab_with_caps)
                                            .size(11.5)
                                            .strong()
                                            .color(card_ink2),
                                    );
                                    for (ci, c) in info.collaborators.iter().enumerate() {
                                        let suffix = if ci + 1 < info.collaborators.len() { "," } else { "" };
                                        if let Some(ref url) = c.url {
                                            if url.starts_with("http://") || url.starts_with("https://") {
                                                ui.hyperlink_to(
                                                    egui::RichText::new(format!("{}{}", c.name, suffix)).size(11.5),
                                                    url,
                                                );
                                                continue;
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(format!("{}{}", c.name, suffix))
                                                .size(11.5)
                                                .color(card_ink),
                                        );
                                    }
                                });
                            }
                        }

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                            ui.label(
                                egui::RichText::new(format!("{} {}", self.total_file_count, s.dir_items))
                                    .font(egui::FontId::monospace(12.0))
                                    .color(card_cool),
                            );
                            ui.label(egui::RichText::new("|").color(card_sep));
                            ui.label(
                                egui::RichText::new(format_size(total_bytes))
                                    .font(egui::FontId::monospace(12.0))
                                    .color(card_ink2),
                            );
                            if !summary_meta.is_empty() {
                                ui.label(egui::RichText::new("|").color(card_sep));
                                ui.label(
                                    egui::RichText::new(&summary_meta)
                                        .size(12.0)
                                        .color(card_muted),
                                );
                            }
                        });

                        // Version, AppID and Steam ID directly BELOW "X elementos | Peso | Version"
                        if let Some(info) = addon_ref {
                            if info.has_any_metadata() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);
                                    if let Some(ref ver) = info.version {
                                        ui.label(
                                            egui::RichText::new(format!("{}: {ver}", if es { "Versión" } else { "Version" }))
                                                .size(11.5)
                                                .strong()
                                                .color(card_cool),
                                        );
                                    }
                                    if let Some(ref app_id) = info.steam_app_id {
                                        let app_txt = if let Some(game) = addon_appid_name(app_id) {
                                            format!("AppID {app_id} ({game})")
                                        } else {
                                            format!("AppID {app_id}")
                                        };
                                        ui.label(egui::RichText::new(app_txt).size(11.5).monospace().color(card_ink2));
                                    }
                                    if let Some(ref grp) = info.steam_group {
                                        ui.label(
                                            egui::RichText::new(format!("{}: {grp}", if es { "Grupo Steam" } else { "Steam Group" }))
                                                .size(11.5)
                                                .color(card_ink2),
                                        );
                                    }
                                    if let Some(ref sid) = info.author_steam_id {
                                        if sid.starts_with("http://") || sid.starts_with("https://") {
                                            ui.hyperlink_to(egui::RichText::new("Steam ID").size(11.5), sid);
                                        } else {
                                            ui.label(
                                                egui::RichText::new(format!("SteamID: {sid}"))
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(card_muted),
                                            );
                                        }
                                    }
                                });
                            }
                        }
                    });

                    if wide_header {
                        if let Some(url) = top_right_url {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            egui::RichText::new(s.mod_link_detected)
                                                .size(11.0)
                                                .strong()
                                                .color(card_cool),
                                        )
                                        .on_hover_text(url);
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add(accent_button(s.view_vpk_page))
                                            .on_hover_text(url)
                                            .clicked()
                                        {
                                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                                        }
                                    });
                                });
                            });
                        }
                    }
                });

                if !wide_header {
                    if let Some(url) = top_right_url {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                            ui.label(
                                egui::RichText::new(s.mod_link_detected)
                                    .size(11.0)
                                    .strong()
                                    .color(card_cool),
                            );
                            if ui
                                .add(accent_button(s.view_vpk_page))
                                .on_hover_text(url)
                                .clicked()
                            {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                            }
                        });
                    }
                }

                if let Some(info) = addon_ref {
                    if info.has_any_metadata() {
                        ui.separator();

                        if let Some(ref tagline) = info.tagline {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(tagline)
                                        .size(12.0)
                                        .italics()
                                        .color(card_ink2),
                                )
                                .wrap(),
                            );
                        }
                        if let Some(ref desc) = info.description {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(desc)
                                        .size(12.0)
                                        .color(card_ink),
                                )
                                .wrap(),
                            );
                        }

                        if !info.extra_fields.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);
                                for (k, v) in &info.extra_fields {
                                    ui.label(
                                        egui::RichText::new(format!("{k}: {v}"))
                                            .size(11.0)
                                            .color(card_muted),
                                    );
                                }
                            });
                        }
                    }
                }

                let has_tags = addon_ref
                    .map(|i| !i.content_tags.is_empty())
                    .unwrap_or(false);
                if has_tags || !read_only || at_root || !has_addon_card {
                    ui.separator();
                }

                let paint_folder_actions = |ui: &mut egui::Ui, actions: &mut Vec<DirAction>| {
                    if ui.add(accent_button(s.tree_extract_dir)).clicked() {
                        actions.push(DirAction::ExtractDir(self.current_path.clone()));
                    }
                    if !read_only {
                        if ui.add(ruled_button(s.menu_add_file, btn_dark)).clicked() {
                            actions.push(DirAction::AddFilesToDir(self.current_path.clone()));
                        }
                        if ui.add(ruled_button(s.menu_add_folder, btn_dark)).clicked() {
                            actions.push(DirAction::AddDirToDir(self.current_path.clone()));
                        }
                    }
                };

                if card_inner_w >= 620.0 {
                    ui.horizontal(|ui| {
                        if let Some(info) = addon_ref {
                            if !info.content_tags.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                    ui.label(
                                        egui::RichText::new(s.addon_tags)
                                            .size(11.5)
                                            .strong()
                                            .color(Color32::from_rgb(196, 88, 12)),
                                    );
                                    for tag in &info.content_tags {
                                        egui::Frame::new()
                                            .fill(Color32::from_rgb(255, 241, 224))
                                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(218, 110, 22)))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(egui::Margin::symmetric(8, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(&tag.label)
                                                        .size(11.0)
                                                        .strong()
                                                        .color(Color32::from_rgb(42, 24, 10)),
                                                )
                                                .on_hover_text(&tag.raw_key);
                                            });
                                    }
                                });
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if !read_only {
                                if ui.add(ruled_button(s.menu_add_folder, btn_dark)).clicked() {
                                    actions.push(DirAction::AddDirToDir(self.current_path.clone()));
                                }
                                if ui.add(ruled_button(s.menu_add_file, btn_dark)).clicked() {
                                    actions.push(DirAction::AddFilesToDir(self.current_path.clone()));
                                }
                            }
                            if ui.add(accent_button(s.tree_extract_dir)).clicked() {
                                actions.push(DirAction::ExtractDir(self.current_path.clone()));
                            }
                        });
                    });
                } else {
                    if let Some(info) = addon_ref {
                        if !info.content_tags.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                ui.label(
                                    egui::RichText::new(s.addon_tags)
                                        .size(11.5)
                                        .strong()
                                        .color(Color32::from_rgb(196, 88, 12)),
                                );
                                for tag in &info.content_tags {
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(255, 241, 224))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(218, 110, 22)))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(8, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(&tag.label)
                                                    .size(11.0)
                                                    .strong()
                                                    .color(Color32::from_rgb(42, 24, 10)),
                                            )
                                            .on_hover_text(&tag.raw_key);
                                        });
                                }
                            });
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        paint_folder_actions(ui, &mut actions);
                    });
                }
            });

            if let Some(prev) = prev_vis {
                *ui.visuals_mut() = prev;
            }
        });

        ui.add_space(4.0);

        let bar_entry_path = if at_root {
            self.pack_title.clone()
        } else {
            self.current_path.clone()
        };
        let bar_label = if at_root {
            self.pack_title.clone()
        } else {
            self.current_path.rsplit('/').next().unwrap_or(&self.current_path).to_string()
        };

        // Unified SLITE Single-Line Toolbar ("≡" Ver menu, modos rápidos, selección)
        slite_bar(ui, "dir_explorer_slite", dark, Some((icons, &bar_entry_path, !at_root, &bar_label)), |ui| {
            let popup_id = ui.make_persistent_id("dir_view_hamburger_popup");
            let menu_open = ui.memory(|m| m.is_popup_open(popup_id));
            let btn_resp = hamburger_menu_icon_button(ui, dark, menu_open, s.view_menu);
            if btn_resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup_id));
            }
            egui::popup_below_widget(
                ui,
                popup_id,
                &btn_resp,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(210.0);
                    let modes = [
                        (DirViewMode::ExtraLargeIcons, s.view_extra_large, "Ctrl+Shift+1"),
                        (DirViewMode::LargeIcons, s.view_large, "Ctrl+Shift+2"),
                        (DirViewMode::MediumIcons, s.view_medium, "Ctrl+Shift+3"),
                        (DirViewMode::SmallIcons, s.view_small, "Ctrl+Shift+4"),
                        (DirViewMode::List, s.view_list, "Ctrl+Shift+5"),
                        (DirViewMode::Details, s.view_details, "Ctrl+Shift+6"),
                        (DirViewMode::Tiles, s.view_tiles, "Ctrl+Shift+7"),
                    ];
                    for (m, lbl, shortcut) in modes {
                        let label = format!("{lbl}   ({shortcut})");
                        if ui.selectable_label(*view_mode == m, label).clicked() {
                            *view_mode = m;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                    ui.separator();
                    ui.label(egui::RichText::new(s.view_sort_by).size(11.5).color(text_muted(dark)));
                    for (col, lbl) in [
                        (SortCol::Name, s.col_name),
                        (SortCol::Type, s.col_type),
                        (SortCol::Size, s.col_size),
                    ] {
                        if ui.selectable_label(self.sort_col == col, lbl).clicked() {
                            self.sort_col = col;
                            self.apply_sort();
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                    if ui.checkbox(&mut self.sort_asc, s.view_sort_asc).changed() {
                        self.apply_sort();
                        ui.memory_mut(|m| m.close_popup());
                    }
                },
            );

            ui.separator();

            for (m, short_lbl) in [
                (DirViewMode::Details, s.view_details),
                (DirViewMode::Tiles, s.view_tiles),
                (DirViewMode::LargeIcons, s.view_large),
            ] {
                if ui.add(segment_button(short_lbl, *view_mode == m, dark)).clicked() {
                    *view_mode = m;
                }
            }

            ui.separator();

            if ui.add(ruled_button(s.view_select_all, dark)).clicked() {
                self.selected.clear();
                for &idx in &filtered_indices {
                    self.selected.insert(self.rows[idx].full_path.clone());
                }
            }
            if ui.add(ruled_button(s.view_invert_sel, dark)).clicked() {
                for &idx in &filtered_indices {
                    let p = &self.rows[idx].full_path;
                    if self.selected.contains(p) {
                        self.selected.remove(p);
                    } else {
                        self.selected.insert(p.clone());
                    }
                }
            }
            if !self.selected.is_empty() && ui.add(ruled_button(s.view_clear_sel, dark)).clicked() {
                self.selected.clear();
                self.last_clicked_idx = None;
            }

            if !self.selected.is_empty() {
                ui.separator();
                let sel_paths: Vec<String> = self.selected.iter().cloned().collect();
                let sel_bytes: u64 = self
                    .rows
                    .iter()
                    .filter(|r| self.selected.contains(&r.full_path))
                    .map(|r| r.length)
                    .sum();
                ui.label(
                    egui::RichText::new(format!(
                        "{} {} ({})",
                        self.selected.len(),
                        s.view_selected,
                        format_size(sel_bytes)
                    ))
                    .font(egui::FontId::monospace(11.5))
                    .color(cool_color(dark)),
                );
                if ui.add(accent_button(s.dir_extract)).clicked() {
                    actions.push(DirAction::ExtractSelected(sel_paths.clone()));
                }
                if !read_only && ui.add(ruled_button(s.dir_delete, dark)).clicked() {
                    actions.push(DirAction::RemoveFiles(sel_paths, true));
                }
            }
        });

        ui.add_space(6.0);

        if filtered_indices.is_empty() {
            if !ui.input(|i| i.pointer.primary_down()) {
                clear_drag_payload(ui.ctx());
            }
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(s.dir_empty).color(text_muted(dark)));
            });
            return actions;
        }

        let active_drag = if read_only { None } else { read_drag_payload(ui.ctx()) };
        let ptr_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let mut drop_target: Option<String> = None;
        let mut start_drag_row: Option<(String, bool)> = None;

        // Render active Windows 11 view mode
        match *view_mode {
            DirViewMode::Details => {
                self.render_details_view(
                    ui,
                    &filtered_indices,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
            DirViewMode::Tiles => {
                self.render_tile_grid_view(
                    ui,
                    &filtered_indices,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
            DirViewMode::ExtraLargeIcons => {
                self.render_icon_grid_view(
                    ui,
                    &filtered_indices,
                    126.0,
                    134.0,
                    68.0,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
            DirViewMode::LargeIcons => {
                self.render_icon_grid_view(
                    ui,
                    &filtered_indices,
                    102.0,
                    112.0,
                    48.0,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
            DirViewMode::MediumIcons => {
                self.render_icon_grid_view(
                    ui,
                    &filtered_indices,
                    86.0,
                    94.0,
                    34.0,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
            DirViewMode::SmallIcons | DirViewMode::List => {
                let col_w = if *view_mode == DirViewMode::List { 240.0 } else { 200.0 };
                self.render_compact_list_view(
                    ui,
                    &filtered_indices,
                    col_w,
                    read_only,
                    lang,
                    icons,
                    dark,
                    &active_drag,
                    ptr_pos,
                    &mut drop_target,
                    &mut start_drag_row,
                    &mut actions,
                );
            }
        }

        if let Some((path, is_dir)) = start_drag_row {
            let ctrl_down = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
            let items: Vec<(String, bool)> = if ctrl_down {
                self.selected.insert(path.clone());
                self.rows
                    .iter()
                    .filter(|r| self.selected.contains(&r.full_path))
                    .map(|r| (r.full_path.clone(), r.is_dir))
                    .collect()
            } else if self.selected.contains(&path) {
                self.rows
                    .iter()
                    .filter(|r| self.selected.contains(&r.full_path))
                    .map(|r| (r.full_path.clone(), r.is_dir))
                    .collect()
            } else {
                self.selected.clear();
                self.selected.insert(path.clone());
                vec![(path, is_dir)]
            };
            write_drag_payload(ui.ctx(), ExplorerDragPayload { items, from_tree: false });
        } else if let Some(payload) = active_drag {
            if ui.input(|i| i.pointer.primary_down()) {
                if !payload.from_tree {
                    ui.ctx().request_repaint();
                    let label = if payload.items.len() > 1 {
                        format!("{} {}", payload.items.len(), s.dir_items)
                    } else {
                        payload.items[0]
                            .0
                            .rsplit('/')
                            .next()
                            .unwrap_or(&payload.items[0].0)
                            .to_string()
                    };
                    paint_drag_ghost_card(ui.ctx(), &label, drop_target.as_deref(), dark);
                }
            } else {
                clear_drag_payload(ui.ctx());
                let _ = ui.ctx().animate_bool_with_time(egui::Id::new("tsedit_drag_lift"), false, 0.12);
                if let Some(dst_dir) = drop_target {
                    let src_paths: Vec<String> = payload.items.into_iter().map(|(p, _)| p).collect();
                    if src_paths.len() == 1 {
                        actions.push(DirAction::MoveEntry {
                            src_path: src_paths.into_iter().next().unwrap_or_default(),
                            dst_dir,
                        });
                    } else if src_paths.len() > 1 {
                        actions.push(DirAction::MoveEntries { src_paths, dst_dir });
                    }
                }
            }
        } else if !ui.input(|i| i.pointer.primary_down()) {
            let _ = ui.ctx().animate_bool_with_time(egui::Id::new("tsedit_drag_lift"), false, 0.12);
        }

        actions
    }

    #[allow(clippy::too_many_arguments)]
    fn render_details_view(
        &mut self,
        ui: &mut egui::Ui,
        filtered_indices: &[usize],
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
        dark: bool,
        active_drag: &Option<ExplorerDragPayload>,
        ptr_pos: Option<egui::Pos2>,
        drop_target: &mut Option<String>,
        start_drag_row: &mut Option<(String, bool)>,
        actions: &mut Vec<DirAction>,
    ) {
        let s = tr(lang);
        let table_w = ui.available_width().max(320.0);
        let (th_rect, th_resp) = ui.allocate_exact_size(Vec2::new(table_w, 26.0), Sense::click());
        let tp = ui.painter_at(th_rect);
        let col_name_x = th_rect.left() + 42.0;
        let col_size_x = if self.show_crc32 { th_rect.right() - 125.0 } else { th_rect.right() - 16.0 };
        let col_type_x = (col_size_x - 160.0).max(col_name_x + 180.0);

        let arrow = |c: SortCol| -> &'static str {
            if self.sort_col == c {
                if self.sort_asc { " ^" } else { " v" }
            } else {
                ""
            }
        };

        tp.text(egui::pos2(th_rect.left() + 12.0, th_rect.center().y), egui::Align2::LEFT_CENTER, "#", egui::FontId::monospace(11.5), text_muted(dark));
        tp.text(egui::pos2(col_name_x, th_rect.center().y), egui::Align2::LEFT_CENTER, format!("{}{}", s.col_name, arrow(SortCol::Name)), egui::FontId::proportional(12.0), if self.sort_col == SortCol::Name { accent_color(dark) } else { text_muted(dark) });
        if col_type_x + 60.0 < col_size_x {
            tp.text(egui::pos2(col_type_x, th_rect.center().y), egui::Align2::LEFT_CENTER, format!("{}{}", s.col_type, arrow(SortCol::Type)), egui::FontId::proportional(12.0), if self.sort_col == SortCol::Type { accent_color(dark) } else { text_muted(dark) });
        }
        if self.show_length {
            tp.text(egui::pos2(col_size_x, th_rect.center().y), egui::Align2::RIGHT_CENTER, format!("{}{}", s.col_size, arrow(SortCol::Size)), egui::FontId::proportional(12.0), if self.sort_col == SortCol::Size { accent_color(dark) } else { text_muted(dark) });
        }
        if self.show_crc32 {
            tp.text(egui::pos2(th_rect.right() - 14.0, th_rect.center().y), egui::Align2::RIGHT_CENTER, s.col_crc, egui::FontId::proportional(12.0), text_muted(dark));
        }
        tp.line_segment(
            [egui::pos2(th_rect.left(), th_rect.bottom()), egui::pos2(th_rect.right(), th_rect.bottom())],
            Stroke::new(1.0_f32, border_color(dark)),
        );

        if th_resp.clicked() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let clicked_col = if pos.x >= col_size_x - 80.0 && pos.x <= col_size_x + 10.0 {
                    Some(SortCol::Size)
                } else if pos.x >= col_type_x && pos.x < col_size_x - 80.0 {
                    Some(SortCol::Type)
                } else if pos.x >= col_name_x && pos.x < col_type_x {
                    Some(SortCol::Name)
                } else {
                    None
                };
                if let Some(col) = clicked_col {
                    if self.sort_col == col {
                        self.sort_asc = !self.sort_asc;
                    } else {
                        self.sort_col = col;
                        self.sort_asc = true;
                    }
                    self.apply_sort();
                }
            }
        }

        let rows_snapshot = &self.rows;
        let show_crc32 = self.show_crc32;
        let show_length = self.show_length;

        let mut click_event: Option<(usize, String, bool)> = None;
        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show_rows(ui, 34.0, filtered_indices.len(), |ui, range| {
            for fpos in range {
                let row = &rows_snapshot[filtered_indices[fpos]];
                let is_selected = self.selected.contains(&row.full_path);
                let row_w = ui.available_width().max(320.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 34.0), Sense::click_and_drag());
                let is_drop_hot = row.is_dir
                    && active_drag
                        .as_ref()
                        .is_some_and(|p| is_valid_drop_folder(&p.items, &row.full_path))
                    && ptr_pos.is_some_and(|pt| rect.contains(pt));
                if is_drop_hot {
                    *drop_target = Some(row.full_path.clone());
                }

                if is_drop_hot {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(4),
                        if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) },
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(1.5_f32, accent_color(dark)),
                        egui::StrokeKind::Inside,
                    );
                } else if is_selected {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(4),
                        if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) },
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(4),
                        if dark { HL_HOVER } else { LT_HOVER },
                    );
                } else if fpos % 2 == 1 {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        if dark { HL_WELL } else { LT_WELL },
                    );
                }

                ui.painter().line_segment(
                    [egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())],
                    Stroke::new(1.0_f32, border_color(dark)),
                );

                let row_col_name = rect.left() + 42.0;
                let row_col_crc = rect.right() - 14.0;
                let row_col_size = if show_crc32 { rect.right() - 125.0 } else { rect.right() - 14.0 };
                let row_col_type = (row_col_size - 160.0).max(row_col_name + 180.0);

                ui.painter().text(
                    egui::pos2(rect.left() + 12.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("{:>2}", fpos + 1),
                    egui::FontId::monospace(11.5),
                    if is_selected { accent_color(dark) } else { text_muted(dark) },
                );

                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(row_col_name + 11.0, rect.center().y),
                    Vec2::splat(22.0),
                );
                icons.paint_entry(ui.painter(), &row.name, row.icon, icon_rect, dark);

                let title_color = if is_selected { accent_color(dark) } else { text_primary(dark) };
                let max_name_w = (row_col_type - (icon_rect.right() + 14.0)).max(80.0);
                let name_clip = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                    egui::pos2(icon_rect.right() + 10.0, rect.top()),
                    egui::pos2(icon_rect.right() + 10.0 + max_name_w, rect.bottom()),
                ));
                name_clip.text(
                    egui::pos2(icon_rect.right() + 10.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &row.name,
                    egui::FontId::proportional(13.0),
                    title_color,
                );

                let kind_label = row.icon.label(lang);
                if row_col_type + 70.0 < row_col_size {
                    let type_str = if row.is_dir || row.ext.is_empty() {
                        kind_label.to_string()
                    } else {
                        format!("{} ({})", kind_label, row.ext)
                    };
                    ui.painter().text(
                        egui::pos2(row_col_type, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        type_str,
                        egui::FontId::proportional(12.0),
                        text_secondary(dark),
                    );
                }
                if show_length || row.is_dir {
                    ui.painter().text(
                        egui::pos2(row_col_size, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format_size(row.length),
                        egui::FontId::monospace(11.5),
                        if row.is_dir { text_secondary(dark) } else { cool_color(dark) },
                    );
                }
                if show_crc32 && !row.is_dir {
                    ui.painter().text(
                        egui::pos2(row_col_crc, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{:08X}", row.crc32),
                        egui::FontId::monospace(11.5),
                        text_muted(dark),
                    );
                }

                if !read_only
                    && active_drag.is_none()
                    && (resp.drag_started_by(egui::PointerButton::Primary)
                        || (resp.dragged_by(egui::PointerButton::Primary) && resp.drag_delta().length_sq() > 1.0))
                {
                    *start_drag_row = Some((row.full_path.clone(), row.is_dir));
                }
                if resp.clicked() || resp.double_clicked() {
                    click_event = Some((fpos, row.full_path.clone(), resp.double_clicked()));
                }
                attach_row_context_menu(&resp, row, &self.selected, read_only, lang, actions);
            }
        });

        if let Some((fpos, path, dbl)) = click_event {
            self.handle_selection_click(ui, filtered_indices, fpos, &path, dbl, actions);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_icon_grid_view(
        &mut self,
        ui: &mut egui::Ui,
        filtered_indices: &[usize],
        card_w: f32,
        card_h: f32,
        icon_sz: f32,
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
        dark: bool,
        active_drag: &Option<ExplorerDragPayload>,
        ptr_pos: Option<egui::Pos2>,
        drop_target: &mut Option<String>,
        start_drag_row: &mut Option<(String, bool)>,
        actions: &mut Vec<DirAction>,
    ) {
        let gap = 8.0_f32;
        let avail_w = ui.available_width().max(card_w);
        let cols = ((avail_w + gap) / (card_w + gap)).floor().max(1.0) as usize;
        let extra_w = ((avail_w - (cols as f32 * card_w + (cols.saturating_sub(1) as f32) * gap)) / cols as f32).clamp(0.0, 44.0);
        let eff_card_w = card_w + extra_w;
        let total_rows = filtered_indices.len().div_ceil(cols);

        let mut click_event: Option<(usize, String, bool)> = None;
        let rows_snapshot = &self.rows;

        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show_rows(ui, card_h + gap, total_rows, |ui, r_range| {
            for grid_r in r_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let start = grid_r * cols;
                    let end = (start + cols).min(filtered_indices.len());
                    for fpos in start..end {
                        let row = &rows_snapshot[filtered_indices[fpos]];
                        let is_selected = self.selected.contains(&row.full_path);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(eff_card_w, card_h), Sense::click_and_drag());
                        let is_drop_hot = row.is_dir
                            && active_drag
                                .as_ref()
                                .is_some_and(|p| is_valid_drop_folder(&p.items, &row.full_path))
                            && ptr_pos.is_some_and(|pt| rect.contains(pt));
                        if is_drop_hot {
                            *drop_target = Some(row.full_path.clone());
                        }
                        let bg = if is_drop_hot || is_selected {
                            if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) }
                        } else if resp.hovered() {
                            if dark { HL_HOVER } else { LT_HOVER }
                        } else if dark {
                            HL_PANEL
                        } else {
                            LT_PANEL
                        };
                        let stroke_c = if is_drop_hot || is_selected {
                            accent_color(dark)
                        } else if resp.hovered() {
                            border_color(dark)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
                        if stroke_c != Color32::TRANSPARENT {
                            ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_c), egui::StrokeKind::Inside);
                        }

                        // Checkbox dot when selected/hovered
                        if is_selected || resp.hovered() {
                            let cbox = egui::Rect::from_min_size(egui::pos2(rect.left() + 6.0, rect.top() + 6.0), Vec2::splat(13.0));
                            ui.painter().rect_filled(
                                cbox,
                                CornerRadius::same(2),
                                if is_selected { accent_color(dark) } else if dark { HL_WELL } else { LT_WELL },
                            );
                            ui.painter().rect_stroke(cbox, CornerRadius::same(2), Stroke::new(1.0_f32, if is_selected { accent_color(dark) } else { border_color(dark) }), egui::StrokeKind::Inside);
                        }

                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + 14.0 + icon_sz * 0.5),
                            Vec2::splat(icon_sz),
                        );
                        icons.paint_entry(ui.painter(), &row.name, row.icon, icon_rect, dark);

                        let label_top = icon_rect.bottom() + 6.0;
                        let label_max_h = (rect.bottom() - 18.0 - label_top).max(16.0);
                        let label_color = if is_selected { accent_color(dark) } else { text_primary(dark) };
                        let mut job = egui::text::LayoutJob::simple(
                            row.name.clone(),
                            egui::FontId::proportional(11.8),
                            label_color,
                            eff_card_w - 10.0,
                        );
                        job.halign = egui::Align::Center;
                        job.wrap.max_rows = 2;
                        job.wrap.break_anywhere = true;
                        let galley = ui.ctx().fonts(|f| f.layout_job(job));
                        let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 5.0, label_top),
                            egui::pos2(rect.right() - 5.0, label_top + label_max_h),
                        ));
                        clipped.galley(
                            egui::pos2(rect.center().x, label_top + 1.0),
                            galley,
                            label_color,
                        );

                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.bottom() - 10.0),
                            egui::Align2::CENTER_CENTER,
                            format_size(row.length),
                            egui::FontId::monospace(10.0),
                            if row.is_dir { text_muted(dark) } else { cool_color(dark) },
                        );

                        if !read_only
                            && active_drag.is_none()
                            && (resp.drag_started_by(egui::PointerButton::Primary)
                                || (resp.dragged_by(egui::PointerButton::Primary) && resp.drag_delta().length_sq() > 1.0))
                        {
                            *start_drag_row = Some((row.full_path.clone(), row.is_dir));
                        }
                        if resp.clicked() || resp.double_clicked() {
                            click_event = Some((fpos, row.full_path.clone(), resp.double_clicked()));
                        }
                        attach_row_context_menu(&resp, row, &self.selected, read_only, lang, actions);
                        resp.on_hover_text(format!("{}  ({})", row.name, format_size(row.length)));
                    }
                });
                ui.add_space(gap);
            }
        });

        if let Some((fpos, path, dbl)) = click_event {
            self.handle_selection_click(ui, filtered_indices, fpos, &path, dbl, actions);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tile_grid_view(
        &mut self,
        ui: &mut egui::Ui,
        filtered_indices: &[usize],
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
        dark: bool,
        active_drag: &Option<ExplorerDragPayload>,
        ptr_pos: Option<egui::Pos2>,
        drop_target: &mut Option<String>,
        start_drag_row: &mut Option<(String, bool)>,
        actions: &mut Vec<DirAction>,
    ) {
        let gap = 8.0_f32;
        let card_w = 248.0_f32;
        let card_h = 58.0_f32;
        let avail_w = ui.available_width().max(card_w);
        let cols = ((avail_w + gap) / (card_w + gap)).floor().max(1.0) as usize;
        let actual_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(200.0);
        let total_rows = filtered_indices.len().div_ceil(cols);

        let mut click_event: Option<(usize, String, bool)> = None;
        let rows_snapshot = &self.rows;

        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show_rows(ui, card_h + gap, total_rows, |ui, r_range| {
            for grid_r in r_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let start = grid_r * cols;
                    let end = (start + cols).min(filtered_indices.len());
                    for fpos in start..end {
                        let row = &rows_snapshot[filtered_indices[fpos]];
                        let is_selected = self.selected.contains(&row.full_path);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(actual_w, card_h), Sense::click_and_drag());
                        let is_drop_hot = row.is_dir
                            && active_drag
                                .as_ref()
                                .is_some_and(|p| is_valid_drop_folder(&p.items, &row.full_path))
                            && ptr_pos.is_some_and(|pt| rect.contains(pt));
                        if is_drop_hot {
                            *drop_target = Some(row.full_path.clone());
                        }

                        let bg = if is_drop_hot || is_selected {
                            if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) }
                        } else if resp.hovered() {
                            if dark { HL_HOVER } else { LT_HOVER }
                        } else if dark {
                            HL_PANEL
                        } else {
                            LT_PANEL
                        };
                        let border = if is_drop_hot || is_selected { accent_color(dark) } else { border_color(dark) };
                        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
                        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

                        let icon_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 10.0, rect.top() + 9.0),
                            Vec2::splat(40.0),
                        );
                        icons.paint_entry(ui.painter(), &row.name, row.icon, icon_rect, dark);

                        let tx = icon_rect.right() + 10.0;
                        let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                            egui::pos2(tx, rect.top()),
                            egui::pos2(rect.right() - 8.0, rect.bottom()),
                        ));
                        clipped.text(
                            egui::pos2(tx, rect.top() + 11.0),
                            egui::Align2::LEFT_TOP,
                            &row.name,
                            egui::FontId::proportional(13.0),
                            if is_selected { accent_color(dark) } else { text_primary(dark) },
                        );
                        let kind_label = row.icon.label(lang);
                        let meta = if row.is_dir {
                            format!("{kind_label}  |  {}", format_size(row.length))
                        } else if row.ext.is_empty() {
                            format!("{kind_label}  |  {}", format_size(row.length))
                        } else {
                            format!("{} ({})  |  {}", kind_label, row.ext, format_size(row.length))
                        };
                        clipped.text(
                            egui::pos2(tx, rect.top() + 31.0),
                            egui::Align2::LEFT_TOP,
                            meta,
                            egui::FontId::monospace(11.0),
                            if row.is_dir { text_secondary(dark) } else { cool_color(dark) },
                        );

                        if !read_only
                            && active_drag.is_none()
                            && (resp.drag_started_by(egui::PointerButton::Primary)
                                || (resp.dragged_by(egui::PointerButton::Primary) && resp.drag_delta().length_sq() > 1.0))
                        {
                            *start_drag_row = Some((row.full_path.clone(), row.is_dir));
                        }
                        if resp.clicked() || resp.double_clicked() {
                            click_event = Some((fpos, row.full_path.clone(), resp.double_clicked()));
                        }
                        attach_row_context_menu(&resp, row, &self.selected, read_only, lang, actions);
                    }
                });
                ui.add_space(gap);
            }
        });

        if let Some((fpos, path, dbl)) = click_event {
            self.handle_selection_click(ui, filtered_indices, fpos, &path, dbl, actions);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_compact_list_view(
        &mut self,
        ui: &mut egui::Ui,
        filtered_indices: &[usize],
        col_w: f32,
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
        dark: bool,
        active_drag: &Option<ExplorerDragPayload>,
        ptr_pos: Option<egui::Pos2>,
        drop_target: &mut Option<String>,
        start_drag_row: &mut Option<(String, bool)>,
        actions: &mut Vec<DirAction>,
    ) {
        let gap = 6.0_f32;
        let row_h = 26.0_f32;
        let avail_w = ui.available_width().max(col_w);
        let cols = ((avail_w + gap) / (col_w + gap)).floor().max(1.0) as usize;
        let actual_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(160.0);
        let total_rows = filtered_indices.len().div_ceil(cols);

        let mut click_event: Option<(usize, String, bool)> = None;
        let rows_snapshot = &self.rows;

        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show_rows(ui, row_h + 2.0, total_rows, |ui, r_range| {
            for grid_r in r_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let start = grid_r * cols;
                    let end = (start + cols).min(filtered_indices.len());
                    for fpos in start..end {
                        let row = &rows_snapshot[filtered_indices[fpos]];
                        let is_selected = self.selected.contains(&row.full_path);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(actual_w, row_h), Sense::click_and_drag());
                        let is_drop_hot = row.is_dir
                            && active_drag
                                .as_ref()
                                .is_some_and(|p| is_valid_drop_folder(&p.items, &row.full_path))
                            && ptr_pos.is_some_and(|pt| rect.contains(pt));
                        if is_drop_hot {
                            *drop_target = Some(row.full_path.clone());
                        }
                        if is_drop_hot {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(3),
                                if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) },
                            );
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(3),
                                Stroke::new(1.5_f32, accent_color(dark)),
                                egui::StrokeKind::Inside,
                            );
                        } else if is_selected {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(3),
                                if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) },
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(3),
                                if dark { HL_HOVER } else { LT_HOVER },
                            );
                        }

                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.left() + 14.0, rect.center().y),
                            Vec2::splat(18.0),
                        );
                        icons.paint_entry(ui.painter(), &row.name, row.icon, icon_rect, dark);

                        let tx = icon_rect.right() + 7.0;
                        let size_reserve = 64.0;
                        let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                            egui::pos2(tx, rect.top()),
                            egui::pos2((rect.right() - size_reserve).max(tx + 24.0), rect.bottom()),
                        ));
                        clipped.text(
                            egui::pos2(tx, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &row.name,
                            egui::FontId::proportional(12.5),
                            if is_selected { accent_color(dark) } else { text_primary(dark) },
                        );
                        ui.painter().text(
                            egui::pos2(rect.right() - 6.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format_size(row.length),
                            egui::FontId::monospace(10.5),
                            text_muted(dark),
                        );

                        if !read_only
                            && active_drag.is_none()
                            && (resp.drag_started_by(egui::PointerButton::Primary)
                                || (resp.dragged_by(egui::PointerButton::Primary) && resp.drag_delta().length_sq() > 1.0))
                        {
                            *start_drag_row = Some((row.full_path.clone(), row.is_dir));
                        }
                        if resp.clicked() || resp.double_clicked() {
                            click_event = Some((fpos, row.full_path.clone(), resp.double_clicked()));
                        }
                        attach_row_context_menu(&resp, row, &self.selected, read_only, lang, actions);
                    }
                });
            }
        });

        if let Some((fpos, path, dbl)) = click_event {
            self.handle_selection_click(ui, filtered_indices, fpos, &path, dbl, actions);
        }
    }

    fn handle_selection_click(
        &mut self,
        ui: &egui::Ui,
        filtered_indices: &[usize],
        fpos: usize,
        full_path: &str,
        double_clicked: bool,
        actions: &mut Vec<DirAction>,
    ) {
        if double_clicked {
            actions.push(DirAction::OpenItem(full_path.to_string()));
            return;
        }
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ui.input(|i| i.modifiers.shift);
        if shift {
            let anchor = self.last_clicked_idx.unwrap_or(fpos).min(filtered_indices.len().saturating_sub(1));
            let lo = anchor.min(fpos);
            let hi = anchor.max(fpos);
            if !ctrl {
                self.selected.clear();
            }
            for &idx in &filtered_indices[lo..=hi] {
                self.selected.insert(self.rows[idx].full_path.clone());
            }
        } else if ctrl {
            if self.selected.contains(full_path) {
                self.selected.remove(full_path);
            } else {
                self.selected.insert(full_path.to_string());
            }
            self.last_clicked_idx = Some(fpos);
        } else {
            self.selected.clear();
            self.selected.insert(full_path.to_string());
            self.last_clicked_idx = Some(fpos);
        }
    }
}

fn attach_row_context_menu(
    resp: &egui::Response,
    row: &DirRow,
    selected: &BTreeSet<String>,
    read_only: bool,
    lang: AppLanguage,
    actions: &mut Vec<DirAction>,
) {
    let s = tr(lang);
    let es = lang.resolve() == AppLanguage::Spanish;
    resp.context_menu(|ui| {
        if selected.len() > 1 {
            let paths: Vec<String> = selected.iter().cloned().collect();
            let ext_lbl = if es {
                format!("Extraer a una carpeta... ({})", paths.len())
            } else {
                format!("Extract to Folder... ({})", paths.len())
            };
            if ui.button(ext_lbl).clicked() {
                actions.push(DirAction::ExtractSelected(paths.clone()));
                ui.close_menu();
            }
            if !read_only {
                let del_lbl = format!("{} ({})", s.dir_delete, paths.len());
                if ui.button(del_lbl).clicked() {
                    actions.push(DirAction::RemoveFiles(paths, true));
                    ui.close_menu();
                }
            }
        } else if row.is_dir {
            if ui.button(s.dir_open).clicked() {
                actions.push(DirAction::OpenItem(row.full_path.clone()));
                ui.close_menu();
            }
            if ui.button(s.tree_extract_dir).clicked() {
                actions.push(DirAction::ExtractDir(row.full_path.clone()));
                ui.close_menu();
            }
            if !read_only {
                if ui.button(s.tree_add_file).clicked() {
                    actions.push(DirAction::AddFilesToDir(row.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.tree_add_folder).clicked() {
                    actions.push(DirAction::AddDirToDir(row.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.tree_rename).clicked() {
                    actions.push(DirAction::RenameDir(row.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.tree_remove).clicked() {
                    actions.push(DirAction::RemoveDir(row.full_path.clone(), true));
                    ui.close_menu();
                }
            }
            if ui.button(s.dir_copy_path).clicked() {
                actions.push(DirAction::CopyPath(row.full_path.clone()));
                ui.close_menu();
            }
        } else {
            if ui.button(s.dir_open).clicked() {
                actions.push(DirAction::OpenItem(row.full_path.clone()));
                ui.close_menu();
            }
            if ui.button(s.dir_extract).clicked() {
                actions.push(DirAction::ExtractFile(row.full_path.clone()));
                ui.close_menu();
            }
            if !read_only {
                if ui.button(s.tree_properties).clicked() {
                    actions.push(DirAction::EditEntry(row.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.dir_rename).clicked() {
                    actions.push(DirAction::RenameFile(row.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.dir_delete).clicked() {
                    actions.push(DirAction::RemoveFiles(vec![row.full_path.clone()], true));
                    ui.close_menu();
                }
            }
            if ui.button(s.dir_copy_path).clicked() {
                actions.push(DirAction::CopyPath(row.full_path.clone()));
                ui.close_menu();
            }
            vcrypt_menu(ui, &row.full_path, read_only, lang, actions);
        }
    });
}

pub fn vcrypt_menu(
    ui: &mut egui::Ui,
    path: &str,
    read_only: bool,
    lang: AppLanguage,
    actions: &mut Vec<DirAction>,
) {
    if read_only {
        return;
    }
    let s = tr(lang);
    let lower = path.to_ascii_lowercase();
    let can_enc_ice = lower.ends_with(".txt") || lower.ends_with(".kv") || lower.ends_with(".nut");
    let can_dec_ice = lower.ends_with(".ctx") || lower.ends_with(".ekv") || lower.ends_with(".nuc");
    let can_enc_font = lower.ends_with(".ttf");
    let can_dec_font = lower.ends_with(".vfont");
    if can_enc_ice || can_dec_ice || can_enc_font || can_dec_font {
        ui.menu_button("VCrypt", |ui| {
            if can_enc_ice && ui.button(format!("{} (ICE)...", s.vcrypt_encrypt)).clicked() {
                actions.push(DirAction::VCryptIce {
                    path: path.to_string(),
                    encrypt: true,
                });
                ui.close_menu();
            }
            if can_dec_ice && ui.button(format!("{} (ICE)...", s.vcrypt_decrypt)).clicked() {
                actions.push(DirAction::VCryptIce {
                    path: path.to_string(),
                    encrypt: false,
                });
                ui.close_menu();
            }
            if can_enc_font && ui.button(format!("{} (VFont)", s.vcrypt_encrypt)).clicked() {
                actions.push(DirAction::VCryptFont {
                    path: path.to_string(),
                    encrypt: true,
                });
                ui.close_menu();
            }
            if can_dec_font && ui.button(format!("{} (VFont)", s.vcrypt_decrypt)).clicked() {
                actions.push(DirAction::VCryptFont {
                    path: path.to_string(),
                    encrypt: false,
                });
                ui.close_menu();
            }
        });
    }
}

fn row_from_entry(path: &str, entry: &Entry) -> DirRow {
    let name = path.rsplit('/').next().unwrap_or(path).to_string();
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_uppercase())
        .unwrap_or_default();
    let icon = IconKind::from_extension(&name);
    DirRow {
        name,
        full_path: path.to_string(),
        is_dir: false,
        icon,
        ext,
        length: entry.length,
        crc32: entry.crc32,
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn decode_addon_media(ctx: &egui::Context, path: &str, bytes: &[u8]) -> Option<AddonMedia> {
    let low = path.to_ascii_lowercase();
    if low.ends_with(".gif") {
        if let Ok(dec) = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)) {
            let mut frames_out = Vec::new();
            for (fi, frame_res) in dec.into_frames().take(180).enumerate() {
                let Ok(frame) = frame_res else { break };
                let (num, den) = frame.delay().numer_denom_ms();
                let ms = if den == 0 { 80 } else { (num / den).max(20) };
                let delay_secs = (ms as f32) / 1000.0;
                let buf = frame.into_buffer();
                let (w, h) = (buf.width() as usize, buf.height() as usize);
                if w > 0 && h > 0 {
                    let tex = ctx.load_texture(
                        format!("addonvideo_{path}_{fi}"),
                        ColorImage::from_rgba_unmultiplied([w, h], buf.as_raw()),
                        TextureOptions::LINEAR,
                    );
                    frames_out.push(GifFrameTex { tex, delay_secs });
                }
            }
            if frames_out.len() > 1 {
                return Some(AddonMedia::AnimatedGif {
                    frames: frames_out,
                    frame_idx: 0,
                    elapsed_secs: 0.0,
                });
            } else if let Some(single) = frames_out.into_iter().next() {
                return Some(AddonMedia::Static(single.tex));
            }
        }
    }
    let rgba = if low.ends_with(".vtf") {
        let vtf = Vtf::parse(bytes).ok()?;
        let data = vtf.get_image_rgba8888(0, 0, 0, 0).ok()?;
        let (w, h, _) = vtf.mip_dimensions(0);
        let (w, h) = (w as usize, h as usize);
        if w == 0 || h == 0 || data.len() < w * h * 4 {
            return None;
        }
        return Some(AddonMedia::Static(ctx.load_texture(
            format!("addonimage_{path}"),
            ColorImage::from_rgba_unmultiplied([w, h], &data[..w * h * 4]),
            TextureOptions::LINEAR,
        )));
    } else {
        image::load_from_memory(bytes).ok()?.to_rgba8()
    };
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    if w == 0 || h == 0 {
        return None;
    }
    Some(AddonMedia::Static(ctx.load_texture(
        format!("addonimage_{path}"),
        ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw()),
        TextureOptions::LINEAR,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_drop_folder_supports_multi_drag_and_blocks_self_descendants() {
        let items = vec![
            ("materials/a.vtf".to_string(), false),
            ("materials/sub".to_string(), true),
        ];
        assert!(is_valid_drop_folder(&items, "materials/target"));
        assert!(!is_valid_drop_folder(&items, "materials/sub"));
        assert!(!is_valid_drop_folder(&items, "materials/sub/nested"));

        let same_parent_only = vec![("materials/a.vtf".to_string(), false)];
        assert!(!is_valid_drop_folder(&same_parent_only, "materials"));
        assert!(is_valid_drop_folder(&same_parent_only, ""));
    }

    #[test]
    fn ctrl_click_multi_select_and_drag_to_folder_moves_all_selected() {
        let ctx = egui::Context::default();
        let icons = IconAtlas::new(&ctx);
        let mut preview = DirPreview::new();
        preview.rows = vec![
            DirRow {
                name: "sub".into(),
                full_path: "materials/sub".into(),
                is_dir: true,
                icon: IconKind::Folder,
                ext: String::new(),
                length: 0,
                crc32: 0,
            },
            DirRow {
                name: "a.vtf".into(),
                full_path: "materials/a.vtf".into(),
                is_dir: false,
                icon: IconKind::Texture,
                ext: "VTF".into(),
                length: 128,
                crc32: 1,
            },
            DirRow {
                name: "b.vtf".into(),
                full_path: "materials/b.vtf".into(),
                is_dir: false,
                icon: IconKind::Texture,
                ext: "VTF".into(),
                length: 128,
                crc32: 2,
            },
        ];
        preview.current_path = "materials".into();
        preview.apply_sort();

        let mut vm = DirViewMode::Details;
        let filter = crate::tree::ExplorerFilterSet::default();
        let mut folder_center = egui::Pos2::ZERO;
        let mut row_a_center = egui::Pos2::ZERO;
        let mut row_b_center = egui::Pos2::ZERO;

        let sim_time = std::cell::Cell::new(1.0_f64);
        let run_frame = |mut raw: egui::RawInput, pv: &mut DirPreview, vm: &mut DirViewMode| -> (Vec<DirAction>, Vec<(String, egui::Pos2)>) {
            let t = sim_time.get() + 0.04;
            sim_time.set(t);
            raw.time = Some(t);
            raw.focused = true;
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)));
            let mut out_actions = Vec::new();
            let out = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    out_actions = pv.ui(ui, &mut String::new(), &filter, vm, false, AppLanguage::English, &icons);
                });
            });
            fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
                match shape {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos)),
                    egui::Shape::Vec(v) => {
                        for s in v {
                            collect_texts(s, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut hits = Vec::new();
            for cs in &out.shapes {
                collect_texts(&cs.shape, &mut hits);
            }
            (out_actions, hits)
        };

        // Frame 0 & Frame 1: measure exact painted coordinates of "sub", "a.vtf", "b.vtf"
        let _ = run_frame(egui::RawInput::default(), &mut preview, &mut vm);
        let (_, text_hits) = run_frame(egui::RawInput::default(), &mut preview, &mut vm);
        for (txt, pos) in &text_hits {
            if txt == "sub" {
                folder_center = egui::pos2(pos.x + 8.0, pos.y + 4.0);
            } else if txt == "a.vtf" {
                row_a_center = egui::pos2(pos.x + 8.0, pos.y + 4.0);
            } else if txt == "b.vtf" {
                row_b_center = egui::pos2(pos.x + 8.0, pos.y + 4.0);
            }
        }
        assert_ne!(folder_center, egui::Pos2::ZERO, "folder row not painted in {:?}", text_hits);
        assert_ne!(row_a_center, egui::Pos2::ZERO, "a.vtf row not painted in {:?}", text_hits);
        assert_ne!(row_b_center, egui::Pos2::ZERO, "b.vtf row not painted in {:?}", text_hits);

        preview.selected.clear();
        let ctrl_mod = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let mut click_acts = Vec::new();
        // Click a.vtf, then Ctrl+Click b.vtf (advance >0.8s between separate clicks)
        for (pos, m) in [(row_a_center, egui::Modifiers::NONE), (row_b_center, ctrl_mod)] {
            sim_time.set(sim_time.get() + 0.8);
            let mut pm = egui::RawInput::default();
            pm.modifiers = m;
            pm.events.push(egui::Event::PointerMoved(pos));
            let _ = run_frame(pm, &mut preview, &mut vm);
            let mut r1 = egui::RawInput::default();
            r1.modifiers = m;
            r1.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: m });
            let _ = run_frame(r1, &mut preview, &mut vm);
            let mut r2 = egui::RawInput::default();
            r2.modifiers = m;
            r2.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: m });
            let (a, _) = run_frame(r2, &mut preview, &mut vm);
            click_acts.extend(a);
        }
        assert_eq!(preview.selected.len(), 2, "Ctrl+Click must keep both VTF entries selected (row_a={row_a_center:?}, row_b={row_b_center:?}, sel={:?}, acts={:?})", preview.selected, click_acts);

        // Now drag from b.vtf to sub/ folder and drop
        let mut d_hover = egui::RawInput::default();
        d_hover.events.push(egui::Event::PointerMoved(row_b_center));
        let _ = run_frame(d_hover, &mut preview, &mut vm);

        let mut d_press = egui::RawInput::default();
        d_press.events.push(egui::Event::PointerButton { pos: row_b_center, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        let _ = run_frame(d_press, &mut preview, &mut vm);

        let mut d_move1 = egui::RawInput::default();
        d_move1.events.push(egui::Event::PointerMoved(egui::pos2(row_b_center.x + 12.0, row_b_center.y - 4.0)));
        let _ = run_frame(d_move1, &mut preview, &mut vm);

        let mut d_move2 = egui::RawInput::default();
        d_move2.events.push(egui::Event::PointerMoved(folder_center));
        let _ = run_frame(d_move2, &mut preview, &mut vm);

        let mut d_release = egui::RawInput::default();
        d_release.events.push(egui::Event::PointerButton { pos: folder_center, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        let (acts, _) = run_frame(d_release, &mut preview, &mut vm);

        assert!(
            acts.iter().any(|a| matches!(a, DirAction::MoveEntries { src_paths, dst_dir } if src_paths.len() == 2 && dst_dir == "materials/sub")),
            "Dragging 2 Ctrl-selected VTFs onto folder must emit DirAction::MoveEntries, got: {:?}",
            acts
        );
    }
}
