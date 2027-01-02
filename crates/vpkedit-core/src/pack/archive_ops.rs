use crate::{crc32_hash, PackFile, Result};
use std::path::{Component, Path, PathBuf};

/// Options controlling archive extraction behavior in Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveExtractOptions {
    pub overwrite_existing: bool,
    pub preserve_hierarchy: bool,
    pub validate_crc32: bool,
}

impl Default for ArchiveExtractOptions {
    fn default() -> Self {
        Self {
            overwrite_existing: true,
            preserve_hierarchy: false,
            validate_crc32: false,
        }
    }
}

/// Summary produced after extracting entries, folders, or mixed selections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveExtractReport {
    pub extracted_files: usize,
    pub skipped_existing: usize,
    pub failed_files: usize,
    pub crc_mismatches: Vec<String>,
}

/// Summary of full-archive checksum validation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveIntegrityReport {
    pub total_entries: usize,
    pub checked_crc: usize,
    pub crc_mismatches: Vec<String>,
}

/// Sanitizes an entry path from any container so extraction cannot escape the target directory.
pub fn sanitize_archive_rel_path(raw: &str) -> PathBuf {
    let normalized = raw.replace('\\', "/");
    let mut out = PathBuf::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            continue;
        }
        // Reject Windows drive-letter segments such as "C:"
        if seg.len() == 2 && seg.as_bytes()[1] == b':' {
            continue;
        }
        let candidate = Path::new(seg);
        if let Some(Component::Normal(os_seg)) = candidate.components().next() {
            out.push(os_seg);
        }
    }
    out
}

fn extract_one_checked(
    pack: &PackFile,
    entry_path: &str,
    out_path: &Path,
    opts: ArchiveExtractOptions,
    report: &mut ArchiveExtractReport,
) {
    if !opts.overwrite_existing && out_path.exists() {
        report.skipped_existing += 1;
        return;
    }
    if let Some(parent) = out_path.parent() {
        if let Err(_) = std::fs::create_dir_all(parent) {
            report.failed_files += 1;
            return;
        }
    }
    let expected_crc = pack.find_entry(entry_path).map(|e| e.crc32).unwrap_or(0);
    match pack.read_entry(entry_path) {
        Ok(bytes) => {
            if opts.validate_crc32 && expected_crc != 0 && crc32_hash(&bytes) != expected_crc {
                report.crc_mismatches.push(entry_path.to_string());
            }
            match std::fs::write(out_path, &bytes) {
                Ok(()) => report.extracted_files += 1,
                Err(_) => report.failed_files += 1,
            }
        }
        Err(_) => report.failed_files += 1,
    }
}

/// Extracts a single archive entry to an explicit output file path using `ArchiveExtractOptions`.
pub fn extract_single_with_options(
    pack: &PackFile,
    entry_path: &str,
    dest_file: &Path,
    opts: ArchiveExtractOptions,
) -> Result<ArchiveExtractReport> {
    let mut report = ArchiveExtractReport::default();
    let clean = entry_path.trim_matches('/');
    extract_one_checked(pack, clean, dest_file, opts, &mut report);
    Ok(report)
}

/// Extracts either the whole archive (`dir == ""`) or a specific directory subtree into `dest_root`.
pub fn extract_directory_with_options(
    pack: &PackFile,
    dir: &str,
    dest_root: &Path,
    opts: ArchiveExtractOptions,
) -> Result<ArchiveExtractReport> {
    let mut report = ArchiveExtractReport::default();
    let clean_dir = dir.trim_matches('/');
    let prefix = if clean_dir.is_empty() {
        String::new()
    } else {
        format!("{clean_dir}/")
    };
    let parent_prefix = clean_dir
        .rsplit_once('/')
        .map(|(par, _)| format!("{par}/"))
        .unwrap_or_default();

    let children: Vec<String> = pack
        .entries()
        .keys()
        .filter(|k| prefix.is_empty() || k.starts_with(&prefix))
        .cloned()
        .collect();

    for child in children {
        let rel = if opts.preserve_hierarchy || clean_dir.is_empty() {
            child.as_str()
        } else if !parent_prefix.is_empty() {
            child.strip_prefix(&parent_prefix).unwrap_or(child.as_str())
        } else {
            child.as_str()
        };
        let safe_rel = sanitize_archive_rel_path(rel);
        if safe_rel.as_os_str().is_empty() {
            continue;
        }
        let out_path = dest_root.join(safe_rel);
        extract_one_checked(pack, &child, &out_path, opts, &mut report);
    }
    Ok(report)
}

