use crate::error::{Result, VpkError};
use crate::mdl::{MdlSubMesh, MdlVertex};
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

const BSP_MAGIC: &[u8; 4] = b"VBSP";
const LUMP_COUNT: usize = 64;

const LUMP_ENTITIES: usize = 0;
const LUMP_TEXDATA: usize = 2;
const LUMP_VERTEXES: usize = 3;
const LUMP_TEXINFO: usize = 6;
const LUMP_FACES: usize = 7;
const LUMP_EDGES: usize = 12;
const LUMP_SURFEDGES: usize = 13;
const LUMP_ORIGINALFACES: usize = 27;
const LUMP_GAME_LUMP: usize = 35;
const LUMP_PAKFILE: usize = 40;
const LUMP_TEXDATA_STRING_DATA: usize = 43;
const LUMP_TEXDATA_STRING_TABLE: usize = 44;

const SURF_NODRAW: u32 = 0x0080;
const SURF_HINT: u32 = 0x0100;
const SURF_SKIP: u32 = 0x0200;

#[derive(Debug, Clone)]
pub struct BspStaticProp {
    pub model_name: String,
    pub origin: [f32; 3],
    pub angles_deg: [f32; 3],
    pub skin: i32,
}

#[derive(Debug, Clone)]
pub struct BspEntity {
    pub classname: String,
    pub targetname: String,
    pub model: Option<String>,
    pub sound: Option<String>,
    pub skyname: Option<String>,
    pub vscripts: Vec<String>,
    pub extra_assets: Vec<String>,
    pub origin: Option<[f32; 3]>,
    pub angles_deg: [f32; 3],
    pub skin: i32,
    pub properties: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct BspMaterialInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub reflectivity: [f32; 3],
    pub is_tool: bool,
}

#[derive(Debug, Clone)]
pub struct BakedBspMap {
    pub version: i32,
    pub map_revision: i32,
    pub is_l4d2_header: bool,
    pub vertices: Vec<MdlVertex>,
    pub meshes: Vec<MdlSubMesh>,
    pub tool_vertices: Vec<MdlVertex>,
    pub tool_meshes: Vec<MdlSubMesh>,
    pub materials: Vec<BspMaterialInfo>,
    pub entities: Vec<BspEntity>,
    pub static_props: Vec<BspStaticProp>,
    pub pak_files: HashMap<String, Vec<u8>>,
    pub hull_min: [f32; 3],
    pub hull_max: [f32; 3],
    pub raw_face_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct LumpEntry {
    offset: usize,
    length: usize,
}

#[derive(Debug, Clone, Copy)]
struct TexInfo {
    s_vec: [f32; 4],
    t_vec: [f32; 4],
    flags: u32,
    texdata: i32,
}

#[derive(Debug, Clone, Copy)]
struct TexData {
    reflectivity: [f32; 3],
    name_string_table_id: i32,
    width: i32,
    height: i32,
}

/// Convert Source coordinate `(x, y, z)` (Z-up) into viewport Y-up `[x, z, -y]`.
#[inline]
pub fn source_to_viewport(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[2], -p[1]]
}

