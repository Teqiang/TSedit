use super::{
    clean_entry_path, Attribute, BakeOptions, Entry, EntryOptions, PackFileBackend, PackFileKind,
    Result, VPK_DEFAULT_CHUNK_SIZE, VPK_DIR_INDEX, VpkError,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use md5::{Digest, Md5};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::sha2::Sha256;
use rsa::signature::{RandomizedSigner, SignatureEncoding, Verifier};
use rsa::{RsaPrivateKey, RsaPublicKey};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const VPK_SIGNATURE: u32 = 0x55AA1234;
const FPX_SIGNATURE: u32 = 0x03341234;
const VPK_ENTRY_TERMINATOR: u16 = 0xFFFF;

#[derive(Debug, Clone)]
pub struct VpkPack {
    path: PathBuf,
    is_fpx: bool,
    version: u32,
    chunk_size: u32,
    single_file_default: bool,
    unsaved_neutral: bool,
    tree_size: u32,
    header_size: u64,
    file_data_section_size: u32,
    archive_md5_section_size: u32,
    other_md5_section_size: u32,
    signature_section_size: u32,
    entries: BTreeMap<String, Entry>,
    private_key_path: Option<PathBuf>,
}

impl VpkPack {
    pub fn new_neutral(
        path: PathBuf,
        version: u32,
        chunk_size: u32,
        is_fpx: bool,
        single_file_default: bool,
    ) -> Self {
        Self {
            path,
            is_fpx,
            version: if is_fpx { 10 } else { version.min(2) },
            chunk_size: if chunk_size == 0 {
                VPK_DEFAULT_CHUNK_SIZE
            } else {
                chunk_size
            },
            single_file_default,
            unsaved_neutral: true,
            tree_size: 0,
            header_size: 0,
            file_data_section_size: 0,
            archive_md5_section_size: 0,
            other_md5_section_size: 0,
            signature_section_size: 0,
            entries: BTreeMap::new(),
            private_key_path: None,
        }
    }

    pub fn create(path: &Path, version: u32, chunk_size: u32, is_fpx: bool) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            is_fpx,
            version: if is_fpx { 10 } else { version.min(2) },
            chunk_size: if chunk_size == 0 {
                VPK_DEFAULT_CHUNK_SIZE
            } else {
                chunk_size
            },
            single_file_default: false,
            unsaved_neutral: false,
            tree_size: 0,
            header_size: 0,
            file_data_section_size: 0,
            archive_md5_section_size: 0,
            other_md5_section_size: 0,
            signature_section_size: 0,
            entries: BTreeMap::new(),
            private_key_path: None,
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path, is_fpx: bool) -> Result<Self> {
        let mut file = File::open(path)?;
        let file_len = file.metadata()?.len();
        if file_len < 3 {
            return Err(VpkError::InvalidFormat("VPK file too small".into()));
        }

        let sig = file.read_u32::<LittleEndian>().unwrap_or(0);
        let (version, header_size, tree_size, file_data_sz, archive_md5_sz, other_md5_sz, sig_sz) =
            if (!is_fpx && sig == VPK_SIGNATURE) || (is_fpx && sig == FPX_SIGNATURE) {
                let ver = file.read_u32::<LittleEndian>()?;
                let tsz = file.read_u32::<LittleEndian>()?;
                if ver == 1 {
                    (1u32, 12u64, tsz, 0u32, 0u32, 0u32, 0u32)
                } else if ver == 2 || (is_fpx && ver == 10) {
                    let fds = file.read_u32::<LittleEndian>()?;
                    let ams = file.read_u32::<LittleEndian>()?;
                    let oms = file.read_u32::<LittleEndian>()?;
                    let ssz = file.read_u32::<LittleEndian>()?;
                    (ver, 28u64, tsz, fds, ams, oms, ssz)
                } else {
                    return Err(VpkError::Unsupported(format!("Unsupported VPK version {ver}")));
                }
            } else {
                // Version 0 VPK (headerless directory tree)
                file.seek(SeekFrom::Start(0))?;
                (0u32, 0u64, 0u32, 0u32, 0u32, 0u32, 0u32)
            };

        let mut entries = BTreeMap::new();
        let tree_start = header_size;
        file.seek(SeekFrom::Start(tree_start))?;

        loop {
            let ext = read_cstr(&mut file)?;
            if ext.is_empty() {
                break;
            }
            loop {
                let dir = read_cstr(&mut file)?;
                if dir.is_empty() {
                    break;
                }
                loop {
                    let name = read_cstr(&mut file)?;
                    if name.is_empty() {
                        break;
                    }
                    let crc32 = file.read_u32::<LittleEndian>()?;
                    let preload_bytes = file.read_u16::<LittleEndian>()?;
                    let archive_index = file.read_u16::<LittleEndian>()?;
                    let entry_offset = file.read_u32::<LittleEndian>()?;
                    let entry_length = file.read_u32::<LittleEndian>()?;
                    let terminator = file.read_u16::<LittleEndian>()?;
                    if terminator != VPK_ENTRY_TERMINATOR {
                        return Err(VpkError::InvalidFormat("Invalid VPK entry terminator".into()));
                    }

                    let mut preload = vec![0u8; preload_bytes as usize];
                    if preload_bytes > 0 {
                        file.read_exact(&mut preload)?;
                    }

                    let clean_dir = if dir == " " { "" } else { dir.as_str() };
                    let full_name = if ext == " " {
                        name
                    } else {
                        format!("{}.{}", name, ext)
                    };
                    let full_path = if clean_dir.is_empty() {
                        full_name
                    } else {
                        format!("{}/{}", clean_dir, full_name)
                    };
                    let clean_path = clean_entry_path(&full_path, false);

                    let mut entry = Entry::new();
                    entry.crc32 = crc32;
                    entry.archive_index = archive_index as u32;
                    entry.offset = entry_offset as u64;
                    entry.length = entry_length as u64 + preload_bytes as u64;
                    entry.extra_data = preload;
                    entry.options = EntryOptions {
                        vpk_preload_bytes: preload_bytes,
                        vpk_save_to_directory: archive_index == VPK_DIR_INDEX,
                        ..Default::default()
                    };
                    entries.insert(clean_path, entry);
                }
            }
        }

        let actual_tree_size = (file.stream_position()? - tree_start) as u32;

        Ok(Self {
            path: path.to_path_buf(),
            is_fpx,
            version,
            chunk_size: VPK_DEFAULT_CHUNK_SIZE,
            single_file_default: false,
            unsaved_neutral: false,
            tree_size: if tree_size == 0 { actual_tree_size } else { tree_size },
            header_size,
            file_data_section_size: file_data_sz,
            archive_md5_section_size: archive_md5_sz,
            other_md5_section_size: other_md5_sz,
            signature_section_size: sig_sz,
            entries,
            private_key_path: None,
        })
    }

    fn archive_path_for_index(&self, archive_index: u32) -> PathBuf {
        if archive_index == VPK_DIR_INDEX as u32 {
            return self.path.clone();
        }
        let ext = if self.is_fpx { "fpx" } else { "vpk" };
        let file_name = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archive");
        let base = if let Some(stripped) = file_name.strip_suffix(&format!("_dir.{ext}")) {
            stripped.to_string()
        } else if let Some(stripped) = file_name.strip_suffix(&format!(".{ext}")) {
            stripped.to_string()
        } else {
            file_name.to_string()
        };
        let parent = self.path.parent().unwrap_or_else(|| Path::new(""));
        parent.join(format!("{base}_{archive_index:03}.{ext}"))
    }
}

