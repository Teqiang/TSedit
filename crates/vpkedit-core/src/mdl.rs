use crate::{Result, VpkError};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

#[derive(Debug, Clone, Copy)]
pub struct MdlVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Debug, Clone)]
pub struct MdlSubMesh {
    pub material_index: i32,
    pub indices: Vec<u32>,
    pub bodypart_idx: usize,
    pub submodel_idx: usize,
}

#[derive(Debug, Clone)]
pub struct MdlBodyPartMeta {
    pub name: String,
    pub model_names: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MdlJiggleBone {
    pub flags: i32,
    pub length: f32,
    pub tip_mass: f32,
    pub yaw_stiffness: f32,
    pub yaw_damping: f32,
    pub pitch_stiffness: f32,
    pub pitch_damping: f32,
    pub along_stiffness: f32,
    pub along_damping: f32,
    pub angle_limit_rad: f32,
    pub min_yaw_rad: f32,
    pub max_yaw_rad: f32,
    pub yaw_friction: f32,
    pub yaw_bounce: f32,
    pub min_pitch_rad: f32,
    pub max_pitch_rad: f32,
    pub pitch_friction: f32,
    pub pitch_bounce: f32,
    pub base_mass: f32,
    pub base_stiffness: f32,
    pub base_damping: f32,
    pub base_min_left: f32,
    pub base_max_left: f32,
    pub base_left_friction: f32,
    pub base_min_up: f32,
    pub base_max_up: f32,
    pub base_up_friction: f32,
    pub base_min_forward: f32,
    pub base_max_forward: f32,
    pub base_forward_friction: f32,
    pub boing_impact_speed: f32,
    pub boing_impact_angle: f32,
    pub boing_damping_rate: f32,
    pub boing_frequency: f32,
    pub boing_amplitude: f32,
}

impl MdlJiggleBone {
    pub const FLAG_IS_FLEXIBLE: i32 = 0x01;
    pub const FLAG_IS_RIGID: i32 = 0x02;
    pub const FLAG_HAS_YAW_CONSTRAINT: i32 = 0x04;
    pub const FLAG_HAS_PITCH_CONSTRAINT: i32 = 0x08;
    pub const FLAG_HAS_ANGLE_CONSTRAINT: i32 = 0x10;
    pub const FLAG_HAS_LENGTH_CONSTRAINT: i32 = 0x20;
    pub const FLAG_HAS_BASE_SPRING: i32 = 0x40;
    pub const FLAG_IS_BOING: i32 = 0x80;