pub fn parse_bsp_map(bytes: &[u8]) -> Result<BakedBspMap> {
    if bytes.len() < 8 + LUMP_COUNT * 16 + 4 {
        return Err(VpkError::InvalidFormat("BSP file too small".into()));
    }
    if &bytes[0..4] != BSP_MAGIC {
        return Err(VpkError::InvalidFormat("Not a Source VBSP file".into()));
    }

    let version = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let l4d2_header = version == 21 && i32::from_le_bytes(bytes[8..12].try_into().unwrap()) == 0;

    let mut lumps = [LumpEntry { offset: 0, length: 0 }; LUMP_COUNT];
    for (i, slot) in lumps.iter_mut().enumerate() {
        let base = 8 + i * 16;
        let a = i32::from_le_bytes(bytes[base..base + 4].try_into().unwrap());
        let b = i32::from_le_bytes(bytes[base + 4..base + 8].try_into().unwrap());
        let c = i32::from_le_bytes(bytes[base + 8..base + 12].try_into().unwrap());
        let (ofs, len) = if l4d2_header { (b, c) } else { (a, b) };
        if ofs > 0 && len > 0 {
            let uofs = ofs as usize;
            let ulen = len as usize;
            if uofs < bytes.len() {
                slot.offset = uofs;
                slot.length = ulen.min(bytes.len() - uofs);
            }
        }
    }

    let rev_off = 8 + LUMP_COUNT * 16;
    let map_revision = i32::from_le_bytes(bytes[rev_off..rev_off + 4].try_into().unwrap());

    // Entities
    let ent_bytes = read_lump(bytes, lumps[LUMP_ENTITIES]);
    let entities = parse_entities(&String::from_utf8_lossy(&ent_bytes));

    // Materials (string data + table + texdata + texinfo)
    let str_data = read_lump(bytes, lumps[LUMP_TEXDATA_STRING_DATA]);
    let str_table_raw = read_lump(bytes, lumps[LUMP_TEXDATA_STRING_TABLE]);
    let mut str_table = Vec::with_capacity(str_table_raw.len() / 4);
    for chunk in str_table_raw.chunks_exact(4) {
        str_table.push(i32::from_le_bytes(chunk.try_into().unwrap()));
    }

    let texdata_raw = read_lump(bytes, lumps[LUMP_TEXDATA]);
    let mut texdatas = Vec::with_capacity(texdata_raw.len() / 32);
    for chunk in texdata_raw.chunks_exact(32) {
        let rx = f32::from_le_bytes(chunk[0..4].try_into().unwrap());
        let ry = f32::from_le_bytes(chunk[4..8].try_into().unwrap());
        let rz = f32::from_le_bytes(chunk[8..12].try_into().unwrap());
        let name_id = i32::from_le_bytes(chunk[12..16].try_into().unwrap());
        let w = i32::from_le_bytes(chunk[16..20].try_into().unwrap());
        let h = i32::from_le_bytes(chunk[20..24].try_into().unwrap());
        texdatas.push(TexData {
            reflectivity: [rx, ry, rz],
            name_string_table_id: name_id,
            width: w,
            height: h,
        });
    }

    let mut materials: Vec<BspMaterialInfo> = Vec::with_capacity(texdatas.len());
    for td in &texdatas {
        let name = resolve_tex_name(&str_table, &str_data, td.name_string_table_id);
        let is_tool = is_tool_material(&name);
        materials.push(BspMaterialInfo {
            name,
            width: td.width.max(64) as u32,
            height: td.height.max(64) as u32,
            reflectivity: td.reflectivity,
            is_tool,
        });
    }

    let texinfo_raw = read_lump(bytes, lumps[LUMP_TEXINFO]);
    let mut texinfos = Vec::with_capacity(texinfo_raw.len() / 72);
    for chunk in texinfo_raw.chunks_exact(72) {
        let read_f = |o: usize| f32::from_le_bytes(chunk[o..o + 4].try_into().unwrap());
        texinfos.push(TexInfo {
            s_vec: [read_f(0), read_f(4), read_f(8), read_f(12)],
            t_vec: [read_f(16), read_f(20), read_f(24), read_f(28)],
            flags: u32::from_le_bytes(chunk[64..68].try_into().unwrap()),
            texdata: i32::from_le_bytes(chunk[68..72].try_into().unwrap()),
        });
    }

    // Vertices, Edges, Surfedges
    let verts_raw = read_lump(bytes, lumps[LUMP_VERTEXES]);
    let mut bsp_verts = Vec::with_capacity(verts_raw.len() / 12);
    for chunk in verts_raw.chunks_exact(12) {
        bsp_verts.push([
            f32::from_le_bytes(chunk[0..4].try_into().unwrap()),
            f32::from_le_bytes(chunk[4..8].try_into().unwrap()),
            f32::from_le_bytes(chunk[8..12].try_into().unwrap()),
        ]);
    }

    let edges_raw = read_lump(bytes, lumps[LUMP_EDGES]);
    let mut edges = Vec::with_capacity(edges_raw.len() / 4);
    for chunk in edges_raw.chunks_exact(4) {
        edges.push([
            u16::from_le_bytes(chunk[0..2].try_into().unwrap()),
            u16::from_le_bytes(chunk[2..4].try_into().unwrap()),
        ]);
    }

    let se_raw = read_lump(bytes, lumps[LUMP_SURFEDGES]);
    let mut surfedges = Vec::with_capacity(se_raw.len() / 4);
    for chunk in se_raw.chunks_exact(4) {
        surfedges.push(i32::from_le_bytes(chunk.try_into().unwrap()));
    }

    let mut faces_raw = read_lump(bytes, lumps[LUMP_FACES]);
    if faces_raw.is_empty() {
        faces_raw = read_lump(bytes, lumps[LUMP_ORIGINALFACES]);
    }
    let raw_face_count = faces_raw.len() / 56;

    // Group geometry by material_idx (world vs tool)
    let mut world_buckets: HashMap<i32, Vec<u32>> = HashMap::new();
    let mut tool_buckets: HashMap<i32, Vec<u32>> = HashMap::new();
    let mut world_verts: Vec<MdlVertex> = Vec::new();
    let mut tool_verts: Vec<MdlVertex> = Vec::new();

    for chunk in faces_raw.chunks_exact(56) {
        let fstedge = i32::from_le_bytes(chunk[4..8].try_into().unwrap());
        let numedge = i16::from_le_bytes(chunk[8..10].try_into().unwrap());
        let texinfo_idx = i16::from_le_bytes(chunk[10..12].try_into().unwrap());
        if fstedge < 0 || numedge < 3 {
            continue;
        }
        let fe = fstedge as usize;
        let ne = numedge as usize;
        if fe + ne > surfedges.len() {
            continue;
        }

        let ti = if texinfo_idx >= 0 {
            texinfos.get(texinfo_idx as usize).copied()
        } else {
            None
        };
        let mat_idx = ti.map(|t| t.texdata).unwrap_or(-1);
        let surf_flags = ti.map(|t| t.flags).unwrap_or(0);
        let is_tool = (surf_flags & (SURF_NODRAW | SURF_HINT | SURF_SKIP)) != 0
            || (mat_idx >= 0
                && materials
                    .get(mat_idx as usize)
                    .map(|m| m.is_tool)
                    .unwrap_or(false));

        let mut poly_src = Vec::with_capacity(ne);
        for &se in &surfedges[fe..fe + ne] {
            let v_idx = if se >= 0 {
                edges.get(se as usize).map(|e| e[0] as usize)
            } else {
                edges.get((-se) as usize).map(|e| e[1] as usize)
            };
            if let Some(vi) = v_idx.and_then(|idx| bsp_verts.get(idx).copied()) {
                poly_src.push(vi);
            }
        }
        if poly_src.len() < 3 {
            continue;
        }

        // Convert polygon vertices to Y-up & compute geometric normal
        let p0 = source_to_viewport(poly_src[0]);
        let p1 = source_to_viewport(poly_src[1]);
        let p2 = source_to_viewport(poly_src[2]);
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let mut normal = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let nlen = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if nlen > 1e-5 {
            normal = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
        } else {
            normal = [0.0, 1.0, 0.0];
        }

        let (tex_w, tex_h) = if mat_idx >= 0 {
            materials
                .get(mat_idx as usize)
                .map(|m| (m.width.max(1) as f32, m.height.max(1) as f32))
                .unwrap_or((128.0, 128.0))
        } else {
            (128.0, 128.0)
        };

        let target_verts = if is_tool { &mut tool_verts } else { &mut world_verts };
        let base_idx = target_verts.len() as u32;
        for &sp in &poly_src {
            let (u, v) = if let Some(t) = ti {
                let s_val = sp[0] * t.s_vec[0] + sp[1] * t.s_vec[1] + sp[2] * t.s_vec[2] + t.s_vec[3];
                let t_val = sp[0] * t.t_vec[0] + sp[1] * t.t_vec[1] + sp[2] * t.t_vec[2] + t.t_vec[3];
                (s_val / tex_w, t_val / tex_h)
            } else {
                (0.0, 0.0)
            };
            target_verts.push(MdlVertex {
                pos: source_to_viewport(sp),
                normal,
                uv: [u, v],
            });
        }

        let bucket = if is_tool {
            tool_buckets.entry(mat_idx).or_default()
        } else {
            world_buckets.entry(mat_idx).or_default()
        };
        for i in 1..(poly_src.len() - 1) {
            bucket.push(base_idx);
            bucket.push(base_idx + i as u32 + 1);
            bucket.push(base_idx + i as u32);
        }
    }

    let mut meshes: Vec<MdlSubMesh> = world_buckets
        .into_iter()
        .map(|(material_index, indices)| MdlSubMesh {
            material_index,
            indices,
            bodypart_idx: 0,
            submodel_idx: 0,
        })
        .collect();
    meshes.sort_by_key(|m| m.material_index);

    let mut tool_meshes: Vec<MdlSubMesh> = tool_buckets
        .into_iter()
        .map(|(material_index, indices)| MdlSubMesh {
            material_index,
            indices,
            bodypart_idx: 0,
            submodel_idx: 0,
        })
        .collect();
    tool_meshes.sort_by_key(|m| m.material_index);

    // Compute accurate AABB from rendered vertices (preferring world verts)
    let bound_src = if !world_verts.is_empty() {
        &world_verts
    } else {
        &tool_verts
    };
    let (hull_min, hull_max) = if bound_src.is_empty() {
        ([-256.0, -256.0, -256.0], [256.0, 256.0, 256.0])
    } else {
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for v in bound_src {
            for k in 0..3 {
                if v.pos[k].is_finite() {
                    mn[k] = mn[k].min(v.pos[k]);
                    mx[k] = mx[k].max(v.pos[k]);
                }
            }
        }
        if mn[0].is_finite() && mx[0].is_finite() {
            (mn, mx)
        } else {
            ([-256.0, -256.0, -256.0], [256.0, 256.0, 256.0])
        }
    };

    // Embedded LUMP_PAKFILE ZIP assets (materials / textures packed in BSP)
    let mut pak_files = HashMap::new();
    let pak_raw = read_lump(bytes, lumps[LUMP_PAKFILE]);
    if !pak_raw.is_empty() {
        if let Ok(mut zip) = ZipArchive::new(Cursor::new(pak_raw)) {
            for i in 0..zip.len() {
                if let Ok(mut file) = zip.by_index(i) {
                    if file.is_dir() {
                        continue;
                    }
                    let name = file.name().replace('\\', "/").to_ascii_lowercase();
                    if name.ends_with(".vmt")
                        || name.ends_with(".vtf")
                        || name.ends_with(".mdl")
                        || name.ends_with(".vvd")
                        || name.ends_with(".vtx")
                        || name.ends_with(".wav")
                        || name.ends_with(".mp3")
                        || name.ends_with(".ogg")
                    {
                        let mut buf = Vec::new();
                        if file.read_to_end(&mut buf).is_ok() {
                            pak_files.insert(name, buf);
                        }
                    }
                }
            }
        }
    }

    let static_props = parse_game_lump_static_props(bytes, lumps[LUMP_GAME_LUMP]);

    Ok(BakedBspMap {
        version,
        map_revision,
        is_l4d2_header: l4d2_header,
        vertices: world_verts,
        meshes,
        tool_vertices: tool_verts,
        tool_meshes,
        materials,
        entities,
        static_props,
        pak_files,
        hull_min,
        hull_max,
        raw_face_count,
    })
}

