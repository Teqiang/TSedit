use crate::i18n::tr;
use crate::options::AppOptions;
use crate::theme::{accent_button, discord_button, ruled_button, text_muted, HL_ACCENT, HL_COOL};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::path::PathBuf;
use vpkedit_core::{CompressionType, EntryOptions, PackFileKind, VPK_DEFAULT_CHUNK_SIZE, VPK_MAX_PRELOAD_BYTES};

pub const URL_DISCORD: &str = "https://discord.com/invite/vTC7KCt3BD";
pub const URL_KOFI: &str = "https://ko-fi.com/teqiang";
pub const URL_PAYPAL: &str = "https://paypal.me/TeqiangTest";

#[derive(Debug, Clone)]
pub struct PackFileDialogOptions {
    pub kind: PackFileKind,
    pub from_dir: bool,
    pub editing: bool,
    pub compression_type: CompressionType,
    pub compression_strength: i16,
    pub vpk_version: u32,
    pub vpk_save_single_file: bool,
    pub vpk_chunk_size_mb: u32,
}

#[derive(Debug, Clone)]
pub struct EntryDialogState {
    pub editing: bool,
    pub is_dir: bool,
    pub old_path: String,
    pub path: String,
    pub kind: PackFileKind,
    pub options: EntryOptions,
    pub _local_source_files: Vec<PathBuf>,
    pub local_source_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct RenameDialogState {
    pub is_dir: bool,
    pub old_path: String,
    pub new_path: String,
}

#[derive(Debug, Clone)]
pub struct SaveVpkPromptState {
    pub detail: String,
    pub close_tab_idx: Option<usize>,
}

pub struct DialogsState {
    pub show_about: bool,
    pub show_controls: bool,
    pub checksums_report: Option<String>,
    pub signature_report: Option<String>,
    pub info_message: Option<(String, String)>,
    pub update_prompt: Option<(String, String, String)>,
    pub pack_options_dialog: Option<PackFileDialogOptions>,
    pub entry_options_dialog: Option<EntryDialogState>,
    pub rename_dialog: Option<RenameDialogState>,
    pub gcf_key_prompt: Option<(PathBuf, String)>,
    pub confirm_remove: Option<(Vec<String>, bool)>,
    pub confirm_save_vpk: Option<SaveVpkPromptState>,
    pub confirm_close_all_tabs: bool,
    pub logo_texture: Option<TextureHandle>,
    pub logo_small_texture: Option<TextureHandle>,
    pub banner_texture: Option<TextureHandle>,
}

impl DialogsState {
    pub fn new() -> Self {
        Self {
            show_about: false,
            show_controls: false,
            checksums_report: None,
            signature_report: None,
            info_message: None,
            update_prompt: None,
            pack_options_dialog: None,
            entry_options_dialog: None,
            rename_dialog: None,
            gcf_key_prompt: None,
            confirm_remove: None,
            confirm_save_vpk: None,
            confirm_close_all_tabs: false,
            logo_texture: None,
            logo_small_texture: None,
            banner_texture: None,
        }
    }

    pub fn any_modal_open(&self) -> bool {
        self.show_about
            || self.show_controls
            || self.checksums_report.is_some()
            || self.signature_report.is_some()
            || self.info_message.is_some()
            || self.update_prompt.is_some()
            || self.pack_options_dialog.is_some()
            || self.entry_options_dialog.is_some()
            || self.rename_dialog.is_some()
            || self.gcf_key_prompt.is_some()
            || self.confirm_remove.is_some()
            || self.confirm_save_vpk.is_some()
            || self.confirm_close_all_tabs
    }

