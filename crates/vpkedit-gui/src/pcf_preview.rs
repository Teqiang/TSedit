use crate::asset_context::LinkedAssetContext;
use crate::options::AppLanguage;
use crate::theme::{
    accent_button, accent_color, border_color, ruled_button, safe_side_panel_max_width,
    segment_button, slite_bar, text_muted, text_primary, text_secondary, BackdropColor, HL_ACCENT,
    HL_ACCENT_SOFT, HL_BAD, HL_PANEL, HL_WELL, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use glam::{Mat4, Quat, Vec3};
use std::collections::{HashMap, HashSet};
use vpkedit_core::dmx::{DmxRawAttr, DmxRawDocument, DmxRawElem, DmxVal};
use vpkedit_core::kv1::KV1;
use vpkedit_core::vtf::Vtf;
use vpkedit_core::PackFile;

const FUNCTION_LIST_KEYS: &[(&str, &str, &str)] = &[
    ("renderers", "Renderers", "render_animated_sprites"),
    ("operators", "Operators", "Movement Basic"),
    ("initializers", "Initializers", "Position Within Sphere Random"),
    ("emitters", "Emitters", "emit_continuously"),
    ("forces", "Forces", "Random Force"),
    ("constraints", "Constraints", "Prevent passing through floor"),
    ("children", "Children", ""),
];

const BUILTIN_OPERATORS: &[&str] = &[
    "Movement Basic",
    "Lifespan Decay",
    "Alpha Fade and Decay",
    "Alpha Fade In Random",
    "Alpha Fade Out Random",
    "Color Fade",
    "Radius Scale",
    "Rotation Spin Roll",
    "Oscillate Scalar",
    "Noise",
];

const BUILTIN_INITIALIZERS: &[&str] = &[
    "Position Within Sphere Random",
    "Position Within Box Random",
    "Lifetime Random",
    "Radius Random",
    "Color Random",
    "Alpha Random",
    "Velocity Random",
    "Rotation Random",
    "Rotation Speed Random",
    "Sequence Random",
];

const BUILTIN_EMITTERS: &[&str] = &[
    "emit_continuously",
    "emit_instantaneously",
];

const BUILTIN_RENDERERS: &[&str] = &[
    "render_animated_sprites",
    "render_trails",
    "render_rope",
];

const BUILTIN_FORCES: &[&str] = &[
    "Random Force",
    "Twist Around Axis",
    "Attract To Control Point",
];

#[derive(Clone)]
struct SimParticle {
    pos: Vec3,
    prev_pos: Vec3,
    vel: Vec3,
    age: f32,
    lifetime: f32,
    radius: f32,
    init_radius: f32,
    color: [f32; 3],
    init_color: [f32; 3],
    alpha: f32,
    init_alpha: f32,
    rot_deg: f32,
    rot_speed_deg: f32,
}

#[derive(Clone)]
struct MaterialVisual {
    texture: Option<TextureHandle>,
    thumb: Option<TextureHandle>,
    #[allow(dead_code)]
    vmt_path: String,
    #[allow(dead_code)]
    additive: bool,
}

struct PcfUndoSnapshot {
    elements: Vec<DmxRawElem>,
    selected_def: Option<usize>,
}

pub struct PcfPreview {
    doc: Option<DmxRawDocument>,
    error: Option<String>,
    source_path: String,
    read_only: bool,
    save_format: (u32, u32), // (encoding_ver, pcf_ver)
    pending_save: Option<Vec<u8>>,
    modified: bool,

    undo_stack: Vec<PcfUndoSnapshot>,
    redo_stack: Vec<PcfUndoSnapshot>,

    /// Indices into `doc.elements` of `DmeParticleSystemDefinition` elements.
    system_indices: Vec<usize>,
    selected_def: Option<usize>,
    expanded_tree_nodes: HashSet<usize>,
    expanded_sections: HashSet<String>,
    expanded_functions: HashSet<usize>,

    effect_filter: String,
    setting_filter: String,
    only_changed: bool,
    edit_panel_open: bool,

    // Playback & simulation state
    playing: bool,
    looping: bool,
    move_in_circle: bool,
    show_floor: bool,
    show_control_points: bool,
    speed: f32,
    sim_time: f32,
    last_frame_time: Option<f64>,
    emit_accum: Vec<f32>,
    emitted_once: Vec<bool>,
    particles: Vec<SimParticle>,
    rng_state: u64,

    // Control points (0..=3)
    active_cp: usize,
    control_points: [Vec3; 4],

    // Camera state
    backdrop: BackdropColor,
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,

    // Cached resolved materials by lowercase VMT string
    material_cache: HashMap<String, MaterialVisual>,
    fallback_sprite: Option<TextureHandle>,
    #[allow(dead_code)]
    add_func_choice: HashMap<&'static str, String>,
}

impl PcfPreview {
    pub fn new() -> Self {
        let mut expanded_sections = HashSet::new();
        expanded_sections.insert("settings".into());
        expanded_sections.insert("operators".into());
        expanded_sections.insert("initializers".into());
        expanded_sections.insert("renderers".into());
        expanded_sections.insert("emitters".into());

        Self {
            doc: None,
            error: None,
            source_path: String::new(),
            read_only: true,
            save_format: (4, 2),
            pending_save: None,
            modified: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            system_indices: Vec::new(),
            selected_def: None,
            expanded_tree_nodes: HashSet::new(),
            expanded_sections,
            expanded_functions: HashSet::new(),
            effect_filter: String::new(),
            setting_filter: String::new(),
            only_changed: false,
            edit_panel_open: true,
            playing: true,
            looping: true,
            move_in_circle: false,
            show_floor: true,
            show_control_points: false,
            speed: 1.0,
            sim_time: 0.0,
            last_frame_time: None,
            emit_accum: Vec::new(),
            emitted_once: Vec::new(),
            particles: Vec::with_capacity(512),
            rng_state: 0x5EED_CAFE_1234_5678,
            active_cp: 0,
            control_points: [Vec3::ZERO, Vec3::new(0.0, 24.0, 0.0), Vec3::new(24.0, 0.0, 0.0), Vec3::ZERO],
            backdrop: BackdropColor::Theme,
            yaw: 0.55,
            pitch: 0.34,
            distance: 145.0,
            target: Vec3::new(0.0, 24.0, 0.0),
            material_cache: HashMap::new(),
            fallback_sprite: None,
            add_func_choice: HashMap::new(),
        }
    }

    pub fn load(
        &mut self,
        path: &str,
        bytes: &[u8],
        read_only: bool,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        ctx: Option<&egui::Context>,
    ) {
        self.doc = None;
        self.error = None;
        self.source_path = path.to_string();
        self.read_only = read_only;
        self.pending_save = None;
        self.modified = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.system_indices.clear();
        self.selected_def = None;
        self.expanded_functions.clear();
        self.material_cache.clear();
        self.reset_sim();

        match DmxRawDocument::parse(bytes) {
            Ok(doc) => {
                self.save_format = (doc.encoding_version.clamp(2, 5), doc.format_version.clamp(1, 2));
                self.doc = Some(doc);
                self.rebuild_system_index();
                if let Some(&first) = self.system_indices.first() {
                    self.selected_def = Some(first);
                }
                if let Some(c) = ctx {
                    self.preload_materials(c, pack, linked);
                }
            }
            Err(e) => {
                self.error = Some(format!("Failed to parse PCF: {e}"));
            }
        }
    }

    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        self.pending_save.take()
    }

    fn rebuild_system_index(&mut self) {
        self.system_indices.clear();
        let Some(ref doc) = self.doc else { return };
        // Prefer order in root's `particleSystemDefinitions` array if present
        let mut seen = HashSet::new();
        if let Some(root) = doc.elements.first() {
            for idx in root.get_elem_array("particleSystemDefinitions") {
                if doc.elements.get(idx).is_some_and(|e| e.type_name.eq_ignore_ascii_case("DmeParticleSystemDefinition"))
                    && seen.insert(idx)
                {
                    self.system_indices.push(idx);
                }
            }
        }
        for (i, e) in doc.elements.iter().enumerate() {
            if e.type_name.eq_ignore_ascii_case("DmeParticleSystemDefinition") && seen.insert(i) {
                self.system_indices.push(i);
            }
        }
    }

    fn reset_sim(&mut self) {
        self.sim_time = 0.0;
        self.particles.clear();
        self.emit_accum.clear();
        self.emitted_once.clear();
        self.last_frame_time = None;
    }

    fn push_undo(&mut self) {
        if let Some(ref doc) = self.doc {
            self.undo_stack.push(PcfUndoSnapshot {
                elements: doc.elements.clone(),
                selected_def: self.selected_def,
            });
            if self.undo_stack.len() > 40 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
            self.modified = true;
        }
    }

    fn undo(&mut self) {
        if let (Some(snap), Some(ref mut doc)) = (self.undo_stack.pop(), &mut self.doc) {
            self.redo_stack.push(PcfUndoSnapshot {
                elements: doc.elements.clone(),
                selected_def: self.selected_def,
            });
            doc.elements = snap.elements;
            self.selected_def = snap.selected_def;
            self.rebuild_system_index();
            self.reset_sim();
        }
    }

    fn redo(&mut self) {
        if let (Some(snap), Some(ref mut doc)) = (self.redo_stack.pop(), &mut self.doc) {
            self.undo_stack.push(PcfUndoSnapshot {
                elements: doc.elements.clone(),
                selected_def: self.selected_def,
            });
            doc.elements = snap.elements;
            self.selected_def = snap.selected_def;
            self.rebuild_system_index();
            self.reset_sim();
        }
    }

    fn preload_materials(
        &mut self,
        ctx: &egui::Context,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
    ) {
        let Some(ref doc) = self.doc else { return };
        let mut mat_paths = HashSet::new();
        for &si in &self.system_indices {
            if let Some(def) = doc.elements.get(si) {
                if let Some(m) = def.get_str("material") {
                    if !m.trim().is_empty() {
                        mat_paths.insert(m.trim().to_string());
                    }
                }
            }
        }
        for raw_mat in mat_paths {
            let key = raw_mat.to_ascii_lowercase();
            if self.material_cache.contains_key(&key) {
                continue;
            }
            let vis = resolve_pcf_material(ctx, &raw_mat, pack, linked);
            self.material_cache.insert(key, vis);
        }
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x.max(1);
        ((x >> 40) as f32) / 16_777_215.0
    }

    fn rand_range(&mut self, a: f32, b: f32) -> f32 {
        let lo = a.min(b);
        let hi = a.max(b);
        lo + (hi - lo) * self.next_rand()
    }

    fn step_simulation(&mut self, dt_raw: f32) {
        let Some(doc) = self.doc.clone() else { return };
        let Some(def_idx) = self.selected_def else { return };
        let dt = (dt_raw * self.speed).clamp(0.0, 0.05);
        if dt <= 0.0 || !self.playing {
            return;
        }
        self.sim_time += dt;

        if self.move_in_circle {
            let ang = self.sim_time * 1.35;
            self.control_points[0] = Vec3::new(ang.cos() * 44.0, self.control_points[0].y, ang.sin() * 44.0);
        }

        // Gather active particle definitions (selected + direct children)
        let mut active_defs: Vec<(usize, f32)> = vec![(def_idx, 0.0)];
        if let Some(root_def) = doc.elements.get(def_idx) {
            for c_idx in root_def.get_elem_array("children") {
                if let Some(c_elem) = doc.elements.get(c_idx) {
                    let delay = c_elem.get_float("m_flDelay").unwrap_or(0.0);
                    let target_name = c_elem
                        .find("m_ChildRef")
                        .and_then(|a| match a.value {
                            DmxVal::Element(Some(ti)) => doc.elements.get(ti).map(|e| e.name.as_str()),
                            _ => None,
                        })
                        .or_else(|| {
                            if c_elem.type_name.eq_ignore_ascii_case("DmeParticleSystemDefinition") {
                                Some(c_elem.name.as_str())
                            } else {
                                Some(c_elem.name.as_str())
                            }
                        });
                    if let Some(cname) = target_name {
                        if let Some(&child_def_idx) = self
                            .system_indices
                            .iter()
                            .find(|&&si| doc.elements.get(si).is_some_and(|e| e.name.eq_ignore_ascii_case(cname)))
                        {
                            if child_def_idx != def_idx {
                                active_defs.push((child_def_idx, delay));
                            }
                        }
                    }
                }
            }
        }

        if self.emit_accum.len() != active_defs.len() {
            self.emit_accum = vec![0.0; active_defs.len()];
            self.emitted_once = vec![false; active_defs.len()];
        }

        // Emit for primary system (children contribute subtle layered spawns cleanly inside single particle buffer)
        for (slot, (si, delay)) in active_defs.iter().enumerate() {
            if self.sim_time < *delay {
                continue;
            }
            let Some(def) = doc.elements.get(*si) else { continue };
            let max_p = def.get_int("max_particles").unwrap_or(1000).clamp(1, 2000) as usize;
            let emitters = def.get_elem_array("emitters");
            let mut to_spawn = 0usize;

            if emitters.is_empty() {
                self.emit_accum[slot] += 24.0 * dt;
                to_spawn = self.emit_accum[slot].floor() as usize;
                self.emit_accum[slot] -= to_spawn as f32;
            } else {
                for ei in emitters {
                    let Some(em) = doc.elements.get(ei) else { continue };
                    let fn_name = em.get_str("functionName").unwrap_or(&em.name).to_ascii_lowercase();
                    let start_t = em.get_float("emission_start_time").unwrap_or(0.0);
                    let dur = em.get_float("emission_duration").unwrap_or(0.0);
                    let local_t = self.sim_time - *delay;
                    if local_t < start_t {
                        continue;
                    }
                    if dur > 0.0 && local_t > start_t + dur {
                        continue;
                    }
                    if fn_name.contains("instant") || fn_name.contains("once") {
                        if !self.emitted_once[slot] {
                            let n = em.get_int("num_to_emit").unwrap_or(32).clamp(1, 400) as usize;
                            to_spawn += n;
                            self.emitted_once[slot] = true;
                        }
                    } else {
                        let rate = em.get_float("emission_rate").unwrap_or(35.0).clamp(0.0, 600.0);
                        self.emit_accum[slot] += rate * dt;
                        let n = self.emit_accum[slot].floor() as usize;
                        self.emit_accum[slot] -= n as f32;
                        to_spawn += n;
                    }
                }
            }

            let free = max_p.saturating_sub(self.particles.len());
            to_spawn = to_spawn.min(free).min(64);
            if to_spawn > 0 {
                let def_rad = def.get_float("radius").unwrap_or(8.0).clamp(0.5, 180.0);
                let def_col = def.get_color("color").unwrap_or([255, 255, 255, 255]);
                let def_rot = def.get_float("rotation").unwrap_or(0.0);
                let def_rspeed = def.get_float("rotation_speed").unwrap_or(0.0);
                let inits = def.get_elem_array("initializers");

                for _ in 0..to_spawn {
                    let mut p = SimParticle {
                        pos: self.control_points[0],
                        prev_pos: self.control_points[0],
                        vel: Vec3::new(
                            self.rand_range(-16.0, 16.0),
                            self.rand_range(12.0, 38.0),
                            self.rand_range(-16.0, 16.0),
                        ),
                        age: 0.0,
                        lifetime: 1.5,
                        radius: def_rad,
                        init_radius: def_rad,
                        color: [
                            def_col[0] as f32 / 255.0,
                            def_col[1] as f32 / 255.0,
                            def_col[2] as f32 / 255.0,
                        ],
                        init_color: [
                            def_col[0] as f32 / 255.0,
                            def_col[1] as f32 / 255.0,
                            def_col[2] as f32 / 255.0,
                        ],
                        alpha: def_col[3] as f32 / 255.0,
                        init_alpha: def_col[3] as f32 / 255.0,
                        rot_deg: def_rot,
                        rot_speed_deg: def_rspeed,
                    };

                    for ii in &inits {
                        let Some(init) = doc.elements.get(*ii) else { continue };
                        let fn_name = init.get_str("functionName").unwrap_or(&init.name).to_ascii_lowercase();
                        if fn_name.contains("lifetime") {
                            let lmin = init.get_float("lifetime_min").unwrap_or(0.6);
                            let lmax = init.get_float("lifetime_max").unwrap_or(2.2);
                            p.lifetime = self.rand_range(lmin, lmax).max(0.08);
                        } else if fn_name.contains("radius") {
                            let rmin = init.get_float("radius_min").unwrap_or(4.0);
                            let rmax = init.get_float("radius_max").unwrap_or(14.0);
                            p.radius = self.rand_range(rmin, rmax).max(0.4);
                            p.init_radius = p.radius;
                        } else if fn_name.contains("color") {
                            let c1 = init.get_color("color1").unwrap_or([255, 255, 255, 255]);
                            let c2 = init.get_color("color2").unwrap_or(c1);
                            let t = self.next_rand();
                            for k in 0..3 {
                                let v = ((c1[k] as f32) * (1.0 - t) + (c2[k] as f32) * t) / 255.0;
                                p.color[k] = v;
                                p.init_color[k] = v;
                            }
                        } else if fn_name.contains("alpha") {
                            let amin = init.get_int("alpha_min").unwrap_or(120) as f32 / 255.0;
                            let amax = init.get_int("alpha_max").unwrap_or(255) as f32 / 255.0;
                            p.alpha = self.rand_range(amin, amax).clamp(0.0, 1.0);
                            p.init_alpha = p.alpha;
                        } else if fn_name.contains("position") && fn_name.contains("sphere") {
                            let dmin = init.get_float("distance_min").unwrap_or(0.0);
                            let dmax = init.get_float("distance_max").unwrap_or(12.0);
                            let cp = (init.get_int("control_point_number").unwrap_or(0).clamp(0, 3)) as usize;
                            let mut dir = Vec3::new(
                                self.rand_range(-1.0, 1.0),
                                self.rand_range(-1.0, 1.0),
                                self.rand_range(-1.0, 1.0),
                            );
                            if dir.length_squared() < 1e-4 {
                                dir = Vec3::Y;
                            } else {
                                dir = dir.normalize();
                            }
                            let dist = self.rand_range(dmin, dmax);
                            p.pos = self.control_points[cp] + dir * dist;
                            p.prev_pos = p.pos;
                            let smin = init.get_float("speed_min").unwrap_or(0.0);
                            let smax = init.get_float("speed_max").unwrap_or(0.0);
                            if smax > 0.0 {
                                p.vel += dir * self.rand_range(smin, smax);
                            }
                            let lmin = init.get_vec3("speed_in_local_coordinate_system_min").unwrap_or([0.0; 3]);
                            let lmax = init.get_vec3("speed_in_local_coordinate_system_max").unwrap_or([0.0; 3]);
                            // Source local X forward, Y right, Z up -> Y-up viewer
                            p.vel += Vec3::new(
                                self.rand_range(lmin[0], lmax[0]),
                                self.rand_range(lmin[2], lmax[2]),
                                -self.rand_range(lmin[1], lmax[1]),
                            );
                        } else if fn_name.contains("position") && fn_name.contains("box") {
                            let bmin = init.get_vec3("min").unwrap_or([-10.0; 3]);
                            let bmax = init.get_vec3("max").unwrap_or([10.0; 3]);
                            let cp = (init.get_int("control point number").unwrap_or(0).clamp(0, 3)) as usize;
                            p.pos = self.control_points[cp]
                                + Vec3::new(
                                    self.rand_range(bmin[0], bmax[0]),
                                    self.rand_range(bmin[2], bmax[2]),
                                    -self.rand_range(bmin[1], bmax[1]),
                                );
                            p.prev_pos = p.pos;
                        } else if fn_name.contains("velocity") {
                            let vmin = init.get_vec3("velocity_min").unwrap_or([-18.0, -18.0, 10.0]);
                            let vmax = init.get_vec3("velocity_max").unwrap_or([18.0, 18.0, 48.0]);
                            p.vel = Vec3::new(
                                self.rand_range(vmin[0], vmax[0]),
                                self.rand_range(vmin[2], vmax[2]),
                                -self.rand_range(vmin[1], vmax[1]),
                            );
                        } else if fn_name.contains("rotation") && !fn_name.contains("speed") {
                            let rmin = init.get_float("rotation_initial").unwrap_or(0.0);
                            let roff = init.get_float("rotation_offset_min").unwrap_or(0.0);
                            let rmax = init.get_float("rotation_offset_max").unwrap_or(360.0);
                            p.rot_deg = rmin + self.rand_range(roff, rmax);
                        } else if fn_name.contains("rotation") && fn_name.contains("speed") {
                            let smin = init.get_float("rotation_speed_min").unwrap_or(-90.0);
                            let smax = init.get_float("rotation_speed_max").unwrap_or(90.0);
                            p.rot_speed_deg = self.rand_range(smin, smax);
                        }
                    }

                    self.particles.push(p);
                }
            }
        }

        // Run operators & forces on active particles
        if let Some(def) = doc.elements.get(def_idx) {
            let ops = def.get_elem_array("operators");
            let forces = def.get_elem_array("forces");

            let mut gravity = Vec3::ZERO;
            let mut drag = 0.0f32;
            let mut fade_end_col: Option<([f32; 3], f32, f32)> = None;
            let mut rad_scale: Option<(f32, f32, f32, f32)> = None;
            let mut alpha_fade: Option<(f32, f32, f32, f32, f32, f32)> = None;
            let mut spin_rate = 0.0f32;
            let mut twist_amt = 0.0f32;

            for oi in ops {
                let Some(op) = doc.elements.get(oi) else { continue };
                let fn_name = op.get_str("functionName").unwrap_or(&op.name).to_ascii_lowercase();
                if fn_name.contains("movement basic") {
                    let g = op.get_vec3("gravity").unwrap_or([0.0, 0.0, 0.0]);
                    gravity += Vec3::new(g[0], g[2], -g[1]);
                    drag += op.get_float("drag").unwrap_or(0.0).clamp(0.0, 10.0);
                } else if fn_name.contains("color fade") {
                    let c = op.get_color("color_fade").unwrap_or([255, 255, 255, 255]);
                    let ts = op.get_float("fade_start_time").unwrap_or(0.0);
                    let te = op.get_float("fade_end_time").unwrap_or(1.0).max(ts + 0.01);
                    fade_end_col = Some(([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0], ts, te));
                } else if fn_name.contains("radius scale") {
                    let ss = op.get_float("radius_start_scale").unwrap_or(1.0);
                    let es = op.get_float("radius_end_scale").unwrap_or(1.0);
                    let ts = op.get_float("start_time").unwrap_or(0.0);
                    let te = op.get_float("end_time").unwrap_or(1.0).max(ts + 0.01);
                    rad_scale = Some((ss, es, ts, te));
                } else if fn_name.contains("alpha fade") {
                    let sa = op.get_float("start_alpha").unwrap_or(1.0);
                    let ea = op.get_float("end_alpha").unwrap_or(0.0);
                    let is = op.get_float("start_fade_in_time").unwrap_or(0.0);
                    let ie = op.get_float("end_fade_in_time").unwrap_or(0.2);
                    let os = op.get_float("start_fade_out_time").unwrap_or(0.5);
                    let oe = op.get_float("end_fade_out_time").unwrap_or(1.0);
                    alpha_fade = Some((sa, ea, is, ie, os, oe));
                } else if fn_name.contains("rotation spin") {
                    spin_rate += op.get_float("spin_rate_degrees").unwrap_or(45.0);
                }
            }
            for fi in forces {
                let Some(fc) = doc.elements.get(fi) else { continue };
                let fn_name = fc.get_str("functionName").unwrap_or(&fc.name).to_ascii_lowercase();
                if fn_name.contains("twist") {
                    twist_amt += fc.get_float("amount of force").unwrap_or(20.0);
                }
            }

            for p in &mut self.particles {
                p.age += dt;
                p.prev_pos = p.pos;
                p.vel += gravity * dt;
                if twist_amt.abs() > 0.01 {
                    let rel = p.pos - self.control_points[0];
                    let tang = Vec3::new(-rel.z, 0.0, rel.x).normalize_or_zero();
                    p.vel += tang * (twist_amt * dt);
                }
                if drag > 0.0 {
                    p.vel *= (1.0 - drag * dt).clamp(0.0, 1.0);
                }
                p.pos += p.vel * dt;
                p.rot_deg += (p.rot_speed_deg + spin_rate) * dt;

                let life_t = (p.age / p.lifetime.max(0.01)).clamp(0.0, 1.0);
                if let Some((fc, ts, te)) = fade_end_col {
                    let f = ((life_t - ts) / (te - ts).max(0.01)).clamp(0.0, 1.0);
                    for k in 0..3 {
                        p.color[k] = p.init_color[k] * (1.0 - f) + fc[k] * f;
                    }
                }
                if let Some((ss, es, ts, te)) = rad_scale {
                    let f = ((life_t - ts) / (te - ts).max(0.01)).clamp(0.0, 1.0);
                    p.radius = p.init_radius * (ss * (1.0 - f) + es * f);
                }
                if let Some((sa, ea, is, ie, os, oe)) = alpha_fade {
                    let mut a = p.init_alpha;
                    if life_t < ie && ie > is {
                        let f = ((life_t - is) / (ie - is)).clamp(0.0, 1.0);
                        a = p.init_alpha * (sa * (1.0 - f) + f);
                    }
                    if life_t >= os && oe > os {
                        let f = ((life_t - os) / (oe - os)).clamp(0.0, 1.0);
                        a = p.init_alpha * ((1.0 - f) + ea * f);
                    }
                    p.alpha = a.clamp(0.0, 1.0);
                } else {
                    p.alpha = (p.init_alpha * (1.0 - life_t)).clamp(0.0, 1.0);
                }
            }
            self.particles.retain(|p| p.age < p.lifetime);

            if self.looping && self.particles.is_empty() && self.emitted_once.iter().all(|&b| b) && self.sim_time > 0.6 {
                self.reset_sim();
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        lang: AppLanguage,
        icons: &crate::icons::IconAtlas,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        entry_path: &str,
    ) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        if let Some(ref err) = self.error {
            ui.centered_and_justified(|ui| {
                ui.colored_label(HL_BAD, err);
            });
            return;
        }
        if self.doc.is_none() {
            return;
        }

        if self.fallback_sprite.is_none() {
            self.fallback_sprite = Some(build_radial_sprite_texture(ui.ctx()));
        }

        // Ctrl+Z / Ctrl+Y inside editor
        if !ui.ctx().wants_keyboard_input()
            && ui.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::Z))
        {
            if ui.input(|i| i.modifiers.shift) {
                self.redo();
            } else {
                self.undo();
            }
        }

        // Step simulation cleanly
        let now = ui.input(|i| i.time);
        let dt = match self.last_frame_time {
            Some(prev) => (now - prev).clamp(0.0, 0.05) as f32,
            None => 1.0 / 60.0,
        };
        self.last_frame_time = Some(now);
        if self.playing {
            self.step_simulation(dt);
            ui.ctx().request_repaint();
        }

        let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
        slite_bar(ui, "pcf_slite_toolbar", dark, Some((icons, entry_path, false, badge_name)), |ui| {
            ui.label(
                egui::RichText::new(if es { "Editor de Partículas .PCF" } else { ".PCF Particle Studio" })
                    .strong()
                    .size(12.5)
                    .color(accent_color(dark)),
            );
            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "{}: {} | {}: {}",
                    if es { "Sistemas" } else { "Effects" },
                    self.system_indices.len(),
                    if es { "Partículas" } else { "Particles" },
                    self.particles.len()
                ))
                .font(egui::FontId::monospace(11.5))
                .color(text_secondary(dark)),
            );
            if self.modified {
                ui.separator();
                ui.label(egui::RichText::new("* Modificado").size(11.5).color(HL_ACCENT));
            }
        });
        ui.add_space(4.0);

        // 1) Left Effects Browser (source-particle-editor style)
        egui::SidePanel::left("pcf_effects_browser")
            .resizable(true)
            .default_width(235.0)
            .min_width(185.0)
            .max_width(safe_side_panel_max_width(ui.ctx(), 185.0, 0.30, 340.0))
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(8)),
            )
            .show_inside(ui, |ui| {
                self.render_effects_list(ui, dark, es);
            });

        // 2) Right Inspector & Function Editor Panel (Image 1 & 2)
        if self.edit_panel_open {
            egui::SidePanel::right("pcf_right_editor")
                .resizable(true)
                .default_width(355.0)
                .min_width(290.0)
                .max_width(safe_side_panel_max_width(ui.ctx(), 290.0, 0.44, 520.0))
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(8)),
                )
                .show_inside(ui, |ui| {
                    self.render_right_editor(ui, dark, es, icons, pack, linked);
                });
        }

        // 3) Center: 3D Particle Viewport + Bottom Transport/Control Bar (Image 1 & 2)
        egui::TopBottomPanel::bottom("pcf_bottom_controls")
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show_inside(ui, |ui| {
                self.render_bottom_controls(ui, dark, es);
            });

        self.render_viewport(ui, dark);
    }

    fn render_effects_list(&mut self, ui: &mut egui::Ui, dark: bool, es: bool) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if es { "Efectos" } else { "Effects" })
                    .strong()
                    .size(12.5)
                    .color(text_primary(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{}", self.system_indices.len()))
                        .monospace()
                        .size(11.0)
                        .color(text_muted(dark)),
                );
            });
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.effect_filter)
                .hint_text(if es { "Buscar efectos..." } else { "Search effects..." })
                .desired_width(ui.available_width()),
        );
        ui.add_space(4.0);

        let mut pick_def: Option<usize> = None;
        let q = self.effect_filter.trim().to_ascii_lowercase();
        let indices = self.system_indices.clone();

        {
            let Some(ref doc) = self.doc else { return };
            egui::Frame::NONE
                .fill(if dark { HL_WELL } else { LT_WELL })
                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("pcf_effects_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for &si in &indices {
                                let Some(def) = doc.elements.get(si) else { continue };
                                if !q.is_empty() && !def.name.to_ascii_lowercase().contains(&q) {
                                    continue;
                                }
                                let children = def.get_elem_array("children");
                                let has_children = !children.is_empty();
                                let expanded = self.expanded_tree_nodes.contains(&si);
                                let selected = self.selected_def == Some(si);

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if has_children {
                                        let sym = if expanded { "−" } else { "+" };
                                        if ui
                                            .add(egui::Button::new(egui::RichText::new(sym).monospace().size(11.0)).frame(false).min_size(Vec2::new(16.0, 20.0)))
                                            .clicked()
                                        {
                                            if expanded {
                                                self.expanded_tree_nodes.remove(&si);
                                            } else {
                                                self.expanded_tree_nodes.insert(si);
                                            }
                                        }
                                    } else {
                                        ui.add_space(19.0);
                                    }

                                    let bg = if selected {
                                        if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 232, 210) }
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let resp = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(&def.name)
                                                .size(12.0)
                                                .color(if selected { accent_color(dark) } else { text_primary(dark) }),
                                        )
                                        .fill(bg)
                                        .frame(false)
                                        .min_size(Vec2::new(ui.available_width(), 21.0)),
                                    );
                                    if resp.clicked() {
                                        pick_def = Some(si);
                                    }
                                });

                                if has_children && expanded {
                                    for ci in children {
                                        if let Some(ce) = doc.elements.get(ci) {
                                            let cname = ce
                                                .find("m_ChildRef")
                                                .and_then(|a| match a.value {
                                                    DmxVal::Element(Some(ti)) => doc.elements.get(ti).map(|e| e.name.as_str()),
                                                    _ => None,
                                                })
                                                .unwrap_or(ce.name.as_str());
                                            ui.horizontal(|ui| {
                                                ui.add_space(28.0);
                                                if ui
                                                    .selectable_label(false, egui::RichText::new(format!("└ {cname}")).size(11.0).color(text_secondary(dark)))
                                                    .clicked()
                                                {
                                                    if let Some(&target_si) = indices.iter().find(|&&k| doc.elements.get(k).is_some_and(|e| e.name.eq_ignore_ascii_case(cname))) {
                                                        pick_def = Some(target_si);
                                                    }
                                                }
                                            });
                                        }
                                    }
                                }
                            }
                        });
                });
        }
        if let Some(si) = pick_def {
            self.selected_def = Some(si);
            self.reset_sim();
        }
    }

    fn render_bottom_controls(&mut self, ui: &mut egui::Ui, dark: bool, es: bool) {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add(ruled_button(if es { "Reiniciar" } else { "Restart" }, dark)).clicked() {
                self.reset_sim();
                self.playing = true;
            }
            if ui
                .add(ruled_button(
                    if self.playing {
                        if es { "Pausar" } else { "Pause" }
                    } else if es {
                        "Reanudar"
                    } else {
                        "Play"
                    },
                    dark,
                ))
                .clicked()
            {
                self.playing = !self.playing;
            }
            if ui
                .add(segment_button(if es { "Editar" } else { "Edit" }, self.edit_panel_open, dark))
                .clicked()
            {
                self.edit_panel_open = !self.edit_panel_open;
            }
            ui.checkbox(&mut self.looping, if es { "Bucle" } else { "Loop" });
            ui.checkbox(&mut self.move_in_circle, if es { "Mover en círculo" } else { "Move in a circle" });
            ui.checkbox(&mut self.show_floor, if es { "Piso" } else { "Floor" });
            ui.checkbox(&mut self.show_control_points, if es { "Puntos control" } else { "Control points" });
        });

        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(if es { "Velocidad" } else { "Speed" }).size(11.5).color(text_secondary(dark)));
            ui.add(egui::Slider::new(&mut self.speed, 0.1..=2.0).show_value(false));
            ui.label(egui::RichText::new(format!("{:.2}x", self.speed)).monospace().size(11.5));
            if ui.add(ruled_button("1x", dark)).clicked() {
                self.speed = 1.0;
            }
            ui.separator();
            ui.label(egui::RichText::new(if es { "Fondo" } else { "Background" }).size(11.5).color(text_secondary(dark)));
            crate::theme::backdrop_selector(ui, &mut self.backdrop, "pcf_bg_combo", es);

            ui.separator();
            egui::ComboBox::from_id_salt("pcf_cp_combo")
                .selected_text(format!("Control point {}", self.active_cp))
                .width(118.0)
                .show_ui(ui, |ui| {
                    for i in 0..4 {
                        ui.selectable_value(&mut self.active_cp, i, format!("Control point {i}"));
                    }
                });
            let cp = &mut self.control_points[self.active_cp];
            ui.label(egui::RichText::new(if es { "Posición" } else { "Position" }).size(11.5).color(text_secondary(dark)));
            ui.add(egui::DragValue::new(&mut cp.x).speed(0.5).prefix("X "));
            ui.add(egui::DragValue::new(&mut cp.y).speed(0.5).prefix("Y "));
            ui.add(egui::DragValue::new(&mut cp.z).speed(0.5).prefix("Z "));
        });
    }

    fn render_right_editor(
        &mut self,
        ui: &mut egui::Ui,
        dark: bool,
        es: bool,
        icons: &crate::icons::IconAtlas,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
    ) {
        // Row 1: Save / Format / Undo / Redo (identical to Image 1 & 2)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            if !self.read_only {
                let save_btn = if self.modified {
                    accent_button(if es { "Aplicar .pcf" } else { "Save .pcf" })
                } else {
                    ruled_button(if es { "Aplicar .pcf" } else { "Save .pcf" }, dark)
                };
                if ui.add(save_btn).clicked() {
                    if let Some(ref doc) = self.doc {
                        match doc.serialize_pcf(self.save_format.0, self.save_format.1) {
                            Ok(bytes) => {
                                self.pending_save = Some(bytes);
                                self.modified = false;
                            }
                            Err(e) => {
                                self.error = Some(format!("Failed to save .pcf: {e}"));
                            }
                        }
                    }
                }
            }
            egui::ComboBox::from_id_salt("pcf_save_fmt")
                .selected_text(format!("PCF {} (bin {})", self.save_format.1, self.save_format.0))
                .width(142.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.save_format, (4, 2), "L4D2 / SFM / CS:GO (bin 4, pcf 2)");
                    ui.selectable_value(&mut self.save_format, (5, 2), "Portal 2 / SFM (bin 5, pcf 2)");
                    ui.selectable_value(&mut self.save_format, (3, 2), "Left 4 Dead 1 (bin 3, pcf 2)");
                    ui.selectable_value(&mut self.save_format, (2, 1), "TF2 / HL2 / GMod (bin 2, pcf 1)");
                });
            if ui.add_enabled(!self.undo_stack.is_empty(), ruled_button(if es { "Deshacer" } else { "Undo" }, dark)).clicked() {
                self.undo();
            }
            if ui.add_enabled(!self.redo_stack.is_empty(), ruled_button(if es { "Rehacer" } else { "Redo" }, dark)).clicked() {
                self.redo();
            }
        });

        ui.add_space(5.0);

        let Some(def_idx) = self.selected_def else { return };
        let Some(def_clone) = self.doc.as_ref().and_then(|d| d.elements.get(def_idx).cloned()) else {
            return;
        };

        // Row 2: System Name & Material thumbnail box (Image 1 & 2)
        let mut name_edit = def_clone.name.clone();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if es { "Nombre" } else { "Name" }).size(11.5).color(text_secondary(dark)));
            let resp = ui.add(egui::TextEdit::singleline(&mut name_edit).desired_width(ui.available_width()));
            if resp.lost_focus() && name_edit.trim() != def_clone.name && !name_edit.trim().is_empty() {
                self.push_undo();
                if let Some(ref mut doc) = self.doc {
                    if let Some(el) = doc.elements.get_mut(def_idx) {
                        el.name = name_edit.trim().to_string();
                    }
                }
            }
        });

        let mat_str = def_clone.get_str("material").unwrap_or("").to_string();
        let mat_key = mat_str.to_ascii_lowercase();
        let thumb_opt = self.material_cache.get(&mat_key).and_then(|m| m.thumb.clone());
        let mut mat_edit = mat_str.clone();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Material").size(11.5).color(text_secondary(dark)));
            let (t_rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            ui.painter().rect_filled(t_rect, CornerRadius::same(3), if dark { HL_WELL } else { LT_WELL });
            ui.painter().rect_stroke(t_rect, CornerRadius::same(3), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);
            if let Some(ref th) = thumb_opt {
                ui.painter().image(
                    th.id(),
                    t_rect.shrink(2.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else if let Some(qtex) = icons.ui_icon("missing_question") {
                ui.painter().image(
                    qtex.id(),
                    t_rect.shrink(5.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    if dark { Color32::from_rgb(200, 204, 212) } else { Color32::from_rgb(42, 46, 54) },
                );
            }
            let mr = ui.add(egui::TextEdit::singleline(&mut mat_edit).desired_width(ui.available_width()));
            if mr.lost_focus() && mat_edit.trim() != mat_str {
                self.push_undo();
                if let Some(ref mut doc) = self.doc {
                    if let Some(el) = doc.elements.get_mut(def_idx) {
                        el.set("material", DmxVal::String(mat_edit.trim().to_string()));
                    }
                }
                self.preload_materials(ui.ctx(), pack, linked);
            }
        });

        // Effect CRUD buttons
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            if ui.add(ruled_button(if es { "Nuevo efecto" } else { "New effect" }, dark)).clicked() {
                self.create_new_effect();
            }
            if ui.add(ruled_button(if es { "Copiar efecto" } else { "Copy effect" }, dark)).clicked() {
                self.duplicate_effect(def_idx);
            }
            if ui.add_enabled(self.system_indices.len() > 1, ruled_button(if es { "Eliminar" } else { "Delete effect" }, dark)).clicked() {
                self.delete_effect(def_idx);
            }
        });

        // Search settings & Only changed filter
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.setting_filter)
                    .hint_text(if es { "Buscar ajustes..." } else { "Search settings" })
                    .desired_width((ui.available_width() - 108.0).max(110.0)),
            );
            ui.checkbox(&mut self.only_changed, if es { "Solo activos" } else { "Only changed" });
        });
        ui.add_space(4.0);

        let q = self.setting_filter.trim().to_ascii_lowercase();
        let panel_w = ui.available_width().max(220.0);

        egui::ScrollArea::vertical()
            .id_salt("pcf_inspector_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(panel_w);
                ui.spacing_mut().item_spacing.y = 5.0;

                // Section 1: Settings
                let mut settings_attrs: Vec<(usize, DmxRawAttr)> = Vec::new();
                if let Some(el) = self.doc.as_ref().and_then(|d| d.elements.get(def_idx)) {
                    for (ai, attr) in el.attributes.iter().enumerate() {
                        let ln = attr.name.to_ascii_lowercase();
                        if FUNCTION_LIST_KEYS.iter().any(|&(k, _, _)| k == ln) {
                            continue;
                        }
                        if matches!(attr.value, DmxVal::Array(1, _)) {
                            continue;
                        }
                        if !q.is_empty() && !ln.contains(&q) {
                            continue;
                        }
                        settings_attrs.push((ai, attr.clone()));
                    }
                }
                self.render_collapsible_section(ui, dark, "settings", if es { "Ajustes" } else { "Settings" }, settings_attrs.len(), |this, ui| {
                    for (ai, attr) in &settings_attrs {
                        this.render_attribute_editor(ui, dark, def_idx, *ai, attr);
                    }
                });

                // Sections 2..8: Renderers, Operators, Initializers, Emitters, Forces, Constraints, Children
                for &(list_key, label_en, _default_fn) in FUNCTION_LIST_KEYS {
                    let child_elems: Vec<usize> = self
                        .doc
                        .as_ref()
                        .and_then(|d| d.elements.get(def_idx))
                        .map(|e| e.get_elem_array(list_key))
                        .unwrap_or_default();
                    let label = if es {
                        match list_key {
                            "renderers" => "Renderizadores",
                            "operators" => "Operadores",
                            "initializers" => "Inicializadores",
                            "emitters" => "Emisores",
                            "forces" => "Fuerzas",
                            "constraints" => "Restricciones",
                            "children" => "Hijos",
                            _ => label_en,
                        }
                    } else {
                        label_en
                    };

                    if self.only_changed && child_elems.is_empty() && q.is_empty() {
                        continue;
                    }

                    self.render_collapsible_section(ui, dark, list_key, label, child_elems.len(), |this, ui| {
                        let mut move_req: Option<(usize, isize)> = None;
                        let mut dup_req: Option<usize> = None;
                        let mut del_req: Option<usize> = None;

                        for (pos, &elem_i) in child_elems.iter().enumerate() {
                            let Some(func_el) = this.doc.as_ref().and_then(|d| d.elements.get(elem_i)).cloned() else {
                                continue;
                            };
                            let fn_title = func_el
                                .get_str("functionName")
                                .filter(|s| !s.is_empty())
                                .unwrap_or(func_el.name.as_str())
                                .to_string();
                            if !q.is_empty()
                                && !fn_title.to_ascii_lowercase().contains(&q)
                                && !func_el.attributes.iter().any(|a| a.name.to_ascii_lowercase().contains(&q))
                            {
                                continue;
                            }

                            let is_open = this.expanded_functions.contains(&elem_i) || !q.is_empty();
                            egui::Frame::NONE
                                .fill(if dark { HL_WELL } else { LT_WELL })
                                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let sym = if is_open { "−" } else { "+" };
                                        if ui
                                            .add(egui::Button::new(egui::RichText::new(sym).monospace().size(11.0)).frame(false).min_size(Vec2::new(16.0, 18.0)))
                                            .clicked()
                                        {
                                            if is_open {
                                                this.expanded_functions.remove(&elem_i);
                                            } else {
                                                this.expanded_functions.insert(elem_i);
                                            }
                                        }
                                        ui.add(
                                            egui::Label::new(egui::RichText::new(&fn_title).size(11.5).color(text_primary(dark)))
                                                .truncate(),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.small_button("×").on_hover_text(if es { "Quitar" } else { "Remove" }).clicked() {
                                                del_req = Some(pos);
                                            }
                                            if list_key != "children" && ui.small_button("❐").on_hover_text(if es { "Duplicar" } else { "Duplicate" }).clicked() {
                                                dup_req = Some(pos);
                                            }
                                            if pos + 1 < child_elems.len() && ui.small_button("↓").clicked() {
                                                move_req = Some((pos, 1));
                                            }
                                            if pos > 0 && ui.small_button("↑").clicked() {
                                                move_req = Some((pos, -1));
                                            }
                                        });
                                    });

                                    if is_open {
                                        ui.add_space(3.0);
                                        for (ai, attr) in func_el.attributes.iter().enumerate() {
                                            if attr.name.eq_ignore_ascii_case("functionName") {
                                                continue;
                                            }
                                            if !q.is_empty() && !attr.name.to_ascii_lowercase().contains(&q) {
                                                continue;
                                            }
                                            this.render_attribute_editor(ui, dark, elem_i, ai, attr);
                                        }
                                    }
                                });
                        }

                        if let Some((pos, delta)) = move_req {
                            this.move_function_item(def_idx, list_key, pos, delta);
                        }
                        if let Some(pos) = dup_req {
                            this.duplicate_function_item(def_idx, list_key, pos);
                        }
                        if let Some(pos) = del_req {
                            this.remove_function_item(def_idx, list_key, pos);
                        }

                        // "Add to <category>" dropdown (like Image 2)
                        let choices: &[&str] = match list_key {
                            "operators" => BUILTIN_OPERATORS,
                            "initializers" => BUILTIN_INITIALIZERS,
                            "emitters" => BUILTIN_EMITTERS,
                            "renderers" => BUILTIN_RENDERERS,
                            "forces" => BUILTIN_FORCES,
                            _ => &[],
                        };
                        if !choices.is_empty() {
                            ui.add_space(3.0);
                            let mut picked: Option<String> = None;
                            egui::ComboBox::from_id_salt(("pcf_add_fn", list_key))
                                .selected_text(format!("Add to {list_key}"))
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for &c in choices {
                                        if ui.selectable_label(false, c).clicked() {
                                            picked = Some(c.to_string());
                                        }
                                    }
                                });
                            if let Some(fn_name) = picked {
                                this.add_function_item(def_idx, list_key, &fn_name);
                            }
                        }
                    });
                }
            });
    }

    fn render_collapsible_section(
        &mut self,
        ui: &mut egui::Ui,
        dark: bool,
        key: &str,
        title: &str,
        count: usize,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let open = self.expanded_sections.contains(key) || !self.setting_filter.trim().is_empty();
        ui.horizontal(|ui| {
            let sym = if open { "−" } else { "+" };
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(format!("{sym} {title}"))
                            .strong()
                            .size(12.0)
                            .color(text_primary(dark)),
                    )
                    .frame(false),
                )
                .clicked()
            {
                if self.expanded_sections.contains(key) {
                    self.expanded_sections.remove(key);
                } else {
                    self.expanded_sections.insert(key.to_string());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(count.to_string()).monospace().size(11.0).color(text_muted(dark)));
            });
        });
        if open {
            ui.indent(("pcf_sec_ind", key), |ui| {
                body(self, ui);
            });
        }
    }

    fn render_attribute_editor(
        &mut self,
        ui: &mut egui::Ui,
        dark: bool,
        elem_idx: usize,
        attr_idx: usize,
        attr: &DmxRawAttr,
    ) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&attr.name).size(11.0).color(text_secondary(dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match &attr.value {
                    DmxVal::Color(rgba) => {
                        let mut rgb = [rgba[0], rgba[1], rgba[2]];
                        let mut a = rgba[3] as i32;
                        let r_a = ui.add(egui::DragValue::new(&mut a).range(0..=255).speed(1.0));
                        let r_c = ui.color_edit_button_srgb(&mut rgb);
                        if r_c.changed() || r_a.changed() {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = DmxVal::Color([rgb[0], rgb[1], rgb[2], a.clamp(0, 255) as u8]);
                                }
                            }
                        }
                    }
                    DmxVal::Float(v) => {
                        let mut val = *v;
                        if ui.add(egui::DragValue::new(&mut val).speed(0.05)).changed() {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = DmxVal::Float(val);
                                }
                            }
                        }
                    }
                    DmxVal::Int(v) => {
                        let mut val = *v;
                        if ui.add(egui::DragValue::new(&mut val).speed(1.0)).changed() {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = DmxVal::Int(val);
                                }
                            }
                        }
                    }
                    DmxVal::Bool(b) => {
                        let mut val = *b;
                        if ui.checkbox(&mut val, "").changed() {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = DmxVal::Bool(val);
                                }
                            }
                        }
                    }
                    DmxVal::String(sv) => {
                        let mut val = sv.clone();
                        if ui.add(egui::TextEdit::singleline(&mut val).desired_width(130.0)).lost_focus() && val != *sv {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = DmxVal::String(val);
                                }
                            }
                        }
                    }
                    DmxVal::Vec3(v) | DmxVal::QAngle(v) => {
                        let mut vv = *v;
                        let is_qangle = matches!(attr.value, DmxVal::QAngle(_));
                        let r2 = ui.add(egui::DragValue::new(&mut vv[2]).speed(0.2));
                        let r1 = ui.add(egui::DragValue::new(&mut vv[1]).speed(0.2));
                        let r0 = ui.add(egui::DragValue::new(&mut vv[0]).speed(0.2));
                        if r0.changed() || r1.changed() || r2.changed() {
                            self.push_undo();
                            if let Some(ref mut doc) = self.doc {
                                if let Some(at) = doc.elements.get_mut(elem_idx).and_then(|e| e.attributes.get_mut(attr_idx)) {
                                    at.value = if is_qangle { DmxVal::QAngle(vv) } else { DmxVal::Vec3(vv) };
                                }
                            }
                        }
                    }
                    other => {
                        ui.label(
                            egui::RichText::new(other.type_label())
                                .monospace()
                                .size(10.5)
                                .color(text_muted(dark)),
                        );
                    }
                }
            });
        });
    }

    fn render_viewport(&mut self, ui: &mut egui::Ui, dark: bool) {
        let avail = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail.x.max(64.0), avail.y.max(64.0)), Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        let bg = self.backdrop.pure_color().unwrap_or(if dark {
            Color32::from_rgb(29, 31, 33)
        } else {
            Color32::from_rgb(44, 48, 54)
        });
        painter.rect_filled(rect, CornerRadius::same(4), bg);
        painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);

        // Orbit / zoom controls
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            self.yaw -= d.x * 0.009;
            self.pitch = (self.pitch + d.y * 0.009).clamp(-1.45, 1.45);
        } else if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
            let d = resp.drag_delta();
            let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch);
            let right = rot * Vec3::X;
            let up = rot * Vec3::Y;
            let pan_s = (self.distance * 0.002).max(0.05);
            self.target -= right * (d.x * pan_s) - up * (d.y * pan_s);
        }
        if resp.hovered() {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                self.distance = (self.distance * (1.0 - scroll_y * 0.002)).clamp(16.0, 2000.0);
            }
        }

        let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
        let proj = Mat4::perspective_rh(48.0_f32.to_radians(), aspect, 1.0, 4096.0);
        let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch);
        let cam_pos = self.target + rot * Vec3::new(0.0, 0.0, self.distance);
        let view = Mat4::look_at_rh(cam_pos, self.target, Vec3::Y);
        let vp = proj * view;

        let project = |p: Vec3| -> Option<(Pos2, f32)> {
            let v4 = vp * glam::Vec4::new(p.x, p.y, p.z, 1.0);
            if v4.w <= 0.1 {
                return None;
            }
            let ndc = v4.truncate() / v4.w;
            if ndc.x.abs() > 2.2 || ndc.y.abs() > 2.2 {
                return None;
            }
            let sx = rect.center().x + ndc.x * (rect.width() * 0.5);
            let sy = rect.center().y - ndc.y * (rect.height() * 0.5);
            Some((Pos2::new(sx, sy), v4.w))
        };

        // Floor grid matching Image 1 & 2
        if self.show_floor {
            let grid_col = Color32::from_rgba_unmultiplied(150, 158, 168, 52);
            let axis_col = Color32::from_rgba_unmultiplied(175, 184, 196, 86);
            for i in -8..=8 {
                let c = i as f32 * 16.0;
                let st = Stroke::new(if i == 0 { 1.3_f32 } else { 1.0_f32 }, if i == 0 { axis_col } else { grid_col });
                if let (Some((a, _)), Some((b, _))) = (project(Vec3::new(c, 0.0, -128.0)), project(Vec3::new(c, 0.0, 128.0))) {
                    painter.line_segment([a, b], st);
                }
                if let (Some((a, _)), Some((b, _))) = (project(Vec3::new(-128.0, 0.0, c)), project(Vec3::new(128.0, 0.0, c))) {
                    painter.line_segment([a, b], st);
                }
            }
        }

        // Control point axes overlay
        if self.show_control_points {
            for (ci, &cp) in self.control_points.iter().enumerate() {
                if let Some((o, _)) = project(cp) {
                    if let Some((px, _)) = project(cp + Vec3::X * 12.0) {
                        painter.line_segment([o, px], Stroke::new(1.8_f32, Color32::from_rgb(235, 85, 85)));
                    }
                    if let Some((py, _)) = project(cp + Vec3::Y * 12.0) {
                        painter.line_segment([o, py], Stroke::new(1.8_f32, Color32::from_rgb(90, 215, 110)));
                    }
                    if let Some((pz, _)) = project(cp + Vec3::Z * 12.0) {
                        painter.line_segment([o, pz], Stroke::new(1.8_f32, Color32::from_rgb(90, 155, 245)));
                    }
                    painter.text(o + Vec2::new(4.0, -12.0), egui::Align2::LEFT_TOP, format!("CP{ci}"), egui::FontId::monospace(10.5), HL_ACCENT);
                }
            }
        }

        // Active material texture lookup
        let active_mat = self
            .doc
            .as_ref()
            .and_then(|d| self.selected_def.and_then(|i| d.elements.get(i)))
            .and_then(|e| e.get_str("material"))
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let mat_vis = self.material_cache.get(&active_mat);
        let sprite_tex = mat_vis
            .and_then(|m| m.texture.as_ref())
            .or(self.fallback_sprite.as_ref());

        // Depth-sort particles far -> near
        let mut draw_list: Vec<(usize, Pos2, f32, f32)> = self
            .particles
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let (spos, w) = project(p.pos)?;
                let px_rad = ((p.radius / w) * rect.height() * 0.95).clamp(2.0, 260.0);
                Some((i, spos, w, px_rad))
            })
            .collect();
        draw_list.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

        if let Some(tex) = sprite_tex {
            for (pi, spos, _w, px_rad) in draw_list {
                let p = &self.particles[pi];
                let r_u8 = (p.color[0].clamp(0.0, 1.0) * 255.0) as u8;
                let g_u8 = (p.color[1].clamp(0.0, 1.0) * 255.0) as u8;
                let b_u8 = (p.color[2].clamp(0.0, 1.0) * 255.0) as u8;
                let a_u8 = (p.alpha.clamp(0.0, 1.0) * 255.0) as u8;
                if a_u8 < 2 {
                    continue;
                }
                let tint = Color32::from_rgba_unmultiplied(r_u8, g_u8, b_u8, a_u8);
                let qrect = Rect::from_center_size(spos, Vec2::splat(px_rad * 2.0));
                if p.rot_deg.abs() > 0.5 {
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    let rad = p.rot_deg.to_radians();
                    let (sin_a, cos_a) = rad.sin_cos();
                    let corners = [(-1.0, -1.0, 0.0, 0.0), (1.0, -1.0, 1.0, 0.0), (1.0, 1.0, 1.0, 1.0), (-1.0, 1.0, 0.0, 1.0)];
                    for (cx, cy, u, v) in corners {
                        let rx = (cx * cos_a - cy * sin_a) * px_rad;
                        let ry = (cx * sin_a + cy * cos_a) * px_rad;
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: Pos2::new(spos.x + rx, spos.y + ry),
                            uv: Pos2::new(u, v),
                            color: tint,
                        });
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    painter.add(egui::Shape::mesh(mesh));
                } else {
                    painter.image(
                        tex.id(),
                        qrect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }
        }
    }

    fn create_new_effect(&mut self) {
        self.push_undo();
        let Some(ref mut doc) = self.doc else { return };
        let new_idx = doc.elements.len();
        let name = format!("custom_effect_{}", self.system_indices.len() + 1);
        doc.elements.push(DmxRawElem {
            type_name: "DmeParticleSystemDefinition".into(),
            name,
            uuid: [(new_idx & 0xFF) as u8; 16],
            attributes: vec![
                DmxRawAttr { name: "max_particles".into(), value: DmxVal::Int(500) },
                DmxRawAttr { name: "radius".into(), value: DmxVal::Float(10.0) },
                DmxRawAttr { name: "color".into(), value: DmxVal::Color([255, 160, 64, 255]) },
                DmxRawAttr { name: "material".into(), value: DmxVal::String("particle/particle_glow_01.vmt".into()) },
                DmxRawAttr { name: "renderers".into(), value: DmxVal::Array(1, Vec::new()) },
                DmxRawAttr { name: "operators".into(), value: DmxVal::Array(1, Vec::new()) },
                DmxRawAttr { name: "initializers".into(), value: DmxVal::Array(1, Vec::new()) },
                DmxRawAttr { name: "emitters".into(), value: DmxVal::Array(1, Vec::new()) },
            ],
        });
        if let Some(root) = doc.elements.first_mut() {
            let mut defs = root.get_elem_array("particleSystemDefinitions");
            defs.push(new_idx);
            root.set(
                "particleSystemDefinitions",
                DmxVal::Array(1, defs.into_iter().map(|i| DmxVal::Element(Some(i))).collect()),
            );
        }
        self.rebuild_system_index();
        self.selected_def = Some(new_idx);
        self.reset_sim();
    }

    fn duplicate_effect(&mut self, src_idx: usize) {
        self.push_undo();
        let Some(ref mut doc) = self.doc else { return };
        let Some(mut cloned) = doc.elements.get(src_idx).cloned() else { return };
        let new_idx = doc.elements.len();
        cloned.name = format!("{}_copy", cloned.name);
        doc.elements.push(cloned);
        if let Some(root) = doc.elements.first_mut() {
            let mut defs = root.get_elem_array("particleSystemDefinitions");
            defs.push(new_idx);
            root.set(
                "particleSystemDefinitions",
                DmxVal::Array(1, defs.into_iter().map(|i| DmxVal::Element(Some(i))).collect()),
            );
        }
        self.rebuild_system_index();
        self.selected_def = Some(new_idx);
        self.reset_sim();
    }

    fn delete_effect(&mut self, target_idx: usize) {
        if self.system_indices.len() <= 1 {
            return;
        }
        self.push_undo();
        if let Some(ref mut doc) = self.doc {
            if let Some(root) = doc.elements.first_mut() {
                let defs: Vec<DmxVal> = root
                    .get_elem_array("particleSystemDefinitions")
                    .into_iter()
                    .filter(|&i| i != target_idx)
                    .map(|i| DmxVal::Element(Some(i)))
                    .collect();
                root.set("particleSystemDefinitions", DmxVal::Array(1, defs));
            }
            if let Some(el) = doc.elements.get_mut(target_idx) {
                el.type_name = "DmElementDeleted".into();
            }
        }
        self.rebuild_system_index();
        self.selected_def = self.system_indices.first().copied();
        self.reset_sim();
    }

    fn move_function_item(&mut self, def_idx: usize, key: &str, pos: usize, delta: isize) {
        let Some(ref doc) = self.doc else { return };
        let Some(def) = doc.elements.get(def_idx) else { return };
        let mut arr = def.get_elem_array(key);
        let new_pos = (pos as isize + delta).clamp(0, arr.len().saturating_sub(1) as isize) as usize;
        if new_pos == pos || pos >= arr.len() {
            return;
        }
        self.push_undo();
        arr.swap(pos, new_pos);
        if let Some(ref mut doc_m) = self.doc {
            if let Some(def_m) = doc_m.elements.get_mut(def_idx) {
                def_m.set(key, DmxVal::Array(1, arr.into_iter().map(|i| DmxVal::Element(Some(i))).collect()));
            }
        }
    }

    fn remove_function_item(&mut self, def_idx: usize, key: &str, pos: usize) {
        self.push_undo();
        if let Some(ref mut doc) = self.doc {
            if let Some(def) = doc.elements.get_mut(def_idx) {
                let mut arr = def.get_elem_array(key);
                if pos < arr.len() {
                    arr.remove(pos);
                    def.set(key, DmxVal::Array(1, arr.into_iter().map(|i| DmxVal::Element(Some(i))).collect()));
                }
            }
        }
    }

    fn duplicate_function_item(&mut self, def_idx: usize, key: &str, pos: usize) {
        let Some(ref doc) = self.doc else { return };
        let arr = doc.elements.get(def_idx).map(|e| e.get_elem_array(key)).unwrap_or_default();
        let Some(&src_elem) = arr.get(pos) else { return };
        let Some(cloned) = doc.elements.get(src_elem).cloned() else { return };
        self.push_undo();
        if let Some(ref mut doc_m) = self.doc {
            let new_idx = doc_m.elements.len();
            doc_m.elements.push(cloned);
            if let Some(def_m) = doc_m.elements.get_mut(def_idx) {
                let mut arr_m = def_m.get_elem_array(key);
                arr_m.insert((pos + 1).min(arr_m.len()), new_idx);
                def_m.set(key, DmxVal::Array(1, arr_m.into_iter().map(|i| DmxVal::Element(Some(i))).collect()));
            }
        }
    }

    fn add_function_item(&mut self, def_idx: usize, key: &str, fn_name: &str) {
        self.push_undo();
        let Some(ref mut doc) = self.doc else { return };
        let new_idx = doc.elements.len();
        let mut attrs = vec![DmxRawAttr {
            name: "functionName".into(),
            value: DmxVal::String(fn_name.to_string()),
        }];
        match fn_name {
            "Movement Basic" => {
                attrs.push(DmxRawAttr { name: "gravity".into(), value: DmxVal::Vec3([0.0, 0.0, -40.0]) });
                attrs.push(DmxRawAttr { name: "drag".into(), value: DmxVal::Float(0.0) });
            }
            "Color Fade" => {
                attrs.push(DmxRawAttr { name: "color_fade".into(), value: DmxVal::Color([255, 110, 30, 255]) });
                attrs.push(DmxRawAttr { name: "fade_start_time".into(), value: DmxVal::Float(0.0) });
                attrs.push(DmxRawAttr { name: "fade_end_time".into(), value: DmxVal::Float(0.75) });
            }
            "Color Random" => {
                attrs.push(DmxRawAttr { name: "color1".into(), value: DmxVal::Color([255, 220, 120, 255]) });
                attrs.push(DmxRawAttr { name: "color2".into(), value: DmxVal::Color([255, 90, 30, 255]) });
            }
            "Alpha Fade and Decay" => {
                attrs.push(DmxRawAttr { name: "start_alpha".into(), value: DmxVal::Float(1.0) });
                attrs.push(DmxRawAttr { name: "end_alpha".into(), value: DmxVal::Float(0.0) });
                attrs.push(DmxRawAttr { name: "start_fade_out_time".into(), value: DmxVal::Float(0.5) });
                attrs.push(DmxRawAttr { name: "end_fade_out_time".into(), value: DmxVal::Float(1.0) });
            }
            "Radius Scale" => {
                attrs.push(DmxRawAttr { name: "radius_start_scale".into(), value: DmxVal::Float(1.0) });
                attrs.push(DmxRawAttr { name: "radius_end_scale".into(), value: DmxVal::Float(0.2) });
            }
            "Position Within Sphere Random" => {
                attrs.push(DmxRawAttr { name: "distance_min".into(), value: DmxVal::Float(0.0) });
                attrs.push(DmxRawAttr { name: "distance_max".into(), value: DmxVal::Float(14.0) });
                attrs.push(DmxRawAttr { name: "speed_min".into(), value: DmxVal::Float(10.0) });
                attrs.push(DmxRawAttr { name: "speed_max".into(), value: DmxVal::Float(35.0) });
            }
            "Lifetime Random" => {
                attrs.push(DmxRawAttr { name: "lifetime_min".into(), value: DmxVal::Float(0.8) });
                attrs.push(DmxRawAttr { name: "lifetime_max".into(), value: DmxVal::Float(1.8) });
            }
            "emit_continuously" => {
                attrs.push(DmxRawAttr { name: "emission_rate".into(), value: DmxVal::Float(40.0) });
            }
            "emit_instantaneously" => {
                attrs.push(DmxRawAttr { name: "num_to_emit".into(), value: DmxVal::Int(45) });
            }
            _ => {}
        }
        doc.elements.push(DmxRawElem {
            type_name: "DmeParticleOperator".into(),
            name: fn_name.to_string(),
            uuid: [(new_idx & 0xFF) as u8; 16],
            attributes: attrs,
        });
        if let Some(def) = doc.elements.get_mut(def_idx) {
            let mut arr = def.get_elem_array(key);
            arr.push(new_idx);
            def.set(key, DmxVal::Array(1, arr.into_iter().map(|i| DmxVal::Element(Some(i))).collect()));
        }
        self.expanded_functions.insert(new_idx);
    }
}