fn read_lump(file_bytes: &[u8], lump: LumpEntry) -> Vec<u8> {
    if lump.length == 0 || lump.offset >= file_bytes.len() {
        return Vec::new();
    }
    let slice = &file_bytes[lump.offset..lump.offset + lump.length];
    if slice.len() > 17 && &slice[0..4] == b"LZMA" {
        let mut cur = Cursor::new(&slice[4..]);
        if let (Ok(actual), Ok(_lzma_sz)) = (cur.read_u32::<LittleEndian>(), cur.read_u32::<LittleEndian>()) {
            let mut body = Vec::with_capacity(13 + slice.len() - 17);
            body.extend_from_slice(&slice[12..17]);
            body.extend_from_slice(&(actual as u64).to_le_bytes());
            body.extend_from_slice(&slice[17..]);
            let mut out = Vec::with_capacity(actual as usize);
            if lzma_rs::lzma_decompress(&mut Cursor::new(&body), &mut out).is_ok() {
                return out;
            }
        }
    }
    slice.to_vec()
}

fn resolve_tex_name(table: &[i32], data: &[u8], id: i32) -> String {
    if id < 0 {
        return String::new();
    }
    let Some(&off) = table.get(id as usize) else {
        return String::new();
    };
    if off < 0 || (off as usize) >= data.len() {
        return String::new();
    }
    let start = off as usize;
    let end = data[start..]
        .iter()
        .position(|&b| b == 0)
        .map(|p| start + p)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[start..end])
        .replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