impl PackFileBackend for VpkPack {
    fn kind(&self) -> PackFileKind {
        if self.is_fpx {
            PackFileKind::Fpx
        } else {
            PackFileKind::Vpk
        }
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

        let mut out = Vec::with_capacity(entry.length as usize);
        out.extend_from_slice(&entry.extra_data);

        let body_len = entry.length.saturating_sub(entry.extra_data.len() as u64);
        if body_len > 0 {
            let archive_path = self.archive_path_for_index(entry.archive_index);
            let mut f = File::open(&archive_path)?;
            let seek_pos = if entry.archive_index == VPK_DIR_INDEX as u32 {
                self.header_size + self.tree_size as u64 + entry.offset
            } else {
                entry.offset
            };
            f.seek(SeekFrom::Start(seek_pos))?;
            let mut buf = vec![0u8; body_len as usize];
            f.read_exact(&mut buf)?;
            out.extend_from_slice(&buf);
        }
        Ok(out)
    }

    fn supported_attributes(&self) -> Attribute {
        Attribute::LENGTH
            .union(Attribute::CRC32)
            .union(Attribute::ARCHIVE_INDEX)
            .union(Attribute::VPK_PRELOADED_DATA)
    }

    fn status_summary(&self) -> String {
        let name = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archive.vpk");
        format!("{} | Version {}", name, self.version)
    }

