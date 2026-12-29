use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const PAK_MAGIC: &[u8; 4] = b"PACK";

pub struct PakPack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl PakPack {
    pub fn create(path: &Path) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != PAK_MAGIC {
            return Err(VpkError::InvalidFormat("Not a PAK file".into()));
        }
        let dir_offset = f.read_u32::<LittleEndian>()?;
        let dir_length = f.read_u32::<LittleEndian>()?;
        if dir_length % 64 != 0 {
            return Err(VpkError::InvalidFormat("Invalid PAK directory length".into()));
        }
        let count = dir_length / 64;
        f.seek(SeekFrom::Start(dir_offset as u64))?;

        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let mut name_buf = [0u8; 56];
            f.read_exact(&mut name_buf)?;
            let offset = f.read_u32::<LittleEndian>()?;
            let length = f.read_u32::<LittleEndian>()?;
            let nul = name_buf.iter().position(|&b| b == 0).unwrap_or(56);
            let name = String::from_utf8_lossy(&name_buf[..nul]);
            let clean = clean_entry_path(&name, true);
            let mut e = Entry::new();
            e.offset = offset as u64;
            e.length = length as u64;
            entries.insert(clean, e);
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl PackFileBackend for PakPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Pak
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
        let entry = self
            .entries
            .get(clean_path)
            .ok_or_else(|| VpkError::NotFound(clean_path.to_string()))?;
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(entry.offset))?;
        let mut buf = vec![0u8; entry.length as usize];
        f.read_exact(&mut buf)?;
        Ok(buf)
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("pak0.pak");
        format!("{name} | PAK")
    }

    fn bake(
        &mut self,
        output_dir_or_file: Option<&Path>,
        _options: &BakeOptions,
        progress: &mut dyn FnMut(&str, usize, usize),
    ) -> Result<()> {
        let target_path = if let Some(out) = output_dir_or_file {
            if out.is_dir() {
                out.join(self.path.file_name().unwrap_or_default())
            } else {
                out.to_path_buf()
            }
        } else {
            self.path.clone()
        };

        let total = self.entries.len();
        let mut payloads = Vec::with_capacity(total);
        for (i, (path, entry)) in self.entries.iter().enumerate() {
            progress(path, i + 1, total);
            let data = if entry.unbaked {
                if let Some(ref d) = entry.unbaked_data {
                    d.clone()
                } else if let Some(ref fp) = entry.unbaked_file_path {
                    fs::read(fp)?
                } else {
                    Vec::new()
                }
            } else {
                self.read_entry(path)?
            };
            payloads.push((path.clone(), data, entry.options.clone()));
        }

        if let Some(p) = target_path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        let mut out = File::create(&target_path)?;
        out.write_all(PAK_MAGIC)?;
        out.write_u32::<LittleEndian>(0)?;
        out.write_u32::<LittleEndian>(0)?;

        let mut dir_records = Vec::new();
        let mut new_entries = BTreeMap::new();
        for (path, data, opts) in payloads {
            let offset = out.stream_position()? as u32;
            out.write_all(&data)?;
            let mut e = Entry::new();
            e.offset = offset as u64;
            e.length = data.len() as u64;
            e.options = opts;
            dir_records.push((path.clone(), offset, data.len() as u32));
            new_entries.insert(path, e);
        }

        let dir_offset = out.stream_position()? as u32;
        let dir_length = (dir_records.len() * 64) as u32;
        for (path, offset, len) in &dir_records {
            let mut name_buf = [0u8; 56];
            let bytes = path.as_bytes();
            let copy_len = bytes.len().min(55);
            name_buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
            out.write_all(&name_buf)?;
            out.write_u32::<LittleEndian>(*offset)?;
            out.write_u32::<LittleEndian>(*len)?;
        }

        out.seek(SeekFrom::Start(4))?;
        out.write_u32::<LittleEndian>(dir_offset)?;
        out.write_u32::<LittleEndian>(dir_length)?;

        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}