fn is_tool_material(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("tools/")
        || lower.contains("/toolsnodraw")
        || lower.contains("/toolsskybox")
        || lower.contains("/toolsclip")
        || lower.contains("/toolstrigger")
        || lower.contains("/toolsinvisible")
}

fn parse_entities(text: &str) -> Vec<BspEntity> {
    let mut entities = Vec::new();
    let mut in_block = false;
    let mut props: Vec<(String, String)> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line == "{" {
            in_block = true;
            props.clear();
        } else if line == "}" {
            if in_block {
                let mut classname = String::new();
                let mut targetname = String::new();
                let mut model = None;
                let mut sound = None;
                let mut skyname = None;
                let mut vscripts = Vec::new();
                let mut extra_assets = Vec::new();
                let mut origin = None;
                let mut angles_deg = [0.0_f32; 3];
                let mut skin = 0i32;

                for (k, v) in &props {
                    let lk = k.to_ascii_lowercase();
                    if lk == "classname" {
                        classname = v.clone();
                    } else if lk == "targetname" {
                        targetname = v.clone();
                    } else if is_packrules_model_key(&lk) {
                        let m = v.replace('\\', "/").trim().to_string();
                        if m.to_ascii_lowercase().ends_with(".mdl") && model.is_none() {
                            model = Some(if m.to_ascii_lowercase().starts_with("models/") {
                                m
                            } else {
                                format!("models/{m}")
                            });
                        }
                    } else if is_packrules_material_key(&lk) {
                        let clean = v.replace('\\', "/").trim_matches('/').to_string();
                        if !clean.is_empty() && !clean.eq_ignore_ascii_case("env_cubemap") {
                            let low = clean.to_ascii_lowercase();
                            let p = if low.starts_with("materials/") {
                                if low.ends_with(".vmt") || low.ends_with(".vtf") {
                                    clean
                                } else {
                                    format!("{clean}.vmt")
                                }
                            } else if low.ends_with(".vmt") || low.ends_with(".vtf") {
                                format!("materials/{clean}")
                            } else {
                                format!("materials/{clean}.vmt")
                            };
                            extra_assets.push(p);
                        }
                    } else if lk == "filename" || lk == "scriptfile" || lk == "rulescript" || lk == "res_file" {
                        let clean = v.replace('\\', "/").trim().to_string();
                        if !clean.is_empty() {
                            extra_assets.push(clean);
                        }
                    } else if is_packrules_sound_key(&lk)
                        && (v.to_ascii_lowercase().ends_with(".wav")
                            || v.to_ascii_lowercase().ends_with(".mp3")
                            || v.to_ascii_lowercase().ends_with(".ogg"))
                    {
                        if sound.is_none() {
                            // Strip Source engine sound flag prefixes matching tools++ packrules.cfg
                            let snd = v
                                .replace('\\', "/")
                                .trim()
                                .trim_start_matches(['*', '#', '@', '>', '<', '^', ')', '(', '}', '$', '!', '?', '&', '~', '+', '%'])
                                .to_string();
                            let lower = snd.to_ascii_lowercase();
                            sound = Some(if lower.starts_with("sound/") {
                                snd
                            } else {
                                format!("sound/{snd}")
                            });
                        }
                    } else if lk == "skyname" || lk == "skyboxname" {
                        let t = v.trim();
                        if !t.is_empty() {
                            skyname = Some(t.to_string());
                        }
                    } else if lk == "vscripts" {
                        for item in v.split_whitespace() {
                            let norm = item.replace('\\', "/").trim_end_matches(".nut").to_string();
                            if !norm.is_empty() {
                                let p = if norm.to_ascii_lowercase().starts_with("scripts/") {
                                    format!("{norm}.nut")
                                } else {
                                    format!("scripts/vscripts/{norm}.nut")
                                };
                                vscripts.push(p);
                            }
                        }
                    } else if lk == "skin" {
                        skin = v.parse::<i32>().unwrap_or(0);
                    } else if lk == "angles" {
                        let nums: Vec<f32> = v.split_whitespace().filter_map(|s| s.parse::<f32>().ok()).collect();
                        if nums.len() == 3 {
                            angles_deg = [nums[0], nums[1], nums[2]];
                        }
                    } else if lk == "origin" {
                        let nums: Vec<f32> = v
                            .split_whitespace()
                            .filter_map(|s| s.parse::<f32>().ok())
                            .collect();
                        if nums.len() == 3 {
                            origin = Some(source_to_viewport([nums[0], nums[1], nums[2]]));
                        }
                    }
                }
                if !props.is_empty() {
                    entities.push(BspEntity {
                        classname,
                        targetname,
                        model,
                        sound,
                        skyname,
                        vscripts,
                        extra_assets,
                        origin,
                        angles_deg,
                        skin,
                        properties: std::mem::take(&mut props),
                    });
                }
                in_block = false;
            }
        } else if in_block && line.starts_with('"') {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 {
                props.push((parts[1].to_string(), parts[3].to_string()));
            }
        }
    }
    entities
}