    fn vpk_version(&self) -> Option<u32> {
        Some(self.version)
    }

    fn is_unsaved_neutral(&self) -> bool {
        self.unsaved_neutral
    }

    fn set_single_file_default(&mut self, single: bool) {
        self.single_file_default = single;
    }

    fn set_vpk_version(&mut self, version: u32) -> Result<()> {
        if !self.is_fpx {
            self.version = version.min(2);
        }
        Ok(())
    }

    fn chunk_size(&self) -> Option<u32> {
        Some(self.chunk_size)
    }

    fn set_chunk_size(&mut self, size: u32) {
        self.chunk_size = size.max(1024 * 1024);
    }

    fn has_pack_checksum(&self) -> bool {
        self.version == 2 && self.other_md5_section_size == 48
    }

    fn verify_pack_checksum(&self) -> bool {
        if !self.has_pack_checksum() {
            return false;
        }
        let Ok(data) = fs::read(&self.path) else {
            return false;
        };
        let tree_start = self.header_size as usize;
        let tree_end = tree_start + self.tree_size as usize;
        let archive_md5_start = tree_end + self.file_data_section_size as usize;
        let archive_md5_end = archive_md5_start + self.archive_md5_section_size as usize;
        let other_md5_start = archive_md5_end;
        let other_md5_end = other_md5_start + 48;
        if data.len() < other_md5_end {
            return false;
        }
        let tree_hash: [u8; 16] = Md5::digest(&data[tree_start..tree_end]).into();
        let arch_hash: [u8; 16] = Md5::digest(&data[archive_md5_start..archive_md5_end]).into();
        let expected_tree = &data[other_md5_start..other_md5_start + 16];
        let expected_arch = &data[other_md5_start + 16..other_md5_start + 32];
        tree_hash == expected_tree && arch_hash == expected_arch
    }

    fn has_signature(&self) -> bool {
        self.version == 2 && self.signature_section_size > 0
    }

    fn verify_signature(&self) -> bool {
        if !self.has_signature() {
            return false;
        }
        let Ok(data) = fs::read(&self.path) else {
            return false;
        };
        let sig_start = self.header_size as usize
            + self.tree_size as usize
            + self.file_data_section_size as usize
            + self.archive_md5_section_size as usize
            + self.other_md5_section_size as usize;
        let sig_end = sig_start + self.signature_section_size as usize;
        if data.len() < sig_end || self.signature_section_size < 8 {
            return false;
        }
        let mut cursor = Cursor::new(&data[sig_start..sig_end]);
        let Ok(pub_len) = cursor.read_u32::<LittleEndian>() else {
            return false;
        };
        if pub_len as usize + 8 > self.signature_section_size as usize {
            return false;
        }
        let mut pub_der = vec![0u8; pub_len as usize];
        if cursor.read_exact(&mut pub_der).is_err() {
            return false;
        }
        let Ok(sig_len) = cursor.read_u32::<LittleEndian>() else {
            return false;
        };
        let mut sig_bytes = vec![0u8; sig_len as usize];
        if cursor.read_exact(&mut sig_bytes).is_err() {
            return false;
        }
        let Ok(pub_key) = RsaPublicKey::from_public_key_der(&pub_der) else {
            return false;
        };
        let verifying_key = rsa::pkcs1v15::VerifyingKey::<Sha256>::new(pub_key);
        let Ok(signature) = rsa::pkcs1v15::Signature::try_from(sig_bytes.as_slice()) else {
            return false;
        };
        verifying_key.verify(&data[..sig_start], &signature).is_ok()
    }

