use crate::mdl_preview::{ResolvedTexture, TransparencyMode};
use crate::theme::{
    accent_color, border_color, cool_color, safe_side_panel_max_width, segment_button, text_muted,
    text_primary, text_secondary, HL_BAD, HL_OK, HL_PANEL, HL_WELL, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};
use vpkedit_core::mdl::{BakedModel, MdlBoneProc, MdlPhyData, StudioAnimDesc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MdlInfoTab {
    #[default]
    Materials,
    Qc,
    Skeleton,
    Sequences,
}

#[derive(Clone, Default)]
pub(crate) struct MdlInspectorUiState {
    pub info_tab: MdlInfoTab,
    pub mat_filter: String,
    pub bone_filter: String,
    pub seq_filter: String,
    pub qc_copied_at: Option<f64>,
    pub info_copied_at: Option<f64>,
    pub mat_thumbs: Vec<Option<egui::TextureHandle>>,
}

pub(crate) struct MdlPropertiesContext<'a> {
    pub model: &'a BakedModel,
    pub phy_data: Option<&'a MdlPhyData>,
    pub resolved_textures: &'a [Option<ResolvedTexture>],
    pub found_vmt_count: usize,
    pub source_base_path: &'a str,
    pub source_mdl_bytes: usize,
    pub source_vvd_bytes: usize,
    pub source_vtx_bytes: usize,
    pub source_phy_bytes: usize,
    pub is_biped: bool,
    pub skin: usize,
    pub current_lod: usize,
    pub show_hitboxes: &'a mut bool,
    pub show_phy_collision: &'a mut bool,
    pub show_attachments: &'a mut bool,
    pub show_jiggle_cones: &'a mut bool,
    pub show_eye_illum: &'a mut bool,
    pub show_info_panel: &'a mut bool,
    pub show_properties: &'a mut bool,
    pub center_camera_requested: &'a mut bool,
    pub ui_state: &'a mut MdlInspectorUiState,
    pub es: bool,
    pub dark: bool,
}

pub(crate) struct MdlMaterialsContext<'a> {
    pub model: &'a BakedModel,
    pub resolved_textures: &'a [Option<ResolvedTexture>],
    pub eye_mat_mask: &'a [bool],
    pub embedded_anims: &'a [(&'a StudioAnimDesc, usize)],
    pub skin: &'a mut usize,
    pub selected_bone: &'a mut usize,
    pub skeleton_mode: &'a mut bool,
    pub show_info_panel: &'a mut bool,
    pub jump_to_entry: &'a mut Option<String>,
    pub play_embedded_seq: &'a mut Option<usize>,
    pub ui_state: &'a mut MdlInspectorUiState,
    pub icons: &'a crate::icons::IconAtlas,
    pub es: bool,
    pub dark: bool,
}

fn section_frame(dark: bool) -> egui::Frame {
    egui::Frame::NONE
        .fill(if dark { HL_WELL } else { LT_WELL })
        .stroke(Stroke::new(1.0_f32, border_color(dark)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(8))
}

fn pill_badge(ui: &mut egui::Ui, label: &str, fill: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(10.0).strong().color(fg));
        });
}

