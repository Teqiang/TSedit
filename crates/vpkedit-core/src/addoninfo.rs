use crate::kv1::KV1;
use crate::PackFile;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddonCollaborator {
    pub index: u32,
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddonContentTag {
    pub raw_key: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddonInfo {
    pub steam_app_id: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub tagline: Option<String>,
    pub author: Option<String>,
    pub steam_group: Option<String>,
    pub author_steam_id: Option<String>,
    pub urls: Vec<(String, String)>,
    pub collaborators: Vec<AddonCollaborator>,
    pub content_tags: Vec<AddonContentTag>,
    pub extra_fields: Vec<(String, String)>,
}

impl AddonInfo {
    pub fn has_any_metadata(&self) -> bool {
        self.title.is_some()
            || self.version.is_some()
            || self.description.is_some()
            || self.tagline.is_some()
            || self.author.is_some()
            || self.steam_app_id.is_some()
            || self.steam_group.is_some()
            || self.author_steam_id.is_some()
            || !self.urls.is_empty()
            || !self.collaborators.is_empty()
            || !self.content_tags.is_empty()
            || !self.extra_fields.is_empty()
    }

    /// Resolves a direct clickable URL for the addon author (`addonauthorurl` or `addonauthorSteamID`), if available.
    pub fn primary_author_url(&self) -> Option<String> {
        for (k, v) in &self.extra_fields {
            if k.eq_ignore_ascii_case("addonauthorurl") || k.eq_ignore_ascii_case("addonauthor_url") {
                let t = v.trim();
                if t.starts_with("http://") || t.starts_with("https://") {
                    return Some(t.to_string());
                }
            }
        }
        if let Some(ref sid) = self.author_steam_id {
            let t = sid.trim();
            if t.starts_with("http://") || t.starts_with("https://") {
                return Some(t.to_string());
            }
            if t.starts_with("steamcommunity.com/") || t.starts_with("www.steamcommunity.com/") {
                return Some(format!("https://{t}"));
            }
            if t.len() >= 15 && t.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("https://steamcommunity.com/profiles/{t}"));
            }
            if t.len() >= 2
                && t.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && !t.to_ascii_uppercase().starts_with("STEAM_")
            {
                return Some(format!("https://steamcommunity.com/id/{t}"));
            }
        }
        for (_, u) in &self.urls {
            let low = u.trim().to_ascii_lowercase();
            if low.contains("steamcommunity.com/profiles/") || low.contains("steamcommunity.com/id/") {
                return Some(u.trim().to_string());
            }
        }
        None
    }

    pub fn parse_bytes(bytes: &[u8]) -> Option<Self> {
        let text = decode_addon_text(bytes);
        Self::parse_str(&text)
    }

    pub fn parse_str(input: &str) -> Option<Self> {
        let kv = KV1::parse(input);
        let root = kv
            .children
            .iter()
            .find(|c| c.key.eq_ignore_ascii_case("AddonInfo"))
            .or_else(|| kv.children.first())?;

        if root.children.is_empty() && !root.key.eq_ignore_ascii_case("AddonInfo") {
            return None;
        }

        let mut info = Self::default();
        let mut collab_names: BTreeMap<u32, String> = BTreeMap::new();
        let mut collab_urls: BTreeMap<u32, String> = BTreeMap::new();
        let mut seen_tags: Vec<String> = Vec::new();

        for child in &root.children {
            let key = child.key.trim();
            let val = child.value.trim();
            if key.is_empty() {
                continue;
            }
            let low = key.to_ascii_lowercase();
            match low.as_str() {
                "addonsteamappid" => {
                    if !val.is_empty() {
                        info.steam_app_id = Some(val.to_string());
                    }
                }
                "addontitle" => {
                    if !val.is_empty() {
                        info.title = Some(val.to_string());
                    }
                }
                "addonversion" => {
                    if !val.is_empty() {
                        info.version = Some(val.to_string());
                    }
                }
                "addondescription" => {
                    if !val.is_empty() {
                        info.description = Some(val.to_string());
                    }
                }
                "addontagline" => {
                    if !is_placeholder_value(val) {
                        info.tagline = Some(val.to_string());
                    }
                }
                "addonauthor" => {
                    if !val.is_empty() {
                        info.author = Some(val.to_string());
                    }
                }
                "addonsteamgroupname" => {
                    if !is_placeholder_value(val) {
                        info.steam_group = Some(val.to_string());
                    }
                }
                "addonauthorsteamid" => {
                    if !is_placeholder_value(val) {
                        info.author_steam_id = Some(val.to_string());
                    }
                }
                _ if low.starts_with("addonurl") => {
                    if !val.is_empty() && !is_placeholder_value(val) {
                        info.urls.push((key.to_string(), val.to_string()));
                    }
                }
                _ if low.starts_with("addoncolabuser") => {
                    let rest = &low["addoncolabuser".len()..];
                    if let Some(num_str) = rest.strip_suffix("url") {
                        if let Ok(idx) = num_str.parse::<u32>() {
                            if !val.is_empty() && !is_placeholder_value(val) {
                                collab_urls.insert(idx, val.to_string());
                            }
                        }
                    } else if let Ok(idx) = rest.parse::<u32>() {
                        if !val.is_empty() && !is_placeholder_value(val) {
                            collab_names.insert(idx, val.to_string());
                        }
                    }
                }
                _ if low.starts_with("addoncontent_") => {
                    if is_truthy(val) && !seen_tags.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                        seen_tags.push(key.to_string());
                        let suffix = &key["addonContent_".len().min(key.len())..];
                        let label = addon_content_tag_label(suffix);
                        info.content_tags.push(AddonContentTag {
                            raw_key: key.to_string(),
                            label,
                        });
                    }
                }
                _ => {
                    if !val.is_empty() && !is_placeholder_value(val) && child.children.is_empty() {
                        info.extra_fields.push((key.to_string(), val.to_string()));
                    }
                }
            }
        }

        let mut all_indices: Vec<u32> = collab_names
            .keys()
            .chain(collab_urls.keys())
            .copied()
            .collect();
        all_indices.sort_unstable();
        all_indices.dedup();

        for idx in all_indices {
            let name = collab_names.remove(&idx).unwrap_or_default();
            let url = collab_urls.remove(&idx);
            if name.is_empty() && url.is_none() {
                continue;
            }
            let display_name = if name.is_empty() {
                format!("Collaborator {idx}")
            } else {
                name
            };
            info.collaborators.push(AddonCollaborator {
                index: idx,
                name: display_name,
                url,
            });
        }

        Some(info)
    }
}