    fn sign_with_key(&mut self, private_key_path: &Path) -> Result<()> {
        if self.version != 2 {
            return Err(VpkError::Unsupported("Signing is only supported for VPK v2".into()));
        }
        self.private_key_path = Some(private_key_path.to_path_buf());
        self.bake(None, &BakeOptions::default(), &mut |_, _, _| {})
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

        // Read all entry payloads before modifying files on disk
        let total = self.entries.len();
        let mut payloads: BTreeMap<String, (Vec<u8>, EntryOptions)> = BTreeMap::new();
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
            payloads.insert(path.clone(), (data, entry.options.clone()));
        }

        // Partition into directory-embedded and numbered chunks
        let mut chunk_files: Vec<Vec<u8>> = Vec::new();
        let mut dir_data: Vec<u8> = Vec::new();
        let mut new_entries = BTreeMap::new();

        // Group by (ext, dir, stem) for VPK tree ordering
        #[derive(Clone)]
        struct PreparedEntry {
            full_path: String,
            ext: String,
            dir: String,
            stem: String,
            crc32: u32,
            preload: Vec<u8>,
            archive_index: u16,
            offset: u32,
            body_len: u32,
            total_len: u64,
            opts: EntryOptions,
        }

        let mut prepared = Vec::with_capacity(payloads.len());
        let mut archive_md5_entries: Vec<(u32, u32, u32, [u8; 16])> = Vec::new();

        for (path, (data, opts)) in &payloads {
            let crc = crc32fast::hash(data);
            let preload_len = (opts.vpk_preload_bytes as usize).min(data.len());
            let preload = data[..preload_len].to_vec();
            let rest = &data[preload_len..];

            let (archive_index, offset) = if opts.vpk_save_to_directory || self.single_file_default || rest.is_empty() {
                let off = dir_data.len() as u32;
                dir_data.extend_from_slice(rest);
                (VPK_DIR_INDEX, off)
            } else {
                if chunk_files.is_empty()
                    || (chunk_files.last().unwrap().len() + rest.len() > self.chunk_size as usize
                        && !chunk_files.last().unwrap().is_empty())
                {
                    chunk_files.push(Vec::new());
                }
                let idx = (chunk_files.len() - 1) as u16;
                let buf = chunk_files.last_mut().unwrap();
                let off = buf.len() as u32;
                buf.extend_from_slice(rest);

                if options.vpk_generate_md5_entries && self.version == 2 {
                    let hash: [u8; 16] = Md5::digest(rest).into();
                    archive_md5_entries.push((idx as u32, off, rest.len() as u32, hash));
                }
                (idx, off)
            };

            let (dir, filename) = match path.rsplit_once('/') {
                Some((d, f)) => (d.to_string(), f.to_string()),
                None => (String::new(), path.clone()),
            };
            let (stem, ext) = match filename.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() => (s.to_string(), e.to_string()),
                _ => (filename, " ".to_string()),
            };
            let dir_str = if dir.is_empty() { " ".to_string() } else { dir };

