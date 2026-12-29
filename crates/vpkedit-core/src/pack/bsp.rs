use super::{
    clean_entry_path, Attribute, BakeOptions, CompressionType, Entry, EntryOptions,
    PackFileBackend, PackFileKind, Result, VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const BSP_MAGIC: &[u8; 4] = b"VBSP";
const LUMP_COUNT: usize = 64;
const LUMP_PAKFILE: usize = 40;

#[derive(Debug, Clone, Copy)]
struct LumpHeader {
    offset: i32,
    length: i32,
    _version: i32,
    _fourcc: [u8; 4],
}

pub struct BspPack {
    path: PathBuf,
    bsp_version: i32,
    map_revision: i32,
    pak_bytes: Vec<u8>,
    entries: BTreeMap<String, Entry>,
}

impl BspPack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        if &magic != BSP_MAGIC {
            return Err(VpkError::InvalidFormat("Not a Source 1 VBSP file".into()));
        }
        let bsp_version = file.read_i32::<LittleEndian>()?;
        let mut lumps = Vec::with_capacity(LUMP_COUNT);
        for _ in 0..LUMP_COUNT {
            let offset = file.read_i32::<LittleEndian>()?;
            let length = file.read_i32::<LittleEndian>()?;
            let version = file.read_i32::<LittleEndian>()?;
            let mut fourcc = [0u8; 4];
            file.read_exact(&mut fourcc)?;
            lumps.push(LumpHeader {
                offset,
                length,
                _version: version,
                _fourcc: fourcc,
            });
        }
        let map_revision = file.read_i32::<LittleEndian>()?;

        let pak_lump = lumps[LUMP_PAKFILE];
        let mut pak_bytes = Vec::new();
        if pak_lump.length > 0 && pak_lump.offset > 0 {
            file.seek(SeekFrom::Start(pak_lump.offset as u64))?;
            pak_bytes.resize(pak_lump.length as usize, 0);
            file.read_exact(&mut pak_bytes)?;
            // Handle LZMA-compressed BSP lump ("LZMA" header)
            if pak_bytes.len() > 17 && &pak_bytes[0..4] == b"LZMA" {
                let mut cur = Cursor::new(&pak_bytes[4..]);
                let actual_size = cur.read_u32::<LittleEndian>()? as usize;
                let _lzma_size = cur.read_u32::<LittleEndian>()?;
                let mut props_and_body = Vec::with_capacity(13 + pak_bytes.len() - 17);
                props_and_body.extend_from_slice(&pak_bytes[12..17]);
                props_and_body.write_u64::<LittleEndian>(actual_size as u64)?;
                props_and_body.extend_from_slice(&pak_bytes[17..]);
                let mut decompressed = Vec::with_capacity(actual_size);
                if lzma_rs::lzma_decompress(&mut Cursor::new(&props_and_body), &mut decompressed).is_ok() {
                    pak_bytes = decompressed;
                }
            }
        }

        let mut entries = BTreeMap::new();
        if !pak_bytes.is_empty() {
            let mut archive = ZipArchive::new(Cursor::new(&pak_bytes))?;
            for i in 0..archive.len() {
                let zf = archive.by_index_raw(i)?;
                if zf.is_dir() {
                    continue;
                }
                let clean = clean_entry_path(zf.name(), false);
                let mut entry = Entry::new();
                entry.length = zf.size();
                entry.crc32 = zf.crc32();
                entry.options = EntryOptions {
                    zip_compression_type: match zf.compression() {
                        CompressionMethod::Deflated => CompressionType::Deflate,
                        _ => CompressionType::NoCompress,
                    },
                    ..Default::default()
                };
                entries.insert(clean, entry);
            }
        }

        Ok(Self {
            path: path.to_path_buf(),
            bsp_version,
            map_revision,
            pak_bytes,
            entries,
        })
    }
}

impl PackFileBackend for BspPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Bsp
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
        if self.pak_bytes.is_empty() {
            return Err(VpkError::NotFound(clean_path.to_string()));
        }
        let mut archive = ZipArchive::new(Cursor::new(&self.pak_bytes))?;
        for i in 0..archive.len() {
            let mut zf = archive.by_index(i)?;
            if zf.is_dir() {
                continue;
            }
            if clean_entry_path(zf.name(), false) == clean_path {
                let mut buf = Vec::with_capacity(zf.size() as usize);
                zf.read_to_end(&mut buf)?;
                return Ok(buf);
            }
        }
        Err(VpkError::NotFound(clean_path.to_string()))
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH.union(Attribute::CRC32)
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("map.bsp");
        format!("{} | Version {} | Map Revision {}", name, self.bsp_version, self.map_revision)
    }

    fn bake(
        &mut self,
        output_dir_or_file: Option<&Path>,
        options: &BakeOptions,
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

        let mut existing_map = BTreeMap::new();
        if !self.pak_bytes.is_empty() {
            if let Ok(mut archive) = ZipArchive::new(Cursor::new(&self.pak_bytes)) {
                for i in 0..archive.len() {
                    if let Ok(mut zf) = archive.by_index(i) {
                        if !zf.is_dir() {
                            let cname = clean_entry_path(zf.name(), false);
                            let mut buf = Vec::new();
                            if zf.read_to_end(&mut buf).is_ok() {
                                existing_map.insert(cname, buf);
                            }
                        }
                    }
                }
            }
        }

        let total = self.entries.len();
        let mut new_pak = Vec::new();
        let mut new_entries = BTreeMap::new();
        {
            let mut writer = ZipWriter::new(Cursor::new(&mut new_pak));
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
                } else if let Some(d) = existing_map.get(path) {
                    d.clone()
                } else {
                    self.read_entry(path)?
                };
                let comp = match options.zip_compression_type_override {
                    CompressionType::NoOverride => entry.options.zip_compression_type,
                    other => other,
                };
                let method = match comp {
                    CompressionType::Deflate => CompressionMethod::Deflated,
                    _ => CompressionMethod::Stored,
                };
                let zopts = SimpleFileOptions::default().compression_method(method);
                writer.start_file(path, zopts)?;
                writer.write_all(&data)?;

                let mut ne = Entry::new();
                ne.length = data.len() as u64;
                ne.crc32 = crc32fast::hash(&data);
                ne.options = entry.options.clone();
                new_entries.insert(path.clone(), ne);
            }
            writer.finish()?;
        }

        // Read original BSP and replace Lump 40 cleanly at the end of the file
        let mut bsp_data = fs::read(&self.path)?;
        if bsp_data.len() < 8 + LUMP_COUNT * 16 + 4 {
            return Err(VpkError::InvalidFormat("Corrupt BSP header".into()));
        }

        // Append new pak lump at EOF (4-byte aligned) and update lump[40] header
        while bsp_data.len() % 4 != 0 {
            bsp_data.push(0);
        }
        let new_offset = bsp_data.len() as i32;
        let new_len = new_pak.len() as i32;
        bsp_data.extend_from_slice(&new_pak);

        let lump40_header_pos = 8 + LUMP_PAKFILE * 16;
        {
            let mut cur = Cursor::new(&mut bsp_data[lump40_header_pos..lump40_header_pos + 16]);
            cur.write_i32::<LittleEndian>(new_offset)?;
            cur.write_i32::<LittleEndian>(new_len)?;
        }

        if let Some(p) = target_path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        fs::write(&target_path, &bsp_data)?;
        self.path = target_path;
        self.pak_bytes = new_pak;
        self.entries = new_entries;
        Ok(())
    }
}
