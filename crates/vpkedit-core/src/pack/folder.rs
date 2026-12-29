use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct FolderPack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl FolderPack {
    pub fn open(dir_path: &Path) -> Result<Self> {
        let mut entries = BTreeMap::new();
        for item in WalkDir::new(dir_path).follow_links(false) {
            let Ok(item) = item else { continue };
            if !item.file_type().is_file() {
                continue;
            }
            let Ok(rel) = item.path().strip_prefix(dir_path) else {
                continue;
            };
            let clean = clean_entry_path(&rel.to_string_lossy(), true);
            if clean.is_empty() {
                continue;
            }
            let mut e = Entry::new();
            e.length = item.metadata().map(|m| m.len()).unwrap_or(0);
            entries.insert(clean, e);
        }
        Ok(Self {
            path: dir_path.to_path_buf(),
            entries,
        })
    }
}

impl PackFileBackend for FolderPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Folder
    }

    fn file_path(&self) -> &Path {
        &self.path
    }

    fn entries(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }

    fn entries_mut(&mut self) -> &mut BTreeMap<String, Entry> {
        &mut self.entries
    }

    fn read_entry(&self, clean_path: &str) -> Result<Vec<u8>> {
        let target = self.path.join(clean_path);
        if !target.is_file() {
            return Err(VpkError::NotFound(clean_path.to_string()));
        }
        Ok(fs::read(target)?)
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH
    }

    fn status_summary(&self) -> String {
        format!("{} | Folder", self.path.display())
    }

    fn bake(
        &mut self,
        _output_dir_or_file: Option<&Path>,
        _options: &BakeOptions,
        _progress: &mut dyn FnMut(&str, usize, usize),
    ) -> Result<()> {
        Err(VpkError::ReadOnly)
    }
}

pub struct SingleFilePack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl SingleFilePack {
    pub fn open(file_path: &Path) -> Result<Self> {
        let meta = fs::metadata(file_path)?;
        let name = file_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let mut e = Entry::new();
        e.length = meta.len();
        let mut entries = BTreeMap::new();
        entries.insert(name, e);
        Ok(Self {
            path: file_path.to_path_buf(),
            entries,
        })
    }
}

impl PackFileBackend for SingleFilePack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::SingleFile
    }

    fn file_path(&self) -> &Path {
        &self.path
    }

    fn entries(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }

    fn entries_mut(&mut self) -> &mut BTreeMap<String, Entry> {
        &mut self.entries
    }

    fn read_entry(&self, clean_path: &str) -> Result<Vec<u8>> {
        if self.entries.contains_key(clean_path) {
            return Ok(fs::read(&self.path)?);
        }
        // Also allow sibling lookups (e.g. .vvd / .vtx / .vmt / .vtf when previewing a standalone .mdl!)
        if let Some(parent) = self.path.parent() {
            let candidate = parent.join(clean_path);
            if candidate.is_file() {
                return Ok(fs::read(candidate)?);
            }
            // Try relative up-levels if clean_path starts with models/ or materials/
            let mut ancestor = parent.to_path_buf();
            for _ in 0..4 {
                let c = ancestor.join(clean_path);
                if c.is_file() {
                    return Ok(fs::read(c)?);
                }
                if !ancestor.pop() {
                    break;
                }
            }
        }
        Err(VpkError::NotFound(clean_path.to_string()))
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
        format!("{name} | Single File")
    }

    fn bake(
        &mut self,
        _output_dir_or_file: Option<&Path>,
        _options: &BakeOptions,
        _progress: &mut dyn FnMut(&str, usize, usize),
    ) -> Result<()> {
        Err(VpkError::ReadOnly)
    }
}