    pub fn is_flexible(&self) -> bool {
        (self.flags & Self::FLAG_IS_FLEXIBLE) != 0
    }
    pub fn is_rigid(&self) -> bool {
        (self.flags & Self::FLAG_IS_RIGID) != 0
    }
    pub fn has_base_spring(&self) -> bool {
        (self.flags & Self::FLAG_HAS_BASE_SPRING) != 0
    }
    pub fn is_boing(&self) -> bool {
        (self.flags & Self::FLAG_IS_BOING) != 0
    }
}

#[derive(Debug, Clone)]
pub struct MdlQuatInterpTrigger {
    pub inv_tolerance: f32,
    pub trigger_quat: [f32; 4],
    pub pos_src: [f32; 3],
    pub quat: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct MdlQuatInterpBone {
    pub control_bone: i32,
    pub triggers: Vec<MdlQuatInterpTrigger>,
}

#[derive(Debug, Clone)]
pub struct MdlAimAtBone {
    pub parent: i32,
    pub aim_index: i32,
    pub is_attachment: bool,
    pub aim_vector_src: [f32; 3],
    pub up_vector_src: [f32; 3],
    pub base_pos_src: [f32; 3],
}

#[derive(Debug, Clone)]
pub enum MdlBoneProc {
    QuatInterp(MdlQuatInterpBone),
    AimAt(MdlAimAtBone),
}

#[derive(Debug, Clone, Default)]
pub struct MdlBone {
    pub name: String,
    pub parent: i32,
    pub pose_to_bone: [[f32; 4]; 3],
    pub bind_pos_yup: [f32; 3],
    pub jiggle: Option<MdlJiggleBone>,
    pub proc_bone: Option<MdlBoneProc>,
}

#[derive(Debug, Clone, Default)]
pub struct MdlHitbox {
    pub name: String,
    pub bone: i32,
    pub group: i32,
    pub bbmin_src: [f32; 3],
    pub bbmax_src: [f32; 3],
    pub ang_offset_rad: [f32; 3],
    pub capsule_radius: f32,
}

#[derive(Debug, Clone, Default)]
pub struct MdlHitboxSet {
    pub name: String,
    pub hitboxes: Vec<MdlHitbox>,
}

#[derive(Debug, Clone, Default)]
pub struct MdlAttachment {
    pub name: String,
    pub flags: u32,
    pub bone: i32,
    pub local_src: [[f32; 4]; 3],
}

#[derive(Debug, Clone, Default)]
pub struct MdlPoseParam {
    pub name: String,
    pub flags: i32,
    pub start: f32,
    pub end: f32,
    pub loop_range: f32,
}

#[derive(Debug, Clone, Default)]
pub struct MdlBodyGroupPreset {
    pub name: String,
    pub value: i32,
    pub mask: i32,
}

impl MdlBodyGroupPreset {
    /// Decodes a mixed-radix `$modelgrouppreset` into concrete per-bodypart submodel indices.
    pub fn decode_submodels(&self, bodyparts: &[MdlBodyPartMeta], current: &[usize]) -> Vec<usize> {
        let mut out = if current.len() == bodyparts.len() {
            current.to_vec()
        } else {
            vec![0usize; bodyparts.len()]
        };
        let mut base = 1i32;
        for (i, bp) in bodyparts.iter().enumerate() {
            let count = (bp.model_names.len() as i32).max(1);
            if base <= 0 {
                break;
            }
            let mask_digit = (self.mask / base) % count;
            if mask_digit != 0 {
                let val_digit = (self.value / base) % count;
                out[i] = val_digit.clamp(0, count - 1) as usize;
            }
            base = base.saturating_mul(count);
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
pub struct MdlBoneFlexControl {
    pub bone_component: i32,
    pub flex_controller: usize,
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Default)]
pub struct MdlBoneFlexDriver {
    pub bone_index: i32,
    pub controls: Vec<MdlBoneFlexControl>,
}

#[derive(Debug, Clone, Default)]
pub struct MdlExtendedInfo {
    pub flags: i32,
    pub eye_pos_src: [f32; 3],
    pub illum_pos_src: [f32; 3],
    pub max_eye_deflection_cos: f32,
    pub hitbox_sets: Vec<MdlHitboxSet>,
    pub attachments: Vec<MdlAttachment>,
    pub pose_params: Vec<MdlPoseParam>,
    pub bodygroup_presets: Vec<MdlBodyGroupPreset>,
    pub bone_flex_drivers: Vec<MdlBoneFlexDriver>,
    pub vertex_cavity: Vec<f32>,
    pub mesh_stats: crate::cpp_bridge::NativeMeshStats,
}

#[derive(Debug, Clone, Default)]
pub struct MdlPhySolid {
    pub index: i32,
    pub name: String,
    pub parent: String,
    pub mass: f32,
    pub surfaceprop: String,
}

#[derive(Debug, Clone, Default)]
pub struct MdlPhyRagdollConstraint {
    pub parent: i32,
    pub child: i32,
    pub xmin: f32,
    pub xmax: f32,
    pub ymin: f32,
    pub ymax: f32,
    pub zmin: f32,
    pub zmax: f32,
}

#[derive(Debug, Clone, Default)]
pub struct MdlPhyHull {
    pub bone: i32,
    pub verts_src: Vec<[f32; 3]>,
    pub tris: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct MdlPhyData {
    pub hulls: Vec<MdlPhyHull>,
    pub solids: Vec<MdlPhySolid>,
    pub constraints: Vec<MdlPhyRagdollConstraint>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MdlVertexWeight {
    pub bones: [u8; 3],
    pub weights: [f32; 3],
    pub num_bones: u8,
}

#[derive(Debug, Clone)]
pub struct MdlEyeball {
    pub name: String,
    pub bone: i32,
    pub org_src: [f32; 3],
    pub z_offset: f32,
    pub radius: f32,
    pub up_src: [f32; 3],
    pub forward_src: [f32; 3],
    pub texture: i32,
    pub iris_scale: f32,
}

#[derive(Debug, Clone)]
pub struct MdlFlexController {
    pub name: String,
    pub group: String,
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum MdlFlexOp {
    Const(f32),
    Fetch1(usize),
    Fetch2(usize),
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Exp,
    Max,
    Min,
    TwoWay0(usize),
    TwoWay1(usize),
    NWay(usize),
    Combo(usize),
    Dominate(usize),
    DmeLowerEyelid(usize),
    DmeUpperEyelid(usize),
}

#[derive(Debug, Clone)]
pub struct MdlFlexRule {
    pub flex_desc: usize,
    pub ops: Vec<MdlFlexOp>,
}

#[derive(Debug, Clone, Copy)]
pub struct MdlFlexVertDelta {
    pub vert_idx: u32,
    pub delta_src: [f32; 3],
    pub ndelta_src: [f32; 3],
    pub side: u8,
}

#[derive(Debug, Clone)]
pub struct MdlFlexMorph {
    pub flex_desc: usize,
    pub target0: f32,
    pub target1: f32,
    pub target2: f32,
    pub target3: f32,
    pub deltas: Vec<MdlFlexVertDelta>,
}

#[derive(Debug, Clone, Default)]
pub struct BakedModel {
    pub name: String,
    pub vertices: Vec<MdlVertex>,
    pub vertex_weights: Vec<MdlVertexWeight>,
    pub bones: Vec<MdlBone>,
    pub meshes: Vec<MdlSubMesh>,
    pub material_names: Vec<String>,
    pub material_dirs: Vec<String>,
    pub skins: Vec<Vec<i16>>,
    pub hull_min: [f32; 3],
    pub hull_max: [f32; 3],
    pub lod_count: usize,
    pub vtx_version: i32,
    pub mdl_version: i32,
    pub include_models: Vec<String>,
    pub eyeballs: Vec<MdlEyeball>,
    pub flex_descs: Vec<String>,
    pub flex_controllers: Vec<MdlFlexController>,
    pub flex_rules: Vec<MdlFlexRule>,
    pub flex_morphs: Vec<MdlFlexMorph>,
    pub bodyparts: Vec<MdlBodyPartMeta>,
    /// Embedded RGBA textures (used by single-file GoldSrc v10 `.mdl` assets).
    pub embedded_textures: Vec<(String, u32, u32, Vec<u8>)>,
    pub ext: MdlExtendedInfo,
}

impl BakedModel {
    pub fn has_faceposer(&self) -> bool {
        !self.flex_controllers.is_empty() && !self.flex_morphs.is_empty()
    }

    /// Generates a Source `.qc` summary describing this model's headers,
    /// bodygroups, material paths, skins, jigglebones, eyeballs, and faceposer flexes.
    pub fn generate_qc_summary(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "// Generated by TSedit Studio Inspector (.QC format)");
        let _ = writeln!(out, "$modelname \"{}\"", self.name);
        if self.mdl_version <= 10 {
            let _ = writeln!(out, "// GoldSrc Engine studio model (version {})", self.mdl_version);
        }
        for d in &self.material_dirs {
            let clean = d.replace('\\', "/");
            let _ = writeln!(out, "$cdmaterials \"{}\"", clean);
        }
        if !self.bodyparts.is_empty() {
            let _ = writeln!(out);
            for bp in &self.bodyparts {
                let _ = writeln!(out, "$bodygroup \"{}\"\n{{", bp.name);
                for mname in &bp.model_names {
                    if mname.eq_ignore_ascii_case("blank") || mname.is_empty() {
                        let _ = writeln!(out, "\tblank");
                    } else {
                        let _ = writeln!(out, "\tstudio \"{}\"", mname);
                    }
                }
                let _ = writeln!(out, "}}");
            }
        }
        if self.skins.len() > 1 && !self.material_names.is_empty() {
            let _ = writeln!(out, "\n$texturegroup \"skinfamilies\"\n{{");
            for family in &self.skins {
                let names: Vec<String> = family
                    .iter()
                    .map(|&idx| {
                        let s = self
                            .material_names
                            .get(idx.max(0) as usize)
                            .map(|n| n.as_str())
                            .unwrap_or("unknown");
                        format!("\"{s}\"")
                    })
                    .collect();
                let _ = writeln!(out, "\t{{ {} }}", names.join(" "));
            }
            let _ = writeln!(out, "}}");
        }
        for bone in &self.bones {
            if let Some(ref j) = bone.jiggle {
                let _ = writeln!(
                    out,
                    "\n$jigglebone \"{}\" {{\n\tis_flexible {{\n\t\tlength {:.2}\n\t\ttip_mass {:.2}\n\t\tpitch_stiffness {:.1}\n\t\tpitch_damping {:.1}\n\t\tyaw_stiffness {:.1}\n\t\tyaw_damping {:.1}\n\t\tangle_constraint {:.1}\n\t}}\n}}",
                    bone.name,
                    j.length,
                    j.tip_mass,
                    j.pitch_stiffness,
                    j.pitch_damping,
                    j.yaw_stiffness,
                    j.yaw_damping,
                    j.angle_limit_rad.to_degrees()
                );
            }
        }
        for inc in &self.include_models {
            let _ = writeln!(out, "$includemodel \"{}\"", inc);
        }
        if !self.eyeballs.is_empty() {
            let _ = writeln!(out, "\n// Eyeballs: {}", self.eyeballs.len());
        }
        if !self.flex_controllers.is_empty() {
            let names: Vec<&str> = self
                .flex_controllers
                .iter()
                .take(12)
                .map(|c| c.name.as_str())
                .collect();
            let _ = writeln!(
                out,
                "// FlexControllers ({}): {}{}",
                self.flex_controllers.len(),
                names.join(", "),
                if self.flex_controllers.len() > 12 { ", ..." } else { "" }
            );
        }
        out
    }

    /// Evaluates Source `RunFlexRulesOld` stack machine for all `flex_descs` given
    /// `controller_values` (normalized to each controller's `[min, max]` range).
    pub fn evaluate_flex_weights(&self, controller_values: &[f32]) -> Vec<f32> {
        let mut weights = vec![0.0f32; self.flex_descs.len()];
        if self.flex_descs.is_empty() {
            return weights;
        }
        let ctrl_val = |idx: usize| -> f32 {
            let v = controller_values.get(idx).copied().unwrap_or(0.0);
            if let Some(fc) = self.flex_controllers.get(idx) {
                v.clamp(fc.min, fc.max)
            } else {
                v
            }
        };
        let mut has_rule = vec![false; self.flex_descs.len()];
        let mut stack = [0.0f32; 64];

        for rule in &self.flex_rules {
            if rule.flex_desc >= weights.len() {
                continue;
            }
            has_rule[rule.flex_desc] = true;
            let mut sp = 0usize;
            for &op in &rule.ops {
                match op {
                    MdlFlexOp::Const(v) => {
                        if sp < stack.len() {
                            stack[sp] = v;
                            sp += 1;
                        }
                    }
                    MdlFlexOp::Fetch1(ci) => {
                        if sp < stack.len() {
                            stack[sp] = ctrl_val(ci);
                            sp += 1;
                        }
                    }
                    MdlFlexOp::Fetch2(fi) => {
                        if sp < stack.len() {
                            stack[sp] = weights.get(fi).copied().unwrap_or(0.0);
                            sp += 1;
                        }
                    }
                    MdlFlexOp::Add => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] += stack[sp];
                        }
                    }
                    MdlFlexOp::Sub => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] -= stack[sp];
                        }
                    }
                    MdlFlexOp::Mul => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] *= stack[sp];
                        }
                    }
                    MdlFlexOp::Div => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] = if stack[sp].abs() > 1e-6 {
                                stack[sp - 1] / stack[sp]
                            } else {
                                0.0
                            };
                        }
                    }
                    MdlFlexOp::Neg => {
                        if sp >= 1 {
                            stack[sp - 1] = -stack[sp - 1];
                        }
                    }
                    MdlFlexOp::Exp => {}
                    MdlFlexOp::Max => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] = stack[sp - 1].max(stack[sp]);
                        }
                    }
                    MdlFlexOp::Min => {
                        if sp >= 2 {
                            sp -= 1;
                            stack[sp - 1] = stack[sp - 1].min(stack[sp]);
                        }
                    }
                    MdlFlexOp::TwoWay0(ci) => {
                        if sp < stack.len() {
                            let c = ctrl_val(ci);
                            let mut r = ((-c).clamp(-1.0, 1.0) + 0.0).clamp(0.0, 1.0);
                            if c > 0.0 {
                                r = 0.0;
                            }
                            stack[sp] = r;
                            sp += 1;
                        }
                    }
                    MdlFlexOp::TwoWay1(ci) => {
                        if sp < stack.len() {
                            let c = ctrl_val(ci);
                            stack[sp] = c.clamp(0.0, 1.0);
                            sp += 1;
                        }
                    }
                    MdlFlexOp::NWay(ci) => {
                        if sp >= 5 {
                            let filter_w = stack[sp - 1];
                            let y = stack[sp - 2];
                            let w = stack[sp - 3];
                            let z = stack[sp - 4];
                            let x = stack[sp - 5];
                            sp -= 5;
                            let v = ctrl_val(ci);
                            let fv = ctrl_val(filter_w as usize);
                            let range = if v <= x || v >= w {
                                0.0
                            } else if v < y && (y - x).abs() > 1e-6 {
                                (v - x) / (y - x)
                            } else if v <= z {
                                1.0
                            } else if (w - z).abs() > 1e-6 {
                                (w - v) / (w - z)
                            } else {
                                1.0
                            };
                            stack[sp] = range * fv;
                            sp += 1;
                        }
                    }
                    MdlFlexOp::Combo(count) => {
                        if count > 0 && sp >= count {
                            let mut prod = 1.0f32;
                            for _ in 0..count {
                                sp -= 1;
                                prod *= stack[sp];
                            }
                            stack[sp] = prod;
                            sp += 1;
                        } else if sp < stack.len() {
                            stack[sp] = 0.0;
                            sp += 1;
                        }
                    }
                    MdlFlexOp::Dominate(count) => {
                        if count > 0 && sp >= count + 1 {
                            let mut prod = 1.0f32;
                            for _ in 0..count {
                                sp -= 1;
                                prod *= stack[sp];
                            }
                            stack[sp - 1] *= (1.0 - prod).max(0.0);
                        }
                    }
                    MdlFlexOp::DmeLowerEyelid(ci) => {
                        if sp >= 3 {
                            let target = ctrl_val(ci);
                            let closer = ctrl_val(stack[sp - 1] as usize);
                            let min = stack[sp - 2];
                            let max = stack[sp - 3];
                            sp -= 3;
                            let mut l = ((target - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
                            l = (l * (1.0 - closer)).clamp(0.0, 1.0);
                            stack[sp] = l;
                            sp += 1;
                        }
                    }
                    MdlFlexOp::DmeUpperEyelid(ci) => {
                        if sp >= 3 {
                            let target = ctrl_val(ci);
                            let closer = ctrl_val(stack[sp - 1] as usize);
                            let min = stack[sp - 2];
                            let max = stack[sp - 3];
                            sp -= 3;
                            let mut u = ((max - target) / (max - min).max(1e-5)).clamp(0.0, 1.0);
                            u = (u * (1.0 - closer)).clamp(0.0, 1.0);
                            stack[sp] = u;
                            sp += 1;
                        }
                    }
                }
            }
            if sp > 0 {
                weights[rule.flex_desc] = stack[sp - 1];
            }
        }

        // For direct controllers / HL2 unruled eyelid descs (e.g. `upper_right`, `lower_right`):
        // match same-named controllers or derive neutral eyelid resting crossover from targets.
        let find_ctrl = |needle: &str| -> f32 {
            self.flex_controllers
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(needle))
                .map(&ctrl_val)
                .unwrap_or(0.0)
        };
        let blink = find_ctrl("blink").max(find_ctrl("half_closed") * 0.55);
        for (fi, name) in self.flex_descs.iter().enumerate() {
            if has_rule[fi] {
                continue;
            }
            if let Some(ci) = self
                .flex_controllers
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(name))
            {
                weights[fi] = ctrl_val(ci);
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if lower == "upper_right" || lower == "upper_left" {
                let side = if lower.ends_with("right") { "right" } else { "left" };
                let raiser = find_ctrl(&format!("{side}_lid_raiser"));
                let closer = find_ctrl(&format!("{side}_lid_closer")).max(blink);
                let droop = find_ctrl(&format!("{side}_lid_droop"));
                let neutral = self
                    .flex_morphs
                    .iter()
                    .find(|m| m.flex_desc == fi && m.target0 < -0.5)
                    .map(|m| m.target3)
                    .unwrap_or(0.16);
                weights[fi] = neutral + (raiser * 0.45) - (closer * 1.15) - (droop * 0.45);
            } else if lower == "lower_right" || lower == "lower_left" {
                let side = if lower.ends_with("right") { "right" } else { "left" };
                let tight = find_ctrl(&format!("{side}_lid_tightener"));
                let closer = find_ctrl(&format!("{side}_lid_closer")).max(blink);
                let neutral = self
                    .flex_morphs
                    .iter()
                    .find(|m| m.flex_desc == fi && m.target0 < -0.5)
                    .map(|m| m.target3)
                    .unwrap_or(-0.18);
                weights[fi] = neutral + (tight * 0.40) + (closer * 0.55);
            }
        }
        weights
    }

    /// Accumulates per-vertex `(delta_src, ndelta_src)` offsets from active flex morphs.
    pub fn compute_flex_deltas_src(&self, controller_values: &[f32]) -> Vec<([f32; 3], [f32; 3])> {
        let mut accum = vec![([0.0f32; 3], [0.0f32; 3]); self.vertices.len()];
        if self.flex_morphs.is_empty() || controller_values.is_empty() {
            return accum;
        }
        let weights = self.evaluate_flex_weights(controller_values);
        for morph in &self.flex_morphs {
            let Some(&w) = weights.get(morph.flex_desc) else {
                continue;
            };
            let ramp = if w <= morph.target0 || w >= morph.target3 {
                0.0
            } else if w < morph.target1 && (morph.target1 - morph.target0).abs() > 1e-6 {
                (w - morph.target0) / (morph.target1 - morph.target0)
            } else if w <= morph.target2 {
                1.0
            } else if (morph.target3 - morph.target2).abs() > 1e-6 {
                (morph.target3 - w) / (morph.target3 - morph.target2)
            } else {
                1.0
            };
            if ramp.abs() <= 1e-5 {
                continue;
            }
            for d in &morph.deltas {
                let vi = d.vert_idx as usize;
                if let Some((dp, dn)) = accum.get_mut(vi) {
                    dp[0] += d.delta_src[0] * ramp;
                    dp[1] += d.delta_src[1] * ramp;
                    dp[2] += d.delta_src[2] * ramp;
                    dn[0] += d.ndelta_src[0] * ramp;
                    dn[1] += d.ndelta_src[1] * ramp;
                    dn[2] += d.ndelta_src[2] * ramp;
                }
            }
        }
        accum
    }

    /// Applies per-bone local Euler rotations (in degrees: [pitch_x, yaw_y, roll_z]) via
    /// hierarchical forward kinematics + linear blend skinning.
    /// Returns `(posed_vertices_yup, posed_bone_positions_yup)`.
    pub fn pose_vertices(&self, bone_rot_deg: &[[f32; 3]]) -> (Vec<MdlVertex>, Vec<[f32; 3]>) {
        let (verts, bones, _) = self.pose_vertices_full(bone_rot_deg, None, [0.0; 3]);
        (verts, bones)
    }

    /// Full skeletal posing supporting local bone Euler rotations, optional per-bone Y-up
    /// world rotation deltas (`world_rot_yup`), and a model translation offset (`offset_yup`).
    /// Returns `(posed_vertices_yup, posed_bone_positions_yup, posed_bone_axes_yup)`.
    fn skin_from_world_posed_flex(
        &self,
        world_posed: &[[[f32; 4]; 3]],
        offset_yup: [f32; 3],
        flex_deltas_src: Option<&[([f32; 3], [f32; 3])]>,
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        let n = self.bones.len();
        let bone_positions_yup: Vec<[f32; 3]> = world_posed
            .iter()
            .map(|m| {
                [
                    m[0][3] + offset_yup[0],
                    m[2][3] + offset_yup[1],
                    -m[1][3] + offset_yup[2],
                ]
            })
            .collect();
        let bone_axes_yup: Vec<[[f32; 3]; 3]> = world_posed
            .iter()
            .map(|m| {
                [
                    [m[0][0], m[2][0], -m[1][0]],
                    [m[0][1], m[2][1], -m[1][1]],
                    [m[0][2], m[2][2], -m[1][2]],
                ]
            })
            .collect();
        let skin_mats: Vec<[[f32; 4]; 3]> = (0..n)
            .map(|i| mul_3x4(world_posed[i], self.bones[i].pose_to_bone))
            .collect();

        let vc = self.vertices.len();
        let mut bind_pos = Vec::with_capacity(vc);
        let mut bind_norm = Vec::with_capacity(vc);
        let mut vw_bones = Vec::with_capacity(vc);
        let mut vw_weights = Vec::with_capacity(vc);
        let mut vw_counts = Vec::with_capacity(vc);
        for (vi, v) in self.vertices.iter().enumerate() {
            bind_pos.push(v.pos);
            bind_norm.push(v.normal);
            let vw = self.vertex_weights.get(vi).copied().unwrap_or_default();
            vw_bones.push([vw.bones[0] as i32, vw.bones[1] as i32, vw.bones[2] as i32]);
            vw_weights.push(vw.weights);
            vw_counts.push(vw.num_bones);
        }
        let (out_pos, out_norm) = crate::cpp_bridge::skin_from_world_posed_flex(
            &bind_pos,
            &bind_norm,
            &vw_bones,
            &vw_weights,
            &vw_counts,
            &skin_mats,
            offset_yup,
            flex_deltas_src,
        );
        let out: Vec<MdlVertex> = self
            .vertices
            .iter()
            .enumerate()
            .map(|(vi, v)| MdlVertex {
                pos: out_pos[vi],
                normal: out_norm[vi],
                uv: v.uv,
            })
            .collect();

        (out, bone_positions_yup, bone_axes_yup)
    }

    pub fn pose_vertices_full(
        &self,
        bone_rot_deg: &[[f32; 3]],
        world_rot_yup: Option<&[[[f32; 3]; 3]]>,
        offset_yup: [f32; 3],
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        self.pose_vertices_full_flex(bone_rot_deg, world_rot_yup, offset_yup, None)
    }

    pub fn pose_vertices_full_flex(
        &self,
        bone_rot_deg: &[[f32; 3]],
        world_rot_yup: Option<&[[[f32; 3]; 3]]>,
        offset_yup: [f32; 3],
        flex_deltas_src: Option<&[([f32; 3], [f32; 3])]>,
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        if self.bones.is_empty() {
            if offset_yup == [0.0, 0.0, 0.0] && flex_deltas_src.is_none() {
                return (self.vertices.clone(), Vec::new(), Vec::new());
            }
            let shifted = self
                .vertices
                .iter()
                .enumerate()
                .map(|(vi, v)| {
                    let (dp, _) = flex_deltas_src
                        .and_then(|s| s.get(vi).copied())
                        .unwrap_or(([0.0; 3], [0.0; 3]));
                    MdlVertex {
                        pos: [
                            v.pos[0] + dp[0] + offset_yup[0],
                            v.pos[1] + dp[2] + offset_yup[1],
                            v.pos[2] - dp[1] + offset_yup[2],
                        ],
                        normal: v.normal,
                        uv: v.uv,
                    }
                })
                .collect();
            return (shifted, Vec::new(), Vec::new());
        }
        let n = self.bones.len();
        let bind_world: Vec<[[f32; 4]; 3]> = self
            .bones
            .iter()
            .map(|b| invert_3x4(b.pose_to_bone))
            .collect();
        let mut world_posed = vec![identity_3x4(); n];
        let mut computed = vec![false; n];

        let apply_world_delta = |mut m: [[f32; 4]; 3], idx: usize| -> [[f32; 4]; 3] {
            if let Some(wr) = world_rot_yup.and_then(|s| s.get(idx)) {
                let r_src = yup_mat3_to_src(*wr);
                m = mul_left_rot3_3x4(r_src, m);
            }
            m
        };

        for _ in 0..n {
            let mut progress = false;
            for i in 0..n {
                if computed[i] {
                    continue;
                }
                let p = self.bones[i].parent;
                let rot_m = euler_deg_to_3x4(bone_rot_deg.get(i).copied().unwrap_or([0.0; 3]));
                if p < 0 || (p as usize) >= n || (p as usize) == i {
                    world_posed[i] = apply_world_delta(mul_3x4(bind_world[i], rot_m), i);
                    computed[i] = true;
                    progress = true;
                } else if computed[p as usize] {
                    let pi = p as usize;
                    let local_bind = mul_3x4(self.bones[pi].pose_to_bone, bind_world[i]);
                    world_posed[i] =
                        apply_world_delta(mul_3x4(world_posed[pi], mul_3x4(local_bind, rot_m)), i);
                    computed[i] = true;
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        for i in 0..n {
            if !computed[i] {
                let rot_m = euler_deg_to_3x4(bone_rot_deg.get(i).copied().unwrap_or([0.0; 3]));
                world_posed[i] = apply_world_delta(mul_3x4(bind_world[i], rot_m), i);
            }
        }

        self.apply_procedural_bones(&mut world_posed);
        self.skin_from_world_posed_flex(&world_posed, offset_yup, flex_deltas_src)
    }

    /// Evaluates Source procedural helper bones (`STUDIO_PROC_QUATINTERP` and `STUDIO_PROC_AIMAT*`)
    /// so corrective twist/shoulder/skirt/piston helpers follow animated & manual bone poses cleanly.
    pub fn apply_procedural_bones(&self, world_posed: &mut [[[f32; 4]; 3]]) {
        let n = self.bones.len().min(world_posed.len());
        if n == 0 || self.bones.iter().all(|b| b.proc_bone.is_none()) {
            return;
        }
        let rot_to_quat = |m: &[[f32; 4]; 3]| -> [f32; 4] {
            let tr = m[0][0] + m[1][1] + m[2][2];
            if tr > 0.0 {
                let s = (tr + 1.0).sqrt() * 2.0;
                [
                    (m[2][1] - m[1][2]) / s,
                    (m[0][2] - m[2][0]) / s,
                    (m[1][0] - m[0][1]) / s,
                    0.25 * s,
                ]
            } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
                let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
                [
                    0.25 * s,
                    (m[0][1] + m[1][0]) / s,
                    (m[0][2] + m[2][0]) / s,
                    (m[2][1] - m[1][2]) / s,
                ]
            } else if m[1][1] > m[2][2] {
                let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
                [
                    (m[0][1] + m[1][0]) / s,
                    0.25 * s,
                    (m[1][2] + m[2][1]) / s,
                    (m[0][2] - m[2][0]) / s,
                ]
            } else {
                let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
                [
                    (m[0][2] + m[2][0]) / s,
                    (m[1][2] + m[2][1]) / s,
                    0.25 * s,
                    (m[1][0] - m[0][1]) / s,
                ]
            }
        };
        let norm3 = |v: [f32; 3]| -> [f32; 3] {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if l > 1e-6 { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0, 0.0, 1.0] }
        };
        let cross = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let slerp = |a: [f32; 4], mut b: [f32; 4], t: f32| -> [f32; 4] {
            let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
            if d < 0.0 {
                b = [-b[0], -b[1], -b[2], -b[3]];
                d = -d;
            }
            if d > 0.9995 {
                let q = [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                    a[3] + (b[3] - a[3]) * t,
                ];
                return norm_quat(q);
            }
            let th0 = d.clamp(-1.0, 1.0).acos();
            let th = th0 * t;
            let s0 = (th0 - th).sin() / th0.sin().max(1e-6);
            let s1 = th.sin() / th0.sin().max(1e-6);
            norm_quat([
                a[0] * s0 + b[0] * s1,
                a[1] * s0 + b[1] * s1,
                a[2] * s0 + b[2] * s1,
                a[3] * s0 + b[3] * s1,
            ])
        };

        for bi in 0..n {
            let Some(ref proc_kind) = self.bones[bi].proc_bone else { continue };
            let p = self.bones[bi].parent;
            let parent_m = if p >= 0 && (p as usize) < n {
                world_posed[p as usize]
            } else {
                identity_3x4()
            };
            match proc_kind {
                MdlBoneProc::QuatInterp(qi) => {
                    let cb = qi.control_bone;
                    if cb < 0 || (cb as usize) >= n || qi.triggers.is_empty() {
                        continue;
                    }
                    let cbi = cb as usize;
                    let cp = self.bones[cbi].parent;
                    let ctrl_local = if cp >= 0 && (cp as usize) < n {
                        mul_3x4(invert_3x4(world_posed[cp as usize]), world_posed[cbi])
                    } else {
                        world_posed[cbi]
                    };
                    let ctrl_q = norm_quat(rot_to_quat(&ctrl_local));
                    let mut sum_w = 0.0f32;
                    let mut acc_pos = [0.0f32; 3];
                    let mut acc_q = [0.0f32, 0.0, 0.0, 0.0];
                    for tr in &qi.triggers {
                        let dot = (ctrl_q[0] * tr.trigger_quat[0]
                            + ctrl_q[1] * tr.trigger_quat[1]
                            + ctrl_q[2] * tr.trigger_quat[2]
                            + ctrl_q[3] * tr.trigger_quat[3])
                            .abs()
                            .clamp(0.0, 1.0);
                        let ang = 2.0 * dot.acos();
                        let w = (1.0 - ang * tr.inv_tolerance.max(0.001)).max(0.0);
                        if w > 0.0 {
                            sum_w += w;
                            acc_pos[0] += tr.pos_src[0] * w;
                            acc_pos[1] += tr.pos_src[1] * w;
                            acc_pos[2] += tr.pos_src[2] * w;
                            let qsign = if (acc_q[0] * tr.quat[0]
                                + acc_q[1] * tr.quat[1]
                                + acc_q[2] * tr.quat[2]
                                + acc_q[3] * tr.quat[3])
                                < 0.0
                            {
                                -1.0
                            } else {
                                1.0
                            };
                            acc_q[0] += tr.quat[0] * w * qsign;
                            acc_q[1] += tr.quat[1] * w * qsign;
                            acc_q[2] += tr.quat[2] * w * qsign;
                            acc_q[3] += tr.quat[3] * w * qsign;
                        }
                    }
                    if sum_w > 1e-4 {
                        let inv_w = if sum_w > 1.0 { 1.0 / sum_w } else { 1.0 };
                        let local_bind = mul_3x4(
                            if p >= 0 && (p as usize) < n {
                                self.bones[p as usize].pose_to_bone
                            } else {
                                identity_3x4()
                            },
                            invert_3x4(self.bones[bi].pose_to_bone),
                        );
                        let def_pos = [local_bind[0][3], local_bind[1][3], local_bind[2][3]];
                        let def_q = norm_quat(rot_to_quat(&local_bind));
                        let target_pos = [acc_pos[0] * inv_w, acc_pos[1] * inv_w, acc_pos[2] * inv_w];
                        let blend_t = sum_w.clamp(0.0, 1.0);
                        let fin_pos = [
                            def_pos[0] * (1.0 - blend_t) + target_pos[0] * blend_t,
                            def_pos[1] * (1.0 - blend_t) + target_pos[1] * blend_t,
                            def_pos[2] * (1.0 - blend_t) + target_pos[2] * blend_t,
                        ];
                        let fin_q = slerp(def_q, norm_quat(acc_q), blend_t);
                        world_posed[bi] = mul_3x4(parent_m, quat_pos_to_3x4(fin_q, fin_pos));
                    }
                }
                MdlBoneProc::AimAt(ab) => {
                    if ab.is_attachment || ab.aim_index < 0 || (ab.aim_index as usize) >= n {
                        continue;
                    }
                    let base_m = if ab.parent >= 0 && (ab.parent as usize) < n {
                        world_posed[ab.parent as usize]
                    } else {
                        parent_m
                    };
                    let origin = mul_point_3x4(&base_m, ab.base_pos_src);
                    let target_m = world_posed[ab.aim_index as usize];
                    let target_p = [target_m[0][3], target_m[1][3], target_m[2][3]];
                    let fwd = norm3([
                        target_p[0] - origin[0],
                        target_p[1] - origin[1],
                        target_p[2] - origin[2],
                    ]);
                    let up_ref = norm3(mul_vec_3x4(&base_m, ab.up_vector_src));
                    let right = norm3(cross(up_ref, fwd));
                    let up = norm3(cross(fwd, right));
                    // Align bone's authored aim_vector_src toward `fwd`
                    let ax = norm3(ab.aim_vector_src);
                    let m = if ax[0].abs() >= ax[1].abs() && ax[0].abs() >= ax[2].abs() {
                        [
                            [fwd[0], right[0], up[0], origin[0]],
                            [fwd[1], right[1], up[1], origin[1]],
                            [fwd[2], right[2], up[2], origin[2]],
                        ]
                    } else {
                        [
                            [right[0], up[0], fwd[0], origin[0]],
                            [right[1], up[1], fwd[1], origin[1]],
                            [right[2], up[2], fwd[2], origin[2]],
                        ]
                    };
                    world_posed[bi] = m;
                }
            }
        }
    }

    /// Poses this model using an external/in-game Source `StudioAnimLib` frame (`(pos, quat)` in
    /// parent-bone Source coordinates) matched by bone name, using bind-relative world retargeting
    /// so custom character skeletons never deform.
    pub fn pose_with_source_anim(
        &self,
        anim_lib: &StudioAnimLib,
        anim_bones: &[Option<([f32; 3], [f32; 4])>],
        extra_rot_deg: &[[f32; 3]],
        extra_world_rot_yup: Option<&[[[f32; 3]; 3]]>,
        offset_yup: [f32; 3],
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        self.pose_with_source_anim_yaw(
            anim_lib,
            anim_bones,
            extra_rot_deg,
            extra_world_rot_yup,
            offset_yup,
            0.0,
        )
    }

    /// Same as `pose_with_source_anim`, plus an optional vertical-axis (`+Z_src` / `+Y_yup`)
    /// yaw alignment in radians applied to the animated pose so animations start facing `+Z`.
    pub fn pose_with_source_anim_yaw(
        &self,
        anim_lib: &StudioAnimLib,
        anim_bones: &[Option<([f32; 3], [f32; 4])>],
        extra_rot_deg: &[[f32; 3]],
        extra_world_rot_yup: Option<&[[[f32; 3]; 3]]>,
        offset_yup: [f32; 3],
        yaw_offset_rad: f32,
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        self.pose_with_source_anim_yaw_flex(
            anim_lib,
            anim_bones,
            extra_rot_deg,
            extra_world_rot_yup,
            offset_yup,
            yaw_offset_rad,
            None,
        )
    }

    /// Identifies non-official / unmapped attached bones (e.g. custom hair pigtails, skirts,
    /// capes, tails) that have no track in `anim_lib` so animation-driven physics can animate them.
    pub fn unmapped_anim_bones(&self, anim_lib: &StudioAnimLib) -> Vec<bool> {
        self.bones
            .iter()
            .map(|tb| {
                if tb.parent < 0 {
                    return false;
                }
                let low = tb.name.to_ascii_lowercase();
                if low.contains("helper")
                    || low.contains("procedural")
                    || low.contains("hlp_")
                    || low.contains("attachment")
                {
                    return false;
                }
                find_anim_bone_match(&tb.name, &anim_lib.bones).is_none()
            })
            .collect()
    }

    pub fn pose_with_source_anim_yaw_flex(
        &self,
        anim_lib: &StudioAnimLib,
        anim_bones: &[Option<([f32; 3], [f32; 4])>],
        extra_rot_deg: &[[f32; 3]],
        extra_world_rot_yup: Option<&[[[f32; 3]; 3]]>,
        offset_yup: [f32; 3],
        yaw_offset_rad: f32,
        flex_deltas_src: Option<&[([f32; 3], [f32; 3])]>,
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        if self.bones.is_empty() {
            return self.pose_vertices_full_flex(
                extra_rot_deg,
                extra_world_rot_yup,
                offset_yup,
                flex_deltas_src,
            );
        }
        let n = self.bones.len();
        let bind_world_raw: Vec<[[f32; 4]; 3]> = self
            .bones
            .iter()
            .map(|b| invert_3x4(b.pose_to_bone))
            .collect();
        let tgt_names: Vec<&str> = self.bones.iter().map(|b| b.name.as_str()).collect();
        let anim_names: Vec<&str> = anim_lib.bones.iter().map(|b| b.name.as_str()).collect();

        let (w_a0_raw, w_anim_raw) = anim_lib.world_matrices(anim_bones);
        let r_align_tgt = compute_upright_align_rot_src(&bind_world_raw, &tgt_names);
        let r_align_anim = compute_upright_align_rot_src(&w_a0_raw, &anim_names);

        let bind_world: Vec<[[f32; 4]; 3]> = bind_world_raw
            .iter()
            .map(|&m| mul_left_full3_3x4(r_align_tgt, m))
            .collect();
        let w_a0: Vec<[[f32; 4]; 3]> = w_a0_raw
            .into_iter()
            .map(|m| mul_left_full3_3x4(r_align_anim, m))
            .collect();

        let bone_map: Vec<Option<usize>> = self
            .bones
            .iter()
            .map(|tb| find_anim_bone_match(&tb.name, &anim_lib.bones))
            .collect();

        let pelvis_bi = self
            .bones
            .iter()
            .position(|b| b.parent < 0 || b.name.to_ascii_lowercase().contains("pelvis") || b.name.to_ascii_lowercase().contains("hips"));
        let leg_pair_heights = pelvis_bi.and_then(|bi| {
            let ai = bone_map[bi]?;
            let th = measure_leg_height_src(&bind_world, &tgt_names, bi)
                .or_else(|| {
                    let z = bind_world[bi][2][3];
                    (z > 6.0).then_some(z)
                })?;
            let ah = measure_leg_height_src(&w_a0, &anim_names, ai)
                .or_else(|| {
                    let z = w_a0[ai][2][3];
                    (z > 6.0).then_some(z)
                })?;
            Some((th, ah))
        });
        let height_scale = leg_pair_heights
            .map(|(th, ah)| (th / ah).clamp(0.45, 2.2))
            .unwrap_or(1.0);
        let use_absolute_anim_pelvis_pos = leg_pair_heights.is_some();

        let rot_of = |m: &[[f32; 4]; 3]| -> [[f32; 3]; 3] {
            [
                [m[0][0], m[0][1], m[0][2]],
                [m[1][0], m[1][1], m[1][2]],
                [m[2][0], m[2][1], m[2][2]],
            ]
        };
        let mul3 = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
            let mut o = [[0.0f32; 3]; 3];
            for r in 0..3 {
                for c in 0..3 {
                    o[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
                }
            }
            o
        };
        let tr3 = |a: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
            [
                [a[0][0], a[1][0], a[2][0]],
                [a[0][1], a[1][1], a[2][1]],
                [a[0][2], a[1][2], a[2][2]],
            ]
        };

        // Align sub-root animation libraries (e.g. L4D2 `anim_v_*.mdl` rooted at `Bip01_Spine2`
        // rather than `Bip01` / `ValveBiped`) so `w_a0` carries the target's parent chain rotation
        // and does not double-rotate upright transforms.
        let mut w_a0 = w_a0;
        let m_anim = anim_lib.bones.len();
        for (i, mb_ai) in bone_map.iter().enumerate() {
            let Some(ai) = *mb_ai else { continue };
            let p_tgt = self.bones[i].parent;
            if p_tgt < 0 || (p_tgt as usize) >= n || bone_map[p_tgt as usize].is_some() {
                continue;
            }
            if anim_lib.bones[ai].parent >= 0 {
                continue;
            }
            let r_subroot = mul3(rot_of(&bind_world[i]), tr3(rot_of(&w_a0[ai])));
            let trace = r_subroot[0][0] + r_subroot[1][1] + r_subroot[2][2];
            if trace < 2.95 {
                let mut in_tree = vec![false; m_anim];
                in_tree[ai] = true;
                for _ in 0..m_anim {
                    let mut changed = false;
                    for k in 0..m_anim {
                        if in_tree[k] {
                            continue;
                        }
                        let pk = anim_lib.bones[k].parent;
                        if pk >= 0 && (pk as usize) < m_anim && in_tree[pk as usize] {
                            in_tree[k] = true;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                for (k, &flag) in in_tree.iter().enumerate() {
                    if flag {
                        w_a0[k] = mul_left_full3_3x4(r_subroot, w_a0[k]);
                    }
                }
            }
        }
        let compose_rt = |r: [[f32; 3]; 3], t: [f32; 3]| -> [[f32; 4]; 3] {
            [
                [r[0][0], r[0][1], r[0][2], t[0]],
                [r[1][0], r[1][1], r[1][2], t[1]],
                [r[2][0], r[2][1], r[2][2], t[2]],
            ]
        };

        let mut world_posed = vec![identity_3x4(); n];
        let mut pre_yaw_posed = vec![identity_3x4(); n];
        let mut user_local_accum = vec![[[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; n];
        let mut computed = vec![false; n];
        let (sy, cy) = yaw_offset_rad.sin_cos();
        let rz = [[cy, -sy, 0.0], [sy, cy, 0.0], [0.0, 0.0, 1.0]];
        let apply_yaw_and_world = |mut m: [[f32; 4]; 3], idx: usize| -> [[f32; 4]; 3] {
            if yaw_offset_rad.abs() > 1e-4 {
                m = mul_left_full3_3x4(rz, m);
            }
            if let Some(wr) = extra_world_rot_yup.and_then(|s| s.get(idx)) {
                let r_src = yup_mat3_to_src(*wr);
                m = mul_left_rot3_3x4(r_src, m);
            }
            m
        };

        let calc_pelvis_pos = |bi: usize, ai: usize| -> [f32; 3] {
            if use_absolute_anim_pelvis_pos && w_anim_raw[ai][2][3].abs() > 1.5 {
                [
                    w_anim_raw[ai][0][3] * height_scale,
                    w_anim_raw[ai][1][3] * height_scale,
                    w_anim_raw[ai][2][3] * height_scale,
                ]
            } else {
                [
                    bind_world[bi][0][3] + (w_anim_raw[ai][0][3] - w_a0[ai][0][3]) * height_scale,
                    bind_world[bi][1][3] + (w_anim_raw[ai][1][3] - w_a0[ai][1][3]) * height_scale,
                    bind_world[bi][2][3] + (w_anim_raw[ai][2][3] - w_a0[ai][2][3]) * height_scale,
                ]
            }
        };

        let cam_bone_pos_src: Option<[f32; 3]> = self
            .bones
            .iter()
            .position(|b| b.name.eq_ignore_ascii_case("valvebiped.camera") || b.name.eq_ignore_ascii_case("camera"))
            .map(|bi| [bind_world[bi][0][3], bind_world[bi][1][3], bind_world[bi][2][3]]);

        let remapped_anim_parent: Vec<Option<usize>> = (0..n)
            .map(|i| {
                let ai = bone_map[i]?;
                let ap = anim_lib.bones.get(ai)?.parent;
                if ap < 0 {
                    return None;
                }
                let apu = ap as usize;
                let p = self.bones[i].parent;
                if p >= 0 && bone_map.get(p as usize).copied().flatten() == Some(apu) {
                    return None;
                }
                bone_map.iter().position(|&m| m == Some(apu))
            })
            .collect();

        for _ in 0..n {
            let mut progress = false;
            for i in 0..n {
                if computed[i] {
                    continue;
                }
                let p = self.bones[i].parent;
                let rot_m = euler_deg_to_3x4(extra_rot_deg.get(i).copied().unwrap_or([0.0; 3]));
                let r_user = rot_of(&rot_m);

                if p < 0 || (p as usize) >= n || (p as usize) == i {
                    let base_m = if let Some(ai) = bone_map[i] {
                        let r_delta = mul3(rot_of(&w_anim_raw[ai]), tr3(rot_of(&w_a0[ai])));
                        let r_out = mul3(r_delta, rot_of(&bind_world[i]));
                        let t_out = calc_pelvis_pos(i, ai);
                        compose_rt(r_out, t_out)
                    } else {
                        bind_world[i]
                    };
                    let pre = mul_3x4(base_m, rot_m);
                    pre_yaw_posed[i] = pre;
                    user_local_accum[i] = r_user;
                    world_posed[i] = apply_yaw_and_world(pre, i);
                    computed[i] = true;
                    progress = true;
                } else if let Some(tgt_ap) = remapped_anim_parent[i] {
                    if !computed[tgt_ap] {
                        continue;
                    }
                    let ai = bone_map[i].unwrap();
                    let t_out = if let Some((ap_loc, _)) = anim_bones.get(ai).copied().flatten() {
                        mul_point_3x4(&pre_yaw_posed[tgt_ap], ap_loc)
                    } else {
                        let dp = anim_lib.bones[ai].default_pos;
                        mul_point_3x4(&pre_yaw_posed[tgt_ap], dp)
                    };
                    let r_out = rot_of(&w_anim_raw[ai]);
                    let base_m = compose_rt(mul3(user_local_accum[tgt_ap], r_out), t_out);
                    let pre = mul_3x4(base_m, rot_m);
                    pre_yaw_posed[i] = pre;
                    user_local_accum[i] = mul3(user_local_accum[tgt_ap], r_user);
                    world_posed[i] = apply_yaw_and_world(pre, i);
                    computed[i] = true;
                    progress = true;
                } else if computed[p as usize] {
                    let pi = p as usize;
                    let local_bind = mul_3x4(self.bones[pi].pose_to_bone, bind_world_raw[i]);
                    let base_m = if let Some(ai) = bone_map[i] {
                        let r_delta = mul3(rot_of(&w_anim_raw[ai]), tr3(rot_of(&w_a0[ai])));
                        let r_out = mul3(r_delta, rot_of(&bind_world[i]));
                        let is_subroot = anim_lib.bones[ai].parent < 0 && bone_map[pi].is_none();
                        let t_out = if self.bones[i].name.to_ascii_lowercase().contains("pelvis") {
                            calc_pelvis_pos(i, ai)
                        } else if is_subroot {
                            if let Some(cam_p) = cam_bone_pos_src {
                                [
                                    cam_p[0] + w_anim_raw[ai][0][3],
                                    cam_p[1] + w_anim_raw[ai][1][3],
                                    cam_p[2] + w_anim_raw[ai][2][3],
                                ]
                            } else {
                                mul_point_3x4(&pre_yaw_posed[pi], [local_bind[0][3], local_bind[1][3], local_bind[2][3]])
                            }
                        } else {
                            mul_point_3x4(&pre_yaw_posed[pi], [local_bind[0][3], local_bind[1][3], local_bind[2][3]])
                        };
                        compose_rt(mul3(user_local_accum[pi], r_out), t_out)
                    } else {
                        mul_3x4(pre_yaw_posed[pi], local_bind)
                    };
                    let pre = mul_3x4(base_m, rot_m);
                    pre_yaw_posed[i] = pre;
                    user_local_accum[i] = mul3(user_local_accum[pi], r_user);
                    world_posed[i] = apply_yaw_and_world(pre, i);
                    computed[i] = true;
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        for i in 0..n {
            if !computed[i] {
                let rot_m = euler_deg_to_3x4(extra_rot_deg.get(i).copied().unwrap_or([0.0; 3]));
                world_posed[i] = apply_yaw_and_world(mul_3x4(bind_world[i], rot_m), i);
            }
        }

        self.apply_procedural_bones(&mut world_posed);
        self.skin_from_world_posed_flex(&world_posed, offset_yup, flex_deltas_src)
    }

    /// Skins vertices directly from explicit world-space `(pos_yup, rot_yup)` per bone (used by the
    /// Verlet floor ragdoll physics solver in `Sacudir modelo 3D`).
    pub fn pose_from_bone_world_mats(
        &self,
        world_mats_yup: &[([f32; 3], [[f32; 3]; 3])],
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        self.pose_from_bone_world_mats_flex(world_mats_yup, None)
    }

    pub fn pose_from_bone_world_mats_flex(
        &self,
        world_mats_yup: &[([f32; 3], [[f32; 3]; 3])],
        flex_deltas_src: Option<&[([f32; 3], [f32; 3])]>,
    ) -> (Vec<MdlVertex>, Vec<[f32; 3]>, Vec<[[f32; 3]; 3]>) {
        if self.bones.is_empty() || world_mats_yup.len() != self.bones.len() {
            let zeros = vec![[0.0; 3]; self.bones.len()];
            return self.pose_vertices_full_flex(&zeros, None, [0.0; 3], flex_deltas_src);
        }
        let world_posed: Vec<[[f32; 4]; 3]> = world_mats_yup
            .iter()
            .map(|&(p_yup, r_yup)| {
                let p_src = [p_yup[0], -p_yup[2], p_yup[1]];
                let r_src = yup_mat3_to_src(r_yup);
                [
                    [r_src[0][0], r_src[0][1], r_src[0][2], p_src[0]],
                    [r_src[1][0], r_src[1][1], r_src[1][2], p_src[1]],
                    [r_src[2][0], r_src[2][1], r_src[2][2], p_src[2]],
                ]
            })
            .collect();
        self.skin_from_world_posed_flex(&world_posed, [0.0; 3], flex_deltas_src)
    }

    /// Dynamically projects/shifts eyeball submesh UVs toward `cam_pos_yup` while preserving
    /// authored iris proportions (Source `EyeRefract`/`eyes` projection with exact `iris_scale`,
    /// or atlas-preserving micro-shifts for texture sheets).
    pub fn apply_eyeball_gaze(
        &self,
        verts: &mut [MdlVertex],
        posed_bones_yup: &[[f32; 3]],
        posed_axes_yup: &[[[f32; 3]; 3]],
        cam_pos_yup: [f32; 3],
        eye_mat_mask: &[bool],
    ) -> bool {
        self.apply_eyeball_gaze_mode(
            verts,
            posed_bones_yup,
            posed_axes_yup,
            cam_pos_yup,
            eye_mat_mask,
            true,
        )
    }

    /// Same as `apply_eyeball_gaze`, with `track_camera` controlling whether eyes actively follow
    /// `cam_pos_yup` (`true`) or remain centered looking straight ahead (`false`).
    pub fn apply_eyeball_gaze_mode(
        &self,
        verts: &mut [MdlVertex],
        posed_bones_yup: &[[f32; 3]],
        posed_axes_yup: &[[[f32; 3]; 3]],
        cam_pos_yup: [f32; 3],
        eye_mat_mask: &[bool],
        track_camera: bool,
    ) -> bool {
        let mut eye_mesh_indices = Vec::new();
        for (mi, mesh) in self.meshes.iter().enumerate() {
            let mat_i = mesh.material_index as usize;
            let flagged = eye_mat_mask.get(mat_i).copied().unwrap_or(false)
                || self
                    .material_names
                    .get(mat_i)
                    .map(|n| {
                        let l = n.to_ascii_lowercase();
                        (l.contains("eyeball") || l.contains("eye_l") || l.contains("eye_r"))
                            && !l.contains("blackout")
                    })
                    .unwrap_or(false);
            if flagged && !mesh.indices.is_empty() {
                eye_mesh_indices.push(mi);
            }
        }
        if eye_mesh_indices.is_empty() {
            return false;
        }

        let norm3 = |v: [f32; 3], fallback: [f32; 3]| -> [f32; 3] {
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if len > 1e-5 {
                [v[0] / len, v[1] / len, v[2] / len]
            } else {
                fallback
            }
        };
        let cross3 = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot3 = |a: [f32; 3], b: [f32; 3]| -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] };

        struct EyeTracker {
            pos: [f32; 3],
            fwd: [f32; 3],
            up: [f32; 3],
            right: [f32; 3],
            radius: f32,
            iris_scale: f32,
        }

        let mut trackers = Vec::new();
        for eb in &self.eyeballs {
            let bi = eb.bone;
            // Source mstudioeyeball_t::org IS the anatomical center in bone space; z_offset is tangent yaw divergence (not vertical Z).
            let eye_org_src = eb.org_src;
            let (pos, fwd, up) = if bi >= 0
                && (bi as usize) < posed_bones_yup.len()
                && (bi as usize) < posed_axes_yup.len()
            {
                let bo = posed_bones_yup[bi as usize];
                let ax = posed_axes_yup[bi as usize];
                let xf_p = |p: [f32; 3]| -> [f32; 3] {
                    [
                        bo[0] + ax[0][0] * p[0] + ax[1][0] * p[1] + ax[2][0] * p[2],
                        bo[1] + ax[0][1] * p[0] + ax[1][1] * p[1] + ax[2][1] * p[2],
                        bo[2] + ax[0][2] * p[0] + ax[1][2] * p[1] + ax[2][2] * p[2],
                    ]
                };
                let xf_v = |v: [f32; 3]| -> [f32; 3] {
                    [
                        ax[0][0] * v[0] + ax[1][0] * v[1] + ax[2][0] * v[2],
                        ax[0][1] * v[0] + ax[1][1] * v[1] + ax[2][1] * v[2],
                        ax[0][2] * v[0] + ax[1][2] * v[1] + ax[2][2] * v[2],
                    ]
                };
                (
                    xf_p(eye_org_src),
                    norm3(xf_v(eb.forward_src), [0.0, 0.0, 1.0]),
                    norm3(xf_v(eb.up_src), [0.0, 1.0, 0.0]),
                )
            } else if bi >= 0 && (bi as usize) < self.bones.len() {
                // Rest pose: transform bone-local MdlEyeball coordinates into world Y-up via bind bone matrix
                let inv = invert_3x4(self.bones[bi as usize].pose_to_bone);
                let xf_p = |p: [f32; 3]| -> [f32; 3] {
                    let sx = inv[0][0] * p[0] + inv[0][1] * p[1] + inv[0][2] * p[2] + inv[0][3];
                    let sy = inv[1][0] * p[0] + inv[1][1] * p[1] + inv[1][2] * p[2] + inv[1][3];
                    let sz = inv[2][0] * p[0] + inv[2][1] * p[1] + inv[2][2] * p[2] + inv[2][3];
                    [sx, sz, -sy]
                };
                let xf_v = |v: [f32; 3]| -> [f32; 3] {
                    let sx = inv[0][0] * v[0] + inv[0][1] * v[1] + inv[0][2] * v[2];
                    let sy = inv[1][0] * v[0] + inv[1][1] * v[1] + inv[1][2] * v[2];
                    let sz = inv[2][0] * v[0] + inv[2][1] * v[1] + inv[2][2] * v[2];
                    [sx, sz, -sy]
                };
                (
                    xf_p(eye_org_src),
                    norm3(xf_v(eb.forward_src), [0.0, 0.0, 1.0]),
                    norm3(xf_v(eb.up_src), [0.0, 1.0, 0.0]),
                )
            } else {
                (
                    [eye_org_src[0], eye_org_src[2], -eye_org_src[1]],
                    norm3([eb.forward_src[0], eb.forward_src[2], -eb.forward_src[1]], [0.0, 0.0, 1.0]),
                    norm3([eb.up_src[0], eb.up_src[2], -eb.up_src[1]], [0.0, 1.0, 0.0]),
                )
            };
            let right = norm3(cross3(up, fwd), [1.0, 0.0, 0.0]);
            trackers.push(EyeTracker {
                pos,
                fwd,
                up,
                right,
                radius: eb.radius.max(0.42),
                iris_scale: eb.iris_scale.clamp(0.8, 3.0),
            });
        }

        if trackers.is_empty() {
            for &mi in &eye_mesh_indices {
                let mut sum_p = [0.0f32; 3];
                let mut sum_n = [0.0f32; 3];
                let mut count = 0usize;
                for &idx in &self.meshes[mi].indices {
                    if let Some(v) = verts.get(idx as usize) {
                        sum_p[0] += v.pos[0];
                        sum_p[1] += v.pos[1];
                        sum_p[2] += v.pos[2];
                        sum_n[0] += v.normal[0];
                        sum_n[1] += v.normal[1];
                        sum_n[2] += v.normal[2];
                        count += 1;
                    }
                }
                if count > 0 {
                    let c = [sum_p[0] / count as f32, sum_p[1] / count as f32, sum_p[2] / count as f32];
                    let fwd = norm3(sum_n, [0.0, 0.0, 1.0]);
                    let up = [0.0, 1.0, 0.0];
                    let right = norm3(cross3(up, fwd), [1.0, 0.0, 0.0]);
                    trackers.push(EyeTracker {
                        pos: c,
                        fwd,
                        up,
                        right,
                        radius: 0.5,
                        iris_scale: 1.85,
                    });
                }
            }
        }
        if trackers.is_empty() {
            return false;
        }

        // Compute parallel binocular gaze deflection from head midpoint toward camera so close-ups
        // look natural without going cross-eyed, and full-body views keep irises centered cleanly.
        let mut head_mid = [0.0f32; 3];
        for eye in &trackers {
            head_mid[0] += eye.pos[0];
            head_mid[1] += eye.pos[1];
            head_mid[2] += eye.pos[2];
        }
        let n_eyes = trackers.len().max(1) as f32;
        head_mid = [head_mid[0] / n_eyes, head_mid[1] / n_eyes, head_mid[2] / n_eyes];

        let deflections: Vec<(&EyeTracker, f32, f32)> = trackers
            .iter()
            .map(|eye| {
                if !track_camera {
                    return (eye, 0.0, 0.0);
                }
                let to_cam = norm3(
                    [
                        cam_pos_yup[0] - head_mid[0],
                        cam_pos_yup[1] - head_mid[1],
                        cam_pos_yup[2] - head_mid[2],
                    ],
                    eye.fwd,
                );
                let forward_dot = dot3(to_cam, eye.fwd);
                if forward_dot <= 0.15 {
                    (eye, 0.0, 0.0)
                } else {
                    let front_fade = ((forward_dot - 0.15) / 0.25).clamp(0.0, 1.0);
                    let max_eye_sin = if self.ext.max_eye_deflection_cos > 0.01 && self.ext.max_eye_deflection_cos < 0.999 {
                        (1.0 - self.ext.max_eye_deflection_cos * self.ext.max_eye_deflection_cos)
                            .max(0.01)
                            .sqrt()
                            .clamp(0.10, 0.24)
                    } else {
                        0.22
                    };
                    let sx = (dot3(to_cam, eye.right) * front_fade).clamp(-max_eye_sin, max_eye_sin);
                    let sy = (dot3(to_cam, eye.up) * front_fade).clamp(-0.14, 0.14);
                    (eye, sx, sy)
                }
            })
            .collect();

        let has_eyeballs = !self.eyeballs.is_empty();
        for &mi in &eye_mesh_indices {
            let mut u_min = f32::MAX;
            let mut u_max = f32::MIN;
            let mut v_min = f32::MAX;
            let mut v_max = f32::MIN;
            let mut per_eye_sum_p = vec![[0.0f32; 3]; deflections.len()];
            let mut per_eye_sum_u = vec![0.0f32; deflections.len()];
            let mut per_eye_cnt = vec![0usize; deflections.len()];

            for &idx in &self.meshes[mi].indices {
                let vi = idx as usize;
                if let (Some(bv), Some(pv)) = (self.vertices.get(vi), verts.get(vi)) {
                    u_min = u_min.min(bv.uv[0]);
                    u_max = u_max.max(bv.uv[0]);
                    v_min = v_min.min(bv.uv[1]);
                    v_max = v_max.max(bv.uv[1]);
                    let vp = pv.pos;
                    let mut best_ei = 0usize;
                    let mut best_d2 = f32::MAX;
                    for (ei, (eye, _, _)) in deflections.iter().enumerate() {
                        let dx = vp[0] - eye.pos[0];
                        let dy = vp[1] - eye.pos[1];
                        let dz = vp[2] - eye.pos[2];
                        let d2 = dx * dx + dy * dy + dz * dz;
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_ei = ei;
                        }
                    }
                    per_eye_sum_p[best_ei][0] += vp[0];
                    per_eye_sum_p[best_ei][1] += vp[1];
                    per_eye_sum_p[best_ei][2] += vp[2];
                    per_eye_sum_u[best_ei] += bv.uv[0];
                    per_eye_cnt[best_ei] += 1;
                }
            }
            let u_span = (u_max - u_min).max(0.0);
            let v_span = (v_max - v_min).max(0.0);
            // Preserve authored bind-pose UVs whenever the submesh already maps cleanly inside [0..1]
            // (covering both Ada/Ethan full [0..1] eyeballs AND Luigi-style texture atlases).
            // Only non-canonical / UDIM eyeballs (e.g. Nick v=[1..2], [2..3]) need 3D EyeRefract projection.
            let is_authored_unit_uv = !has_eyeballs
                || (u_span >= 0.02
                    && v_span >= 0.02
                    && u_min >= -0.05
                    && u_max <= 1.05
                    && v_min >= -0.05
                    && v_max <= 1.05);
            let is_atlas_sheet = is_authored_unit_uv && (u_span < 0.45 && v_span < 0.45);

            // Compute per-eye posed centroid & UV-vs-right polarity so mirrored eye UVs never cross
            let mut per_eye_center = Vec::with_capacity(deflections.len());
            let mut per_eye_u_grad = vec![0.0f32; deflections.len()];
            for (ei, (eye, _, _)) in deflections.iter().enumerate() {
                let c = per_eye_cnt[ei].max(1) as f32;
                let cent = [
                    per_eye_sum_p[ei][0] / c,
                    per_eye_sum_p[ei][1] / c,
                    per_eye_sum_p[ei][2] / c,
                ];
                per_eye_center.push(cent);
                let _ = (eye, c);
            }
            if is_authored_unit_uv {
                for &idx in &self.meshes[mi].indices {
                    let vi = idx as usize;
                    if let (Some(bv), Some(pv)) = (self.vertices.get(vi), verts.get(vi)) {
                        let vp = pv.pos;
                        let mut best_ei = 0usize;
                        let mut best_d2 = f32::MAX;
                        for (ei, (eye, _, _)) in deflections.iter().enumerate() {
                            let dx = vp[0] - eye.pos[0];
                            let dy = vp[1] - eye.pos[1];
                            let dz = vp[2] - eye.pos[2];
                            let d2 = dx * dx + dy * dy + dz * dz;
                            if d2 < best_d2 {
                                best_d2 = d2;
                                best_ei = ei;
                            }
                        }
                        let c = per_eye_cnt[best_ei].max(1) as f32;
                        let u_mean = per_eye_sum_u[best_ei] / c;
                        let cent = per_eye_center[best_ei];
                        let rel_r = dot3([vp[0] - cent[0], vp[1] - cent[1], vp[2] - cent[2]], deflections[best_ei].0.right);
                        per_eye_u_grad[best_ei] += (bv.uv[0] - u_mean) * rel_r;
                    }
                }
            }

            for &idx in &self.meshes[mi].indices {
                let vi = idx as usize;
                if vi >= verts.len() || vi >= self.vertices.len() {
                    continue;
                }
                let vp = verts[vi].pos;
                let mut best_ei = 0usize;
                let mut best_d2 = f32::MAX;
                for (ei, (eye, _, _)) in deflections.iter().enumerate() {
                    let dx = vp[0] - eye.pos[0];
                    let dy = vp[1] - eye.pos[1];
                    let dz = vp[2] - eye.pos[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_ei = ei;
                    }
                }
                let (eye, sx, sy) = deflections[best_ei];
                if is_authored_unit_uv {
                    let shift_scale = if is_atlas_sheet { 0.075 } else { 0.13 };
                    let u_sign = if per_eye_u_grad[best_ei] < -1e-6 { 1.0 } else { -1.0 };
                    let du = u_sign * (sx / 0.34) * (u_span * shift_scale);
                    let dv = (sy / 0.26) * (v_span * shift_scale);
                    let orig_uv = self.vertices[vi].uv;
                    verts[vi].uv = [
                        (orig_uv[0] + du).clamp(u_min, u_max),
                        (orig_uv[1] + dv).clamp(v_min, v_max),
                    ];
                } else {
                    // Source Engine EyeRefract / eyes tangent-plane projection for non-unit / UDIM meshes.
                    // Re-center against the posed geometric eyeball cluster when eb.org_src drifts off-center
                    // so characters never go cross-eyed at rest or during tracking.
                    let cent = per_eye_center[best_ei];
                    let cent_offset_r = dot3([cent[0] - eye.pos[0], cent[1] - eye.pos[1], cent[2] - eye.pos[2]], eye.right);
                    let cent_offset_u = dot3([cent[0] - eye.pos[0], cent[1] - eye.pos[1], cent[2] - eye.pos[2]], eye.up);
                    let use_cent = per_eye_cnt[best_ei] >= 6
                        && (cent_offset_r.abs() > eye.radius * 0.06 || cent_offset_u.abs() > eye.radius * 0.12);
                    let anchor = if use_cent { cent } else { eye.pos };
                    let rel = [
                        vp[0] - anchor[0],
                        vp[1] - anchor[1],
                        vp[2] - anchor[2],
                    ];
                    let proj_scale = eye.iris_scale * 0.56;
                    let gaze_u = sx * eye.radius * 0.38;
                    let gaze_v = sy * eye.radius * 0.26;
                    let u = (0.5 + (dot3(rel, eye.right) - gaze_u) * proj_scale).clamp(0.01, 0.99);
                    let v = (0.5 - (dot3(rel, eye.up) - gaze_v) * proj_scale).clamp(0.01, 0.99);
                    verts[vi].uv = [u, v];
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy)]
struct StudioModelMeta {
    num_meshes: i32,
    mesh_offset_abs: usize,
    base_vertex_index: i32,
}

#[derive(Debug, Clone, Copy)]
struct StudioMeshMeta {
    material: i32,
    vertex_offset: i32,
    k_off: usize,
}

pub fn parse_studio_model(
    mdl_bytes: &[u8],
    vtx_bytes: &[u8],
    vvd_bytes: &[u8],
    target_lod: usize,
) -> Result<BakedModel> {
    if mdl_bytes.len() < 0xF0 || &mdl_bytes[0..4] != b"IDST" {
        return Err(VpkError::InvalidFormat("Invalid MDL header (expected IDST)".into()));
    }
    if vvd_bytes.len() < 64 || &vvd_bytes[0..4] != b"IDSV" {
        return Err(VpkError::InvalidFormat("Invalid VVD header (expected IDSV)".into()));
    }
    if vtx_bytes.len() < 36 {
        return Err(VpkError::InvalidFormat("VTX file too small".into()));
    }

    let mdl_version = i32_at(mdl_bytes, 4)?;
    let model_name = read_fixed_cstr(&mdl_bytes[12..76]);
    let mut hull_min = [
        f32_at(mdl_bytes, 0x68)?,
        f32_at(mdl_bytes, 0x6C)?,
        f32_at(mdl_bytes, 0x70)?,
    ];
    let mut hull_max = [
        f32_at(mdl_bytes, 0x74)?,
        f32_at(mdl_bytes, 0x78)?,
        f32_at(mdl_bytes, 0x7C)?,
    ];
    if (hull_max[0] - hull_min[0]).abs() < 1e-4
        && (hull_max[1] - hull_min[1]).abs() < 1e-4
        && (hull_max[2] - hull_min[2]).abs() < 1e-4
    {
        hull_min = [
            f32_at(mdl_bytes, 0x80)?,
            f32_at(mdl_bytes, 0x84)?,
            f32_at(mdl_bytes, 0x88)?,
        ];
        hull_max = [
            f32_at(mdl_bytes, 0x8C)?,
            f32_at(mdl_bytes, 0x90)?,
            f32_at(mdl_bytes, 0x94)?,
        ];
    }

    // Bones (mstudiobone_t, 216 bytes each at 0x9C/0xA0)
    let num_bones = i32_at(mdl_bytes, 0x9C).unwrap_or(0).clamp(0, 1024) as usize;
    let bone_index = i32_at(mdl_bytes, 0xA0).unwrap_or(0).max(0) as usize;
    let mut bones = Vec::with_capacity(num_bones);
    for i in 0..num_bones {
        let base = bone_index + i * 216;
        if base + 0x90 > mdl_bytes.len() {
            break;
        }
        let sz_name_off = i32_at(mdl_bytes, base)?;
        let name_pos = (base as isize + sz_name_off as isize).max(0) as usize;
        let bname = read_cstr_at(mdl_bytes, name_pos);
        let parent = i32_at(mdl_bytes, base + 4)?;
        let mut pose_to_bone = [[0.0f32; 4]; 3];
        for r in 0..3 {
            for c in 0..4 {
                pose_to_bone[r][c] = f32_at(mdl_bytes, base + 0x60 + (r * 4 + c) * 4)?;
            }
        }
        let inv = invert_3x4(pose_to_bone);
        let bind_pos_yup = [inv[0][3], inv[2][3], -inv[1][3]];
        let (jiggle, proc_bone) = if base + 0xB0 <= mdl_bytes.len() {
            let proctype = i32_at(mdl_bytes, base + 0xA4).unwrap_or(0);
            let procindex = i32_at(mdl_bytes, base + 0xA8).unwrap_or(0);
            if procindex != 0 {
                let jp = (base as isize + procindex as isize).max(0) as usize;
                match proctype {
                    5 if jp + 64 <= mdl_bytes.len() => {
                        let f_or = |off: usize, def: f32| -> f32 {
                            if jp + off + 4 <= mdl_bytes.len() {
                                f32_at(mdl_bytes, jp + off).unwrap_or(def)
                            } else {
                                def
                            }
                        };
                        let j = MdlJiggleBone {
                            flags: i32_at(mdl_bytes, jp).unwrap_or(0),
                            length: f_or(4, 8.0),
                            tip_mass: f_or(8, 1.0),
                            yaw_stiffness: f_or(12, 100.0),
                            yaw_damping: f_or(16, 5.0),
                            pitch_stiffness: f_or(20, 100.0),
                            pitch_damping: f_or(24, 5.0),
                            along_stiffness: f_or(28, 100.0),
                            along_damping: f_or(32, 5.0),
                            angle_limit_rad: f_or(36, 0.5),
                            min_yaw_rad: f_or(40, -0.7),
                            max_yaw_rad: f_or(44, 0.7),
                            yaw_friction: f_or(48, 0.0),
                            yaw_bounce: f_or(52, 0.0),
                            min_pitch_rad: f_or(56, -0.7),
                            max_pitch_rad: f_or(60, 0.7),
                            pitch_friction: f_or(64, 0.0),
                            pitch_bounce: f_or(68, 0.0),
                            base_mass: f_or(72, 0.0),
                            base_stiffness: f_or(76, 100.0),
                            base_damping: f_or(80, 5.0),
                            base_min_left: f_or(84, 0.0),
                            base_max_left: f_or(88, 0.0),
                            base_left_friction: f_or(92, 0.0),
                            base_min_up: f_or(96, 0.0),
                            base_max_up: f_or(100, 0.0),
                            base_up_friction: f_or(104, 0.0),
                            base_min_forward: f_or(108, 0.0),
                            base_max_forward: f_or(112, 0.0),
                            base_forward_friction: f_or(116, 0.0),
                            boing_impact_speed: f_or(120, 0.0),
                            boing_impact_angle: f_or(124, 0.0),
                            boing_damping_rate: f_or(128, 0.0),
                            boing_frequency: f_or(132, 0.0),
                            boing_amplitude: f_or(136, 0.0),
                        };
                        (Some(j), None)
                    }
                    2 if jp + 12 <= mdl_bytes.len() => {
                        let control_bone = i32_at(mdl_bytes, jp).unwrap_or(-1);
                        let num_tr = i32_at(mdl_bytes, jp + 4).unwrap_or(0).clamp(0, 128) as usize;
                        let tr_idx = i32_at(mdl_bytes, jp + 8).unwrap_or(0);
                        let tr_base = (jp as isize + tr_idx as isize).max(0) as usize;
                        let mut triggers = Vec::with_capacity(num_tr);
                        for t in 0..num_tr {
                            let to = tr_base + t * 48;
                            if to + 48 > mdl_bytes.len() {
                                break;
                            }
                            triggers.push(MdlQuatInterpTrigger {
                                inv_tolerance: f32_at(mdl_bytes, to).unwrap_or(1.0),
                                trigger_quat: [
                                    f32_at(mdl_bytes, to + 4).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 8).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 12).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 16).unwrap_or(1.0),
                                ],
                                pos_src: [
                                    f32_at(mdl_bytes, to + 20).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 24).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 28).unwrap_or(0.0),
                                ],
                                quat: [
                                    f32_at(mdl_bytes, to + 32).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 36).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 40).unwrap_or(0.0),
                                    f32_at(mdl_bytes, to + 44).unwrap_or(1.0),
                                ],
                            });
                        }
                        let pb = (!triggers.is_empty()).then_some(MdlBoneProc::QuatInterp(
                            MdlQuatInterpBone { control_bone, triggers },
                        ));
                        (None, pb)
                    }
                    3 | 4 if jp + 44 <= mdl_bytes.len() => {
                        let pb = MdlBoneProc::AimAt(MdlAimAtBone {
                            parent: i32_at(mdl_bytes, jp).unwrap_or(-1),
                            aim_index: i32_at(mdl_bytes, jp + 4).unwrap_or(-1),
                            is_attachment: proctype == 4,
                            aim_vector_src: [
                                f32_at(mdl_bytes, jp + 8).unwrap_or(1.0),
                                f32_at(mdl_bytes, jp + 12).unwrap_or(0.0),
                                f32_at(mdl_bytes, jp + 16).unwrap_or(0.0),
                            ],
                            up_vector_src: [
                                f32_at(mdl_bytes, jp + 20).unwrap_or(0.0),
                                f32_at(mdl_bytes, jp + 24).unwrap_or(0.0),
                                f32_at(mdl_bytes, jp + 28).unwrap_or(1.0),
                            ],
                            base_pos_src: [
                                f32_at(mdl_bytes, jp + 32).unwrap_or(0.0),
                                f32_at(mdl_bytes, jp + 36).unwrap_or(0.0),
                                f32_at(mdl_bytes, jp + 40).unwrap_or(0.0),
                            ],
                        });
                        (None, Some(pb))
                    }
                    _ => (None, None),
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };
        bones.push(MdlBone {
            name: bname,
            parent,
            pose_to_bone,
            bind_pos_yup,
            jiggle,
            proc_bone,
        });
    }

    // Textures
    let num_textures = i32_at(mdl_bytes, 0xCC)?.max(0) as usize;
    let texture_index = i32_at(mdl_bytes, 0xD0)?.max(0) as usize;
    let mut material_names = Vec::with_capacity(num_textures);
    for i in 0..num_textures {
        let base = texture_index + i * 64;
        if base + 4 <= mdl_bytes.len() {
            let sz_name_off = i32_at(mdl_bytes, base)?;
            let name_pos = (base as isize + sz_name_off as isize).max(0) as usize;
            material_names.push(read_cstr_at(mdl_bytes, name_pos));
        }
    }

    // Material directories (cdtextures)
    let num_cdtextures = i32_at(mdl_bytes, 0xD4)?.max(0) as usize;
    let cdtexture_index = i32_at(mdl_bytes, 0xD8)?.max(0) as usize;
    let mut material_dirs = Vec::with_capacity(num_cdtextures);
    for i in 0..num_cdtextures {
        let off_pos = cdtexture_index + i * 4;
        if off_pos + 4 <= mdl_bytes.len() {
            let dir_off = i32_at(mdl_bytes, off_pos)?.max(0) as usize;
            let mut dir = read_cstr_at(mdl_bytes, dir_off).replace('\\', "/");
            if !dir.is_empty() && !dir.ends_with('/') {
                dir.push('/');
            }
            material_dirs.push(dir);
        }
    }
    if material_dirs.is_empty() {
        material_dirs.push(String::new());
    }

    // Skins lookup table
    let num_skin_ref = i32_at(mdl_bytes, 0xDC)?.max(0) as usize;
    let num_skin_families = i32_at(mdl_bytes, 0xE0)?.max(0) as usize;
    let skin_index = i32_at(mdl_bytes, 0xE4)?.max(0) as usize;
    let mut skins = Vec::with_capacity(num_skin_families);
    for fam in 0..num_skin_families {
        let mut row = Vec::with_capacity(num_skin_ref);
        for r in 0..num_skin_ref {
            let pos = skin_index + (fam * num_skin_ref + r) * 2;
            if pos + 2 <= mdl_bytes.len() {
                row.push(i16_at(mdl_bytes, pos)?);
            }
        }
        skins.push(row);
    }

    // Bodyparts -> models -> meshes & eyeballs
    let num_bodyparts = i32_at(mdl_bytes, 0xE8)?.max(0) as usize;
    let bodypart_index = i32_at(mdl_bytes, 0xEC)?.max(0) as usize;
    let mut eyeballs: Vec<MdlEyeball> = Vec::new();
    let mut bodyparts_meta: Vec<MdlBodyPartMeta> = Vec::with_capacity(num_bodyparts);
    let mut bodyparts_models: Vec<Vec<(StudioModelMeta, Vec<StudioMeshMeta>)>> =
        Vec::with_capacity(num_bodyparts);
    for bp in 0..num_bodyparts {
        let bp_off = bodypart_index + bp * 16;
        if bp_off + 16 > mdl_bytes.len() {
            break;
        }
        let bp_szname = i32_at(mdl_bytes, bp_off)?;
        let bp_name = if bp_szname > 0 {
            let np = (bp_off as isize + bp_szname as isize).max(0) as usize;
            read_cstr_at(mdl_bytes, np)
        } else {
            format!("bodypart_{bp}")
        };
        let num_models = i32_at(mdl_bytes, bp_off + 4)?.max(0) as usize;
        let model_index = i32_at(mdl_bytes, bp_off + 12)?;
        let models_base = (bp_off as isize + model_index as isize).max(0) as usize;
        let mut models = Vec::with_capacity(num_models);
        let mut bp_model_names = Vec::with_capacity(num_models);
        for m in 0..num_models {
            let m_off = models_base + m * 148;
            if m_off + 148 > mdl_bytes.len() {
                break;
            }
            let raw_mname = read_cstr_at(mdl_bytes, m_off);
            let clean_mname = if raw_mname.is_empty() {
                format!("submodel_{m}")
            } else {
                raw_mname
            };
            bp_model_names.push(clean_mname);
            let num_meshes = i32_at(mdl_bytes, m_off + 72)?;
            let mesh_index = i32_at(mdl_bytes, m_off + 76)?;
            let vertex_index_bytes = i32_at(mdl_bytes, m_off + 84)?;
            let mesh_offset_abs = (m_off as isize + mesh_index as isize).max(0) as usize;
            let mut meshes = Vec::with_capacity(num_meshes.max(0) as usize);
            for k in 0..num_meshes.max(0) as usize {
                let k_off = mesh_offset_abs + k * 116;
                if k_off + 16 > mdl_bytes.len() {
                    break;
                }
                let material = i32_at(mdl_bytes, k_off)?;
                let vertex_offset = i32_at(mdl_bytes, k_off + 12)?;
                meshes.push(StudioMeshMeta {
                    material,
                    vertex_offset,
                    k_off,
                });
            }
            if m == 0 {
                let num_eyeballs = i32_at(mdl_bytes, m_off + 100).unwrap_or(0).clamp(0, 16) as usize;
                let eyeball_index = i32_at(mdl_bytes, m_off + 104).unwrap_or(0);
                let eye_base = (m_off as isize + eyeball_index as isize).max(0) as usize;
                for e in 0..num_eyeballs {
                    let eo = eye_base + e * 172;
                    if eo + 64 > mdl_bytes.len() {
                        break;
                    }
                    let sz_name_off = i32_at(mdl_bytes, eo).unwrap_or(0);
                    let ename = if sz_name_off > 0 {
                        let np = (eo as isize + sz_name_off as isize).max(0) as usize;
                        read_cstr_at(mdl_bytes, np)
                    } else {
                        format!("eyeball_{e}")
                    };
                    let bone = i32_at(mdl_bytes, eo + 4).unwrap_or(-1);
                    let org_src = [
                        f32_at(mdl_bytes, eo + 8).unwrap_or(0.0),
                        f32_at(mdl_bytes, eo + 12).unwrap_or(0.0),
                        f32_at(mdl_bytes, eo + 16).unwrap_or(0.0),
                    ];
                    let z_offset = f32_at(mdl_bytes, eo + 20).unwrap_or(0.0);
                    let radius = f32_at(mdl_bytes, eo + 24).unwrap_or(0.5).max(0.1);
                    let up_src = [
                        f32_at(mdl_bytes, eo + 28).unwrap_or(0.0),
                        f32_at(mdl_bytes, eo + 32).unwrap_or(0.0),
                        f32_at(mdl_bytes, eo + 36).unwrap_or(1.0),
                    ];
                    let forward_src = [
                        f32_at(mdl_bytes, eo + 40).unwrap_or(0.0),
                        f32_at(mdl_bytes, eo + 44).unwrap_or(-1.0),
                        f32_at(mdl_bytes, eo + 48).unwrap_or(0.0),
                    ];
                    let texture = i32_at(mdl_bytes, eo + 52).unwrap_or(0);
                    let iris_scale = f32_at(mdl_bytes, eo + 60).unwrap_or(2.0).max(0.2);
                    eyeballs.push(MdlEyeball {
                        name: ename,
                        bone,
                        org_src,
                        z_offset,
                        radius,
                        up_src,
                        forward_src,
                        texture,
                        iris_scale,
                    });
                }
            }
            models.push((
                StudioModelMeta {
                    num_meshes,
                    mesh_offset_abs,
                    base_vertex_index: vertex_index_bytes / 48,
                },
                meshes,
            ));
        }
        bodyparts_meta.push(MdlBodyPartMeta {
            name: bp_name,
            model_names: bp_model_names,
        });
        bodyparts_models.push(models);
    }

    // Parse VVD vertices + fixups
    let mut vvd_cur = Cursor::new(vvd_bytes);
    vvd_cur.set_position(4);
    let vvd_ver = vvd_cur.read_i32::<LittleEndian>()?;
    if vvd_ver != 4 {
        return Err(VpkError::Unsupported(format!("Unsupported VVD version {vvd_ver}")));
    }
    let _vvd_checksum = vvd_cur.read_i32::<LittleEndian>()?;
    let vvd_num_lods = vvd_cur.read_i32::<LittleEndian>()?.max(1) as usize;
    let mut vvd_lod_verts = [0i32; 8];
    for slot in &mut vvd_lod_verts {
        *slot = vvd_cur.read_i32::<LittleEndian>()?;
    }
    let num_fixups = vvd_cur.read_i32::<LittleEndian>()?.max(0) as usize;
    let fixup_start = vvd_cur.read_i32::<LittleEndian>()?.max(0) as usize;
    let vertex_data_start = vvd_cur.read_i32::<LittleEndian>()?.max(0) as usize;

    let lod_clamped = target_lod.min(vvd_num_lods.saturating_sub(1));
    let total_raw_verts = vvd_bytes.len().saturating_sub(vertex_data_start) / 48;

    let mut vertices = Vec::new();
    let mut vertex_weights = Vec::new();
    if num_fixups > 0 && fixup_start + num_fixups * 12 <= vvd_bytes.len() {
        for i in 0..num_fixups {
            let f_off = fixup_start + i * 12;
            let lod = i32_at(vvd_bytes, f_off)?;
            let src_id = i32_at(vvd_bytes, f_off + 4)?.max(0) as usize;
            let count = i32_at(vvd_bytes, f_off + 8)?.max(0) as usize;
            if lod >= lod_clamped as i32 {
                for v in src_id..(src_id + count).min(total_raw_verts) {
                    let (vx, vw) = read_vvd_vertex(vvd_bytes, vertex_data_start + v * 48)?;
                    vertices.push(vx);
                    vertex_weights.push(vw);
                }
            }
        }
    } else {
        let count = (vvd_lod_verts[lod_clamped].max(0) as usize).min(total_raw_verts);
        let count = if count == 0 { total_raw_verts } else { count };
        for v in 0..count {
            let (vx, vw) = read_vvd_vertex(vvd_bytes, vertex_data_start + v * 48)?;
            vertices.push(vx);
            vertex_weights.push(vw);
        }
    }

    // Parse VTX
    let vtx_version = i32_at(vtx_bytes, 0)?;
    let vtx_num_lods = i32_at(vtx_bytes, 20)?.max(1) as usize;
    let vtx_num_bp = i32_at(vtx_bytes, 28)?.max(0) as usize;
    let vtx_bp_off = i32_at(vtx_bytes, 32)?.max(0) as usize;

    let mut submeshes = Vec::new();
    for bp in 0..vtx_num_bp.min(bodyparts_models.len()) {
        let bp_pos = vtx_bp_off + bp * 8;
        if bp_pos + 8 > vtx_bytes.len() {
            break;
        }
        let num_models = i32_at(vtx_bytes, bp_pos)?.max(0) as usize;
        let model_off = i32_at(vtx_bytes, bp_pos + 4)?;
        let models_pos = (bp_pos as isize + model_off as isize).max(0) as usize;

        for m in 0..num_models.min(bodyparts_models[bp].len()) {
            let m_pos = models_pos + m * 8;
            if m_pos + 8 > vtx_bytes.len() {
                break;
            }
            let num_lods = i32_at(vtx_bytes, m_pos)?.max(0) as usize;
            let lod_off = i32_at(vtx_bytes, m_pos + 4)?;
            let lods_pos = (m_pos as isize + lod_off as isize).max(0) as usize;
            if num_lods == 0 {
                continue;
            }
            let use_lod = target_lod.min(num_lods - 1);
            let lod_pos = lods_pos + use_lod * 12;
            if lod_pos + 12 > vtx_bytes.len() {
                continue;
            }
            let num_meshes = i32_at(vtx_bytes, lod_pos)?.max(0) as usize;
            let mesh_off = i32_at(vtx_bytes, lod_pos + 4)?;
            let meshes_pos = (lod_pos as isize + mesh_off as isize).max(0) as usize;

            let (model_meta, ref mdl_meshes) = bodyparts_models[bp][m];
            let _ = model_meta.num_meshes;
            let _ = model_meta.mesh_offset_abs;

            for mesh_idx in 0..num_meshes.min(mdl_meshes.len()) {
                let mesh_pos = meshes_pos + mesh_idx * 9;
                if mesh_pos + 9 > vtx_bytes.len() {
                    break;
                }
                let num_sg = i32_at(vtx_bytes, mesh_pos)?.max(0) as usize;
                let sg_off = i32_at(vtx_bytes, mesh_pos + 4)?;
                let sg_base = (mesh_pos as isize + sg_off as isize).max(0) as usize;
                if num_sg == 0 || sg_base + 25 > vtx_bytes.len() {
                    continue;
                }

                // Auto-detect 25-byte vs 33-byte StripGroupHeader_t (L4D2/Portal2/CSGO v49)
                let sg_stride = detect_strip_group_stride(vtx_bytes, sg_base, num_sg, mdl_version);
                let strip_stride = detect_strip_stride(vtx_bytes, sg_base, sg_stride);

                let mdl_mesh = mdl_meshes[mesh_idx];
                let mut mesh_indices = Vec::new();

                for sg_i in 0..num_sg {
                    let sg_pos = sg_base + sg_i * sg_stride;
                    if sg_pos + sg_stride > vtx_bytes.len() {
                        break;
                    }
                    let num_verts = i32_at(vtx_bytes, sg_pos)?.max(0) as usize;
                    let vert_off = i32_at(vtx_bytes, sg_pos + 4)?;
                    let num_indices = i32_at(vtx_bytes, sg_pos + 8)?.max(0) as usize;
                    let index_off = i32_at(vtx_bytes, sg_pos + 12)?;
                    let num_strips = i32_at(vtx_bytes, sg_pos + 16)?.max(0) as usize;
                    let strip_off = i32_at(vtx_bytes, sg_pos + 20)?;

                    let verts_pos = (sg_pos as isize + vert_off as isize).max(0) as usize;
                    let indices_pos = (sg_pos as isize + index_off as isize).max(0) as usize;
                    let strips_pos = (sg_pos as isize + strip_off as isize).max(0) as usize;

                    for st_i in 0..num_strips {
                        let st_pos = strips_pos + st_i * strip_stride;
                        if st_pos + strip_stride > vtx_bytes.len() {
                            break;
                        }
                        let st_num_indices = i32_at(vtx_bytes, st_pos)?.max(0) as usize;
                        let st_index_off = i32_at(vtx_bytes, st_pos + 4)?.max(0) as usize;
                        let st_flags = vtx_bytes[st_pos + 18];

                        let lookup = |local_idx_pos: usize| -> Option<u32> {
                            let byte_pos = indices_pos + local_idx_pos * 2;
                            if byte_pos + 2 > vtx_bytes.len() {
                                return None;
                            }
                            let sg_vert_idx = u16::from_le_bytes([
                                vtx_bytes[byte_pos],
                                vtx_bytes[byte_pos + 1],
                            ]) as usize;
                            if sg_vert_idx >= num_verts {
                                return None;
                            }
                            // Vertex_t is 9 bytes; origMeshVertID is at offset 4
                            let vtx_vert_pos = verts_pos + sg_vert_idx * 9 + 4;
                            if vtx_vert_pos + 2 > vtx_bytes.len() {
                                return None;
                            }
                            let orig_mesh_vert_id = u16::from_le_bytes([
                                vtx_bytes[vtx_vert_pos],
                                vtx_bytes[vtx_vert_pos + 1],
                            ]) as i32;
                            let global_vvd_idx = model_meta.base_vertex_index
                                + mdl_mesh.vertex_offset
                                + orig_mesh_vert_id;
                            if global_vvd_idx >= 0 && (global_vvd_idx as usize) < vertices.len() {
                                Some(global_vvd_idx as u32)
                            } else {
                                None
                            }
                        };

                        if (st_flags & 0x02) != 0 {
                            // STRIPGROUP_IS_TRISTRIP
                            for k in 0..st_num_indices.saturating_sub(2) {
                                let p0 = st_index_off + k;
                                if p0 + 2 >= num_indices {
                                    break;
                                }
                                if let (Some(a), Some(b), Some(c)) =
                                    (lookup(p0), lookup(p0 + 1), lookup(p0 + 2))
                                {
                                    if a != b && b != c && a != c {
                                        if k % 2 == 0 {
                                            mesh_indices.extend_from_slice(&[a, c, b]);
                                        } else {
                                            mesh_indices.extend_from_slice(&[a, b, c]);
                                        }
                                    }
                                }
                            }
                        } else {
                            // STRIPGROUP_IS_TRILIST (0x01 or default)
                            for k in (0..st_num_indices.saturating_sub(2)).step_by(3) {
                                let p0 = st_index_off + k;
                                if p0 + 2 >= num_indices {
                                    break;
                                }
                                if let (Some(a), Some(b), Some(c)) =
                                    (lookup(p0), lookup(p0 + 1), lookup(p0 + 2))
                                {
                                    // Source winding is clockwise; flip to CCW for standard front-face culling
                                    mesh_indices.extend_from_slice(&[a, c, b]);
                                }
                            }
                        }
                    }
                }

                if !mesh_indices.is_empty() {
                    submeshes.push(MdlSubMesh {
                        material_index: mdl_mesh.material,
                        indices: mesh_indices,
                        bodypart_idx: bp,
                        submodel_idx: m,
                    });
                }
            }
        }
    }

    // Use actual mesh vertex AABB when vertices exist so bogus header $bbox values
    // (such as [-9999..9999] on mod props) never push the camera thousands of units away.
    hull_min = [hull_min[0], hull_min[2], -hull_min[1]];
    hull_max = [hull_max[0], hull_max[2], -hull_max[1]];
    for k in 0..3 {
        if hull_min[k] > hull_max[k] {
            let tmp = hull_min[k];
            hull_min[k] = hull_max[k];
            hull_max[k] = tmp;
        }
    }
    if !vertices.is_empty() {
        let mut vmin = [f32::MAX; 3];
        let mut vmax = [f32::MIN; 3];
        let mut used_any = false;
        for m in &submeshes {
            for &idx in &m.indices {
                if let Some(v) = vertices.get(idx as usize) {
                    used_any = true;
                    for k in 0..3 {
                        vmin[k] = vmin[k].min(v.pos[k]);
                        vmax[k] = vmax[k].max(v.pos[k]);
                    }
                }
            }
        }
        if !used_any {
            for v in &vertices {
                for k in 0..3 {
                    vmin[k] = vmin[k].min(v.pos[k]);
                    vmax[k] = vmax[k].max(v.pos[k]);
                }
            }
        }
        if vmin[0] <= vmax[0] && vmin[1] <= vmax[1] && vmin[2] <= vmax[2] {
            hull_min = vmin;
            hull_max = vmax;
        }
    }

    // $includemodel entries (studiohdr_t 0x150 numincludemodels, 0x154 includemodelindex)
    let mut include_models = Vec::new();
    if mdl_bytes.len() >= 0x158 {
        let num_inc = i32_at(mdl_bytes, 0x150).unwrap_or(0).clamp(0, 32) as usize;
        let inc_idx = i32_at(mdl_bytes, 0x154).unwrap_or(0).max(0) as usize;
        for k in 0..num_inc {
            let entry = inc_idx + k * 8;
            if entry + 8 > mdl_bytes.len() {
                break;
            }
            let sz_name = i32_at(mdl_bytes, entry + 4).unwrap_or(0);
            let np = (entry as isize + sz_name as isize).max(0) as usize;
            let inc_name = read_cstr_at(mdl_bytes, np);
            if !inc_name.is_empty() {
                include_models.push(inc_name);
            }
        }
    }

    // Parse Source Faceposer flex descriptors, controllers, rules, and per-mesh vertex morphs
    let mut flex_descs = Vec::new();
    let mut flex_controllers = Vec::new();
    let mut flex_rules = Vec::new();
    let mut flex_morphs = Vec::new();
    if mdl_bytes.len() >= 0x11C {
        let num_fd = i32_at(mdl_bytes, 0x104).unwrap_or(0).clamp(0, 2048) as usize;
        let fd_idx = i32_at(mdl_bytes, 0x108).unwrap_or(0).max(0) as usize;
        for i in 0..num_fd {
            let entry = fd_idx + i * 4;
            if entry + 4 > mdl_bytes.len() {
                break;
            }
            let sz_off = i32_at(mdl_bytes, entry).unwrap_or(0);
            let np = (entry as isize + sz_off as isize).max(0) as usize;
            flex_descs.push(read_cstr_at(mdl_bytes, np));
        }

        let num_fc = i32_at(mdl_bytes, 0x10C).unwrap_or(0).clamp(0, 1024) as usize;
        let fc_idx = i32_at(mdl_bytes, 0x110).unwrap_or(0).max(0) as usize;
        for i in 0..num_fc {
            let entry = fc_idx + i * 20;
            if entry + 20 > mdl_bytes.len() {
                break;
            }
            let type_off = i32_at(mdl_bytes, entry).unwrap_or(0);
            let name_off = i32_at(mdl_bytes, entry + 4).unwrap_or(0);
            let min = f32_at(mdl_bytes, entry + 12).unwrap_or(0.0);
            let max = f32_at(mdl_bytes, entry + 16).unwrap_or(1.0);
            let group = if type_off > 0 {
                read_cstr_at(mdl_bytes, (entry as isize + type_off as isize).max(0) as usize)
            } else {
                String::new()
            };
            let cname = read_cstr_at(mdl_bytes, (entry as isize + name_off as isize).max(0) as usize);
            flex_controllers.push(MdlFlexController {
                name: cname,
                group,
                min,
                max,
            });
        }

        let num_fr = i32_at(mdl_bytes, 0x114).unwrap_or(0).clamp(0, 4096) as usize;
        let fr_idx = i32_at(mdl_bytes, 0x118).unwrap_or(0).max(0) as usize;
        for i in 0..num_fr {
            let entry = fr_idx + i * 12;
            if entry + 12 > mdl_bytes.len() {
                break;
            }
            let flex_desc = i32_at(mdl_bytes, entry).unwrap_or(-1);
            let num_ops = i32_at(mdl_bytes, entry + 4).unwrap_or(0).clamp(0, 512) as usize;
            let op_idx = i32_at(mdl_bytes, entry + 8).unwrap_or(0);
            let op_base = (entry as isize + op_idx as isize).max(0) as usize;
            if flex_desc < 0 || (flex_desc as usize) >= flex_descs.len() {
                continue;
            }
            let mut ops = Vec::with_capacity(num_ops);
            for j in 0..num_ops {
                let op_off = op_base + j * 8;
                if op_off + 8 > mdl_bytes.len() {
                    break;
                }
                let code = i32_at(mdl_bytes, op_off).unwrap_or(0);
                let idx_val = i32_at(mdl_bytes, op_off + 4).unwrap_or(0).max(0) as usize;
                let f_val = f32_at(mdl_bytes, op_off + 4).unwrap_or(0.0);
                let parsed = match code {
                    1 => MdlFlexOp::Const(f_val),
                    2 => MdlFlexOp::Fetch1(idx_val),
                    3 => MdlFlexOp::Fetch2(idx_val),
                    4 => MdlFlexOp::Add,
                    5 => MdlFlexOp::Sub,
                    6 => MdlFlexOp::Mul,
                    7 => MdlFlexOp::Div,
                    8 => MdlFlexOp::Neg,
                    9 => MdlFlexOp::Exp,
                    13 => MdlFlexOp::Max,
                    14 => MdlFlexOp::Min,
                    15 => MdlFlexOp::TwoWay0(idx_val),
                    16 => MdlFlexOp::TwoWay1(idx_val),
                    17 => MdlFlexOp::NWay(idx_val),
                    18 => MdlFlexOp::Combo(idx_val),
                    19 => MdlFlexOp::Dominate(idx_val),
                    20 => MdlFlexOp::DmeLowerEyelid(idx_val),
                    21 => MdlFlexOp::DmeUpperEyelid(idx_val),
                    _ => continue,
                };
                ops.push(parsed);
            }
            if !ops.is_empty() {
                flex_rules.push(MdlFlexRule {
                    flex_desc: flex_desc as usize,
                    ops,
                });
            }
        }

        for bp_models in &bodyparts_models {
            for (model_meta, mdl_meshes) in bp_models {
                for mm in mdl_meshes {
                    if mm.k_off + 24 > mdl_bytes.len() {
                        continue;
                    }
                    let num_flexes = i32_at(mdl_bytes, mm.k_off + 16).unwrap_or(0).clamp(0, 1024) as usize;
                    let flex_idx = i32_at(mdl_bytes, mm.k_off + 20).unwrap_or(0);
                    if num_flexes == 0 || flex_idx <= 0 {
                        continue;
                    }
                    let flex_array_base = (mm.k_off as isize + flex_idx as isize).max(0) as usize;
                    for fi in 0..num_flexes {
                        let f_entry = flex_array_base + fi * 60;
                        if f_entry + 60 > mdl_bytes.len() {
                            break;
                        }
                        let fd = i32_at(mdl_bytes, f_entry).unwrap_or(-1);
                        if fd < 0 || (fd as usize) >= flex_descs.len() {
                            continue;
                        }
                        let t0 = f32_at(mdl_bytes, f_entry + 4).unwrap_or(0.0);
                        let t1 = f32_at(mdl_bytes, f_entry + 8).unwrap_or(1.0);
                        let t2 = f32_at(mdl_bytes, f_entry + 12).unwrap_or(10.0);
                        let t3 = f32_at(mdl_bytes, f_entry + 16).unwrap_or(11.0);
                        let num_verts = i32_at(mdl_bytes, f_entry + 20).unwrap_or(0).clamp(0, 65536) as usize;
                        let vert_idx = i32_at(mdl_bytes, f_entry + 24).unwrap_or(0);
                        let anim_type = mdl_bytes[f_entry + 32];
                        let stride = if anim_type == 1 { 18usize } else { 16usize };
                        let va_base = (f_entry as isize + vert_idx as isize).max(0) as usize;
                        if num_verts == 0 || va_base >= mdl_bytes.len() {
                            continue;
                        }
                        let mut deltas = Vec::with_capacity(num_verts);
                        for vi in 0..num_verts {
                            let vo = va_base + vi * stride;
                            if vo + 16 > mdl_bytes.len() {
                                break;
                            }
                            let local_idx = u16::from_le_bytes([mdl_bytes[vo], mdl_bytes[vo + 1]]) as i32;
                            let side = mdl_bytes[vo + 3];
                            let global_idx = model_meta.base_vertex_index + mm.vertex_offset + local_idx;
                            if global_idx < 0 || (global_idx as usize) >= vertices.len() {
                                continue;
                            }
                            let rd = |off: usize| -> f32 {
                                f16_bits_to_f32(u16::from_le_bytes([mdl_bytes[off], mdl_bytes[off + 1]]))
                            };
                            let delta_src = [rd(vo + 4), rd(vo + 6), rd(vo + 8)];
                            let ndelta_src = [rd(vo + 10), rd(vo + 12), rd(vo + 14)];
                            deltas.push(MdlFlexVertDelta {
                                vert_idx: global_idx as u32,
                                delta_src,
                                ndelta_src,
                                side,
                            });
                        }
                        if !deltas.is_empty() {
                            flex_morphs.push(MdlFlexMorph {
                                flex_desc: fd as usize,
                                target0: t0,
                                target1: t1,
                                target2: t2,
                                target3: t3,
                                deltas,
                            });
                        }
                    }
                }
            }
        }
    }

    let mut ext = parse_mdl_extended_info(mdl_bytes, flex_controllers.len());
    let (vertex_cavity, mesh_stats) =
        crate::cpp_bridge::analyze_baked_model_geometry(&vertices, &submeshes);
    ext.vertex_cavity = vertex_cavity;
    ext.mesh_stats = mesh_stats;

    Ok(BakedModel {
        name: model_name,
        vertices,
        vertex_weights,
        bones,
        meshes: submeshes,
        material_names,
        material_dirs,
        skins,
        hull_min,
        hull_max,
        lod_count: vtx_num_lods.max(vvd_num_lods),
        vtx_version,
        mdl_version,
        include_models,
        eyeballs,
        flex_descs,
        flex_controllers,
        flex_rules,
        flex_morphs,
        bodyparts: bodyparts_meta,
        embedded_textures: Vec::new(),
        ext,
    })
}

fn parse_mdl_extended_info(mdl_bytes: &[u8], num_fc: usize) -> MdlExtendedInfo {
    let mut ext = MdlExtendedInfo::default();
    if mdl_bytes.len() < 0x100 {
        return ext;
    }
    ext.eye_pos_src = [
        f32_at(mdl_bytes, 0x50).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x54).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x58).unwrap_or(0.0),
    ];
    ext.illum_pos_src = [
        f32_at(mdl_bytes, 0x5C).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x60).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x64).unwrap_or(0.0),
    ];
    ext.flags = i32_at(mdl_bytes, 0x98).unwrap_or(0);

    // Hitbox sets (studiohdr_t 0xAC/0xB0)
    let num_hbs = i32_at(mdl_bytes, 0xAC).unwrap_or(0).clamp(0, 64) as usize;
    let hbs_idx = i32_at(mdl_bytes, 0xB0).unwrap_or(0).max(0) as usize;
    for si in 0..num_hbs {
        let so = hbs_idx + si * 12;
        if so + 12 > mdl_bytes.len() {
            break;
        }
        let sz = i32_at(mdl_bytes, so).unwrap_or(0);
        let sname = if sz != 0 {
            read_cstr_at(mdl_bytes, (so as isize + sz as isize).max(0) as usize)
        } else {
            format!("set_{si}")
        };
        let n_hb = i32_at(mdl_bytes, so + 4).unwrap_or(0).clamp(0, 512) as usize;
        let hb_off = i32_at(mdl_bytes, so + 8).unwrap_or(0);
        let hb_base = (so as isize + hb_off as isize).max(0) as usize;
        let mut hitboxes = Vec::with_capacity(n_hb);
        for hi in 0..n_hb {
            let ho = hb_base + hi * 68;
            if ho + 52 > mdl_bytes.len() {
                break;
            }
            let h_sz = i32_at(mdl_bytes, ho + 32).unwrap_or(0);
            let hname = if h_sz != 0 {
                read_cstr_at(mdl_bytes, (ho as isize + h_sz as isize).max(0) as usize)
            } else {
                String::new()
            };
            let (ang, cap) = if ho + 52 <= mdl_bytes.len() {
                (
                    [
                        f32_at(mdl_bytes, ho + 36).unwrap_or(0.0).to_radians(),
                        f32_at(mdl_bytes, ho + 40).unwrap_or(0.0).to_radians(),
                        f32_at(mdl_bytes, ho + 44).unwrap_or(0.0).to_radians(),
                    ],
                    f32_at(mdl_bytes, ho + 48).unwrap_or(0.0).max(0.0),
                )
            } else {
                ([0.0; 3], 0.0)
            };
            hitboxes.push(MdlHitbox {
                name: hname,
                bone: i32_at(mdl_bytes, ho).unwrap_or(-1),
                group: i32_at(mdl_bytes, ho + 4).unwrap_or(0),
                bbmin_src: [
                    f32_at(mdl_bytes, ho + 8).unwrap_or(0.0),
                    f32_at(mdl_bytes, ho + 12).unwrap_or(0.0),
                    f32_at(mdl_bytes, ho + 16).unwrap_or(0.0),
                ],
                bbmax_src: [
                    f32_at(mdl_bytes, ho + 20).unwrap_or(0.0),
                    f32_at(mdl_bytes, ho + 24).unwrap_or(0.0),
                    f32_at(mdl_bytes, ho + 28).unwrap_or(0.0),
                ],
                ang_offset_rad: ang,
                capsule_radius: cap,
            });
        }
        ext.hitbox_sets.push(MdlHitboxSet { name: sname, hitboxes });
    }

    // Attachments (studiohdr_t 0xF0/0xF4, 92B each)
    let num_att = i32_at(mdl_bytes, 0xF0).unwrap_or(0).clamp(0, 256) as usize;
    let att_idx = i32_at(mdl_bytes, 0xF4).unwrap_or(0).max(0) as usize;
    for ai in 0..num_att {
        let ao = att_idx + ai * 92;
        if ao + 60 > mdl_bytes.len() {
            break;
        }
        let sz = i32_at(mdl_bytes, ao).unwrap_or(0);
        let aname = if sz != 0 {
            read_cstr_at(mdl_bytes, (ao as isize + sz as isize).max(0) as usize)
        } else {
            format!("attach_{ai}")
        };
        let flags = i32_at(mdl_bytes, ao + 4).unwrap_or(0) as u32;
        let bone = i32_at(mdl_bytes, ao + 8).unwrap_or(-1);
        let mut local_src = identity_3x4();
        for r in 0..3 {
            for c in 0..4 {
                local_src[r][c] = f32_at(mdl_bytes, ao + 12 + (r * 4 + c) * 4).unwrap_or(0.0);
            }
        }
        ext.attachments.push(MdlAttachment {
            name: aname,
            flags,
            bone,
            local_src,
        });
    }

    // Pose Parameters (studiohdr_t 0x12C/0x130, 20B each)
    if mdl_bytes.len() >= 0x134 {
        let num_pp = i32_at(mdl_bytes, 0x12C).unwrap_or(0).clamp(0, 128) as usize;
        let pp_idx = i32_at(mdl_bytes, 0x130).unwrap_or(0).max(0) as usize;
        for pi in 0..num_pp {
            let po = pp_idx + pi * 20;
            if po + 20 > mdl_bytes.len() {
                break;
            }
            let sz = i32_at(mdl_bytes, po).unwrap_or(0);
            let pname = if sz != 0 {
                read_cstr_at(mdl_bytes, (po as isize + sz as isize).max(0) as usize)
            } else {
                format!("pose_{pi}")
            };
            ext.pose_params.push(MdlPoseParam {
                name: pname,
                flags: i32_at(mdl_bytes, po + 4).unwrap_or(0),
                start: f32_at(mdl_bytes, po + 8).unwrap_or(0.0),
                end: f32_at(mdl_bytes, po + 12).unwrap_or(1.0),
                loop_range: f32_at(mdl_bytes, po + 16).unwrap_or(0.0),
            });
        }
    }

    // studiohdr2_t (0x190) -> flMaxEyeDeflection, BoneFlexDrivers, BodyGroupPresets
    if mdl_bytes.len() >= 0x194 {
        let hdr2_idx = i32_at(mdl_bytes, 0x190).unwrap_or(0).max(0) as usize;
        if hdr2_idx > 0 && hdr2_idx + 44 <= mdl_bytes.len() {
            ext.max_eye_deflection_cos = f32_at(mdl_bytes, hdr2_idx + 0x0C).unwrap_or(0.0);

            let num_bfd = i32_at(mdl_bytes, hdr2_idx + 0x18).unwrap_or(0).clamp(0, 128) as usize;
            let bfd_off = i32_at(mdl_bytes, hdr2_idx + 0x1C).unwrap_or(0);
            let bfd_base = (hdr2_idx as isize + bfd_off as isize).max(0) as usize;
            if bfd_off > 0 {
                for di in 0..num_bfd {
                    let doff = bfd_base + di * 24;
                    if doff + 12 > mdl_bytes.len() {
                        break;
                    }
                    let bone_index = i32_at(mdl_bytes, doff).unwrap_or(-1);
                    let cnt = i32_at(mdl_bytes, doff + 4).unwrap_or(0).clamp(0, 32) as usize;
                    let c_off = i32_at(mdl_bytes, doff + 8).unwrap_or(0);
                    let c_base = (doff as isize + c_off as isize).max(0) as usize;
                    let mut controls = Vec::with_capacity(cnt);
                    for ci in 0..cnt {
                        let co = c_base + ci * 16;
                        if co + 16 > mdl_bytes.len() {
                            break;
                        }
                        let fc = i32_at(mdl_bytes, co + 4).unwrap_or(-1);
                        if fc >= 0 && (fc as usize) < num_fc {
                            controls.push(MdlBoneFlexControl {
                                bone_component: i32_at(mdl_bytes, co).unwrap_or(-1),
                                flex_controller: fc as usize,
                                min: f32_at(mdl_bytes, co + 8).unwrap_or(0.0),
                                max: f32_at(mdl_bytes, co + 12).unwrap_or(1.0),
                            });
                        }
                    }
                    if !controls.is_empty() {
                        ext.bone_flex_drivers.push(MdlBoneFlexDriver { bone_index, controls });
                    }
                }
            }

            let num_bgp = i32_at(mdl_bytes, hdr2_idx + 0x20).unwrap_or(0).clamp(0, 256) as usize;
            let bgp_off = i32_at(mdl_bytes, hdr2_idx + 0x24).unwrap_or(0);
            let bgp_base = (hdr2_idx as isize + bgp_off as isize).max(0) as usize;
            if bgp_off > 0 {
                for pi in 0..num_bgp {
                    let po = bgp_base + pi * 12;
                    if po + 12 > mdl_bytes.len() {
                        break;
                    }
                    let sz = i32_at(mdl_bytes, po).unwrap_or(0);
                    let pname = if sz != 0 {
                        read_cstr_at(mdl_bytes, (po as isize + sz as isize).max(0) as usize)
                    } else {
                        format!("preset_{pi}")
                    };
                    ext.bodygroup_presets.push(MdlBodyGroupPreset {
                        name: pname,
                        value: i32_at(mdl_bytes, po + 4).unwrap_or(0),
                        mask: i32_at(mdl_bytes, po + 8).unwrap_or(0),
                    });
                }
            }
        }
    }

    ext
}