/// Extracts a mixed list of selected files and folders into `dest_root`.
pub fn extract_selection_with_options(
    pack: &PackFile,
    targets: &[String],
    dest_root: &Path,
    opts: ArchiveExtractOptions,
) -> Result<ArchiveExtractReport> {
    let mut report = ArchiveExtractReport::default();
    let mut visited = std::collections::BTreeSet::new();

    for raw_target in targets {
        let clean = raw_target.trim_matches('/');
        if pack.find_entry(clean).is_some() {
            if !visited.insert(clean.to_string()) {
                continue;
            }
            let safe_rel = if opts.preserve_hierarchy {
                sanitize_archive_rel_path(clean)
            } else {
                let fname = Path::new(clean)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(clean);
                sanitize_archive_rel_path(fname)
            };
            if safe_rel.as_os_str().is_empty() {
                continue;
            }
            extract_one_checked(pack, clean, &dest_root.join(safe_rel), opts, &mut report);
        } else {
            let prefix = if clean.is_empty() {
                String::new()
            } else {
                format!("{clean}/")
            };
            let parent_prefix = clean
                .rsplit_once('/')
                .map(|(par, _)| format!("{par}/"))
                .unwrap_or_default();
            let children: Vec<String> = pack
                .entries()
                .keys()
                .filter(|k| prefix.is_empty() || k.starts_with(&prefix))
                .cloned()
                .collect();
            for child in children {
                if !visited.insert(child.clone()) {
                    continue;
                }
                let rel = if opts.preserve_hierarchy || clean.is_empty() {
                    child.as_str()
                } else if !parent_prefix.is_empty() {
                    child.strip_prefix(&parent_prefix).unwrap_or(child.as_str())
                } else {
                    child.as_str()
                };
                let safe_rel = sanitize_archive_rel_path(rel);
                if safe_rel.as_os_str().is_empty() {
                    continue;
                }
                extract_one_checked(pack, &child, &dest_root.join(safe_rel), opts, &mut report);
            }
        }
    }
    Ok(report)
}

/// Validates CRC32 checksums for all entries in a loaded archive.
pub fn verify_archive_integrity(pack: &PackFile) -> ArchiveIntegrityReport {
    let entries = pack.entries();
    let mut report = ArchiveIntegrityReport {
        total_entries: entries.len(),
        checked_crc: 0,
        crc_mismatches: Vec::new(),
    };
    for (path, entry) in entries {
        if entry.crc32 == 0 {
            continue;
        }
        report.checked_crc += 1;
        match pack.read_entry(path) {
            Ok(bytes) => {
                if crc32_hash(&bytes) != entry.crc32 {
                    report.crc_mismatches.push(path.clone());
                }
            }
            Err(_) => report.crc_mismatches.push(path.clone()),
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EntryOptions, PackFile};

    #[test]
    fn sanitize_blocks_path_traversal_and_drive_prefixes() {
        assert_eq!(
            sanitize_archive_rel_path("../../evil/./materials\\skin.vtf"),
            PathBuf::from("evil").join("materials").join("skin.vtf")
        );
        assert_eq!(
            sanitize_archive_rel_path("C:\\Windows\\System32\\cmd.exe"),
            PathBuf::from("Windows").join("System32").join("cmd.exe")
        );
    }

    #[test]
    fn extract_selection_honors_overwrite_hierarchy_and_crc() {
        let tmp = std::env::temp_dir().join("tsedit_archive_ops_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let vpk_path = tmp.join("test_pak.vpk");
        let mut pack = PackFile::new_neutral_vpk(2, true, &vpk_path.to_string_lossy());
        pack.add_entry_bytes("materials/sub/tex.vtf", b"VTFDATA".to_vec(), EntryOptions::default())
            .unwrap();
        pack.add_entry_bytes("models/rochelle.mdl", b"IDST".to_vec(), EntryOptions::default())
            .unwrap();

        let out_flat = tmp.join("flat");
        let flat_rep = extract_selection_with_options(
            &pack,
            &["materials/sub/tex.vtf".into(), "models/rochelle.mdl".into()],
            &out_flat,
            ArchiveExtractOptions {
                overwrite_existing: true,
                preserve_hierarchy: false,
                validate_crc32: true,
            },
        )
        .unwrap();
        assert_eq!(flat_rep.extracted_files, 2);
        assert!(out_flat.join("tex.vtf").is_file());
        assert!(out_flat.join("rochelle.mdl").is_file());
        assert!(flat_rep.crc_mismatches.is_empty());

        // Second pass with overwrite_existing = false skips existing files
        let skip_rep = extract_selection_with_options(
            &pack,
            &["materials/sub/tex.vtf".into()],
            &out_flat,
            ArchiveExtractOptions {
                overwrite_existing: false,
                preserve_hierarchy: false,
                validate_crc32: true,
            },
        )
        .unwrap();
        assert_eq!(skip_rep.skipped_existing, 1);
        assert_eq!(skip_rep.extracted_files, 0);

        // Preserve hierarchy places nested files under relative path
        let out_tree = tmp.join("tree");
        let tree_rep = extract_selection_with_options(
            &pack,
            &["materials/sub/tex.vtf".into()],
            &out_tree,
            ArchiveExtractOptions {
                overwrite_existing: true,
                preserve_hierarchy: true,
                validate_crc32: true,
            },
        )
        .unwrap();
        assert_eq!(tree_rep.extracted_files, 1);
        assert!(out_tree.join("materials").join("sub").join("tex.vtf").is_file());

        let integrity = verify_archive_integrity(&pack);
        assert_eq!(integrity.total_entries, 2);
        assert!(integrity.crc_mismatches.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
