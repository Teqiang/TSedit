use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const GMA_MAGIC: &[u8; 4] = b"GMAD";

pub struct GmaPack {
    path: PathBuf,
    version: u8,
    steam_id: u64,
    timestamp: u64,
    addon_name: String,
    addon_desc: String,
    addon_author: String,
    addon_version: i32,
    entries: BTreeMap<String, Entry>,
}

impl GmaPack {
    pub fn create(path: &Path) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            version: 3,
            steam_id: 0,
            timestamp: 0,
            addon_name: "New Addon".into(),
            addon_desc: "{}".into(),
            addon_author: "Author".into(),
            addon_version: 1,
            entries: BTreeMap::new(),
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != GMA_MAGIC {
            return Err(VpkError::InvalidFormat("Not a Garry's Mod GMA file".into()));
        }
        let version = f.read_u8()?;
        let steam_id = f.read_u64::<LittleEndian>()?;
        let timestamp = f.read_u64::<LittleEndian>()?;
        if version > 1 {
            loop {
                let s = read_cstr(&mut f)?;
                if s.is_empty() {
                    break;
                }
            }
        }
        let addon_name = read_cstr(&mut f)?;
        let addon_desc = read_cstr(&mut f)?;
        let addon_author = read_cstr(&mut f)?;
        let addon_version = f.read_i32::<LittleEndian>()?;

        struct RawRec {
            path: String,
            size: u64,
            crc: u32,
        }
        let mut recs = Vec::new();
        loop {
            let file_num = f.read_u32::<LittleEndian>()?;
            if file_num == 0 {
                break;
            }
            let raw_name = read_cstr(&mut f)?;
            let size = f.read_u64::<LittleEndian>()?;
            let crc = f.read_u32::<LittleEndian>()?;
            recs.push(RawRec {
                path: clean_entry_path(&raw_name, true),
                size,
                crc,
            });
        }

        let mut cur_offset = f.stream_position()?;
        let mut entries = BTreeMap::new();
        for rec in recs {
            let mut e = Entry::new();
            e.offset = cur_offset;
            e.length = rec.size;
            e.crc32 = rec.crc;
            cur_offset += rec.size;
            entries.insert(rec.path, e);
        }

        Ok(Self {
            path: path.to_path_buf(),
            version,
            steam_id,
            timestamp,
            addon_name,
            addon_desc,
            addon_author,
            addon_version,
            entries,
        })
    }
}

impl PackFileBackend for GmaPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Gma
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
        Attribute::LENGTH.union(Attribute::CRC32)
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("addon.gma");
        format!("{name} | Addon Name: {}", self.addon_name)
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
        let mut buf = Vec::new();
        buf.write_all(GMA_MAGIC)?;
        buf.write_u8(self.version)?;
        buf.write_u64::<LittleEndian>(self.steam_id)?;
        buf.write_u64::<LittleEndian>(self.timestamp)?;
        if self.version > 1 {
            buf.write_u8(0)?;
        }
        buf.write_all(self.addon_name.as_bytes())?;
        buf.write_u8(0)?;
        buf.write_all(self.addon_desc.as_bytes())?;
        buf.write_u8(0)?;
        buf.write_all(self.addon_author.as_bytes())?;
        buf.write_u8(0)?;
        buf.write_i32::<LittleEndian>(self.addon_version)?;

        for (idx, (path, data, _)) in payloads.iter().enumerate() {
            buf.write_u32::<LittleEndian>((idx + 1) as u32)?;
            buf.write_all(path.as_bytes())?;
            buf.write_u8(0)?;
            buf.write_u64::<LittleEndian>(data.len() as u64)?;
            buf.write_u32::<LittleEndian>(crc32fast::hash(data))?;
        }
        buf.write_u32::<LittleEndian>(0)?;

        let mut new_entries = BTreeMap::new();
        for (path, data, opts) in payloads {
            let offset = buf.len() as u64;
            let crc = crc32fast::hash(&data);
            buf.extend_from_slice(&data);
            let mut e = Entry::new();
            e.offset = offset;
            e.length = data.len() as u64;
            e.crc32 = crc;
            e.options = opts;
            new_entries.insert(path, e);
        }
        let whole_crc = crc32fast::hash(&buf);
        buf.write_u32::<LittleEndian>(whole_crc)?;

        fs::write(&target_path, &buf)?;
        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}

fn read_cstr<R: Read>(r: &mut R) -> Result<String> {
    let mut buf = Vec::new();
    let mut b = [0u8; 1];
    while r.read(&mut b)? == 1 && b[0] != 0 {
        buf.push(b[0]);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}
