use crate::theme::{HL_ACCENT, HL_BAD, HL_COOL, HL_INK_2, HL_OK, LT_ACCENT, LT_COOL, LT_INK_2};
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    Pack,
    Folder,
    FolderOpen,
    Texture,
    Image,
    Video,
    Audio,
    Model,
    Material,
    Dmx,
    Map,
    Script,
    Res,
    Encrypted,
    Generic,
}

impl IconKind {
    pub fn from_extension(name_or_path: &str) -> Self {
        let lower = name_or_path.to_ascii_lowercase();
        if lower.ends_with(".vtf")
            || lower.ends_with(".xtf")
            || lower.ends_with(".tth")
            || lower.ends_with(".ttz")
            || lower.ends_with(".ppl")
        {
            Self::Texture
        } else if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".jfif")
            || lower.ends_with(".tga")
            || lower.ends_with(".bmp")
            || lower.ends_with(".gif")
            || lower.ends_with(".webp")
            || lower.ends_with(".svg")
            || lower.ends_with(".hdr")
            || lower.ends_with(".exr")
            || lower.ends_with(".ico")
            || lower.ends_with(".qoi")
            || lower.ends_with(".ppm")
            || lower.ends_with(".pgm")
            || lower.ends_with(".pnm")
            || lower.ends_with(".tif")
            || lower.ends_with(".tiff")
            || lower.ends_with(".avif")
            || lower.ends_with(".raw")
            || lower.ends_with(".dng")
            || lower.ends_with(".cr2")
            || lower.ends_with(".nef")
            || lower.ends_with(".arw")
        {
            Self::Image
        } else if lower.ends_with(".bik")
            || lower.ends_with(".bk2")
            || lower.ends_with(".webm")
            || lower.ends_with(".mp4")
            || lower.ends_with(".m4v")
            || lower.ends_with(".avi")
            || lower.ends_with(".mov")
            || lower.ends_with(".mkv")
            || lower.ends_with(".wmv")
            || lower.ends_with(".flv")
            || lower.ends_with(".ogv")
            || lower.ends_with(".mpg")
            || lower.ends_with(".mpeg")
        {
            Self::Video
        } else if lower.ends_with(".wav")
            || lower.ends_with(".mp3")
            || lower.ends_with(".ogg")
            || lower.ends_with(".flac")
        {
            Self::Audio
        } else if lower.ends_with(".mdl")
            || lower.ends_with(".vtx")
            || lower.ends_with(".vvd")
            || lower.ends_with(".phy")
            || lower.ends_with(".ani")
            || lower.ends_with(".vta")
        {
            Self::Model
        } else if lower.ends_with(".vmt") {
            Self::Material
        } else if lower.ends_with(".bsp") || lower.ends_with(".vmf") || lower.ends_with(".vmx") {
            Self::Map
        } else if lower.ends_with(".dmx")
            || lower.ends_with(".pcf")
            || lower.ends_with(".sfm")
            || lower.ends_with(".sfm_session")
            || lower.ends_with(".movieobjects")
        {
            Self::Dmx
        } else if lower.ends_with(".ctx")
            || lower.ends_with(".ekv")
            || lower.ends_with(".nuc")
            || lower.ends_with(".vfont")
        {
            Self::Encrypted
        } else if lower.ends_with(".res") {
            Self::Res
        } else if lower.ends_with(".txt")
            || lower.ends_with(".cfg")
            || lower.ends_with(".kv")
            || lower.ends_with(".kv3")
            || lower.ends_with(".vdf")
            || lower.ends_with(".qc")
            || lower.ends_with(".smd")
            || lower.ends_with(".lua")
            || lower.ends_with(".nut")
            || lower.ends_with(".gnut")
            || lower.ends_with(".json")
            || lower.ends_with(".toml")
            || lower.ends_with(".ini")
            || lower.ends_with(".md")
            || lower.ends_with(".rc")
            || lower.ends_with(".scr")
        {
            Self::Script
        } else if lower.ends_with(".vpk")
            || lower.ends_with(".zip")
            || lower.ends_with(".pak")
            || lower.ends_with(".wad")
            || lower.ends_with(".gma")
            || lower.ends_with(".pck")
            || lower.ends_with(".gcf")
        {
            Self::Pack
        } else {
            Self::Generic
        }
    }

    pub fn label_es(self) -> &'static str {
        match self {
            Self::Pack => "Paquete",
            Self::Folder | Self::FolderOpen => "Carpeta",
            Self::Texture => "Textura VTF",
            Self::Image => "Imagen",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Model => "Modelo 3D",
            Self::Material => "Material VMT",
            Self::Dmx => "DMX / Partícula",
            Self::Map => "Mapa BSP/VMF",
            Self::Script => "Texto / Script",
            Self::Res => "Interfaz VGUI .RES",
            Self::Encrypted => "Cifrado",
            Self::Generic => "Archivo",
        }
    }

    pub fn label(self, lang: crate::options::AppLanguage) -> &'static str {
        use crate::options::AppLanguage;
        match lang.resolve() {
            AppLanguage::Spanish => self.label_es(),
            AppLanguage::Portuguese => match self {
                Self::Pack => "Pacote",
                Self::Folder | Self::FolderOpen => "Pasta",
                Self::Texture => "Textura VTF",
                Self::Image => "Imagem",
                Self::Video => "Vídeo",
                Self::Audio => "Áudio",
                Self::Model => "Modelo 3D",
                Self::Material => "Material VMT",
                Self::Dmx => "DMX / Partícula",
                Self::Map => "Mapa BSP/VMF",
                Self::Script => "Texto / Script",
                Self::Res => "Interface VGUI .RES",
                Self::Encrypted => "Criptografado",
                Self::Generic => "Arquivo",
            },
            AppLanguage::French => match self {
                Self::Pack => "Archive",
                Self::Folder | Self::FolderOpen => "Dossier",
                Self::Texture => "Texture VTF",
                Self::Image => "Image",
                Self::Video => "Vidéo",
                Self::Audio => "Audio",
                Self::Model => "Modèle 3D",
                Self::Material => "Matériau VMT",
                Self::Dmx => "DMX / Particule",
                Self::Map => "Carte BSP/VMF",
                Self::Script => "Texte / Script",
                Self::Res => "Interface VGUI .RES",
                Self::Encrypted => "Chiffré",
                Self::Generic => "Fichier",
            },
            AppLanguage::German => match self {
                Self::Pack => "Archiv",
                Self::Folder | Self::FolderOpen => "Ordner",
                Self::Texture => "VTF-Textur",
                Self::Image => "Bild",
                Self::Video => "Video",
                Self::Audio => "Audio",
                Self::Model => "3D-Modell",
                Self::Material => "VMT-Material",
                Self::Dmx => "DMX / Partikel",
                Self::Map => "BSP/VMF-Karte",
                Self::Script => "Text / Skript",
                Self::Res => "VGUI .RES",
                Self::Encrypted => "Verschlüsselt",
                Self::Generic => "Datei",
            },
            AppLanguage::Russian => match self {
                Self::Pack => "Архив",
                Self::Folder | Self::FolderOpen => "Папка",
                Self::Texture => "Текстура VTF",
                Self::Image => "Изображение",
                Self::Video => "Видео",
                Self::Audio => "Аудио",
                Self::Model => "3D-модель",
                Self::Material => "Материал VMT",
                Self::Dmx => "DMX / Частицы",
                Self::Map => "Карта BSP/VMF",
                Self::Script => "Текст / Скрипт",
                Self::Res => "Интерфейс .RES",
                Self::Encrypted => "Зашифровано",
                Self::Generic => "Файл",
            },
            AppLanguage::Chinese => match self {
                Self::Pack => "资源包",
                Self::Folder | Self::FolderOpen => "文件夹",
                Self::Texture => "VTF 纹理",
                Self::Image => "图像",
                Self::Video => "视频",
                Self::Audio => "音频",
                Self::Model => "3D 模型",
                Self::Material => "VMT 材质",
                Self::Dmx => "DMX / 粒子",
                Self::Map => "BSP/VMF 地图",
                Self::Script => "文本 / 脚本",
                Self::Res => "VGUI 界面 .RES",
                Self::Encrypted => "加密文件",
                Self::Generic => "文件",
            },
            AppLanguage::Japanese => match self {
                Self::Pack => "アーカイブ",
                Self::Folder | Self::FolderOpen => "フォルダ",
                Self::Texture => "VTF テクスチャ",
                Self::Image => "画像",
                Self::Video => "動画",
                Self::Audio => "オーディオ",
                Self::Model => "3D モデル",
                Self::Material => "VMT マテリアル",
                Self::Dmx => "DMX / パーティクル",
                Self::Map => "BSP/VMF マップ",
                Self::Script => "テキスト / スクリプト",
                Self::Res => "VGUI .RES",
                Self::Encrypted => "暗号化ファイル",
                Self::Generic => "ファイル",
            },
            AppLanguage::Korean => match self {
                Self::Pack => "패키지",
                Self::Folder | Self::FolderOpen => "폴더",
                Self::Texture => "VTF 텍스처",
                Self::Image => "이미지",
                Self::Video => "비디오",
                Self::Audio => "오디오",
                Self::Model => "3D 모델",
                Self::Material => "VMT 재질",
                Self::Dmx => "DMX / 파티클",
                Self::Map => "BSP/VMF 맵",
                Self::Script => "텍스트 / 스크립트",
                Self::Res => "VGUI .RES",
                Self::Encrypted => "암호화 파일",
                Self::Generic => "파일",
            },
            _ => self.label_en(),
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Pack => "Archive",
            Self::Folder | Self::FolderOpen => "Folder",
            Self::Texture => "VTF Texture",
            Self::Image => "Image",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Model => "3D Model",
            Self::Material => "VMT Material",
            Self::Dmx => "DMX / Particle",
            Self::Map => "Map BSP/VMF",
            Self::Script => "Text / Script",
            Self::Res => "VGUI Interface .RES",
            Self::Encrypted => "Encrypted",
            Self::Generic => "File",
        }
    }

    pub fn tint_color(self, _dark: bool) -> Color32 {
        match self {
            Self::Folder | Self::FolderOpen | Self::Script | Self::Res | Self::Generic => Color32::WHITE,
            Self::Pack | Self::Texture | Self::Model | Self::Audio | Self::Video | Self::Material | Self::Dmx | Self::Map | Self::Image | Self::Encrypted => Color32::WHITE,
        }
    }

    #[allow(dead_code)]
    pub fn badge_color(self, dark: bool) -> Color32 {
        match self {
            Self::Texture => if dark { HL_OK } else { Color32::from_rgb(22, 145, 96) },
            Self::Model => if dark { HL_COOL } else { LT_COOL },
            Self::Audio => if dark { Color32::from_rgb(138, 198, 92) } else { Color32::from_rgb(65, 138, 35) },
            Self::Video => Color32::from_rgb(240, 114, 152),
            Self::Material => if dark { HL_ACCENT } else { LT_ACCENT },
            Self::Dmx => Color32::from_rgb(176, 132, 245),
            Self::Encrypted => HL_BAD,
            _ => if dark { HL_INK_2 } else { LT_INK_2 },
        }
    }
}

