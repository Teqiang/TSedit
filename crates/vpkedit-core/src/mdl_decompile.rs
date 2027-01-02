use crate::mdl::{
    parse_phy_collision, parse_studio_model, BakedModel, MdlBone, MdlBoneProc, MdlFlexOp,
    MdlPhyData, StudioAnimLib,
};
use crate::{Result, VpkError};
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Cursor;

#[derive(Debug, Clone)]
pub struct DecompileMdlOptions {
    pub extract_qc: bool,
    pub extract_ref_smds: bool,
    pub extract_lod_smds: bool,
    pub extract_phy_smd: bool,
    pub extract_anim_smds: bool,
    pub extract_vta: bool,
    pub extract_vrd: bool,
    pub anims_in_subfolder: bool,
    pub prefix_with_model_name: bool,
    pub include_define_bones: bool,
    pub remove_path_from_smd_materials: bool,
}

impl Default for DecompileMdlOptions {
    fn default() -> Self {
        Self {
            extract_qc: true,
            extract_ref_smds: true,
            extract_lod_smds: true,
            extract_phy_smd: true,
            extract_anim_smds: true,
            extract_vta: true,
            extract_vrd: true,
            anims_in_subfolder: true,
            prefix_with_model_name: true,
            include_define_bones: false,
            remove_path_from_smd_materials: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecompiledFileKind {
    Qc,
    ReferenceMesh,
    LodMesh,
    Physics,
    Animation,
    VertexFlex,
    ProceduralBones,
}

#[derive(Debug, Clone)]
pub struct DecompiledAssetFile {
    pub rel_path: String,
    pub category: DecompiledFileKind,
    pub contents: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct MdlDecompileInventory {
    pub model_stem: String,
    pub mdl_name: String,
    pub mdl_version: i32,
    pub has_vvd: bool,
    pub has_vtx: bool,
    pub has_phy: bool,
    pub has_ani: bool,
    pub qc_file: String,
    pub reference_smds: Vec<String>,
    pub lod_smds: Vec<(f32, String)>,
    pub physics_smd: Option<String>,
    pub anim_smds: Vec<String>,
    pub vta_files: Vec<String>,
    pub vrd_file: Option<String>,
    pub materials: Vec<String>,
    pub cdmaterials: Vec<String>,
}

#[derive(Clone, Copy)]
struct SourceVvdVert {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    bones: [u8; 3],
    weights: [f32; 3],
    num_bones: u8,
}

struct SubmodelSmdPlan {
    bodypart_idx: usize,
    model_idx: usize,
    lod_idx: usize,
    switch_point: f32,
    filename: String,
}

#[derive(Default)]
struct ExtraMdlHeaderMeta {
    surfaceprop: String,
    contents: i32,
    illum_pos: [f32; 3],
    eye_pos: [f32; 3],
    hull_min: [f32; 3],
    hull_max: [f32; 3],
    view_bbmin: [f32; 3],
    view_bbmax: [f32; 3],
    flags: i32,
    keyvalues: String,
    controllers: Vec<(i32, i32, f32, f32, i32)>,
    ikchains: Vec<(String, i32, i32)>,
}

pub fn inspect_mdl_decompile_inventory(
    mdl_rel_path: &str,
    mdl_bytes: &[u8],
    vvd_bytes: Option<&[u8]>,
    vtx_bytes: Option<&[u8]>,
    phy_bytes: Option<&[u8]>,
    ani_bytes: Option<&[u8]>,
    opts: &DecompileMdlOptions,
) -> Result<MdlDecompileInventory> {
    if mdl_bytes.len() < 0xF0 || &mdl_bytes[0..4] != b"IDST" {
        return Err(VpkError::InvalidFormat("Invalid MDL header (expected IDST)".into()));
    }
    let mdl_version = i32_at(mdl_bytes, 4)?;
    let mdl_name = read_fixed_cstr(&mdl_bytes[12..76]);
    let stem = mdl_stem_from_path(mdl_rel_path, &mdl_name);

    let anim_lib = StudioAnimLib::parse(mdl_bytes).ok();
    let baked_opt = match (vvd_bytes, vtx_bytes) {
        (Some(vvd), Some(vtx)) => parse_studio_model(mdl_bytes, vtx, vvd, 0).ok(),
        _ => None,
    };

    let submodels = collect_submodel_plans(mdl_bytes, vtx_bytes, &stem, opts);
    let mut reference_smds = Vec::new();
    let mut lod_smds = Vec::new();
    for p in &submodels {
        if p.lod_idx == 0 {
            reference_smds.push(p.filename.clone());
        } else {
            lod_smds.push((p.switch_point, p.filename.clone()));
        }
    }

    let phy_data = phy_bytes.and_then(parse_phy_collision);
    let physics_smd = phy_data
        .as_ref()
        .filter(|p| !p.hulls.is_empty())
        .map(|_| format!("{stem}_physics.smd"));

    let mut anim_smds = Vec::new();
    if let Some(ref lib) = anim_lib {
        let mut used = HashSet::new();
        for (i, a) in lib.anims.iter().enumerate() {
            let rel = make_anim_smd_rel_path(&stem, &a.name, i, opts.anims_in_subfolder, &mut used);
            anim_smds.push(rel);
        }
    }

    let mut vta_files = Vec::new();
    if let Some(ref baked) = baked_opt {
        if !baked.flex_morphs.is_empty() || !baked.flex_descs.is_empty() {
            vta_files.push(format!("{stem}_01.vta"));
        }
    }

    let has_proc = baked_opt
        .as_ref()
        .map(|b| b.bones.iter().any(|bn| bn.proc_bone.is_some()))
        .unwrap_or(false);
    let vrd_file = has_proc.then(|| format!("{stem}.vrd"));

    let (cdmaterials, materials) = if let Some(ref baked) = baked_opt {
        split_materials(
            &baked.material_dirs,
            &baked.material_names,
            opts.remove_path_from_smd_materials,
        )
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(MdlDecompileInventory {
        model_stem: stem.clone(),
        mdl_name,
        mdl_version,
        has_vvd: vvd_bytes.is_some(),
        has_vtx: vtx_bytes.is_some(),
        has_phy: phy_bytes.is_some(),
        has_ani: ani_bytes.is_some(),
        qc_file: format!("{stem}.qc"),
        reference_smds,
        lod_smds,
        physics_smd,
        anim_smds,
        vta_files,
        vrd_file,
        materials,
        cdmaterials,
    })
}

pub fn decompile_mdl_to_files(
    mdl_rel_path: &str,
    mdl_bytes: &[u8],
    vvd_bytes: Option<&[u8]>,
    vtx_bytes: Option<&[u8]>,
    phy_bytes: Option<&[u8]>,
    ani_bytes: Option<&[u8]>,
    opts: &DecompileMdlOptions,
) -> Result<Vec<DecompiledAssetFile>> {
    if mdl_bytes.len() < 0xF0 || &mdl_bytes[0..4] != b"IDST" {
        return Err(VpkError::InvalidFormat("Invalid MDL header (expected IDST)".into()));
    }
    let header_meta = parse_extra_mdl_meta(mdl_bytes);
    let mdl_name = read_fixed_cstr(&mdl_bytes[12..76]);
    let stem = mdl_stem_from_path(mdl_rel_path, &mdl_name);

    let anim_lib = StudioAnimLib::parse(mdl_bytes).ok();
    let baked = match (vvd_bytes, vtx_bytes) {
        (Some(vvd), Some(vtx)) => Some(parse_studio_model(mdl_bytes, vtx, vvd, 0)?),
        _ => None,
    };
    let phy_data = phy_bytes.and_then(parse_phy_collision);
    let plans = collect_submodel_plans(mdl_bytes, vtx_bytes, &stem, opts);

    let raw_bones = parse_raw_mdl_bones(mdl_bytes);
    let (cdmaterials, smd_materials) = if let Some(ref b) = baked {
        split_materials(&b.material_dirs, &b.material_names, opts.remove_path_from_smd_materials)
    } else {
        (Vec::new(), Vec::new())
    };

    let mut out = Vec::new();
    let mut anim_rel_paths = Vec::new();
    if let Some(ref lib) = anim_lib {
        let mut used = HashSet::new();
        for (i, a) in lib.anims.iter().enumerate() {
            anim_rel_paths.push(make_anim_smd_rel_path(
                &stem,
                &a.name,
                i,
                opts.anims_in_subfolder,
                &mut used,
            ));
        }
    }

    let vta_name = baked.as_ref().and_then(|b| {
        (!b.flex_morphs.is_empty() || !b.flex_descs.is_empty())
            .then(|| format!("{stem}_01.vta"))
    });
    let vrd_name = baked.as_ref().and_then(|b| {
        b.bones
            .iter()
            .any(|bn| bn.proc_bone.is_some())
            .then(|| format!("{stem}.vrd"))
    });
    let phy_name = phy_data
        .as_ref()
        .filter(|p| !p.hulls.is_empty())
        .map(|_| format!("{stem}_physics.smd"));

    // 1) QC script
    if opts.extract_qc {
        let qc_text = generate_mdl_qc(
            &stem,
            &mdl_name,
            &header_meta,
            baked.as_ref(),
            &raw_bones,
            &plans,
            &cdmaterials,
            &smd_materials,
            vta_name.as_deref(),
            vrd_name.as_deref(),
            phy_name.as_deref(),
            anim_lib.as_ref(),
            &anim_rel_paths,
            phy_data.as_ref(),
            opts,
        );
        out.push(DecompiledAssetFile {
            rel_path: format!("{stem}.qc"),
            category: DecompiledFileKind::Qc,
            contents: qc_text.into_bytes(),
        });
    }

    // 2) Reference and LOD SMDs
    if let (Some(vvd), Some(vtx)) = (vvd_bytes, vtx_bytes) {
        let mut vvd_cache: HashMap<usize, Vec<SourceVvdVert>> = HashMap::new();
        for plan in &plans {
            if plan.lod_idx == 0 && !opts.extract_ref_smds {
                continue;
            }
            if plan.lod_idx > 0 && !opts.extract_lod_smds {
                continue;
            }
            if !vvd_cache.contains_key(&plan.lod_idx) {
                vvd_cache.insert(plan.lod_idx, read_vvd_source_verts(vvd, plan.lod_idx)?);
            }
            let verts = &vvd_cache[&plan.lod_idx];
            let smd = build_mesh_smd(
                mdl_bytes,
                vtx,
                verts,
                &raw_bones,
                &smd_materials,
                plan.bodypart_idx,
                plan.model_idx,
                plan.lod_idx,
            );
            out.push(DecompiledAssetFile {
                rel_path: plan.filename.clone(),
                category: if plan.lod_idx == 0 {
                    DecompiledFileKind::ReferenceMesh
                } else {
                    DecompiledFileKind::LodMesh
                },
                contents: smd.into_bytes(),
            });
        }

        // 3) Facial Vertex Animation (.vta)
        if opts.extract_vta {
            if let (Some(ref b), Some(ref vta_fname)) = (baked.as_ref(), vta_name.as_ref()) {
                let lod0_verts = match vvd_cache.get(&0) {
                    Some(v) => v.clone(),
                    None => read_vvd_source_verts(vvd, 0)?,
                };
                let vta = build_vta_file(b, &raw_bones, &lod0_verts);
                out.push(DecompiledAssetFile {
                    rel_path: vta_fname.to_string(),
                    category: DecompiledFileKind::VertexFlex,
                    contents: vta.into_bytes(),
                });
            }
        }
    }

    // 4) Physics Collision SMD (_physics.smd)
    if opts.extract_phy_smd {
        if let (Some(ref phy), Some(ref b), Some(ref pfname)) =
            (phy_data.as_ref(), baked.as_ref(), phy_name.as_ref())
        {
            let phy_smd = build_physics_smd(phy, &b.bones, &raw_bones);
            out.push(DecompiledAssetFile {
                rel_path: pfname.to_string(),
                category: DecompiledFileKind::Physics,
                contents: phy_smd.into_bytes(),
            });
        }
    }

    // 5) Procedural Bones (.vrd)
    if opts.extract_vrd {
        if let (Some(ref b), Some(ref vrd_fname)) = (baked.as_ref(), vrd_name.as_ref()) {
            let vrd = build_vrd_file(b);
            if !vrd.trim().is_empty() {
                out.push(DecompiledAssetFile {
                    rel_path: vrd_fname.to_string(),
                    category: DecompiledFileKind::ProceduralBones,
                    contents: vrd.into_bytes(),
                });
            }
        }
    }

    // 6) Skeletal Animation SMDs (anims/*.smd)
    if opts.extract_anim_smds {
        if let Some(ref lib) = anim_lib {
            let ani = ani_bytes.unwrap_or(&[]);
            for (idx, desc) in lib.anims.iter().enumerate() {
                if let Some(rel) = anim_rel_paths.get(idx) {
                    let is_delta = (desc.flags & 0x04) != 0;
                    let mut smd = String::with_capacity(4096);
                    smd.push_str("// Created by TSedit v0.7\n");
                    smd.push_str("version 1\n");
                    write_nodes_section(&mut smd, &raw_bones);
                    smd.push_str("skeleton\n");
                    let frames = desc.num_frames.max(1);
                    for f in 0..frames {
                        let _ = writeln!(smd, "  time {f}");
                        let t_sec = if desc.fps > 0.01 { f as f32 / desc.fps } else { 0.0 };
                        let sampled = lib.sample(idx, mdl_bytes, ani, t_sec);
                        for bi in 0..raw_bones.len() {
                            let (mut pos, mut rot) = if let Some(Some((p, q))) =
                                sampled.as_ref().and_then(|s| s.get(bi))
                            {
                                (*p, quat_to_source_euler_xyz(*q))
                            } else if is_delta {
                                ([0.0; 3], [0.0; 3])
                            } else {
                                (raw_bones[bi].pos, raw_bones[bi].rot)
                            };
                            if raw_bones[bi].parent == -1 && !is_delta {
                                pos = [pos[1], -pos[0], pos[2]];
                                rot[2] -= std::f32::consts::FRAC_PI_2;
                            }
                            let _ = writeln!(
                                smd,
                                "    {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                                bi, pos[0], pos[1], pos[2], rot[0], rot[1], rot[2]
                            );
                        }
                    }
                    smd.push_str("end\n");
                    out.push(DecompiledAssetFile {
                        rel_path: rel.clone(),
                        category: DecompiledFileKind::Animation,
                        contents: smd.into_bytes(),
                    });
                }
            }
        }
    }

    Ok(out)
}

#[derive(Clone)]
struct RawMdlBone {
    name: String,
    parent: i32,
    pos: [f32; 3],
    rot: [f32; 3],
    _flags: i32,
}

fn parse_raw_mdl_bones(mdl_bytes: &[u8]) -> Vec<RawMdlBone> {
    let num_bones = i32_at(mdl_bytes, 0x9C).unwrap_or(0).clamp(0, 1024) as usize;
    let bone_index = i32_at(mdl_bytes, 0xA0).unwrap_or(0).max(0) as usize;
    let mut bones = Vec::with_capacity(num_bones);
    for i in 0..num_bones {
        let base = bone_index + i * 216;
        if base + 0xB0 > mdl_bytes.len() {
            break;
        }
        let sz_name_off = i32_at(mdl_bytes, base).unwrap_or(0);
        let name = read_cstr_at(mdl_bytes, (base as isize + sz_name_off as isize).max(0) as usize);
        let parent = i32_at(mdl_bytes, base + 4).unwrap_or(-1);
        let pos = [
            f32_at(mdl_bytes, base + 0x20).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 0x24).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 0x28).unwrap_or(0.0),
        ];
        let rot = [
            f32_at(mdl_bytes, base + 0x3C).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 0x40).unwrap_or(0.0),
            f32_at(mdl_bytes, base + 0x44).unwrap_or(0.0),
        ];
        let flags = i32_at(mdl_bytes, base + 0xA0).unwrap_or(0);
        bones.push(RawMdlBone {
            name,
            parent,
            pos,
            rot,
            _flags: flags,
        });
    }
    bones
}

fn parse_extra_mdl_meta(mdl_bytes: &[u8]) -> ExtraMdlHeaderMeta {
    let mut m = ExtraMdlHeaderMeta::default();
    if mdl_bytes.len() < 0x150 {
        return m;
    }
    m.eye_pos = [
        f32_at(mdl_bytes, 0x50).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x54).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x58).unwrap_or(0.0),
    ];
    m.illum_pos = [
        f32_at(mdl_bytes, 0x5C).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x60).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x64).unwrap_or(0.0),
    ];
    m.hull_min = [
        f32_at(mdl_bytes, 0x68).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x6C).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x70).unwrap_or(0.0),
    ];
    m.hull_max = [
        f32_at(mdl_bytes, 0x74).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x78).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x7C).unwrap_or(0.0),
    ];
    m.view_bbmin = [
        f32_at(mdl_bytes, 0x80).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x84).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x88).unwrap_or(0.0),
    ];
    m.view_bbmax = [
        f32_at(mdl_bytes, 0x8C).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x90).unwrap_or(0.0),
        f32_at(mdl_bytes, 0x94).unwrap_or(0.0),
    ];
    m.flags = i32_at(mdl_bytes, 0x98).unwrap_or(0);

    // Bone controllers (0xA4/0xA8, 56 bytes each)
    let n_ctrl = i32_at(mdl_bytes, 0xA4).unwrap_or(0).clamp(0, 64) as usize;
    let ctrl_off = i32_at(mdl_bytes, 0xA8).unwrap_or(0).max(0) as usize;
    for i in 0..n_ctrl {
        let co = ctrl_off + i * 56;
        if co + 24 > mdl_bytes.len() {
            break;
        }
        m.controllers.push((
            i32_at(mdl_bytes, co).unwrap_or(0),
            i32_at(mdl_bytes, co + 4).unwrap_or(0),
            f32_at(mdl_bytes, co + 8).unwrap_or(0.0),
            f32_at(mdl_bytes, co + 12).unwrap_or(0.0),
            i32_at(mdl_bytes, co + 20).unwrap_or(0),
        ));
    }

    // IK chains (0x11C/0x120, 16 bytes each)
    let n_ik = i32_at(mdl_bytes, 0x11C).unwrap_or(0).clamp(0, 64) as usize;
    let ik_off = i32_at(mdl_bytes, 0x120).unwrap_or(0).max(0) as usize;
    for i in 0..n_ik {
        let io = ik_off + i * 16;
        if io + 16 > mdl_bytes.len() {
            break;
        }
        let sz = i32_at(mdl_bytes, io).unwrap_or(0);
        let ik_name = read_cstr_at(mdl_bytes, (io as isize + sz as isize).max(0) as usize);
        let num_links = i32_at(mdl_bytes, io + 8).unwrap_or(0).clamp(0, 32) as usize;
        let link_off = i32_at(mdl_bytes, io + 12).unwrap_or(0);
        let link_base = (io as isize + link_off as isize).max(0) as usize;
        let mut end_bone = -1;
        if num_links > 0 {
            let last_lo = link_base + (num_links - 1) * 28;
            if last_lo + 4 <= mdl_bytes.len() {
                end_bone = i32_at(mdl_bytes, last_lo).unwrap_or(-1);
            }
        }
        let axis_idx = i32_at(mdl_bytes, io + 4).unwrap_or(0);
        m.ikchains.push((ik_name, end_bone, axis_idx));
    }

    // Surfaceprop (0x134), Contents (0x140), Keyvalues (0x138/0x13C)
    let sp_off = i32_at(mdl_bytes, 0x134).unwrap_or(0).max(0) as usize;
    if sp_off > 0 && sp_off < mdl_bytes.len() {
        m.surfaceprop = read_cstr_at(mdl_bytes, sp_off);
    }
    let kv_off = i32_at(mdl_bytes, 0x138).unwrap_or(0).max(0) as usize;
    let kv_sz = i32_at(mdl_bytes, 0x13C).unwrap_or(0).clamp(0, 262144) as usize;
    if kv_off > 0 && kv_sz > 0 && kv_off + kv_sz <= mdl_bytes.len() {
        m.keyvalues = String::from_utf8_lossy(&mdl_bytes[kv_off..kv_off + kv_sz])
            .trim_end_matches('\0')
            .to_string();
    }
    m.contents = i32_at(mdl_bytes, 0x140).unwrap_or(0);
    m
}