            prepared.push(PreparedEntry {
                full_path: path.clone(),
                ext,
                dir: dir_str,
                stem,
                crc32: crc,
                preload,
                archive_index,
                offset,
                body_len: rest.len() as u32,
                total_len: data.len() as u64,
                opts: opts.clone(),
            });
        }

        // Write numbered chunk files
        self.path = target_path.clone();
        for (idx, chunk_bytes) in chunk_files.iter().enumerate() {
            let chunk_path = self.archive_path_for_index(idx as u32);
            if let Some(p) = chunk_path.parent() {
                if !p.as_os_str().is_empty() {
                    fs::create_dir_all(p)?;
                }
            }
            fs::write(chunk_path, chunk_bytes)?;
        }

        // Build VPK directory tree bytes
        let mut tree_map: BTreeMap<String, BTreeMap<String, Vec<&PreparedEntry>>> = BTreeMap::new();
        for item in &prepared {
            tree_map
                .entry(item.ext.clone())
                .or_default()
                .entry(item.dir.clone())
                .or_default()
                .push(item);
        }

        let mut tree_bytes = Vec::new();
        for (ext, dirs) in &tree_map {
            tree_bytes.extend_from_slice(ext.as_bytes());
            tree_bytes.push(0);
            for (dir, files) in dirs {
                tree_bytes.extend_from_slice(dir.as_bytes());
                tree_bytes.push(0);
                for item in files {
                    tree_bytes.extend_from_slice(item.stem.as_bytes());
                    tree_bytes.push(0);
                    tree_bytes.write_u32::<LittleEndian>(item.crc32)?;
                    tree_bytes.write_u16::<LittleEndian>(item.preload.len() as u16)?;
                    tree_bytes.write_u16::<LittleEndian>(item.archive_index)?;
                    tree_bytes.write_u32::<LittleEndian>(item.offset)?;
                    tree_bytes.write_u32::<LittleEndian>(item.body_len)?;
                    tree_bytes.write_u16::<LittleEndian>(VPK_ENTRY_TERMINATOR)?;
                    tree_bytes.extend_from_slice(&item.preload);

                    let mut e = Entry::new();
                    e.crc32 = item.crc32;
                    e.archive_index = item.archive_index as u32;
                    e.offset = item.offset as u64;
                    e.length = item.total_len;
                    e.extra_data = item.preload.clone();
                    e.options = item.opts.clone();
                    new_entries.insert(item.full_path.clone(), e);
                }
                tree_bytes.push(0);
            }
            tree_bytes.push(0);
        }
        tree_bytes.push(0);

        let header_size = match self.version {
            0 => 0u64,
            1 => 12u64,
            _ => 28u64,
        };
        let tree_size = tree_bytes.len() as u32;
        let file_data_section_size = dir_data.len() as u32;

        let mut archive_md5_bytes = Vec::new();
        for (idx, off, len, hash) in &archive_md5_entries {
            archive_md5_bytes.write_u32::<LittleEndian>(*idx)?;
            archive_md5_bytes.write_u32::<LittleEndian>(*off)?;
            archive_md5_bytes.write_u32::<LittleEndian>(*len)?;
            archive_md5_bytes.extend_from_slice(hash);
        }
        let archive_md5_section_size = archive_md5_bytes.len() as u32;
        let other_md5_section_size = if self.version == 2 { 48u32 } else { 0u32 };

        let mut pre_sig = Vec::new();
        if self.version > 0 {
            pre_sig.write_u32::<LittleEndian>(if self.is_fpx {
                FPX_SIGNATURE
            } else {
                VPK_SIGNATURE
            })?;
            pre_sig.write_u32::<LittleEndian>(self.version)?;
            pre_sig.write_u32::<LittleEndian>(tree_size)?;
            if self.version >= 2 {
                pre_sig.write_u32::<LittleEndian>(file_data_section_size)?;
                pre_sig.write_u32::<LittleEndian>(archive_md5_section_size)?;
                pre_sig.write_u32::<LittleEndian>(other_md5_section_size)?;
                pre_sig.write_u32::<LittleEndian>(0)?; // placeholder for signature_section_size
            }
        }
        pre_sig.extend_from_slice(&tree_bytes);
        pre_sig.extend_from_slice(&dir_data);

        if self.version == 2 {
            pre_sig.extend_from_slice(&archive_md5_bytes);
            let tree_md5: [u8; 16] = Md5::digest(&tree_bytes).into();
            let arch_md5: [u8; 16] = Md5::digest(&archive_md5_bytes).into();
            pre_sig.extend_from_slice(&tree_md5);
            pre_sig.extend_from_slice(&arch_md5);
            let whole_md5: [u8; 16] = Md5::digest(&pre_sig).into();
            pre_sig.extend_from_slice(&whole_md5);
        }

        let mut sig_section = Vec::new();
        if self.version == 2 {
            if let Some(ref key_path) = self.private_key_path {
                use rsa::traits::PublicKeyParts;
                let (priv_key, pub_key) = load_private_key(key_path)?;
                let pub_der = pub_key
                    .to_public_key_der()
                    .map_err(|e| VpkError::Crypto(e.to_string()))?;
                let expected_sig_len = 4 + pub_der.as_bytes().len() + 4 + priv_key.size();
                {
                    let mut cursor = Cursor::new(&mut pre_sig[24..28]);
                    cursor.write_u32::<LittleEndian>(expected_sig_len as u32)?;
                }

                let mut rng = rand::thread_rng();
                let signing_key = rsa::pkcs1v15::SigningKey::<Sha256>::new(priv_key);
                let signature = signing_key.sign_with_rng(&mut rng, &pre_sig);
                let sig_bytes = signature.to_vec();

                sig_section.write_u32::<LittleEndian>(pub_der.as_bytes().len() as u32)?;
                sig_section.extend_from_slice(pub_der.as_bytes());
                sig_section.write_u32::<LittleEndian>(sig_bytes.len() as u32)?;
                sig_section.extend_from_slice(&sig_bytes);

                let sig_len = sig_section.len() as u32;
                let mut cursor = Cursor::new(&mut pre_sig[24..28]);
                cursor.write_u32::<LittleEndian>(sig_len)?;
                self.signature_section_size = sig_len;
            } else {
                self.signature_section_size = 0;
            }
        }

        if let Some(p) = target_path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        let mut out_file = File::create(&target_path)?;
        out_file.write_all(&pre_sig)?;
        out_file.write_all(&sig_section)?;

        self.header_size = header_size;
        self.tree_size = tree_size;
        self.file_data_section_size = file_data_section_size;
        self.archive_md5_section_size = archive_md5_section_size;
        self.other_md5_section_size = other_md5_section_size;
        self.unsaved_neutral = false;
        self.entries = new_entries;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct VpkMergeReport {
    pub output_path: PathBuf,
    pub total_source_vpks: usize,
    pub total_written_entries: usize,
    pub overwritten_by_larger_count: usize,
    pub equal_size_copy_count: usize,
    pub copied_renames: Vec<(String, String)>,
}