fn parse_game_lump_static_props(file_bytes: &[u8], game_lump: LumpEntry) -> Vec<BspStaticProp> {
    let gl = read_lump(file_bytes, game_lump);
    if gl.len() < 4 {
        return Vec::new();
    }
    let count = i32::from_le_bytes(gl[0..4].try_into().unwrap()).clamp(0, 256) as usize;
    if gl.len() < 4 + count * 16 {
        return Vec::new();
    }

    for i in 0..count {
        let base = 4 + i * 16;
        let id_bytes = &gl[base..base + 4];
        // "sprp" in big-endian or reversed "prps" in little-endian u32
        if id_bytes != b"sprp" && id_bytes != b"prps" {
            continue;
        }
        let flags = u16::from_le_bytes(gl[base + 4..base + 6].try_into().unwrap());
        let vers = u16::from_le_bytes(gl[base + 6..base + 8].try_into().unwrap());
        let fileofs = i32::from_le_bytes(gl[base + 8..base + 12].try_into().unwrap());
        let len = i32::from_le_bytes(gl[base + 12..base + 16].try_into().unwrap());
        if fileofs < 0 || len <= 0 {
            continue;
        }

        let mut rel_ofs = fileofs as usize;
        if rel_ofs >= game_lump.offset && (rel_ofs - game_lump.offset) < gl.len() {
            rel_ofs -= game_lump.offset;
        } else if rel_ofs >= gl.len() {
            continue;
        }

        let raw_sprp = if flags == 1 {
            // Compressed game lump: find compressed length via next entry offset or end of game lump
            let next_abs = if i + 1 < count {
                let nb = 4 + (i + 1) * 16;
                i32::from_le_bytes(gl[nb + 8..nb + 12].try_into().unwrap()) as usize
            } else {
                game_lump.offset + gl.len()
            };
            let comp_len = next_abs.saturating_sub(fileofs as usize).min(gl.len() - rel_ofs);
            let slice = &gl[rel_ofs..rel_ofs + comp_len];
            if slice.len() > 17 && &slice[0..4] == b"LZMA" {
                read_lump(slice, LumpEntry { offset: 0, length: slice.len() })
            } else {
                Vec::new()
            }
        } else {
            let take_len = (len as usize).min(gl.len() - rel_ofs);
            gl[rel_ofs..rel_ofs + take_len].to_vec()
        };

        return parse_sprp_payload(&raw_sprp, vers);
    }

    Vec::new()
}

