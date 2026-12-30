use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[serde(alias = "Light", alias = "SpotifyLight", alias = "LiquidGlassLight")]
    StudioLight,
    #[default]
    #[serde(other)]
    ConsoleDark,
}

impl AppTheme {
    pub fn all() -> &'static [AppTheme] {
        &[AppTheme::ConsoleDark, AppTheme::StudioLight]
    }

    pub fn label(self, lang: AppLanguage) -> &'static str {
        match (self, lang.resolve()) {
            (AppTheme::ConsoleDark, AppLanguage::Spanish) => "Consola Oscura",
            (AppTheme::ConsoleDark, AppLanguage::French) => "Console Sombre",
            (AppTheme::ConsoleDark, AppLanguage::German) => "Dunkle Konsole",
            (AppTheme::ConsoleDark, AppLanguage::Portuguese) => "Console Escuro",
            (AppTheme::ConsoleDark, AppLanguage::Russian) => "Тёмная консоль",
            (AppTheme::ConsoleDark, AppLanguage::Chinese) => "深色控制台",
            (AppTheme::ConsoleDark, AppLanguage::Japanese) => "ダークコンソール",
            (AppTheme::ConsoleDark, AppLanguage::Korean) => "다크 콘솔",
            (AppTheme::ConsoleDark, _) => "Console Dark",
            (AppTheme::StudioLight, AppLanguage::Spanish) => "Estudio Claro",
            (AppTheme::StudioLight, AppLanguage::French) => "Studio Clair",
            (AppTheme::StudioLight, AppLanguage::German) => "Helles Studio",
            (AppTheme::StudioLight, AppLanguage::Portuguese) => "Estúdio Claro",
            (AppTheme::StudioLight, AppLanguage::Russian) => "Светлая студия",
            (AppTheme::StudioLight, AppLanguage::Chinese) => "浅色工作室",
            (AppTheme::StudioLight, AppLanguage::Japanese) => "ライトスタジオ",
            (AppTheme::StudioLight, AppLanguage::Korean) => "라이트 스튜디오",
            (AppTheme::StudioLight, _) => "Studio Light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DiscordPrivacyMode {
    #[default]
    VpkAndFile,
    FileOnly,
    VpkOnly,
    Hidden,
}

impl DiscordPrivacyMode {
    pub fn all() -> &'static [DiscordPrivacyMode] {
        &[
            DiscordPrivacyMode::VpkAndFile,
            DiscordPrivacyMode::FileOnly,
            DiscordPrivacyMode::VpkOnly,
            DiscordPrivacyMode::Hidden,
        ]
    }

    pub fn label(self, lang: AppLanguage) -> &'static str {
        match (self, lang.resolve()) {
            (Self::VpkAndFile, AppLanguage::Spanish) => "Mostrar VPK + archivo",
            (Self::VpkAndFile, AppLanguage::Portuguese) => "Mostrar VPK + arquivo",
            (Self::VpkAndFile, AppLanguage::French) => "Afficher VPK + fichier",
            (Self::VpkAndFile, AppLanguage::German) => "VPK + Datei anzeigen",
            (Self::VpkAndFile, AppLanguage::Russian) => "Показывать VPK + файл",
            (Self::VpkAndFile, AppLanguage::Chinese) => "显示 VPK + 文件名",
            (Self::VpkAndFile, AppLanguage::Japanese) => "VPK + ファイル名を表示",
            (Self::VpkAndFile, AppLanguage::Korean) => "VPK + 파일 표시",
            (Self::VpkAndFile, _) => "Show VPK + file",
            (Self::FileOnly, AppLanguage::Spanish) => "Solo nombre del archivo",
            (Self::FileOnly, AppLanguage::Portuguese) => "Somente nome do arquivo",
            (Self::FileOnly, AppLanguage::French) => "Nom du fichier uniquement",
            (Self::FileOnly, AppLanguage::German) => "Nur Dateiname",
            (Self::FileOnly, AppLanguage::Russian) => "Только имя файла",
            (Self::FileOnly, AppLanguage::Chinese) => "仅显示文件名",
            (Self::FileOnly, AppLanguage::Japanese) => "ファイル名のみ",
            (Self::FileOnly, AppLanguage::Korean) => "파일 이름만",
            (Self::FileOnly, _) => "File name only",
            (Self::VpkOnly, AppLanguage::Spanish) => "Solo nombre del VPK",
            (Self::VpkOnly, AppLanguage::Portuguese) => "Somente nome do VPK",
            (Self::VpkOnly, AppLanguage::French) => "Nom du VPK uniquement",
            (Self::VpkOnly, AppLanguage::German) => "Nur VPK-Name",
            (Self::VpkOnly, AppLanguage::Russian) => "Только имя VPK",
            (Self::VpkOnly, AppLanguage::Chinese) => "仅显示 VPK 名",
            (Self::VpkOnly, AppLanguage::Japanese) => "VPK 名のみ",
            (Self::VpkOnly, AppLanguage::Korean) => "VPK 이름만",
            (Self::VpkOnly, _) => "VPK name only",
            (Self::Hidden, AppLanguage::Spanish) => "No mostrar nada (oculto)",
            (Self::Hidden, AppLanguage::Portuguese) => "Não mostrar nada (oculto)",
            (Self::Hidden, AppLanguage::French) => "Ne rien afficher (masqué)",
            (Self::Hidden, AppLanguage::German) => "Nichts anzeigen (ausgeblendet)",
            (Self::Hidden, AppLanguage::Russian) => "Ничего не показывать (скрыто)",
            (Self::Hidden, AppLanguage::Chinese) => "隐藏（不显示）",
            (Self::Hidden, AppLanguage::Japanese) => "非表示（何も表示しない）",
            (Self::Hidden, AppLanguage::Korean) => "표시 안 함 (숨김)",
            (Self::Hidden, _) => "Show nothing (hidden)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DiscordLocale {
    #[default]
    Auto,
    Spanish,
    English,
    German,
    French,
    Portuguese,
    Italian,
    Russian,
    Chinese,
    Japanese,
    Korean,
    Polish,
    Turkish,
}

