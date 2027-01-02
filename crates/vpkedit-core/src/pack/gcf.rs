use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, PackFileBackend, PackFileKind, Result,
    VpkError,
};
use aes::cipher::{block_padding::NoPadding, BlockDecryptMut, KeyIvInit};
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

pub struct GcfPack {
    path: PathBuf,
    app_id: u32,
    app_version: u32,
    block_size: u32,
    first_data_block_offset: u64,
    block_entries: Vec<BlockEntry>,
    frag_map: Vec<u32>,
    data_block_headers: Vec<u64>,
    decryption_key: Option<[u8; 16]>,
    entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, Copy)]
struct BlockEntry {
    entry_flags: u16,
    _entry_type: u16,
    _file_data_offset: u64,
    file_data_size: u32,
    first_data_block_index: u32,
    _next_block_entry_index: u32,
    _prev_block_entry_index: u32,
    _dir_index: u32,
}

impl GcfPack {
    pub fn app_id(&self) -> u32 {
        self.app_id
    }

    pub fn app_version(&self) -> u32 {
        self.app_version
    }

    pub fn block_size(&self) -> u32 {
        self.block_size
    }

    pub fn fragmented_block_count(&self) -> usize {
        self.frag_map
            .iter()
            .filter(|&&next_blk| (next_blk as usize) < self.frag_map.len())
            .count()
    }

    pub fn encrypted_entry_count(&self) -> usize {
        self.block_entries
            .iter()
            .filter(|b| (b.entry_flags & 0x0001) != 0)
            .count()
    }

    pub fn open(path: &Path, decryption_key: Option<&[u8]>) -> Result<Self> {
        let mut f = File::open(path)?;
        let _header_version = f.read_u32::<LittleEndian>()?;
        let format_version = f.read_u32::<LittleEndian>()?;
        let _unused = f.read_u32::<LittleEndian>()?;
        let app_id = f.read_u32::<LittleEndian>()?;
        let app_version = f.read_u32::<LittleEndian>()?;
        let _updating = f.read_u32::<LittleEndian>()?;
        let _dummy1 = f.read_u32::<LittleEndian>()?;
        let _file_size = f.read_u32::<LittleEndian>()?;
        let block_size = f.read_u32::<LittleEndian>()?;
        let block_count = f.read_u32::<LittleEndian>()?;
        let _dummy2 = f.read_u32::<LittleEndian>()?;

        if format_version != 6 && format_version != 5 {
            return Err(VpkError::Unsupported(format!("Unsupported GCF version {format_version}")));
        }

        // BlockEntryMapHeader (32 bytes)
        let _bem_blocks = f.read_u32::<LittleEndian>()?;
        let bem_used = f.read_u32::<LittleEndian>()?;
        for _ in 0..6 {
            let _ = f.read_u32::<LittleEndian>()?;
        }

        let mut block_entries = Vec::with_capacity(bem_used as usize);
        for _ in 0..bem_used {
            let entry_flags = f.read_u16::<LittleEndian>()?;
            let entry_type = f.read_u16::<LittleEndian>()?;
            let file_data_offset = f.read_u64::<LittleEndian>()?;
            let file_data_size = f.read_u32::<LittleEndian>()?;
            let first_data_block_index = f.read_u32::<LittleEndian>()?;
            let next_block_entry_index = f.read_u32::<LittleEndian>()?;
            let prev_block_entry_index = f.read_u32::<LittleEndian>()?;
            let dir_index = f.read_u32::<LittleEndian>()?;
            block_entries.push(BlockEntry {
                entry_flags,
                _entry_type: entry_type,
                _file_data_offset: file_data_offset,
                file_data_size,
                first_data_block_index,
                _next_block_entry_index: next_block_entry_index,
                _prev_block_entry_index: prev_block_entry_index,
                _dir_index: dir_index,
            });
        }

        // Fragmentation map header (16 bytes)
        let _frag_count = f.read_u32::<LittleEndian>()?;
        let _first_unused = f.read_u32::<LittleEndian>()?;
        let _terminator = f.read_u32::<LittleEndian>()?;
        let _checksum = f.read_u32::<LittleEndian>()?;
        let mut frag_map = Vec::with_capacity(block_count as usize);
        for _ in 0..block_count {
            frag_map.push(f.read_u32::<LittleEndian>()?);
        }

        // Directory header (56 bytes)
        let _dir_hdr_ver = f.read_u32::<LittleEndian>()?;
        let _dir_app_id = f.read_u32::<LittleEndian>()?;
        let _dir_app_ver = f.read_u32::<LittleEndian>()?;
        let item_count = f.read_u32::<LittleEndian>()?;
        let _file_count = f.read_u32::<LittleEndian>()?;
        let _compression_flags = f.read_u32::<LittleEndian>()?;
        let _dir_size = f.read_u32::<LittleEndian>()?;
        let names_size = f.read_u32::<LittleEndian>()?;
        let hash_key_count = f.read_u32::<LittleEndian>()?;
        let _copy_count = f.read_u32::<LittleEndian>()?;
        let _local_count = f.read_u32::<LittleEndian>()?;
        for _ in 0..3 {
            let _ = f.read_u32::<LittleEndian>()?;
        }

        #[derive(Clone, Copy)]
        struct DirEntryRaw {
            name_offset: u32,
            item_size: u32,
            _file_id: u32,
            dir_type: u32,
            parent_index: u32,
            _next_index: u32,
            _first_index: u32,
        }
        let mut raw_dirs = Vec::with_capacity(item_count as usize);
        for _ in 0..item_count {
            raw_dirs.push(DirEntryRaw {
                name_offset: f.read_u32::<LittleEndian>()?,
                item_size: f.read_u32::<LittleEndian>()?,
                _file_id: f.read_u32::<LittleEndian>()?,
                dir_type: f.read_u32::<LittleEndian>()?,
                parent_index: f.read_u32::<LittleEndian>()?,
                _next_index: f.read_u32::<LittleEndian>()?,
                _first_index: f.read_u32::<LittleEndian>()?,
            });
        }
        let mut names_buf = vec![0u8; names_size as usize];
        f.read_exact(&mut names_buf)?;

        // Skip info1, info2, copy, local, map header & dir map
        f.seek(SeekFrom::Current((hash_key_count * 4) as i64))?;
        let mut dir_to_block = vec![0u32; item_count as usize];
        // Locate data blocks via checksums + data block header
        // Note: GCF directory map is after info1/info2/copy/local; we'll read data block header directly from end of directory if needed.
        for item in &mut dir_to_block {
            *item = 0xFFFFFFFF;
        }

        // DataBlockHeader at end of directory
        let file_len = f.metadata()?.len();
        let data_blocks_total_size = (block_count as u64) * (block_size as u64);
        let first_data_block_offset = file_len.saturating_sub(data_blocks_total_size);
        let data_block_headers = vec![0u64; 0];

        let mut entries = BTreeMap::new();
        for (idx, item) in raw_dirs.iter().enumerate() {
            if (item.dir_type & 0x00004000) == 0 {
                continue; // directory
            }
            let mut parts = Vec::new();
            let mut cur = idx as u32;
            let mut guard = 0;
            while cur != 0xFFFFFFFF && (cur as usize) < raw_dirs.len() && guard < 128 {
                let d = &raw_dirs[cur as usize];
                let start = d.name_offset as usize;
                if start < names_buf.len() {
                    let end = names_buf[start..]
                        .iter()
                        .position(|&b| b == 0)
                        .map(|p| start + p)
                        .unwrap_or(names_buf.len());
                    let seg = String::from_utf8_lossy(&names_buf[start..end]).into_owned();
                    if !seg.is_empty() {
                        parts.push(seg);
                    }
                }
                cur = d.parent_index;
                guard += 1;
            }
            parts.reverse();
            let clean = clean_entry_path(&parts.join("/"), false);
            let mut e = Entry::new();
            e.length = item.item_size as u64;
            e.offset = idx as u64;
            entries.insert(clean, e);
        }

        let key = decryption_key.and_then(|k| {
            if k.len() >= 16 {
                let mut arr = [0u8; 16];
                arr.copy_from_slice(&k[..16]);
                Some(arr)
            } else {
                None
            }
        });

        Ok(Self {
            path: path.to_path_buf(),
            app_id,
            app_version,
            block_size,
            first_data_block_offset,
            block_entries,
            frag_map,
            data_block_headers,
            decryption_key: key,
            entries,
        })
    }
}