fn parse_sprp_payload(data: &[u8], sprp_vers: u16) -> Vec<BspStaticProp> {
    if data.len() < 12 {
        return Vec::new();
    }
    let mut pos = 0usize;
    let dict_count = i32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()).clamp(0, 8192) as usize;
    pos += 4;
    if pos + dict_count * 128 > data.len() {
        return Vec::new();
    }
    let mut names = Vec::with_capacity(dict_count);
    for _ in 0..dict_count {
        let slice = &data[pos..pos + 128];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(128);
        names.push(
            String::from_utf8_lossy(&slice[..end])
                .replace('\\', "/")
                .to_string(),
        );
        pos += 128;
    }

    if pos + 4 > data.len() {
        return Vec::new();
    }
    let leaf_count = i32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()).clamp(0, 500_000) as usize;
    pos += 4;
    let leaf_sz = if sprp_vers >= 12 { 4 } else { 2 };
    let leaf_bytes = leaf_count.saturating_mul(leaf_sz);
    if pos + leaf_bytes + 4 > data.len() {
        return Vec::new();
    }
    pos += leaf_bytes;

    let prop_count = i32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()).clamp(0, 100_000) as usize;
    pos += 4;
    if prop_count == 0 || pos >= data.len() {
        return Vec::new();
    }
    let remaining = data.len() - pos;
    let stride = remaining / prop_count;
    if stride < 56 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(prop_count.min(4096));
    for i in 0..prop_count {
        let base = pos + i * stride;
        if base + 36 > data.len() {
            break;
        }
        let ox = f32::from_le_bytes(data[base..base + 4].try_into().unwrap());
        let oy = f32::from_le_bytes(data[base + 4..base + 8].try_into().unwrap());
        let oz = f32::from_le_bytes(data[base + 8..base + 12].try_into().unwrap());
        let ax = f32::from_le_bytes(data[base + 12..base + 16].try_into().unwrap());
        let ay = f32::from_le_bytes(data[base + 16..base + 20].try_into().unwrap());
        let az = f32::from_le_bytes(data[base + 20..base + 24].try_into().unwrap());
        let prop_type = u16::from_le_bytes(data[base + 24..base + 26].try_into().unwrap()) as usize;
        let skin = i32::from_le_bytes(data[base + 32..base + 36].try_into().unwrap());

        if let Some(model_name) = names.get(prop_type) {
            if !model_name.is_empty() {
                out.push(BspStaticProp {
                    model_name: model_name.clone(),
                    origin: source_to_viewport([ox, oy, oz]),
                    angles_deg: [ax, ay, az],
                    skin,
                });
            }
        }
    }
    out
}