fn with_copy_suffix(rel_path: &str, copy_idx: usize) -> String {
    let suffix = if copy_idx <= 1 {
        "_copy".to_string()
    } else {
        format!("_copy_{copy_idx}")
    };
    let (dir, fname) = match rel_path.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, rel_path),
    };
    let new_fname = match fname.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem}{suffix}.{ext}"),
        _ => format!("{fname}{suffix}"),
    };
    match dir {
        Some(d) => format!("{d}/{new_fname}"),
        None => new_fname,
    }
}

/// Merges multiple VPK files into `output_dir_vpk` (e.g. `pak01_dir.vpk`).
/// Collision resolution:
/// - Different sizes: only the largest entry wins and overwrites smaller entries.
/// - Identical sizes: the primary entry (earlier alphabetically by source VPK name) keeps
///   its path, and lower alphabetical duplicates are written alongside with `_copy` before extension.
pub fn merge_vpk_files(sources: &[PathBuf], output_dir_vpk: &Path) -> Result<VpkMergeReport> {
    use std::collections::HashSet;
    if sources.is_empty() {
        return Err(VpkError::InvalidFormat("No VPK files provided to merge".into()));
    }

    let mut opened: Vec<(String, VpkPack)> = Vec::with_capacity(sources.len());
    for src in sources {
        let pack = VpkPack::open(src, false)?;
        let src_name = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archive.vpk")
            .to_string();
        opened.push((src_name, pack));
    }

    #[derive(Clone)]
    struct Candidate {
        src_idx: usize,
        src_name: String,
        rel_path: String,
        length: u64,
        options: EntryOptions,
    }

    let mut grouped: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    for (src_idx, (src_name, pack)) in opened.iter().enumerate() {
        for (rel_path, entry) in pack.entries() {
            let norm = rel_path.to_ascii_lowercase();
            grouped.entry(norm).or_default().push(Candidate {
                src_idx,
                src_name: src_name.clone(),
                rel_path: rel_path.clone(),
                length: entry.length,
                options: EntryOptions {
                    vpk_save_to_directory: false,
                    ..entry.options.clone()
                },
            });
        }
    }

    let mut final_writes: Vec<(usize, String, String, EntryOptions)> = Vec::new();
    let mut occupied: HashSet<String> = HashSet::new();
    let mut overwritten_by_larger_count = 0usize;
    let mut equal_size_copy_count = 0usize;
    let mut copied_renames = Vec::new();

    // Reserve primary winners first so generated `_copy` paths never clobber another group's primary path
    let mut pending_dups: Vec<Candidate> = Vec::new();
    for (_norm, candidates) in grouped {
        let total = candidates.len();
        let max_len = candidates.iter().map(|c| c.length).max().unwrap_or(0);
        let mut winners: Vec<Candidate> = candidates
            .into_iter()
            .filter(|c| c.length == max_len)
            .collect();
        if total > winners.len() {
            overwritten_by_larger_count += total - winners.len();
        }
        winners.sort_by(|a, b| {
            a.src_name
                .to_ascii_lowercase()
                .cmp(&b.src_name.to_ascii_lowercase())
                .then_with(|| a.src_idx.cmp(&b.src_idx))
        });
        if let Some(first) = winners.first() {
            occupied.insert(first.rel_path.to_ascii_lowercase());
            final_writes.push((
                first.src_idx,
                first.rel_path.clone(),
                first.rel_path.clone(),
                first.options.clone(),
            ));
            for dup in winners.into_iter().skip(1) {
                pending_dups.push(dup);
            }
        }
    }

    for dup in pending_dups {
        let mut idx = 1usize;
        let mut candidate_out = with_copy_suffix(&dup.rel_path, idx);
        while !occupied.insert(candidate_out.to_ascii_lowercase()) {
            idx += 1;
            candidate_out = with_copy_suffix(&dup.rel_path, idx);
        }
        equal_size_copy_count += 1;
        copied_renames.push((dup.rel_path.clone(), candidate_out.clone()));
        final_writes.push((dup.src_idx, dup.rel_path, candidate_out, dup.options));
    }

    let mut out_vpk = VpkPack::create(output_dir_vpk, 2, VPK_DEFAULT_CHUNK_SIZE, false)?;
    for (src_idx, src_rel, dst_rel, opts) in &final_writes {
        let bytes = opened[*src_idx].1.read_entry(src_rel)?;
        let clean = clean_entry_path(dst_rel, false);
        let mut entry = super::Entry::new();
        entry.length = bytes.len() as u64;
        entry.crc32 = crc32fast::hash(&bytes);
        entry.unbaked = true;
        entry.unbaked_data = Some(bytes);
        entry.options = opts.clone();
        out_vpk.entries_mut().insert(clean, entry);
    }

    out_vpk.bake(
        None,
        &BakeOptions {
            vpk_generate_md5_entries: true,
            ..Default::default()
        },
        &mut |_, _, _| {},
    )?;

    Ok(VpkMergeReport {
        output_path: output_dir_vpk.to_path_buf(),
        total_source_vpks: sources.len(),
        total_written_entries: final_writes.len(),
        overwritten_by_larger_count,
        equal_size_copy_count,
        copied_renames,
    })
}