fn collect_submodel_plans(
    mdl_bytes: &[u8],
    vtx_bytes: Option<&[u8]>,
    stem: &str,
    opts: &DecompileMdlOptions,
) -> Vec<SubmodelSmdPlan> {
    let mut plans = Vec::new();
    let mut used_names = HashSet::new();
    let num_bp = i32_at(mdl_bytes, 0xE8).unwrap_or(0).clamp(0, 256) as usize;
    let bp_idx = i32_at(mdl_bytes, 0xEC).unwrap_or(0).max(0) as usize;

    let vtx_num_bp = vtx_bytes.and_then(|b| i32_at(b, 28).ok()).unwrap_or(0).max(0) as usize;
    let vtx_bp_off = vtx_bytes.and_then(|b| i32_at(b, 32).ok()).unwrap_or(0).max(0) as usize;

    for bp in 0..num_bp {
        let bp_off = bp_idx + bp * 16;
        if bp_off + 16 > mdl_bytes.len() {
            break;
        }
        let num_models = i32_at(mdl_bytes, bp_off + 4).unwrap_or(0).clamp(0, 256) as usize;
        let model_idx = i32_at(mdl_bytes, bp_off + 12).unwrap_or(0);
        let models_base = (bp_off as isize + model_idx as isize).max(0) as usize;

        for m in 0..num_models {
            let m_off = models_base + m * 148;
            if m_off + 88 > mdl_bytes.len() {
                break;
            }
            let raw_mname = read_cstr_at(mdl_bytes, m_off);
            let num_meshes = i32_at(mdl_bytes, m_off + 72).unwrap_or(0);
            if raw_mname.is_empty() && num_meshes == 0 {
                continue;
            }
            let base_mstem = sanitize_stem(
                raw_mname
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("")
                    .rsplit_once('.')
                    .map(|(s, _)| s)
                    .unwrap_or(&raw_mname),
                &format!("body{bp}_model{m}"),
            );

            // Inspect VTX LOD count and switch points for this submodel
            let mut lod_count = 1usize;
            let mut switch_points = vec![0.0f32];
            if let Some(vtx) = vtx_bytes {
                if bp < vtx_num_bp {
                    let vbp = vtx_bp_off + bp * 8;
                    if vbp + 8 <= vtx.len() {
                        let v_models_cnt = i32_at(vtx, vbp).unwrap_or(0).max(0) as usize;
                        let v_model_off = i32_at(vtx, vbp + 4).unwrap_or(0);
                        let v_models_pos = (vbp as isize + v_model_off as isize).max(0) as usize;
                        if m < v_models_cnt {
                            let vm = v_models_pos + m * 8;
                            if vm + 8 <= vtx.len() {
                                let nl = i32_at(vtx, vm).unwrap_or(1).clamp(1, 16) as usize;
                                let lo = i32_at(vtx, vm + 4).unwrap_or(0);
                                let lpos = (vm as isize + lo as isize).max(0) as usize;
                                lod_count = nl;
                                switch_points.clear();
                                for li in 0..nl {
                                    let lp = lpos + li * 12;
                                    let sp = if lp + 12 <= vtx.len() {
                                        f32_at(vtx, lp + 8).unwrap_or(0.0)
                                    } else {
                                        0.0
                                    };
                                    switch_points.push(sp);
                                }
                            }
                        }
                    }
                }
            }

            let prefix = if opts.prefix_with_model_name
                && !base_mstem
                    .to_ascii_lowercase()
                    .starts_with(&stem.to_ascii_lowercase())
            {
                format!("{stem}_{base_mstem}")
            } else {
                base_mstem.clone()
            };

            for li in 0..lod_count {
                let candidate = if li == 0 {
                    prefix.clone()
                } else {
                    format!("{prefix}_lod{li}")
                };
                let fname = format!("{}.smd", make_unique_stem(&candidate, &mut used_names));
                plans.push(SubmodelSmdPlan {
                    bodypart_idx: bp,
                    model_idx: m,
                    lod_idx: li,
                    switch_point: *switch_points.get(li).unwrap_or(&0.0),
                    filename: fname,
                });
            }
        }
    }
    plans
}