    pub fn ensure_banner(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.banner_texture.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../../../assets/tsedit_banner.jpg")) {
                let opts = TextureOptions {
                    magnification: egui::TextureFilter::Linear,
                    minification: egui::TextureFilter::Linear,
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..Default::default()
                };
                let rgba = img.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                self.banner_texture = Some(ctx.load_texture("tsedit_cover_banner", ci, opts));
            }
        }
        self.banner_texture.as_ref()
    }

    pub fn ensure_logo(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.logo_texture.is_none() || self.logo_small_texture.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../../../assets/logo.png")) {
                let opts = TextureOptions {
                    magnification: egui::TextureFilter::Linear,
                    minification: egui::TextureFilter::Linear,
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..Default::default()
                };
                let large = img
                    .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                let ci_large = ColorImage::from_rgba_unmultiplied([128, 128], large.as_raw());
                self.logo_texture = Some(ctx.load_texture("tsedit_logo_hd", ci_large, opts));

                let small = img
                    .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                let ci_small = ColorImage::from_rgba_unmultiplied([32, 32], small.as_raw());
                self.logo_small_texture = Some(ctx.load_texture("tsedit_logo_32", ci_small, opts));
            }
        }
        self.logo_texture.as_ref()
    }
}

pub fn paint_program_logo(
    painter: &egui::Painter,
    small: Option<&TextureHandle>,
    large: Option<&TextureHandle>,
    rect: egui::Rect,
    dark: bool,
) {
    let tex = if rect.width() <= 34.0 {
        small.or(large)
    } else {
        large.or(small)
    };
    let Some(tex) = tex else { return };
    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
    if !dark {
        let cr = ((rect.width() * 0.22).round() as u8).clamp(4, 12);
        painter.rect_filled(rect, egui::CornerRadius::same(cr), egui::Color32::from_rgb(18, 22, 30));
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(cr),
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(48, 56, 70)),
            egui::StrokeKind::Inside,
        );
        let inset = (rect.width() * 0.10).max(2.0);
        painter.image(tex.id(), rect.shrink(inset), uv, egui::Color32::WHITE);
    } else {
        painter.image(tex.id(), rect, uv, egui::Color32::WHITE);
    }
}

pub enum DialogOutcome {
    None,
    CreatePack(PackFileDialogOptions),
    ApplyPackProps(PackFileDialogOptions),
    ConfirmEntry(EntryDialogState),
    ConfirmRename(RenameDialogState),
    OpenGcfWithKey(PathBuf, String),
    ConfirmDelete(Vec<String>, bool),
    ConfirmSaveVpk(Option<usize>),
    DiscardAndCloseTab(usize),
    ConfirmCloseAllTabs,
    CheckForUpdates,
}

const CREDITS_GROUPS: &[(&str, &[(&str, &str, Option<&str>)], Option<&str>)] = &[
    (
        "1. Exploración VPK y archivos Source",
        &[
            ("VPKEdit", "craftablescience", Some("https://github.com/craftablescience/VPKEdit")),
            ("Crowbar", "ZeqMacaw", Some("https://steamcommunity.com/groups/CrowbarTool/")),
            ("VIDE – Package Viewer", "Riintouge", None),
        ],
        None,
    ),
    (
        "2. Texturas y materiales VTF / VMT",
        &[
            ("VTFLib", "Neil «Jed» Jedrzejewski y Ryan «Nemesis» Gregg", None),
            ("VTFEdit Reloaded", "Sky-rym, misyltoad e IAmKnotMax", None),
            ("VIDE – VTF Editor", "Riintouge", None),
        ],
        None,
    ),
    (
        "3. Modelos 3D, render y animaciones",
        &[
            ("Blender Workbench (shaders 3D)", "Blender Foundation", Some("https://www.blender.org/")),
            ("Crowbar", "ZeqMacaw", Some("https://steamcommunity.com/groups/CrowbarTool/")),
            ("SourceIO", "REDxEYE", None),
            ("StudioMDL / Source SDK", "Valve", None),
        ],
        None,
    ),
    (
        "4. Mapas BSP, VMF y compilación",
        &[
            ("BSPSource", "ata4", None),
            ("VIDE", "Riintouge", None),
            ("Source SDK (VBSP / VVIS / VRAD)", "Valve", None),
        ],
        None,
    ),
];