#[derive(Clone)]
pub struct IconAtlas {
    ctx: egui::Context,
    textures: HashMap<IconKind, TextureHandle>,
    ext_textures: HashMap<&'static str, TextureHandle>,
    shell_cache: std::cell::RefCell<HashMap<String, Option<TextureHandle>>>,
    ui_icons: HashMap<&'static str, TextureHandle>,
    folder_is_monochrome: bool,
}

/// Extensions that VPKEdit maps to the `.txt` document icon (Squirrel `.nut`/`.gnut`/`.nuc` excluded).
fn is_vpkedit_text_icon_ext(ext: &str) -> bool {
    matches!(
        ext,
        "txt"
            | "cfg"
            | "vmt"
            | "vmf"
            | "vmx"
            | "vmm"
            | "vcd"
            | "fgd"
            | "qc"
            | "qci"
            | "smd"
            | "kv"
            | "kv3"
            | "vdf"
            | "acf"
            | "bns"
            | "zpc"
            | "zpdata"
            | "edt"
            | "vbsp"
            | "rad"
            | "gi"
            | "rc"
            | "lst"
            | "scr"
            | "dlg"
            | "lip"
            | "md"
            | "ini"
            | "pop"
            | "set"
            | "vfe"
            | "tbl"
            | "log"
            | "remap"
    )
}

impl IconAtlas {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut textures = HashMap::new();
        let mut ext_textures = HashMap::new();
        let mut ui_icons = HashMap::new();

        // Preserved custom icons: VTF (.vtf/.xtf), VPK (.vpk), and Squirrel (.nut/.gnut/.nuc)
        if let Some(tex) = load_png_icon(
            ctx,
            "tcc_src_ico_vtf",
            include_bytes!("../../../assets/icons/vtf_icon.png"),
        ) {
            ext_textures.insert("vtf", tex.clone());
            ext_textures.insert("xtf", tex.clone());
            textures.insert(IconKind::Texture, tex);
        }
        if let Some(tex) = load_png_icon(
            ctx,
            "tcc_src_ico_vpk",
            include_bytes!("../../../assets/icons/vpk_steam.png"),
        ) {
            ext_textures.insert("vpk", tex.clone());
            textures.insert(IconKind::Pack, tex);
        }
        if let Some(tex) = load_ico_icon(
            ctx,
            "tcc_src_ico_nut",
            include_bytes!("../../../assets/icons/source/icon_nutfile.ico"),
        ) {
            ext_textures.insert("nut", tex.clone());
            ext_textures.insert("gnut", tex.clone());
            ext_textures.insert("nuc", tex);
        }

        // VPKEdit UI navigation/status, Ko-fi & TSedit app logo icons
        for &(name, bytes) in &[
            ("up", include_bytes!("../../../assets/icons/up.png").as_slice()),
            ("down", include_bytes!("../../../assets/icons/down.png").as_slice()),
            ("left", include_bytes!("../../../assets/icons/left.png").as_slice()),
            ("right", include_bytes!("../../../assets/icons/right.png").as_slice()),
            ("home", include_bytes!("../../../assets/icons/home.png").as_slice()),
            ("warning", include_bytes!("../../../assets/icons/warning.png").as_slice()),
            ("error", include_bytes!("../../../assets/icons/error.png").as_slice()),
            ("kofi", include_bytes!("../../../assets/icons/kofi.png").as_slice()),
            ("app_logo", include_bytes!("../../../assets/logo.png").as_slice()),
            ("vpk_merge", include_bytes!("../../../assets/icons/vpk_merge.png").as_slice()),
            ("missing_question", include_bytes!("../../../assets/icons/missing_question.png").as_slice()),
        ] {
            if let Some(tex) = load_png_icon(ctx, &format!("vpkedit_ui_{name}"), bytes) {
                ui_icons.insert(name, tex);
            }
        }

