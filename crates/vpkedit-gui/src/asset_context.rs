use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use vpkedit_core::mdl::{parse_studio_model, BakedModel};
use vpkedit_core::PackFile;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum AssetSource {
    BspPakfile,
    CurrentPack,
    LinkedFolder(String),
    MountedVpk(String),
}

impl AssetSource {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match self {
            Self::BspPakfile => "BSP Pakfile".into(),
            Self::CurrentPack => "Archive".into(),
            Self::LinkedFolder(dir) => format!("Folder: {dir}"),
            Self::MountedVpk(name) => format!("VPK: {name}"),
        }
    }
}

pub(crate) struct MountedVpkCache {
    pub name: String,
    pub pack: PackFile,
    pub ci_index: HashMap<String, String>,
}

fn open_mounted_vpk_cached(vp: &Path, name: String) -> Option<Arc<MountedVpkCache>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<MountedVpkCache>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = vp.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return hit.clone();
        }
    }
    let built = PackFile::open(vp, None).ok().map(|pk| {
        let mut ci_index = HashMap::with_capacity(pk.entries().len());
        for orig_k in pk.entries().keys() {
            ci_index.insert(orig_k.to_ascii_lowercase(), orig_k.clone());
        }
        Arc::new(MountedVpkCache {
            name,
            pack: pk,
            ci_index,
        })
    });
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, built.clone());
    }
    built
}

pub struct LinkedAssetContext {
    search_dirs: Vec<PathBuf>,
    mounted_vpks: Vec<Arc<MountedVpkCache>>,
}