/// Parses a single-file GoldSrc / Half-Life 1 (`IDST` v10) studio model (no `.vvd` or `.vtx` needed),
/// including embedded palette textures and triangle strip/fan meshes.
pub fn parse_goldsrc_model(mdl_bytes: &[u8]) -> Result<BakedModel> {
    if mdl_bytes.len() < 244 || &mdl_bytes[0..4] != b"IDST" {
        return Err(VpkError::InvalidFormat("Invalid GoldSrc MDL header".into()));
    }
    let version = i32_at(mdl_bytes, 4)?;
    if version > 10 {
        return Err(VpkError::InvalidFormat(format!(
            "Unsupported GoldSrc MDL version {version}"
        )));
    }
    let model_name = read_fixed_cstr(&mdl_bytes[8..72]);
    let raw_min = [f32_at(mdl_bytes, 88)?, f32_at(mdl_bytes, 92)?, f32_at(mdl_bytes, 96)?];
    let raw_max = [f32_at(mdl_bytes, 100)?, f32_at(mdl_bytes, 104)?, f32_at(mdl_bytes, 108)?];
    let hull_min = [raw_min[0], raw_min[2], -raw_max[1]];
    let hull_max = [raw_max[0], raw_max[2], -raw_min[1]];

    // Bones (mstudiobone_t = 112 bytes at 140/144)
    let num_bones = i32_at(mdl_bytes, 140).unwrap_or(0).clamp(0, 512) as usize;
    let bone_index = i32_at(mdl_bytes, 144).unwrap_or(0).max(0) as usize;
    let mut bones = Vec::with_capacity(num_bones);
    let mut world_mats_src: Vec<[[f32; 4]; 3]> = Vec::with_capacity(num_bones);

    for i in 0..num_bones {
        let base = bone_index + i * 112;
        if base + 112 > mdl_bytes.len() {
            break;
        }
        let bname = read_fixed_cstr(&mdl_bytes[base..base + 32]);
        let parent = i32_at(mdl_bytes, base + 32).unwrap_or(-1);
        let pos = [
            f32_at(mdl_bytes, base + 64).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 68).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 72).unwrap_or(0.0),
        ];
        let rot = [
            f32_at(mdl_bytes, base + 76).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 80).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 84).unwrap_or(0.0),
        ];
        let local = quat_pos_to_3x4(angle_quaternion(rot), pos);
        let world = if parent >= 0 && (parent as usize) < world_mats_src.len() {
            mul_3x4(world_mats_src[parent as usize], local)
        } else {
            local
        };
        world_mats_src.push(world);
        let bind_pos_yup = [world[0][3], world[2][3], -world[1][3]];
        bones.push(MdlBone {
            name: bname,
            parent,
            pose_to_bone: invert_3x4(world),
            bind_pos_yup,
            jiggle: None,
            proc_bone: None,
        });
    }

    // Embedded textures (mstudiotexture_t = 80 bytes at 180/184)
    let num_tex = i32_at(mdl_bytes, 180).unwrap_or(0).clamp(0, 512) as usize;
    let tex_index = i32_at(mdl_bytes, 184).unwrap_or(0).max(0) as usize;
    let mut material_names = Vec::with_capacity(num_tex);
    let mut tex_dims = Vec::with_capacity(num_tex);
    let mut embedded_textures = Vec::with_capacity(num_tex);

    for t in 0..num_tex {
        let base = tex_index + t * 80;
        if base + 80 > mdl_bytes.len() {
            break;
        }
        let tname = read_fixed_cstr(&mdl_bytes[base..base + 64]);
        let tflags = i32_at(mdl_bytes, base + 64).unwrap_or(0);
        let tw = i32_at(mdl_bytes, base + 68).unwrap_or(1).max(1) as u32;
        let th = i32_at(mdl_bytes, base + 72).unwrap_or(1).max(1) as u32;
        let toff = i32_at(mdl_bytes, base + 76).unwrap_or(0).max(0) as usize;
        material_names.push(tname.clone());
        tex_dims.push((tw as f32, th as f32));

        let px_count = (tw as usize).saturating_mul(th as usize);
        let need = toff.saturating_add(px_count).saturating_add(768);
        if toff > 0 && need <= mdl_bytes.len() && px_count <= 4096 * 4096 {
            let indices = &mdl_bytes[toff..toff + px_count];
            let palette = &mdl_bytes[toff + px_count..toff + px_count + 768];
            let mut rgba = vec![255u8; px_count * 4];
            let masked = (tflags & 0x40) != 0;
            for (i, &idx) in indices.iter().enumerate() {
                let p = (idx as usize) * 3;
                let o = i * 4;
                if masked && idx == 255 {
                    rgba[o] = 0;
                    rgba[o + 1] = 0;
                    rgba[o + 2] = 0;
                    rgba[o + 3] = 0;
                } else {
                    rgba[o] = palette[p];
                    rgba[o + 1] = palette[p + 1];
                    rgba[o + 2] = palette[p + 2];
                    rgba[o + 3] = 255;
                }
            }
            embedded_textures.push((tname, tw, th, rgba));
        } else {
            embedded_textures.push((tname, 1, 1, vec![200, 200, 200, 255]));
        }
    }

    // Skin families (i16[num_skin_families][num_skin_ref])
    let num_skin_ref = i32_at(mdl_bytes, 192).unwrap_or(0).clamp(0, 512) as usize;
    let num_skin_fams = i32_at(mdl_bytes, 196).unwrap_or(0).clamp(0, 128) as usize;
    let skin_index = i32_at(mdl_bytes, 200).unwrap_or(0).max(0) as usize;
    let mut skins = Vec::with_capacity(num_skin_fams);
    for f in 0..num_skin_fams {
        let mut row = Vec::with_capacity(num_skin_ref);
        for r in 0..num_skin_ref {
            let sp = skin_index + (f * num_skin_ref + r) * 2;
            row.push(i16_at(mdl_bytes, sp).unwrap_or(r as i16));
        }
        skins.push(row);
    }

    // Bodyparts & Triangle Strip/Fan Mesh decoding
    let num_bp = i32_at(mdl_bytes, 204).unwrap_or(0).clamp(0, 128) as usize;
    let bp_index = i32_at(mdl_bytes, 208).unwrap_or(0).max(0) as usize;
    let mut vertices: Vec<MdlVertex> = Vec::new();
    let mut vertex_weights: Vec<MdlVertexWeight> = Vec::new();
    let mut submeshes: Vec<MdlSubMesh> = Vec::new();
    let mut bodyparts = Vec::with_capacity(num_bp);

    let xform_vec3 = |mat: &[[f32; 4]; 3], v: [f32; 3]| -> [f32; 3] {
        [
            mat[0][0] * v[0] + mat[0][1] * v[1] + mat[0][2] * v[2] + mat[0][3],
            mat[1][0] * v[0] + mat[1][1] * v[1] + mat[1][2] * v[2] + mat[1][3],
            mat[2][0] * v[0] + mat[2][1] * v[1] + mat[2][2] * v[2] + mat[2][3],
        ]
    };
    let xform_rot3 = |mat: &[[f32; 4]; 3], v: [f32; 3]| -> [f32; 3] {
        [
            mat[0][0] * v[0] + mat[0][1] * v[1] + mat[0][2] * v[2],
            mat[1][0] * v[0] + mat[1][1] * v[1] + mat[1][2] * v[2],
            mat[2][0] * v[0] + mat[2][1] * v[1] + mat[2][2] * v[2],
        ]
    };

    for bp in 0..num_bp {
        let bp_pos = bp_index + bp * 76;
        if bp_pos + 76 > mdl_bytes.len() {
            break;
        }
        let bp_name = read_fixed_cstr(&mdl_bytes[bp_pos..bp_pos + 64]);
        let num_models = i32_at(mdl_bytes, bp_pos + 64).unwrap_or(0).clamp(0, 128) as usize;
        let model_index = i32_at(mdl_bytes, bp_pos + 72).unwrap_or(0).max(0) as usize;
        let mut model_names = Vec::with_capacity(num_models);

        for m in 0..num_models {
            let m_pos = model_index + m * 112;
            if m_pos + 112 > mdl_bytes.len() {
                break;
            }
            let mname = read_fixed_cstr(&mdl_bytes[m_pos..m_pos + 64]);
            model_names.push(mname);

            let num_mesh = i32_at(mdl_bytes, m_pos + 72).unwrap_or(0).clamp(0, 512) as usize;
            let mesh_index = i32_at(mdl_bytes, m_pos + 76).unwrap_or(0).max(0) as usize;
            let num_verts = i32_at(mdl_bytes, m_pos + 80).unwrap_or(0).clamp(0, 65536) as usize;
            let vert_info_idx = i32_at(mdl_bytes, m_pos + 84).unwrap_or(0).max(0) as usize;
            let vert_idx = i32_at(mdl_bytes, m_pos + 88).unwrap_or(0).max(0) as usize;
            let num_norms = i32_at(mdl_bytes, m_pos + 92).unwrap_or(0).clamp(0, 65536) as usize;
            let norm_info_idx = i32_at(mdl_bytes, m_pos + 96).unwrap_or(0).max(0) as usize;
            let norm_idx = i32_at(mdl_bytes, m_pos + 100).unwrap_or(0).max(0) as usize;

            for mi in 0..num_mesh {
                let mp = mesh_index + mi * 20;
                if mp + 20 > mdl_bytes.len() {
                    break;
                }
                let tri_idx = i32_at(mdl_bytes, mp + 4).unwrap_or(0).max(0) as usize;
                let skinref = i32_at(mdl_bytes, mp + 8).unwrap_or(0);
                let mat_i = skins
                    .first()
                    .and_then(|row| row.get(skinref.max(0) as usize))
                    .map(|&mapped| mapped as i32)
                    .unwrap_or(skinref);
                let (tw, th) = tex_dims
                    .get(mat_i.max(0) as usize)
                    .copied()
                    .unwrap_or((1.0, 1.0));
                let inv_w = 1.0 / tw.max(1.0);
                let inv_h = 1.0 / th.max(1.0);

                let mut push_tri_vert = |vi: u16, ni: u16, s: i16, t: i16| -> u32 {
                    let v_i = (vi as usize).min(num_verts.saturating_sub(1));
                    let n_i = (ni as usize).min(num_norms.saturating_sub(1));
                    let v_bone = mdl_bytes
                        .get(vert_info_idx + v_i)
                        .copied()
                        .unwrap_or(0) as usize;
                    let n_bone = mdl_bytes
                        .get(norm_info_idx + n_i)
                        .copied()
                        .unwrap_or(0) as usize;
                    let vp = vert_idx + v_i * 12;
                    let raw_p = [
                        f32_at(mdl_bytes, vp).unwrap_or(0.0),
                        f32_at(mdl_bytes, vp + 4).unwrap_or(0.0),
                        f32_at(mdl_bytes, vp + 8).unwrap_or(0.0),
                    ];
                    let np = norm_idx + n_i * 12;
                    let raw_n = [
                        f32_at(mdl_bytes, np).unwrap_or(0.0),
                        f32_at(mdl_bytes, np + 4).unwrap_or(0.0),
                        f32_at(mdl_bytes, np + 8).unwrap_or(1.0),
                    ];
                    let world_p = if let Some(mat) = world_mats_src.get(v_bone) {
                        xform_vec3(mat, raw_p)
                    } else {
                        raw_p
                    };
                    let world_n = if let Some(mat) = world_mats_src.get(n_bone) {
                        xform_rot3(mat, raw_n)
                    } else {
                        raw_n
                    };
                    let idx_out = vertices.len() as u32;
                    vertices.push(MdlVertex {
                        pos: [world_p[0], world_p[2], -world_p[1]],
                        normal: [world_n[0], world_n[2], -world_n[1]],
                        uv: [(s as f32) * inv_w, (t as f32) * inv_h],
                    });
                    vertex_weights.push(MdlVertexWeight {
                        bones: [v_bone.min(255) as u8, 0, 0],
                        weights: [1.0, 0.0, 0.0],
                        num_bones: 1,
                    });
                    idx_out
                };

                let mut indices = Vec::new();
                let mut cur = tri_idx;
                for _ in 0..200_000 {
                    let Ok(cmd) = i16_at(mdl_bytes, cur) else { break };
                    cur += 2;
                    if cmd == 0 {
                        break;
                    }
                    let count = cmd.unsigned_abs() as usize;
                    if cur + count * 8 > mdl_bytes.len() {
                        break;
                    }
                    let mut strip_verts = Vec::with_capacity(count);
                    for _ in 0..count {
                        let vi = u16::from_le_bytes([mdl_bytes[cur], mdl_bytes[cur + 1]]);
                        let ni = u16::from_le_bytes([mdl_bytes[cur + 2], mdl_bytes[cur + 3]]);
                        let s = i16_at(mdl_bytes, cur + 4).unwrap_or(0);
                        let t = i16_at(mdl_bytes, cur + 6).unwrap_or(0);
                        cur += 8;
                        strip_verts.push(push_tri_vert(vi, ni, s, t));
                    }
                    if cmd > 0 {
                        for k in 0..strip_verts.len().saturating_sub(2) {
                            let (a, b, c) = (strip_verts[k], strip_verts[k + 1], strip_verts[k + 2]);
                            if k % 2 == 0 {
                                indices.extend_from_slice(&[a, c, b]);
                            } else {
                                indices.extend_from_slice(&[a, b, c]);
                            }
                        }
                    } else {
                        for k in 1..strip_verts.len().saturating_sub(1) {
                            indices.extend_from_slice(&[strip_verts[0], strip_verts[k + 1], strip_verts[k]]);
                        }
                    }
                }
                if !indices.is_empty() {
                    submeshes.push(MdlSubMesh {
                        material_index: skinref,
                        indices,
                        bodypart_idx: bp,
                        submodel_idx: m,
                    });
                }
            }
        }
        bodyparts.push(MdlBodyPartMeta {
            name: bp_name,
            model_names,
        });
    }

    let (vertex_cavity, mesh_stats) =
        crate::cpp_bridge::analyze_baked_model_geometry(&vertices, &submeshes);
    let mut ext = MdlExtendedInfo::default();
    ext.vertex_cavity = vertex_cavity;
    ext.mesh_stats = mesh_stats;

    Ok(BakedModel {
        name: model_name,
        vertices,
        vertex_weights,
        bones,
        meshes: submeshes,
        material_names,
        material_dirs: Vec::new(),
        skins,
        hull_min,
        hull_max,
        lod_count: 1,
        vtx_version: 0,
        mdl_version: version,
        include_models: Vec::new(),
        eyeballs: Vec::new(),
        flex_descs: Vec::new(),
        flex_controllers: Vec::new(),
        flex_rules: Vec::new(),
        flex_morphs: Vec::new(),
        bodyparts,
        embedded_textures,
        ext,
    })
}

