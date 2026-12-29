use crate::dir_preview::{
    clear_drag_payload, format_size, is_valid_drop_folder, paint_drag_ghost_card, read_drag_payload,
    vcrypt_menu, write_drag_payload, DirAction, ExplorerDragPayload,
};
use crate::i18n::tr;
use crate::icons::{IconAtlas, IconKind};
use crate::options::AppLanguage;
use crate::theme::{accent_color, cool_color, text_muted, text_primary, HL_ACCENT_SOFT, HL_HOVER, LT_HOVER};
use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use vpkedit_core::PackFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExplorerFormat {
    Vtf,
    Text,
    Vmt,
    Dll,
    Res,
    Model3D,
    Audio,
    Bsp,
    Bin,
}

impl ExplorerFormat {
    pub const ALL_FORMATS: &'static [ExplorerFormat] = &[
        ExplorerFormat::Vtf,
        ExplorerFormat::Text,
        ExplorerFormat::Vmt,
        ExplorerFormat::Dll,
        ExplorerFormat::Res,
        ExplorerFormat::Model3D,
        ExplorerFormat::Audio,
        ExplorerFormat::Bsp,
        ExplorerFormat::Bin,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vtf => "VTF",
            Self::Text => "TEXT",
            Self::Vmt => "VMT",
            Self::Dll => "DLL",
            Self::Res => "RES",
            Self::Model3D => "3D",
            Self::Audio => "AUDIO",
            Self::Bsp => "BSP",
            Self::Bin => "BIN",
        }
    }

    pub fn matches_file(self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        let kind = IconKind::from_extension(&lower);
        match self {
            Self::Vtf => matches!(kind, IconKind::Texture),
            Self::Text => matches!(kind, IconKind::Script),
            Self::Vmt => matches!(kind, IconKind::Material),
            Self::Dll => lower.ends_with(".dll"),
            Self::Res => matches!(kind, IconKind::Res),
            Self::Model3D => matches!(kind, IconKind::Model),
            Self::Audio => matches!(kind, IconKind::Audio),
            Self::Bsp => matches!(kind, IconKind::Map),
            Self::Bin => {
                !matches!(
                    kind,
                    IconKind::Texture
                        | IconKind::Script
                        | IconKind::Material
                        | IconKind::Res
                        | IconKind::Model
                        | IconKind::Audio
                        | IconKind::Map
                ) && !lower.ends_with(".dll")
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExplorerFilterSet {
    pub active: BTreeSet<ExplorerFormat>,
}

impl ExplorerFilterSet {
    pub fn is_all(&self) -> bool {
        self.active.is_empty()
    }

    pub fn clear_all(&mut self) {
        self.active.clear();
    }

    pub fn toggle(&mut self, fmt: ExplorerFormat) {
        if !self.active.remove(&fmt) {
            self.active.insert(fmt);
        }
    }

    pub fn contains(&self, fmt: ExplorerFormat) -> bool {
        self.active.contains(&fmt)
    }

    pub fn matches_file(&self, name: &str) -> bool {
        if self.active.is_empty() {
            return true;
        }
        self.active.iter().any(|f| f.matches_file(name))
    }
}

#[derive(Default, Clone)]
pub struct TreeNode {
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub size: u64,
    pub dirs: BTreeMap<String, TreeNode>,
    pub files: BTreeMap<String, TreeNode>,
}

impl TreeNode {
    pub fn insert(&mut self, full_path: &str, size: u64) {
        let parts: Vec<&str> = full_path.split('/').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return;
        }
        let mut cur = self;
        let mut accum = String::new();
        for (idx, part) in parts.iter().enumerate() {
            if !accum.is_empty() {
                accum.push('/');
            }
            accum.push_str(part);
            let is_last = idx + 1 == parts.len();
            if is_last {
                cur.files.insert(
                    (*part).to_string(),
                    TreeNode {
                        name: (*part).to_string(),
                        full_path: accum.clone(),
                        is_dir: false,
                        size,
                        ..Default::default()
                    },
                );
            } else {
                cur = cur.dirs.entry((*part).to_string()).or_insert_with(|| TreeNode {
                    name: (*part).to_string(),
                    full_path: accum.clone(),
                    is_dir: true,
                    ..Default::default()
                });
            }
        }
    }

    pub fn recompute_sizes(&mut self) -> u64 {
        if !self.is_dir {
            return self.size;
        }
        let mut sum = 0u64;
        for d in self.dirs.values_mut() {
            sum = sum.saturating_add(d.recompute_sizes());
        }
        for f in self.files.values() {
            sum = sum.saturating_add(f.size);
        }
        self.size = sum;
        sum
    }

    pub fn find_dir(&self, dir_path: &str) -> Option<&TreeNode> {
        if dir_path.is_empty() {
            return Some(self);
        }
        let mut cur = self;
        for part in dir_path.split('/').filter(|p| !p.is_empty()) {
            cur = cur.dirs.get(part)?;
        }
        Some(cur)
    }

    pub fn total_files(&self) -> usize {
        if !self.is_dir {
            return 1;
        }
        self.files.len() + self.dirs.values().map(|d| d.total_files()).sum::<usize>()
    }

    pub fn has_path(&self, path: &str) -> bool {
        if path.is_empty() {
            return true;
        }
        if self.find_dir(path).is_some() {
            return true;
        }
        let (parent, fname) = match path.rsplit_once('/') {
            Some((p, f)) => (p, f),
            None => ("", path),
        };
        self.find_dir(parent)
            .map(|d| d.files.contains_key(fname))
            .unwrap_or(false)
    }

    fn matches_filter(&self, words: &[String], fmt_filter: &ExplorerFilterSet) -> bool {
        if !self.is_dir {
            if !fmt_filter.matches_file(&self.name) {
                return false;
            }
            if words.is_empty() {
                return true;
            }
            let lower = self.full_path.to_ascii_lowercase();
            return words.iter().all(|w| lower.contains(w));
        }
        self.dirs.values().any(|d| d.matches_filter(words, fmt_filter))
            || self.files.values().any(|f| f.matches_filter(words, fmt_filter))
    }
}

pub struct EntryTree {
    pub root: TreeNode,
    pub selected_path: Option<String>,
    pub dragging_entry: Option<(String, bool)>,
}

impl EntryTree {
    pub fn new() -> Self {
        Self {
            root: TreeNode {
                is_dir: true,
                ..Default::default()
            },
            selected_path: None,
            dragging_entry: None,
        }
    }

    pub fn rebuild(&mut self, pack: &PackFile) {
        let mut root = TreeNode {
            name: pack.truncated_filename(),
            full_path: String::new(),
            is_dir: true,
            ..Default::default()
        };
        for (path, entry) in pack.entries() {
            root.insert(path, entry.length);
        }
        root.recompute_sizes();
        self.root = root;
    }

    pub fn clear(&mut self) {
        self.root = TreeNode {
            is_dir: true,
            ..Default::default()
        };
        self.selected_path = None;
        self.dragging_entry = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        search_query: &str,
        fmt_filter: &ExplorerFilterSet,
        hide_icons: bool,
        read_only: bool,
        lang: AppLanguage,
        icons: &IconAtlas,
    ) -> (Option<String>, Vec<DirAction>) {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        let mut clicked_path = None;
        let mut actions = Vec::new();
        let words: Vec<String> = search_query
            .split_whitespace()
            .map(|w| w.to_ascii_lowercase())
            .collect();

        let ptr_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let active_drag = if read_only { None } else { self.dragging_entry.clone() };
        let external_drag = if !read_only && active_drag.is_none() {
            read_drag_payload(ui.ctx())
        } else {
            None
        };
        let mut drop_target: Option<String> = None;

        egui::ScrollArea::both()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
            if self.root.name.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(s.empty_tree_hint).size(12.0).color(text_muted(dark)));
                return;
            }
            let root_sel = self.selected_path.as_deref() == Some("");
            let root_drop_hot = if let Some((ref src_path, _)) = active_drag {
                let src_parent = src_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                !src_parent.is_empty() && ptr_pos.map(|p| ui.available_rect_before_wrap().contains(p)).unwrap_or(false)
            } else if let Some(ref ext) = external_drag {
                is_valid_drop_folder(&ext.items, "")
                    && ptr_pos.map(|p| ui.available_rect_before_wrap().contains(p)).unwrap_or(false)
            } else {
                false
            };
            let root_resp = draw_tree_item_row(
                ui,
                &self.root.name,
                IconKind::Pack,
                Some(self.root.size),
                true,
                root_sel,
                hide_icons,
                true,
                root_drop_hot,
                icons,
            );
            let can_drop_root = if let Some((ref src_path, _)) = active_drag {
                let src_parent = src_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                !src_parent.is_empty()
            } else if let Some(ref ext) = external_drag {
                is_valid_drop_folder(&ext.items, "")
            } else {
                false
            };
            if can_drop_root && ptr_pos.map(|p| root_resp.rect.contains(p)).unwrap_or(false) {
                drop_target = Some(String::new());
                ui.painter().rect_stroke(
                    root_resp.rect,
                    CornerRadius::same(4),
                    Stroke::new(1.5_f32, accent_color(dark)),
                    egui::StrokeKind::Inside,
                );
            }
            if root_resp.clicked() {
                self.selected_path = Some(String::new());
                clicked_path = Some(String::new());
            }
            root_resp.context_menu(|ui| {
                if ui.button(s.menu_extract_all).clicked() {
                    actions.push(DirAction::ExtractDir(String::new()));
                    ui.close_menu();
                }
                if !read_only {
                    if ui.button(s.tree_add_file).clicked() {
                        actions.push(DirAction::AddFilesToDir(String::new()));
                        ui.close_menu();
                    }
                    if ui.button(s.tree_add_folder).clicked() {
                        actions.push(DirAction::AddDirToDir(String::new()));
                        ui.close_menu();
                    }
                }
            });

            render_children(
                ui,
                &self.root,
                &words,
                fmt_filter,
                hide_icons,
                read_only,
                lang,
                icons,
                &mut self.selected_path,
                &mut clicked_path,
                &mut actions,
                &mut self.dragging_entry,
                &active_drag,
                &external_drag,
                ptr_pos,
                &mut drop_target,
            );
        });

        if let Some((ref src_path, is_dir)) = self.dragging_entry {
            write_drag_payload(
                ui.ctx(),
                ExplorerDragPayload {
                    items: vec![(src_path.clone(), is_dir)],
                    from_tree: true,
                },
            );
            if ui.input(|i| i.pointer.primary_down()) {
                ui.ctx().request_repaint();
                let fname = src_path.rsplit('/').next().unwrap_or(src_path);
                paint_drag_ghost_card(ui.ctx(), fname, drop_target.as_deref(), dark);
            } else {
                clear_drag_payload(ui.ctx());
                let _ = ui
                    .ctx()
                    .animate_bool_with_time(ui.make_persistent_id("tsedit_drag_lift"), false, 0.12);
                let src = self.dragging_entry.take().map(|(s, _)| s);
                if let (Some(src_path), Some(dst_dir)) = (src, drop_target) {
                    actions.push(DirAction::MoveEntry { src_path, dst_dir });
                }
            }
        } else if let Some(ext) = external_drag {
            if !ui.input(|i| i.pointer.primary_down()) {
                if let Some(dst_dir) = drop_target {
                    clear_drag_payload(ui.ctx());
                    let _ = ui
                        .ctx()
                        .animate_bool_with_time(ui.make_persistent_id("tsedit_drag_lift"), false, 0.12);
                    let src_paths: Vec<String> = ext.items.into_iter().map(|(p, _)| p).collect();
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
        } else {
            let _ = ui
                .ctx()
                .animate_bool_with_time(ui.make_persistent_id("tree_drag_lift"), false, 0.12);
        }

        (clicked_path, actions)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tree_item_row(
    ui: &mut egui::Ui,
    label: &str,
    icon_kind: IconKind,
    size_bytes: Option<u64>,
    is_dir: bool,
    selected: bool,
    hide_icons: bool,
    bold: bool,
    drop_hot: bool,
    icons: &IconAtlas,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let height = if hide_icons { 22.0 } else { 27.0 };
    let desired_w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, height), Sense::click_and_drag());

    if drop_hot {
        let bg = if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.5_f32, accent_color(dark)), egui::StrokeKind::Inside);
    } else if selected {
        let bg = if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + 1.0, rect.top() + 4.0),
                Vec2::new(2.5, rect.height() - 8.0),
            ),
            CornerRadius::same(1),
            accent_color(dark),
        );
    } else if resp.hovered() {
        let hover = if dark { HL_HOVER } else { LT_HOVER };
        ui.painter().rect_filled(rect, CornerRadius::same(4), hover);
    }

    let mut x = rect.left() + 7.0;
    if !hide_icons {
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(x + 10.0, rect.center().y),
            Vec2::splat(20.0),
        );
        icons.paint_entry(ui.painter(), label, icon_kind, icon_rect, dark);
        x += 25.0;
    }

    let size_text = size_bytes.filter(|_| is_dir).map(format_size);
    let size_reserve = if size_text.is_some() && rect.width() > 155.0 {
        66.0
    } else {
        8.0
    };
    let max_label_x = (rect.right() - size_reserve).max(x + 24.0);
    let color = if selected {
        accent_color(dark)
    } else {
        text_primary(dark)
    };
    let font = if bold || selected {
        egui::FontId::proportional(13.0)
    } else {
        egui::FontId::proportional(12.5)
    };
    let clipped = ui.painter().with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(x, rect.top()),
        egui::pos2(max_label_x, rect.bottom()),
    ));
    clipped.text(
        egui::pos2(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        color,
    );

    if let Some(ref sz) = size_text {
        if rect.width() > 155.0 {
            ui.painter().text(
                egui::pos2(rect.right() - 6.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sz,
                egui::FontId::monospace(10.5),
                if selected { cool_color(dark) } else { text_muted(dark) },
            );
        }
    }

    if let Some(bytes) = size_bytes {
        resp.on_hover_text(format!("{label}  ({})", format_size(bytes)))
    } else {
        resp
    }
}

#[allow(clippy::too_many_arguments)]
fn render_children(
    ui: &mut egui::Ui,
    node: &TreeNode,
    words: &[String],
    fmt_filter: &ExplorerFilterSet,
    hide_icons: bool,
    read_only: bool,
    lang: AppLanguage,
    icons: &IconAtlas,
    selected: &mut Option<String>,
    clicked_path: &mut Option<String>,
    actions: &mut Vec<DirAction>,
    dragging_entry: &mut Option<(String, bool)>,
    active_drag: &Option<(String, bool)>,
    external_drag: &Option<ExplorerDragPayload>,
    ptr_pos: Option<egui::Pos2>,
    drop_target: &mut Option<String>,
) {
    let s = tr(lang);
    for dir in node.dirs.values() {
        if !dir.matches_filter(words, fmt_filter) {
            continue;
        }
        let is_sel = selected.as_deref() == Some(dir.full_path.as_str());
        let id = ui.make_persistent_id(("tree_dir", &dir.full_path));
        let header = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            id,
            !words.is_empty() || !fmt_filter.is_all(),
        );
        let is_open = header.is_open();
        let folder_icon = if is_open { IconKind::FolderOpen } else { IconKind::Folder };

        let valid_drop = if let Some((ref src_path, src_is_dir)) = active_drag {
            let src_parent = src_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
            src_path != &dir.full_path
                && src_parent != dir.full_path.as_str()
                && !(*src_is_dir && dir.full_path.starts_with(&format!("{src_path}/")))
        } else if let Some(ref ext) = external_drag {
            is_valid_drop_folder(&ext.items, &dir.full_path)
        } else {
            false
        };

        header
            .show_header(ui, |ui| {
                let hdr_rect = ui.available_rect_before_wrap();
                let is_drop_hot = valid_drop
                    && ptr_pos
                        .map(|p| hdr_rect.contains(p))
                        .unwrap_or(false);
                let is_drag_src = active_drag.as_ref().map(|(s, _)| s == &dir.full_path).unwrap_or(false);
                let resp = draw_tree_item_row(
                    ui,
                    &dir.name,
                    folder_icon,
                    Some(dir.size),
                    true,
                    is_sel,
                    hide_icons,
                    true,
                    is_drop_hot,
                    icons,
                );
                if is_drag_src {
                    ui.painter().rect_stroke(
                        resp.rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, text_muted(ui.visuals().dark_mode)),
                        egui::StrokeKind::Inside,
                    );
                }
                if valid_drop && ptr_pos.map(|p| resp.rect.union(hdr_rect).contains(p)).unwrap_or(false) {
                    *drop_target = Some(dir.full_path.clone());
                }
                if !read_only && resp.drag_started_by(egui::PointerButton::Primary) {
                    *dragging_entry = Some((dir.full_path.clone(), true));
                }
                if resp.clicked() {
                    *selected = Some(dir.full_path.clone());
                    *clicked_path = Some(dir.full_path.clone());
                }
                resp.context_menu(|ui| {
                    if ui.button(s.tree_extract_dir).clicked() {
                        actions.push(DirAction::ExtractDir(dir.full_path.clone()));
                        ui.close_menu();
                    }
                    if !read_only {
                        if ui.button(s.tree_add_file).clicked() {
                            actions.push(DirAction::AddFilesToDir(dir.full_path.clone()));
                            ui.close_menu();
                        }
                        if ui.button(s.tree_add_folder).clicked() {
                            actions.push(DirAction::AddDirToDir(dir.full_path.clone()));
                            ui.close_menu();
                        }
                        if ui.button(s.tree_rename).clicked() {
                            actions.push(DirAction::RenameDir(dir.full_path.clone()));
                            ui.close_menu();
                        }
                        if ui.button(s.tree_remove).clicked() {
                            actions.push(DirAction::RemoveDir(dir.full_path.clone(), true));
                            ui.close_menu();
                        }
                    }
                    if ui.button(s.tree_copy_path).clicked() {
                        actions.push(DirAction::CopyPath(dir.full_path.clone()));
                        ui.close_menu();
                    }
                });
            })
            .body(|ui| {
                render_children(
                    ui,
                    dir,
                    words,
                    fmt_filter,
                    hide_icons,
                    read_only,
                    lang,
                    icons,
                    selected,
                    clicked_path,
                    actions,
                    dragging_entry,
                    active_drag,
                    external_drag,
                    ptr_pos,
                    drop_target,
                );
            });
    }

    for file in node.files.values() {
        if !file.matches_filter(words, fmt_filter) {
            continue;
        }
        let is_sel = selected.as_deref() == Some(file.full_path.as_str());
        let is_drag_src = active_drag.as_ref().map(|(s, _)| s == &file.full_path).unwrap_or(false);
        let icon_kind = IconKind::from_extension(&file.name);
        let resp = draw_tree_item_row(
            ui,
            &file.name,
            icon_kind,
            Some(file.size),
            false,
            is_sel,
            hide_icons,
            false,
            false,
            icons,
        );
        if is_drag_src {
            ui.painter().rect_filled(
                resp.rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(12, 14, 18, 120),
            );
            ui.painter().rect_stroke(
                resp.rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, accent_color(ui.visuals().dark_mode)),
                egui::StrokeKind::Inside,
            );
        }
        if !read_only && resp.drag_started_by(egui::PointerButton::Primary) {
            *dragging_entry = Some((file.full_path.clone(), false));
        }
        if resp.clicked() {
            *selected = Some(file.full_path.clone());
            *clicked_path = Some(file.full_path.clone());
        }
        resp.context_menu(|ui| {
            if ui.button(s.dir_extract).clicked() {
                actions.push(DirAction::ExtractFile(file.full_path.clone()));
                ui.close_menu();
            }
            if !read_only {
                if ui.button(s.tree_properties).clicked() {
                    actions.push(DirAction::EditEntry(file.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.tree_rename).clicked() {
                    actions.push(DirAction::RenameFile(file.full_path.clone()));
                    ui.close_menu();
                }
                if ui.button(s.tree_remove).clicked() {
                    actions.push(DirAction::RemoveFiles(vec![file.full_path.clone()], true));
                    ui.close_menu();
                }
            }
            if ui.button(s.tree_copy_path).clicked() {
                actions.push(DirAction::CopyPath(file.full_path.clone()));
                ui.close_menu();
            }
            vcrypt_menu(ui, &file.full_path, read_only, lang, actions);
        });
    }
}