impl LinkedAssetContext {
    pub fn discover_for_pack(anchor_path: Option<&Path>, primary_pack: Option<&PackFile>) -> Self {
        let mut search_dirs: Vec<PathBuf> = Vec::new();
        let mut seen_dirs: HashSet<String> = HashSet::new();
        let mut push_dir = |p: &Path| {
            if p.is_dir() {
                let key = p.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
                if seen_dirs.insert(key) {
                    search_dirs.push(p.to_path_buf());
                }
            }
        };

        let preferred_app_id: Option<u32> = primary_pack
            .and_then(|pk| read_pack_ci(pk, "addoninfo.txt"))
            .and_then(|b| vpkedit_core::addoninfo::AddonInfo::parse_bytes(&b))
            .and_then(|ai| ai.steam_app_id)
            .and_then(|s| s.trim().parse::<u32>().ok())
            .or_else(|| {
                let low = anchor_path
                    .map(|p| p.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if low.contains("left 4 dead 2") || low.contains("l4d2") {
                    Some(550)
                } else if low.contains("garrysmod") || low.contains("garry's mod") {
                    Some(4000)
                } else if low.contains("portal 2") {
                    Some(620)
                } else if low.contains("team fortress 2") || low.contains("tf2") {
                    Some(440)
                } else if low.contains("half-life 2") || low.contains("hl2") {
                    Some(220)
                } else {
                    None
                }
            });

        let mut game_roots: Vec<PathBuf> = Vec::new();
        if let Some(anchor) = anchor_path {
            let start_dir = if anchor.is_dir() {
                anchor.to_path_buf()
            } else {
                anchor.parent().map(|p| p.to_path_buf()).unwrap_or_default()
            };

            let mut cur = Some(start_dir.as_path());
            for depth in 0..=3 {
                let Some(d) = cur else { break };
                push_dir(d);
                if d.join("gameinfo.txt").is_file()
                    || d.join("pak01_dir.vpk").is_file()
                    || (depth > 0 && (d.join("materials").is_dir() || d.join("models").is_dir()))
                {
                    if !game_roots.iter().any(|r| r == d) {
                        game_roots.push(d.to_path_buf());
                    }
                }
                // If inside e.g. left4dead2/addons/ or left4dead2/maps/, parent is game root
                if let Some(parent) = d.parent() {
                    if parent.join("gameinfo.txt").is_file() || parent.join("pak01_dir.vpk").is_file() {
                        push_dir(parent);
                        if !game_roots.iter().any(|r| r == parent) {
                            game_roots.push(parent.to_path_buf());
                        }
                    }
                }
                cur = d.parent();
            }

            // Discover sibling base/DLC game folders (e.g., left4dead2_dlc1, update, hl2, ep2)
            for root in game_roots.clone() {
                if let Some(install_root) = root.parent() {
                    let base_name = root
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if let Ok(rd) = fs::read_dir(install_root) {
                        for entry in rd.flatten() {
                            let p = entry.path();
                            if !p.is_dir() {
                                continue;
                            }
                            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                            let is_related = name == base_name
                                || (!base_name.is_empty() && name.starts_with(&format!("{base_name}_")))
                                || matches!(name.as_str(), "update" | "hl2" | "episodic" | "ep2" | "platform");
                            if is_related && (p.join("gameinfo.txt").is_file() || p.join("pak01_dir.vpk").is_file()) {
                                push_dir(&p);
                                if !game_roots.iter().any(|r| r == &p) {
                                    game_roots.push(p);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Also discover installed Steam Source games (e.g. L4D2 pak01_dir.vpk & DLCs) so mods opened
        // outside Steam (Downloads, Desktop, etc.) still resolve shared VMTs, patches and base VTFs.
        let mut steam_games = vpkedit_core::steam::scan_source_games();
        if let Some(pref_id) = preferred_app_id {
            steam_games.sort_by_key(|g| if g.app_id == Some(pref_id) { 0 } else { 1 });
        }
        for g in &steam_games {
            if preferred_app_id.is_some() && g.app_id != preferred_app_id {
                continue;
            }
            if let Ok(rd) = fs::read_dir(&g.install_dir) {
                let mut subdirs: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir() && (p.join("gameinfo.txt").is_file() || p.join("pak01_dir.vpk").is_file()))
                    .collect();
                // Sort overlays ("update", *_dlc3..1) before base folder so patched game VMTs win cleanly
                subdirs.sort_by_key(|p| {
                    let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    if n == "update" {
                        (0, n)
                    } else if n.contains("_dlc") {
                        (1, format!("~{n}"))
                    } else {
                        (2, n)
                    }
                });
                for sd in subdirs {
                    push_dir(&sd);
                }
            }
        }

        // Mount linked *_dir.vpk packs (up to 24 packs so base + all DLCs fit comfortably)
        let mut mounted_vpks = Vec::new();
        let mut seen_vpks: HashSet<String> = HashSet::new();
        if let Some(anchor) = anchor_path {
            seen_vpks.insert(anchor.to_string_lossy().replace('\\', "/").to_ascii_lowercase());
        }

        for dir in &search_dirs {
            if mounted_vpks.len() >= 24 {
                break;
            }
            if let Ok(rd) = fs::read_dir(dir) {
                let mut candidates: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && p.file_name()
                                .and_then(|s| s.to_str())
                                .map(|n| {
                                    let l = n.to_ascii_lowercase();
                                    l == "pak01_dir.vpk" || l.ends_with("_dir.vpk")
                                })
                                .unwrap_or(false)
                    })
                    .collect();
                // Prefer pak01_dir.vpk first
                candidates.sort_by_key(|p| {
                    let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    if n == "pak01_dir.vpk" { 0 } else { 1 }
                });
                for vp in candidates {
                    if mounted_vpks.len() >= 24 {
                        break;
                    }
                    let key = vp.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
                    if !seen_vpks.insert(key) {
                        continue;
                    }
                    if let Some(cached) = open_mounted_vpk_cached(&vp, {
                        let fname = vp.file_name().and_then(|s| s.to_str()).unwrap_or("pak01_dir.vpk");
                        vp.parent()
                            .and_then(|par| par.file_name())
                            .and_then(|s| s.to_str())
                            .map(|d| format!("{d}/{fname}"))
                            .unwrap_or_else(|| fname.to_string())
                    }) {
                        mounted_vpks.push(cached);
                    }
                }
            }
        }

        Self {
            search_dirs,
            mounted_vpks,
        }
    }

    pub fn summary(&self) -> (usize, usize) {
        (self.search_dirs.len(), self.mounted_vpks.len())
    }

    pub fn read_asset(
        &self,
        rel_path: &str,
        primary_pack: Option<&PackFile>,
        extra_pak: Option<&HashMap<String, Vec<u8>>>,
    ) -> Option<(Vec<u8>, AssetSource)> {
        let clean = rel_path.replace('\\', "/").trim_start_matches('/').to_string();
        let lower = clean.to_ascii_lowercase();

        if let Some(pak) = extra_pak {
            if let Some(b) = pak.get(&lower) {
                return Some((b.clone(), AssetSource::BspPakfile));
            }
        }

        if let Some(pk) = primary_pack {
            if let Some(b) = read_pack_ci(pk, &clean) {
                return Some((b, AssetSource::CurrentPack));
            }
        }

        for dir in &self.search_dirs {
            let candidate = dir.join(&lower);
            if candidate.is_file() {
                if let Ok(b) = fs::read(&candidate) {
                    let dname = dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("dir")
                        .to_string();
                    return Some((b, AssetSource::LinkedFolder(dname)));
                }
            }
        }

        for entry in &self.mounted_vpks {
            if let Ok(b) = entry.pack.read_entry(&clean) {
                return Some((b, AssetSource::MountedVpk(entry.name.clone())));
            }
            if let Some(orig) = entry.ci_index.get(&lower) {
                if let Ok(b) = entry.pack.read_entry(orig) {
                    return Some((b, AssetSource::MountedVpk(entry.name.clone())));
                }
            }
        }

        None
    }

    pub fn load_studio_model(
        &self,
        mdl_rel_path: &str,
        primary_pack: Option<&PackFile>,
        extra_pak: Option<&HashMap<String, Vec<u8>>>,
    ) -> Option<BakedModel> {
        let norm = mdl_rel_path.replace('\\', "/").trim_start_matches('/').to_string();
        let stem = norm
            .rsplit_once('.')
            .map(|(b, _)| b)
            .unwrap_or(&norm)
            .to_string();

        let (mdl_bytes, _) = self.read_asset(&format!("{stem}.mdl"), primary_pack, extra_pak)?;
        let (vvd_bytes, _) = self.read_asset(&format!("{stem}.vvd"), primary_pack, extra_pak)?;

        let mut vtx_bytes = None;
        for ext in [".dx90.vtx", ".dx80.vtx", ".sw.vtx", ".vtx"] {
            if let Some((b, _)) = self.read_asset(&format!("{stem}{ext}"), primary_pack, extra_pak) {
                vtx_bytes = Some(b);
                break;
            }
        }
        let vtx = vtx_bytes?;
        parse_studio_model(&mdl_bytes, &vtx, &vvd_bytes, 0).ok()
    }
}

pub fn read_pack_ci(pack: &PackFile, path: &str) -> Option<Vec<u8>> {
    let clean = path.replace('\\', "/");
    if let Ok(b) = pack.read_entry(&clean) {
        return Some(b);
    }
    let lower = clean.to_ascii_lowercase();
    if lower != clean {
        if let Ok(b) = pack.read_entry(&lower) {
            return Some(b);
        }
    }
    if let Some(found) = pack.entries().keys().find(|k| k.to_ascii_lowercase() == lower) {
        return pack.read_entry(found).ok();
    }
    None
}