fn f16_bits_to_f32(h: u16) -> f32 {
    let sign = ((h as u32) & 0x8000) << 16;
    let exp = ((h as u32) >> 10) & 0x1F;
    let mant = (h as u32) & 0x03FF;
    let bits = if exp == 0 {
        if mant == 0 {
            sign
        } else {
            let mut m = mant;
            let mut e = 127i32 - 14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03FF;
            sign | ((e as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        sign | 0x7F80_0000 | (mant << 13)
    } else {
        sign | (((exp + (127 - 15)) << 23) | (mant << 13))
    };
    let v = f32::from_bits(bits);
    if v.is_finite() { v } else { 0.0 }
}

fn read_vvd_vertex(bytes: &[u8], off: usize) -> Result<(MdlVertex, MdlVertexWeight)> {
    if off + 48 > bytes.len() {
        return Err(VpkError::InvalidFormat("VVD vertex out of bounds".into()));
    }
    let w0 = f32_at(bytes, off)?;
    let w1 = f32_at(bytes, off + 4)?;
    let w2 = f32_at(bytes, off + 8)?;
    let b0 = bytes[off + 12];
    let b1 = bytes[off + 13];
    let b2 = bytes[off + 14];
    let num_bones = bytes[off + 15].min(3);
    // Convert Source Z-up (X right/forward, Y left, Z up) to Y-up (X, Z, -Y)
    let sx = f32_at(bytes, off + 16)?;
    let sy = f32_at(bytes, off + 20)?;
    let sz = f32_at(bytes, off + 24)?;
    let nx = f32_at(bytes, off + 28)?;
    let ny = f32_at(bytes, off + 32)?;
    let nz = f32_at(bytes, off + 36)?;
    let u = f32_at(bytes, off + 40)?;
    let v = f32_at(bytes, off + 44)?;
    Ok((
        MdlVertex {
            pos: [sx, sz, -sy],
            normal: [nx, nz, -ny],
            uv: [u, v],
        },
        MdlVertexWeight {
            bones: [b0, b1, b2],
            weights: [w0, w1, w2],
            num_bones,
        },
    ))
}

/// Maps common Source Engine character skeleton conventions (`ValveBiped.Bip01_*` for HL2/L4D2/GMod
/// and `bip_*` for TF2/SFM) to canonical anatomical joint slots so native animations cross-retarget cleanly.
fn find_anim_bone_match(tb_name: &str, anim_bones: &[StudioAnimBone]) -> Option<usize> {
    if let Some(idx) = anim_bones.iter().position(|ab| ab.name.eq_ignore_ascii_case(tb_name)) {
        return Some(idx);
    }
    let canon = canonical_biped_slot(tb_name)?;
    if let Some(idx) = anim_bones
        .iter()
        .position(|ab| canonical_biped_slot(&ab.name) == Some(canon))
    {
        return Some(idx);
    }
    let fallback_slot = match canon {
        "chest" => Some("spine2"),
        "neck0" => Some("chest"),
        "neck1" => Some("neck"),
        "neck" => Some("neck1"),
        _ => None,
    }?;
    anim_bones
        .iter()
        .position(|ab| canonical_biped_slot(&ab.name) == Some(fallback_slot))
}

fn compute_upright_align_rot_src(mats: &[[[f32; 4]; 3]], bone_names: &[&str]) -> [[f32; 3]; 3] {
    let find = |pats: &[&str]| -> Option<[f32; 3]> {
        for p in pats {
            if let Some(idx) = bone_names
                .iter()
                .position(|n| n.to_ascii_lowercase().contains(p))
            {
                let m = &mats[idx];
                return Some([m[0][3], m[1][3], m[2][3]]);
            }
        }
        None
    };
    let head = find(&["head", "bip_head"]);
    let foot = find(&["l_foot", "foot_l", "r_foot", "foot_r", "pelvis", "bip_pelvis"]);
    let Some((hp, fp)) = head.zip(foot) else {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    };
    let vx = hp[0] - fp[0];
    let vy = hp[1] - fp[1];
    let vz = hp[2] - fp[2];
    if vy.abs() > vz.abs() * 1.25 && vy.abs() > 8.0 {
        if vy > 0.0 {
            // Horizontal Maya bind pose lying along +Y_src -> rotate +90 deg around +X_src to stand +Z_src
            [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]
        } else {
            [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]
        }
    } else if vx.abs() > vz.abs() * 1.25 && vx.abs() > 8.0 {
        if vx > 0.0 {
            [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]
        } else {
            [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]
        }
    } else {
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    }
}

fn measure_leg_height_src(
    mats: &[[[f32; 4]; 3]],
    bone_names: &[&str],
    pelvis_idx: usize,
) -> Option<f32> {
    let pz = mats.get(pelvis_idx)?[2][3];
    let mut min_foot_z: Option<f32> = None;
    for (idx, name) in bone_names.iter().enumerate() {
        let low = name.to_ascii_lowercase();
        if low.contains("foot") && !low.contains("attach") {
            let fz = mats[idx][2][3];
            min_foot_z = Some(min_foot_z.map_or(fz, |cur| cur.min(fz)));
        }
    }
    let fz = min_foot_z?;
    let h = pz - fz;
    if h > 6.0 { Some(h) } else { None }
}

fn canonical_biped_slot(name: &str) -> Option<&'static str> {
    let low = name.trim().to_ascii_lowercase();
    if low.contains("helper") || low.contains("twist") || low.contains("jiggle") || low.contains("attach") {
        return None;
    }
    let clean = low
        .strip_prefix("valvebiped.")
        .unwrap_or(&low);
    match clean {
        "bip01_pelvis" | "bip_pelvis" => Some("pelvis"),
        "bip01_spine" | "bip01_spine0" | "bip_spine_0" => Some("spine0"),
        "bip01_spine1" | "bip_spine_1" => Some("spine1"),
        "bip01_spine2" | "bip_spine_2" => Some("spine2"),
        "bip01_spine3" | "bip01_spine4" | "bip_spine_3" => Some("chest"),
        "bip_spine_4" => Some("neck0"),
        "bip01_neck0" | "bip01_neck1" | "bip01_neck" | "bip_neck" | "bip_neck_0" => Some("neck"),
        "bip_neck_1" => Some("neck1"),
        "bip01_head1" | "bip01_head" | "bip_head" => Some("head"),
        "bip01_l_clavicle" | "bip_collar_l" => Some("l_clavicle"),
        "bip01_l_upperarm" | "bip_upperarm_l" => Some("l_upperarm"),
        "bip01_l_forearm" | "bip_lowerarm_l" => Some("l_forearm"),
        "bip01_l_hand" | "bip_hand_l" => Some("l_hand"),
        "bip01_r_clavicle" | "bip_collar_r" => Some("r_clavicle"),
        "bip01_r_upperarm" | "bip_upperarm_r" => Some("r_upperarm"),
        "bip01_r_forearm" | "bip_lowerarm_r" => Some("r_forearm"),
        "bip01_r_hand" | "bip_hand_r" => Some("r_hand"),
        "bip01_l_thigh" | "bip_hip_l" => Some("l_thigh"),
        "bip01_l_calf" | "bip_knee_l" => Some("l_calf"),
        "bip01_l_foot" | "bip_foot_l" => Some("l_foot"),
        "bip01_l_toe0" | "bip01_l_toe" | "bip_toe_l" => Some("l_toe"),
        "bip01_r_thigh" | "bip_hip_r" => Some("r_thigh"),
        "bip01_r_calf" | "bip_knee_r" => Some("r_calf"),
        "bip01_r_foot" | "bip_foot_r" => Some("r_foot"),
        "bip01_r_toe0" | "bip01_r_toe" | "bip_toe_r" => Some("r_toe"),
        "bip01_l_finger0" | "bip_thumb_0_l" => Some("l_thumb0"),
        "bip01_l_finger01" | "bip_thumb_1_l" => Some("l_thumb1"),
        "bip01_l_finger02" | "bip_thumb_2_l" => Some("l_thumb2"),
        "bip01_l_finger1" | "bip_index_0_l" => Some("l_index0"),
        "bip01_l_finger11" | "bip_index_1_l" => Some("l_index1"),
        "bip01_l_finger12" | "bip_index_2_l" => Some("l_index2"),
        "bip01_l_finger2" | "bip_middle_0_l" => Some("l_middle0"),
        "bip01_l_finger21" | "bip_middle_1_l" => Some("l_middle1"),
        "bip01_l_finger22" | "bip_middle_2_l" => Some("l_middle2"),
        "bip01_l_finger3" | "bip_ring_0_l" => Some("l_ring0"),
        "bip01_l_finger31" | "bip_ring_1_l" => Some("l_ring1"),
        "bip01_l_finger32" | "bip_ring_2_l" => Some("l_ring2"),
        "bip01_l_finger4" | "bip_pinky_0_l" => Some("l_pinky0"),
        "bip01_l_finger41" | "bip_pinky_1_l" => Some("l_pinky1"),
        "bip01_l_finger42" | "bip_pinky_2_l" => Some("l_pinky2"),
        "bip01_r_finger0" | "bip_thumb_0_r" => Some("r_thumb0"),
        "bip01_r_finger01" | "bip_thumb_1_r" => Some("r_thumb1"),
        "bip01_r_finger02" | "bip_thumb_2_r" => Some("r_thumb2"),
        "bip01_r_finger1" | "bip_index_0_r" => Some("r_index0"),
        "bip01_r_finger11" | "bip_index_1_r" => Some("r_index1"),
        "bip01_r_finger12" | "bip_index_2_r" => Some("r_index2"),
        "bip01_r_finger2" | "bip_middle_0_r" => Some("r_middle0"),
        "bip01_r_finger21" | "bip_middle_1_r" => Some("r_middle1"),
        "bip01_r_finger22" | "bip_middle_2_r" => Some("r_middle2"),
        "bip01_r_finger3" | "bip_ring_0_r" => Some("r_ring0"),
        "bip01_r_finger31" | "bip_ring_1_r" => Some("r_ring1"),
        "bip01_r_finger32" | "bip_ring_2_r" => Some("r_ring2"),
        "bip01_r_finger4" | "bip_pinky_0_r" => Some("r_pinky0"),
        "bip01_r_finger41" | "bip_pinky_1_r" => Some("r_pinky1"),
        "bip01_r_finger42" | "bip_pinky_2_r" => Some("r_pinky2"),
        _ => None,
    }
}

fn identity_3x4() -> [[f32; 4]; 3] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]
}