fn fmt_bytes_exact(b: usize) -> String {
    if b >= 1024 * 1024 {
        format!("{b} B ({:.2} MB)", b as f64 / (1024.0 * 1024.0))
    } else if b >= 1024 {
        format!("{b} B ({:.1} KB)", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

fn kpi_tile(ui: &mut egui::Ui, width: f32, label: &str, value: &str, accent: Color32, dark: bool) {
    egui::Frame::NONE
        .fill(if dark { Color32::from_rgb(28, 32, 40) } else { Color32::from_rgb(238, 241, 247) })
        .stroke(Stroke::new(1.0_f32, border_color(dark)))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.set_width(width.max(58.0));
            ui.label(egui::RichText::new(value).strong().size(12.5).color(accent));
            ui.add(egui::Label::new(egui::RichText::new(label).size(10.0).color(text_secondary(dark))).truncate());
        });
}

fn collect_shader_badges(
    tex: Option<&ResolvedTexture>,
    is_eye: bool,
    es: bool,
    dark: bool,
) -> Vec<(String, Color32, Color32)> {
    let mut out = Vec::new();
    let badge_bg = if dark { Color32::from_rgb(40, 46, 58) } else { Color32::from_rgb(218, 224, 234) };
    let badge_fg = text_primary(dark);
    if is_eye {
        out.push(("EyeRefract".into(), Color32::from_rgba_unmultiplied(80, 175, 245, 42), cool_color(dark)));
    }
    let Some(t) = tex else {
        return out;
    };
    if t.no_draw {
        out.push(("$no_draw".into(), badge_bg, text_muted(dark)));
        return out;
    }
    let sp = t.shader_props;
    if sp.pulse_npr {
        out.push(("Pulse NPR".into(), Color32::from_rgba_unmultiplied(235, 160, 62, 45), accent_color(dark)));
    }
    if sp.pulse_pbr {
        out.push((
            format!("Pulse PBR R{:.2} M{:.2}", sp.roughness, sp.metallic),
            Color32::from_rgba_unmultiplied(112, 184, 242, 42),
            cool_color(dark),
        ));
    }
    if sp.halflambert {
        out.push(("HalfLambert".into(), badge_bg, badge_fg));
    }
    if sp.phong {
        out.push((format!("Phong {:.0}", sp.phong_exponent), badge_bg, badge_fg));
    }
    if sp.rimlight {
        out.push(("Rimlight".into(), badge_bg, badge_fg));
    }
    if sp.selfillum {
        out.push(("SelfIllum".into(), Color32::from_rgba_unmultiplied(235, 196, 72, 42), accent_color(dark)));
    }
    if sp.has_bumpmap {
        out.push(("NormalMap".into(), badge_bg, badge_fg));
    }
    match t.transparency {
        TransparencyMode::AlphaTest => out.push((format!("AlphaTest {:.2}", t.alpha_test_ref), badge_bg, badge_fg)),
        TransparencyMode::Translucent => out.push(("Translucent".into(), badge_bg, badge_fg)),
        TransparencyMode::None => {}
    }
    if !t.health_proxy_colors.is_empty() {
        let lbl = if es {
            format!("Health ({} pasos)", t.health_proxy_colors.len())
        } else {
            format!("Health ({} steps)", t.health_proxy_colors.len())
        };
        out.push((lbl, Color32::from_rgba_unmultiplied(76, 198, 142, 38), HL_OK));
    }
    out
}

fn export_qc_dialog(model: &BakedModel) {
    let stem = model
        .name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("model")
        .trim_end_matches(".mdl");
    if let Some(path) = rfd::FileDialog::new()
        .set_file_name(format!("{stem}.qc"))
        .add_filter("Source QC Script", &["qc"])
        .save_file()
    {
        let _ = std::fs::write(path, model.generate_qc_summary());
    }
}

fn build_properties_report(ctx: &MdlPropertiesContext<'_>) -> String {
    let m = ctx.model;
    let tri_count: usize = m.meshes.iter().map(|sm| sm.indices.len() / 3).sum();
    let total = ctx.source_mdl_bytes + ctx.source_vvd_bytes + ctx.source_vtx_bytes + ctx.source_phy_bytes;
    let dx = (m.hull_max[0] - m.hull_min[0]).abs();
    let dy = (m.hull_max[1] - m.hull_min[1]).abs();
    let dz = (m.hull_max[2] - m.hull_min[2]).abs();
    let jiggle_cnt = m.bones.iter().filter(|b| b.jiggle.is_some()).count();
    let hb_cnt: usize = m.ext.hitbox_sets.iter().map(|s| s.hitboxes.len()).sum();
    format!(
        "Model: {}.mdl\nInternal: {}\nFormat: MDL v{} / VTX v{}\nSize: {} (MDL {} | VVD {} | VTX {} | PHY {})\nGeometry: {} verts | {} tris | {} meshes | {} bones | {} LODs | {} skins\nBounds (Y-up u): {:.1} x {:.1} x {:.1} ({:.2} x {:.2} x {:.2} m)\nPhysics/Extra: {} jigglebones | {} hitboxes | {} attachments | {} flex ctrls | {}/{} VMTs",
        ctx.source_base_path,
        m.name,
        m.mdl_version,
        m.vtx_version,
        fmt_bytes_exact(total),
        ctx.source_mdl_bytes,
        ctx.source_vvd_bytes,
        ctx.source_vtx_bytes,
        ctx.source_phy_bytes,
        m.vertices.len(),
        tri_count,
        m.meshes.len(),
        m.bones.len(),
        m.lod_count,
        m.skins.len(),
        dx,
        dy,
        dz,
        dx * 0.0254,
        dy * 0.0254,
        dz * 0.0254,
        jiggle_cnt,
        hb_cnt,
        m.ext.attachments.len(),
        m.flex_controllers.len(),
        ctx.found_vmt_count,
        m.material_names.len(),
    )
}

/// Renders the right-hand "Propiedades del modelo 3D" inspector cleanly bounded inside the panel width
/// with clear typography, proportional file size breakdown, KPI tiles, and direct layer controls.
pub(crate) fn show_properties_panel(ui: &mut egui::Ui, ctx: MdlPropertiesContext<'_>) {
    let dark = ctx.dark;
    let es = ctx.es;
    let accent = accent_color(dark);

    egui::SidePanel::right("mdl_properties_panel")
        .resizable(true)
        .default_width(340.0)
        .min_width(280.0)
        .max_width(safe_side_panel_max_width(ui.ctx(), 280.0, 0.44, 520.0))
        .frame(
            egui::Frame::NONE
                .fill(if dark { HL_PANEL } else { LT_PANEL })
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                .corner_radius(CornerRadius::same(8)),
        )
        .show_inside(ui, |ui| {
            let model = ctx.model;
            let tri_count: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
            let total_bytes =
                ctx.source_mdl_bytes + ctx.source_vvd_bytes + ctx.source_vtx_bytes + ctx.source_phy_bytes;
            let now = ui.input(|i| i.time);
            let panel_w = ui.available_width().max(240.0);

            // Header bar (strictly bounded within panel_w)
            ui.set_max_width(panel_w);
            ui.horizontal(|ui| {
                ui.set_max_width(panel_w);
                ui.label(
                    egui::RichText::new(if es { "Propiedades 3D" } else { "3D Properties" })
                        .strong()
                        .size(13.5)
                        .color(accent),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(egui::RichText::new("×").size(12.0)).min_size(Vec2::new(22.0, 20.0)))
                        .on_hover_text(if es { "Cerrar propiedades" } else { "Close properties" })
                        .clicked()
                    {
                        *ctx.show_properties = false;
                    }
                    let copied = ctx.ui_state.info_copied_at.is_some_and(|t| now - t < 1.8);
                    let copy_lbl = if copied {
                        if es { "✓ Copiado" } else { "✓ Copied" }
                    } else if es {
                        "Copiar info"
                    } else {
                        "Copy info"
                    };
                    if ui.add(segment_button(copy_lbl, copied, dark)).clicked() {
                        ui.ctx().copy_text(build_properties_report(&ctx));
                        ctx.ui_state.info_copied_at = Some(now);
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let fmt_fill = if dark { Color32::from_rgb(38, 44, 56) } else { Color32::from_rgb(220, 226, 236) };
                pill_badge(
                    ui,
                    &format!("MDL v{} · VTX v{}", model.mdl_version, model.vtx_version),
                    fmt_fill,
                    text_primary(dark),
                );
                if ctx.phy_data.is_some() {
                    pill_badge(ui, ".PHY", Color32::from_rgba_unmultiplied(76, 198, 142, 42), HL_OK);
                }
                if ctx.is_biped {
                    pill_badge(ui, "BIPED", Color32::from_rgba_unmultiplied(112, 184, 242, 42), cool_color(dark));
                }
                if model.has_faceposer() {
                    pill_badge(ui, "FACEPOSER", Color32::from_rgba_unmultiplied(235, 160, 62, 42), accent);
                }
            });
            ui.add_space(6.0);

            let inner_w = (panel_w - 10.0).max(200.0);
            egui::ScrollArea::vertical()
                .id_salt("mdl_props_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(inner_w);
                    ui.spacing_mut().item_spacing.y = 7.0;

                    // SECTION 1: Files & Weight
                    section_frame(dark).show(ui, |ui| {
                        let card_w = (inner_w - 18.0).max(170.0);
                        ui.set_max_width(card_w);
                        ui.label(
                            egui::RichText::new(if es { "ARCHIVOS Y PESO" } else { "FILES & SIZE" })
                                .strong()
                                .size(10.5)
                                .color(text_secondary(dark)),
                        );
                        ui.add_space(4.0);

                        let mdl_path = format!("{}.mdl", ctx.source_base_path);
                        ui.horizontal(|ui| {
                            ui.set_max_width(card_w);
                            ui.label(egui::RichText::new(if es { "Archivo:" } else { "File:" }).size(11.0).color(text_muted(dark)));
                            ui.add(egui::Label::new(egui::RichText::new(&mdl_path).monospace().size(11.0).color(text_primary(dark))).truncate());
                        });
                        if !model.name.is_empty() {
                            ui.horizontal(|ui| {
                                ui.set_max_width(card_w);
                                ui.label(egui::RichText::new("Interno:").size(11.0).color(text_muted(dark)));
                                ui.add(egui::Label::new(egui::RichText::new(&model.name).monospace().size(11.0).color(text_secondary(dark))).truncate());
                            });
                        }

                        if total_bytes > 0 {
                            ui.add_space(4.0);
                            let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 6.0), Sense::hover());
                            let painter = ui.painter();
                            painter.rect_filled(bar_rect, CornerRadius::same(3), if dark { Color32::from_rgb(16, 18, 22) } else { Color32::from_rgb(212, 218, 228) });
                            let segments = [
                                (ctx.source_mdl_bytes, Color32::from_rgb(235, 160, 62)),
                                (ctx.source_vvd_bytes, Color32::from_rgb(94, 164, 244)),
                                (ctx.source_vtx_bytes, Color32::from_rgb(76, 198, 142)),
                                (ctx.source_phy_bytes, Color32::from_rgb(184, 128, 244)),
                            ];
                            let mut cur_x = bar_rect.left();
                            for (sz, col) in segments {
                                if sz == 0 {
                                    continue;
                                }
                                let seg_w = (card_w * (sz as f32 / total_bytes as f32)).max(2.0);
                                let seg_r = egui::Rect::from_min_max(
                                    egui::pos2(cur_x, bar_rect.top()),
                                    egui::pos2((cur_x + seg_w).min(bar_rect.right()), bar_rect.bottom()),
                                );
                                painter.rect_filled(seg_r, CornerRadius::same(2), col);
                                cur_x += seg_w;
                            }
                        }

                        ui.add_space(4.0);
                        egui::Grid::new("mdl_props_sizes_grid")
                            .num_columns(2)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                let row = |ui: &mut egui::Ui, label: &str, col: Color32, sz: usize| {
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                        ui.painter().circle_filled(dot.center(), 3.2, col);
                                        ui.label(egui::RichText::new(label).size(11.0).color(text_secondary(dark)));
                                    });
                                    ui.label(egui::RichText::new(fmt_bytes_exact(sz)).monospace().size(11.0).color(text_primary(dark)));
                                    ui.end_row();
                                };
                                row(ui, ".mdl", Color32::from_rgb(235, 160, 62), ctx.source_mdl_bytes);
                                row(ui, ".vvd", Color32::from_rgb(94, 164, 244), ctx.source_vvd_bytes);
                                row(ui, ".vtx", Color32::from_rgb(76, 198, 142), ctx.source_vtx_bytes);
                                if ctx.source_phy_bytes > 0 {
                                    row(ui, ".phy", Color32::from_rgb(184, 128, 244), ctx.source_phy_bytes);
                                }
                                ui.label(egui::RichText::new("Total").strong().size(11.0).color(text_secondary(dark)));
                                ui.label(egui::RichText::new(fmt_bytes_exact(total_bytes)).strong().monospace().size(11.0).color(accent));
                                ui.end_row();
                            });
                    });

                    // SECTION 2: Geometry & Bounds
                    section_frame(dark).show(ui, |ui| {
                        let card_w = (inner_w - 18.0).max(170.0);
                        ui.set_max_width(card_w);
                        ui.label(
                            egui::RichText::new(if es { "GEOMETRÍA Y DIMENSIONES" } else { "GEOMETRY & BOUNDS" })
                                .strong()
                                .size(10.5)
                                .color(text_secondary(dark)),
                        );
                        ui.add_space(4.0);
                        let tile_w = ((card_w - 16.0) / 3.0).floor().max(56.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                            kpi_tile(ui, tile_w, if es { "Vértices" } else { "Vertices" }, &model.vertices.len().to_string(), accent, dark);
                            kpi_tile(ui, tile_w, if es { "Triángulos" } else { "Triangles" }, &tri_count.to_string(), cool_color(dark), dark);
                            kpi_tile(ui, tile_w, if es { "Mallas" } else { "Meshes" }, &model.meshes.len().to_string(), text_primary(dark), dark);
                            kpi_tile(ui, tile_w, if es { "Huesos" } else { "Bones" }, &model.bones.len().to_string(), text_primary(dark), dark);
                            kpi_tile(ui, tile_w, "LODs", &format!("{}/{}", ctx.current_lod + 1, model.lod_count.max(1)), text_primary(dark), dark);
                            kpi_tile(ui, tile_w, "Skins", &format!("{}/{}", ctx.skin, model.skins.len().max(1)), text_primary(dark), dark);
                        });
                        ui.add_space(5.0);
                        let dx = (model.hull_max[0] - model.hull_min[0]).abs();
                        let dy = (model.hull_max[1] - model.hull_min[1]).abs();
                        let dz = (model.hull_max[2] - model.hull_min[2]).abs();
                        egui::Grid::new("mdl_props_bounds_grid")
                            .num_columns(2)
                            .spacing([10.0, 3.0])
                            .show(ui, |ui| {
                                let row = |ui: &mut egui::Ui, k: &str, v: String| {
                                    ui.label(egui::RichText::new(k).size(10.5).color(text_muted(dark)));
                                    ui.add(egui::Label::new(egui::RichText::new(v).monospace().size(10.5).color(text_primary(dark))).wrap());
                                    ui.end_row();
                                };
                                row(
                                    ui,
                                    if es { "Escala:" } else { "Extent:" },
                                    format!("{dx:.1}×{dz:.1}×{dy:.1} u ({:.2} m)", dy * 0.0254),
                                );
                                if model.ext.mesh_stats.surface_area > 0.0 {
                                    row(
                                        ui,
                                        if es { "Área C++:" } else { "Area (C++):" },
                                        format!(
                                            "{:.1} u² ({:.2} m² · arista {:.2}u)",
                                            model.ext.mesh_stats.surface_area,
                                            model.ext.mesh_stats.surface_area * 0.00064516,
                                            model.ext.mesh_stats.avg_edge_length
                                        ),
                                    );
                                }
                                row(ui, "Flags:", format!("0x{:08X}", model.ext.flags as u32));
                                row(
                                    ui,
                                    "EyePos:",
                                    format!("[{:.1}, {:.1}, {:.1}]", model.ext.eye_pos_src[0], model.ext.eye_pos_src[1], model.ext.eye_pos_src[2]),
                                );
                                row(
                                    ui,
                                    "IllumPos:",
                                    format!("[{:.1}, {:.1}, {:.1}]", model.ext.illum_pos_src[0], model.ext.illum_pos_src[1], model.ext.illum_pos_src[2]),
                                );
                            });
                    });

                    // SECTION 3: Physics, Layers & Materials (strictly 3-column aligned Grid — ZERO clipping!)
                    section_frame(dark).show(ui, |ui| {
                        let card_w = (inner_w - 18.0).max(170.0);
                        ui.set_max_width(card_w);
                        ui.label(
                            egui::RichText::new(if es { "FÍSICA, CAPAS Y MATERIALES" } else { "PHYSICS, LAYERS & MATERIALS" })
                                .strong()
                                .size(10.5)
                                .color(text_secondary(dark)),
                        );
                        ui.add_space(4.0);
                        let jiggle_cnt = model.bones.iter().filter(|b| b.jiggle.is_some()).count();
                        let proc_cnt = model.bones.iter().filter(|b| b.proc_bone.is_some()).count();
                        let hb_cnt: usize = model.ext.hitbox_sets.iter().map(|s| s.hitboxes.len()).sum();
                        let (phy_solids, phy_cons) = ctx
                            .phy_data
                            .map(|p| (p.solids.len(), p.constraints.len()))
                            .unwrap_or((0, 0));
                        let tex_vram_bytes: usize = ctx
                            .resolved_textures
                            .iter()
                            .flatten()
                            .map(|t| (t.width as usize * t.height as usize * 4) * (1 + t.extra_frames.len()))
                            .sum();
                        let bump_cnt = ctx
                            .resolved_textures
                            .iter()
                            .flatten()
                            .filter(|t| t.shader_props.has_bumpmap)
                            .count();

                        let vmt_col = if ctx.found_vmt_count >= model.material_names.len() { HL_OK } else { accent };
                        egui::Grid::new("mdl_props_caps_grid")
                            .num_columns(3)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("VMTs").size(11.0).color(text_secondary(dark)));
                                ui.label(egui::RichText::new(format!("{}/{}", ctx.found_vmt_count, model.material_names.len())).monospace().strong().size(11.0).color(vmt_col));
                                if ui.add(segment_button(if es { "Ver" } else { "View" }, *ctx.show_info_panel, dark)).clicked() {
                                    *ctx.show_info_panel = !*ctx.show_info_panel;
                                }
                                ui.end_row();

                                let mut cap_row = |lbl: &str, val: String, flag: &mut bool, enabled: bool| {
                                    ui.label(egui::RichText::new(lbl).size(11.0).color(text_secondary(dark)));
                                    ui.label(egui::RichText::new(val).monospace().size(11.0).color(text_primary(dark)));
                                    let b_txt = if *flag {
                                        if es { "Activo" } else { "On" }
                                    } else if es {
                                        "Ver 3D"
                                    } else {
                                        "Show"
                                    };
                                    if ui.add_enabled(enabled, segment_button(b_txt, *flag, dark)).clicked() {
                                        *flag = !*flag;
                                    }
                                    ui.end_row();
                                };
                                cap_row("Hitboxes", format!("{hb_cnt} ({} sets)", model.ext.hitbox_sets.len()), ctx.show_hitboxes, hb_cnt > 0);
                                cap_row(".PHY", format!("{phy_solids} sol / {phy_cons} jnt"), ctx.show_phy_collision, ctx.phy_data.is_some());
                                cap_row("Attachments", format!("{}", model.ext.attachments.len()), ctx.show_attachments, !model.ext.attachments.is_empty());
                                cap_row("Jigglebones", format!("{jiggle_cnt}"), ctx.show_jiggle_cones, jiggle_cnt > 0);
                                cap_row(if es { "Ojos / Illum" } else { "Eyes / Illum" }, format!("{} ojos", model.eyeballs.len()), ctx.show_eye_illum, true);
                            });

                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "VRAM: {} · Bump: {bump_cnt} · Bodygroups: {} ({} presets)",
                                    fmt_bytes_exact(tex_vram_bytes),
                                    model.bodyparts.len(),
                                    model.ext.bodygroup_presets.len(),
                                ))
                                .size(10.5)
                                .color(text_muted(dark)),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "Faceposer: {} ctrl · {} morphs · {} drivers · Proc: {proc_cnt}",
                                    model.flex_controllers.len(),
                                    model.flex_morphs.len(),
                                    model.ext.bone_flex_drivers.len(),
                                ))
                                .size(10.5)
                                .color(text_muted(dark)),
                            )
                            .wrap(),
                        );
                    });

                    // SECTION 4: Quick Actions
                    section_frame(dark).show(ui, |ui| {
                        let card_w = (inner_w - 18.0).max(170.0);
                        ui.set_max_width(card_w);
                        ui.label(
                            egui::RichText::new(if es { "ACCIONES RÁPIDAS" } else { "QUICK ACTIONS" })
                                .strong()
                                .size(10.5)
                                .color(text_secondary(dark)),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                            if ui.add(segment_button(if es { "Copiar .QC" } else { "Copy .QC" }, false, dark)).clicked() {
                                ui.ctx().copy_text(model.generate_qc_summary());
                                ctx.ui_state.qc_copied_at = Some(now);
                            }
                            if ui.add(segment_button(if es { "Guardar .QC..." } else { "Save .QC..." }, false, dark)).clicked() {
                                export_qc_dialog(model);
                            }
                            if ui.add(segment_button(if es { "Centrar cámara" } else { "Center view" }, false, dark)).clicked() {
                                *ctx.center_camera_requested = true;
                            }
                            let mat_btn = if *ctx.show_info_panel {
                                if es { "Ocultar Materiales" } else { "Hide Materials" }
                            } else if es {
                                "Abrir Materiales"
                            } else {
                                "Open Materials"
                            };
                            if ui.add(segment_button(mat_btn, *ctx.show_info_panel, dark)).clicked() {
                                *ctx.show_info_panel = !*ctx.show_info_panel;
                            }
                        });
                    });
                });
        });
}