pub fn generate_keypair_files(base_path: &Path) -> Result<(PathBuf, PathBuf)> {
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, 2048).map_err(|e| VpkError::Crypto(e.to_string()))?;
    let pub_key = RsaPublicKey::from(&priv_key);

    let priv_der = priv_key
        .to_pkcs8_der()
        .map_err(|e| VpkError::Crypto(e.to_string()))?;
    let pub_der = pub_key
        .to_public_key_der()
        .map_err(|e| VpkError::Crypto(e.to_string()))?;

    let priv_hex = hex_encode(priv_der.as_bytes());
    let pub_hex = hex_encode(pub_der.as_bytes());

    let priv_vdf = format!(
        "\"privatekey\"\n{{\n\t\"type\"\t\"rsa\"\n\t\"rsa_private_key\"\t\"{priv_hex}\"\n\t\"rsa_public_key\"\t\"{pub_hex}\"\n}}\n"
    );
    let pub_vdf = format!(
        "\"publickey\"\n{{\n\t\"type\"\t\"rsa\"\n\t\"rsa_public_key\"\t\"{pub_hex}\"\n}}\n"
    );

    let raw_str = base_path.to_string_lossy();
    let base_trimmed = raw_str
        .strip_suffix(".privatekey.vdf")
        .or_else(|| raw_str.strip_suffix(".publickey.vdf"))
        .or_else(|| raw_str.strip_suffix(".vdf"))
        .unwrap_or(&raw_str);
    let priv_path = PathBuf::from(format!("{base_trimmed}.privatekey.vdf"));
    let pub_path = PathBuf::from(format!("{base_trimmed}.publickey.vdf"));
    if let Some(p) = priv_path.parent() {
        if !p.as_os_str().is_empty() {
            fs::create_dir_all(p)?;
        }
    }
    fs::write(&priv_path, priv_vdf)?;
    fs::write(&pub_path, pub_vdf)?;
    Ok((priv_path, pub_path))
}