fn read_vvd_source_verts(vvd_bytes: &[u8], target_lod: usize) -> Result<Vec<SourceVvdVert>> {
    if vvd_bytes.len() < 64 || &vvd_bytes[0..4] != b"IDSV" {
        return Err(VpkError::InvalidFormat("Invalid VVD header (expected IDSV)".into()));
    }
    let mut cur = Cursor::new(vvd_bytes);
    cur.set_position(12);
    let num_lods = cur.read_i32::<LittleEndian>()?.max(1) as usize;
    let mut lod_verts = [0i32; 8];
    for slot in &mut lod_verts {
        *slot = cur.read_i32::<LittleEndian>()?;
    }
    let num_fixups = cur.read_i32::<LittleEndian>()?.max(0) as usize;
    let fixup_start = cur.read_i32::<LittleEndian>()?.max(0) as usize;
    let vert_start = cur.read_i32::<LittleEndian>()?.max(0) as usize;
    let lod_clamped = target_lod.min(num_lods - 1);
    let total_raw = vvd_bytes.len().saturating_sub(vert_start) / 48;

    let read_one = |v: usize| -> Result<SourceVvdVert> {
        let base = vert_start + v * 48;
        let weights = [
            f32_at(vvd_bytes, base)?,
            f32_at(vvd_bytes, base + 4)?,
            f32_at(vvd_bytes, base + 8)?,
        ];
        let bones = [vvd_bytes[base + 12], vvd_bytes[base + 13], vvd_bytes[base + 14]];
        let num_bones = vvd_bytes[base + 15].clamp(1, 3);
        let pos = [
            f32_at(vvd_bytes, base + 16)?,
            f32_at(vvd_bytes, base + 20)?,
            f32_at(vvd_bytes, base + 24)?,
        ];
        let normal = [
            f32_at(vvd_bytes, base + 28)?,
            f32_at(vvd_bytes, base + 32)?,
            f32_at(vvd_bytes, base + 36)?,
        ];
        let uv = [f32_at(vvd_bytes, base + 40)?, f32_at(vvd_bytes, base + 44)?];
        Ok(SourceVvdVert {
            pos,
            normal,
            uv,
            bones,
            weights,
            num_bones,
        })
    };

    let mut verts = Vec::new();
    if num_fixups > 0 && fixup_start + num_fixups * 12 <= vvd_bytes.len() {
        for i in 0..num_fixups {
            let f_off = fixup_start + i * 12;
            let lod = i32_at(vvd_bytes, f_off)?;
            let src_id = i32_at(vvd_bytes, f_off + 4)?.max(0) as usize;
            let count = i32_at(vvd_bytes, f_off + 8)?.max(0) as usize;
            if lod >= lod_clamped as i32 {
                for v in src_id..(src_id + count).min(total_raw) {
                    verts.push(read_one(v)?);
                }
            }
        }
    } else {
        let count = (lod_verts[lod_clamped].max(0) as usize).min(total_raw);
        let count = if count == 0 { total_raw } else { count };
        for v in 0..count {
            verts.push(read_one(v)?);
        }
    }
    Ok(verts)
}

