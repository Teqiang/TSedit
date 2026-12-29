use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use md5::{Digest, Md5};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const PCK_MAGIC: &[u8; 4] = b"GDPC";

pub fn has_embedded_pck(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let Ok(len) = f.metadata().map(|m| m.len()) else {
        return false;
    };
    if len < 12 {
        return false;
    }
    if f.seek(SeekFrom::End(-4)).is_err() {
        return false;
    }
    let mut magic = [0u8; 4];
    if f.read_exact(&mut magic).is_err() {
        return false;
    }
    &magic == PCK_MAGIC
}

pub struct PckPack {
    path: PathBuf,
    format_version: u32,
    godot_major: u32,
    godot_minor: u32,
    godot_patch: u32,
    flags: u32,
    embedded: bool,
    file_base_offset: u64,
    entries: BTreeMap<String, Entry>,
}

impl PckPack {
    pub fn create(path: &Path, version: u32) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            format_version: version.min(2),
            godot_major: 4,
            godot_minor: 3,
            godot_patch: 0,
            flags: 0,
            embedded: false,
            file_base_offset: 0,
            entries: BTreeMap::new(),
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let len = f.metadata()?.len();
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;

        let (start_offset, embedded) = if &magic == PCK_MAGIC {
            (0u64, false)
        } else if len >= 12 {
            f.seek(SeekFrom::End(-12))?;
            let pck_size = f.read_u64::<LittleEndian>()?;
            f.read_exact(&mut magic)?;
            if &magic == PCK_MAGIC && len >= pck_size + 12 {
                (len - 12 - pck_size, true)
            } else {
                return Err(VpkError::InvalidFormat("Not a Godot PCK file".into()));
            }
        } else {
            return Err(VpkError::InvalidFormat("Not a Godot PCK file".into()));
        };

        f.seek(SeekFrom::Start(start_offset + 4))?;
        let format_version = f.read_u32::<LittleEndian>()?;
        let godot_major = f.read_u32::<LittleEndian>()?;
        let godot_minor = f.read_u32::<LittleEndian>()?;
        let godot_patch = f.read_u32::<LittleEndian>()?;
        let flags = if format_version >= 2 {
            f.read_u32::<LittleEndian>()?
        } else {
            0
        };
        let file_base_offset = if format_version >= 2 {
            let base = f.read_u64::<LittleEndian>()?;
            f.seek(SeekFrom::Current(14 * 4))?; // remaining reserved u32s
            start_offset + base
        } else {
            f.seek(SeekFrom::Current(16 * 4))?;
            start_offset
        };

        let file_count = f.read_u32::<LittleEndian>()?;
        let mut entries = BTreeMap::new();
        for _ in 0..file_count {
            let path_len = f.read_u32::<LittleEndian>()? as usize;
            let mut path_buf = vec![0u8; path_len];
            f.read_exact(&mut path_buf)?;
            let nul = path_buf.iter().position(|&b| b == 0).unwrap_or(path_len);
            let raw_path = String::from_utf8_lossy(&path_buf[..nul]).into_owned();
            let stripped = raw_path.strip_prefix("res://").unwrap_or(&raw_path);
            let clean = clean_entry_path(stripped, true);
            let offset = f.read_u64::<LittleEndian>()?;
            let size = f.read_u64::<LittleEndian>()?;
            let mut md5 = vec![0u8; 16];
            f.read_exact(&mut md5)?;
            let entry_flags = if format_version >= 2 {
                f.read_u32::<LittleEndian>()?
            } else {
                0
            };
            let mut e = Entry::new();
            e.offset = file_base_offset + offset;
            e.length = size;
            e.extra_data = md5;
            e.flags = entry_flags;
            entries.insert(clean, e);
        }

        Ok(Self {
            path: path.to_path_buf(),
            format_version,
            godot_major,
            godot_minor,
            godot_patch,
            flags,
            embedded,
            file_base_offset,
            entries,
        })
    }
}

impl PackFileBackend for PckPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Pck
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
        Attribute::LENGTH.union(Attribute::PCK_MD5)
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("game.pck");
        let emb = if self.embedded { " | Embedded" } else { "" };
        format!(
            "{name} | Version {} | Godot Version {}.{}.{}{emb}",
            self.format_version, self.godot_major, self.godot_minor, self.godot_patch
        )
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
        out.write_all(PCK_MAGIC)?;
        out.write_u32::<LittleEndian>(self.format_version)?;
        out.write_u32::<LittleEndian>(self.godot_major)?;
        out.write_u32::<LittleEndian>(self.godot_minor)?;
        out.write_u32::<LittleEndian>(self.godot_patch)?;
        let reserved_offset = if self.format_version >= 2 {
            out.write_u32::<LittleEndian>(self.flags)?;
            out.write_u64::<LittleEndian>(0)?; // placeholder for file_base_offset
            for _ in 0..14 {
                out.write_u32::<LittleEndian>(0)?;
            }
            true
        } else {
            for _ in 0..16 {
                out.write_u32::<LittleEndian>(0)?;
            }
            false
        };

        out.write_u32::<LittleEndian>(payloads.len() as u32)?;
        let mut dir_patch_positions = Vec::with_capacity(payloads.len());
        for (path, data, _) in &payloads {
            let res_path = format!("res://{path}");
            let mut padded_len = res_path.len() + 1;
            while padded_len % 4 != 0 {
                padded_len += 1;
            }
            out.write_u32::<LittleEndian>(padded_len as u32)?;
            out.write_all(res_path.as_bytes())?;
            for _ in res_path.len()..padded_len {
                out.write_u8(0)?;
            }
            let pos = out.stream_position()?;
            out.write_u64::<LittleEndian>(0)?; // offset placeholder
            out.write_u64::<LittleEndian>(data.len() as u64)?;
            let md5: [u8; 16] = Md5::digest(data).into();
            out.write_all(&md5)?;
            if self.format_version >= 2 {
                out.write_u32::<LittleEndian>(0)?;
            }
            dir_patch_positions.push((pos, md5));
        }

        let base_offset = if reserved_offset {
            out.stream_position()?
        } else {
            0
        };
        let mut new_entries = BTreeMap::new();
        for ((path, data, opts), (patch_pos, md5)) in payloads.into_iter().zip(dir_patch_positions) {
            let abs_pos = out.stream_position()?;
            out.write_all(&data)?;
            let rel_offset = abs_pos - base_offset;

            let end_pos = out.stream_position()?;
            out.seek(SeekFrom::Start(patch_pos))?;
            out.write_u64::<LittleEndian>(rel_offset)?;
            out.seek(SeekFrom::Start(end_pos))?;

            let mut e = Entry::new();
            e.offset = abs_pos;
            e.length = data.len() as u64;
            e.extra_data = md5.to_vec();
            e.options = opts;
            new_entries.insert(path, e);
        }

        if reserved_offset {
            out.seek(SeekFrom::Start(24))?;
            out.write_u64::<LittleEndian>(base_offset)?;
        }

        self.path = target_path;
        self.embedded = false;
        self.file_base_offset = base_offset;
        self.entries = new_entries;
        Ok(())
    }
}