fn invert_3x4(m: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let a = m[0][0];
    let b = m[0][1];
    let c = m[0][2];
    let d = m[1][0];
    let e = m[1][1];
    let f = m[1][2];
    let g = m[2][0];
    let h = m[2][1];
    let i = m[2][2];

    let c00 = e * i - f * h;
    let c01 = -(d * i - f * g);
    let c02 = d * h - e * g;
    let det = a * c00 + b * c01 + c * c02;
    if !det.is_finite() || det.abs() < 1e-8 {
        return identity_3x4();
    }
    let inv_det = 1.0 / det;
    let r = [
        [
            c00 * inv_det,
            -(b * i - c * h) * inv_det,
            (b * f - c * e) * inv_det,
        ],
        [
            c01 * inv_det,
            (a * i - c * g) * inv_det,
            -(a * f - c * d) * inv_det,
        ],
        [
            c02 * inv_det,
            -(a * h - b * g) * inv_det,
            (a * e - b * d) * inv_det,
        ],
    ];
    let tx = m[0][3];
    let ty = m[1][3];
    let tz = m[2][3];
    [
        [
            r[0][0],
            r[0][1],
            r[0][2],
            -(r[0][0] * tx + r[0][1] * ty + r[0][2] * tz),
        ],
        [
            r[1][0],
            r[1][1],
            r[1][2],
            -(r[1][0] * tx + r[1][1] * ty + r[1][2] * tz),
        ],
        [
            r[2][0],
            r[2][1],
            r[2][2],
            -(r[2][0] * tx + r[2][1] * ty + r[2][2] * tz),
        ],
    ]
}

