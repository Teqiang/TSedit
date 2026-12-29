use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

// FGP (PS3 Orange Box File Group)
pub struct FgpPack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl FgpPack {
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
        if &magic != b"FGP\0" && &magic != b"\0PGF" {
            return Err(VpkError::InvalidFormat("Not an FGP file".into()));
        }
        let count = f.read_u32::<LittleEndian>()?;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let name_len = f.read_u32::<LittleEndian>()? as usize;
            let mut nbuf = vec![0u8; name_len];
            f.read_exact(&mut nbuf)?;
            let offset = f.read_u32::<LittleEndian>()?;
            let length = f.read_u32::<LittleEndian>()?;
            let clean = clean_entry_path(&String::from_utf8_lossy(&nbuf), true);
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

impl PackFileBackend for FgpPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Fgp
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
        format!("{} | FGP", self.path.file_name().and_then(|s| s.to_str()).unwrap_or("group.grp"))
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
        let mut out = File::create(&target_path)?;
        out.write_all(b"FGP\0")?;
        out.write_u32::<LittleEndian>(payloads.len() as u32)?;
        let mut patch_locs = Vec::with_capacity(payloads.len());
        for (path, data, _) in &payloads {
            out.write_u32::<LittleEndian>(path.len() as u32)?;
            out.write_all(path.as_bytes())?;
            let pos = out.stream_position()?;
            out.write_u32::<LittleEndian>(0)?;
            out.write_u32::<LittleEndian>(data.len() as u32)?;
            patch_locs.push(pos);
        }
        let mut new_entries = BTreeMap::new();
        for ((path, data, opts), patch_pos) in payloads.into_iter().zip(patch_locs) {
            let off = out.stream_position()? as u32;
            out.write_all(&data)?;
            let cur = out.stream_position()?;
            out.seek(SeekFrom::Start(patch_pos))?;
            out.write_u32::<LittleEndian>(off)?;
            out.seek(SeekFrom::Start(cur))?;
            let mut e = Entry::new();
            e.offset = off as u64;
            e.length = data.len() as u64;
            e.options = opts;
            new_entries.insert(path, e);
        }
        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}

macro_rules! read_only_simple_pack {
    ($name:ident, $kind:expr, $label:expr) => {
        pub struct $name {
            path: PathBuf,
            entries: BTreeMap<String, Entry>,
        }

        impl PackFileBackend for $name {
            fn kind(&self) -> PackFileKind {
                $kind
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
                format!(
                    "{} | {}",
                    self.path.file_name().and_then(|s| s.to_str()).unwrap_or("pack"),
                    $label
                )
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
    };
}

read_only_simple_pack!(HogPack, PackFileKind::Hog, "HOG");
read_only_simple_pack!(SinPack, PackFileKind::Sin, "SIN");
read_only_simple_pack!(VppPack, PackFileKind::Vpp, "VPP");
read_only_simple_pack!(XzpPack, PackFileKind::Xzp, "XZP");
read_only_simple_pack!(OlPack, PackFileKind::Ol, "OL");
read_only_simple_pack!(OrePack, PackFileKind::Ore, "ORE");
read_only_simple_pack!(N007Pack, PackFileKind::N007, "007");

impl HogPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let len = f.metadata()?.len();
        let mut magic = [0u8; 3];
        f.read_exact(&mut magic)?;
        if &magic != b"DHF" {
            return Err(VpkError::InvalidFormat("Not a HOG file".into()));
        }
        let mut entries = BTreeMap::new();
        while f.stream_position()? + 17 <= len {
            let mut nbuf = [0u8; 13];
            f.read_exact(&mut nbuf)?;
            let size = f.read_u32::<LittleEndian>()?;
            let off = f.stream_position()?;
            let nul = nbuf.iter().position(|&b| b == 0).unwrap_or(13);
            let clean = clean_entry_path(&String::from_utf8_lossy(&nbuf[..nul]), true);
            let mut e = Entry::new();
            e.offset = off;
            e.length = size as u64;
            entries.insert(clean, e);
            f.seek(SeekFrom::Current(size as i64))?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl SinPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != b"SPAK" {
            return Err(VpkError::InvalidFormat("Not a SiN SPAK file".into()));
        }
        let dir_offset = f.read_u32::<LittleEndian>()?;
        let dir_length = f.read_u32::<LittleEndian>()?;
        f.seek(SeekFrom::Start(dir_offset as u64))?;
        let mut entries = BTreeMap::new();
        for _ in 0..(dir_length / 128) {
            let mut nbuf = [0u8; 120];
            f.read_exact(&mut nbuf)?;
            let offset = f.read_u32::<LittleEndian>()?;
            let length = f.read_u32::<LittleEndian>()?;
            let nul = nbuf.iter().position(|&b| b == 0).unwrap_or(120);
            let clean = clean_entry_path(&String::from_utf8_lossy(&nbuf[..nul]), false);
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

impl VppPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let magic = f.read_u32::<LittleEndian>()?;
        if magic != 0x51890ACE {
            return Err(VpkError::InvalidFormat("Not a Volition VPP file".into()));
        }
        let _version = f.read_u32::<LittleEndian>()?;
        let count = f.read_u32::<LittleEndian>()?;
        let _total_size = f.read_u32::<LittleEndian>()?;
        let mut offset = 2048u64;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let mut nbuf = [0u8; 60];
            f.read_exact(&mut nbuf)?;
            let size = f.read_u32::<LittleEndian>()?;
            let nul = nbuf.iter().position(|&b| b == 0).unwrap_or(60);
            let clean = clean_entry_path(&String::from_utf8_lossy(&nbuf[..nul]), true);
            let mut e = Entry::new();
            e.offset = offset;
            e.length = size as u64;
            entries.insert(clean, e);
            offset += (size as u64 + 2047) & !2047;
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl XzpPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != b"xZip" {
            return Err(VpkError::InvalidFormat("Not an Xbox XZP file".into()));
        }
        let _version = f.read_u32::<LittleEndian>()?;
        let _preloaded = f.read_u32::<LittleEndian>()?;
        let dir_count = f.read_u32::<LittleEndian>()?;
        let _preload_size = f.read_u32::<LittleEndian>()?;
        let dir_entries_start = f.stream_position()?;
        f.seek(SeekFrom::Start(dir_entries_start + (dir_count as u64) * 12))?;
        let mut entries = BTreeMap::new();
        // Minimal XZP entry map by filename strings after directory
        for i in 0..dir_count {
            f.seek(SeekFrom::Start(dir_entries_start + (i as u64) * 12))?;
            let _crc = f.read_u32::<LittleEndian>()?;
            let length = f.read_u32::<LittleEndian>()?;
            let offset = f.read_u32::<LittleEndian>()?;
            let mut e = Entry::new();
            e.offset = offset as u64;
            e.length = length as u64;
            entries.insert(format!("entry_{i:04}.bin"), e);
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl OlPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 25];
        f.read_exact(&mut magic)?;
        if !magic.starts_with(b"Worldcraft Object Library") {
            return Err(VpkError::InvalidFormat("Not a Worldcraft OL file".into()));
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        })
    }
}

impl OrePack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != b"ORE\0" {
            return Err(VpkError::InvalidFormat("Not a Narbacular Drop ORE file".into()));
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        })
    }
}

impl N007Pack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != b"RARC" && &magic != b"007\0" {
            return Err(VpkError::InvalidFormat("Not a 007 pack file".into()));
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        })
    }
}