fn is_packrules_model_key(lk: &str) -> bool {
    matches!(
        lk,
        "model"
            | "model_debris_1"
            | "model_debris_2"
            | "prop_model_name"
            | "shootmodel"
            | "gibmodel"
            | "modeloverride"
            | "powerup_model"
            | "croc_model"
            | "flag_model"
            | "team_model_0"
            | "team_model_1"
            | "team_model_2"
            | "team_model_3"
    )
}

fn is_packrules_material_key(lk: &str) -> bool {
    matches!(
        lk,
        "texture"
            | "material"
            | "overlaymaterial"
            | "ropematerial"
            | "materialname"
            | "detailmaterial"
            | "smokematerial"
            | "endsprite"
            | "firesprite"
            | "fireballsprite"
            | "smokesprite"
            | "spritename"
            | "texturename"
    )
}

fn is_packrules_sound_key(lk: &str) -> bool {
    matches!(
        lk,
        "sound"
            | "message"
            | "noise1"
            | "noise2"
            | "startsound"
            | "stopsound"
            | "movesound"
            | "movepingsound"
            | "startclosesound"
            | "closesound"
            | "breaksound"
            | "gassound"
            | "puntsound"
            | "messagesound"
            | "locked_sound"
            | "unlocked_sound"
            | "slidesoundfwd"
            | "slidesoundback"
            | "reversalsoundsmall"
            | "reversalsoundmedium"
            | "reversalsoundlarge"
            | "soundopenoverride"
            | "soundcloseoverride"
            | "soundmoveoverride"
            | "soundlockedoverride"
            | "soundunlockedoverride"
            | "team_capsound_0"
            | "team_capsound_1"
            | "team_capsound_2"
            | "team_capsound_3"
            | "point_warn_sound"
            | "prop_pickup_sound"
            | "prop_drop_sound"
            | "firesound"
            | "ignite_sound_name"
            | "m_soundname"
            | "start_sound"
            | "end_sound"
            | "start_early_sound"
            | "end_early_sound"
            | "buy_sound"
            | "pickup_sound"
            | "lobby_music"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packrules_entity_parsing_handles_extended_keys_and_prefixes() {
        let lump = r#"
{
"classname" "worldspawn"
"skyname" "sky_l4d_c1m1_hdr"
"detailmaterial" "detail/detailsprites_l4d2"
"vscripts" "c1m1_intro director_hint.nut"
}
{
"classname" "ambient_generic"
"message" "*#@ambient/alarms/klaxon1.wav"
"gibmodel" "props_junk/wood_crate001a.mdl"
}
{
"classname" "light_projected"
"texturename" "effects/flashlight001"
}
"#;
        let ents = parse_entities(lump);
        assert_eq!(ents.len(), 3);
        assert_eq!(ents[0].skyname.as_deref(), Some("sky_l4d_c1m1_hdr"));
        assert!(ents[0].extra_assets.iter().any(|a| a == "materials/detail/detailsprites_l4d2.vmt"));
        assert!(ents[2].extra_assets.iter().any(|a| a == "materials/effects/flashlight001.vmt"));
        assert_eq!(
            ents[0].vscripts,
            vec!["scripts/vscripts/c1m1_intro.nut", "scripts/vscripts/director_hint.nut"]
        );
        assert_eq!(ents[1].sound.as_deref(), Some("sound/ambient/alarms/klaxon1.wav"));
        assert_eq!(ents[1].model.as_deref(), Some("models/props_junk/wood_crate001a.mdl"));
    }
}