        // Photocraft + requested Iconify (mdi:brush / andrsrxn:paint) tool SVG masks
        for &(name, raw_svg) in &[
            ("pc_pipette", include_str!("../../../assets/icons/photocraft/pipette.svg")),
            ("pc_type", include_str!("../../../assets/icons/photocraft/type.svg")),
            ("pc_rect", include_str!("../../../assets/icons/photocraft/rectangle-horizontal.svg")),
            (
                "pc_brush",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" d="M20.71 4.63l-1.34-1.34c-.39-.39-1.02-.39-1.41 0L9 12.25L11.75 15l8.96-8.96c.39-.39.39-1.02 0-1.41M7 14a3 3 0 0 0-3 3c0 1.31-1.16 2-2 2c.92 1.22 2.49 2 4 2a4 4 0 0 0 4-4a3 3 0 0 0-3-3Z"/></svg>"##,
            ),
            ("pc_fg_bg", include_str!("../../../assets/icons/photocraft/fg-bg-colors.svg")),
            (
                "pc_move",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v20"/><path d="M2 12h20"/><path d="m15 5-3-3-3 3"/><path d="m9 19 3 3 3-3"/><path d="m19 9 3 3-3 3"/><path d="m5 15-3-3 3-3"/></svg>"##,
            ),
            (
                "pc_eraser",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21"/><path d="M22 21H7"/><path d="m5 11 9 9"/></svg>"##,
            ),
            (
                "pc_bucket",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" d="M16.56 8.94L7.62 0L6.21 1.41l2.38 2.38l-5.15 5.15a1.49 1.49 0 0 0 0 2.12l5.5 5.5c.29.29.68.44 1.06.44s.77-.15 1.06-.44l5.5-5.5c.59-.58.59-1.53 0-2.12M5.21 10L10 5.21L14.79 10M19 11.5s-2 2.17-2 3.5a2 2 0 0 0 4 0c0-1.33-2-3.5-2-3.5M2 20h20v4H2z"/></svg>"##,
            ),
        ] {
            let white_svg = raw_svg
                .replace("currentColor", "#FFFFFF")
                .replace("\"#000\"", "\"#FFFFFF\"")
                .replace("\"#000000\"", "\"#FFFFFF\"");
            if let Some(tex) = rasterize_svg_str(ctx, &format!("pc_tool_{name}"), &white_svg, 48) {
                ui_icons.insert(name, tex);
            }
        }

        // Vivid multi-color Iconify (icones.js.org) SVGs for Menu Bar & PayPal
        for &(name, svg) in ICONIFY_MENU_SVGS {
            if let Some(tex) = rasterize_svg_str(ctx, &format!("iconify_{name}"), svg, 48) {
                ui_icons.insert(name, tex);
            }
        }

        // VPKEdit style Windows Shell folder icons (`SHGetFileInfoW`) with fallback to folder.png
        let mut folder_is_monochrome = false;
        if let Some((w, h, rgba)) = win32_shell_icon_rgba("folder", true, false) {
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture("vpkedit_shell_folder", ci, TextureOptions::LINEAR);
            textures.insert(IconKind::Folder, tex);
        } else if let Some(tex) = load_png_icon(
            ctx,
            "tcc_icon_folder",
            include_bytes!("../../../assets/icons/folder.png"),
        ) {
            textures.insert(IconKind::Folder, tex);
            folder_is_monochrome = true;
        }
        if let Some((w, h, rgba)) = win32_shell_icon_rgba("folder", true, true) {
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture("vpkedit_shell_folder_open", ci, TextureOptions::LINEAR);
            textures.insert(IconKind::FolderOpen, tex);
        } else if let Some(t) = textures.get(&IconKind::Folder).cloned() {
            textures.insert(IconKind::FolderOpen, t);
        }

        // Notepad++ logo icon for text / script files (preserved icons: .vtf, .vpk, .nut, and distinct .res)
        if let Some(tex) = load_ico_icon(
            ctx,
            "tcc_npp_txt",
            include_bytes!("../../../assets/icons/npp.ico"),
        ) {
            textures.insert(IconKind::Script, tex.clone());
            ext_textures.insert("txt", tex);
        } else if let Some((w, h, rgba)) = win32_shell_icon_rgba(".txt", false, false) {
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture("vpkedit_shell_txt", ci, TextureOptions::LINEAR);
            textures.insert(IconKind::Script, tex);
        }
        // Fallback Generic icon
        if let Some((w, h, rgba)) = win32_shell_icon_rgba(".txt", false, false) {
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture("vpkedit_shell_generic", ci, TextureOptions::LINEAR);
            textures.insert(IconKind::Generic, tex);
        } else if let Some(tex) = load_png_icon(
            ctx,
            "tcc_icon_file",
            include_bytes!("../../../assets/icons/file.png"),
        ) {
            textures.insert(IconKind::Generic, tex);
        }
        if let Some(tex) = rasterize_svg_icon(ctx, IconKind::Res) {
            ext_textures.insert("res", tex.clone());
            textures.insert(IconKind::Res, tex);
        }

        // Source Icon Set fallback for extensions lacking a custom Windows Shell association
        let ico_entries: &[(&'static str, &[u8])] = &[
            ("ain", include_bytes!("../../../assets/icons/source/icon_ainfile.ico")),
            ("ani", include_bytes!("../../../assets/icons/source/icon_anifile.ico")),
            ("bik", include_bytes!("../../../assets/icons/source/icon_bikfile.ico")),
            ("bmz", include_bytes!("../../../assets/icons/source/icon_bmzfile.ico")),
            ("bsp", include_bytes!("../../../assets/icons/source/icon_bspfile.ico")),
            ("cache", include_bytes!("../../../assets/icons/source/icon_cachefile.ico")),
            ("ctx", include_bytes!("../../../assets/icons/source/icon_ctxfile.ico")),
            ("dem", include_bytes!("../../../assets/icons/source/icon_demfile.ico")),
            ("gcf", include_bytes!("../../../assets/icons/source/icon_gcffile.ico")),
            ("lua", include_bytes!("../../../assets/icons/source/icon_luafile.ico")),
            ("mdl", include_bytes!("../../../assets/icons/source/icon_mdlfile.ico")),
            ("nav", include_bytes!("../../../assets/icons/source/icon_navfile.ico")),
            ("pcf", include_bytes!("../../../assets/icons/source/icon_pcffile.ico")),
            ("phy", include_bytes!("../../../assets/icons/source/icon_phyfile.ico")),
            ("vtx", include_bytes!("../../../assets/icons/source/icon_vtxfile.ico")),
            ("vvd", include_bytes!("../../../assets/icons/source/icon_vvdfile.ico")),
        ];
        for &(ext, bytes) in ico_entries {
            if let Some(tex) = load_ico_icon(ctx, &format!("tcc_src_ico_{ext}"), bytes) {
                ext_textures.insert(ext, tex);
            }
        }
        // Custom Hammer++ logo for .bsp and custom PCF particle icon for .pcf
        if let Some(tex) = load_png_icon(
            ctx,
            "tsedit_custom_bsp_hammer",
            include_bytes!("../../../assets/icons/hammer_bsp.png"),
        ) {
            ext_textures.insert("bsp", tex.clone());
            textures.insert(IconKind::Map, tex);
        }
        if let Some(tex) = load_png_icon(
            ctx,
            "tsedit_custom_pcf_particle",
            include_bytes!("../../../assets/icons/pcf_particle.png"),
        ) {
            ext_textures.insert("pcf", tex.clone());
            textures.insert(IconKind::Dmx, tex);
        }
        if let Some(tex) = load_png_icon(
            ctx,
            "tsedit_custom_mdl_icon",
            include_bytes!("../../../assets/icons/mdl_tool.png"),
        ) {
            ext_textures.insert("mdl", tex.clone());
            textures.insert(IconKind::Model, tex);
        }
        if let Some(t) = ext_textures.get("ctx").cloned() {
            ext_textures.insert("ekv", t);
        }

        if let Some(t) = ext_textures.get("mdl").cloned() {
            textures.insert(IconKind::Model, t);
        }
        if let Some(t) = ext_textures.get("bsp").cloned() {
            textures.insert(IconKind::Map, t);
        }
        if let Some(t) = ext_textures.get("pcf").cloned() {
            textures.insert(IconKind::Dmx, t);
        }
        if let Some(t) = ext_textures.get("ctx").cloned() {
            textures.insert(IconKind::Encrypted, t);
        }

        // Vector icons fallback for categories without OS shell/ico coverage
        for kind in [
            IconKind::Pack,
            IconKind::Texture,
            IconKind::Image,
            IconKind::Video,
            IconKind::Audio,
            IconKind::Model,
            IconKind::Material,
            IconKind::Dmx,
            IconKind::Map,
            IconKind::Res,
            IconKind::Encrypted,
        ] {
            if !textures.contains_key(&kind) {
                if let Some(tex) = rasterize_svg_icon(ctx, kind) {
                    textures.insert(kind, tex);
                }
            }
        }

        Self {
            ctx: ctx.clone(),
            textures,
            ext_textures,
            shell_cache: std::cell::RefCell::new(HashMap::new()),
            ui_icons,
            folder_is_monochrome,
        }
    }

