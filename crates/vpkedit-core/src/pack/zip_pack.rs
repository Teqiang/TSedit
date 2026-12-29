use super::{
    clean_entry_path, Attribute, BakeOptions, CompressionType, Entry, EntryOptions,
    PackFileBackend, PackFileKind, Result, VpkError,
};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub struct ZipPack {
    path: PathBuf,
    kind: PackFileKind,
    entries: BTreeMap<String, Entry>,
}

impl ZipPack {
    pub fn create(path: &Path, kind: PackFileKind) -> Result<Self> {
        let mut pack = Self {
            path: path.to_path_buf(),
            kind,
            entries: BTreeMap::new(),
        };
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {})?;
        Ok(pack)
    }

    pub fn open(path: &Path, kind: PackFileKind) -> Result<Self> {
        let file = File::open(path)?;
        let mut archive = ZipArchive::new(file)?;
        let mut entries = BTreeMap::new();
        for i in 0..archive.len() {
            let zf = archive.by_index_raw(i)?;
            if zf.is_dir() {
                continue;
            }
            let clean = clean_entry_path(zf.name(), kind.is_case_sensitive());
            let mut entry = Entry::new();
            entry.length = zf.size();
            entry.crc32 = zf.crc32();
            entry.flags = match zf.compression() {
                CompressionMethod::Stored => 0,
                CompressionMethod::Deflated => 1,
                _ => 4,
            };
            entry.options = EntryOptions {
                zip_compression_type: match zf.compression() {
                    CompressionMethod::Stored => CompressionType::NoCompress,
                    CompressionMethod::Deflated => CompressionType::Deflate,
                    _ => CompressionType::Lzma,
                },
                ..Default::default()
            };
            entries.insert(clean, entry);
        }
        Ok(Self {
            path: path.to_path_buf(),
            kind,
            entries,
        })
    }
}

impl PackFileBackend for ZipPack {
    fn kind(&self) -> PackFileKind {
        self.kind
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
        let file = File::open(&self.path)?;
        let mut archive = ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut zf = archive.by_index(i)?;
            if zf.is_dir() {
                continue;
            }
            let candidate = clean_entry_path(zf.name(), self.is_case_sensitive());
            if candidate == clean_path {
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
        let name = self.path.file_name().and_then(|s| s.to_str()).unwrap_or("archive.zip");
        format!("{} | {}", name, self.kind.display_name())
    }

    fn entry_compression(&self, clean_path: &str) -> (CompressionType, i16) {
        self.entries
            .get(clean_path)
            .map(|e| (e.options.zip_compression_type, e.options.zip_compression_strength))
            .unwrap_or((CompressionType::NoCompress, 5))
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

        let total = self.entries.len();
        let mut payloads = Vec::with_capacity(total);
        // Load existing entries in one pass if archive already exists
        let existing_bytes = if self.path.exists() {
            Some(fs::read(&self.path)?)
        } else {
            None
        };
        let mut existing_map: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        if let Some(ref bytes) = existing_bytes {
            if let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) {
                for i in 0..archive.len() {
                    if let Ok(mut zf) = archive.by_index(i) {
                        if !zf.is_dir() {
                            let cname = clean_entry_path(zf.name(), self.is_case_sensitive());
                            let mut buf = Vec::new();
                            if zf.read_to_end(&mut buf).is_ok() {
                                existing_map.insert(cname, buf);
                            }
                        }
                    }
                }
            }
        }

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
            } else if let Some(existing) = existing_map.get(path) {
                existing.clone()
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
        let file = File::create(&target_path)?;
        let mut writer = ZipWriter::new(file);
        let mut new_entries = BTreeMap::new();

        for (path, data, opts) in payloads {
            let comp = match options.zip_compression_type_override {
                CompressionType::NoOverride => opts.zip_compression_type,
                other => other,
            };
            let method = match comp {
                CompressionType::Deflate => CompressionMethod::Deflated,
                _ => CompressionMethod::Stored,
            };
            let mut zopts = SimpleFileOptions::default().compression_method(method);
            if method != CompressionMethod::Stored {
                zopts = zopts.compression_level(Some(options.zip_compression_strength.clamp(0, 9) as i64));
            }
            writer.start_file(&path, zopts)?;
            writer.write_all(&data)?;

            let mut e = Entry::new();
            e.length = data.len() as u64;
            e.crc32 = crc32fast::hash(&data);
            e.options = opts;
            new_entries.insert(path, e);
        }
        writer.finish()?;

        self.path = target_path;
        self.entries = new_entries;
        Ok(())
    }
}