/// Renders the right-side "Materiales & QC Studio" inspector panel cleanly with
/// VTF texture thumbnails (`?` icon fallback when missing), generated `.QC`, Bones, and Sequences.
pub(crate) fn show_materials_panel(ui: &mut egui::Ui, ctx: MdlMaterialsContext<'_>) {
    let dark = ctx.dark;
    let es = ctx.es;
    let accent = accent_color(dark);

    if ctx.ui_state.mat_thumbs.len() != ctx.resolved_textures.len() {
        ctx.ui_state.mat_thumbs = build_material_thumbnails(ui.ctx(), ctx.resolved_textures);
    }

    egui::SidePanel::right("mdl_info_panel")
        .resizable(true)
        .default_width(360.0)
        .min_width(285.0)
        .max_width(safe_side_panel_max_width(ui.ctx(), 285.0, 0.45, 540.0))
        .frame(
            egui::Frame::NONE
                .fill(if dark { HL_PANEL } else { LT_PANEL })
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                .corner_radius(CornerRadius::same(4)),
        )
        .show_inside(ui, |ui| {
            let model = ctx.model;
            let resolved_cnt = ctx.resolved_textures.iter().filter(|t| t.is_some()).count();
            let total_mats = model.material_names.len();
            let now = ui.input(|i| i.time);
            let panel_w = ui.available_width().max(260.0);
            ui.set_max_width(panel_w);

            // Tab header bar
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                let mat_lbl = if es {
                    format!("Materiales ({resolved_cnt}/{total_mats})")
                } else {
                    format!("Materials ({resolved_cnt}/{total_mats})")
                };
                if ui.add(segment_button(&mat_lbl, ctx.ui_state.info_tab == MdlInfoTab::Materials, dark)).clicked() {
                    ctx.ui_state.info_tab = MdlInfoTab::Materials;
                }
                if ui.add(segment_button(".QC Script", ctx.ui_state.info_tab == MdlInfoTab::Qc, dark)).clicked() {
                    ctx.ui_state.info_tab = MdlInfoTab::Qc;
                }
                let skel_lbl = if es {
                    format!("Esqueleto ({}h)", model.bones.len())
                } else {
                    format!("Skeleton ({}b)", model.bones.len())
                };
                if ui.add(segment_button(&skel_lbl, ctx.ui_state.info_tab == MdlInfoTab::Skeleton, dark)).clicked() {
                    ctx.ui_state.info_tab = MdlInfoTab::Skeleton;
                }
                let seq_lbl = if es {
                    format!("Secuencias ({})", ctx.embedded_anims.len())
                } else {
                    format!("Sequences ({})", ctx.embedded_anims.len())
                };
                if ui.add(segment_button(&seq_lbl, ctx.ui_state.info_tab == MdlInfoTab::Sequences, dark)).clicked() {
                    ctx.ui_state.info_tab = MdlInfoTab::Sequences;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(egui::RichText::new("×").size(12.0)).min_size(Vec2::new(22.0, 20.0)))
                        .on_hover_text(if es { "Cerrar Materiales" } else { "Close Materials" })
                        .clicked()
                    {
                        *ctx.show_info_panel = false;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "MDL v{} · VTX v{} · {} vtx · {} mallas",
                            model.mdl_version,
                            model.vtx_version,
                            model.vertices.len(),
                            model.meshes.len(),
                        ))
                        .size(11.0)
                        .color(text_secondary(dark)),
                    );
                });
            });
            ui.add_space(5.0);

            let inner_w = (panel_w - 10.0).max(240.0);
            match ctx.ui_state.info_tab {
                MdlInfoTab::Materials => {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut ctx.ui_state.mat_filter)
                                .hint_text(if es { "Filtrar material o ruta VMT..." } else { "Filter material or VMT path..." })
                                .desired_width(205.0),
                        );
                        if !ctx.ui_state.mat_filter.is_empty() && ui.small_button("×").clicked() {
                            ctx.ui_state.mat_filter.clear();
                        }
                        if model.skins.len() > 1 {
                            ui.label(egui::RichText::new("Skin:").size(11.0).color(text_secondary(dark)));
                            for si in 0..model.skins.len().min(10) {
                                if ui.add(segment_button(&si.to_string(), *ctx.skin == si, dark)).clicked() {
                                    *ctx.skin = si;
                                }
                            }
                        }
                        if !model.material_dirs.is_empty() {
                            let cd_text = model
                                .material_dirs
                                .iter()
                                .map(|d| format!("materials/{}", d.trim_start_matches("materials/")))
                                .collect::<Vec<_>>()
                                .join(" | ");
                            ui.label(egui::RichText::new(format!("$cdmaterials ({})", model.material_dirs.len())).size(10.5).color(text_muted(dark)))
                                .on_hover_text(cd_text);
                        }
                    });
                    ui.add_space(5.0);

                    let q = ctx.ui_state.mat_filter.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("mdl_materials_cards_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(inner_w);
                            ui.spacing_mut().item_spacing.y = 5.0;
                            let card_w = (inner_w - 18.0).max(200.0);
                            for (mi, mat_name) in model.material_names.iter().enumerate() {
                                let tex = ctx.resolved_textures.get(mi).and_then(|o| o.as_ref());
                                let vmt_str = tex.map(|t| t.vmt_path.as_str()).unwrap_or("");
                                if !q.is_empty()
                                    && !mat_name.to_ascii_lowercase().contains(&q)
                                    && !vmt_str.to_ascii_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let is_eye = ctx.eye_mat_mask.get(mi).copied().unwrap_or(false);
                                let thumb_opt = ctx.ui_state.mat_thumbs.get(mi).and_then(|o| o.as_ref());
                                section_frame(dark).show(ui, |ui| {
                                    ui.set_max_width(card_w);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 9.0;
                                        let thumb_sz = 46.0;
                                        let (t_rect, _) = ui.allocate_exact_size(Vec2::splat(thumb_sz), Sense::hover());
                                        let t_bg = if dark { Color32::from_rgb(20, 22, 24) } else { Color32::from_rgb(248, 250, 252) };
                                        ui.painter().rect_filled(t_rect, CornerRadius::same(4), t_bg);
                                        ui.painter().rect_stroke(
                                            t_rect,
                                            CornerRadius::same(4),
                                            Stroke::new(1.0_f32, border_color(dark)),
                                            egui::StrokeKind::Inside,
                                        );
                                        if let Some(thumb) = thumb_opt {
                                            ui.painter().image(
                                                thumb.id(),
                                                t_rect.shrink(2.0),
                                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                        } else if let Some(qtex) = ctx.icons.ui_icon("missing_question") {
                                            ui.painter().image(
                                                qtex.id(),
                                                t_rect.shrink(8.0),
                                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                if dark { Color32::from_rgb(212, 216, 222) } else { Color32::from_rgb(24, 28, 34) },
                                            );
                                        }

                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                                                ui.label(egui::RichText::new(format!("#{mi}")).monospace().strong().size(11.0).color(accent));
                                                ui.label(egui::RichText::new(mat_name).strong().size(12.0).color(text_primary(dark)));

                                                match tex {
                                                    Some(t) if t.no_draw => {
                                                        pill_badge(ui, "$no_draw", if dark { Color32::from_rgb(44, 48, 56) } else { Color32::from_rgb(214, 218, 226) }, text_muted(dark));
                                                    }
                                                    Some(t) => {
                                                        pill_badge(ui, "OK", Color32::from_rgba_unmultiplied(76, 198, 142, 38), HL_OK);
                                                        let frames_txt = if t.extra_frames.is_empty() {
                                                            format!("{}×{}", t.width, t.height)
                                                        } else {
                                                            format!("{}×{} ({}f)", t.width, t.height, 1 + t.extra_frames.len())
                                                        };
                                                        ui.label(egui::RichText::new(frames_txt).monospace().size(10.5).color(text_secondary(dark)));
                                                    }
                                                    None => {
                                                        pill_badge(ui, if es { "Falta VMT" } else { "Missing VMT" }, Color32::from_rgba_unmultiplied(232, 104, 88, 40), HL_BAD);
                                                    }
                                                }
                                            });

                                            if let Some(t) = tex {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                                                    if !t.vmt_path.starts_with("embedded:") && ui.link(&t.vmt_path).clicked() {
                                                        *ctx.jump_to_entry = Some(t.vmt_path.clone());
                                                    }
                                                    if ui.small_button(if es { "Copiar" } else { "Copy" }).clicked() {
                                                        ui.ctx().copy_text(t.vmt_path.clone());
                                                    }
                                                });
                                            }

                                            let badges = collect_shader_badges(tex, is_eye, es, dark);
                                            if !badges.is_empty() {
                                                ui.add_space(2.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                                                    for (lbl, bg, fg) in badges {
                                                        pill_badge(ui, &lbl, bg, fg);
                                                    }
                                                });
                                            }
                                        });
                                    });
                                });
                            }
                        });
                }

                MdlInfoTab::Qc => {
                    let qc = model.generate_qc_summary();
                    ui.horizontal(|ui| {
                        let copied = ctx.ui_state.qc_copied_at.is_some_and(|t| now - t < 1.8);
                        let copy_lbl = if copied {
                            if es { "✓ .QC Copiado" } else { "✓ .QC Copied" }
                        } else if es {
                            "Copiar .QC"
                        } else {
                            "Copy .QC"
                        };
                        if ui.add(segment_button(copy_lbl, copied, dark)).clicked() {
                            ui.ctx().copy_text(qc.clone());
                            ctx.ui_state.qc_copied_at = Some(now);
                        }
                        if ui.add(segment_button(if es { "Guardar .QC..." } else { "Save .QC..." }, false, dark)).clicked() {
                            export_qc_dialog(model);
                        }
                        ui.label(
                            egui::RichText::new(format!("{} líneas", qc.lines().count()))
                                .size(11.0)
                                .color(text_secondary(dark)),
                        );
                    });
                    ui.add_space(4.0);
                    section_frame(dark).show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("mdl_qc_summary")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_max_width((inner_w - 18.0).max(200.0));
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(qc)
                                            .monospace()
                                            .size(11.0)
                                            .color(text_secondary(dark)),
                                    )
                                    .wrap(),
                                );
                            });
                    });
                }

                MdlInfoTab::Skeleton => {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut ctx.ui_state.bone_filter)
                                .hint_text(if es { "Buscar hueso por nombre..." } else { "Search bone by name..." })
                                .desired_width(205.0),
                        );
                        ui.label(
                            egui::RichText::new(if es {
                                "Clic en un hueso para seleccionarlo en Mover Esqueleto"
                            } else {
                                "Click a bone to select it in Skeleton Mode"
                            })
                            .size(10.5)
                            .color(text_secondary(dark)),
                        );
                    });
                    ui.add_space(4.0);
                    let q = ctx.ui_state.bone_filter.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("mdl_skel_inspector_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(inner_w);
                            for (bi, b) in model.bones.iter().enumerate() {
                                if !q.is_empty() && !b.name.to_ascii_lowercase().contains(&q) {
                                    continue;
                                }
                                let selected = *ctx.selected_bone == bi;
                                ui.horizontal_wrapped(|ui| {
                                    let p_name = usize::try_from(b.parent)
                                        .ok()
                                        .and_then(|pi| model.bones.get(pi))
                                        .map(|pb| pb.name.as_str())
                                        .unwrap_or("root");
                                    if ui
                                        .selectable_label(selected, format!("#{bi:<3} {}", b.name))
                                        .clicked()
                                    {
                                        *ctx.selected_bone = bi;
                                        *ctx.skeleton_mode = true;
                                    }
                                    ui.label(egui::RichText::new(format!("← {p_name}")).size(10.5).color(text_muted(dark)));
                                    if b.jiggle.is_some() {
                                        pill_badge(ui, "JIGGLE", Color32::from_rgba_unmultiplied(235, 160, 62, 36), accent);
                                    }
                                    match b.proc_bone {
                                        Some(MdlBoneProc::QuatInterp(_)) => {
                                            pill_badge(ui, "QUATINTERP", Color32::from_rgba_unmultiplied(112, 184, 242, 36), cool_color(dark));
                                        }
                                        Some(MdlBoneProc::AimAt(_)) => {
                                            pill_badge(ui, "AIMAT", Color32::from_rgba_unmultiplied(112, 184, 242, 36), cool_color(dark));
                                        }
                                        None => {}
                                    }
                                });
                            }
                        });
                }

                MdlInfoTab::Sequences => {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut ctx.ui_state.seq_filter)
                                .hint_text(if es { "Filtrar secuencia embebida..." } else { "Filter embedded sequence..." })
                                .desired_width(205.0),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "PoseParams: {} · FlexCtrls: {}",
                                model.ext.pose_params.len(),
                                model.flex_controllers.len()
                            ))
                            .size(10.5)
                            .color(text_secondary(dark)),
                        );
                    });
                    ui.add_space(4.0);
                    let q = ctx.ui_state.seq_filter.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("mdl_seqs_inspector_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(inner_w);
                            if ctx.embedded_anims.is_empty() {
                                ui.label(
                                    egui::RichText::new(if es {
                                        "Este modelo no contiene secuencias embebidas (usa ANIMACIONES NATIVAS DE SOURCE)."
                                    } else {
                                        "This model has no embedded sequences (use Native Source Animations)."
                                    })
                                    .size(11.0)
                                    .color(text_secondary(dark)),
                                );
                            } else {
                                for &(anim, seq_idx) in ctx.embedded_anims {
                                    let clean = anim.name.trim_start_matches('@');
                                    if !q.is_empty() && !clean.to_ascii_lowercase().contains(&q) {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        if ui.small_button("▶").clicked() {
                                            *ctx.play_embedded_seq = Some(seq_idx);
                                        }
                                        ui.label(egui::RichText::new(clean).strong().size(11.5).color(text_primary(dark)));
                                        ui.label(
                                            egui::RichText::new(format!("{}f @ {:.0}fps", anim.num_frames, anim.fps))
                                                .monospace()
                                                .size(10.5)
                                                .color(text_secondary(dark)),
                                        );
                                    });
                                }
                            }
                        });
                }
            }
        });
}

