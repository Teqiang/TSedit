use crate::asset_context::{read_pack_ci, LinkedAssetContext};
use crate::i18n::tr;
use crate::mdl_preview::{
    camera_speed_control, camera_speed_control_col, draw_gizmo_center_button, draw_nav_gizmo,
    paint_expand_fullscreen_button, paint_eye_toggle_button, render_model_pass,
    render_model_pass_sfm, resolve_vmt_texture_with, upload_model_to_gpu, InGameEnvPreset,
    MdlGpuState, ResolvedTexture, SfmLightKind, SfmSceneLight, SfmSceneRenderEnv, ShadingMode,
    TransparencyMode,
};
use crate::options::AppLanguage;
use crate::theme::{
    accent_color, border_color, cool_color, ruled_button, safe_side_panel_max_width,
    segment_button, slite_bar, text_muted, text_primary, text_secondary, well_frame, HL_BAD,
    HL_OK, HL_PANEL, LT_PANEL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};
use glam::{Mat3, Quat, Vec3};
use rodio::{Decoder, OutputStream, Sink};
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use vpkedit_core::bsp::{parse_bsp_map, BakedBspMap};
use vpkedit_core::mdl::{BakedModel, MdlSubMesh, MdlVertex};
use vpkedit_core::PackFile;

pub struct BspPreview {
    gpu: Option<Arc<std::sync::Mutex<MdlGpuState>>>,
    bsp: Option<BakedBspMap>,
    render_model: Option<BakedModel>,
    resolved_textures: Vec<Option<ResolvedTexture>>,
    loaded_prop_vertices: Vec<MdlVertex>,
    loaded_prop_meshes: Vec<MdlSubMesh>,
    entity_marker_vertices: Vec<MdlVertex>,
    entity_marker_meshes: Vec<MdlSubMesh>,
    loaded_prop_instances: usize,
    loaded_prop_models: usize,
    linked_summary: (usize, usize),
    found_linked_textures: usize,
    error_message: Option<String>,
    file_name: String,
    shading_mode: ShadingMode,
    backface_culling: bool,
    show_grid: bool,
    show_fog: bool,
    show_tools: bool,
    show_props: bool,
    show_entities_3d: bool,
    show_entities_panel: bool,
    entity_filter: String,
    selected_entity: Option<usize>,
    fov: f32,
    target: Vec3,
    distance: f32,
    distance_scale: f32,
    rotation: Quat,
    gpu_dirty: bool,
    audio_stream: Option<(OutputStream, Sink)>,
    sound_status: Option<String>,
    fullscreen_hide_ui: bool,
    bsp_lights: Vec<SfmSceneLight>,
    bsp_clear_color: Option<Color32>,
}

impl BspPreview {
    pub fn new() -> Self {
        Self {
            gpu: None,
            bsp: None,
            render_model: None,
            resolved_textures: Vec::new(),
            loaded_prop_vertices: Vec::new(),
            loaded_prop_meshes: Vec::new(),
            entity_marker_vertices: Vec::new(),
            entity_marker_meshes: Vec::new(),
            loaded_prop_instances: 0,
            loaded_prop_models: 0,
            linked_summary: (0, 0),
            found_linked_textures: 0,
            error_message: None,
            file_name: String::new(),
            shading_mode: ShadingMode::ShadedTextured,
            backface_culling: true,
            show_grid: false,
            show_fog: true,
            show_tools: false,
            show_props: true,
            show_entities_3d: true,
            show_entities_panel: true,
            entity_filter: String::new(),
            selected_entity: None,
            fov: 70.0,
            target: Vec3::ZERO,
            distance: 1024.0,
            distance_scale: 4.0,
            rotation: Quat::from_euler(glam::EulerRot::YXZ, 0.65, 0.38, 0.0),
            gpu_dirty: false,
            audio_stream: None,
            sound_status: None,
            fullscreen_hide_ui: false,
            bsp_lights: Vec::new(),
            bsp_clear_color: None,
        }
    }

    pub fn reset_fullscreen_ui(&mut self) {
        self.fullscreen_hide_ui = false;
    }