pub fn addon_appid_name(app_id: &str) -> Option<&'static str> {
    match app_id.trim() {
        "550" => Some("Left 4 Dead 2"),
        "500" => Some("Left 4 Dead"),
        "4000" => Some("Garry's Mod"),
        "220" => Some("Half-Life 2"),
        "620" => Some("Portal 2"),
        "400" => Some("Portal"),
        "440" => Some("Team Fortress 2"),
        "240" => Some("Counter-Strike: Source"),
        "730" => Some("Counter-Strike 2 / CS:GO"),
        _ => None,
    }
}

pub fn find_addoninfo_path(pack: &PackFile) -> Option<String> {
    let entries = pack.entries();
    entries
        .keys()
        .find(|p| p.eq_ignore_ascii_case("addoninfo.txt"))
        .cloned()
        .or_else(|| {
            entries
                .keys()
                .find(|p| {
                    p.rsplit('/')
                        .next()
                        .unwrap_or(p)
                        .eq_ignore_ascii_case("addoninfo.txt")
                })
                .cloned()
        })
}

pub fn find_addonvideo_path(pack: &PackFile) -> Option<String> {
    let entries = pack.entries();
    entries
        .keys()
        .find(|p| p.eq_ignore_ascii_case("addonvideo.gif"))
        .cloned()
        .or_else(|| {
            entries
                .keys()
                .find(|p| {
                    p.rsplit('/')
                        .next()
                        .unwrap_or(p)
                        .eq_ignore_ascii_case("addonvideo.gif")
                })
                .cloned()
        })
}

pub fn find_addonimage_path(pack: &PackFile) -> Option<String> {
    const EXTS: &[&str] = &[
        "addonimage.jpg",
        "addonimage.jpeg",
        "addonimage.png",
        "addonimage.vtf",
        "addonimage.tga",
        "addonimage.bmp",
        "addonimage.webp",
    ];
    let entries = pack.entries();
    for target in EXTS {
        if let Some(p) = entries.keys().find(|p| p.eq_ignore_ascii_case(target)) {
            return Some(p.clone());
        }
    }
    for target in EXTS {
        if let Some(p) = entries
            .keys()
            .find(|p| p.rsplit('/').next().unwrap_or(p).eq_ignore_ascii_case(target))
        {
            return Some(p.clone());
        }
    }
    None
}

pub fn decode_addon_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    let s = String::from_utf8_lossy(bytes);
    s.trim_start_matches('\u{feff}').to_string()
}

fn is_truthy(val: &str) -> bool {
    let t = val.trim();
    t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
}

fn is_placeholder_value(val: &str) -> bool {
    let t = val.trim();
    t.is_empty() || t == "0" || t.eq_ignore_ascii_case("n/a")
}