impl DiscordLocale {
    pub fn all() -> &'static [DiscordLocale] {
        &[
            Self::Auto,
            Self::Spanish,
            Self::English,
            Self::German,
            Self::French,
            Self::Portuguese,
            Self::Italian,
            Self::Russian,
            Self::Chinese,
            Self::Japanese,
            Self::Korean,
            Self::Polish,
            Self::Turkish,
        ]
    }

    pub fn label(self, app_lang: AppLanguage) -> &'static str {
        match self {
            Self::Auto => match app_lang.resolve() {
                AppLanguage::Spanish => "Automático (idioma de Discord/sistema)",
                AppLanguage::Chinese => "自动（Discord / 系统语言）",
                _ => "Auto (Discord/system language)",
            },
            Self::Spanish => "Español",
            Self::English => "English",
            Self::German => "Deutsch",
            Self::French => "Français",
            Self::Portuguese => "Português",
            Self::Italian => "Italiano",
            Self::Russian => "Русский",
            Self::Chinese => "简体中文",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
            Self::Polish => "Polski",
            Self::Turkish => "Türkçe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppLanguage {
    #[default]
    System,
    English,
    Chinese,
    Hindi,
    Spanish,
    French,
    Arabic,
    Bengali,
    Portuguese,
    Russian,
    Urdu,
    Indonesian,
    German,
    Japanese,
    Swahili,
    Marathi,
    Telugu,
    Turkish,
    Tamil,
    Vietnamese,
    Korean,
}

#[cfg(windows)]
fn detect_system_app_language() -> AppLanguage {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let primary = unsafe { GetUserDefaultUILanguage() } & 0x03FF;
    match primary {
        0x04 => AppLanguage::Chinese,
        0x39 => AppLanguage::Hindi,
        0x0A => AppLanguage::Spanish,
        0x0C => AppLanguage::French,
        0x01 => AppLanguage::Arabic,
        0x45 => AppLanguage::Bengali,
        0x16 => AppLanguage::Portuguese,
        0x19 => AppLanguage::Russian,
        0x20 => AppLanguage::Urdu,
        0x21 => AppLanguage::Indonesian,
        0x07 => AppLanguage::German,
        0x11 => AppLanguage::Japanese,
        0x41 => AppLanguage::Swahili,
        0x4E => AppLanguage::Marathi,
        0x4A => AppLanguage::Telugu,
        0x1F => AppLanguage::Turkish,
        0x49 => AppLanguage::Tamil,
        0x2A => AppLanguage::Vietnamese,
        0x12 => AppLanguage::Korean,
        _ => AppLanguage::English,
    }
}