#[allow(clippy::too_many_arguments)]
fn build_mesh_smd(
    mdl_bytes: &[u8],
    vtx_bytes: &[u8],
    verts: &[SourceVvdVert],
    raw_bones: &[RawMdlBone],
    smd_materials: &[String],
    target_bp: usize,
    target_model: usize,
    target_lod: usize,
) -> String {
    let mut out = String::with_capacity(64 * 1024);
    out.push_str("// Created by TSedit v0.7\n");
    out.push_str("version 1\n");
    write_nodes_section(&mut out, raw_bones);
    write_bind_skeleton_section(&mut out, raw_bones);
    out.push_str("triangles\n");

    let mdl_version = i32_at(mdl_bytes, 4).unwrap_or(49);
    let bp_idx = i32_at(mdl_bytes, 0xEC).unwrap_or(0).max(0) as usize;
    let bp_off = bp_idx + target_bp * 16;
    if bp_off + 16 > mdl_bytes.len() {
        out.push_str("end\n");
        return out;
    }
    let m_off = (bp_off as isize + i32_at(mdl_bytes, bp_off + 12).unwrap_or(0) as isize).max(0)
        as usize
        + target_model * 148;
    if m_off + 88 > mdl_bytes.len() {
        out.push_str("end\n");
        return out;
    }
    let num_meshes = i32_at(mdl_bytes, m_off + 72).unwrap_or(0).max(0) as usize;
    let mesh_base = (m_off as isize + i32_at(mdl_bytes, m_off + 76).unwrap_or(0) as isize).max(0)
        as usize;
    let base_vertex_idx = i32_at(mdl_bytes, m_off + 84).unwrap_or(0) / 48;

    let vtx_num_bp = i32_at(vtx_bytes, 28).unwrap_or(0).max(0) as usize;
    let vtx_bp_off = i32_at(vtx_bytes, 32).unwrap_or(0).max(0) as usize;
    if target_bp >= vtx_num_bp {
        out.push_str("end\n");
        return out;
    }
    let vbp = vtx_bp_off + target_bp * 8;
    let v_models_pos = (vbp as isize + i32_at(vtx_bytes, vbp + 4).unwrap_or(0) as isize).max(0)
        as usize;
    let vm = v_models_pos + target_model * 8;
    if vm + 8 > vtx_bytes.len() {
        out.push_str("end\n");
        return out;
    }
    let num_lods = i32_at(vtx_bytes, vm).unwrap_or(1).max(1) as usize;
    let lods_pos = (vm as isize + i32_at(vtx_bytes, vm + 4).unwrap_or(0) as isize).max(0) as usize;
    let use_lod = target_lod.min(num_lods - 1);
    let lod_pos = lods_pos + use_lod * 12;
    if lod_pos + 12 > vtx_bytes.len() {
        out.push_str("end\n");
        return out;
    }
    let vtx_num_meshes = i32_at(vtx_bytes, lod_pos).unwrap_or(0).max(0) as usize;
    let meshes_pos =
        (lod_pos as isize + i32_at(vtx_bytes, lod_pos + 4).unwrap_or(0) as isize).max(0) as usize;

    for mesh_idx in 0..num_meshes.min(vtx_num_meshes) {
        let k_off = mesh_base + mesh_idx * 116;
        if k_off + 16 > mdl_bytes.len() {
            break;
        }
        let mat_idx = i32_at(mdl_bytes, k_off).unwrap_or(0).max(0) as usize;
        let v_offset = i32_at(mdl_bytes, k_off + 12).unwrap_or(0);
        let mat_name = smd_materials
            .get(mat_idx)
            .map(|s| s.as_str())
            .unwrap_or("material_0");

        let mesh_pos = meshes_pos + mesh_idx * 9;
        if mesh_pos + 9 > vtx_bytes.len() {
            break;
        }
        let num_sg = i32_at(vtx_bytes, mesh_pos).unwrap_or(0).max(0) as usize;
        let sg_base = (mesh_pos as isize + i32_at(vtx_bytes, mesh_pos + 4).unwrap_or(0) as isize)
            .max(0) as usize;
        if num_sg == 0 || sg_base + 25 > vtx_bytes.len() {
            continue;
        }

        let sg_stride = detect_sg_stride(vtx_bytes, sg_base, num_sg, mdl_version);
        let strip_stride = detect_st_stride(vtx_bytes, sg_base, sg_stride);

        for sg_i in 0..num_sg {
            let sg_pos = sg_base + sg_i * sg_stride;
            if sg_pos + sg_stride > vtx_bytes.len() {
                break;
            }
            let num_verts = i32_at(vtx_bytes, sg_pos).unwrap_or(0).max(0) as usize;
            let vert_off = i32_at(vtx_bytes, sg_pos + 4).unwrap_or(0);
            let num_indices = i32_at(vtx_bytes, sg_pos + 8).unwrap_or(0).max(0) as usize;
            let index_off = i32_at(vtx_bytes, sg_pos + 12).unwrap_or(0);
            let num_strips = i32_at(vtx_bytes, sg_pos + 16).unwrap_or(0).max(0) as usize;
            let strip_off = i32_at(vtx_bytes, sg_pos + 20).unwrap_or(0);

            let verts_pos = (sg_pos as isize + vert_off as isize).max(0) as usize;
            let indices_pos = (sg_pos as isize + index_off as isize).max(0) as usize;
            let strips_pos = (sg_pos as isize + strip_off as isize).max(0) as usize;

            for st_i in 0..num_strips {
                let st_pos = strips_pos + st_i * strip_stride;
                if st_pos + strip_stride > vtx_bytes.len() {
                    break;
                }
                let st_num_indices = i32_at(vtx_bytes, st_pos).unwrap_or(0).max(0) as usize;
                let st_index_off = i32_at(vtx_bytes, st_pos + 4).unwrap_or(0).max(0) as usize;
                let st_flags = vtx_bytes[st_pos + 18];

                let lookup = |local_idx_pos: usize| -> Option<&SourceVvdVert> {
                    let bp = indices_pos + local_idx_pos * 2;
                    if bp + 2 > vtx_bytes.len() {
                        return None;
                    }
                    let sg_vi = u16::from_le_bytes([vtx_bytes[bp], vtx_bytes[bp + 1]]) as usize;
                    if sg_vi >= num_verts {
                        return None;
                    }
                    let vp = verts_pos + sg_vi * 9 + 4;
                    if vp + 2 > vtx_bytes.len() {
                        return None;
                    }
                    let orig_id = u16::from_le_bytes([vtx_bytes[vp], vtx_bytes[vp + 1]]) as i32;
                    let gid = base_vertex_idx + v_offset + orig_id;
                    (gid >= 0).then(|| verts.get(gid as usize)).flatten()
                };

                let write_tri = |out: &mut String, a: &SourceVvdVert, b: &SourceVvdVert, c: &SourceVvdVert| {
                    out.push_str(mat_name);
                    out.push('\n');
                    write_smd_vert_line(out, a);
                    write_smd_vert_line(out, b);
                    write_smd_vert_line(out, c);
                };

                if (st_flags & 0x02) != 0 {
                    for k in 0..st_num_indices.saturating_sub(2) {
                        let p0 = st_index_off + k;
                        if p0 + 2 >= num_indices {
                            break;
                        }
                        if let (Some(a), Some(b), Some(c)) = (lookup(p0), lookup(p0 + 1), lookup(p0 + 2)) {
                            if k % 2 == 0 {
                                write_tri(&mut out, a, c, b);
                            } else {
                                write_tri(&mut out, a, b, c);
                            }
                        }
                    }
                } else {
                    for k in (0..st_num_indices.saturating_sub(2)).step_by(3) {
                        let p0 = st_index_off + k;
                        if p0 + 2 >= num_indices {
                            break;
                        }
                        if let (Some(a), Some(b), Some(c)) = (lookup(p0), lookup(p0 + 1), lookup(p0 + 2)) {
                            write_tri(&mut out, a, c, b);
                        }
                    }
                }
            }
        }
    }

    out.push_str("end\n");
    out
}