pub fn render_dialogs(
    ctx: &egui::Context,
    state: &mut DialogsState,
    options: &mut AppOptions,
) -> DialogOutcome {
    let s = tr(options.language);
    let dark = ctx.style().visuals.dark_mode;
    let mut outcome = DialogOutcome::None;

    if state.show_about {
        state.ensure_logo(ctx);
        state.ensure_banner(ctx);
        let mut open = true;
        egui::Window::new(s.dlg_about_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([560.0, 560.0])
            .show(ctx, |ui| {
                if let Some(ref banner_tex) = state.banner_texture {
                    let bw = ui.available_width().max(260.0);
                    let tsz = banner_tex.size_vec2();
                    let aspect = if tsz.y > 0.0 { tsz.x / tsz.y } else { 3.0 };
                    let bh = (bw / aspect).clamp(110.0, 185.0);
                    let (brect, _) = ui.allocate_exact_size(egui::vec2(bw, bh), egui::Sense::hover());
                    let painter = ui.painter_at(brect);
                    painter.rect_filled(brect, egui::CornerRadius::same(8), egui::Color32::from_rgb(16, 19, 25));
                    painter.image(
                        banner_tex.id(),
                        brect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    painter.rect_stroke(
                        brect,
                        egui::CornerRadius::same(8),
                        egui::Stroke::new(1.0_f32, crate::theme::border_color(dark)),
                        egui::StrokeKind::Inside,
                    );
                }

                ui.add_space(8.0);
                crate::theme::well_frame(dark).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(s.dlg_about_desc)
                            .size(12.2)
                            .color(crate::theme::text_primary(dark)),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(discord_button(s.link_discord)).clicked() {
                        let _ = open::that(URL_DISCORD);
                    }
                    if ui.add(accent_button(s.link_kofi)).clicked() {
                        let _ = open::that(URL_KOFI);
                    }
                    if ui.add(ruled_button(s.link_paypal, dark)).clicked() {
                        let _ = open::that(URL_PAYPAL);
                    }
                    if ui.add(ruled_button(s.menu_check_updates, dark)).clicked() {
                        outcome = DialogOutcome::CheckForUpdates;
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(265.0).show(ui, |ui| {
                    crate::theme::well_frame(dark).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(s.about_features_title)
                                .strong()
                                .size(12.5)
                                .color(HL_COOL),
                        );
                        ui.add_space(4.0);
                        for line in s.about_features_list {
                            ui.label(
                                egui::RichText::new(*line)
                                    .size(11.8)
                                    .color(crate::theme::text_secondary(dark)),
                            );
                        }
                    });
                    ui.add_space(8.0);
                    crate::theme::well_frame(dark).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(s.about_credits_title)
                                .strong()
                                .size(13.0)
                                .color(HL_ACCENT),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(s.about_credits_intro)
                                .size(11.5)
                                .color(crate::theme::text_secondary(dark)),
                        );
                        ui.add_space(6.0);
                        for (group_title, items, note) in CREDITS_GROUPS {
                            ui.label(
                                egui::RichText::new(*group_title)
                                    .strong()
                                    .size(12.0)
                                    .color(crate::theme::text_primary(dark)),
                            );
                            egui::Grid::new(ui.id().with(*group_title))
                                .num_columns(2)
                                .spacing([12.0, 3.0])
                                .show(ui, |ui| {
                                    for (tool, author, url) in *items {
                                        if let Some(u) = url {
                                            ui.hyperlink_to(
                                                egui::RichText::new(*tool).strong().size(11.5),
                                                *u,
                                            );
                                        } else {
                                            ui.label(
                                                egui::RichText::new(*tool)
                                                    .strong()
                                                    .size(11.5)
                                                    .color(HL_COOL),
                                            );
                                        }
                                        ui.label(
                                            egui::RichText::new(*author)
                                                .size(11.5)
                                                .color(crate::theme::text_secondary(dark)),
                                        );
                                        ui.end_row();
                                    }
                                });
                            if let Some(n) = note {
                                ui.label(
                                    egui::RichText::new(*n)
                                        .italics()
                                        .size(11.0)
                                        .color(crate::theme::text_muted(dark)),
                                );
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
            });
        if !open {
            state.show_about = false;
        }
    }

    if state.show_controls {
        let mut open = true;
        egui::Window::new(s.dlg_controls_title)
            .open(&mut open)
            .collapsible(false)
            .default_size([500.0, 440.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(include_str!("../../../assets/CONTROLS.md"));
                });
            });
        if !open {
            state.show_controls = false;
        }
    }

    if let Some(report) = state.checksums_report.clone() {
        let mut close = false;
        egui::Window::new(s.menu_verify_checksums)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    ui.label(&report);
                });
                if ui.add(ruled_button(s.dlg_close, dark)).clicked() {
                    close = true;
                }
            });
        if close {
            state.checksums_report = None;
        }
    }

    if let Some(report) = state.signature_report.clone() {
        let mut close = false;
        egui::Window::new(s.menu_verify_signature)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(&report);
                if ui.add(ruled_button(s.dlg_close, dark)).clicked() {
                    close = true;
                }
            });
        if close {
            state.signature_report = None;
        }
    }

    if let Some((title, msg)) = state.info_message.clone() {
        let mut close = false;
        egui::Window::new(title)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(&msg);
                if ui.add(accent_button(s.dlg_ok)).clicked() {
                    close = true;
                }
            });
        if close {
            state.info_message = None;
        }
    }

    if let Some((url, name, body)) = state.update_prompt.clone() {
        let mut close = false;
        egui::Window::new(format!("Update: {name}"))
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    ui.label(&body);
                });
                ui.horizontal(|ui| {
                    if ui.add(accent_button("Open")).clicked() {
                        let _ = open::that(&url);
                        close = true;
                    }
                    if ui.add(ruled_button("Ignore", dark)).clicked() {
                        options.ignored_update_version = name;
                        options.save();
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_close, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            state.update_prompt = None;
        }
    }

    if let Some(ref mut dlg) = state.pack_options_dialog {
        let mut close = false;
        let mut accept = false;
        egui::Window::new(s.dlg_pack_info_title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if matches!(dlg.kind, PackFileKind::Bsp | PackFileKind::Zip | PackFileKind::Bmz) {
                    ui.horizontal(|ui| {
                        ui.label("Compression:");
                        egui::ComboBox::from_id_salt("pack_comp_combo")
                            .selected_text(format!("{:?}", dlg.compression_type))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut dlg.compression_type, CompressionType::NoCompress, "None");
                                ui.selectable_value(&mut dlg.compression_type, CompressionType::NoOverride, "Per-entry");
                                if dlg.kind != PackFileKind::Bsp {
                                    ui.selectable_value(&mut dlg.compression_type, CompressionType::Deflate, "DEFLATE");
                                }
                            });
                    });
                    ui.add(egui::Slider::new(&mut dlg.compression_strength, 0..=9).text("Level"));
                }
                if dlg.kind == PackFileKind::Vpk {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}:", s.dlg_vpk_version));
                        ui.selectable_value(&mut dlg.vpk_version, 0, "v0");
                        ui.selectable_value(&mut dlg.vpk_version, 1, "v1");
                        ui.selectable_value(&mut dlg.vpk_version, 2, "v2");
                    });
                }
                if matches!(dlg.kind, PackFileKind::Vpk | PackFileKind::Fpx) {
                    if !dlg.editing && dlg.from_dir {
                        ui.checkbox(&mut dlg.vpk_save_single_file, s.dlg_save_individual);
                    }
                    ui.add(
                        egui::DragValue::new(&mut dlg.vpk_chunk_size_mb)
                            .range(1..=4000)
                            .prefix(format!("{}: ", s.dlg_chunk_size)),
                    );
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_ok)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            let cloned = dlg.clone();
            outcome = if cloned.editing {
                DialogOutcome::ApplyPackProps(cloned)
            } else {
                DialogOutcome::CreatePack(cloned)
            };
        }
        if close {
            state.pack_options_dialog = None;
        }
    }

    if let Some(ref mut dlg) = state.entry_options_dialog {
        let mut close = false;
        let mut accept = false;
        let title = if dlg.editing {
            s.dlg_props_title
        } else if dlg.is_dir {
            s.dlg_new_dir_title
        } else {
            s.tree_add_file
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("{}:", s.dlg_new_path));
                ui.text_edit_singleline(&mut dlg.path);
                if options.advanced_file_props {
                    if matches!(dlg.kind, PackFileKind::Bsp | PackFileKind::Zip | PackFileKind::Bmz) {
                        ui.horizontal(|ui| {
                            ui.label("Compression:");
                            egui::ComboBox::from_id_salt("entry_comp_combo")
                                .selected_text(format!("{:?}", dlg.options.zip_compression_type))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut dlg.options.zip_compression_type, CompressionType::NoCompress, "None");
                                    ui.selectable_value(&mut dlg.options.zip_compression_type, CompressionType::Deflate, "DEFLATE");
                                });
                        });
                    } else if matches!(dlg.kind, PackFileKind::Vpk | PackFileKind::Fpx) {
                        let mut save_to_chunk = !dlg.options.vpk_save_to_directory;
                        if ui.checkbox(&mut save_to_chunk, "Chunk archive").changed() {
                            dlg.options.vpk_save_to_directory = !save_to_chunk;
                        }
                        ui.add(
                            egui::DragValue::new(&mut dlg.options.vpk_preload_bytes)
                                .range(0..=VPK_MAX_PRELOAD_BYTES)
                                .prefix("Preload: "),
                        );
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_ok)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmEntry(dlg.clone());
        }
        if close {
            state.entry_options_dialog = None;
        }
    }

    if let Some(ref mut dlg) = state.rename_dialog {
        let mut close = false;
        let mut accept = false;
        egui::Window::new(s.dlg_rename_title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("{}:", s.dlg_new_path));
                ui.text_edit_singleline(&mut dlg.new_path);
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_ok)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmRename(dlg.clone());
        }
        if close {
            state.rename_dialog = None;
        }
    }

    if let Some((ref path, ref mut key)) = state.gcf_key_prompt {
        let mut close = false;
        let mut accept = false;
        let p = path.clone();
        egui::Window::new("GCF AES Key")
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("32-char hex key:");
                ui.text_edit_singleline(key);
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_ok)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::OpenGcfWithKey(p, key.clone());
        }
        if close {
            state.gcf_key_prompt = None;
        }
    }

    if let Some((ref paths, is_dir)) = state.confirm_remove.clone() {
        let mut close = false;
        let mut accept = false;
        egui::Window::new(s.tree_remove)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!("{} ({})?", s.tree_remove, paths.len()));
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_ok)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmDelete(paths.clone(), is_dir);
        }
        if close {
            state.confirm_remove = None;
        }
    }

    if let Some(prompt) = state.confirm_save_vpk.clone() {
        let mut close = false;
        let mut accept = false;
        let mut discard = false;
        egui::Window::new(s.dlg_save_vpk_title)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.label(egui::RichText::new(s.dlg_save_vpk_question).strong().size(14.0));
                if !prompt.detail.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&prompt.detail).size(11.5).color(text_muted(dark)));
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_accept)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if prompt.close_tab_idx.is_some()
                        && ui.add(ruled_button(s.dlg_discard, dark)).clicked()
                    {
                        discard = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_back, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmSaveVpk(prompt.close_tab_idx);
        } else if discard {
            if let Some(idx) = prompt.close_tab_idx {
                outcome = DialogOutcome::DiscardAndCloseTab(idx);
            }
        }
        if close {
            state.confirm_save_vpk = None;
        }
    }

    if state.confirm_close_all_tabs {
        let mut close = false;
        let mut accept = false;
        egui::Window::new(s.dlg_close_all_title)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(egui::RichText::new(s.dlg_close_all_question).strong().size(13.5));
                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(accent_button(s.dlg_accept)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmCloseAllTabs;
        }
        if close {
            state.confirm_close_all_tabs = false;
        }
    }

    let _ = HL_COOL;
    outcome
}

pub fn default_pack_dialog(kind: PackFileKind, from_dir: bool) -> PackFileDialogOptions {
    PackFileDialogOptions {
        kind,
        from_dir,
        editing: false,
        compression_type: CompressionType::NoCompress,
        compression_strength: 5,
        vpk_version: 2,
        vpk_save_single_file: false,
        vpk_chunk_size_mb: VPK_DEFAULT_CHUNK_SIZE / (1024 * 1024),
    }
}