fn load_private_key(path: &Path) -> Result<(RsaPrivateKey, RsaPublicKey)> {
    let text = fs::read_to_string(path)?;
    if text.contains("BEGIN PRIVATE KEY") || text.contains("BEGIN RSA PRIVATE KEY") {
        let priv_key = RsaPrivateKey::from_pkcs8_pem(&text)
            .map_err(|e| VpkError::Crypto(format!("PEM parse error: {e}")))?;
        let pub_key = RsaPublicKey::from(&priv_key);
        return Ok((priv_key, pub_key));
    }
    let kv = crate::kv1::KV1::parse(&text);
    if let Some(hex_priv) = kv.find_value("rsa_private_key") {
        let der = hex_decode(hex_priv)?;
        let priv_key = RsaPrivateKey::from_pkcs8_der(&der)
            .map_err(|e| VpkError::Crypto(format!("DER parse error: {e}")))?;
        let pub_key = RsaPublicKey::from(&priv_key);
        return Ok((priv_key, pub_key));
    }
    // Also check PEM line ending fallback
    let _ = LineEnding::LF;
    Err(VpkError::Crypto("Could not find RSA private key in file".into()))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode(hex: &str) -> Result<Vec<u8>> {
    let clean: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() % 2 != 0 {
        return Err(VpkError::Crypto("Odd hex length".into()));
    }
    (0..clean.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&clean[i..i + 2], 16)
                .map_err(|e| VpkError::Crypto(format!("Bad hex: {e}")))
        })
        .collect()
}

fn read_cstr<R: Read>(r: &mut R) -> Result<String> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if r.read(&mut byte)? == 0 {
            break;
        }
        if byte[0] == 0 {
            break;
        }
        buf.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

// Vampire: The Masquerade - Bloodlines VPK (pack000.vpk)
#[derive(Debug, Clone)]
pub struct VpkVtmbPack {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

pub fn is_vtmb_vpk(path: &Path) -> Result<bool> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if len < 9 {
        return Ok(false);
    }
    let magic = file.read_u32::<LittleEndian>()?;
    if magic == VPK_SIGNATURE {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-9))?;
    let entry_count = file.read_u32::<LittleEndian>()?;
    let dir_offset = file.read_u32::<LittleEndian>()?;
    let vpk_type = file.read_u8()?;
    Ok(vpk_type == 0 && (dir_offset as u64) < len && (entry_count as u64) < 2_000_000)
}

impl VpkVtmbPack {
    pub fn create(path: &Path) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::End(-9))?;
        let entry_count = file.read_u32::<LittleEndian>()?;
        let dir_offset = file.read_u32::<LittleEndian>()?;
        file.seek(SeekFrom::Start(dir_offset as u64))?;

        let mut entries = BTreeMap::new();
        for _ in 0..entry_count {
            let name_len = file.read_u32::<LittleEndian>()? as usize;
            let mut name_buf = vec![0u8; name_len];
            file.read_exact(&mut name_buf)?;
            let offset = file.read_u32::<LittleEndian>()?;
            let length = file.read_u32::<LittleEndian>()?;
            let clean = clean_entry_path(&String::from_utf8_lossy(&name_buf), false);
            let mut entry = Entry::new();
            entry.offset = offset as u64;
            entry.length = length as u64;
            entries.insert(clean, entry);
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
}

impl PackFileBackend for VpkVtmbPack {
    fn kind(&self) -> PackFileKind {
        PackFileKind::VpkVtmb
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
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("pack000.vpk");
        format!("{name} | VPK (V:TMB)")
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
        let mut new_entries = BTreeMap::new();
        let mut dir_records = Vec::new();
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
        for (path, offset, len) in &dir_records {
            out.write_u32::<LittleEndian>(path.len() as u32)?;
            out.write_all(path.as_bytes())?;
            out.write_u32::<LittleEndian>(*offset)?;
            out.write_u32::<LittleEndian>(*len)?;
        }
        out.write_u32::<LittleEndian>(dir_records.len() as u32)?;
        out.write_u32::<LittleEndian>(dir_offset)?;
        out.write_u8(0)?;

        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}
