use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const WAD3_MAGIC: &[u8; 4] = b"WAD3";
const WAD2_MAGIC: &[u8; 4] = b"WAD2";

pub struct Wad3Pack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl Wad3Pack {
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
        if &magic != WAD3_MAGIC && &magic != WAD2_MAGIC {
            return Err(VpkError::InvalidFormat("Not a WAD2/WAD3 file".into()));
        }
        let num_lumps = f.read_u32::<LittleEndian>()?;
        let dir_offset = f.read_u32::<LittleEndian>()?;
        f.seek(SeekFrom::Start(dir_offset as u64))?;

        let mut entries = BTreeMap::new();
        for _ in 0..num_lumps {
            let file_pos = f.read_u32::<LittleEndian>()?;
            let disk_size = f.read_u32::<LittleEndian>()?;
            let _uncompressed_size = f.read_u32::<LittleEndian>()?;
            let lump_type = f.read_u8()?;
            let _compression = f.read_u8()?;
            let _pad = f.read_u16::<LittleEndian>()?;
            let mut name_buf = [0u8; 16];
            f.read_exact(&mut name_buf)?;
            let nul = name_buf.iter().position(|&b| b == 0).unwrap_or(16);
            let name = String::from_utf8_lossy(&name_buf[..nul]);
            let clean = clean_entry_path(&name, true);
            let mut e = Entry::new();
            e.offset = file_pos as u64;
            e.length = disk_size as u64;
            e.flags = lump_type as u32;
            entries.insert(clean, e);
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl PackFileBackend for Wad3Pack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Wad3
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
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("halflife.wad");
        format!("{name} | WAD3")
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
            payloads.push((path.clone(), data, entry.flags, entry.options.clone()));
        }

        if let Some(p) = target_path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        let mut out = File::create(&target_path)?;
        out.write_all(WAD3_MAGIC)?;
        out.write_u32::<LittleEndian>(payloads.len() as u32)?;
        out.write_u32::<LittleEndian>(0)?;

        let mut dir_records = Vec::new();
        let mut new_entries = BTreeMap::new();
        for (path, data, flags, opts) in payloads {
            let offset = out.stream_position()? as u32;
            out.write_all(&data)?;
            let short = Path::new(&path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&path);
            let clamped = &short[..short.len().min(15)];
            let mut e = Entry::new();
            e.offset = offset as u64;
            e.length = data.len() as u64;
            e.flags = flags;
            e.options = opts;
            dir_records.push((clamped.to_string(), offset, data.len() as u32, flags));
            new_entries.insert(clamped.to_string(), e);
        }

        let dir_offset = out.stream_position()? as u32;
        for (lump_name, offset, len, flags) in &dir_records {
            out.write_u32::<LittleEndian>(*offset)?;
            out.write_u32::<LittleEndian>(*len)?;
            out.write_u32::<LittleEndian>(*len)?;
            out.write_u8(if *flags == 0 { 0x43 } else { *flags as u8 })?;
            out.write_u8(0)?; // no compression
            out.write_u16::<LittleEndian>(0)?;
            let mut name_buf = [0u8; 16];
            let bytes = lump_name.as_bytes();
            let copy_len = bytes.len().min(15);
            name_buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
            out.write_all(&name_buf)?;
        }

        out.seek(SeekFrom::Start(8))?;
        out.write_u32::<LittleEndian>(dir_offset)?;

        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}