    pub fn load_bytes(
        &mut self,
        name_or_path: &str,
        bytes: &[u8],
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
    ) {
        self.error_message = None;
        self.bsp = None;
        self.render_model = None;
        self.resolved_textures.clear();
        self.loaded_prop_vertices.clear();
        self.loaded_prop_meshes.clear();
        self.entity_marker_vertices.clear();
        self.entity_marker_meshes.clear();
        self.loaded_prop_instances = 0;
        self.loaded_prop_models = 0;
        self.found_linked_textures = 0;
        self.selected_entity = None;
        self.entity_filter.clear();
        self.audio_stream = None;
        self.sound_status = None;
        self.bsp_lights.clear();
        self.bsp_clear_color = None;
        self.linked_summary = linked.map(|l| l.summary()).unwrap_or((0, 0));
        self.file_name = name_or_path.rsplit('/').next().unwrap_or(name_or_path).to_string();

        match parse_bsp_map(bytes) {
            Ok(bsp) => {
                let min_v = Vec3::from_array(bsp.hull_min);
                let max_v = Vec3::from_array(bsp.hull_max);
                self.target = (min_v + max_v) * 0.5;
                let radius = (max_v - self.target).length().clamp(64.0, 16384.0);
                self.distance = (radius * 0.85).clamp(128.0, 12000.0);
                self.distance_scale = (self.distance / 160.0).max(0.5);
                self.rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.65, 0.38, 0.0);

                let read_fn = |rel: &str| -> Option<Vec<u8>> {
                    if let Some(ctx) = linked {
                        return ctx.read_asset(rel, pack, Some(&bsp.pak_files)).map(|(b, _)| b);
                    }
                    let lower = rel.replace('\\', "/").to_ascii_lowercase();
                    if let Some(b) = bsp.pak_files.get(&lower) {
                        return Some(b.clone());
                    }
                    pack.and_then(|pk| read_pack_ci(pk, rel))
                };

                // 1. Resolve world BSP textures (capped at 450 distinct VTF textures to keep GPU responsive)
                let mut textures: Vec<Option<ResolvedTexture>> = Vec::with_capacity(bsp.materials.len() + 256);
                let mut vtf_decoded_budget = 450usize;
                for mat in &bsp.materials {
                    let clean = mat.name.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                    let vmt_path = if clean.starts_with("materials/") {
                        format!("{clean}.vmt")
                    } else {
                        format!("materials/{clean}.vmt")
                    };
                    if vtf_decoded_budget > 0 && !mat.is_tool {
                        if let Some(rt) = resolve_vmt_texture_with(&vmt_path, &read_fn) {
                            vtf_decoded_budget -= 1;
                            self.found_linked_textures += 1;
                            textures.push(Some(rt));
                            continue;
                        }
                    }
                    textures.push(Some(solid_reflectivity_tex(mat.reflectivity, vmt_path)));
                }

                // 2. Append 4 marker colors for 3D entity visualization
                let ent_tex_base = textures.len() as i32;
                textures.push(Some(solid_rgba_tex([86, 209, 134, 255], "ent_player"))); // 0: info_player_*
                textures.push(Some(solid_rgba_tex([240, 178, 66, 255], "ent_light")));  // 1: light*
                textures.push(Some(solid_rgba_tex([111, 179, 235, 255], "ent_prop")));  // 2: prop_*
                textures.push(Some(solid_rgba_tex([205, 130, 245, 255], "ent_other"))); // 3: triggers/logic

                // Build 3D entity diamond markers + extract Hammer++ lighting/fog environment
                for ent in &bsp.entities {
                    let Some(orig) = ent.origin else { continue };
                    let lc = ent.classname.to_ascii_lowercase();
                    let kind_off = if lc.starts_with("info_player") {
                        0
                    } else if lc.starts_with("light") || lc == "point_spotlight" || lc == "shadow_control" {
                        1
                    } else if lc.starts_with("prop_") {
                        2
                    } else {
                        3
                    };
                    append_diamond_marker(
                        &mut self.entity_marker_vertices,
                        &mut self.entity_marker_meshes,
                        orig,
                        14.0,
                        ent_tex_base + kind_off,
                    );
                }
                let (lights, clear_c) = extract_hammerpp_env_lighting(&bsp.entities, self.target);
                self.bsp_lights = lights;
                self.bsp_clear_color = clear_c;

                // 3. Load linked 3D Props (LUMP_GAME_LUMP static props + entity models)
                let mut model_cache: HashMap<String, Option<BakedModel>> = HashMap::new();
                let mut vmt_tex_cache: HashMap<String, i32> = HashMap::new();
                let mut prop_batches: HashMap<i32, Vec<u32>> = HashMap::new();

                // Collect prop placement instances: (model_name, origin_vp, angles_deg, skin)
                let mut prop_instances: Vec<(String, [f32; 3], [f32; 3], i32)> = Vec::new();
                for sp in bsp.static_props.iter().take(420) {
                    prop_instances.push((sp.model_name.clone(), sp.origin, sp.angles_deg, sp.skin));
                }
                for ent in &bsp.entities {
                    if prop_instances.len() >= 520 {
                        break;
                    }
                    if let (Some(ref m), Some(orig)) = (&ent.model, ent.origin) {
                        prop_instances.push((m.clone(), orig, ent.angles_deg, ent.skin));
                    }
                }

                for (mdl_path, origin_vp, angles_deg, skin) in prop_instances {
                    let key = mdl_path.replace('\\', "/").to_ascii_lowercase();
                    if !model_cache.contains_key(&key) {
                        if model_cache.len() >= 90 {
                            model_cache.insert(key.clone(), None);
                        } else if let Some(ctx) = linked {
                            let loaded = ctx.load_studio_model(&key, pack, Some(&bsp.pak_files));
                            if loaded.is_some() {
                                self.loaded_prop_models += 1;
                            }
                            model_cache.insert(key.clone(), loaded);
                        } else {
                            model_cache.insert(key.clone(), None);
                        }
                    }

                    let Some(Some(mdl)) = model_cache.get(&key) else {
                        continue;
                    };
                    if mdl.vertices.is_empty() || mdl.meshes.is_empty() {
                        continue;
                    }
                    self.loaded_prop_instances += 1;

                    let rot_mat = source_angles_to_viewport_mat3(angles_deg);
                    let base_v = self.loaded_prop_vertices.len() as u32;
                    for v in &mdl.vertices {
                        let p = rot_mat * Vec3::from_array(v.pos) + Vec3::from_array(origin_vp);
                        let n = (rot_mat * Vec3::from_array(v.normal)).normalize_or_zero();
                        self.loaded_prop_vertices.push(MdlVertex {
                            pos: p.to_array(),
                            normal: n.to_array(),
                            uv: v.uv,
                        });
                    }

                    for sm in &mdl.meshes {
                        let mapped_mat = resolve_prop_mat_slot(
                            mdl,
                            skin.max(0) as usize,
                            sm.material_index,
                            &read_fn,
                            &mut vmt_tex_cache,
                            &mut textures,
                            &mut self.found_linked_textures,
                        );
                        let batch = prop_batches.entry(mapped_mat).or_default();
                        for &idx in &sm.indices {
                            batch.push(base_v + idx);
                        }
                    }
                }

                for (material_index, indices) in prop_batches {
                    self.loaded_prop_meshes.push(MdlSubMesh {
                        material_index,
                        indices,
                        bodypart_idx: 0,
                        submodel_idx: 0,
                    });
                }

                self.resolved_textures = textures;
                self.bsp = Some(bsp);
                self.rebuild_render_model();
            }
            Err(e) => {
                self.error_message = Some(format!("Failed to parse BSP map: {e}"));
            }
        }
    }

    fn rebuild_render_model(&mut self) {
        let Some(ref bsp) = self.bsp else { return };
        let mut vertices = bsp.vertices.clone();
        let mut meshes = bsp.meshes.clone();

        if self.show_props && !self.loaded_prop_vertices.is_empty() {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&self.loaded_prop_vertices);
            for pm in &self.loaded_prop_meshes {
                meshes.push(MdlSubMesh {
                    material_index: pm.material_index,
                    indices: pm.indices.iter().map(|&i| i + base).collect(),
                    bodypart_idx: 0,
                    submodel_idx: 0,
                });
            }
        }

        if self.show_tools && !bsp.tool_vertices.is_empty() {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&bsp.tool_vertices);
            for tm in &bsp.tool_meshes {
                meshes.push(MdlSubMesh {
                    material_index: tm.material_index,
                    indices: tm.indices.iter().map(|&i| i + base).collect(),
                    bodypart_idx: 0,
                    submodel_idx: 0,
                });
            }
        }

        if self.show_entities_3d && !self.entity_marker_vertices.is_empty() {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&self.entity_marker_vertices);
            for em in &self.entity_marker_meshes {
                meshes.push(MdlSubMesh {
                    material_index: em.material_index,
                    indices: em.indices.iter().map(|&i| i + base).collect(),
                    bodypart_idx: 0,
                    submodel_idx: 0,
                });
            }
        }

        let mat_count = self.resolved_textures.len();
        let skin_row: Vec<i16> = (0..mat_count as i16).collect();
        self.render_model = Some(BakedModel {
            name: self.file_name.clone(),
            mdl_version: bsp.version,
            vtx_version: 0,
            vertices,
            vertex_weights: Vec::new(),
            bones: Vec::new(),
            meshes,
            material_names: bsp.materials.iter().map(|m| m.name.clone()).collect(),
            material_dirs: vec!["materials".into()],
            skins: vec![skin_row],
            lod_count: 1,
            hull_min: bsp.hull_min,
            hull_max: bsp.hull_max,
            include_models: Vec::new(),
            eyeballs: Vec::new(),
            flex_descs: Vec::new(),
            flex_controllers: Vec::new(),
            flex_rules: Vec::new(),
            flex_morphs: Vec::new(),
            bodyparts: Vec::new(),
            embedded_textures: Vec::new(),
            ..Default::default()
        });
        self.gpu_dirty = true;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        frame: &eframe::Frame,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        lang: AppLanguage,
        camera_speed: &mut f32,
        fullscreen: &mut bool,
        icons: &crate::icons::IconAtlas,
        entry_path: &str,
    ) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        if let Some(ref err) = self.error_message {
            ui.centered_and_justified(|ui| {
                ui.colored_label(HL_BAD, err);
            });
            return;
        }
        if self.bsp.is_none() || self.render_model.is_none() {
            return;
        }

        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            ui.input(|i| {
                if i.key_pressed(egui::Key::Num1) {
                    self.shading_mode = ShadingMode::ShadedTextured;
                } else if i.key_pressed(egui::Key::Num2) {
                    self.shading_mode = ShadingMode::Wireframe;
                } else if i.key_pressed(egui::Key::Num3) {
                    self.shading_mode = ShadingMode::ShadedUntextured;
                } else if i.key_pressed(egui::Key::Num4) {
                    self.shading_mode = ShadingMode::UnshadedTextured;
                } else if i.key_pressed(egui::Key::Num5) {
                    self.shading_mode = ShadingMode::Normals;
                }
            });
        }

        // Single-row horizontal SLITE Map Toolbar ("Original [1]" first)
        let mut rebuild_needed = false;
        if !*fullscreen {
            let badge_path = if entry_path.is_empty() { self.file_name.as_str() } else { entry_path };
            let badge_name = badge_path.rsplit('/').next().unwrap_or(badge_path);
            slite_bar(ui, "bsp_slite_toolbar", dark, Some((icons, badge_path, false, badge_name)), |ui| {
                ui.spacing_mut().slider_width = 96.0;
                ui.label(
                    egui::RichText::new(s.bsp_viewer_title)
                        .strong()
                        .color(cool_color(dark)),
                );
                ui.separator();

                for (mode, label) in [
                    (ShadingMode::ShadedTextured, format!("{} [1]", s.mdl_shaded)),
                    (ShadingMode::Wireframe, format!("{} [2]", s.mdl_wireframe)),
                    (ShadingMode::ShadedUntextured, format!("{} [3]", s.mdl_matcap)),
                    (ShadingMode::UnshadedTextured, format!("{} [4]", s.mdl_unlit)),
                    (ShadingMode::Normals, format!("{} [5]", s.mdl_normals)),
                ] {
                    if ui.add(segment_button(&label, self.shading_mode == mode, dark)).clicked() {
                        self.shading_mode = mode;
                    }
                }

                ui.separator();
                if ui
                    .checkbox(&mut self.show_props, s.bsp_props_chk)
                    .changed()
                {
                    rebuild_needed = true;
                }
                if ui
                    .checkbox(&mut self.show_entities_3d, s.bsp_entities_3d_chk)
                    .changed()
                {
                    rebuild_needed = true;
                }
                if ui
                    .checkbox(&mut self.show_tools, s.bsp_tools_chk)
                    .changed()
                {
                    rebuild_needed = true;
                }
                ui.checkbox(&mut self.show_grid, s.mdl_grid);
                ui.checkbox(&mut self.show_fog, s.fog_toggle);
                ui.add_enabled(
                    self.shading_mode != ShadingMode::Wireframe,
                    egui::Checkbox::new(&mut self.backface_culling, s.mdl_backface_cull),
                );
                ui.separator();
                ui.add(egui::Slider::new(&mut self.fov, 35.0..=110.0).prefix("FOV ").suffix("°"));
                ui.separator();
                camera_speed_control(ui, lang, camera_speed);
                ui.separator();
                if ui.add(segment_button(s.bsp_entities_btn, self.show_entities_panel, dark)).clicked() {
                    self.show_entities_panel = !self.show_entities_panel;
                }
            });

            if rebuild_needed {
                self.rebuild_render_model();
            }
            ui.add_space(4.0);
        }

        let modal_open = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new("tsedit_modal_open")).unwrap_or(false));
        let show_overlay = !modal_open && !(*fullscreen && self.fullscreen_hide_ui);

        // Read-Only Entities, Linked Content & Sound Inspector Drawer (disabled in fullscreen)
        let mut play_sound_req: Option<String> = None;
        let mut stop_sound_req = false;
        if !*fullscreen && self.show_entities_panel {
            let bsp = self.bsp.as_ref().unwrap();
            egui::SidePanel::right("bsp_entities_panel")
                .resizable(true)
                .default_width(310.0)
                .min_width(240.0)
                .max_width(safe_side_panel_max_width(ui.ctx(), 240.0, 0.40, 480.0))
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(10))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(4)),
                )
                .show_inside(ui, |ui| {
                    well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                        let l4d2_tag = if bsp.is_l4d2_header { " (L4D2)" } else { "" };
                        ui.label(
                            egui::RichText::new(format!("VBSP v{}{l4d2_tag}  |  Rev {}", bsp.version, bsp.map_revision))
                                .font(egui::FontId::monospace(12.0))
                                .strong()
                                .color(cool_color(dark)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {} | {}: {} | Props: {} ({})",
                                if es { "Caras" } else { "Faces" },
                                bsp.raw_face_count,
                                if es { "Entidades" } else { "Entities" },
                                bsp.entities.len(),
                                self.loaded_prop_instances,
                                self.loaded_prop_models,
                            ))
                            .font(egui::FontId::monospace(11.0))
                            .color(text_secondary(dark)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {} VTF  |  {} dirs / {} VPKs",
                                if es { "Texturas" } else { "Textures" },
                                self.found_linked_textures,
                                self.linked_summary.0,
                                self.linked_summary.1,
                            ))
                            .font(egui::FontId::monospace(11.0))
                            .color(HL_OK),
                        );
                        let sky = bsp
                            .entities
                            .iter()
                            .find_map(|e| e.skyname.as_deref())
                            .unwrap_or("-");
                        let vscript_cnt: usize = bsp.entities.iter().map(|e| e.vscripts.len()).sum();
                        let snd_cnt = bsp.entities.iter().filter(|e| e.sound.is_some()).count();
                        ui.label(
                            egui::RichText::new(format!("Sky: {sky} | VScripts: {vscript_cnt} | Audios: {snd_cnt}"))
                                .font(egui::FontId::monospace(10.5))
                                .color(text_muted(dark)),
                        );
                    });

                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.entity_filter)
                            .hint_text(if es { "Filtrar entidades (classname/origin)..." } else { "Filter entities..." })
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);

                    let q = self.entity_filter.trim().to_ascii_lowercase();
                    let filtered: Vec<usize> = bsp
                        .entities
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            if q.is_empty() {
                                true
                            } else {
                                e.classname.to_ascii_lowercase().contains(&q)
                                    || e.targetname.to_ascii_lowercase().contains(&q)
                                    || e.model.as_deref().unwrap_or("").to_ascii_lowercase().contains(&q)
                            }
                        })
                        .map(|(i, _)| i)
                        .collect();

                    let list_h = if self.selected_entity.is_some() {
                        (ui.available_height() * 0.50).max(110.0)
                    } else {
                        ui.available_height().max(120.0)
                    };
                    egui::ScrollArea::vertical()
                        .id_salt("bsp_ent_list")
                        .max_height(list_h)
                        .show_rows(ui, 22.0, filtered.len(), |ui, range| {
                            for fpos in range {
                                let idx = filtered[fpos];
                                let ent = &bsp.entities[idx];
                                let lbl = if !ent.targetname.is_empty() {
                                    format!("{} ({})", ent.classname, ent.targetname)
                                } else if let Some(ref m) = ent.model {
                                    let short = m.rsplit('/').next().unwrap_or(m);
                                    format!("{} [{}]", ent.classname, short)
                                } else {
                                    ent.classname.clone()
                                };
                                let sel = self.selected_entity == Some(idx);
                                if ui.selectable_label(sel, lbl).clicked() {
                                    self.selected_entity = Some(idx);
                                    if let Some(orig) = ent.origin {
                                        self.target = Vec3::from_array(orig);
                                        self.distance = self.distance.min(260.0).max(96.0);
                                        self.distance_scale = (self.distance / 128.0).max(0.2);
                                    }
                                }
                            }
                        });

                    if let Some(sel_idx) = self.selected_entity {
                        if let Some(ent) = bsp.entities.get(sel_idx) {
                            ui.separator();
                            if let Some(ref snd_path) = ent.sound {
                                ui.horizontal(|ui| {
                                    if ui.add(ruled_button(if es { "Reproducir audio" } else { "Play sound" }, dark)).clicked() {
                                        play_sound_req = Some(snd_path.clone());
                                    }
                                    if self.audio_stream.is_some() && ui.add(ruled_button(if es { "Detener" } else { "Stop" }, dark)).clicked() {
                                        stop_sound_req = true;
                                    }
                                });
                            }
                            if let Some(ref status) = self.sound_status {
                                ui.label(egui::RichText::new(status).size(11.0).color(accent_color(dark)));
                            }
                            egui::ScrollArea::vertical().id_salt("bsp_ent_kv").show(ui, |ui| {
                                egui::Grid::new("bsp_kv_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                                    for (k, v) in &ent.properties {
                                        ui.label(egui::RichText::new(k).font(egui::FontId::monospace(11.0)).color(text_muted(dark)));
                                        ui.label(egui::RichText::new(v).font(egui::FontId::monospace(11.0)).color(text_primary(dark)));
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                    }
                });
        }

        if stop_sound_req {
            self.audio_stream = None;
            self.sound_status = None;
        }
        if let Some(snd_rel) = play_sound_req {
            let bsp_pak = self.bsp.as_ref().map(|b| &b.pak_files);
            let bytes = if let Some(ctx) = linked {
                ctx.read_asset(&snd_rel, pack, bsp_pak).map(|(b, _)| b)
            } else {
                bsp_pak
                    .and_then(|p| p.get(&snd_rel.to_ascii_lowercase()).cloned())
                    .or_else(|| pack.and_then(|pk| read_pack_ci(pk, &snd_rel)))
            };
            if let Some(b) = bytes {
                self.play_entity_sound(&snd_rel, b);
            } else {
                self.sound_status = Some(format!("Missing: {snd_rel}"));
            }
        }

        // Main 3D Viewport
        let avail = ui.available_size();
        let vp_w = (avail.x.clamp(64.0, 4096.0) * ui.ctx().pixels_per_point()) as u32;
        let vp_h = (avail.y.clamp(64.0, 4096.0) * ui.ctx().pixels_per_point()) as u32;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(avail.x.max(64.0), avail.y.max(64.0)), Sense::click_and_drag());
        let speed_mult = camera_speed.clamp(0.1, 10.0);

        // Top-right rotating sphere gizmo (X/Y/Z) + "Centrar" button below
        let has_gizmo = show_overlay && rect.width() > 210.0 && rect.height() > 200.0;
        let gizmo_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 62.0, rect.top() + 62.0),
            Vec2::splat(100.0),
        );
        let center_btn_rect = egui::Rect::from_center_size(
            egui::pos2(gizmo_rect.center().x, gizmo_rect.bottom() + 14.0),
            Vec2::new(86.0, 22.0),
        );
        let corner_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, rect.bottom() - 40.0),
            Vec2::splat(30.0),
        );
        let gizmo_resp = if has_gizmo {
            Some(ui.interact(gizmo_rect, ui.id().with("bsp_nav_gizmo"), Sense::click_and_drag()))
        } else {
            None
        };
        let center_btn_resp = if has_gizmo {
            Some(ui.interact(center_btn_rect, ui.id().with("bsp_center_btn"), Sense::click()))
        } else {
            None
        };
        let corner_btn_resp = if rect.width() > 90.0 && rect.height() > 90.0 {
            let tip = if *fullscreen { s.eye_hide_tip } else { s.fullscreen_tip };
            Some(
                ui.interact(corner_btn_rect, ui.id().with("bsp_corner_fs"), Sense::click())
                    .on_hover_text(tip),
            )
        } else {
            None
        };
        let pointer_over_overlay = ui.ctx().is_pointer_over_area();
        let gizmo_active = pointer_over_overlay
            || gizmo_resp.as_ref().map(|g| g.hovered() || g.dragged()).unwrap_or(false)
            || center_btn_resp.as_ref().map(|c| c.hovered() || c.is_pointer_button_down_on()).unwrap_or(false)
            || corner_btn_resp.as_ref().map(|e| e.hovered() || e.is_pointer_button_down_on()).unwrap_or(false);

        if let Some(ref g) = gizmo_resp {
            if g.dragged() {
                let delta = g.drag_delta();
                let len = delta.length();
                if len > 0.01 {
                    let axis = Vec3::new(delta.y, delta.x, 0.0).normalize();
                    self.rotation = Quat::from_axis_angle(axis, len * 0.01 * speed_mult) * self.rotation;
                }
            }
        }

        // Orbit (Left) / Move Camera (Right, Middle, Shift) / Scroll Zoom — active in BOTH normal and fullscreen
        if response.dragged() && !gizmo_active {
            let delta = response.drag_delta();
            let shift = ui.input(|i| i.modifiers.shift);
            let mmb = response.dragged_by(egui::PointerButton::Middle);
            let rmb = response.dragged_by(egui::PointerButton::Secondary);
            if shift || mmb || rmb {
                let right = self.rotation.conjugate() * Vec3::X;
                let up = self.rotation.conjugate() * Vec3::Y;
                self.target -= right * (delta.x * self.distance_scale * 0.75 * speed_mult);
                self.target += up * (delta.y * self.distance_scale * 0.75 * speed_mult);
            } else {
                let len = delta.length();
                if len > 0.01 {
                    let axis = Vec3::new(delta.y, delta.x, 0.0).normalize();
                    self.rotation = Quat::from_axis_angle(axis, len * 0.006 * speed_mult) * self.rotation;
                }
            }
        }

        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let factor = (1.0 - scroll * 0.0018).clamp(0.65, 1.45);
                self.distance = (self.distance * factor).clamp(8.0, 24000.0);
                self.distance_scale = (self.distance / 140.0).max(0.2);
            }
        }

        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let mult = if ui.input(|i| i.modifiers.shift) { 2.8 } else { 1.0 };
            let step = (self.distance * 1.8).clamp(240.0, 7200.0) * dt * mult * speed_mult;
            let fwd = -(self.rotation.conjugate() * Vec3::Z);
            let right = self.rotation.conjugate() * Vec3::X;
            let up = Vec3::Y;
            let mut moved = Vec3::ZERO;
            ui.input(|i| {
                if i.key_down(egui::Key::W) {
                    moved += fwd * step;
                }
                if i.key_down(egui::Key::S) {
                    moved -= fwd * step;
                }
                if i.key_down(egui::Key::D) {
                    moved += right * step;
                }
                if i.key_down(egui::Key::A) {
                    moved -= right * step;
                }
                if i.key_down(egui::Key::E) {
                    moved += up * step;
                }
                if i.key_down(egui::Key::Q) {
                    moved -= up * step;
                }
            });
            if moved.length_squared() > 0.0 {
                self.target += moved;
                ui.ctx().request_repaint();
            }
        }

        let Some(render_state) = frame.wgpu_render_state() else {
            return;
        };
        let gpu_arc = self
            .gpu
            .get_or_insert_with(|| {
                Arc::new(std::sync::Mutex::new(MdlGpuState::new(
                    &render_state.device,
                    &render_state.queue,
                )))
            })
            .clone();

        let upload_dirty = std::mem::take(&mut self.gpu_dirty);
        let Some(ref model) = self.render_model else {
            return;
        };

        let tex_id = {
            let mut gpu = gpu_arc.lock().unwrap();
            if upload_dirty {
                upload_model_to_gpu(&render_state.device, &render_state.queue, &mut gpu, model, &self.resolved_textures);
            }
            let mut renderer = render_state.renderer.write();
            let id = gpu.ensure_target(&render_state.device, &mut renderer, vp_w, vp_h);
            let bg_clear = if self.show_fog {
                self.bsp_clear_color.unwrap_or(crate::theme::STUDIO_GRAY_BG)
            } else {
                crate::theme::STUDIO_GRAY_BG
            };
            if self.shading_mode == ShadingMode::ShadedTextured && !self.bsp_lights.is_empty() {
                let sfm_env = SfmSceneRenderEnv {
                    preset: InGameEnvPreset::L4d2Daylight,
                    lights: &self.bsp_lights,
                    active: true,
                    fog_enabled: self.show_fog,
                    ..Default::default()
                };
                render_model_pass_sfm(
                    &render_state.device,
                    &render_state.queue,
                    &mut gpu,
                    model,
                    0,
                    self.shading_mode,
                    self.backface_culling,
                    self.show_grid,
                    false,
                    self.fov,
                    self.target,
                    self.distance,
                    self.rotation,
                    dark,
                    bg_clear,
                    &sfm_env,
                );
            } else {
                render_model_pass(
                    &render_state.device,
                    &render_state.queue,
                    &mut gpu,
                    model,
                    0,
                    self.shading_mode,
                    self.backface_culling,
                    self.show_grid,
                    false,
                    self.fov,
                    self.target,
                    self.distance,
                    self.rotation,
                    dark,
                    bg_clear,
                );
            }
            id
        };

        let vp_painter = ui.painter_at(rect);
        vp_painter.rect_filled(rect, CornerRadius::ZERO, crate::theme::STUDIO_GRAY_BG);
        vp_painter.image(
            tex_id,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if !*fullscreen {
            vp_painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, border_color(dark)),
                egui::StrokeKind::Inside,
            );
        }

        let bsp = self.bsp.as_ref().unwrap();
        let hud_bg = if dark {
            Color32::from_rgba_unmultiplied(20, 22, 26, 210)
        } else {
            Color32::from_rgba_unmultiplied(244, 246, 248, 220)
        };
        if show_overlay {
            let tri_count: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
            let hud_text = format!(
                "BSP v{}  |  {} {}  |  {} {}  |  Props {}  |  {} {}",
                bsp.version,
                model.vertices.len(),
                s.mdl_vertices,
                tri_count,
                s.mdl_triangles,
                self.loaded_prop_instances,
                bsp.entities.len(),
                if es { "entidades" } else { "entities" }
            );
            let hud_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
                Vec2::new((hud_text.len() as f32 * 7.2 + 20.0).min(rect.width() - 20.0), 26.0),
            );
            vp_painter.rect_filled(hud_rect, CornerRadius::same(4), hud_bg);
            vp_painter.rect_stroke(hud_rect, CornerRadius::same(4), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
            vp_painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.center().y),
                egui::Align2::LEFT_CENTER,
                hud_text,
                egui::FontId::monospace(11.5),
                cool_color(dark),
            );

            let nav_hint = if *fullscreen {
                s.fullscreen_hud
            } else if es {
                "Izq.: orbitar | Der./Medio/Shift: mover cámara | AWSD/Q/E: volar | Rueda: zoom"
            } else {
                "LMB: Orbit | RMB/MMB/Shift: Move camera | AWSD/Q/E: Fly | Scroll: Zoom"
            };
            let hint_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 10.0, rect.bottom() - 32.0),
                Vec2::new((nav_hint.len() as f32 * 6.4 + 18.0).min(rect.width() - 62.0), 22.0),
            );
            vp_painter.rect_filled(hint_rect, CornerRadius::same(4), hud_bg);
            vp_painter.text(
                egui::pos2(hint_rect.left() + 9.0, hint_rect.center().y),
                egui::Align2::LEFT_CENTER,
                nav_hint,
                egui::FontId::proportional(11.0),
                text_muted(dark),
            );
        }

        if let (Some(ref g), Some(ref cbtn)) = (gizmo_resp, center_btn_resp) {
            if let Some(new_rot) = draw_nav_gizmo(
                &vp_painter,
                ui,
                gizmo_rect,
                g,
                self.rotation,
                dark,
                hud_bg,
            ) {
                self.rotation = new_rot;
            }
            if draw_gizmo_center_button(&vp_painter, center_btn_rect, cbtn, s.mdl_reset_cam, dark) {
                let min_v = Vec3::from_array(bsp.hull_min);
                let max_v = Vec3::from_array(bsp.hull_max);
                let midpoint = (min_v + max_v) * 0.5;
                let radius = (max_v - midpoint).length().clamp(64.0, 16384.0);
                self.target = midpoint;
                self.distance = (radius * 0.85).clamp(128.0, 12000.0);
                self.distance_scale = (self.distance / 160.0).max(0.5);
                let z_proj = (self.rotation * Vec3::Z).z;
                if z_proj > 0.75 {
                    self.rotation = Quat::IDENTITY;
                } else if z_proj < -0.75 {
                    self.rotation = Quat::from_rotation_y(std::f32::consts::PI);
                }
            }
        }
        if let Some(ref cbtn) = corner_btn_resp {
            if *fullscreen {
                if paint_eye_toggle_button(&vp_painter, corner_btn_rect, cbtn, self.fullscreen_hide_ui, dark) {
                    self.fullscreen_hide_ui = !self.fullscreen_hide_ui;
                }
            } else if paint_expand_fullscreen_button(&vp_painter, corner_btn_rect, cbtn, dark) {
                self.fullscreen_hide_ui = false;
                *fullscreen = true;
            }
        }

        // Panel-less floating left controls under the BSP HUD box in fullscreen mode
        if show_overlay && *fullscreen {
            let mut fs_rebuild = false;
            egui::Area::new(ui.id().with("bsp_fs_left_ui"))
                .fixed_pos(egui::pos2(rect.left() + 10.0, rect.top() + 42.0))
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE.show(ui, |ui| {
                        ui.set_max_width(220.0);
                        ui.spacing_mut().slider_width = 110.0;
                        ui.horizontal_wrapped(|ui| {
                            for (mode, label) in [
                                (ShadingMode::Wireframe, format!("{} [1]", s.mdl_wireframe)),
                                (ShadingMode::ShadedUntextured, format!("{} [2]", s.mdl_matcap)),
                                (ShadingMode::UnshadedTextured, format!("{} [3]", s.mdl_unlit)),
                                (ShadingMode::ShadedTextured, format!("{} [4]", s.mdl_shaded)),
                                (ShadingMode::Normals, format!("{} [5]", s.mdl_normals)),
                            ] {
                                if ui.add(segment_button(&label, self.shading_mode == mode, dark)).clicked() {
                                    self.shading_mode = mode;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        if ui.checkbox(&mut self.show_props, s.bsp_props_chk).changed() {
                            fs_rebuild = true;
                        }
                        if ui.checkbox(&mut self.show_entities_3d, s.bsp_entities_3d_chk).changed() {
                            fs_rebuild = true;
                        }
                        if ui.checkbox(&mut self.show_tools, s.bsp_tools_chk).changed() {
                            fs_rebuild = true;
                        }
                        ui.checkbox(&mut self.show_grid, s.mdl_grid);
                        ui.checkbox(&mut self.show_fog, s.fog_toggle);
                        ui.add_enabled(
                            self.shading_mode != ShadingMode::Wireframe,
                            egui::Checkbox::new(&mut self.backface_culling, s.mdl_backface_cull),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("FOV:");
                            ui.add(egui::Slider::new(&mut self.fov, 35.0..=110.0).suffix("°"));
                        });
                        camera_speed_control_col(ui, lang, camera_speed);
                    });
                });
            if fs_rebuild {
                self.rebuild_render_model();
            }
        }
    }

    fn play_entity_sound(&mut self, name: &str, bytes: Vec<u8>) {
        self.audio_stream = None;
        if let Ok((stream, handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&handle) {
                if let Ok(dec) = Decoder::new(Cursor::new(bytes)) {
                    sink.append(dec);
                    sink.play();
                    self.audio_stream = Some((stream, sink));
                    self.sound_status = Some(format!("Playing: {name}"));
                    return;
                }
            }
        }
        self.sound_status = Some(format!("Unsupported audio format: {name}"));
    }
}