fn write_smd_vert_line(out: &mut String, v: &SourceVvdVert) {
    let primary = v.bones[0] as usize;
    let _ = write!(
        out,
        "  {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {}",
        primary,
        v.pos[0],
        v.pos[1],
        v.pos[2],
        v.normal[0],
        v.normal[1],
        v.normal[2],
        v.uv[0],
        1.0 - v.uv[1],
        v.num_bones
    );
    for l in 0..v.num_bones as usize {
        let _ = write!(out, " {} {:.6}", v.bones[l], v.weights[l]);
    }
    out.push('\n');
}

fn build_physics_smd(
    phy: &MdlPhyData,
    baked_bones: &[MdlBone],
    raw_bones: &[RawMdlBone],
) -> String {
    let mut out = String::with_capacity(16 * 1024);
    out.push_str("// Created by TSedit v0.7\n");
    out.push_str("version 1\n");
    write_nodes_section(&mut out, raw_bones);
    write_bind_skeleton_section(&mut out, raw_bones);
    out.push_str("triangles\n");

    let xform_bone = |bi: usize, v_src: [f32; 3]| -> [f32; 3] {
        if let Some(bone) = baked_bones.get(bi) {
            vector_itransform_3x4(v_src, &bone.pose_to_bone)
        } else {
            v_src
        }
    };

    for hull in &phy.hulls {
        let bi = if hull.bone >= 0 && (hull.bone as usize) < raw_bones.len() {
            hull.bone as usize
        } else {
            0
        };
        for tri in hull.tris.chunks_exact(3) {
            let p0 = xform_bone(bi, hull.verts_src[tri[0] as usize]);
            let p1 = xform_bone(bi, hull.verts_src[tri[1] as usize]);
            let p2 = xform_bone(bi, hull.verts_src[tri[2] as usize]);
            let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let n = norm3([
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]);
            out.push_str("  phy\n");
            for pt in [p0, p2, p1] {
                let _ = writeln!(
                    out,
                    "    {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} 0 0",
                    bi, pt[0], pt[1], pt[2], n[0], n[1], n[2]
                );
            }
        }
    }
    out.push_str("end\n");
    out
}

fn build_vta_file(baked: &BakedModel, raw_bones: &[RawMdlBone], verts: &[SourceVvdVert]) -> String {
    let mut out = String::with_capacity(32 * 1024);
    out.push_str("// Created by TSedit v0.7\n");
    out.push_str("version 1\n");
    write_nodes_section(&mut out, raw_bones);
    write_bind_skeleton_section(&mut out, raw_bones);
    out.push_str("vertexanimation\n");

    let mut affected: BTreeSet<u32> = BTreeSet::new();
    for m in &baked.flex_morphs {
        for d in &m.deltas {
            affected.insert(d.vert_idx);
        }
    }
    out.push_str("  time 0 # defaultflex\n");
    for &vid in &affected {
        if let Some(v) = verts.get(vid as usize) {
            let _ = writeln!(
                out,
                "    {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                vid, v.pos[0], v.pos[1], v.pos[2], v.normal[0], v.normal[1], v.normal[2]
            );
        }
    }

    let mut by_flex: BTreeMap<usize, Vec<(u32, [f32; 3], [f32; 3])>> = BTreeMap::new();
    for m in &baked.flex_morphs {
        let entry = by_flex.entry(m.flex_desc).or_default();
        for d in &m.deltas {
            entry.push((d.vert_idx, d.delta_src, d.ndelta_src));
        }
    }

    for (frame_idx, (fd_idx, deltas)) in by_flex.iter().enumerate() {
        let fname = baked
            .flex_descs
            .get(*fd_idx)
            .map(|s| s.as_str())
            .unwrap_or("flex");
        let _ = writeln!(out, "  time {} # {fname}", frame_idx + 1);
        for &(vid, dp, dn) in deltas {
            if let Some(v) = verts.get(vid as usize) {
                let p = [v.pos[0] + dp[0], v.pos[1] + dp[1], v.pos[2] + dp[2]];
                let n = norm3([v.normal[0] + dn[0], v.normal[1] + dn[1], v.normal[2] + dn[2]]);
                let _ = writeln!(
                    out,
                    "    {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                    vid, p[0], p[1], p[2], n[0], n[1], n[2]
                );
            }
        }
    }

    out.push_str("end\n");
    out
}

