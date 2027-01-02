pub mod archive_ops;
pub mod bsp;
pub mod folder;
pub mod gcf;
pub mod gma;
pub mod pak;
pub mod pck;
pub mod simple_packs;
pub mod vpk;
pub mod wad3;
pub mod zip_pack;

use crate::{Result, VpkError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const VPK_DIR_INDEX: u16 = 0x7FFF;
pub const VPK_MAX_PRELOAD_BYTES: u16 = 1024;
pub const VPK_DEFAULT_CHUNK_SIZE: u32 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackFileKind {
    Vpk,
    VpkVtmb,
    Fpx,
    Bsp,
    Zip,
    Bmz,
    Pk3,
    Pk4,
    Pkz,
    BeePack,
    Pak,
    Pck,
    Wad3,
    Gma,
    Gcf,
    Fgp,
    Hog,
    Ol,
    Ore,
    Sin,
    Vpp,
    Xzp,
    N007,
    Folder,
    SingleFile,
}

impl PackFileKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vpk => "VPK",
            Self::VpkVtmb => "VPK (V:TMB)",
            Self::Fpx => "FPX",
            Self::Bsp => "BSP",
            Self::Zip => "ZIP",
            Self::Bmz => "BMZ",
            Self::Pk3 => "PK3",
            Self::Pk4 => "PK4",
            Self::Pkz => "PKZ",
            Self::BeePack => "BEE_PACK",
            Self::Pak => "PAK",
            Self::Pck => "PCK",
            Self::Wad3 => "WAD3",
            Self::Gma => "GMA",
            Self::Gcf => "GCF",
            Self::Fgp => "FGP",
            Self::Hog => "HOG",
            Self::Ol => "OL",
            Self::Ore => "ORE",
            Self::Sin => "SIN",
            Self::Vpp => "VPP",
            Self::Xzp => "XZP",
            Self::N007 => "007",
            Self::Folder => "Folder",
            Self::SingleFile => "Single File",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Vpk | Self::VpkVtmb => ".vpk",
            Self::Fpx => ".fpx",
            Self::Bsp => ".bsp",
            Self::Zip => ".zip",
            Self::Bmz => ".bmz",
            Self::Pk3 => ".pk3",
            Self::Pk4 => ".pk4",
            Self::Pkz => ".pkz",
            Self::BeePack => ".bee_pack",
            Self::Pak => ".pak",
            Self::Pck => ".pck",
            Self::Wad3 => ".wad",
            Self::Gma => ".gma",
            Self::Gcf => ".gcf",
            Self::Fgp => ".grp",
            Self::Hog => ".hog",
            Self::Ol => ".ol",
            Self::Ore => ".ore",
            Self::Sin => ".sin",
            Self::Vpp => ".vpp",
            Self::Xzp => ".xzp",
            Self::N007 => ".007",
            Self::Folder | Self::SingleFile => "",
        }
    }

    pub fn is_read_only(self) -> bool {
        matches!(
            self,
            Self::Gcf
                | Self::Hog
                | Self::Ol
                | Self::Ore
                | Self::Vpp
                | Self::Xzp
                | Self::N007
                | Self::Folder
                | Self::SingleFile
        )
    }

    pub fn is_case_sensitive(self) -> bool {
        !matches!(
            self,
            Self::Vpk | Self::VpkVtmb | Self::Fpx | Self::Gcf | Self::Bsp | Self::Sin
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CompressionType {
    NoOverride,
    #[default]
    NoCompress,
    Deflate,
    Bzip2,
    Lzma,
    Zstd,
    Xz,
}

impl CompressionType {
    pub fn from_cli_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "deflate" => Self::Deflate,
            "bzip2" => Self::Bzip2,
            "lzma" => Self::Lzma,
            "zstd" => Self::Zstd,
            "xz" => Self::Xz,
            _ => Self::NoCompress,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Attribute(u32);

impl Attribute {
    pub const NONE: Self = Self(0);
    pub const LENGTH: Self = Self(1 << 0);
    pub const CRC32: Self = Self(1 << 1);
    pub const PCK_MD5: Self = Self(1 << 2);
    pub const ARCHIVE_INDEX: Self = Self(1 << 3);
    pub const VPK_PRELOADED_DATA: Self = Self(1 << 4);

    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryOptions {
    pub zip_compression_type: CompressionType,
    pub zip_compression_strength: i16,
    pub vpk_preload_bytes: u16,
    pub vpk_save_to_directory: bool,
}

impl Default for EntryOptions {
    fn default() -> Self {
        Self {
            zip_compression_type: CompressionType::NoCompress,
            zip_compression_strength: 5,
            vpk_preload_bytes: 0,
            vpk_save_to_directory: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BakeOptions {
    pub zip_compression_type_override: CompressionType,
    pub zip_compression_strength: i16,
    pub vpk_generate_md5_entries: bool,
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self {
            zip_compression_type_override: CompressionType::NoOverride,
            zip_compression_strength: 5,
            vpk_generate_md5_entries: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub flags: u32,
    pub archive_index: u32,
    pub length: u64,
    pub offset: u64,
    pub extra_data: Vec<u8>,
    pub crc32: u32,
    pub unbaked: bool,
    pub unbaked_data: Option<Vec<u8>>,
    pub unbaked_file_path: Option<PathBuf>,
    pub options: EntryOptions,
}

impl Entry {
    pub fn new() -> Self {
        Self {
            flags: 0,
            archive_index: VPK_DIR_INDEX as u32,
            length: 0,
            offset: 0,
            extra_data: Vec::new(),
            crc32: 0,
            unbaked: false,
            unbaked_data: None,
            unbaked_file_path: None,
            options: EntryOptions::default(),
        }
    }
}

impl Default for Entry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn clean_entry_path(path: &str, case_sensitive: bool) -> String {
    let mut s = path.replace('\\', "/");
    while s.starts_with('/') {
        s.remove(0);
    }
    while s.ends_with('/') {
        s.pop();
    }
    let mut collapsed = String::with_capacity(s.len());
    let mut prev_slash = false;
    for ch in s.chars() {
        if ch == '/' {
            if !prev_slash {
                collapsed.push('/');
            }
            prev_slash = true;
        } else {
            prev_slash = false;
            collapsed.push(ch);
        }
    }
    if !case_sensitive {
        collapsed.to_ascii_lowercase()
    } else {
        collapsed
    }
}

pub fn openable_extensions() -> &'static [&'static str] {
    &[
        ".vpk",
        ".fpx",
        ".bsp",
        ".zip",
        ".bmz",
        ".pk3",
        ".pk4",
        ".pkz",
        ".bee_pack",
        ".pak",
        ".pck",
        ".wad",
        ".gma",
        ".gcf",
        ".grp",
        ".hog",
        ".ol",
        ".ore",
        ".sin",
        ".vpp",
        ".xzp",
        ".007",
        // Single-file previewables
        ".mdl",
        ".vtx",
        ".vvd",
        ".vtf",
        ".ppl",
        ".tth",
        ".ttz",
        ".wav",
        ".mp3",
        ".ogg",
        ".flac",
        ".dmx",
        ".pcf",
        ".vmt",
        ".txt",
        ".png",
        ".jpg",
        ".jpeg",
        ".tga",
        ".bmp",
        ".gif",
        ".webp",
        ".svg",
        ".raw",
        ".tif",
        ".tiff",
        ".hdr",
        ".exr",
        ".qoi",
        ".bik",
        ".mp4",
        ".webm",
        ".avi",
        ".mov",
        ".mkv",
    ]
}

pub trait PackFileBackend: Send + Sync {
    fn kind(&self) -> PackFileKind;
    fn file_path(&self) -> &Path;
    fn entries(&self) -> &BTreeMap<String, Entry>;
    fn entries_mut(&mut self) -> &mut BTreeMap<String, Entry>;
    fn read_entry(&self, clean_path: &str) -> Result<Vec<u8>>;
    fn supported_attributes(&self) -> Attribute;
    fn status_summary(&self) -> String;

    fn is_read_only(&self) -> bool {
        self.kind().is_read_only()
    }

    fn is_case_sensitive(&self) -> bool {
        self.kind().is_case_sensitive()
    }

    fn vpk_version(&self) -> Option<u32> {
        None
    }

    fn is_unsaved_neutral(&self) -> bool {
        false
    }

    fn set_single_file_default(&mut self, _single: bool) {}

    fn set_vpk_version(&mut self, _version: u32) -> Result<()> {
        Err(VpkError::Unsupported("Not a VPK pack file".into()))
    }

    fn chunk_size(&self) -> Option<u32> {
        None
    }

    fn set_chunk_size(&mut self, _size: u32) {}

    fn entry_compression(&self, _clean_path: &str) -> (CompressionType, i16) {
        (CompressionType::NoCompress, 5)
    }

    fn has_pack_checksum(&self) -> bool {
        false
    }

    fn verify_pack_checksum(&self) -> bool {
        false
    }

    fn has_entry_checksums(&self) -> bool {
        self.supported_attributes().contains(Attribute::CRC32)
            || self.supported_attributes().contains(Attribute::PCK_MD5)
    }

    fn verify_entry_checksums(&self) -> Vec<String> {
        if !self.has_entry_checksums() {
            return Vec::new();
        }
        let mut failed = Vec::new();
        let uses_md5 = self.supported_attributes().contains(Attribute::PCK_MD5);
        for (path, entry) in self.entries() {
            match self.read_entry(path) {
                Ok(data) => {
                    if uses_md5 {
                        use md5::{Digest, Md5};
                        let hash: [u8; 16] = Md5::digest(&data).into();
                        if entry.extra_data.as_slice() != hash {
                            failed.push(path.clone());
                        }
                    } else if entry.crc32 != 0 && crc32fast::hash(&data) != entry.crc32 {
                        failed.push(path.clone());
                    }
                }
                Err(_) => failed.push(path.clone()),
            }
        }
        failed
    }

    fn has_signature(&self) -> bool {
        false
    }

    fn verify_signature(&self) -> bool {
        false
    }

    fn sign_with_key(&mut self, _private_key_path: &Path) -> Result<()> {
        Err(VpkError::Unsupported("Signing is only supported for VPK v2".into()))
    }

    fn bake(
        &mut self,
        output_dir_or_file: Option<&Path>,
        options: &BakeOptions,
        progress: &mut dyn FnMut(&str, usize, usize),
    ) -> Result<()>;
}

pub struct PackFile {
    backend: Box<dyn PackFileBackend>,
}

impl PackFile {
    pub fn from_backend(backend: Box<dyn PackFileBackend>) -> Self {
        Self { backend }
    }

    pub fn open(path: &Path, decryption_key: Option<&[u8]>) -> Result<Self> {
        if path.is_dir() {
            return Ok(Self::from_backend(Box::new(folder::FolderPack::open(path)?)));
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_ascii_lowercase()))
            .unwrap_or_default();

        match ext.as_str() {
            ".vpk" => {
                if vpk::is_vtmb_vpk(path)? {
                    Ok(Self::from_backend(Box::new(vpk::VpkVtmbPack::open(path)?)))
                } else {
                    Ok(Self::from_backend(Box::new(vpk::VpkPack::open(path, false)?)))
                }
            }
            ".fpx" => Ok(Self::from_backend(Box::new(vpk::VpkPack::open(path, true)?))),
            ".bsp" => Ok(Self::from_backend(Box::new(bsp::BspPack::open(path)?))),
            ".zip" | ".bmz" | ".pk3" | ".pk4" | ".pkz" | ".bee_pack" => {
                let kind = match ext.as_str() {
                    ".bmz" => PackFileKind::Bmz,
                    ".pk3" => PackFileKind::Pk3,
                    ".pk4" => PackFileKind::Pk4,
                    ".pkz" => PackFileKind::Pkz,
                    ".bee_pack" => PackFileKind::BeePack,
                    _ => PackFileKind::Zip,
                };
                Ok(Self::from_backend(Box::new(zip_pack::ZipPack::open(path, kind)?)))
            }
            ".pak" => Ok(Self::from_backend(Box::new(pak::PakPack::open(path)?))),
            ".pck" => Ok(Self::from_backend(Box::new(pck::PckPack::open(path)?))),
            ".wad" => Ok(Self::from_backend(Box::new(wad3::Wad3Pack::open(path)?))),
            ".gma" => Ok(Self::from_backend(Box::new(gma::GmaPack::open(path)?))),
            ".gcf" => Ok(Self::from_backend(Box::new(gcf::GcfPack::open(path, decryption_key)?))),
            ".grp" => Ok(Self::from_backend(Box::new(simple_packs::FgpPack::open(path)?))),
            ".hog" => Ok(Self::from_backend(Box::new(simple_packs::HogPack::open(path)?))),
            ".sin" => Ok(Self::from_backend(Box::new(simple_packs::SinPack::open(path)?))),
            ".vpp" => Ok(Self::from_backend(Box::new(simple_packs::VppPack::open(path)?))),
            ".xzp" => Ok(Self::from_backend(Box::new(simple_packs::XzpPack::open(path)?))),
            ".ol" => Ok(Self::from_backend(Box::new(simple_packs::OlPack::open(path)?))),
            ".ore" => Ok(Self::from_backend(Box::new(simple_packs::OrePack::open(path)?))),
            ".007" => Ok(Self::from_backend(Box::new(simple_packs::N007Pack::open(path)?))),
            _ => {
                // Embedded Godot PCK inside exe?
                if pck::has_embedded_pck(path) {
                    Ok(Self::from_backend(Box::new(pck::PckPack::open(path)?)))
                } else {
                    Ok(Self::from_backend(Box::new(folder::SingleFilePack::open(path)?)))
                }
            }
        }
    }

    pub fn create(path: &Path, kind: PackFileKind, vpk_version: u32, chunk_size: u32) -> Result<Self> {
        let backend: Box<dyn PackFileBackend> = match kind {
            PackFileKind::Vpk => Box::new(vpk::VpkPack::create(path, vpk_version, chunk_size, false)?),
            PackFileKind::Fpx => Box::new(vpk::VpkPack::create(path, 10, chunk_size, true)?),
            PackFileKind::VpkVtmb => Box::new(vpk::VpkVtmbPack::create(path)?),
            PackFileKind::Zip | PackFileKind::Bmz | PackFileKind::Pk3 | PackFileKind::Pk4 | PackFileKind::Pkz | PackFileKind::BeePack => {
                Box::new(zip_pack::ZipPack::create(path, kind)?)
            }
            PackFileKind::Pak => Box::new(pak::PakPack::create(path)?),
            PackFileKind::Pck => Box::new(pck::PckPack::create(path, vpk_version)?),
            PackFileKind::Wad3 => Box::new(wad3::Wad3Pack::create(path)?),
            PackFileKind::Gma => Box::new(gma::GmaPack::create(path)?),
            PackFileKind::Fgp => Box::new(simple_packs::FgpPack::create(path)?),
            _ => return Err(VpkError::Unsupported(format!("Creating {} is not supported", kind.display_name()))),
        };
        Ok(Self::from_backend(backend))
    }

    pub fn new_neutral_vpk(version: u32, single_file: bool, filename: &str) -> Self {
        Self::from_backend(Box::new(vpk::VpkPack::new_neutral(
            PathBuf::from(filename),
            version,
            VPK_DEFAULT_CHUNK_SIZE,
            false,
            single_file,
        )))
    }

    pub fn is_unsaved_neutral(&self) -> bool {
        self.backend.is_unsaved_neutral()
    }

    pub fn set_single_file_default(&mut self, single: bool) {
        self.backend.set_single_file_default(single);
    }

    pub fn kind(&self) -> PackFileKind {
        self.backend.kind()
    }

    pub fn file_path(&self) -> &Path {
        self.backend.file_path()
    }

    pub fn file_stem(&self) -> String {
        self.file_path()
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("archive")
            .to_string()
    }

    pub fn truncated_filename(&self) -> String {
        self.file_path()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archive")
            .to_string()
    }

    pub fn is_read_only(&self) -> bool {
        self.backend.is_read_only()
    }

    pub fn is_case_sensitive(&self) -> bool {
        self.backend.is_case_sensitive()
    }

    pub fn supported_attributes(&self) -> Attribute {
        self.backend.supported_attributes()
    }

    pub fn status_summary(&self) -> String {
        self.backend.status_summary()
    }

    pub fn entry_count(&self) -> usize {
        self.backend.entries().len()
    }

    pub fn entries(&self) -> &BTreeMap<String, Entry> {
        self.backend.entries()
    }

    pub fn find_entry(&self, path: &str) -> Option<&Entry> {
        let clean = clean_entry_path(path, self.is_case_sensitive());
        self.backend.entries().get(&clean)
    }

    pub fn has_entry(&self, path: &str) -> bool {
        self.find_entry(path).is_some()
    }

    pub fn read_entry(&self, path: &str) -> Result<Vec<u8>> {
        let clean = clean_entry_path(path, self.is_case_sensitive());
        if let Some(entry) = self.backend.entries().get(&clean) {
            if entry.unbaked {
                if let Some(ref data) = entry.unbaked_data {
                    return Ok(data.clone());
                }
                if let Some(ref fpath) = entry.unbaked_file_path {
                    return Ok(fs::read(fpath)?);
                }
            }
        }
        self.backend.read_entry(&clean)
    }

    pub fn read_text_entry(&self, path: &str) -> Result<String> {
        let bytes = self.read_entry(path)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn add_entry_bytes(&mut self, path: &str, data: Vec<u8>, options: EntryOptions) -> Result<String> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let clean = clean_entry_path(path, self.is_case_sensitive());
        let mut entry = Entry::new();
        entry.length = data.len() as u64;
        entry.crc32 = crc32fast::hash(&data);
        entry.unbaked = true;
        entry.unbaked_data = Some(data);
        entry.options = options;
        self.backend.entries_mut().insert(clean.clone(), entry);
        Ok(clean)
    }

    pub fn add_entry_file(&mut self, path: &str, file_path: &Path, options: EntryOptions) -> Result<String> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let clean = clean_entry_path(path, self.is_case_sensitive());
        let meta = fs::metadata(file_path)?;
        let data = fs::read(file_path)?;
        let mut entry = Entry::new();
        entry.length = meta.len();
        entry.crc32 = crc32fast::hash(&data);
        entry.unbaked = true;
        entry.unbaked_file_path = Some(file_path.to_path_buf());
        entry.unbaked_data = Some(data);
        entry.options = options;
        self.backend.entries_mut().insert(clean.clone(), entry);
        Ok(clean)
    }

    pub fn add_directory(
        &mut self,
        base_entry_dir: &str,
        fs_dir: &Path,
        mut options_cb: impl FnMut(&str) -> EntryOptions,
    ) -> Result<Vec<String>> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let base = clean_entry_path(base_entry_dir, self.is_case_sensitive());
        let mut added = Vec::new();
        for dir_entry in WalkDir::new(fs_dir).follow_links(true) {
            let dir_entry = dir_entry.map_err(|e| VpkError::Io(e.into()))?;
            if !dir_entry.file_type().is_file() {
                continue;
            }
            let rel = dir_entry
                .path()
                .strip_prefix(fs_dir)
                .map_err(|e| VpkError::InvalidFormat(e.to_string()))?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let target = if base.is_empty() {
                rel_str
            } else {
                format!("{}/{}", base, rel_str)
            };
            let opts = options_cb(&target);
            let inserted = self.add_entry_file(&target, dir_entry.path(), opts)?;
            added.push(inserted);
        }
        Ok(added)
    }

    pub fn remove_entry(&mut self, path: &str) -> Result<bool> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let clean = clean_entry_path(path, self.is_case_sensitive());
        Ok(self.backend.entries_mut().remove(&clean).is_some())
    }

    pub fn remove_directory(&mut self, dir_path: &str) -> Result<usize> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let clean = clean_entry_path(dir_path, self.is_case_sensitive());
        let prefix = if clean.is_empty() {
            String::new()
        } else {
            format!("{}/", clean)
        };
        let keys: Vec<String> = self
            .backend
            .entries()
            .keys()
            .filter(|k| prefix.is_empty() || k.starts_with(&prefix))
            .cloned()
            .collect();
        let count = keys.len();
        for k in keys {
            self.backend.entries_mut().remove(&k);
        }
        Ok(count)
    }

    pub fn rename_entry(&mut self, old_path: &str, new_path: &str) -> Result<bool> {
        if self.is_read_only() {
            return Err(VpkError::ReadOnly);
        }
        let data = self.read_entry(old_path)?;
        let opts = self
            .find_entry(old_path)
            .map(|e| e.options.clone())
            .unwrap_or_default();
        self.remove_entry(old_path)?;
        self.add_entry_bytes(new_path, data, opts)?;
        Ok(true)
    }

    pub fn extract_entry(&self, entry_path: &str, save_path: &Path) -> Result<()> {
        let data = self.read_entry(entry_path)?;
        if let Some(parent) = save_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(save_path, data)?;
        Ok(())
    }

    pub fn extract_if(
        &self,
        save_dir: &Path,
        mut predicate: impl FnMut(&str, &Entry) -> bool,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<bool> {
        let total = self.entry_count();
        let mut all_ok = true;
        for (i, (path, entry)) in self.entries().iter().enumerate() {
            progress(i + 1, total);
            if !predicate(path, entry) {
                continue;
            }
            let dest = save_dir.join(path);
            if self.extract_entry(path, &dest).is_err() {
                all_ok = false;
            }
        }
        Ok(all_ok)
    }

    pub fn extract_directory(&self, dir_path: &str, save_dir: &Path) -> Result<bool> {
        let clean = clean_entry_path(dir_path, self.is_case_sensitive());
        let prefix = if clean.is_empty() {
            String::new()
        } else {
            format!("{}/", clean)
        };
        self.extract_if(
            save_dir,
            |path, _| prefix.is_empty() || path.starts_with(&prefix),
            |_, _| {},
        )
    }

    pub fn extract_all(&self, save_dir: &Path) -> Result<bool> {
        self.extract_if(save_dir, |_, _| true, |_, _| {})
    }

    pub fn bake(
        &mut self,
        output_dir_or_file: Option<&Path>,
        options: &BakeOptions,
        progress: &mut dyn FnMut(&str, usize, usize),
    ) -> Result<()> {
        self.backend.bake(output_dir_or_file, options, progress)
    }

    pub fn vpk_version(&self) -> Option<u32> {
        self.backend.vpk_version()
    }

    pub fn set_vpk_version(&mut self, version: u32) -> Result<()> {
        self.backend.set_vpk_version(version)
    }

    pub fn chunk_size(&self) -> Option<u32> {
        self.backend.chunk_size()
    }

    pub fn set_chunk_size(&mut self, size: u32) {
        self.backend.set_chunk_size(size);
    }

    pub fn entry_compression(&self, path: &str) -> (CompressionType, i16) {
        let clean = clean_entry_path(path, self.is_case_sensitive());
        self.backend.entry_compression(&clean)
    }

    pub fn has_pack_checksum(&self) -> bool {
        self.backend.has_pack_checksum()
    }

    pub fn verify_pack_checksum(&self) -> bool {
        self.backend.verify_pack_checksum()
    }

    pub fn has_entry_checksums(&self) -> bool {
        self.backend.has_entry_checksums()
    }

    pub fn verify_entry_checksums(&self) -> Vec<String> {
        self.backend.verify_entry_checksums()
    }

    pub fn has_signature(&self) -> bool {
        self.backend.has_signature()
    }

    pub fn verify_signature(&self) -> bool {
        self.backend.verify_signature()
    }

    pub fn sign_with_key(&mut self, private_key_path: &Path) -> Result<()> {
        self.backend.sign_with_key(private_key_path)
    }
}
