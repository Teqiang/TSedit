use crate::kv1::KV1;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Steam AppIDs for Source Engine titles with Steam Workshop support.
const WORKSHOP_SOURCE_APP_IDS: &[u32] = &[
    220,    // Half-Life 2
    440,    // Team Fortress 2
    550,    // Left 4 Dead 2
    620,    // Portal 2
    4000,   // Garry's Mod
    17520,  // Synergy
    17710,  // Nuclear Dawn
    222880, // Insurgency
    224260, // No More Room in Hell
    238430, // Contagion
    362890, // Black Mesa
];

#[derive(Debug, Clone)]
pub struct SteamGame {
    pub name: String,
    pub install_dir: PathBuf,
    pub app_id: Option<u32>,
    pub workshop_dir: Option<PathBuf>,
    pub library_cache_dir: Option<PathBuf>,
}

pub fn scan_source_games() -> Vec<SteamGame> {
    let mut games = Vec::new();
    let Some(steam_root) = find_steam_root() else {
        return games;
    };

    let mut lib_folders = vec![steam_root.clone()];
    let lib_vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = fs::read_to_string(&lib_vdf) {
        let kv = KV1::parse(&text);
        if let Some(root) = kv.get("libraryfolders") {
            for child in &root.children {
                if let Some(path_node) = child.get("path") {
                    let p = PathBuf::from(&path_node.value);
                    if p.is_dir() && !lib_folders.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
                        lib_folders.push(p);
                    }
                }
            }
        }
    }

    let mut seen_ids = HashSet::new();
    for lib in &lib_folders {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(acf) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let kv = KV1::parse(&acf);
            let Some(app_state) = kv.get("AppState") else {
                continue;
            };
            let Some(app_id) = app_state
                .get("appid")
                .and_then(|n| n.value.parse::<u32>().ok())
            else {
                continue;
            };
            if !WORKSHOP_SOURCE_APP_IDS.contains(&app_id) || !seen_ids.insert(app_id) {
                continue;
            }

            let name = app_state
                .get("name")
                .map(|n| n.value.clone())
                .unwrap_or_default();
            let installdir = app_state
                .get("installdir")
                .map(|n| n.value.clone())
                .unwrap_or_default();
            if name.is_empty() || installdir.is_empty() {
                continue;
            }
            let full_dir = steamapps.join("common").join(&installdir);
            if !full_dir.is_dir() || !is_source_dir(&full_dir) {
                continue;
            }

            let ws = steamapps
                .join("workshop")
                .join("content")
                .join(app_id.to_string());
            let workshop_dir = ws.is_dir().then_some(ws);

            let lc = steam_root
                .join("appcache")
                .join("librarycache")
                .join(app_id.to_string());
            let library_cache_dir = lc.is_dir().then_some(lc);

            games.push(SteamGame {
                name,
                install_dir: full_dir,
                app_id: Some(app_id),
                workshop_dir,
                library_cache_dir,
            });
        }
    }

    games.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    games
}

fn is_source_dir(dir: &Path) -> bool {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && p.join("gameinfo.txt").is_file() {
                return true;
            }
        }
    }
    dir.join("hl2.exe").is_file()
        || dir.join("hl2_linux").is_file()
        || dir.join("hl2.sh").is_file()
        || dir.join("left4dead2.exe").is_file()
        || dir.join("left4dead2_linux").is_file()
        || dir.join("left4dead2.sh").is_file()
        || dir.join("portal2.exe").is_file()
        || dir.join("portal2_linux").is_file()
        || dir.join("portal2.sh").is_file()
        || dir.join("gmod.exe").is_file()
        || dir.join("gmod").is_file()
}

#[cfg(windows)]
fn find_steam_root() -> Option<PathBuf> {
    for (key, val) in [
        (r"HKCU\Software\Valve\Steam", "SteamPath"),
        (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        (r"HKLM\SOFTWARE\Valve\Steam", "InstallPath"),
    ] {
        if let Some(p) = query_reg_string(key, val) {
            let pb = PathBuf::from(p.replace('/', "\\"));
            if pb.join("steamapps").is_dir() {
                return Some(pb);
            }
        }
    }

    let candidates = [
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
        PathBuf::from(r"D:\Steam"),
        PathBuf::from(r"D:\SteamLibrary"),
        PathBuf::from(r"E:\Steam"),
    ];
    for c in candidates {
        if c.join("steamapps").is_dir() {
            return Some(c);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn find_steam_root() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        candidates.push(PathBuf::from(xdg).join("Steam"));
    }
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        candidates.push(h.join(".steam/steam"));
        candidates.push(h.join(".steam/root"));
        candidates.push(h.join(".local/share/Steam"));
        candidates.push(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        candidates.push(h.join("snap/steam/common/.local/share/Steam"));
    }
    candidates
        .into_iter()
        .find(|c| c.join("steamapps").is_dir())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn find_steam_root() -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn query_reg_string(key: &str, value_name: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", key, "/v", value_name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(value_name) {
            if let Some(idx) = trimmed.find("REG_SZ") {
                let rest = trimmed[idx + "REG_SZ".len()..].trim();
                if !rest.is_empty() {
                    return Some(rest.to_string());
                }
            }
        }
    }
    None
}

trait PathEqAscii {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqAscii for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}