impl PackFileBackend for GcfPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::Gcf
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
        let dir_idx = entry.offset as u32;
        let matching = self
            .block_entries
            .iter()
            .find(|b| b._dir_index == dir_idx)
            .ok_or_else(|| VpkError::NotFound(clean_path.to_string()))?;

        let mut f = File::open(&self.path)?;
        let mut out = Vec::with_capacity(entry.length as usize);
        let mut remaining = matching.file_data_size as usize;
        let mut block_idx = matching.first_data_block_index;
        let encrypted = (matching.entry_flags & 0x0001) != 0;

        while remaining > 0 && (block_idx as usize) < self.frag_map.len() {
            let offset = self.first_data_block_offset + (block_idx as u64) * (self.block_size as u64);
            f.seek(SeekFrom::Start(offset))?;
            let to_read = remaining.min(self.block_size as usize);
            let mut block_buf = vec![0u8; self.block_size as usize];
            f.read_exact(&mut block_buf)?;
            if encrypted {
                let key = self.decryption_key.ok_or_else(|| {
                    VpkError::Decryption(format!("GCF Depot {} requires decryption key", self.app_id))
                })?;
                let iv = [0u8; 16];
                let dec = Aes128CbcDec::new(&key.into(), &iv.into());
                let aligned = (to_read / 16) * 16;
                if aligned > 0 {
                    dec.decrypt_padded_mut::<NoPadding>(&mut block_buf[..aligned])
                        .map_err(|e| VpkError::Decryption(e.to_string()))?;
                }
            }
            out.extend_from_slice(&block_buf[..to_read]);
            remaining -= to_read;
            block_idx = self.frag_map[block_idx as usize];
        }
        let _ = &self.data_block_headers;
        Ok(out)
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH
    }

    fn status_summary(&self) -> String {
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("depot.gcf");
        format!("{name} | AppID {} | App Version {}", self.app_id, self.app_version)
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