fn source_angles_to_viewport_mat3(angles_deg: [f32; 3]) -> Mat3 {
    // Source QAngle = (pitch +Y_rot, yaw +Z_rot, roll +X_rot) in Z-up; convert basis to viewport Y-up [x, z, -y]
    let pitch = angles_deg[0].to_radians();
    let yaw = angles_deg[1].to_radians();
    let roll = angles_deg[2].to_radians();
    let src_rot = Mat3::from_euler(glam::EulerRot::ZYX, yaw, pitch, roll);
    let basis = |v: Vec3| -> Vec3 {
        let sv = src_rot * v;
        Vec3::new(sv.x, sv.z, -sv.y)
    };
    Mat3::from_cols(basis(Vec3::X), basis(Vec3::Z), basis(Vec3::NEG_Y))
}

fn resolve_prop_mat_slot(
    mdl: &BakedModel,
    skin: usize,
    raw_mat_idx: i32,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
    cache: &mut HashMap<String, i32>,
    textures: &mut Vec<Option<ResolvedTexture>>,
    found_counter: &mut usize,
) -> i32 {
    if raw_mat_idx < 0 {
        return -1;
    }
    let idx = mdl
        .skins
        .get(skin)
        .and_then(|row| row.get(raw_mat_idx as usize))
        .copied()
        .filter(|&m| m >= 0)
        .unwrap_or(raw_mat_idx as i16) as usize;

    let Some(mat_name) = mdl.material_names.get(idx) else {
        return -1;
    };
    let dir = mdl.material_dirs.first().map(|s| s.as_str()).unwrap_or("");
    let cache_key = format!("{dir}{mat_name}").to_ascii_lowercase();
    if let Some(&slot) = cache.get(&cache_key) {
        return slot;
    }

    let mut resolved = None;
    for d in &mdl.material_dirs {
        let candidate = format!("materials/{d}{mat_name}.vmt")
            .replace('\\', "/")
            .replace("//", "/")
            .to_ascii_lowercase();
        if let Some(rt) = resolve_vmt_texture_with(&candidate, read_fn) {
            *found_counter += 1;
            resolved = Some(rt);
            break;
        }
    }

    let slot = textures.len() as i32;
    textures.push(resolved);
    cache.insert(cache_key, slot);
    slot
}

