use crate::i18n::tr;
use crate::options::{AppLanguage, AppOptions};
use crate::theme::{accent_button, border_color, discord_button, ruled_button, text_muted, text_primary, HL_COOL, HL_OK, HL_WELL, LT_WELL};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Stroke, TextureHandle, TextureOptions};
use std::path::PathBuf;
use vpkedit_core::mdl_decompile::{inspect_mdl_decompile_inventory, DecompileMdlOptions, MdlDecompileInventory};
use vpkedit_core::{CompressionType, EntryOptions, PackFileKind, VPK_DEFAULT_CHUNK_SIZE, VPK_MAX_PRELOAD_BYTES};

pub const URL_DISCORD: &str = "https://discord.com/invite/vTC7KCt3BD";
pub const URL_KOFI: &str = "https://ko-fi.com/teqiang";
pub const URL_PAYPAL: &str = "https://paypal.me/TeqiangTest";
pub const URL_GITHUB: &str = "https://github.com/Teqiang/TSedit";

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

#[derive(Debug, Clone)]
pub struct CreateFolderDialogState {
    pub parent_dir: String,
    pub folder_name: String,
}

#[derive(Debug, Clone)]
pub struct DeleteVpkPromptState {
    pub filename: String,
    pub disk_path: Option<PathBuf>,
    pub has_sibling_chunks: bool,
}