fn build_vrd_file(baked: &BakedModel) -> String {
    let mut out = String::new();
    let bone_name = |idx: i32| -> &str {
        if idx >= 0 {
            baked
                .bones
                .get(idx as usize)
                .map(|b| b.name.as_str())
                .unwrap_or("")
        } else {
            ""
        }
    };
    for bone in &baked.bones {
        match bone.proc_bone {
            Some(MdlBoneProc::QuatInterp(ref qi)) => {
                let parent_name = bone_name(bone.parent);
                let ctrl_name = bone_name(qi.control_bone);
                let _ = writeln!(
                    out,
                    "<helper> \"{}\" \"{}\" \"\" \"{}\"",
                    bone.name, parent_name, ctrl_name
                );
                for tr in &qi.triggers {
                    let tol_deg = if tr.inv_tolerance.abs() > 1e-5 {
                        (1.0 / tr.inv_tolerance).to_degrees()
                    } else {
                        90.0
                    };
                    let trig_e = quat_to_source_euler_xyz(tr.trigger_quat);
                    let bone_e = quat_to_source_euler_xyz(tr.quat);
                    let _ = writeln!(
                        out,
                        "<trigger> {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.3} {:.3} {:.3}",
                        tol_deg,
                        trig_e[0].to_degrees(),
                        trig_e[1].to_degrees(),
                        trig_e[2].to_degrees(),
                        bone_e[0].to_degrees(),
                        bone_e[1].to_degrees(),
                        bone_e[2].to_degrees(),
                        tr.pos_src[0],
                        tr.pos_src[1],
                        tr.pos_src[2]
                    );
                }
                out.push('\n');
            }
            Some(MdlBoneProc::AimAt(ref aa)) => {
                let parent_name = bone_name(aa.parent);
                let target_name = if aa.is_attachment {
                    baked
                        .ext
                        .attachments
                        .get(aa.aim_index.max(0) as usize)
                        .map(|a| a.name.as_str())
                        .unwrap_or("")
                } else {
                    bone_name(aa.aim_index)
                };
                let _ = writeln!(
                    out,
                    "<aimconstraint> \"{}\" \"{}\" \"{}\" aim {:.3} {:.3} {:.3} up {:.3} {:.3} {:.3}",
                    bone.name,
                    parent_name,
                    target_name,
                    aa.aim_vector_src[0],
                    aa.aim_vector_src[1],
                    aa.aim_vector_src[2],
                    aa.up_vector_src[0],
                    aa.up_vector_src[1],
                    aa.up_vector_src[2],
                );
            }
            None => {}
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn generate_mdl_qc(
    stem: &str,
    mdl_name: &str,
    meta: &ExtraMdlHeaderMeta,
    baked: Option<&BakedModel>,
    raw_bones: &[RawMdlBone],
    plans: &[SubmodelSmdPlan],
    cdmaterials: &[String],
    smd_materials: &[String],
    vta_name: Option<&str>,
    vrd_name: Option<&str>,
    phy_name: Option<&str>,
    anim_lib: Option<&StudioAnimLib>,
    anim_rel_paths: &[String],
    phy_data: Option<&MdlPhyData>,
    opts: &DecompileMdlOptions,
) -> String {
    let mut qc = String::with_capacity(8192);
    qc.push_str("// Created by TSedit v0.7\n\n");
    let model_path = if mdl_name.is_empty() {
        format!("{stem}.mdl")
    } else {
        mdl_name.replace('\\', "/")
    };
    let _ = writeln!(qc, "$modelname \"{model_path}\"\n");

    if (meta.flags & 0x0000_0010) != 0 {
        qc.push_str("$staticprop\n");
    }
    if (meta.flags & 0x0001_0000) != 0 {
        qc.push_str("$ambientboost\n");
    }
    if (meta.flags & 0x0000_2000) != 0 {
        qc.push_str("$noforcedfade\n");
    }
    if (meta.flags & 0x0000_1000) != 0 {
        qc.push_str("$forcephonemecrossfade\n");
    }
    if (meta.flags & 0x0020_0000) != 0 {
        qc.push_str("$mostlyopaque\n");
    } else if (meta.flags & 0x0000_0080) != 0 {
        qc.push_str("$opaque\n");
    }
    if (meta.flags & 0x2000_0000) != 0 {
        qc.push_str("$casttextureshadows\n");
    }
    if (meta.flags & 0x0000_0200) != 0 {
        qc.push_str("$donotcastshadows\n");
    }

    // Bodygroups & primary $model block (with eyeballs / flexes when present)
    if let Some(b) = baked {
        let mut by_bp: BTreeMap<usize, Vec<&SubmodelSmdPlan>> = BTreeMap::new();
        for p in plans.iter().filter(|p| p.lod_idx == 0) {
            by_bp.entry(p.bodypart_idx).or_default().push(p);
        }
        let has_facial = !b.eyeballs.is_empty() || vta_name.is_some();
        for (bp_idx, bp) in b.bodyparts.iter().enumerate() {
            let bp_plans = by_bp.get(&bp_idx).map(|v| v.as_slice()).unwrap_or(&[]);
            if bp_idx == 0 && has_facial {
                if let Some(first_plan) = bp_plans.first() {
                    let _ = writeln!(qc, "\n$model \"{}\" \"{}\"\n{{", bp.name, first_plan.filename);
                    for (ei, eb) in b.eyeballs.iter().enumerate() {
                        let bname = b.bones.get(eb.bone.max(0) as usize).map(|bn| bn.name.as_str()).unwrap_or("root");
                        let eb_pos = if let Some(bone) = b.bones.get(eb.bone.max(0) as usize) {
                            vector_itransform_3x4(eb.org_src, &bone.pose_to_bone)
                        } else {
                            eb.org_src
                        };
                        let mat = smd_materials.get(eb.texture.max(0) as usize).map(|s| s.as_str()).unwrap_or("eyeball");
                        let angle = eb.z_offset.atan().to_degrees();
                        let iscale = if eb.iris_scale.abs() > 1e-4 { 1.0 / eb.iris_scale } else { 0.5 };
                        let ename = if eb.name.is_empty() { format!("eye_{ei}") } else { eb.name.clone() };
                        let _ = writeln!(
                            qc,
                            "\teyeball \"{ename}\" \"{bname}\" {:.6} {:.6} {:.6} \"{mat}\" {:.4} {:.4} \"iris_unused\" {:.4}",
                            eb_pos[0], eb_pos[1], eb_pos[2], eb.radius * 2.0, angle, iscale
                        );
                    }
                    if let Some(vta) = vta_name {
                        let _ = writeln!(qc, "\n\tflexfile \"{vta}\"\n\t{{");
                        qc.push_str("\t\tdefaultflex frame 0\n");
                        let mut uniq_fd = BTreeSet::new();
                        let mut frame_num = 1usize;
                        for m in &b.flex_morphs {
                            if uniq_fd.insert(m.flex_desc) {
                                let fnm = b.flex_descs.get(m.flex_desc).map(|s| s.as_str()).unwrap_or("flex");
                                let _ = writeln!(qc, "\t\tflex \"{fnm}\" frame {frame_num}");
                                frame_num += 1;
                            }
                        }
                        qc.push_str("\t}\n");
                    }
                    for fc in &b.flex_controllers {
                        let _ = writeln!(
                            qc,
                            "\tflexcontroller {} range {:.4} {:.4} \"{}\"",
                            if fc.group.is_empty() { "phoneme" } else { &fc.group },
                            fc.min,
                            fc.max,
                            fc.name
                        );
                    }
                    for rule in &b.flex_rules {
                        if let Some(fd) = b.flex_descs.get(rule.flex_desc) {
                            let expr = format_flex_rule_infix(&rule.ops, &b.flex_controllers, &b.flex_descs);
                            let _ = writeln!(qc, "\t%{fd} = {expr}");
                        }
                    }
                    qc.push_str("}\n");
                    continue;
                }
            }

            let _ = writeln!(qc, "\n$bodygroup \"{}\"\n{{", bp.name);
            for (mi, mn) in bp.model_names.iter().enumerate() {
                if let Some(p) = bp_plans.iter().find(|p| p.model_idx == mi) {
                    let _ = writeln!(qc, "\tstudio \"{}\"", p.filename);
                } else if mn.eq_ignore_ascii_case("blank") || mn.starts_with("submodel_") {
                    qc.push_str("\tblank\n");
                }
            }
            qc.push_str("}\n");
        }

        // $lod blocks
        let mut by_switch: BTreeMap<i32, Vec<(&str, &str)>> = BTreeMap::new();
        for p in plans.iter().filter(|p| p.lod_idx > 0) {
            if let Some(ref_p) = plans
                .iter()
                .find(|r| r.lod_idx == 0 && r.bodypart_idx == p.bodypart_idx && r.model_idx == p.model_idx)
            {
                let key = if p.switch_point < 0.0 {
                    i32::MAX
                } else {
                    (p.switch_point * 100.0).round() as i32
                };
                by_switch.entry(key).or_default().push((&ref_p.filename, &p.filename));
            }
        }
        for (key, pairs) in by_switch {
            if key == i32::MAX {
                qc.push_str("\n$shadowlod\n{\n");
            } else {
                let _ = writeln!(qc, "\n$lod {:.2}\n{{", key as f32 / 100.0);
            }
            for (orig, rep) in pairs {
                let _ = writeln!(qc, "\treplacemodel \"{orig}\" \"{rep}\"");
            }
            qc.push_str("}\n");
        }
    }

    if !meta.surfaceprop.is_empty() {
        let _ = writeln!(qc, "\n$surfaceprop \"{}\"", meta.surfaceprop);
    }
    if meta.contents != 0 {
        let _ = writeln!(qc, "$contents \"{}\"", contents_flag_name(meta.contents));
    }
    let _ = writeln!(
        qc,
        "$illumposition {:.3} {:.3} {:.3}",
        meta.illum_pos[0], meta.illum_pos[1], meta.illum_pos[2]
    );
    if meta.eye_pos != [0.0; 3] {
        let _ = writeln!(
            qc,
            "$eyeposition {:.3} {:.3} {:.3}",
            meta.eye_pos[0], meta.eye_pos[1], meta.eye_pos[2]
        );
    }

    qc.push('\n');
    for dir in cdmaterials {
        let _ = writeln!(qc, "$cdmaterials \"{dir}\"");
    }

    if let Some(b) = baked {
        if b.skins.len() > 1 {
            qc.push_str("\n$texturegroup \"skinfamilies\"\n{\n");
            for fam in &b.skins {
                let names: Vec<String> = fam
                    .iter()
                    .map(|&idx| {
                        format!(
                            "\"{}\"",
                            smd_materials
                                .get(idx.max(0) as usize)
                                .map(|s| s.as_str())
                                .unwrap_or("unknown")
                        )
                    })
                    .collect();
                let _ = writeln!(qc, "\t{{ {} }}", names.join(" "));
            }
            qc.push_str("}\n");
        }

        if !b.ext.attachments.is_empty() {
            qc.push('\n');
            for att in &b.ext.attachments {
                let bn = b.bones.get(att.bone.max(0) as usize).map(|x| x.name.as_str()).unwrap_or("");
                let lx = att.local_src[0][3];
                let ly = att.local_src[1][3];
                let lz = att.local_src[2][3];
                let rot = mat3x4_to_euler_deg(&att.local_src);
                let _ = writeln!(
                    qc,
                    "$attachment \"{}\" \"{}\" {:.3} {:.3} {:.3} rotate {:.2} {:.2} {:.2}",
                    att.name, bn, lx, ly, lz, rot[0], rot[1], rot[2]
                );
            }
        }

        let _ = writeln!(
            qc,
            "\n$cbox {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
            meta.view_bbmin[0], meta.view_bbmin[1], meta.view_bbmin[2],
            meta.view_bbmax[0], meta.view_bbmax[1], meta.view_bbmax[2]
        );
        let _ = writeln!(
            qc,
            "$bbox {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
            meta.hull_min[0], meta.hull_min[1], meta.hull_min[2],
            meta.hull_max[0], meta.hull_max[1], meta.hull_max[2]
        );
        for hbs in &b.ext.hitbox_sets {
            let _ = writeln!(qc, "$hboxset \"{}\"", hbs.name);
            for hb in &hbs.hitboxes {
                let bn = b.bones.get(hb.bone.max(0) as usize).map(|x| x.name.as_str()).unwrap_or("");
                let _ = writeln!(
                    qc,
                    "$hbox {} \"{}\" {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                    hb.group,
                    bn,
                    hb.bbmin_src[0],
                    hb.bbmin_src[1],
                    hb.bbmin_src[2],
                    hb.bbmax_src[0],
                    hb.bbmax_src[1],
                    hb.bbmax_src[2]
                );
            }
        }
    }

    for &(bone_idx, axis, start, end, rest) in &meta.controllers {
        let bn = raw_bones.get(bone_idx.max(0) as usize).map(|b| b.name.as_str()).unwrap_or("root");
        let _ = writeln!(qc, "$controller {rest} \"{bn}\" {axis} {start:.3} {end:.3}");
    }

    if opts.include_define_bones {
        qc.push('\n');
        for b in raw_bones {
            let pname = if b.parent >= 0 {
                raw_bones.get(b.parent as usize).map(|p| p.name.as_str()).unwrap_or("")
            } else {
                ""
            };
            let _ = writeln!(
                qc,
                "$definebone \"{}\" \"{}\" {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} 0 0 0 0 0 0",
                b.name,
                pname,
                b.pos[0],
                b.pos[1],
                b.pos[2],
                b.rot[1].to_degrees(),
                b.rot[2].to_degrees(),
                b.rot[0].to_degrees()
            );
        }
    }

    if let Some(vrd) = vrd_name {
        let _ = writeln!(qc, "\n$proceduralbones \"{vrd}\"");
    }
    if let Some(b) = baked {
        for bone in &b.bones {
            if let Some(ref j) = bone.jiggle {
                let _ = writeln!(
                    qc,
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
    }

    if let Some(lib) = anim_lib {
        if !lib.pose_params.is_empty() {
            qc.push('\n');
            for pp in &lib.pose_params {
                if pp.loop_range.abs() > 1e-4 {
                    let _ = writeln!(qc, "$poseparameter \"{}\" {:.2} {:.2} loop {:.2}", pp.name, pp.start, pp.end, pp.loop_range);
                } else {
                    let _ = writeln!(qc, "$poseparameter \"{}\" {:.2} {:.2}", pp.name, pp.start, pp.end);
                }
            }
        }
        for (ik_name, end_bone, _) in &meta.ikchains {
            let bn = raw_bones.get((*end_bone).max(0) as usize).map(|b| b.name.as_str()).unwrap_or("");
            if !ik_name.is_empty() && !bn.is_empty() {
                let _ = writeln!(qc, "$ikchain \"{ik_name}\" \"{bn}\" knee 0.707 0.707 0");
            }
        }
        let mut emitted_anims = HashSet::new();
        for seq in &lib.sequences {
            let first_idx = seq.blend_anims.first().copied().unwrap_or(0).max(0) as usize;
            let anim_path = anim_rel_paths.get(first_idx).map(|s| s.as_str()).unwrap_or("idle.smd");
            emitted_anims.insert(first_idx);
            let _ = writeln!(qc, "\n$sequence \"{}\" {{", seq.name);
            let _ = writeln!(qc, "\t\"{anim_path}\"");
            if seq.blend_anims.len() > 1 {
                for &bi in &seq.blend_anims[1..] {
                    if let Some(p) = anim_rel_paths.get(bi.max(0) as usize) {
                        emitted_anims.insert(bi.max(0) as usize);
                        let _ = writeln!(qc, "\t\"{p}\"");
                    }
                }
                if seq.groupsize[0] > 1 {
                    let _ = writeln!(qc, "\tblendwidth {}", seq.groupsize[0]);
                }
                for k in 0..2 {
                    if let Some(pp) = lib.pose_params.get(seq.param_index[k].max(0) as usize) {
                        if seq.param_index[k] >= 0 {
                            let _ = writeln!(qc, "\tblend \"{}\" {:.2} {:.2}", pp.name, seq.param_start[k], seq.param_end[k]);
                        }
                    }
                }
            }
            if !seq.activity_name.is_empty() {
                let _ = writeln!(qc, "\tactivity \"{}\" 1", seq.activity_name);
            }
            let anim_desc = lib.anims.get(first_idx);
            let fps = anim_desc.map(|a| a.fps).unwrap_or(30.0);
            let frames = anim_desc.map(|a| a.num_frames).unwrap_or(1).max(1);
            for ev in &seq.events {
                let fidx = ((ev.cycle * (frames.saturating_sub(1)) as f32).round() as i32).max(0);
                if ev.options.is_empty() {
                    let _ = writeln!(qc, "\t{{ event {} {fidx} }}", ev.event_id);
                } else {
                    let _ = writeln!(qc, "\t{{ event {} {fidx} \"{}\" }}", ev.event_id, ev.options);
                }
            }
            if (seq.flags & 0x01) != 0 {
                qc.push_str("\tloop\n");
            }
            let _ = writeln!(qc, "\tfps {fps:.2}");
            qc.push_str("}\n");
        }
        // Any remaining standalone animations not bound to a $sequence
        for (i, a) in lib.anims.iter().enumerate() {
            if !emitted_anims.contains(&i) {
                if let Some(p) = anim_rel_paths.get(i) {
                    let _ = writeln!(qc, "$animation \"{}\" \"{p}\" fps {:.2}", a.name, a.fps.max(1.0));
                }
            }
        }
    }

    if let Some(b) = baked {
        for inc in &b.include_models {
            let _ = writeln!(qc, "$includemodel \"{inc}\"");
        }
    }

    if let (Some(pf), Some(pd)) = (phy_name, phy_data) {
        let total_mass: f32 = pd.solids.iter().map(|s| s.mass).sum::<f32>().max(1.0);
        if pd.solids.len() <= 1 && pd.hulls.len() <= 1 {
            let _ = writeln!(qc, "\n$collisionmodel \"{pf}\"\n{{\n\t$mass {total_mass:.2}\n\t$concave\n}}");
        } else {
            let _ = writeln!(qc, "\n$collisionjoints \"{pf}\"\n{{\n\t$mass {total_mass:.2}\n\t$inertia 10.00\n\t$damping 0.05\n\t$rotdamping 5.00");
            if let Some(root) = pd.solids.first() {
                if !root.name.is_empty() {
                    let _ = writeln!(qc, "\t$rootbone \"{}\"", root.name);
                }
            }
            for c in &pd.constraints {
                let child_name = pd
                    .solids
                    .iter()
                    .find(|s| s.index == c.child)
                    .map(|s| s.name.as_str())
                    .unwrap_or("joint");
                let _ = writeln!(qc, "\t$jointconstrain \"{child_name}\" x limit {:.2} {:.2} 0.00", c.xmin, c.xmax);
                let _ = writeln!(qc, "\t$jointconstrain \"{child_name}\" y limit {:.2} {:.2} 0.00", c.ymin, c.ymax);
                let _ = writeln!(qc, "\t$jointconstrain \"{child_name}\" z limit {:.2} {:.2} 0.00", c.zmin, c.zmax);
            }
            qc.push_str("}\n");
        }
    }

    if !meta.keyvalues.trim().is_empty() {
        let _ = writeln!(qc, "\n$keyvalues\n{}", meta.keyvalues.trim());
    }

    qc
}

fn write_nodes_section(out: &mut String, bones: &[RawMdlBone]) {
    out.push_str("nodes\n");
    for (i, b) in bones.iter().enumerate() {
        let _ = writeln!(out, "  {i} \"{}\" {}", b.name, b.parent);
    }
    out.push_str("end\n");
}

fn write_bind_skeleton_section(out: &mut String, bones: &[RawMdlBone]) {
    out.push_str("skeleton\n  time 0\n");
    for (i, b) in bones.iter().enumerate() {
        let _ = writeln!(
            out,
            "    {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
            i, b.pos[0], b.pos[1], b.pos[2], b.rot[0], b.rot[1], b.rot[2]
        );
    }
    out.push_str("end\n");
}

fn split_materials(
    dirs: &[String],
    mats: &[String],
    strip_paths: bool,
) -> (Vec<String>, Vec<String>) {
    let mut cd_dirs: Vec<String> = dirs.iter().map(|d| d.replace('\\', "/")).collect();
    let mut out_mats = Vec::with_capacity(mats.len());
    for m in mats {
        let norm = m.replace('\\', "/");
        if strip_paths {
            if let Some((dir, fname)) = norm.rsplit_once('/') {
                let d_slash = format!("{}/", dir.trim_end_matches('/'));
                if !cd_dirs.iter().any(|existing| existing.eq_ignore_ascii_case(&d_slash)) {
                    cd_dirs.insert(0, d_slash);
                }
                out_mats.push(fname.to_string());
            } else {
                out_mats.push(norm);
            }
        } else {
            out_mats.push(norm);
        }
    }
    (cd_dirs, out_mats)
}

fn format_flex_rule_infix(
    ops: &[MdlFlexOp],
    fcs: &[crate::mdl::MdlFlexController],
    fds: &[String],
) -> String {
    let mut st: Vec<String> = Vec::new();
    for op in ops {
        match *op {
            MdlFlexOp::Const(v) => st.push(format!("{v:.4}")),
            MdlFlexOp::Fetch1(i) => {
                let n = fcs.get(i).map(|c| c.name.as_str()).unwrap_or("ctrl");
                st.push(n.to_string());
            }
            MdlFlexOp::Fetch2(i) => {
                let n = fds.get(i).map(|c| c.as_str()).unwrap_or("flex");
                st.push(format!("%{n}"));
            }
            MdlFlexOp::Add => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("({l} + {r})"));
                }
            }
            MdlFlexOp::Sub => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("({l} - {r})"));
                }
            }
            MdlFlexOp::Mul => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("({l} * {r})"));
                }
            }
            MdlFlexOp::Div => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("({l} / {r})"));
                }
            }
            MdlFlexOp::Neg => {
                if let Some(v) = st.pop() {
                    st.push(format!("(-{v})"));
                }
            }
            MdlFlexOp::Max => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("max({l}, {r})"));
                }
            }
            MdlFlexOp::Min => {
                if st.len() >= 2 {
                    let r = st.pop().unwrap();
                    let l = st.pop().unwrap();
                    st.push(format!("min({l}, {r})"));
                }
            }
            MdlFlexOp::Combo(cnt) => {
                let n = cnt.max(1).min(st.len());
                let start = st.len() - n;
                let expr = st.drain(start..).collect::<Vec<_>>().join(" * ");
                st.push(format!("({expr})"));
            }
            MdlFlexOp::Dominate(cnt) => {
                let n = cnt.max(1).min(st.len().saturating_sub(1));
                if n > 0 && st.len() > n {
                    let start = st.len() - n;
                    let dom = st.drain(start..).collect::<Vec<_>>().join(" * ");
                    let target = st.pop().unwrap();
                    st.push(format!("({target} * (1 - ({dom})))"));
                }
            }
            MdlFlexOp::TwoWay0(i) | MdlFlexOp::TwoWay1(i) | MdlFlexOp::NWay(i) => {
                let n = fcs.get(i).map(|c| c.name.as_str()).unwrap_or("ctrl");
                st.push(n.to_string());
            }
            MdlFlexOp::Exp => {
                if let Some(v) = st.pop() {
                    st.push(format!("exp({v})"));
                }
            }
            MdlFlexOp::DmeLowerEyelid(i) | MdlFlexOp::DmeUpperEyelid(i) => {
                let n = fcs.get(i).map(|c| c.name.as_str()).unwrap_or("eyelid");
                st.push(n.to_string());
            }
        }
    }
    st.pop().unwrap_or_else(|| "0.0".to_string())
}