fn append_diamond_marker(
    verts: &mut Vec<MdlVertex>,
    meshes: &mut Vec<MdlSubMesh>,
    center: [f32; 3],
    r: f32,
    mat_idx: i32,
) {
    let base = verts.len() as u32;
    let [cx, cy, cz] = center;
    let pts = [
        [cx, cy + r, cz],
        [cx + r * 0.7, cy, cz],
        [cx, cy, cz + r * 0.7],
        [cx - r * 0.7, cy, cz],
        [cx, cy, cz - r * 0.7],
        [cx, cy - r, cz],
    ];
    for p in pts {
        verts.push(MdlVertex {
            pos: p,
            normal: [0.0, 1.0, 0.0],
            uv: [0.5, 0.5],
        });
    }
    let tris = [
        0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1,
        5, 2, 1, 5, 3, 2, 5, 4, 3, 5, 1, 4,
    ];
    meshes.push(MdlSubMesh {
        material_index: mat_idx,
        indices: tris.iter().map(|&i| base + i).collect(),
        bodypart_idx: 0,
        submodel_idx: 0,
    });
}

fn solid_reflectivity_tex(reflectivity: [f32; 3], vmt_path: String) -> ResolvedTexture {
    let to_u8 = |c: f32| -> u8 {
        let lin = c.clamp(0.02, 1.0);
        let srgb = lin.powf(1.0 / 2.2);
        (srgb * 230.0).clamp(48.0, 232.0) as u8
    };
    ResolvedTexture {
        rgba: vec![to_u8(reflectivity[0]), to_u8(reflectivity[1]), to_u8(reflectivity[2]), 255],
        width: 1,
        height: 1,
        extra_frames: Vec::new(),
        health_proxy_frames: Vec::new(),
        health_proxy_colors: Vec::new(),
        bump_rgba: None,
        transparency: TransparencyMode::None,
        alpha_test_ref: 0.5,
        vmt_path,
        shader_props: Default::default(),
        no_draw: false,
    }
}