    pub fn ui_icon(&self, name: &str) -> Option<&TextureHandle> {
        self.ui_icons.get(name)
    }

    pub fn paint_ui_icon(
        &self,
        painter: &egui::Painter,
        name: &str,
        rect: egui::Rect,
        tint: Color32,
        dark: bool,
    ) {
        if let Some(tex) = self.ui_icons.get(name) {
            paint_shadowed_tex(painter, tex.id(), rect, tint, dark);
        }
    }

    pub fn get(&self, kind: IconKind) -> Option<&TextureHandle> {
        self.textures.get(&kind)
    }

    pub fn paint(&self, painter: &egui::Painter, kind: IconKind, rect: egui::Rect, dark: bool) {
        if let Some(tex) = self.get(kind) {
            let tint = if self.folder_is_monochrome && matches!(kind, IconKind::Folder | IconKind::FolderOpen) {
                if dark { HL_ACCENT } else { LT_ACCENT }
            } else {
                kind.tint_color(dark)
            };
            paint_shadowed_tex(painter, tex.id(), rect, tint, dark);
        }
    }

    pub fn paint_entry(
        &self,
        painter: &egui::Painter,
        name_or_path: &str,
        kind: IconKind,
        rect: egui::Rect,
        dark: bool,
    ) {
        if !matches!(kind, IconKind::Folder | IconKind::FolderOpen) {
            let lower = name_or_path.to_ascii_lowercase();
            if let Some((_, raw_ext)) = lower.rsplit_once('.') {
                // Keep exact custom icons for VTF, VPK, Squirrel (.nut/.gnut/.nuc), Hammer++ BSP, PCF particles, and MDL models
                if matches!(raw_ext, "vtf" | "xtf" | "vpk" | "nut" | "gnut" | "nuc" | "bsp" | "pcf" | "mdl") {
                    if let Some(tex) = self.ext_textures.get(raw_ext) {
                        paint_shadowed_tex(painter, tex.id(), rect, Color32::WHITE, dark);
                        return;
                    }
                }

                // Dedicated distinct icon for .res VGUI / UI resource files
                if raw_ext == "res" {
                    self.paint(painter, IconKind::Res, rect, dark);
                    return;
                }

                // Text / code / script formats get the Notepad++ logo icon
                if is_vpkedit_text_icon_ext(raw_ext) {
                    if let Some(tex) = self.textures.get(&IconKind::Script) {
                        paint_shadowed_tex(painter, tex.id(), rect, Color32::WHITE, dark);
                        return;
                    }
                }

                // Resolve Windows Shell / fallback icon for all other extensions
                if let Some(tex) = self.get_or_load_shell_ext_icon(raw_ext) {
                    paint_shadowed_tex(painter, tex.id(), rect, Color32::WHITE, dark);
                    return;
                }

                if let Some(tex) = self.ext_textures.get(raw_ext) {
                    paint_shadowed_tex(painter, tex.id(), rect, Color32::WHITE, dark);
                    return;
                }
            }
        }
        self.paint(painter, kind, rect, dark);
    }

    fn get_or_load_shell_ext_icon(&self, ext: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.shell_cache.borrow().get(ext) {
            return cached.clone();
        }
        let dot_ext = format!(".{ext}");
        let loaded = win32_shell_icon_rgba(&dot_ext, false, false).map(|(w, h, rgba)| {
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            self.ctx
                .load_texture(format!("vpkedit_shell_ext_{ext}"), ci, TextureOptions::LINEAR)
        });
        self.shell_cache.borrow_mut().insert(ext.to_string(), loaded.clone());
        loaded
    }
}

#[cfg(windows)]
fn win32_shell_icon_rgba(name_or_ext: &str, is_dir: bool, open_folder: bool) -> Option<(u32, u32, Vec<u8>)> {
    use std::ffi::c_void;
    use std::mem::size_of;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct SHFILEINFOW {
        hIcon: *mut c_void,
        iIcon: i32,
        dwAttributes: u32,
        szDisplayName: [u16; 260],
        szTypeName: [u16; 80],
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ICONINFO {
        fIcon: i32,
        xHotspot: u32,
        yHotspot: u32,
        hbmMask: *mut c_void,
        hbmColor: *mut c_void,
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct BITMAP {
        bmType: i32,
        bmWidth: i32,
        bmHeight: i32,
        bmWidthBytes: i32,
        bmPlanes: u16,
        bmBitsPixel: u16,
        bmBits: *mut c_void,
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct BITMAPINFOHEADER {
        biSize: u32,
        biWidth: i32,
        biHeight: i32,
        biPlanes: u16,
        biBitCount: u16,
        biCompression: u32,
        biSizeImage: u32,
        biXPelsPerMeter: i32,
        biYPelsPerMeter: i32,
        biClrUsed: u32,
        biClrImportant: u32,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFileInfoW(
            pszPath: *const u16,
            dwFileAttributes: u32,
            psfi: *mut SHFILEINFOW,
            cbFileInfo: u32,
            uFlags: u32,
        ) -> usize;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn DestroyIcon(hIcon: *mut c_void) -> i32;
        fn GetIconInfo(hIcon: *mut c_void, piconinfo: *mut ICONINFO) -> i32;
        fn GetDC(hWnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hWnd: *mut c_void, hDC: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(h: *mut c_void, c: i32, pv: *mut c_void) -> i32;
        fn GetDIBits(
            hdc: *mut c_void,
            hbm: *mut c_void,
            start: u32,
            cLines: u32,
            lpvBits: *mut c_void,
            lpbmi: *mut BITMAPINFOHEADER,
            usage: u32,
        ) -> i32;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    const SHGFI_ICON: u32 = 0x0000_0100;
    const SHGFI_LARGEICON: u32 = 0x0000_0000;
    const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
    const SHGFI_OPENICON: u32 = 0x0000_0002;

    let mut wide: Vec<u16> = name_or_ext.encode_utf16().collect();
    wide.push(0);
    let attrs = if is_dir {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_NORMAL
    };
    let mut flags = SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES;
    if is_dir && open_folder {
        flags |= SHGFI_OPENICON;
    }

    unsafe {
        let mut shfi = std::mem::zeroed::<SHFILEINFOW>();
        let ok = SHGetFileInfoW(wide.as_ptr(), attrs, &mut shfi, size_of::<SHFILEINFOW>() as u32, flags);
        if ok == 0 || shfi.hIcon.is_null() {
            return None;
        }
        let hicon = shfi.hIcon;

        let mut icon_info = std::mem::zeroed::<ICONINFO>();
        if GetIconInfo(hicon, &mut icon_info) == 0 {
            DestroyIcon(hicon);
            return None;
        }

        let mut out: Option<(u32, u32, Vec<u8>)> = None;
        if !icon_info.hbmColor.is_null() {
            let mut bmp = std::mem::zeroed::<BITMAP>();
            if GetObjectW(icon_info.hbmColor, size_of::<BITMAP>() as i32, (&mut bmp as *mut BITMAP).cast()) > 0 {
                let w = bmp.bmWidth.max(1) as usize;
                let h = bmp.bmHeight.unsigned_abs().max(1) as usize;
                let mut bmi = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: 0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                };
                let mut bgra = vec![0u8; w * h * 4];
                let hdc = GetDC(std::ptr::null_mut());
                if !hdc.is_null() {
                    let rows = GetDIBits(
                        hdc,
                        icon_info.hbmColor,
                        0,
                        h as u32,
                        bgra.as_mut_ptr().cast(),
                        &mut bmi,
                        0,
                    );
                    if rows > 0 {
                        let has_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
                        if !has_alpha && !icon_info.hbmMask.is_null() {
                            let mut mask_buf = vec![0u8; w * h * 4];
                            GetDIBits(
                                hdc,
                                icon_info.hbmMask,
                                0,
                                h as u32,
                                mask_buf.as_mut_ptr().cast(),
                                &mut bmi,
                                0,
                            );
                            for (px, mp) in bgra.chunks_exact_mut(4).zip(mask_buf.chunks_exact(4)) {
                                px[3] = if mp[0] == 0 && mp[1] == 0 && mp[2] == 0 { 255 } else { 0 };
                            }
                        }
                        for px in bgra.chunks_exact_mut(4) {
                            px.swap(0, 2);
                        }
                        out = Some((w as u32, h as u32, bgra));
                    }
                    ReleaseDC(std::ptr::null_mut(), hdc);
                }
            }
        }

        if !icon_info.hbmMask.is_null() {
            DeleteObject(icon_info.hbmMask);
        }
        if !icon_info.hbmColor.is_null() {
            DeleteObject(icon_info.hbmColor);
        }
        DestroyIcon(hicon);
        out
    }
}

#[cfg(not(windows))]
fn win32_shell_icon_rgba(_name_or_ext: &str, _is_dir: bool, _open_folder: bool) -> Option<(u32, u32, Vec<u8>)> {
    None
}

fn load_ico_icon(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico).ok()?;
    let resized = img
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let ci = ColorImage::from_rgba_unmultiplied([64, 64], resized.as_raw());
    Some(ctx.load_texture(name, ci, TextureOptions::LINEAR))
}

fn load_png_icon(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img.resize_exact(128, 128, image::imageops::FilterType::Lanczos3).to_rgba8();
    let ci = ColorImage::from_rgba_unmultiplied([128, 128], resized.as_raw());
    let opts = TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..Default::default()
    };
    Some(ctx.load_texture(name, ci, opts))
}

fn rasterize_svg_str(ctx: &egui::Context, cache_name: &str, svg: &str, size: u32) -> Option<TextureHandle> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg.as_bytes(), &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let scale_x = size as f32 / tree.size().width().max(1.0);
    let scale_y = size as f32 / tree.size().height().max(1.0);
    let xf = resvg::tiny_skia::Transform::from_scale(scale_x, scale_y);
    resvg::render(&tree, xf, &mut pixmap.as_mut());
    let rgba = pixmap.take();
    let ci = ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba);
    Some(ctx.load_texture(cache_name, ci, TextureOptions::LINEAR))
}