#[cfg(not(windows))]
fn detect_system_app_language() -> AppLanguage {
    let raw = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let code = raw
        .split(['.', '_', '-', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match code.as_str() {
        "zh" => AppLanguage::Chinese,
        "hi" => AppLanguage::Hindi,
        "es" => AppLanguage::Spanish,
        "fr" => AppLanguage::French,
        "ar" => AppLanguage::Arabic,
        "bn" => AppLanguage::Bengali,
        "pt" => AppLanguage::Portuguese,
        "ru" => AppLanguage::Russian,
        "ur" => AppLanguage::Urdu,
        "id" | "in" => AppLanguage::Indonesian,
        "de" => AppLanguage::German,
        "ja" => AppLanguage::Japanese,
        "sw" => AppLanguage::Swahili,
        "mr" => AppLanguage::Marathi,
        "te" => AppLanguage::Telugu,
        "tr" => AppLanguage::Turkish,
        "ta" => AppLanguage::Tamil,
        "vi" => AppLanguage::Vietnamese,
        "ko" => AppLanguage::Korean,
        _ => AppLanguage::English,
    }
}

impl AppLanguage {
    pub fn resolve(self) -> AppLanguage {
        match self {
            AppLanguage::System => detect_system_app_language(),
            other => other,
        }
    }

    pub fn all() -> &'static [AppLanguage] {
        &[
            AppLanguage::System,
            AppLanguage::English,
            AppLanguage::Spanish,
            AppLanguage::Chinese,
            AppLanguage::Hindi,
            AppLanguage::Arabic,
            AppLanguage::French,
            AppLanguage::Bengali,
            AppLanguage::Portuguese,
            AppLanguage::Russian,
            AppLanguage::Urdu,
            AppLanguage::Indonesian,
            AppLanguage::German,
            AppLanguage::Japanese,
            AppLanguage::Swahili,
            AppLanguage::Marathi,
            AppLanguage::Telugu,
            AppLanguage::Turkish,
            AppLanguage::Tamil,
            AppLanguage::Vietnamese,
            AppLanguage::Korean,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            AppLanguage::System => match detect_system_app_language() {
                AppLanguage::Spanish => "Idioma del sistema",
                AppLanguage::Chinese => "系统默认语言",
                AppLanguage::Japanese => "システム言語",
                AppLanguage::Korean => "시스템 언어",
                AppLanguage::Russian => "Язык системы",
                AppLanguage::French => "Langue du système",
                AppLanguage::German => "Systemsprache",
                AppLanguage::Portuguese => "Idioma do sistema",
                _ => "System Default",
            },
            AppLanguage::English => "English",
            AppLanguage::Chinese => "中文 (Mandarin)",
            AppLanguage::Hindi => "हिन्दी (Hindi)",
            AppLanguage::Spanish => "Español",
            AppLanguage::French => "Français",
            AppLanguage::Arabic => "العربية (Arabic)",
            AppLanguage::Bengali => "বাংলা (Bengali)",
            AppLanguage::Portuguese => "Português",
            AppLanguage::Russian => "Русский (Russian)",
            AppLanguage::Urdu => "اردو (Urdu)",
            AppLanguage::Indonesian => "Bahasa Indonesia",
            AppLanguage::German => "Deutsch",
            AppLanguage::Japanese => "日本語 (Japanese)",
            AppLanguage::Swahili => "Kiswahili",
            AppLanguage::Marathi => "मराठी (Marathi)",
            AppLanguage::Telugu => "తెలుగు (Telugu)",
            AppLanguage::Turkish => "Türkçe",
            AppLanguage::Tamil => "தமிழ் (Tamil)",
            AppLanguage::Vietnamese => "Tiếng Việt",
            AppLanguage::Korean => "한국어 (Korean)",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            AppLanguage::System => self.resolve().short_code(),
            AppLanguage::English => "EN",
            AppLanguage::Chinese => "ZH",
            AppLanguage::Hindi => "HI",
            AppLanguage::Spanish => "ES",
            AppLanguage::French => "FR",
            AppLanguage::Arabic => "AR",
            AppLanguage::Bengali => "BN",
            AppLanguage::Portuguese => "PT",
            AppLanguage::Russian => "RU",
            AppLanguage::Urdu => "UR",
            AppLanguage::Indonesian => "ID",
            AppLanguage::German => "DE",
            AppLanguage::Japanese => "JA",
            AppLanguage::Swahili => "SW",
            AppLanguage::Marathi => "MR",
            AppLanguage::Telugu => "TE",
            AppLanguage::Turkish => "TR",
            AppLanguage::Tamil => "TA",
            AppLanguage::Vietnamese => "VI",
            AppLanguage::Korean => "KO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MonitorConsent {
    #[default]
    NotAsked,
    Accepted,
    PrivateHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DirViewMode {
    ExtraLargeIcons,
    LargeIcons,
    MediumIcons,
    SmallIcons,
    List,
    #[default]
    Details,
    Tiles,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppOptions {
    pub theme: AppTheme,
    pub language: AppLanguage,
    pub dir_view_mode: DirViewMode,
    pub entry_tree_auto_expand: bool,
    pub entry_tree_allow_dir_drag: bool,
    pub entry_tree_allow_file_drag: bool,
    pub entry_tree_auto_collapse: bool,
    pub entry_tree_hide_icons: bool,
    pub advanced_file_props: bool,
    pub disable_startup_update_check: bool,
    pub disable_steam_scanner: bool,
    pub camera_speed: f32,
    pub open_recent: Vec<String>,
    pub ignored_update_version: String,
    pub discord_rpc_enabled: bool,
    pub discord_privacy: DiscordPrivacyMode,
    pub discord_locale: DiscordLocale,
    pub discord_client_id: String,
    pub monitor_consent: MonitorConsent,
    pub monitor_share_enabled: bool,
    pub monitor_alias: String,
    pub monitor_relay_url: String,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            theme: AppTheme::ConsoleDark,
            language: AppLanguage::System,
            dir_view_mode: DirViewMode::Details,
            entry_tree_auto_expand: false,
            entry_tree_allow_dir_drag: true,
            entry_tree_allow_file_drag: true,
            entry_tree_auto_collapse: false,
            entry_tree_hide_icons: false,
            advanced_file_props: false,
            disable_startup_update_check: true,
            disable_steam_scanner: false,
            camera_speed: 1.0,
            open_recent: Vec::new(),
            ignored_update_version: String::new(),
            discord_rpc_enabled: true,
            discord_privacy: DiscordPrivacyMode::VpkAndFile,
            discord_locale: DiscordLocale::Auto,
            discord_client_id: crate::discord_rpc::DEFAULT_DISCORD_APP_ID.to_string(),
            monitor_consent: MonitorConsent::NotAsked,
            monitor_share_enabled: false,
            monitor_alias: String::new(),
            monitor_relay_url: String::new(),
        }
    }
}

impl AppOptions {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("teqiang").join("tsedit.json"))
    }

    pub fn load() -> Self {
        let mut loaded: Option<Self> = None;
        if let Some(p) = Self::config_path() {
            if let Ok(text) = fs::read_to_string(&p) {
                if let Ok(opts) = serde_json::from_str::<Self>(&text) {
                    loaded = Some(opts);
                }
            }
            if loaded.is_none() {
                if let Some(parent) = p.parent() {
                    let legacy = parent.join("tccedit.json");
                    if let Ok(text) = fs::read_to_string(legacy) {
                        if let Ok(opts) = serde_json::from_str::<Self>(&text) {
                            loaded = Some(opts);
                        }
                    }
                }
            }
        }
        let mut opts = loaded.unwrap_or_default();
        let trimmed = opts.discord_client_id.trim();
        if trimmed.is_empty()
            || !trimmed.chars().all(|c| c.is_ascii_digit())
            || trimmed == "1324501928374650912"
        {
            opts.discord_client_id = crate::discord_rpc::DEFAULT_DISCORD_APP_ID.to_string();
            opts.save();
        }
        opts
    }

    pub fn save(&self) {
        if let Some(p) = Self::config_path() {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(text) = serde_json::to_string_pretty(self) {
                let _ = fs::write(p, text);
            }
        }
    }

    pub fn push_recent(&mut self, path: &str) {
        self.open_recent.retain(|p| p != path);
        self.open_recent.insert(0, path.to_string());
        self.open_recent.truncate(10);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_use_system_language_and_vpk_and_file_discord_privacy() {
        let opts = AppOptions::default();
        assert_eq!(opts.language, AppLanguage::System);
        assert_eq!(opts.discord_privacy, DiscordPrivacyMode::VpkAndFile);
        assert_eq!(
            opts.discord_privacy.label(AppLanguage::Spanish),
            "Mostrar VPK + archivo"
        );
        assert_eq!(
            opts.discord_privacy.label(AppLanguage::Portuguese),
            "Mostrar VPK + arquivo"
        );
    }
}