fn solid_rgba_tex(rgba: [u8; 4], name: &str) -> ResolvedTexture {
    ResolvedTexture {
        rgba: rgba.to_vec(),
        width: 1,
        height: 1,
        extra_frames: Vec::new(),
        health_proxy_frames: Vec::new(),
        health_proxy_colors: Vec::new(),
        bump_rgba: None,
        transparency: TransparencyMode::None,
        alpha_test_ref: 0.5,
        vmt_path: name.to_string(),
        shader_props: Default::default(),
        no_draw: false,
    }
}

/// Extract Hammer++ FGD environment entities (`light_environment`, `light_directional`,
/// `env_fog_controller`) into directional sun lighting and backdrop clear color.
fn extract_hammerpp_env_lighting(
    entities: &[vpkedit_core::bsp::BspEntity],
    map_center: Vec3,
) -> (Vec<SfmSceneLight>, Option<Color32>) {
    let parse_rgb_intensity = |s: &str| -> Option<([u8; 3], f32)> {
        let nums: Vec<f32> = s
            .split_whitespace()
            .filter_map(|t| t.parse::<f32>().ok())
            .collect();
        if nums.len() >= 3 {
            let r = nums[0].clamp(0.0, 255.0) as u8;
            let g = nums[1].clamp(0.0, 255.0) as u8;
            let b = nums[2].clamp(0.0, 255.0) as u8;
            let bright = nums.get(3).copied().unwrap_or(200.0);
            let intensity = (bright / 220.0).clamp(0.65, 2.2);
            Some(([r, g, b], intensity))
        } else {
            None
        }
    };

    let mut lights = Vec::new();
    let mut clear_color: Option<Color32> = None;

    for ent in entities {
        let lc = ent.classname.to_ascii_lowercase();
        if lc == "light_environment" || lc == "light_directional" {
            let prop = |k: &str| -> Option<&str> {
                ent.properties
                    .iter()
                    .find(|(pk, _)| pk.eq_ignore_ascii_case(k))
                    .map(|(_, pv)| pv.as_str())
            };
            let (col, intensity) = prop("_light")
                .and_then(parse_rgb_intensity)
                .unwrap_or(([255, 244, 224], 1.25));
            let pitch_deg = prop("pitch")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or_else(|| if ent.angles_deg[0].abs() > 0.01 { ent.angles_deg[0] } else { -55.0 });
            let yaw_deg = ent.angles_deg[1];
            let pitch = (-pitch_deg).clamp(15.0, 88.0).to_radians();
            let yaw = yaw_deg.to_radians();
            // Source Z-up (cos yaw * cos pitch, sin yaw * cos pitch, sin pitch) -> viewport Y-up [x, z, -y]
            let sx = yaw.cos() * pitch.cos();
            let sy = yaw.sin() * pitch.cos();
            let sz = pitch.sin();
            let sun_dir = Vec3::new(sx, sz.max(0.25), -sy).normalize_or(Vec3::Y);
            lights.push(SfmSceneLight {
                name: lc.clone(),
                enabled: true,
                kind: SfmLightKind::Directional,
                pos_yup: map_center + sun_dir * 4096.0,
                aim_offset_yup: Vec3::ZERO,
                color: col,
                intensity,
                range: 32768.0,
                cone_fov_deg: 65.0,
            });
            if lights.len() >= 2 {
                break;
            }
        } else if lc == "env_fog_controller" && clear_color.is_none() {
            let enabled = ent
                .properties
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("fogenable"))
                .map(|(_, v)| v.trim() != "0")
                .unwrap_or(true);
            if enabled {
                if let Some((_, fc)) = ent.properties.iter().find(|(k, _)| k.eq_ignore_ascii_case("fogcolor")) {
                    if let Some(([r, g, b], _)) = parse_rgb_intensity(fc) {
                        clear_color = Some(Color32::from_rgb(r, g, b));
                    }
                }
            }
        }
    }
    (lights, clear_color)
}