#[derive(Clone)]
pub struct MdlExtractDialogState {
    pub mdl_path: String,
    pub mdl_bytes: Vec<u8>,
    pub vvd_bytes: Option<Vec<u8>>,
    pub vtx_ext: String,
    pub vtx_bytes: Option<Vec<u8>>,
    pub phy_bytes: Option<Vec<u8>>,
    pub ani_bytes: Option<Vec<u8>>,
    pub inventory: MdlDecompileInventory,
    pub decompile_opts: DecompileMdlOptions,
    pub direct_include_companions: bool,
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
    pub create_folder_dialog: Option<CreateFolderDialogState>,
    pub confirm_delete_vpk: Option<DeleteVpkPromptState>,
    pub gcf_key_prompt: Option<(PathBuf, String)>,
    pub confirm_remove: Option<(Vec<String>, bool)>,
    pub confirm_save_vpk: Option<SaveVpkPromptState>,
    pub mdl_extract_dialog: Option<MdlExtractDialogState>,
    pub confirm_close_all_tabs: bool,
    pub logo_texture: Option<TextureHandle>,
    pub logo_small_texture: Option<TextureHandle>,
    pub banner_texture: Option<TextureHandle>,
    pub mdl_tool_texture: Option<TextureHandle>,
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
            create_folder_dialog: None,
            confirm_delete_vpk: None,
            gcf_key_prompt: None,
            confirm_remove: None,
            confirm_save_vpk: None,
            mdl_extract_dialog: None,
            confirm_close_all_tabs: false,
            logo_texture: None,
            logo_small_texture: None,
            banner_texture: None,
            mdl_tool_texture: None,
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
            || self.create_folder_dialog.is_some()
            || self.confirm_delete_vpk.is_some()
            || self.gcf_key_prompt.is_some()
            || self.confirm_remove.is_some()
            || self.confirm_save_vpk.is_some()
            || self.mdl_extract_dialog.is_some()
            || self.confirm_close_all_tabs
    }

    pub fn ensure_mdl_tool_icon(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.mdl_tool_texture.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../../../assets/icons/mdl_tool.png")) {
                let rgba = img.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                self.mdl_tool_texture = Some(ctx.load_texture(
                    "tsedit_mdl_modal_icon",
                    ci,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.mdl_tool_texture.as_ref()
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
    ConfirmCreateFolder { parent_dir: String, folder_name: String },
    ConfirmDeleteActiveVpk,
    OpenGcfWithKey(PathBuf, String),
    ConfirmDelete(Vec<String>, bool),
    ConfirmSaveVpk(Option<usize>),
    DiscardAndCloseTab(usize),
    ConfirmCloseAllTabs,
    CheckForUpdates,
    ExtractMdlDirect(Box<MdlExtractDialogState>),
    ExtractMdlEditable(Box<MdlExtractDialogState>),
}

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
            .resizable(false)
            .min_width(540.0)
            .max_width(540.0)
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
                ui.add_space(6.0);
                let gh_w = ui.available_width();
                if ui.add_sized([gh_w, 32.0], accent_button(s.about_github_btn)).clicked() {
                    if open::that(URL_GITHUB).is_err() {
                        ctx.open_url(egui::OpenUrl::new_tab(URL_GITHUB));
                    }
                }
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

    if let Some(ref mut dlg) = state.create_folder_dialog {
        let es = options.language.resolve() == AppLanguage::Spanish;
        let title = if es { "Crear carpeta" } else { "Create Folder" };
        let parent_lbl = if dlg.parent_dir.is_empty() {
            if es { "Raíz (/)" } else { "Root (/)" }.to_string()
        } else {
            format!("/{}/", dlg.parent_dir)
        };
        let mut close = false;
        let mut accept = false;
        egui::Window::new(title)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(300.0);
                ui.label(egui::RichText::new(parent_lbl).size(11.5).color(text_muted(dark)));
                ui.add_space(4.0);
                ui.label(if es { "Nombre de la carpeta:" } else { "Folder name:" });
                let te = ui.add(
                    egui::TextEdit::singleline(&mut dlg.folder_name)
                        .desired_width(280.0),
                );
                if te.gained_focus() || !te.has_focus() {
                    te.request_focus();
                }
                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    accept = true;
                    close = true;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let valid = !dlg.folder_name.trim_matches(|c| c == '/' || c == '\\' || c == ' ').is_empty();
                    if ui.add_enabled(valid, accent_button(s.dlg_accept)).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            let clean_name = dlg
                .folder_name
                .trim_matches(|c| c == '/' || c == '\\' || c == ' ')
                .to_string();
            if !clean_name.is_empty() {
                outcome = DialogOutcome::ConfirmCreateFolder {
                    parent_dir: dlg.parent_dir.clone(),
                    folder_name: clean_name,
                };
            }
        }
        if close {
            state.create_folder_dialog = None;
        }
    }

    if let Some(prompt) = state.confirm_delete_vpk.clone() {
        let es = options.language.resolve() == AppLanguage::Spanish;
        let title = if es {
            "Advertencia: Eliminar archivo VPK"
        } else {
            "Warning: Delete VPK File"
        };
        let mut close = false;
        let mut accept = false;
        egui::Window::new(title)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.label(
                    egui::RichText::new(if es {
                        format!("¿Seguro que deseas eliminar \"{}\"?", prompt.filename)
                    } else {
                        format!("Are you sure you want to delete \"{}\"?", prompt.filename)
                    })
                    .strong()
                    .size(14.0),
                );
                ui.add_space(6.0);
                let warn_text = match &prompt.disk_path {
                    Some(p) => {
                        if es {
                            if prompt.has_sibling_chunks {
                                format!(
                                    "Esta acción eliminará permanentemente este archivo VPK y sus archivos de bloque (_NNN.vpk) del disco:\n{}\n\nNo se puede deshacer.",
                                    p.display()
                                )
                            } else {
                                format!(
                                    "Esta acción eliminará permanentemente este archivo del disco y cerrará la pestaña:\n{}\n\nNo se puede deshacer.",
                                    p.display()
                                )
                            }
                        } else if prompt.has_sibling_chunks {
                            format!(
                                "This will permanently delete this VPK file and its associated _NNN.vpk chunk files from disk:\n{}\n\nThis action cannot be undone.",
                                p.display()
                            )
                        } else {
                            format!(
                                "This will permanently delete this file from disk and close the tab:\n{}\n\nThis action cannot be undone.",
                                p.display()
                            )
                        }
                    }
                    None => {
                        if es {
                            "Este VPK aún no ha sido guardado en el disco. Si confirmas, se descartará y cerrará su pestaña.".to_string()
                        } else {
                            "This VPK has not been saved to disk yet. Confirming will discard it and close its tab.".to_string()
                        }
                    }
                };
                ui.label(
                    egui::RichText::new(warn_text)
                        .size(12.0)
                        .color(Color32::from_rgb(245, 130, 120)),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let del_btn = egui::Button::new(
                        egui::RichText::new(s.tree_remove)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(196, 48, 48))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(230, 80, 80)))
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(del_btn).clicked() {
                        accept = true;
                        close = true;
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        close = true;
                    }
                });
            });
        if accept {
            outcome = DialogOutcome::ConfirmDeleteActiveVpk;
        }
        if close {
            state.confirm_delete_vpk = None;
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

    if state.mdl_extract_dialog.is_some() {
        let mdl_tex_id = state.ensure_mdl_tool_icon(ctx).map(|t| t.id());
        let es = options.language == AppLanguage::Spanish;
        let mut do_direct = false;
        let mut do_editable = false;
        let mut close_mdl = false;
        if let Some(ref mut dlg) = state.mdl_extract_dialog {
            let win_title = if es {
                "Extraer modelo Source (.mdl)"
            } else {
                "Extract Source Model (.mdl)"
            };
            let mut open = true;
            egui::Window::new(win_title)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .min_width(580.0)
                .max_width(620.0)
                .show(ctx, |ui| {
                    let card_fill = if dark { HL_WELL } else { LT_WELL };
                    let stroke = Stroke::new(1.0_f32, border_color(dark));

                    // Header with MDL emblem & binary info
                    egui::Frame::NONE
                        .fill(card_fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if let Some(tid) = mdl_tex_id {
                                    ui.add(egui::Image::new(egui::load::SizedTexture::new(tid, egui::vec2(34.0, 34.0))));
                                    ui.add_space(6.0);
                                }
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&dlg.mdl_path)
                                            .strong()
                                            .size(13.0)
                                            .color(text_primary(dark)),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "MDL v{}  •  {}  •  {} {}  •  {} {}",
                                            dlg.inventory.mdl_version,
                                            dlg.inventory.mdl_name,
                                            dlg.inventory.materials.len(),
                                            if es { "materiales" } else { "materials" },
                                            dlg.inventory.anim_smds.len(),
                                            if es { "animaciones" } else { "animations" },
                                        ))
                                        .size(11.0)
                                        .color(text_muted(dark)),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                let badge = |ui: &mut egui::Ui, lbl: &str, ok: bool| {
                                    let bg = if ok {
                                        Color32::from_rgba_unmultiplied(HL_OK.r(), HL_OK.g(), HL_OK.b(), 36)
                                    } else {
                                        Color32::from_rgba_unmultiplied(128, 128, 128, 22)
                                    };
                                    let fg = if ok { HL_OK } else { text_muted(dark) };
                                    egui::Frame::NONE
                                        .fill(bg)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(6, 2))
                                        .show(ui, |ui| {
                                            ui.label(egui::RichText::new(lbl).size(10.0).strong().color(fg));
                                        });
                                };
                                badge(ui, "MDL", true);
                                badge(ui, "VVD", dlg.inventory.has_vvd);
                                badge(ui, "VTX", dlg.inventory.has_vtx);
                                badge(ui, "PHY", dlg.inventory.has_phy);
                                badge(ui, "ANI", dlg.inventory.has_ani);
                            });
                        });

                    ui.add_space(8.0);

                    // Option 1: Direct binary extraction
                    egui::Frame::NONE
                        .fill(card_fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(360.0);
                                    ui.label(
                                        egui::RichText::new(if es {
                                            "1. Extraer archivo directo"
                                        } else {
                                            "1. Extract direct file"
                                        })
                                        .strong()
                                        .size(13.0),
                                    );
                                    ui.label(
                                        egui::RichText::new(if es {
                                            "Guarda el .mdl compilado tal cual (sin decompilar)."
                                        } else {
                                            "Saves the compiled .mdl as-is (without decompiling)."
                                        })
                                        .size(11.0)
                                        .color(text_muted(dark)),
                                    );
                                    ui.checkbox(
                                        &mut dlg.direct_include_companions,
                                        if es {
                                            "Incluir archivos binarios relacionados (.vvd, .vtx, .phy, .ani)"
                                        } else {
                                            "Include companion binaries (.vvd, .vtx, .phy, .ani)"
                                        },
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(ruled_button(
                                            if es { "Extraer directo..." } else { "Extract Direct..." },
                                            dark,
                                        ))
                                        .clicked()
                                    {
                                        do_direct = true;
                                    }
                                });
                            });
                        });

                    ui.add_space(8.0);

                    // Option 2: Decompile into editable roots
                    egui::Frame::NONE
                        .fill(card_fill)
                        .stroke(Stroke::new(1.2_f32, HL_COOL.linear_multiply(0.55)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(if es {
                                    "2. Extraer en \"archivos editables\" (Decompilar raíces)"
                                } else {
                                    "2. Extract to \"editable files\" (Decompile all roots)"
                                })
                                .strong()
                                .size(13.0)
                                .color(HL_COOL),
                            );
                            ui.label(
                                egui::RichText::new(if es {
                                    "Extrae automáticamente el .qc, mallas .smd, LODs, físicas, animaciones, .vta y .vrd detectados."
                                } else {
                                    "Automatically extracts detected .qc, .smd meshes, LODs, physics, animations, .vta, and .vrd."
                                })
                                .size(11.0)
                                .color(text_muted(dark)),
                            );
                            ui.add_space(6.0);

                            let mut recalc = false;
                            ui.columns(2, |cols| {
                                cols[0].checkbox(
                                    &mut dlg.decompile_opts.extract_qc,
                                    format!("QC ({})", dlg.inventory.qc_file),
                                );
                                cols[0].checkbox(
                                    &mut dlg.decompile_opts.extract_ref_smds,
                                    if es {
                                        format!("Mallas SMD ref ({})", dlg.inventory.reference_smds.len())
                                    } else {
                                        format!("Reference SMDs ({})", dlg.inventory.reference_smds.len())
                                    },
                                );
                                let has_lods = !dlg.inventory.lod_smds.is_empty();
                                cols[0].add_enabled_ui(has_lods, |ui| {
                                    ui.checkbox(
                                        &mut dlg.decompile_opts.extract_lod_smds,
                                        format!("LOD SMDs ({})", dlg.inventory.lod_smds.len()),
                                    );
                                });
                                let has_phy = dlg.inventory.physics_smd.is_some();
                                cols[0].add_enabled_ui(has_phy, |ui| {
                                    ui.checkbox(
                                        &mut dlg.decompile_opts.extract_phy_smd,
                                        if es {
                                            format!(
                                                "Físicas (.smd) {}",
                                                if has_phy { "[detectado]" } else { "[no]" }
                                            )
                                        } else {
                                            format!(
                                                "Physics (.smd) {}",
                                                if has_phy { "[detected]" } else { "[none]" }
                                            )
                                        },
                                    );
                                });

                                let has_anims = !dlg.inventory.anim_smds.is_empty();
                                cols[1].add_enabled_ui(has_anims, |ui| {
                                    ui.checkbox(
                                        &mut dlg.decompile_opts.extract_anim_smds,
                                        if es {
                                            format!("Animaciones SMD ({})", dlg.inventory.anim_smds.len())
                                        } else {
                                            format!("Animation SMDs ({})", dlg.inventory.anim_smds.len())
                                        },
                                    );
                                });
                                let has_vta = !dlg.inventory.vta_files.is_empty();
                                cols[1].add_enabled_ui(has_vta, |ui| {
                                    ui.checkbox(
                                        &mut dlg.decompile_opts.extract_vta,
                                        if es {
                                            format!("Expresiones .vta ({})", dlg.inventory.vta_files.len())
                                        } else {
                                            format!("Vertex flex .vta ({})", dlg.inventory.vta_files.len())
                                        },
                                    );
                                });
                                let has_vrd = dlg.inventory.vrd_file.is_some();
                                cols[1].add_enabled_ui(has_vrd, |ui| {
                                    ui.checkbox(
                                        &mut dlg.decompile_opts.extract_vrd,
                                        if es { "Procedural .vrd" } else { "Procedural .vrd" },
                                    );
                                });
                                if cols[1]
                                    .checkbox(
                                        &mut dlg.decompile_opts.include_define_bones,
                                        if es { "Incluir $definebone" } else { "Include $definebone" },
                                    )
                                    .changed()
                                {
                                    recalc = true;
                                }
                            });

                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(
                                        &mut dlg.decompile_opts.anims_in_subfolder,
                                        if es { "Animaciones en subcarpeta" } else { "Animations in subfolder" },
                                    )
                                    .changed()
                                {
                                    recalc = true;
                                }
                                if ui
                                    .checkbox(
                                        &mut dlg.decompile_opts.prefix_with_model_name,
                                        if es { "Prefijar nombres SMD" } else { "Prefix SMD filenames" },
                                    )
                                    .changed()
                                {
                                    recalc = true;
                                }
                                if ui
                                    .checkbox(
                                        &mut dlg.decompile_opts.remove_path_from_smd_materials,
                                        if es { "Limpiar rutas VMT" } else { "Clean VMT paths" },
                                    )
                                    .changed()
                                {
                                    recalc = true;
                                }
                            });

                            if recalc {
                                if let Ok(inv) = inspect_mdl_decompile_inventory(
                                    &dlg.mdl_path,
                                    &dlg.mdl_bytes,
                                    dlg.vvd_bytes.as_deref(),
                                    dlg.vtx_bytes.as_deref(),
                                    dlg.phy_bytes.as_deref(),
                                    dlg.ani_bytes.as_deref(),
                                    &dlg.decompile_opts,
                                ) {
                                    dlg.inventory = inv;
                                }
                            }

                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("mdl_roots_preview_scroll")
                                .max_height(135.0)
                                .show(ui, |ui| {
                                    let muted = text_muted(dark);
                                    ui.label(
                                        egui::RichText::new(format!("QC: {}", dlg.inventory.qc_file))
                                            .monospace()
                                            .size(11.0),
                                    );
                                    for r in &dlg.inventory.reference_smds {
                                        ui.label(egui::RichText::new(format!("  REF  {r}")).monospace().size(10.5).color(muted));
                                    }
                                    for (sp, l) in &dlg.inventory.lod_smds {
                                        ui.label(
                                            egui::RichText::new(format!("  LOD  {l}  ($lod {sp:.0})"))
                                                .monospace()
                                                .size(10.5)
                                                .color(muted),
                                        );
                                    }
                                    if let Some(ref p) = dlg.inventory.physics_smd {
                                        ui.label(egui::RichText::new(format!("  PHY  {p}")).monospace().size(10.5).color(muted));
                                    }
                                    for v in &dlg.inventory.vta_files {
                                        ui.label(egui::RichText::new(format!("  VTA  {v}")).monospace().size(10.5).color(muted));
                                    }
                                    if let Some(ref r) = dlg.inventory.vrd_file {
                                        ui.label(egui::RichText::new(format!("  VRD  {r}")).monospace().size(10.5).color(muted));
                                    }
                                    for (idx, a) in dlg.inventory.anim_smds.iter().take(24).enumerate() {
                                        let _ = idx;
                                        ui.label(egui::RichText::new(format!("  ANI  {a}")).monospace().size(10.5).color(muted));
                                    }
                                    if dlg.inventory.anim_smds.len() > 24 {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "  ... +{} {}",
                                                dlg.inventory.anim_smds.len() - 24,
                                                if es { "animaciones más" } else { "more animations" }
                                            ))
                                            .size(10.5)
                                            .color(muted),
                                        );
                                    }
                                    if !dlg.inventory.materials.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "  MATS: {}",
                                                dlg.inventory.materials.join(", ")
                                            ))
                                            .size(10.5)
                                            .color(muted),
                                        );
                                    }
                                });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add(accent_button(if es {
                                        "Extraer archivos editables..."
                                    } else {
                                        "Extract Editable Files..."
                                    }))
                                    .clicked()
                                {
                                    do_editable = true;
                                }
                                if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                                    close_mdl = true;
                                }
                            });
                        });
                });
            if !open {
                close_mdl = true;
            }
        }
        if do_direct {
            if let Some(dlg) = state.mdl_extract_dialog.take() {
                outcome = DialogOutcome::ExtractMdlDirect(Box::new(dlg));
            }
        } else if do_editable {
            if let Some(dlg) = state.mdl_extract_dialog.take() {
                outcome = DialogOutcome::ExtractMdlEditable(Box::new(dlg));
            }
        } else if close_mdl {
            state.mdl_extract_dialog = None;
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
        vpk_save_single_file: true,
        vpk_chunk_size_mb: VPK_DEFAULT_CHUNK_SIZE / (1024 * 1024),
    }
}