fn mul_3x4(a: [[f32; 4]; 3], b: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let mut out = [[0.0f32; 4]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
        out[r][3] = a[r][0] * b[0][3] + a[r][1] * b[1][3] + a[r][2] * b[2][3] + a[r][3];
    }
    out
}

fn euler_deg_to_3x4(deg: [f32; 3]) -> [[f32; 4]; 3] {
    let (sx, cx) = deg[0].to_radians().sin_cos();
    let (sy, cy) = deg[1].to_radians().sin_cos();
    let (sz, cz) = deg[2].to_radians().sin_cos();
    // Intrinsic Z * Y * X rotation
    [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx, 0.0],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx, 0.0],
        [-sy, cy * sx, cy * cx, 0.0],
    ]
}

fn mul_point_3x4(m: &[[f32; 4]; 3], p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn mul_vec_3x4(m: &[[f32; 4]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

fn yup_mat3_to_src(r: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    // Basis change Y-up <-> Source Z-up: p_yup = B * p_src = [x, z, -y], p_src = B^T * p_yup = [x, -z, y]
    let map_v = |v: [f32; 3]| -> [f32; 3] { [v[0], -v[2], v[1]] };
    let e0 = map_v([r[0][0], r[1][0], r[2][0]]); // col 0 of R_yup mapped back to src (Wait: R * B(e_src))
    let _ = e0;
    // Direct conjugation B^T * R_yup * B where B cols are [1,0,0], [0,0,-1], [0,1,0]
    let rx = |row: usize| -> [f32; 3] {
        [r[row][0], -r[row][2], r[row][1]]
    };
    let a = rx(0);
    let b = rx(2);
    let c = rx(1);
    [
        [a[0], a[1], a[2]],
        [-b[0], -b[1], -b[2]],
        [c[0], c[1], c[2]],
    ]
}

fn mul_left_rot3_3x4(r: [[f32; 3]; 3], m: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let mut out = m;
    for row in 0..3 {
        for col in 0..3 {
            out[row][col] = r[row][0] * m[0][col] + r[row][1] * m[1][col] + r[row][2] * m[2][col];
        }
    }
    out
}

fn mul_left_full3_3x4(r: [[f32; 3]; 3], m: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let mut out = [[0.0f32; 4]; 3];
    for row in 0..3 {
        for col in 0..4 {
            out[row][col] = r[row][0] * m[0][col] + r[row][1] * m[1][col] + r[row][2] * m[2][col];
        }
    }
    out
}

fn detect_strip_group_stride(vtx_bytes: &[u8], sg_base: usize, num_sg: usize, mdl_version: i32) -> usize {
    if mdl_version < 49 {
        return 25;
    }
    if num_sg <= 1 {
        return 25;
    }
    let check_sg = |stride: usize| -> bool {
        let sg1 = sg_base + stride;
        if sg1 + stride > vtx_bytes.len() {
            return false;
        }
        let nv = i32_at(vtx_bytes, sg1).unwrap_or(-1);
        let vo = i32_at(vtx_bytes, sg1 + 4).unwrap_or(-1);
        let ni = i32_at(vtx_bytes, sg1 + 8).unwrap_or(-1);
        let io = i32_at(vtx_bytes, sg1 + 12).unwrap_or(-1);
        let ns = i32_at(vtx_bytes, sg1 + 16).unwrap_or(-1);
        let so = i32_at(vtx_bytes, sg1 + 20).unwrap_or(-1);
        let flags = vtx_bytes[sg1 + 24];
        nv > 0
            && nv < 200_000
            && ni > 0
            && ns > 0
            && ns < 50_000
            && vo > 0
            && io > 0
            && so > 0
            && flags <= 0x0F
            && (sg1 as isize + vo as isize) < vtx_bytes.len() as isize
            && (sg1 as isize + io as isize) < vtx_bytes.len() as isize
            && (sg1 as isize + so as isize) < vtx_bytes.len() as isize
    };
    if check_sg(33) && !check_sg(25) {
        33
    } else if check_sg(25) && !check_sg(33) {
        25
    } else if check_sg(33) {
        33
    } else {
        25
    }
}

fn detect_strip_stride(vtx_bytes: &[u8], sg_base: usize, sg_stride: usize) -> usize {
    if sg_stride == 33 {
        return 35;
    }
    let ns = i32_at(vtx_bytes, sg_base + 16).unwrap_or(0);
    if ns > 1 {
        let so = i32_at(vtx_bytes, sg_base + 20).unwrap_or(0);
        let sp = (sg_base as isize + so as isize).max(0) as usize;
        if sp + 35 * 2 <= vtx_bytes.len() {
            let ni27 = i32_at(vtx_bytes, sp + 27).unwrap_or(-1);
            let fl27 = vtx_bytes[sp + 27 + 18];
            let ni35 = i32_at(vtx_bytes, sp + 35).unwrap_or(-1);
            let fl35 = vtx_bytes[sp + 35 + 18];
            if !(ni27 > 0 && ni27 < 200_000 && fl27 <= 0x0F)
                && (ni35 > 0 && ni35 < 200_000 && fl35 <= 0x0F)
            {
                return 35;
            }
        }
    }
    27
}

fn i32_at(bytes: &[u8], off: usize) -> Result<i32> {
    if off + 4 > bytes.len() {
        return Err(VpkError::InvalidFormat("Unexpected EOF reading i32".into()));
    }
    Ok(i32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()))
}

fn i16_at(bytes: &[u8], off: usize) -> Result<i16> {
    if off + 2 > bytes.len() {
        return Err(VpkError::InvalidFormat("Unexpected EOF reading i16".into()));
    }
    Ok(i16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()))
}

fn f32_at(bytes: &[u8], off: usize) -> Result<f32> {
    if off + 4 > bytes.len() {
        return Err(VpkError::InvalidFormat("Unexpected EOF reading f32".into()));
    }
    Ok(f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()))
}

fn read_fixed_cstr(slice: &[u8]) -> String {
    let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..nul]).into_owned()
}

fn read_cstr_at(bytes: &[u8], off: usize) -> String {
    if off >= bytes.len() {
        return String::new();
    }
    let nul = bytes[off..].iter().position(|&b| b == 0).unwrap_or(bytes.len() - off);
    String::from_utf8_lossy(&bytes[off..off + nul]).into_owned()
}

fn u16_at(bytes: &[u8], off: usize) -> Option<u16> {
    if off + 2 > bytes.len() {
        None
    } else {
        Some(u16::from_le_bytes([bytes[off], bytes[off + 1]]))
    }
}

fn quat_pos_to_3x4(q: [f32; 4], pos: [f32; 3]) -> [[f32; 4]; 3] {
    let [qx, qy, qz, qw] = q;
    let x2 = qx + qx;
    let y2 = qy + qy;
    let z2 = qz + qz;
    let xx = qx * x2;
    let xy = qx * y2;
    let xz = qx * z2;
    let yy = qy * y2;
    let yz = qy * z2;
    let zz = qz * z2;
    let wx = qw * x2;
    let wy = qw * y2;
    let wz = qw * z2;
    [
        [1.0 - (yy + zz), xy - wz, xz + wy, pos[0]],
        [xy + wz, 1.0 - (xx + zz), yz - wx, pos[1]],
        [xz - wy, yz + wx, 1.0 - (xx + yy), pos[2]],
    ]
}

fn quat_slerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if dot > 0.9995 {
        let r = [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ];
        let len = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]).sqrt().max(1e-6);
        return [r[0] / len, r[1] / len, r[2] / len, r[3] / len];
    }
    let theta_0 = dot.clamp(-1.0, 1.0).acos();
    let theta = theta_0 * t;
    let sin_theta = theta.sin();
    let sin_theta_0 = theta_0.sin().max(1e-6);
    let s0 = theta.cos() - dot * sin_theta / sin_theta_0;
    let s1 = sin_theta / sin_theta_0;
    [
        s0 * a[0] + s1 * b[0],
        s0 * a[1] + s1 * b[1],
        s0 * a[2] + s1 * b[2],
        s0 * a[3] + s1 * b[3],
    ]
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = (bits >> 10) & 0x1F;
    let mant = (bits & 0x03FF) as u32;
    if exp == 0 {
        if mant == 0 {
            f32::from_bits(sign)
        } else {
            let val = (mant as f32) / 1024.0 * (1.0 / 16384.0);
            if sign != 0 { -val } else { val }
        }
    } else if exp == 31 {
        let f = 65504.0;
        if sign != 0 { -f } else { f }
    } else {
        let new_exp = ((exp as u32) + 127 - 15) << 23;
        f32::from_bits(sign | new_exp | (mant << 13))
    }
}