fn make_anim_smd_rel_path(
    stem: &str,
    anim_name: &str,
    idx: usize,
    in_subfolder: bool,
    used: &mut HashSet<String>,
) -> String {
    let raw = anim_name.trim_start_matches('@');
    let clean = sanitize_stem(raw, &format!("anim_{idx}"));
    let base = if in_subfolder {
        format!("{stem}_anims/{clean}")
    } else {
        format!("{stem}_anim_{clean}")
    };
    let uniq = make_unique_stem(&base, used);
    format!("{uniq}.smd")
}

fn make_unique_stem(base: &str, used: &mut HashSet<String>) -> String {
    let lower = base.to_ascii_lowercase();
    if used.insert(lower) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}_{n}");
        if used.insert(cand.to_ascii_lowercase()) {
            return cand;
        }
        n += 1;
    }
}

fn mdl_stem_from_path(rel_path: &str, mdl_name: &str) -> String {
    let p = rel_path.replace('\\', "/");
    let chosen = if !p.trim().is_empty() { p } else { mdl_name.replace('\\', "/") };
    let fname = chosen.rsplit('/').next().unwrap_or("model");
    let base = fname.rsplit_once('.').map(|(s, _)| s).unwrap_or(fname);
    sanitize_stem(base, "model")
}

fn sanitize_stem(s: &str, fallback: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn contents_flag_name(c: i32) -> &'static str {
    if (c & 0x20) != 0 {
        "grate"
    } else if (c & 0x08) != 0 {
        "ladder"
    } else if (c & 0x2000000) != 0 {
        "monster"
    } else {
        "solid"
    }
}