fn addon_content_tag_label(suffix: &str) -> String {
    match suffix.to_ascii_lowercase().as_str() {
        "survivors" => "Survivors".into(),
        "bill" => "Bill".into(),
        "francis" => "Francis".into(),
        "louis" => "Louis".into(),
        "zoey" => "Zoey".into(),
        "coach" => "Coach".into(),
        "ellis" => "Ellis".into(),
        "nick" => "Nick".into(),
        "rochelle" => "Rochelle".into(),
        "commoninfected" => "Common Infected".into(),
        "specialinfected" => "Special Infected".into(),
        "bossinfected" => "Boss Infected".into(),
        "boomer" => "Boomer".into(),
        "charger" => "Charger".into(),
        "hunter" => "Hunter".into(),
        "jockey" => "Jockey".into(),
        "smoker" => "Smoker".into(),
        "spitter" => "Spitter".into(),
        "tank" => "Tank".into(),
        "witch" => "Witch".into(),
        "campaign" => "Campaign".into(),
        "miscellaneous" => "Miscellaneous".into(),
        "models" => "Models".into(),
        "script" => "Script".into(),
        "sound" => "Sound".into(),
        "textures" => "Textures".into(),
        "ui" => "UI".into(),
        "weapon" => "Weapon".into(),
        "items" => "Items".into(),
        "coop" => "Co-op".into(),
        "mutations" => "Mutations".into(),
        "realism" => "Realism".into(),
        "realismversus" => "Realism Versus".into(),
        "scavenge" => "Scavenge".into(),
        "singleplayer" => "Single Player".into(),
        "survival" => "Survival".into(),
        "versus" => "Versus".into(),
        "grenadelauncher" => "Grenade Launcher".into(),
        "m60" => "M60".into(),
        "melee" => "Melee".into(),
        "pistol" => "Pistol".into(),
        "rifle" => "Rifle".into(),
        "shotgun" => "Shotgun".into(),
        "smg" => "SMG".into(),
        "sniper" => "Sniper".into(),
        "throwable" => "Throwable".into(),
        "adrenaline" => "Adrenaline".into(),
        "defibrillator" => "Defibrillator".into(),
        "medkit" => "Medkit".into(),
        "other" => "Other".into(),
        "pills" => "Pills".into(),
        "map" => "Map".into(),
        "skin" => "Skin".into(),
        "weaponmodel" => "Weapon Model".into(),
        "music" => "Music".into(),
        "prop" => "Prop".into(),
        "prefab" => "Prefab".into(),
        "spray" => "Spray".into(),
        "backgroundmovie" => "Background Movie".into(),
        _ => suffix.replace('_', " "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_l4d2_addoninfo_with_tags_and_collaborators() {
        let sample = r#"
"AddonInfo"
{
    addonSteamAppID         550
    addontitle              "Campaña L4D2 Custom"
    addonversion            "2.4"
    addonDescription        "Descripción multilínea
con soporte completo"
    addontagline            "0"
    addonauthor             "Teqiang"
    addonSteamGroupName     "N/A"
    addonauthorSteamID      "76561198000000000"
    addonURL0               "https://steamcommunity.com/sharedfiles/filedetails/?id=12345"
    addoncolabuser1         "@helper"
    addoncolabuser1url      "https://example.com/helper"
    addonContent_Survivors  "1"
    addonContent_Zoey       "1"
    addonContent_Campaign   "1"
    addonContent_Models     "1"
    addonContent_Sound      "0"
    addonContent_Music      "1"
}
"#;
        let info = AddonInfo::parse_str(sample).expect("parse addoninfo");
        assert_eq!(info.steam_app_id.as_deref(), Some("550"));
        assert_eq!(info.title.as_deref(), Some("Campaña L4D2 Custom"));
        assert_eq!(info.version.as_deref(), Some("2.4"));
        assert!(info.description.as_deref().unwrap_or("").contains("multilínea"));
        assert_eq!(info.tagline, None);
        assert_eq!(info.steam_group, None);
        assert_eq!(info.author.as_deref(), Some("Teqiang"));
        assert_eq!(info.author_steam_id.as_deref(), Some("76561198000000000"));
        assert_eq!(info.urls.len(), 1);
        assert_eq!(info.collaborators.len(), 1);
        assert_eq!(info.collaborators[0].name, "@helper");
        assert_eq!(
            info.collaborators[0].url.as_deref(),
            Some("https://example.com/helper")
        );
        let labels: Vec<&str> = info.content_tags.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["Survivors", "Zoey", "Campaign", "Models", "Music"]);
    }

    #[test]
    fn parses_real_l4d2_vpk_addoninfo_and_addonimage() {
        let vpk_path = std::path::Path::new(
            r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\l4d2.vpk",
        );
        if !vpk_path.exists() {
            return;
        }
        let pack = crate::PackFile::open(vpk_path, None).expect("open l4d2.vpk");
        let info_path = find_addoninfo_path(&pack).expect("addoninfo.txt in l4d2.vpk");
        let info_bytes = pack.read_entry(&info_path).expect("read addoninfo.txt");
        let info = AddonInfo::parse_bytes(&info_bytes).expect("parse addoninfo.txt from l4d2.vpk");
        assert!(info.title.as_deref().unwrap_or("").contains("RESTAURADAS"));
        assert_eq!(info.version.as_deref(), Some("1.3"));
        assert_eq!(info.steam_app_id.as_deref(), Some("550"));
        assert_eq!(info.author.as_deref(), Some("S T E R E O"));
        assert!(info.content_tags.iter().any(|t| t.label == "Sound"));

        let img_path = find_addonimage_path(&pack).expect("addonimage in l4d2.vpk");
        let img_bytes = pack.read_entry(&img_path).expect("read addonimage");
        assert!(img_bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    }
}