fn build_radial_sprite_texture(ctx: &egui::Context) -> TextureHandle {
    let sz = 64usize;
    let mut rgba = vec![0u8; sz * sz * 4];
    for y in 0..sz {
        for x in 0..sz {
            let dx = (x as f32 + 0.5) / sz as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / sz as f32 * 2.0 - 1.0;
            let d = (dx * dx + dy * dy).sqrt();
            let falloff = (1.0 - d).clamp(0.0, 1.0).powf(2.1);
            let idx = (y * sz + x) * 4;
            rgba[idx] = 255;
            rgba[idx + 1] = 255;
            rgba[idx + 2] = 255;
            rgba[idx + 3] = (falloff * 255.0) as u8;
        }
    }
    let ci = ColorImage::from_rgba_unmultiplied([sz, sz], &rgba);
    ctx.load_texture("pcf_fallback_glow_sprite", ci, TextureOptions::LINEAR)
}

fn resolve_pcf_material(
    ctx: &egui::Context,
    raw_mat: &str,
    pack: Option<&PackFile>,
    linked: Option<&LinkedAssetContext>,
) -> MaterialVisual {
    let clean = raw_mat.trim().replace('\\', "/").trim_start_matches('/').to_string();
    let vmt_path = if clean.to_ascii_lowercase().starts_with("materials/") {
        if clean.to_ascii_lowercase().ends_with(".vmt") {
            clean
        } else {
            format!("{clean}.vmt")
        }
    } else if clean.to_ascii_lowercase().ends_with(".vmt") {
        format!("materials/{clean}")
    } else {
        format!("materials/{clean}.vmt")
    };

    let read_asset = |path: &str| -> Option<Vec<u8>> {
        if let Some(l) = linked {
            if let Some((b, _)) = l.read_asset(path, pack, None) {
                return Some(b);
            }
        } else if let Some(p) = pack {
            if let Ok(b) = p.read_entry(path) {
                return Some(b);
            }
        }
        None
    };

    let Some(vmt_bytes) = read_asset(&vmt_path) else {
        return MaterialVisual {
            texture: None,
            thumb: None,
            vmt_path,
            additive: false,
        };
    };

    let kv_text = String::from_utf8_lossy(&vmt_bytes);
    let kv = KV1::parse(&kv_text);
    let shader_node = kv.children.first();
    let base_tex = shader_node
        .and_then(|n| n.get("$basetexture").or_else(|| n.get("$basetexture2")))
        .map(|n| n.value.trim().to_string())
        .unwrap_or_default();
    let additive = shader_node
        .and_then(|n| n.get("$additive"))
        .map(|n| n.value.trim() == "1")
        .unwrap_or(false);

    if base_tex.is_empty() {
        return MaterialVisual {
            texture: None,
            thumb: None,
            vmt_path,
            additive,
        };
    }
    let tex_rel = base_tex.replace('\\', "/");
    let tex_clean = tex_rel.trim_start_matches('/');
    let vtf_path = if tex_clean.to_ascii_lowercase().starts_with("materials/") {
        if tex_clean.to_ascii_lowercase().ends_with(".vtf") {
            tex_clean.to_string()
        } else {
            format!("{tex_clean}.vtf")
        }
    } else if tex_clean.to_ascii_lowercase().ends_with(".vtf") {
        format!("materials/{tex_clean}")
    } else {
        format!("materials/{tex_clean}.vtf")
    };

    let Some(vtf_bytes) = read_asset(&vtf_path) else {
        return MaterialVisual {
            texture: None,
            thumb: None,
            vmt_path,
            additive,
        };
    };
    let Ok(vtf) = Vtf::parse(&vtf_bytes) else {
        return MaterialVisual {
            texture: None,
            thumb: None,
            vmt_path,
            additive,
        };
    };
    let (w, h, _) = vtf.mip_dimensions(0);
    let Ok(rgba) = vtf.get_image_rgba8888(0, 0, 0, 0) else {
        return MaterialVisual {
            texture: None,
            thumb: None,
            vmt_path,
            additive,
        };
    };
    let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture(format!("pcf_vtf_{vtf_path}"), ci, TextureOptions::LINEAR);
    MaterialVisual {
        texture: Some(tex.clone()),
        thumb: Some(tex),
        vmt_path,
        additive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcf_preview_create_simulate_undo_and_serialize_roundtrip() {
        let mut pcf = PcfPreview::new();
        assert!(pcf.doc.is_none());

        let seed_doc = DmxRawDocument {
            encoding: "binary".into(),
            encoding_version: 4,
            format_type: "pcf".into(),
            format_version: 2,
            elements: vec![DmxRawElem {
                type_name: "DmElement".into(),
                name: "root".into(),
                uuid: [1u8; 16],
                attributes: vec![DmxRawAttr {
                    name: "particleSystemDefinitions".into(),
                    value: DmxVal::Array(1, Vec::new()),
                }],
            }],
        };
        let seed_bytes = seed_doc.serialize_pcf(4, 2).expect("seed pcf");
        pcf.load("particles/test.pcf", &seed_bytes, false, None, None, None);

        pcf.create_new_effect();
        assert_eq!(pcf.system_indices.len(), 1);
        assert!(pcf.selected_def.is_some());

        pcf.playing = true;
        for _ in 0..8 {
            pcf.step_simulation(0.03);
        }
        assert!(!pcf.particles.is_empty(), "emitter should spawn particles");

        let src_idx = pcf.selected_def.unwrap();
        pcf.duplicate_effect(src_idx);
        assert_eq!(pcf.system_indices.len(), 2);

        pcf.undo();
        assert_eq!(pcf.system_indices.len(), 1);
        pcf.redo();
        assert_eq!(pcf.system_indices.len(), 2);

        let bytes = pcf.doc.as_ref().unwrap().serialize_pcf(4, 2).expect("serialize pcf");
        let reparsed = DmxRawDocument::parse(&bytes).expect("reparse pcf");
        assert!(reparsed.elements.len() >= 3);
    }
}