fn rasterize_svg_icon(ctx: &egui::Context, kind: IconKind) -> Option<TextureHandle> {
    rasterize_svg_str(ctx, &format!("tcc_icon_{kind:?}"), svg_for_kind(kind), 64)
}

const ICONIFY_MENU_SVGS: &[(&str, &str)] = &[
    ("ico_new", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#E2E8F0" d="M14 2H6a1.5 1.5 0 0 0-1.5 1.5v17A1.5 1.5 0 0 0 6 22h12a1.5 1.5 0 0 0 1.5-1.5V7.5z"/><path fill="#94A3B8" d="M14 2v5.5h5.5z"/><circle cx="17.5" cy="17.5" r="4.8" fill="#10B981" stroke="#FFFFFF" stroke-width="1.1"/><path fill="#FFFFFF" d="M17.5 15v5M15 17.5h5" stroke="#FFFFFF" stroke-width="1.7" stroke-linecap="round"/></svg>"##),
    ("ico_pack", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><polygon points="12,2.5 21,7 12,11.5 3,7" fill="#60A5FA"/><polygon points="3,7 12,11.5 12,21.5 3,17" fill="#2563EB"/><polygon points="21,7 21,17 12,21.5 12,11.5" fill="#1D4ED8"/><polyline points="12,2.5 21,7 21,17 12,21.5 3,17 3,7 12,2.5" fill="none" stroke="#E0F2FE" stroke-width="1.1"/><line x1="7.5" y1="4.8" x2="16.5" y2="9.3" stroke="#FBBF24" stroke-width="2.1" stroke-linecap="round"/></svg>"##),
    ("ico_pack_folder", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#D89E28" d="M3 5.5A1.5 1.5 0 0 1 4.5 4h5l2 2H19.5A1.5 1.5 0 0 1 21 7.5V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18z"/><path fill="#F7D05A" d="M3 8h18v10.2a1.3 1.3 0 0 1-1.3 1.3H4.3A1.3 1.3 0 0 1 3 18.2z"/><polygon points="17.5,11 22,13.5 17.5,16 13,13.5" fill="#34D399"/><polygon points="13,13.5 17.5,16 17.5,21.2 13,18.7" fill="#059669"/><polygon points="22,13.5 22,18.7 17.5,21.2 17.5,16" fill="#047857"/></svg>"##),
    ("ico_open", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#D89E28" d="M3 5.5A1.5 1.5 0 0 1 4.5 4h5l2 2H19.5A1.5 1.5 0 0 1 21 7.5V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18z"/><path fill="#F7D05A" d="M3 8h18v10.2a1.3 1.3 0 0 1-1.3 1.3H4.3A1.3 1.3 0 0 1 3 18.2z"/><rect x="3" y="8" width="18" height="1.2" fill="#FFF0A8"/></svg>"##),
    ("ico_folder", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#D89E28" d="M3 5.5A1.5 1.5 0 0 1 4.5 4h5l2 2H19.5A1.5 1.5 0 0 1 21 7.5V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18z"/><path fill="#F7D05A" d="M3 8h18v10.2a1.3 1.3 0 0 1-1.3 1.3H4.3A1.3 1.3 0 0 1 3 18.2z"/><rect x="3" y="8" width="18" height="1.2" fill="#FFF0A8"/></svg>"##),
    ("ico_steam", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#D89E28" d="M3 5.5A1.5 1.5 0 0 1 4.5 4h5l2 2H19.5A1.5 1.5 0 0 1 21 7.5V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18z"/><path fill="#F7D05A" d="M3 8h18v10.2a1.3 1.3 0 0 1-1.3 1.3H4.3A1.3 1.3 0 0 1 3 18.2z"/><rect x="2" y="12.5" width="9.5" height="9.5" rx="1.2" fill="#FFFFFF" stroke="#6B7280" stroke-width="0.9"/><path fill="#1E88E5" d="M4.2 19.6l3.3-3.3l-1.4-1.4H10v3.9l-1.4-1.4l-3.3 3.3z"/></svg>"##),
    ("ico_recent", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#D89E28" d="M3 5.5A1.5 1.5 0 0 1 4.5 4h5l2 2H19.5A1.5 1.5 0 0 1 21 7.5V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18z"/><path fill="#F7D05A" d="M3 8h18v10.2a1.3 1.3 0 0 1-1.3 1.3H4.3A1.3 1.3 0 0 1 3 18.2z"/><rect x="2" y="12.5" width="9.5" height="9.5" rx="1.2" fill="#FFFFFF" stroke="#6B7280" stroke-width="0.9"/><path fill="#1E88E5" d="M4.2 19.6l3.3-3.3l-1.4-1.4H10v3.9l-1.4-1.4l-3.3 3.3z"/></svg>"##),
    ("ico_save", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#2563EB" d="M17.5 3H4.5A1.5 1.5 0 0 0 3 4.5v15A1.5 1.5 0 0 0 4.5 21h15a1.5 1.5 0 0 0 1.5-1.5V6.5z"/><rect x="7" y="3" width="9" height="6" fill="#DBEAFE"/><rect x="12" y="4" width="2.5" height="4" fill="#1E3A8A"/><rect x="6" y="12.5" width="12" height="7" rx="0.8" fill="#FFFFFF"/><line x1="8" y1="15.2" x2="16" y2="15.2" stroke="#3B82F6" stroke-width="1.2"/><line x1="8" y1="17.5" x2="16" y2="17.5" stroke="#60A5FA" stroke-width="1.2"/></svg>"##),
    ("ico_save_as", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#0284C7" d="M17.5 3H4.5A1.5 1.5 0 0 0 3 4.5v15A1.5 1.5 0 0 0 4.5 21h15a1.5 1.5 0 0 0 1.5-1.5V6.5z"/><rect x="7" y="3" width="9" height="6" fill="#E0F2FE"/><rect x="12" y="4" width="2.5" height="4" fill="#0C4A6E"/><rect x="6" y="12.5" width="12" height="7" rx="0.8" fill="#FFFFFF"/><line x1="8" y1="15.2" x2="14" y2="15.2" stroke="#0EA5E9" stroke-width="1.2"/><circle cx="18.2" cy="18.2" r="4.2" fill="#F59E0B" stroke="#FFFFFF" stroke-width="1"/><path fill="#FFFFFF" d="M18.2 16v4.4M16 18.2h4.4" stroke="#FFFFFF" stroke-width="1.3" stroke-linecap="round"/></svg>"##),
    ("ico_close", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#EF4444" d="M17.65 6.35A7.95 7.95 0 0 0 12 4V1L7 6l5 5V7a5 5 0 1 1-4.9 6h-2.02A7 7 0 1 0 17.65 6.35"/></svg>"##),
    ("ico_trash", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="none" stroke="#EF4444" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" d="M9 5.5V4.2A1.7 1.7 0 0 1 10.7 2.5h2.6A1.7 1.7 0 0 1 15 4.2v1.3M4.5 5.8h15M6.4 8.4l.9 10.4A2 2 0 0 0 9.3 20.6h5.4a2 2 0 0 0 2-1.8l.9-10.4M10.4 10.8v5.4M13.6 10.8v5.4"/></svg>"##),
    ("ico_exit", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="none" stroke="#C62828" stroke-width="3.2" stroke-linecap="round" d="M6.5 6.5l11 11M17.5 6.5l-11 11"/></svg>"##),
    ("ico_undo", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#3898EC" d="M10.5 5.5L4 11l6.5 5.5v-3.5c4.2 0 7.2 1.4 9 5-.8-5.5-4-9-9-9z"/></svg>"##),
    ("ico_copy", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="8" y="6.5" width="11" height="14" rx="1.4" fill="#F1F5F9" stroke="#64748B" stroke-width="1.2"/><rect x="4.5" y="3" width="11" height="14" rx="1.4" fill="#FFFFFF" stroke="#64748B" stroke-width="1.2"/><line x1="7" y1="7" x2="13" y2="7" stroke="#94A3B8" stroke-width="1.2"/><line x1="7" y1="10" x2="13" y2="10" stroke="#94A3B8" stroke-width="1.2"/></svg>"##),
    ("ico_paste", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="4.5" width="14" height="16.5" rx="1.8" fill="#C9965B" stroke="#7A562C" stroke-width="1.1"/><rect x="8.5" y="2.2" width="7" height="3.8" rx="1" fill="#8C96A4"/><rect x="7.8" y="8" width="8.4" height="10" rx="0.8" fill="#FFFFFF"/></svg>"##),
    // VPKEdit QStyle::SP_DialogSaveButton for Extract All
    ("ico_extract", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#5C85B8" d="M17.5 3H4.5A1.5 1.5 0 0 0 3 4.5v15A1.5 1.5 0 0 0 4.5 21h15a1.5 1.5 0 0 0 1.5-1.5V6.5z"/><rect x="7" y="3" width="9" height="6" fill="#D5DEE8"/><rect x="12" y="4" width="2.5" height="4" fill="#3B567A"/><rect x="6" y="12.5" width="12" height="7" rx="0.8" fill="#F8FAFC"/><line x1="8" y1="15.2" x2="16" y2="15.2" stroke="#94A3B8" stroke-width="1"/><line x1="8" y1="17.5" x2="16" y2="17.5" stroke="#94A3B8" stroke-width="1"/></svg>"##),
    // VPKEdit QStyle::SP_FileLinkIcon for Add Files...
    ("ico_import", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#F4F5F7" d="M14.5 2H6a1.5 1.5 0 0 0-1.5 1.5v17A1.5 1.5 0 0 0 6 22h12a1.5 1.5 0 0 0 1.5-1.5V7z"/><path fill="#C7CCD4" d="M14.5 2v5h5z"/><path fill="none" stroke="#858E9B" stroke-width="1.1" d="M14.5 2H6a1.5 1.5 0 0 0-1.5 1.5v17A1.5 1.5 0 0 0 6 22h12a1.5 1.5 0 0 0 1.5-1.5V7z"/><rect x="2" y="12.5" width="9.5" height="9.5" rx="1.2" fill="#FFFFFF" stroke="#6B7280" stroke-width="0.9"/><path fill="#1E88E5" d="M4.2 19.6l3.3-3.3l-1.4-1.4H10v3.9l-1.4-1.4l-3.3 3.3z"/></svg>"##),
    // VPKEdit QStyle::SP_BrowserReload for Mark Modified
    ("ico_star", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#3898EC" d="M17.65 6.35A7.95 7.95 0 0 0 12 4V1L7 6l5 5V7a5 5 0 1 1-4.9 6h-2.02A7 7 0 1 0 17.65 6.35"/></svg>"##),
    // VPKEdit QStyle::SP_FileDialogContentsView for Properties / Checksums / Signature
    ("ico_settings", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="1.6" fill="#F8FAFC" stroke="#788496" stroke-width="1.2"/><rect x="4" y="5" width="16" height="3.2" fill="#4A89DC"/><rect x="5.5" y="10.2" width="3" height="2.6" rx="0.4" fill="#60A5FA"/><line x1="10" y1="11.5" x2="18" y2="11.5" stroke="#64748B" stroke-width="1.4"/><rect x="5.5" y="14.6" width="3" height="2.6" rx="0.4" fill="#60A5FA"/><line x1="10" y1="15.9" x2="18" y2="15.9" stroke="#64748B" stroke-width="1.4"/></svg>"##),
    // VPKEdit QStyle::SP_DialogHelpButton for Language...
    ("ico_language", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="#1E88E5"/><path fill="none" stroke="#FFFFFF" stroke-width="2.1" stroke-linecap="round" d="M9.4 9.2a2.7 2.7 0 0 1 5.2.9c0 1.8-2.6 2.1-2.6 3.7"/><circle cx="12" cy="17.1" r="1.25" fill="#FFFFFF"/></svg>"##),
    // VPKEdit QStyle::SP_DesktopIcon for Theme...
    ("ico_theme", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2.5" y="3.5" width="19" height="13.5" rx="1.6" fill="#3B82F6" stroke="#475569" stroke-width="1.4"/><path fill="#93C5FD" d="M3.8 11.5L9.5 7l5.5 4.2l5-2.8V15.5H3.8z"/><rect x="10" y="17" width="4" height="2.5" fill="#64748B"/><rect x="6.5" y="19.3" width="11" height="1.8" rx="0.9" fill="#94A3B8"/></svg>"##),
    // VPKEdit QStyle::SP_FileDialogDetailedView for Entry Tree...
    ("ico_entry_tree", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="1.6" fill="#F8FAFC" stroke="#788496" stroke-width="1.2"/><rect x="4" y="5" width="16" height="3" fill="#CBD5E1"/><line x1="5.5" y1="10.8" x2="18.5" y2="10.8" stroke="#64748B" stroke-width="1.5"/><line x1="5.5" y1="14" x2="18.5" y2="14" stroke="#64748B" stroke-width="1.5"/><line x1="5.5" y1="17.2" x2="14.5" y2="17.2" stroke="#64748B" stroke-width="1.5"/></svg>"##),
    ("ico_fullscreen", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3" fill="#1E88E5"/><path fill="none" stroke="#FFF" stroke-width="2" stroke-linecap="round" d="M8 6H6v2M16 6h2v2M8 18H6v-2M16 18h2v-2"/></svg>"##),
    // VPKEdit QStyle::SP_FileDialogContentsView / SP_FileIcon for Tools menu
    ("ico_verify", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="1.6" fill="#F8FAFC" stroke="#788496" stroke-width="1.2"/><rect x="4" y="5" width="16" height="3" fill="#4A89DC"/><rect x="5.5" y="10.2" width="3" height="2.6" rx="0.4" fill="#43A047"/><line x1="10" y1="11.5" x2="18" y2="11.5" stroke="#64748B" stroke-width="1.4"/><rect x="5.5" y="14.6" width="3" height="2.6" rx="0.4" fill="#43A047"/><line x1="10" y1="15.9" x2="18" y2="15.9" stroke="#64748B" stroke-width="1.4"/></svg>"##),
    ("ico_key", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#F4F5F7" d="M14 2H6a1.5 1.5 0 0 0-1.5 1.5v17A1.5 1.5 0 0 0 6 22h12a1.5 1.5 0 0 0 1.5-1.5V7.5z"/><path fill="#C7CCD4" d="M14 2v5.5h5.5z"/><path fill="none" stroke="#858E9B" stroke-width="1" d="M14 2H6a1.5 1.5 0 0 0-1.5 1.5v17A1.5 1.5 0 0 0 6 22h12a1.5 1.5 0 0 0 1.5-1.5V7.5z"/><line x1="7.5" y1="11.5" x2="16" y2="11.5" stroke="#94A3B8" stroke-width="1.3"/><line x1="7.5" y1="14.5" x2="14" y2="14.5" stroke="#94A3B8" stroke-width="1.3"/></svg>"##),
    ("ico_about", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="#1E88E5"/><path fill="none" stroke="#FFFFFF" stroke-width="2.1" stroke-linecap="round" d="M9.4 9.2a2.7 2.7 0 0 1 5.2.9c0 1.8-2.6 2.1-2.6 3.7"/><circle cx="12" cy="17.1" r="1.25" fill="#FFFFFF"/></svg>"##),
    ("ico_controls", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="1.6" fill="#F8FAFC" stroke="#788496" stroke-width="1.2"/><line x1="6" y1="9" x2="18" y2="9" stroke="#64748B" stroke-width="1.6"/><line x1="6" y1="12.5" x2="18" y2="12.5" stroke="#64748B" stroke-width="1.6"/><line x1="6" y1="16" x2="15" y2="16" stroke="#64748B" stroke-width="1.6"/></svg>"##),
    ("discord", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#5865F2" d="M19.73 4.87a18.2 18.2 0 0 0-4.6-1.44c-.21.4-.4.8-.58 1.21a16.8 16.8 0 0 0-5.1 0c-.18-.41-.37-.81-.58-1.21a18.2 18.2 0 0 0-4.6 1.44C1.5 9.13.71 13.3 1.07 17.42c1.85 1.38 3.64 2.22 5.4 2.77c.44-.6.83-1.23 1.16-1.9a11.7 11.7 0 0 1-1.83-.89c.15-.11.3-.23.45-.35c3.52 1.65 7.34 1.65 10.82 0c.15.12.3.24.45.35c-.58.35-1.2.65-1.83.89c.33.67.72 1.3 1.16 1.9c1.76-.55 3.55-1.39 5.4-2.77c.42-4.78-.72-8.9-2.52-12.55M8.52 14.89c-1.08 0-1.97-.99-1.97-2.21c0-1.22.87-2.22 1.97-2.22c1.1 0 1.99 1 1.97 2.22c0 1.22-.87 2.21-1.97 2.21m6.96 0c-1.08 0-1.97-.99-1.97-2.21c0-1.22.87-2.22 1.97-2.22c1.1 0 1.99 1 1.97 2.22c0 1.22-.87 2.21-1.97 2.21"/></svg>"##),
    ("ico_paypal", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#003087" d="M7.076 21.337H2.47a.64.64 0 0 1-.633-.74L4.944.901C5.026.382 5.474 0 5.998 0h7.46c2.57 0 4.578.543 5.69 1.81c1.01 1.15 1.304 2.42 1.012 4.287c-.023.143-.047.288-.077.437c-.983 5.05-4.349 6.797-8.647 6.797h-2.19c-.524 0-.968.382-1.05.9l-1.12 7.106z"/><path fill="#0079C1" d="M21.055 7.456c-.18.983-.482 1.842-.918 2.582c-1.45 2.45-4.104 3.412-7.552 3.412h-1.88a.92.92 0 0 0-.908.777l-1.09 6.912a.56.56 0 0 1-.553.473H4.632a.49.49 0 0 1-.484-.567l2.228-14.12a.92.92 0 0 1 .908-.777h5.358c2.695 0 4.782.435 6.08 1.56c.96.834 1.622 2.025 1.333 3.748z"/><path fill="#001C64" d="M18.967 6.66c-1.298-.885-3.218-1.21-5.647-1.21H8.79a.92.92 0 0 0-.908.777L6.57 14.53l.79-5.008a.92.92 0 0 1 .908-.777h2.19c4.298 0 7.664-1.747 8.647-6.797c.018-.09.032-.18.046-.27a4.6 4.6 0 0 0-.184 4.982z"/></svg>"##),
];

fn svg_for_kind(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Pack => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#1C1E23" stroke="#E59A38" stroke-width="2.5"/>
  <rect x="13" y="13" width="38" height="38" rx="4" fill="none" stroke="#8C6226" stroke-width="1.5"/>
  <path d="M23 19h8l10 26h-6l-4.2-11.5L23.5 45h-6l9.4-15.5L24.5 23H21z" fill="#E59A38"/>
</svg>"##
        }
        IconKind::Texture => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#172026" stroke="#4CC38A" stroke-width="2.2"/>
  <rect x="12" y="12" width="10" height="10" fill="#2A3944"/>
  <rect x="22" y="12" width="10" height="10" fill="#1B252C"/>
  <rect x="32" y="12" width="10" height="10" fill="#2A3944"/>
  <rect x="42" y="12" width="10" height="10" fill="#1B252C"/>
  <rect x="12" y="22" width="10" height="10" fill="#1B252C"/>
  <rect x="22" y="22" width="10" height="10" fill="#2A3944"/>
  <rect x="32" y="22" width="10" height="10" fill="#1B252C"/>
  <rect x="42" y="22" width="10" height="10" fill="#2A3944"/>
  <path d="M12 41 L26 25 L37 36 L44 29 L52 41 Z" fill="#4CC38A"/>
  <rect x="12" y="44" width="40" height="8" rx="2" fill="#0F1418"/>
  <rect x="16" y="46.5" width="32" height="3" rx="1" fill="#4CC38A"/>
</svg>"##
        }
        IconKind::Image => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#1C212B" stroke="#6FB3EB" stroke-width="2.2"/>
  <circle cx="43" cy="21" r="5" fill="#E59A38"/>
  <path d="M12 47 L26 27 L36 39 L43 31 L52 47 Z" fill="#6FB3EB"/>
</svg>"##
        }
        IconKind::Video => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="10" width="52" height="44" rx="8" fill="#231926" stroke="#F07298" stroke-width="2.2"/>
  <rect x="11" y="15" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <rect x="11" y="29" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <rect x="11" y="43" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <rect x="48" y="15" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <rect x="48" y="29" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <rect x="48" y="43" width="5" height="6" rx="1" fill="#F07298" fill-opacity="0.7"/>
  <polygon points="27,22 44,32 27,42" fill="#FFFFFF"/>
</svg>"##
        }
        IconKind::Audio => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#18221D" stroke="#6BC46D" stroke-width="2.2"/>
  <rect x="16" y="28" width="4" height="10" rx="1.5" fill="#6BC46D"/>
  <rect x="23" y="21" width="4" height="24" rx="1.5" fill="#6BC46D"/>
  <rect x="30" y="15" width="4" height="36" rx="1.5" fill="#6BC46D"/>
  <rect x="37" y="23" width="4" height="20" rx="1.5" fill="#6BC46D"/>
  <rect x="44" y="29" width="4" height="8" rx="1.5" fill="#6BC46D"/>
</svg>"##
        }
        IconKind::Model => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#19232E" stroke="#6FB3EB" stroke-width="2.2"/>
  <polygon points="32,12 50,22 32,32 14,22" fill="#8CCCF7"/>
  <polygon points="14,22 32,32 32,52 14,42" fill="#4B8FC7"/>
  <polygon points="50,22 50,42 32,52 32,32" fill="#2F6291"/>
  <polyline points="32,12 50,22 50,42 32,52 14,42 14,22 32,12" fill="none" stroke="#E0F2FE" stroke-width="1.4"/>
  <polyline points="14,22 32,32 50,22" fill="none" stroke="#E0F2FE" stroke-width="1.2"/>
  <line x1="32" y1="32" x2="32" y2="52" stroke="#E0F2FE" stroke-width="1.2"/>
</svg>"##
        }
        IconKind::Material => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <radialGradient id="sph" cx="35%" cy="30%" r="65%">
      <stop offset="0%" stop-color="#FFE6B8"/>
      <stop offset="50%" stop-color="#E59A38"/>
      <stop offset="100%" stop-color="#78420C"/>
    </radialGradient>
  </defs>
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#211D18" stroke="#E59A38" stroke-width="2.2"/>
  <circle cx="32" cy="31" r="16" fill="url(#sph)"/>
  <ellipse cx="26" cy="24" rx="5" ry="3" fill="#FFFFFF" fill-opacity="0.4" transform="rotate(-25 26 24)"/>
</svg>"##
        }
        IconKind::Dmx => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#211C2B" stroke="#B084F5" stroke-width="2.2"/>
  <line x1="20" y1="22" x2="44" y2="22" stroke="#9B6EF3" stroke-width="2.5"/>
  <line x1="20" y1="22" x2="32" y2="43" stroke="#9B6EF3" stroke-width="2.5"/>
  <line x1="44" y1="22" x2="32" y2="43" stroke="#C4A6FB" stroke-width="2.5"/>
  <circle cx="20" cy="22" r="5" fill="#D2BCFD"/>
  <circle cx="44" cy="22" r="5" fill="#B084F5"/>
  <circle cx="32" cy="43" r="5.5" fill="#E59A38"/>
</svg>"##
        }
        IconKind::Map => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#182028" stroke="#E59A38" stroke-width="2.2"/>
  <rect x="14" y="16" width="36" height="32" rx="2" fill="#11161C" stroke="#475569" stroke-width="1.4"/>
  <line x1="14" y1="27" x2="50" y2="27" stroke="#334155" stroke-width="1.2"/>
  <line x1="14" y1="37" x2="50" y2="37" stroke="#334155" stroke-width="1.2"/>
  <line x1="26" y1="16" x2="26" y2="48" stroke="#334155" stroke-width="1.2"/>
  <line x1="38" y1="16" x2="38" y2="48" stroke="#334155" stroke-width="1.2"/>
  <rect x="20" y="21" width="14" height="10" fill="#E59A38" fill-opacity="0.8"/>
  <rect x="30" y="31" width="12" height="11" fill="#6FB3EB" fill-opacity="0.8"/>
</svg>"##
        }
        IconKind::Encrypted => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="6" width="52" height="52" rx="8" fill="#2A191B" stroke="#E56555" stroke-width="2.2"/>
  <path d="M22 28v-5c0-5.5 4.5-10 10-10s10 4.5 10 10v5" fill="none" stroke="#F8B4AC" stroke-width="3.2" stroke-linecap="round"/>
  <rect x="17" y="28" width="30" height="22" rx="4" fill="#E56555"/>
  <circle cx="32" cy="37" r="3" fill="#2A191B"/>
  <rect x="30.5" y="38" width="3" height="6" rx="1" fill="#2A191B"/>
</svg>"##
        }
        IconKind::Res => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect x="6" y="8" width="52" height="48" rx="7" fill="#181F29" stroke="#70B8F2" stroke-width="2.4"/>
  <rect x="11" y="13" width="42" height="8" rx="2" fill="#25364A"/>
  <circle cx="16" cy="17" r="2" fill="#EBA03E"/>
  <circle cx="22" cy="17" r="2" fill="#4CC68E"/>
  <rect x="11" y="25" width="17" height="25" rx="3" fill="#222C3A" stroke="#4D6885" stroke-width="1.2"/>
  <rect x="31" y="25" width="22" height="14" rx="3" fill="#EBA03E" fill-opacity="0.22" stroke="#EBA03E" stroke-width="1.4"/>
  <rect x="31" y="42" width="22" height="8" rx="2.5" fill="#4CC68E"/>
</svg>"##
        }
        IconKind::Folder | IconKind::FolderOpen | IconKind::Script | IconKind::Generic => "",
    }
}

/// Paints an icon/texture with a crisp, noticeable offset drop shadow in Light Mode (`Estudio Claro`)
/// so bright or white-bordered icons and logos stand out cleanly against light surfaces.
pub(crate) fn paint_shadowed_tex(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: egui::Rect,
    tint: Color32,
    dark: bool,
) {
    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
    if !dark {
        let scale = (rect.width().min(rect.height()) / 18.0).clamp(1.0, 2.2);
        let a = ((tint.a() as u32 * 155) / 255) as u8;
        let a2 = ((tint.a() as u32 * 76) / 255) as u8;
        painter.image(
            tex_id,
            rect.translate(egui::vec2(1.5 * scale, 1.9 * scale)),
            uv,
            Color32::from_rgba_unmultiplied(0, 0, 0, a),
        );
        painter.image(
            tex_id,
            rect.translate(egui::vec2(0.7 * scale, 0.9 * scale)).expand(0.6),
            uv,
            Color32::from_rgba_unmultiplied(0, 0, 0, a2),
        );
    }
    painter.image(tex_id, rect, uv, tint);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_extension_mapping_covers_mdl_video_and_images() {
        assert_eq!(IconKind::from_extension("models/survivors/rochelle.mdl"), IconKind::Model);
        assert_eq!(IconKind::from_extension("media/intro.bik"), IconKind::Video);
        assert_eq!(IconKind::from_extension("clips/trailer.mp4"), IconKind::Video);
        assert_eq!(IconKind::from_extension("clips/menu.webm"), IconKind::Video);
        assert_eq!(IconKind::from_extension("textures/hud.png"), IconKind::Image);
        assert_eq!(IconKind::from_extension("textures/sensor.raw"), IconKind::Image);
        assert_eq!(IconKind::from_extension("textures/photo.tiff"), IconKind::Image);
        assert_eq!(IconKind::from_extension("sound/shoot.wav"), IconKind::Audio);

        let mdl_icon_png = include_bytes!("../../../assets/icons/mdl_tool.png");
        assert!(mdl_icon_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let vtf_png = include_bytes!("../../../assets/icons/vtf_icon.png");
        assert!(vtf_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let merge_png = include_bytes!("../../../assets/icons/vpk_merge.png");
        assert!(merge_png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