fn decode_quat48s(bytes: &[u8], off: usize) -> Option<[f32; 4]> {
    let u0 = u16_at(bytes, off)?;
    let u1 = u16_at(bytes, off + 2)?;
    let u2 = u16_at(bytes, off + 4)?;
    let val = (((u0 >> 15) as usize) << 2) | (((u1 >> 15) as usize) << 1) | ((u2 >> 15) as usize);
    let m = ((val >> 1) + 3) & 3;
    let sgn = if (val & 1) != 0 { -1.0_f32 } else { 1.0_f32 };
    let a = (((u0 & 0x7FFF) as i32) - 16384) as f32 * (1.0 / 23170.5);
    let b = (((u1 & 0x7FFF) as i32) - 16384) as f32 * (1.0 / 23170.5);
    let c = (((u2 & 0x7FFF) as i32) - 16384) as f32 * (1.0 / 23170.5);
    let d = sgn * (1.0 - a * a - b * b - c * c).max(0.0).sqrt();
    let mut q = [0.0_f32; 4];
    q[m] = d;
    q[(m + 1) & 3] = a;
    q[(m + 2) & 3] = b;
    q[(m + 3) & 3] = c;
    Some(q)
}

fn decode_vec48(bytes: &[u8], off: usize) -> Option<[f32; 3]> {
    Some([
        f16_to_f32(u16_at(bytes, off)?),
        f16_to_f32(u16_at(bytes, off + 2)?),
        f16_to_f32(u16_at(bytes, off + 4)?),
    ])
}