fn build_material_thumbnails(
    ctx: &egui::Context,
    resolved: &[Option<ResolvedTexture>],
) -> Vec<Option<egui::TextureHandle>> {
    resolved
        .iter()
        .enumerate()
        .map(|(mi, opt)| {
            let t = opt.as_ref()?;
            if t.no_draw || t.width == 0 || t.height == 0 || t.rgba.len() < (t.width * t.height * 4) as usize {
                return None;
            }
            let max_dim = 64usize;
            let sw = t.width as usize;
            let sh = t.height as usize;
            let (dw, dh) = if sw <= max_dim && sh <= max_dim {
                (sw, sh)
            } else if sw >= sh {
                (max_dim, (sh * max_dim / sw).max(1))
            } else {
                ((sw * max_dim / sh).max(1), max_dim)
            };
            let mut dst = vec![0u8; dw * dh * 4];
            for y in 0..dh {
                let sy = (y * sh / dh).min(sh - 1);
                for x in 0..dw {
                    let sx = (x * sw / dw).min(sw - 1);
                    let si = (sy * sw + sx) * 4;
                    let di = (y * dw + x) * 4;
                    dst[di..di + 4].copy_from_slice(&t.rgba[si..si + 4]);
                }
            }
            let ci = egui::ColorImage::from_rgba_unmultiplied([dw, dh], &dst);
            Some(ctx.load_texture(
                format!("mdl_mat_thumb_{mi}_{}_{}", t.width, t.height),
                ci,
                egui::TextureOptions::LINEAR,
            ))
        })
        .collect()
}