fn vector_itransform_3x4(v: [f32; 3], m: &[[f32; 4]; 3]) -> [f32; 3] {
    let tx = v[0] - m[0][3];
    let ty = v[1] - m[1][3];
    let tz = v[2] - m[2][3];
    [
        tx * m[0][0] + ty * m[1][0] + tz * m[2][0],
        tx * m[0][1] + ty * m[1][1] + tz * m[2][1],
        tx * m[0][2] + ty * m[1][2] + tz * m[2][2],
    ]
}

fn quat_to_source_euler_xyz(q: [f32; 4]) -> [f32; 3] {
    let m00 = 1.0 - 2.0 * (q[1] * q[1] + q[2] * q[2]);
    let m10 = 2.0 * (q[0] * q[1] + q[2] * q[3]);
    let m20 = 2.0 * (q[0] * q[2] - q[1] * q[3]);
    let m11 = 1.0 - 2.0 * (q[0] * q[0] + q[2] * q[2]);
    let m12 = 2.0 * (q[1] * q[2] - q[0] * q[3]);
    let m21 = 2.0 * (q[1] * q[2] + q[0] * q[3]);
    let m22 = 1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]);
    let cy = (m00 * m00 + m10 * m10).sqrt();
    if cy > 1e-4 {
        [m21.atan2(m22), (-m20).atan2(cy), m10.atan2(m00)]
    } else {
        [(-m12).atan2(m11), (-m20).atan2(cy), 0.0]
    }
}

fn mat3x4_to_euler_deg(m: &[[f32; 4]; 3]) -> [f32; 3] {
    let cy = (m[0][0] * m[0][0] + m[1][0] * m[1][0]).sqrt();
    let (rx, ry, rz) = if cy > 1e-4 {
        (m[2][1].atan2(m[2][2]), (-m[2][0]).atan2(cy), m[1][0].atan2(m[0][0]))
    } else {
        ((-m[1][2]).atan2(m[1][1]), (-m[2][0]).atan2(cy), 0.0)
    };
    [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()]
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn detect_sg_stride(vtx_bytes: &[u8], sg_base: usize, num_sg: usize, mdl_version: i32) -> usize {
    if num_sg > 1 && sg_base + 50 < vtx_bytes.len() {
        let s0_25 = i32_at(vtx_bytes, sg_base + 25).unwrap_or(-1);
        let s0_33 = i32_at(vtx_bytes, sg_base + 33).unwrap_or(-1);
        if s0_33 > 0 && s0_33 < 65536 && (s0_25 <= 0 || s0_25 > 65536) {
            return 33;
        }
    }
    if mdl_version >= 49 {
        let s0_25 = i32_at(vtx_bytes, sg_base + 25).unwrap_or(-1);
        if sg_base + 33 <= vtx_bytes.len() && (s0_25 <= 0 || s0_25 > 65536) && num_sg > 1 {
            return 33;
        }
    }
    25
}

fn detect_st_stride(vtx_bytes: &[u8], sg_base: usize, sg_stride: usize) -> usize {
    if sg_stride == 33 && sg_base + 27 <= vtx_bytes.len() {
        return 35;
    }
    27
}

fn i32_at(buf: &[u8], off: usize) -> Result<i32> {
    if off + 4 > buf.len() {
        return Err(VpkError::InvalidFormat("Unexpected EOF reading i32".into()));
    }
    Ok(i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]))
}

fn f32_at(buf: &[u8], off: usize) -> Result<f32> {
    if off + 4 > buf.len() {
        return Err(VpkError::InvalidFormat("Unexpected EOF reading f32".into()));
    }
    Ok(f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]))
}

fn read_cstr_at(buf: &[u8], off: usize) -> String {
    if off >= buf.len() {
        return String::new();
    }
    let slice = &buf[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).to_string()
}

fn read_fixed_cstr(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).to_string()
}