fn mul_quat(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn norm_quat(q: [f32; 4]) -> [f32; 4] {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l > 1e-6 {
        [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Source `AngleQuaternion(RadianEuler, Quaternion)` matching `mathlib_base.cpp`.
fn angle_quaternion(angles: [f32; 3]) -> [f32; 4] {
    let (sy, cy) = (angles[2] * 0.5).sin_cos();
    let (sp, cp) = (angles[1] * 0.5).sin_cos();
    let (sr, cr) = (angles[0] * 0.5).sin_cos();
    let srcp = sr * cp;
    let crsp = cr * sp;
    let crcp = cr * cp;
    let srsp = sr * sp;
    norm_quat([
        srcp * cy - crsp * sy,
        crsp * cy + srcp * sy,
        crcp * sy - srsp * cy,
        crcp * cy + srsp * sy,
    ])
}

/// Source `Quaternion48` (16:16:15:1) used by classic RLE `STUDIO_ANIM_RAWROT` via C++17.
fn decode_quat48_rle(bytes: &[u8], off: usize) -> Option<[f32; 4]> {
    crate::cpp_bridge::decode_quat48_rle(bytes, off)
}

/// Source `Quaternion64` (21:21:21:1) used by classic RLE `STUDIO_ANIM_RAWROT2` via C++17.
fn decode_quat64_rle(bytes: &[u8], off: usize) -> Option<[f32; 4]> {
    crate::cpp_bridge::decode_quat64_rle(bytes, off)
}

/// Source `ExtractAnimValue` for `mstudioanimvalue_t` RLE runs via C++17.
fn extract_anim_value(src: &[u8], ptr: usize, k: i32, scale: f32) -> f32 {
    crate::cpp_bridge::extract_anim_value(src, ptr, k, scale)
}

#[derive(Debug, Clone)]
pub struct StudioAnimBone {
    pub name: String,
    pub parent: i32,
    pub default_pos: [f32; 3],
    pub default_quat: [f32; 4],
    pub default_rot: [f32; 3],
    pub pos_scale: [f32; 3],
    pub rot_scale: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct StudioAnimSection {
    pub anim_block: i32,
    pub anim_index: i32,
}

#[derive(Debug, Clone, Default)]
pub struct StudioAnimEvent {
    pub cycle: f32,
    pub event_id: i32,
    pub name: String,
    pub options: String,
}

#[derive(Debug, Clone, Default)]
pub struct StudioAutoLayer {
    pub seq_index: i16,
    pub pose_index: i16,
    pub flags: i32,
    pub start: f32,
    pub peak: f32,
    pub tail: f32,
    pub end: f32,
}

#[derive(Debug, Clone, Default)]
pub struct StudioSeqMeta {
    pub name: String,
    pub activity_name: String,
    pub flags: i32,
    pub groupsize: [i32; 2],
    pub param_index: [i32; 2],
    pub param_start: [f32; 2],
    pub param_end: [f32; 2],
    pub blend_anims: Vec<i16>,
    pub events: Vec<StudioAnimEvent>,
    pub autolayers: Vec<StudioAutoLayer>,
}

#[derive(Debug, Clone, Default)]
pub struct StudioAnimDesc {
    pub desc_offset: usize,
    pub name: String,
    pub fps: f32,
    pub flags: i32,
    pub num_frames: i32,
    pub anim_block: i32,
    pub anim_index: i32,
    pub section_frames: i32,
    pub sections: Vec<StudioAnimSection>,
}

#[derive(Debug, Clone, Default)]
pub struct StudioAnimLib {
    pub bones: Vec<StudioAnimBone>,
    pub anim_blocks: Vec<(i32, i32)>,
    pub anims: Vec<StudioAnimDesc>,
    pub anim_block_name: String,
    pub pose_params: Vec<MdlPoseParam>,
    pub sequences: Vec<StudioSeqMeta>,
}

impl StudioAnimLib {
    /// Parses bone table, animblock offsets, and local `mstudioanimdesc_t` entries from an MDL
    /// (such as L4D2 `models/survivors/anim_mechanic.mdl`).
    pub fn parse(mdl_bytes: &[u8]) -> Result<Self> {
        if mdl_bytes.len() < 0x168 || &mdl_bytes[0..4] != b"IDST" {
            return Err(VpkError::InvalidFormat("Invalid MDL animation header".into()));
        }
        let ab_name_off = i32_at(mdl_bytes, 0x15C).unwrap_or(0);
        let anim_block_name = if ab_name_off > 0 && (ab_name_off as usize) < mdl_bytes.len() {
            read_cstr_at(mdl_bytes, ab_name_off as usize)
        } else {
            String::new()
        };
        let num_bones = i32_at(mdl_bytes, 0x9C).unwrap_or(0).clamp(0, 1024) as usize;
        let bone_index = i32_at(mdl_bytes, 0xA0).unwrap_or(0).max(0) as usize;
        let mut bones = Vec::with_capacity(num_bones);
        for i in 0..num_bones {
            let base = bone_index + i * 216;
            if base + 0x60 > mdl_bytes.len() {
                break;
            }
            let sz_name_off = i32_at(mdl_bytes, base)?;
            let name_pos = (base as isize + sz_name_off as isize).max(0) as usize;
            let name = read_cstr_at(mdl_bytes, name_pos);
            let parent = i32_at(mdl_bytes, base + 4)?;
            let default_pos = [
                f32_at(mdl_bytes, base + 0x20)?,
                f32_at(mdl_bytes, base + 0x24)?,
                f32_at(mdl_bytes, base + 0x28)?,
            ];
            let default_quat = [
                f32_at(mdl_bytes, base + 0x2C)?,
                f32_at(mdl_bytes, base + 0x30)?,
                f32_at(mdl_bytes, base + 0x34)?,
                f32_at(mdl_bytes, base + 0x38)?,
            ];
            let default_rot = [
                f32_at(mdl_bytes, base + 0x3C)?,
                f32_at(mdl_bytes, base + 0x40)?,
                f32_at(mdl_bytes, base + 0x44)?,
            ];
            let pos_scale = [
                f32_at(mdl_bytes, base + 0x48)?,
                f32_at(mdl_bytes, base + 0x4C)?,
                f32_at(mdl_bytes, base + 0x50)?,
            ];
            let rot_scale = [
                f32_at(mdl_bytes, base + 0x54)?,
                f32_at(mdl_bytes, base + 0x58)?,
                f32_at(mdl_bytes, base + 0x5C)?,
            ];
            bones.push(StudioAnimBone {
                name,
                parent,
                default_pos,
                default_quat,
                default_rot,
                pos_scale,
                rot_scale,
            });
        }

        let num_blocks = i32_at(mdl_bytes, 0x160).unwrap_or(0).clamp(0, 8192) as usize;
        let block_idx = i32_at(mdl_bytes, 0x164).unwrap_or(0).max(0) as usize;
        let mut anim_blocks = Vec::with_capacity(num_blocks);
        for i in 0..num_blocks {
            let bo = block_idx + i * 8;
            if bo + 8 > mdl_bytes.len() {
                break;
            }
            anim_blocks.push((i32_at(mdl_bytes, bo)?, i32_at(mdl_bytes, bo + 4)?));
        }

        let num_anims = i32_at(mdl_bytes, 0xB4).unwrap_or(0).clamp(0, 16384) as usize;
        let anim_desc_idx = i32_at(mdl_bytes, 0xB8).unwrap_or(0).max(0) as usize;
        let mut anims = Vec::with_capacity(num_anims);
        for a in 0..num_anims {
            let off = anim_desc_idx + a * 100;
            if off + 100 > mdl_bytes.len() {
                break;
            }
            let sz_name = i32_at(mdl_bytes, off + 4)?;
            let np = (off as isize + sz_name as isize).max(0) as usize;
            let name = read_cstr_at(mdl_bytes, np);
            let fps = f32_at(mdl_bytes, off + 8)?;
            let flags = i32_at(mdl_bytes, off + 12)?;
            let num_frames = i32_at(mdl_bytes, off + 16)?;
            let anim_block = i32_at(mdl_bytes, off + 52)?;
            let anim_index = i32_at(mdl_bytes, off + 56)?;
            let sec_index = i32_at(mdl_bytes, off + 80)?;
            let sec_frames = i32_at(mdl_bytes, off + 84)?;
            let mut sections = Vec::new();
            if sec_frames > 0 && sec_index != 0 {
                let sec_count = ((num_frames.max(1) / sec_frames) + 2) as usize;
                let sec_base = (off as isize + sec_index as isize).max(0) as usize;
                for s in 0..sec_count {
                    let sp = sec_base + s * 8;
                    if sp + 8 > mdl_bytes.len() {
                        break;
                    }
                    sections.push(StudioAnimSection {
                        anim_block: i32_at(mdl_bytes, sp)?,
                        anim_index: i32_at(mdl_bytes, sp + 4)?,
                    });
                }
            }
            anims.push(StudioAnimDesc {
                desc_offset: off,
                name,
                fps,
                flags,
                num_frames,
                anim_block,
                anim_index,
                section_frames: sec_frames,
                sections,
            });
        }

        // Parse Pose Parameters (0x12C/0x130) and Local Sequences (0xBC/0xC0) for blend & events
        let mut pose_params = Vec::new();
        if mdl_bytes.len() >= 0x134 {
            let num_pp = i32_at(mdl_bytes, 0x12C).unwrap_or(0).clamp(0, 128) as usize;
            let pp_idx = i32_at(mdl_bytes, 0x130).unwrap_or(0).max(0) as usize;
            for pi in 0..num_pp {
                let po = pp_idx + pi * 20;
                if po + 20 > mdl_bytes.len() {
                    break;
                }
                let sz = i32_at(mdl_bytes, po).unwrap_or(0);
                let pname = if sz != 0 {
                    read_cstr_at(mdl_bytes, (po as isize + sz as isize).max(0) as usize)
                } else {
                    format!("pose_{pi}")
                };
                pose_params.push(MdlPoseParam {
                    name: pname,
                    flags: i32_at(mdl_bytes, po + 4).unwrap_or(0),
                    start: f32_at(mdl_bytes, po + 8).unwrap_or(0.0),
                    end: f32_at(mdl_bytes, po + 12).unwrap_or(1.0),
                    loop_range: f32_at(mdl_bytes, po + 16).unwrap_or(0.0),
                });
            }
        }

        let num_seqs = i32_at(mdl_bytes, 0xBC).unwrap_or(0).clamp(0, 8192) as usize;
        let seq_idx = i32_at(mdl_bytes, 0xC0).unwrap_or(0).max(0) as usize;
        let mut sequences = Vec::with_capacity(num_seqs);
        for si in 0..num_seqs {
            let so = seq_idx + si * 212;
            if so + 212 > mdl_bytes.len() {
                break;
            }
            let sz_lbl = i32_at(mdl_bytes, so + 4).unwrap_or(0);
            let sname = if sz_lbl != 0 {
                read_cstr_at(mdl_bytes, (so as isize + sz_lbl as isize).max(0) as usize)
            } else {
                format!("seq_{si}")
            };
            let sz_act = i32_at(mdl_bytes, so + 8).unwrap_or(0);
            let activity_name = if sz_act != 0 {
                read_cstr_at(mdl_bytes, (so as isize + sz_act as isize).max(0) as usize)
            } else {
                String::new()
            };
            let sflags = i32_at(mdl_bytes, so + 12).unwrap_or(0);
            let numevents = i32_at(mdl_bytes, so + 24).unwrap_or(0).clamp(0, 256) as usize;
            let eventindex = i32_at(mdl_bytes, so + 28).unwrap_or(0);
            let animindexindex = i32_at(mdl_bytes, so + 60).unwrap_or(0);
            let gs0 = i32_at(mdl_bytes, so + 68).unwrap_or(1).max(1);
            let gs1 = i32_at(mdl_bytes, so + 72).unwrap_or(1).max(1);
            let param_index = [
                i32_at(mdl_bytes, so + 76).unwrap_or(-1),
                i32_at(mdl_bytes, so + 80).unwrap_or(-1),
            ];
            let param_start = [
                f32_at(mdl_bytes, so + 84).unwrap_or(0.0),
                f32_at(mdl_bytes, so + 88).unwrap_or(0.0),
            ];
            let param_end = [
                f32_at(mdl_bytes, so + 92).unwrap_or(1.0),
                f32_at(mdl_bytes, so + 96).unwrap_or(1.0),
            ];

            let blend_count = (gs0 as usize).saturating_mul(gs1 as usize).min(256);
            let mut blend_anims = Vec::with_capacity(blend_count);
            if animindexindex != 0 {
                let ab = (so as isize + animindexindex as isize).max(0) as usize;
                for bi in 0..blend_count {
                    if let Ok(idx) = i16_at(mdl_bytes, ab + bi * 2) {
                        blend_anims.push(idx);
                    }
                }
            }

            let mut events = Vec::with_capacity(numevents);
            if eventindex != 0 {
                let eb = (so as isize + eventindex as isize).max(0) as usize;
                for ei in 0..numevents {
                    let eo = eb + ei * 80;
                    if eo + 80 > mdl_bytes.len() {
                        break;
                    }
                    let cycle = f32_at(mdl_bytes, eo).unwrap_or(0.0);
                    let event_id = i32_at(mdl_bytes, eo + 4).unwrap_or(0);
                    let options = read_fixed_cstr(&mdl_bytes[eo + 12..eo + 76]);
                    let sz_ev = i32_at(mdl_bytes, eo + 76).unwrap_or(0);
                    let ev_name = if sz_ev != 0 {
                        read_cstr_at(mdl_bytes, (eo as isize + sz_ev as isize).max(0) as usize)
                    } else {
                        format!("EV_{event_id}")
                    };
                    events.push(StudioAnimEvent {
                        cycle,
                        event_id,
                        name: ev_name,
                        options,
                    });
                }
            }

            let num_al = i32_at(mdl_bytes, so + 156).unwrap_or(0).clamp(0, 64) as usize;
            let al_idx = i32_at(mdl_bytes, so + 160).unwrap_or(0);
            let mut autolayers = Vec::with_capacity(num_al);
            if al_idx != 0 {
                let alb = (so as isize + al_idx as isize).max(0) as usize;
                for li in 0..num_al {
                    let lo = alb + li * 24;
                    if lo + 24 > mdl_bytes.len() {
                        break;
                    }
                    autolayers.push(StudioAutoLayer {
                        seq_index: i16_at(mdl_bytes, lo).unwrap_or(-1),
                        pose_index: i16_at(mdl_bytes, lo + 2).unwrap_or(-1),
                        flags: i32_at(mdl_bytes, lo + 4).unwrap_or(0),
                        start: f32_at(mdl_bytes, lo + 8).unwrap_or(0.0),
                        peak: f32_at(mdl_bytes, lo + 12).unwrap_or(0.0),
                        tail: f32_at(mdl_bytes, lo + 16).unwrap_or(1.0),
                        end: f32_at(mdl_bytes, lo + 20).unwrap_or(1.0),
                    });
                }
            }

            sequences.push(StudioSeqMeta {
                name: sname,
                activity_name,
                flags: sflags,
                groupsize: [gs0, gs1],
                param_index,
                param_start,
                param_end,
                blend_anims,
                events,
                autolayers,
            });
        }

        Ok(Self {
            bones,
            anim_blocks,
            anims,
            anim_block_name,
            pose_params,
            sequences,
        })
    }

    /// Samples `anim_idx`, optionally blending across matching `Pose Parameter` grid cells when a
    /// matching sequence drives multiple blend clips + `autolayers`.
    pub fn sample_with_pose(
        &self,
        anim_idx: usize,
        mdl_bytes: &[u8],
        ani_bytes: &[u8],
        time_secs: f32,
        pose_values: &[f32],
    ) -> (Option<Vec<Option<([f32; 3], [f32; 4])>>>, Vec<StudioAnimEvent>, f32) {
        let base_desc = match self.anims.get(anim_idx) {
            Some(d) => d,
            None => return (None, Vec::new(), 0.0),
        };
        let fps = if base_desc.fps.is_finite() && base_desc.fps > 1.0 {
            base_desc.fps
        } else {
            30.0
        };
        let max_f = (base_desc.num_frames - 1).max(1) as f32;
        let cycle = ((time_secs * fps) / max_f).rem_euclid(1.0);

        // Locate sequence referencing `anim_idx` (exact name match or first blend slot)
        let seq_opt = self.sequences.iter().find(|s| {
            s.blend_anims.first().copied() == Some(anim_idx as i16)
                || s.name.eq_ignore_ascii_case(base_desc.name.trim_start_matches('@'))
        });

        let mut events_out = Vec::new();
        if let Some(seq) = seq_opt {
            events_out = seq.events.clone();
            let gs0 = seq.groupsize[0].max(1) as usize;
            let gs1 = seq.groupsize[1].max(1) as usize;
            if seq.blend_anims.len() >= gs0 * gs1 && (gs0 > 1 || gs1 > 1) && !pose_values.is_empty() {
                let norm_param = |slot: usize| -> f32 {
                    let pi = seq.param_index[slot];
                    if pi < 0 || (pi as usize) >= self.pose_params.len() {
                        return 0.5;
                    }
                    let pp = &self.pose_params[pi as usize];
                    let val = pose_values.get(pi as usize).copied().unwrap_or((pp.start + pp.end) * 0.5);
                    let lo = seq.param_start[slot];
                    let hi = seq.param_end[slot];
                    let span = hi - lo;
                    if span.abs() > 1e-4 {
                        ((val - lo) / span).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                };
                let fx = norm_param(0) * (gs0.saturating_sub(1) as f32);
                let fy = norm_param(1) * (gs1.saturating_sub(1) as f32);
                let x0 = (fx.floor() as usize).min(gs0 - 1);
                let x1 = (x0 + 1).min(gs0 - 1);
                let y0 = (fy.floor() as usize).min(gs1 - 1);
                let y1 = (y0 + 1).min(gs1 - 1);
                let tx = fx - x0 as f32;
                let ty = fy - y0 as f32;

                let cell = |cx: usize, cy: usize| -> Option<Vec<Option<([f32; 3], [f32; 4])>>> {
                    let ai = *seq.blend_anims.get(cy * gs0 + cx)? as usize;
                    self.sample(ai, mdl_bytes, ani_bytes, time_secs)
                };
                if let Some(p00) = cell(x0, y0) {
                    let p10 = if x1 != x0 { cell(x1, y0) } else { None };
                    let p01 = if y1 != y0 { cell(x0, y1) } else { None };
                    let p11 = if x1 != x0 && y1 != y0 { cell(x1, y1) } else { None };
                    let mut blended = p00;
                    if let Some(ref b10) = p10 {
                        blend_pose_vec(&mut blended, b10, tx);
                    }
                    if let Some(mut b01) = p01 {
                        if let Some(ref b11) = p11 {
                            blend_pose_vec(&mut b01, b11, tx);
                        }
                        blend_pose_vec(&mut blended, &b01, ty);
                    }
                    return (Some(blended), events_out, cycle);
                }
            }
        }

        let sample = self.sample(anim_idx, mdl_bytes, ani_bytes, time_secs);
        (sample, events_out, cycle)
    }

    /// Computes bind-pose (`w_a0`) and animated (`w_anim`) world transforms in Source coordinates.
    pub fn world_matrices(
        &self,
        anim_bones: &[Option<([f32; 3], [f32; 4])>],
    ) -> (Vec<[[f32; 4]; 3]>, Vec<[[f32; 4]; 3]>) {
        let m = self.bones.len();
        let mut w_a0 = vec![identity_3x4(); m];
        let mut w_anim = vec![identity_3x4(); m];
        let mut done = vec![false; m];
        for _ in 0..m {
            let mut prog = false;
            for k in 0..m {
                if done[k] {
                    continue;
                }
                let p = self.bones[k].parent;
                let l0 = quat_pos_to_3x4(self.bones[k].default_quat, self.bones[k].default_pos);
                let la = match anim_bones.get(k).copied().flatten() {
                    Some((ap, aq)) => quat_pos_to_3x4(aq, ap),
                    None => l0,
                };
                if p < 0 || (p as usize) >= m || (p as usize) == k {
                    w_a0[k] = l0;
                    w_anim[k] = la;
                    done[k] = true;
                    prog = true;
                } else if done[p as usize] {
                    let pi = p as usize;
                    w_a0[k] = mul_3x4(w_a0[pi], l0);
                    w_anim[k] = mul_3x4(w_anim[pi], la);
                    done[k] = true;
                    prog = true;
                }
            }
            if !prog {
                break;
            }
        }
        (w_a0, w_anim)
    }

    /// Computes the horizontal yaw rotation (around `+Z_src` / `+Y_yup`) needed so frame 0 of `anim_idx`
    /// starts facing `+Z_yup` (matching the character viewer's default `+Z` front orientation).
    pub fn compute_plus_z_yaw_offset(
        &self,
        anim_idx: usize,
        mdl_bytes: &[u8],
        ani_bytes: &[u8],
    ) -> f32 {
        let Some(frame0) = self.sample(anim_idx, mdl_bytes, ani_bytes, 0.0) else {
            return -std::f32::consts::FRAC_PI_2;
        };
        let (_, w_anim) = self.world_matrices(&frame0);
        let find_b = |needle: &str| -> Option<usize> {
            self.bones
                .iter()
                .position(|b| b.name.to_ascii_lowercase().contains(needle))
        };
        // Check lateral hip / shoulder / foot pairs first (`left - right` points toward body-left)
        let pair = find_b("l_thigh")
            .zip(find_b("r_thigh"))
            .or_else(|| find_b("bip_hip_l").zip(find_b("bip_hip_r")))
            .or_else(|| find_b("l_upperarm").zip(find_b("r_upperarm")))
            .or_else(|| find_b("bip_upperarm_l").zip(find_b("bip_upperarm_r")))
            .or_else(|| find_b("l_foot").zip(find_b("r_foot")))
            .or_else(|| find_b("bip_foot_l").zip(find_b("bip_foot_r")));
        if let Some((li, ri)) = pair {
            let l_yup = [w_anim[li][0][3], w_anim[li][2][3], -w_anim[li][1][3]];
            let r_yup = [w_anim[ri][0][3], w_anim[ri][2][3], -w_anim[ri][1][3]];
            let lx = l_yup[0] - r_yup[0];
            let lz = l_yup[2] - r_yup[2];
            if lx * lx + lz * lz > 4.0 {
                // `left × +Y_yup` = `(-lz, lx)` is body forward in XZ
                let fwd_x = -lz;
                let fwd_z = lx;
                return -fwd_x.atan2(fwd_z);
            }
        }
        -std::f32::consts::FRAC_PI_2
    }

    /// Returns playable animation indices & names (supporting both `STUDIO_FRAMEANIM` and RLE),
    /// prioritizing non-delta/non-post full-body multi-frame animations ahead of helper/layer anims.
    pub fn playable_anims(&self) -> Vec<(usize, String)> {
        let mut full_body: Vec<(usize, String)> = Vec::new();
        let mut layers: Vec<(usize, String)> = Vec::new();
        let mut fallback: Vec<(usize, String)> = Vec::new();
        for (i, a) in self.anims.iter().enumerate() {
            if a.num_frames <= 0 || a.name.is_empty() || (a.flags & 0x10) != 0 {
                continue;
            }
            let is_delta = (a.flags & 0x04) != 0;
            // Allow multi-frame additive model animations such as CoachBot `@Robot` (`STUDIO_DELTA` 0x04),
            // while still skipping single-frame pose deltas and IK/aim delta helpers.
            if is_delta {
                let low = a.name.to_ascii_lowercase();
                if a.num_frames <= 1
                    || low.contains("aim")
                    || low.contains("_delta")
                    || low.contains("pose_")
                    || low.contains("gesture")
                {
                    continue;
                }
            }
            if a.num_frames > 1 {
                let low = a.name.to_ascii_lowercase();
                let is_helper = low.contains("_layer")
                    || low.contains("_arms")
                    || low.contains("aimmatrix")
                    || low.contains("gesture")
                    || low.contains("delta")
                    || low.contains("pose_");
                if is_helper {
                    layers.push((i, a.name.clone()));
                } else {
                    full_body.push((i, a.name.clone()));
                }
            } else {
                fallback.push((i, a.name.clone()));
            }
        }
        full_body.extend(layers);
        if full_body.is_empty() {
            fallback
        } else {
            full_body
        }
    }

    /// Finds the first matching playable (non-delta / non-post) animation index using exact
    /// case-insensitive match first, then `@`-trimmed match, then substring match.
    pub fn find_anim(&self, candidates: &[&str]) -> Option<usize> {
        let is_valid = |a: &StudioAnimDesc| a.num_frames > 0 && (a.flags & 0x14) == 0;
        for cand in candidates {
            if let Some((i, _)) = self
                .anims
                .iter()
                .enumerate()
                .find(|(_, a)| is_valid(a) && a.name.eq_ignore_ascii_case(cand))
            {
                return Some(i);
            }
        }
        for cand in candidates {
            let clean = cand.trim_start_matches('@');
            if let Some((i, _)) = self.anims.iter().enumerate().find(|(_, a)| {
                is_valid(a) && a.name.trim_start_matches('@').eq_ignore_ascii_case(clean)
            }) {
                return Some(i);
            }
        }
        for cand in candidates {
            let clean = cand.trim_start_matches('@').to_ascii_lowercase();
            if let Some((i, _)) = self
                .anims
                .iter()
                .enumerate()
                .find(|(_, a)| is_valid(a) && a.name.to_ascii_lowercase().contains(&clean))
            {
                return Some(i);
            }
        }
        None
    }

    /// Collects all playable variant animation indices matching any prefix in `prefixes`.
    pub fn find_anim_variants(&self, prefixes: &[&str]) -> Vec<usize> {
        let is_valid = |a: &StudioAnimDesc| a.num_frames > 0 && (a.flags & 0x14) == 0;
        let mut out = Vec::new();
        for pref in prefixes {
            let clean_pref = pref.trim_start_matches('@').to_ascii_lowercase();
            for (i, a) in self.anims.iter().enumerate() {
                if !is_valid(a) {
                    continue;
                }
                let aname = a.name.trim_start_matches('@').to_ascii_lowercase();
                if aname == clean_pref || aname.starts_with(&clean_pref) {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// Samples interpolated `(pos, quat)` for every bone in this animation library at `time_sec`
    /// (supports both `STUDIO_FRAMEANIM` `0x40` and classic Source RLE `mstudio_rle_anim_t`).
    pub fn sample(
        &self,
        anim_idx: usize,
        mdl_bytes: &[u8],
        ani_bytes: &[u8],
        time_sec: f32,
    ) -> Option<Vec<Option<([f32; 3], [f32; 4])>>> {
        let desc = self.anims.get(anim_idx)?;
        if desc.num_frames <= 0 {
            return None;
        }
        let fps = if desc.fps.is_finite() && desc.fps > 1.0 {
            desc.fps
        } else {
            30.0
        };
        let nframes = desc.num_frames.max(1);
        let max_f = (nframes - 1).max(1) as f32;
        let raw_f = time_sec * fps;
        let f_pos = if nframes <= 1 {
            0.0
        } else {
            raw_f.rem_euclid(max_f)
        };
        let f0 = (f_pos.floor() as i32).clamp(0, nframes - 1);
        let f1 = if nframes <= 1 {
            0
        } else {
            (f0 + 1).min(nframes - 1)
        };
        let frac = (f_pos - f0 as f32).clamp(0.0, 1.0);

        let a0 = self.sample_single_frame(desc, mdl_bytes, ani_bytes, f0)?;
        if frac <= 0.001 || f0 == f1 {
            return Some(a0);
        }
        let a1 = self.sample_single_frame(desc, mdl_bytes, ani_bytes, f1)?;
        let mut out = Vec::with_capacity(self.bones.len());
        for bi in 0..self.bones.len() {
            match (a0.get(bi).copied().flatten(), a1.get(bi).copied().flatten()) {
                (Some((p0, q0)), Some((p1, q1))) => {
                    let p = [
                        p0[0] + (p1[0] - p0[0]) * frac,
                        p0[1] + (p1[1] - p0[1]) * frac,
                        p0[2] + (p1[2] - p0[2]) * frac,
                    ];
                    let q = quat_slerp(q0, q1, frac);
                    out.push(Some((p, q)));
                }
                (Some(v), None) | (None, Some(v)) => out.push(Some(v)),
                (None, None) => out.push(None),
            }
        }
        Some(out)
    }

    fn sample_single_frame(
        &self,
        desc: &StudioAnimDesc,
        mdl_bytes: &[u8],
        ani_bytes: &[u8],
        frame: i32,
    ) -> Option<Vec<Option<([f32; 3], [f32; 4])>>> {
        let mut local_frame = frame.clamp(0, desc.num_frames.saturating_sub(1));
        let mut block = desc.anim_block;
        let mut index = desc.anim_index;
        if desc.section_frames > 0 && !desc.sections.is_empty() {
            let sec = if desc.num_frames > desc.section_frames && local_frame == desc.num_frames - 1 {
                local_frame = 0;
                ((desc.num_frames / desc.section_frames) + 1) as usize
            } else {
                let s = (local_frame / desc.section_frames) as usize;
                local_frame -= (s as i32) * desc.section_frames;
                s
            };
            let sect = desc.sections.get(sec)?;
            block = sect.anim_block;
            index = sect.anim_index;
        }
        if block < 0 {
            return None;
        }

        let (src, base) = if block == 0 {
            let b = (desc.desc_offset as isize + index as isize).max(0) as usize;
            (mdl_bytes, b)
        } else {
            let (b_start, _) = *self.anim_blocks.get(block as usize)?;
            let b = (b_start as isize + index as isize).max(0) as usize;
            (ani_bytes, b)
        };

        let is_delta = (desc.flags & 0x04) != 0;

        if (desc.flags & 0x40) == 0 {
            // Classic Source RLE `mstudio_rle_anim_t` linked list
            let mut out: Vec<Option<([f32; 3], [f32; 4])>> = self
                .bones
                .iter()
                .map(|b| Some((b.default_pos, b.default_quat)))
                .collect();
            let mut ptr = base;
            for _ in 0..self.bones.len().saturating_add(4) {
                if ptr + 4 > src.len() {
                    break;
                }
                let bone_idx = src[ptr];
                if bone_idx == 255 {
                    break;
                }
                let bflags = src[ptr + 1];
                let next_off = i16_at(src, ptr + 2).unwrap_or(0);
                let bi = bone_idx as usize;
                if bi < self.bones.len() {
                    let b = &self.bones[bi];
                    let bone_delta = is_delta || (bflags & 0x10) != 0;
                    let mut cur = ptr + 4;

                    let mut quat = if bone_delta {
                        [0.0, 0.0, 0.0, 1.0]
                    } else {
                        b.default_quat
                    };
                    let mut pos = if bone_delta { [0.0; 3] } else { b.default_pos };

                    if (bflags & 0x20) != 0 {
                        if let Some(q) = decode_quat64_rle(src, cur) {
                            quat = q;
                        }
                        cur += 8;
                    } else if (bflags & 0x02) != 0 {
                        if let Some(q) = decode_quat48_rle(src, cur) {
                            quat = q;
                        }
                        cur += 6;
                    } else if (bflags & 0x08) != 0 {
                        if cur + 6 <= src.len() {
                            let mut ang = if bone_delta { [0.0; 3] } else { b.default_rot };
                            for k in 0..3 {
                                let vo = i16_at(src, cur + k * 2).unwrap_or(0);
                                if vo > 0 {
                                    ang[k] += extract_anim_value(
                                        src,
                                        cur + vo as usize,
                                        local_frame,
                                        b.rot_scale[k],
                                    );
                                }
                            }
                            quat = angle_quaternion(ang);
                        }
                        cur += 6;
                    }

                    if (bflags & 0x01) != 0 {
                        if let Some(p) = decode_vec48(src, cur) {
                            pos = p;
                        }
                    } else if (bflags & 0x04) != 0 {
                        if cur + 6 <= src.len() {
                            for k in 0..3 {
                                let vo = i16_at(src, cur + k * 2).unwrap_or(0);
                                if vo > 0 {
                                    pos[k] += extract_anim_value(
                                        src,
                                        cur + vo as usize,
                                        local_frame,
                                        b.pos_scale[k],
                                    );
                                }
                            }
                        }
                    }

                    if bone_delta {
                        quat = norm_quat(mul_quat(b.default_quat, quat));
                        pos = [
                            b.default_pos[0] + pos[0],
                            b.default_pos[1] + pos[1],
                            b.default_pos[2] + pos[2],
                        ];
                    }
                    out[bi] = Some((pos, quat));
                }
                if next_off <= 0 {
                    break;
                }
                ptr += next_off as usize;
            }
            return Some(out);
        }

        if base + 24 + self.bones.len() > src.len() {
            return None;
        }
        let const_off = i32_at(src, base).ok()?.max(0) as usize;
        let frame_off = i32_at(src, base + 4).ok()?.max(0) as usize;
        let frame_len = i32_at(src, base + 8).ok()?.max(0) as usize;
        let mut cp = base + const_off;
        let mut fp = base + frame_off + (local_frame as usize) * frame_len;

        let mut out = Vec::with_capacity(self.bones.len());
        for bi in 0..self.bones.len() {
            let bf = src[base + 24 + bi];
            let mut quat = if is_delta {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                self.bones[bi].default_quat
            };
            let mut pos = if is_delta {
                [0.0, 0.0, 0.0]
            } else {
                self.bones[bi].default_pos
            };

            if (bf & 0x80) != 0 {
                if let Some(q) = decode_quat48s(src, fp) {
                    quat = q;
                }
                fp += 6;
            } else if (bf & 0x40) != 0 {
                if let Some(q) = decode_quat48s(src, cp) {
                    quat = q;
                }
                cp += 6;
            } else if (bf & 0x08) != 0 {
                // Legacy/L4D2/SFM Quaternion48 (RLE-format 48-bit quaternion, NOT Quaternion48S!)
                if let Some(q) = decode_quat48_rle(src, fp) {
                    quat = q;
                }
                fp += 6;
            } else if (bf & 0x02) != 0 {
                // Legacy/L4D2/SFM constant Quaternion48
                if let Some(q) = decode_quat48_rle(src, cp) {
                    quat = q;
                }
                cp += 6;
            }

            if (bf & 0x04) != 0 {
                if let Some(p) = decode_vec48(src, fp) {
                    pos = p;
                }
                fp += 6;
            } else if (bf & 0x01) != 0 {
                if let Some(p) = decode_vec48(src, cp) {
                    pos = p;
                }
                cp += 6;
            } else if (bf & 0x10) != 0 {
                if fp + 12 <= src.len() {
                    if let (Ok(x), Ok(y), Ok(z)) = (
                        f32_at(src, fp),
                        f32_at(src, fp + 4),
                        f32_at(src, fp + 8),
                    ) {
                        pos = [x, y, z];
                    }
                }
                fp += 12;
            } else if (bf & 0x20) != 0 {
                if cp + 12 <= src.len() {
                    if let (Ok(x), Ok(y), Ok(z)) = (
                        f32_at(src, cp),
                        f32_at(src, cp + 4),
                        f32_at(src, cp + 8),
                    ) {
                        pos = [x, y, z];
                    }
                }
                cp += 12;
            }

            if is_delta {
                quat = norm_quat(mul_quat(self.bones[bi].default_quat, quat));
                let dp = self.bones[bi].default_pos;
                pos = [dp[0] + pos[0], dp[1] + pos[1], dp[2] + pos[2]];
            }

            out.push(Some((pos, quat)));
        }
        Some(out)
    }
}

fn blend_pose_vec(
    dst: &mut [Option<([f32; 3], [f32; 4])>],
    src: &[Option<([f32; 3], [f32; 4])>],
    t: f32,
) {
    if t <= 1e-4 {
        return;
    }
    let t = t.clamp(0.0, 1.0);
    for (d, s) in dst.iter_mut().zip(src.iter()) {
        if let (Some((dp, dq)), Some((sp, sq))) = (d, s) {
            dp[0] = dp[0] * (1.0 - t) + sp[0] * t;
            dp[1] = dp[1] * (1.0 - t) + sp[1] * t;
            dp[2] = dp[2] * (1.0 - t) + sp[2] * t;
            let mut b = *sq;
            if dq[0] * b[0] + dq[1] * b[1] + dq[2] * b[2] + dq[3] * b[3] < 0.0 {
                b = [-b[0], -b[1], -b[2], -b[3]];
            }
            *dq = norm_quat([
                dq[0] * (1.0 - t) + b[0] * t,
                dq[1] * (1.0 - t) + b[1] * t,
                dq[2] * (1.0 - t) + b[2] * t,
                dq[3] * (1.0 - t) + b[3] * t,
            ]);
        }
    }
}

/// Parses a compiled Source `.phy` collision file: IVP compact surface convex hulls + plaintext
/// `solid { ... }` and `ragdollconstraint { ... }` keyvalues tail.
pub fn parse_phy_collision(phy_bytes: &[u8]) -> Option<MdlPhyData> {
    if phy_bytes.len() < 16 {
        return None;
    }
    let hdr_size = i32_at(phy_bytes, 0).ok()?;
    let solid_count = i32_at(phy_bytes, 8).ok()?.clamp(0, 512) as usize;
    if hdr_size < 16 || solid_count == 0 {
        return None;
    }

    let mut data = MdlPhyData::default();
    let mut pos = hdr_size as usize;

    let ivp_to_src = |k: [f32; 3]| -> [f32; 3] {
        let s = 1.0_f32 / 0.0254;
        [k[0] * s, k[2] * s, -k[1] * s]
    };
    let rel_off = |base: usize, rel: i32| -> Option<usize> {
        let v = base as isize + rel as isize;
        (v >= 0 && (v as usize) < phy_bytes.len()).then_some(v as usize)
    };

    fn collect_ledges(
        buf: &[u8],
        node: usize,
        out: &mut Vec<usize>,
        depth: usize,
    ) {
        if depth > 64 || out.len() > 2048 || node + 28 > buf.len() {
            return;
        }
        let off_right = i32_at(buf, node).unwrap_or(0);
        let off_ledge = i32_at(buf, node + 4).unwrap_or(0);
        if off_right == 0 {
            if off_ledge != 0 {
                let target = node as isize + off_ledge as isize;
                if target >= 0 && (target as usize) + 16 <= buf.len() {
                    out.push(target as usize);
                }
            }
            return;
        }
        collect_ledges(buf, node + 28, out, depth + 1);
        let right = node as isize + off_right as isize;
        if right >= 0 && (right as usize) + 28 <= buf.len() {
            collect_ledges(buf, right as usize, out, depth + 1);
        }
    }

    for _ in 0..solid_count {
        if pos + 4 > phy_bytes.len() {
            break;
        }
        let blob_sz = i32_at(phy_bytes, pos).ok()?.max(0) as usize;
        pos += 4;
        if blob_sz < 48 || pos + blob_sz > phy_bytes.len() {
            break;
        }
        let next = pos + blob_sz;
        let mut surf = pos;
        if blob_sz >= 28 && &phy_bytes[pos..pos + 4] == b"VPHY" {
            let model_type = i16_at(phy_bytes, pos + 6).unwrap_or(0);
            if model_type != 0 {
                pos = next;
                continue;
            }
            surf = pos + 28;
        }
        if surf + 48 <= next {
            let off_root = i32_at(phy_bytes, surf + 32).unwrap_or(0);
            if let Some(root) = rel_off(surf, off_root) {
                let mut ledges = Vec::new();
                collect_ledges(phy_bytes, root, &mut ledges, 0);
                for lo in ledges {
                    let c_pt_off = i32_at(phy_bytes, lo).unwrap_or(0);
                    let client_data = i32_at(phy_bytes, lo + 4).unwrap_or(0);
                    let n_tri = i16_at(phy_bytes, lo + 12).unwrap_or(0).max(0) as usize;
                    let Some(pt_base) = rel_off(lo, c_pt_off) else { continue };
                    if n_tri == 0 || lo + 16 + n_tri * 16 > phy_bytes.len() {
                        continue;
                    }
                    let mut raw_tris = Vec::with_capacity(n_tri * 3);
                    for ti in 0..n_tri {
                        let to = lo + 16 + ti * 16;
                        let mut tri = [0u16; 3];
                        for e in 0..3 {
                            let edge_dw = u32::from_le_bytes([
                                phy_bytes[to + 4 + e * 4],
                                phy_bytes[to + 5 + e * 4],
                                phy_bytes[to + 6 + e * 4],
                                phy_bytes[to + 7 + e * 4],
                            ]);
                            tri[e] = (edge_dw & 0xFFFF) as u16;
                        }
                        if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                            raw_tris.extend_from_slice(&tri);
                        }
                    }
                    if raw_tris.is_empty() {
                        continue;
                    }
                    let mut map: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
                    let mut verts_src = Vec::new();
                    let mut tris = Vec::with_capacity(raw_tris.len());
                    let mut ok = true;
                    for pt_idx in raw_tris {
                        if let Some(&mapped) = map.get(&pt_idx) {
                            tris.push(mapped);
                        } else {
                            let p_off = pt_base + (pt_idx as usize) * 16;
                            if p_off + 12 > phy_bytes.len() {
                                ok = false;
                                break;
                            }
                            let k = [
                                f32_at(phy_bytes, p_off).unwrap_or(0.0),
                                f32_at(phy_bytes, p_off + 4).unwrap_or(0.0),
                                f32_at(phy_bytes, p_off + 8).unwrap_or(0.0),
                            ];
                            let ni = verts_src.len() as u32;
                            map.insert(pt_idx, ni);
                            verts_src.push(ivp_to_src(k));
                            tris.push(ni);
                        }
                    }
                    if ok && !verts_src.is_empty() {
                        data.hulls.push(MdlPhyHull {
                            bone: if client_data > 0 { client_data - 1 } else { -1 },
                            verts_src,
                            tris,
                        });
                    }
                }
            }
        }
        pos = next;
    }

    // Parse plaintext KV1 tail ("solid { ... }", "ragdollconstraint { ... }")
    if pos < phy_bytes.len() {
        let tail = String::from_utf8_lossy(&phy_bytes[pos..]);
        let kv = crate::kv1::KV1::parse(&tail);
        let get_i32 = |node: &crate::kv1::KV1, k: &str| -> Option<i32> {
            node.get(k).and_then(|c| c.value.trim().parse::<i32>().ok())
        };
        for node in &kv.children {
            if node.key.eq_ignore_ascii_case("solid") {
                data.solids.push(MdlPhySolid {
                    index: get_i32(node, "index").unwrap_or(0),
                    name: node.get("name").map(|c| c.value.clone()).unwrap_or_default(),
                    parent: node.get("parent").map(|c| c.value.clone()).unwrap_or_default(),
                    mass: node.get_f32("mass").unwrap_or(1.0),
                    surfaceprop: node
                        .get("surfaceprop")
                        .map(|c| c.value.clone())
                        .unwrap_or_default(),
                });
            } else if node.key.eq_ignore_ascii_case("ragdollconstraint") {
                data.constraints.push(MdlPhyRagdollConstraint {
                    parent: get_i32(node, "parent").unwrap_or(-1),
                    child: get_i32(node, "child").unwrap_or(-1),
                    xmin: node.get_f32("xmin").unwrap_or(0.0),
                    xmax: node.get_f32("xmax").unwrap_or(0.0),
                    ymin: node.get_f32("ymin").unwrap_or(0.0),
                    ymax: node.get_f32("ymax").unwrap_or(0.0),
                    zmin: node.get_f32("zmin").unwrap_or(0.0),
                    zmax: node.get_f32("zmax").unwrap_or(0.0),
                });
            }
        }
    }

    (!data.hulls.is_empty() || !data.solids.is_empty()).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_slots_cover_l4d2_infected_and_sfm() {
        assert_eq!(canonical_biped_slot("ValveBiped.Bip01_Spine0"), Some("spine0"));
        assert_eq!(canonical_biped_slot("ValveBiped.Bip01_Spine3"), Some("chest"));
        assert_eq!(canonical_biped_slot("ValveBiped.Bip01_Neck0"), Some("neck"));
        assert_eq!(canonical_biped_slot("ValveBiped.Bip01_L_Toe"), Some("l_toe"));
        assert_eq!(canonical_biped_slot("bip_neck_0"), Some("neck"));
        assert_eq!(canonical_biped_slot("bip_neck_1"), Some("neck1"));
        assert_eq!(canonical_biped_slot("bip_spine_4"), Some("neck0"));
    }

    #[test]
    fn maya_horizontal_bind_retargets_upright_without_flip_or_yaw_drift() {
        // Target upright model: pelvis z=36, foot z=3, head z=68
        let target = BakedModel {
            name: "survivor_test".into(),
            vertices: vec![MdlVertex {
                pos: [0.0, 68.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
            }],
            vertex_weights: vec![MdlVertexWeight {
                bones: [2, 0, 0],
                weights: [1.0, 0.0, 0.0],
                num_bones: 1,
            }],
            bones: vec![
                MdlBone {
                    name: "ValveBiped.Bip01_Pelvis".into(),
                    parent: -1,
                    pose_to_bone: invert_3x4(quat_pos_to_3x4([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 36.0])),
                    bind_pos_yup: [0.0, 36.0, 0.0],
                    ..Default::default()
                },
                MdlBone {
                    name: "ValveBiped.Bip01_L_Foot".into(),
                    parent: 0,
                    pose_to_bone: invert_3x4(quat_pos_to_3x4([0.0, 0.0, 0.0, 1.0], [4.0, 0.0, 3.0])),
                    bind_pos_yup: [4.0, 3.0, 0.0],
                    ..Default::default()
                },
                MdlBone {
                    name: "ValveBiped.Bip01_Head1".into(),
                    parent: 0,
                    pose_to_bone: invert_3x4(quat_pos_to_3x4([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 68.0])),
                    bind_pos_yup: [0.0, 68.0, 0.0],
                    ..Default::default()
                },
            ],
            hull_min: [-16.0, -16.0, 0.0],
            hull_max: [16.0, 16.0, 72.0],
            lod_count: 1,
            vtx_version: 7,
            mdl_version: 49,
            ..Default::default()
        };

        // Maya-style horizontal bind (rotated -90 deg X -> head at +Y_src = 75, pelvis at +Y_src = 44)
        let q_flat = [-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2];
        let anim_lib = StudioAnimLib {
            bones: vec![
                StudioAnimBone {
                    name: "bip_pelvis".into(),
                    parent: -1,
                    default_pos: [0.0, 44.0, 0.0],
                    default_quat: q_flat,
                    default_rot: [0.0; 3],
                    pos_scale: [1.0; 3],
                    rot_scale: [1.0; 3],
                },
                StudioAnimBone {
                    name: "bip_foot_L".into(),
                    parent: 0,
                    default_pos: [4.0, -3.0, -40.0],
                    default_quat: [0.0, 0.0, 0.0, 1.0],
                    default_rot: [0.0; 3],
                    pos_scale: [1.0; 3],
                    rot_scale: [1.0; 3],
                },
                StudioAnimBone {
                    name: "bip_head".into(),
                    parent: 0,
                    default_pos: [0.0, 0.0, 31.0],
                    default_quat: [0.0, 0.0, 0.0, 1.0],
                    default_rot: [0.0; 3],
                    pos_scale: [1.0; 3],
                    rot_scale: [1.0; 3],
                },
            ],
            ..Default::default()
        };

        // Upright standing animation frame facing +X_src (with pelvis height = 38)
        let q_upright_yaw = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        let anim_frame = vec![
            Some(([0.0, 0.0, 38.0], q_upright_yaw)),
            Some(([4.0, -3.0, -35.0], [0.0, 0.0, 0.0, 1.0])),
            Some(([0.0, 0.0, 31.0], [0.0, 0.0, 0.0, 1.0])),
        ];

        let (verts, bones, _) = target.pose_with_source_anim_yaw_flex(
            &anim_lib,
            &anim_frame,
            &vec![[0.0; 3]; 3],
            None,
            [0.0; 3],
            -std::f32::consts::FRAC_PI_2,
            None,
        );
        // Must stay upright (+Y_yup) above torso height, NEVER flipped flat or thrown 40 units off-center
        assert!(bones[2][1] > bones[0][1] + 20.0, "Head must remain upright above pelvis: {:?}", bones);
        assert!(bones[0][0].abs() < 2.0 && bones[0][2].abs() < 2.0, "Pelvis X/Z drift bug: {:?}", bones[0]);
        assert!(verts[0].pos[1] > 50.0, "Head vertex must stay upright: {:?}", verts[0].pos);
    }
}
