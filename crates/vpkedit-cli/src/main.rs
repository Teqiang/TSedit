#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit CLI supports Windows (7/10/11) and Linux.");

use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use vpkedit_core::pack::vpk::generate_keypair_files;
use vpkedit_core::{
    BakeOptions, CompressionType, EntryOptions, PackFile, PackFileKind, VPK_MAX_PRELOAD_BYTES,
};

#[derive(Parser, Debug)]
#[command(
    name = "tseditcli",
    version,
    about = "TSedit CLI by Teqiang — Create, read, extract, verify, sign, and edit Source & pack archives"
)]
struct Cli {
    /// Directory / @response file to pack, existing pack file, or keypair name
    path: String,

    /// Output pack file, directory, or file path
    #[arg(short = 'o', long = "output")]
    output: Option<PathBuf>,

    /// Output pack file type when packing
    #[arg(
        short = 't',
        long = "type",
        default_value = "vpk",
        value_parser = ["bmz", "fgp", "fpx", "pak", "pck", "vpk_vtmb", "vpk", "wad3", "zip"]
    )]
    pack_type: String,

    /// Hide progress bars
    #[arg(long = "no-progress")]
    no_progress: bool,

    /// Version of PCK/VPK (0, 1, 2)
    #[arg(short = 'v', long = "version", default_value_t = 2)]
    vpk_version: u32,

    /// Chunk size in MB for multi-chunk VPK/FPX
    #[arg(short = 'c', long = "chunksize", default_value_t = 200)]
    chunksize: u32,

    /// Compression method (none, deflate, bzip2, lzma, zstd, xz)
    #[arg(short = 'm', long = "compression-method", default_value = "none")]
    compression_method: String,

    /// Compression level (0..9)
    #[arg(short = 'x', long = "compression-level", default_value_t = 5)]
    compression_level: i16,

    /// Generate MD5 hashes for VPK v2 entries
    #[arg(long = "gen-md5-entries")]
    gen_md5_entries: bool,

    /// Add file: --add-file <LOCAL_PATH> <ENTRY_PATH>
    #[arg(long = "add-file", num_args = 2)]
    add_file: Vec<String>,

    /// Add directory: --add-dir <LOCAL_DIR> <ENTRY_DIR>
    #[arg(long = "add-dir", num_args = 2)]
    add_dir: Vec<String>,

    /// Remove file from pack
    #[arg(long = "remove-file")]
    remove_file: Vec<String>,

    /// Remove directory from pack
    #[arg(long = "remove-dir")]
    remove_dir: Vec<String>,

    /// Extensions or filenames to preload into directory VPK
    #[arg(short = 'p', long = "preload", default_values_t = vec!["vmt".to_string()], num_args = 0..)]
    preload: Vec<String>,

    /// Pack all files into a single VPK/FPX file
    #[arg(short = 's', long = "single-file")]
    single_file: bool,

    /// Extract path ('/' = all, 'dir/' = directory, 'file' = single file)
    #[arg(short = 'e', long = "extract")]
    extract: Option<String>,

    /// Generate public/private RSA keypair files
    #[arg(long = "gen-keypair")]
    gen_keypair: bool,

    /// Print file tree of the pack file
    #[arg(long = "file-tree")]
    file_tree: bool,

    /// Sign VPK v2 using private key file
    #[arg(short = 'k', long = "sign")]
    sign: Option<PathBuf>,

    /// Verify checksums (files, overall, all)
    #[arg(long = "verify-checksums", value_parser = ["files", "overall", "all"])]
    verify_checksums: Option<String>,

    /// Verify VPK signature
    #[arg(long = "verify-signature")]
    verify_signature: bool,

    /// Hex decryption key for encrypted GCF depots
    #[arg(long = "decryption-key")]
    decryption_key: Option<String>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let input_str = cli.path.trim_end_matches(['/', '\\']);
    let input_path = Path::new(input_str);

    let key_bytes = cli.decryption_key.as_deref().map(decode_hex);

    if cli.gen_keypair {
        let (priv_p, pub_p) = generate_keypair_files(input_path)?;
        println!(
            "Generated private/public key files:\n  {}\n  {}",
            priv_p.display(),
            pub_p.display()
        );
        return Ok(());
    }

    if input_path.is_dir() || (input_str.starts_with('@') && Path::new(&input_str[1..]).is_file()) {
        pack_mode(&cli, input_str)?;
        return Ok(());
    }

    if !input_path.exists() {
        return Err(format!("Given path \"{}\" does not exist!", input_path.display()).into());
    }

    let mut did_action = false;

    if let Some(ref ext_target) = cli.extract {
        did_action = true;
        let pack = PackFile::open(input_path, key_bytes.as_deref())?;
        if ext_target == "/" {
            let out_dir = cli
                .output
                .clone()
                .unwrap_or_else(|| input_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
            pack.extract_all(&out_dir)?;
            println!("Extracted pack file contents under \"{}\".", out_dir.display());
        } else if ext_target.ends_with('/') {
            let out_dir = cli
                .output
                .clone()
                .unwrap_or_else(|| input_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
            pack.extract_directory(ext_target, &out_dir)?;
            println!("Extracted directory under \"{}\".", out_dir.display());
        } else {
            let out_file = cli.output.clone().unwrap_or_else(|| {
                let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
                let fname = Path::new(ext_target).file_name().unwrap_or_default();
                parent.join(fname)
            });
            pack.extract_entry(ext_target, &out_file)?;
            println!("Extracted \"{}\" to \"{}\".", ext_target, out_file.display());
        }
    }

    if cli.file_tree {
        did_action = true;
        let pack = PackFile::open(input_path, key_bytes.as_deref())?;
        print_tree(&pack);
    }

    if !cli.add_file.is_empty()
        || !cli.add_dir.is_empty()
        || !cli.remove_file.is_empty()
        || !cli.remove_dir.is_empty()
    {
        did_action = true;
        let mut pack = PackFile::open(input_path, key_bytes.as_deref())?;
        for path in &cli.remove_file {
            pack.remove_entry(path)?;
            println!("Removed file \"{path}\".");
        }
        for dir in &cli.remove_dir {
            pack.remove_directory(dir)?;
            println!("Removed directory \"{dir}\".");
        }
        for pair in cli.add_file.chunks_exact(2) {
            pack.add_entry_file(&pair[1], Path::new(&pair[0]), EntryOptions::default())?;
            println!("Added \"{}\" at \"{}\".", pair[0], pair[1]);
        }
        for pair in cli.add_dir.chunks_exact(2) {
            pack.add_directory(&pair[1], Path::new(&pair[0]), |_| EntryOptions::default())?;
            println!("Added dir \"{}\" at \"{}\".", pair[0], pair[1]);
        }
        let bake_opts = BakeOptions {
            zip_compression_type_override: CompressionType::from_cli_str(&cli.compression_method),
            zip_compression_strength: cli.compression_level,
            vpk_generate_md5_entries: cli.gen_md5_entries,
        };
        pack.bake(cli.output.as_deref(), &bake_opts, &mut |_, _, _| {})?;
        println!("Saved changes.");
    }

    if let Some(ref key_path) = cli.sign {
        did_action = true;
        let mut pack = PackFile::open(input_path, key_bytes.as_deref())?;
        pack.sign_with_key(key_path)?;
        println!("Signed VPK using \"{}\".", key_path.display());
    }

    if cli.verify_checksums.is_some() || cli.verify_signature {
        did_action = true;
        let pack = PackFile::open(input_path, key_bytes.as_deref())?;
        verify_pack(&pack, cli.verify_checksums.as_deref(), cli.verify_signature);
    }

    if !did_action {
        return Err("No action taken! Add arguments such as --extract, --file-tree, or --verify-checksums.".into());
    }
    Ok(())
}

fn pack_mode(cli: &Cli, input_str: &str) -> Result<(), Box<dyn std::error::Error>> {
    let kind = match cli.pack_type.as_str() {
        "bmz" => PackFileKind::Bmz,
        "fgp" => PackFileKind::Fgp,
        "fpx" => PackFileKind::Fpx,
        "pak" => PackFileKind::Pak,
        "pck" => PackFileKind::Pck,
        "vpk_vtmb" => PackFileKind::VpkVtmb,
        "wad3" => PackFileKind::Wad3,
        "zip" => PackFileKind::Zip,
        _ => PackFileKind::Vpk,
    };

    let (response_path, base_input) = if let Some(resp) = input_str.strip_prefix('@') {
        let stem = Path::new(resp).with_extension("");
        (Some(PathBuf::from(resp)), stem)
    } else {
        (None, PathBuf::from(input_str))
    };

    let ext = kind.extension();
    let output_path = if let Some(ref o) = cli.output {
        o.clone()
    } else {
        let s = base_input.to_string_lossy();
        if matches!(kind, PackFileKind::Vpk | PackFileKind::Fpx) && !cli.single_file && !s.ends_with("_dir") {
            PathBuf::from(format!("{s}_dir{ext}"))
        } else {
            PathBuf::from(format!("{s}{ext}"))
        }
    };

    let chunk_bytes = cli.chunksize.saturating_mul(1024 * 1024);
    let mut pack = PackFile::create(&output_path, kind, cli.vpk_version, chunk_bytes)?;
    let comp = CompressionType::from_cli_str(&cli.compression_method);

    let make_opts = |entry_path: &str| -> EntryOptions {
        let preload = cli.preload.iter().any(|p| {
            let fname = Path::new(entry_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let ext = Path::new(entry_path)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            fname.eq_ignore_ascii_case(p) || ext.eq_ignore_ascii_case(p.trim_start_matches('.'))
        });
        EntryOptions {
            zip_compression_type: comp,
            zip_compression_strength: cli.compression_level,
            vpk_preload_bytes: if preload { VPK_MAX_PRELOAD_BYTES } else { 0 },
            vpk_save_to_directory: cli.single_file,
        }
    };

    if let Some(resp) = response_path {
        let parent = resp.parent().unwrap_or_else(|| Path::new("."));
        let text = fs::read_to_string(&resp)?;
        for line in text.lines() {
            let clean = line.trim().replace('\\', "/");
            if clean.is_empty() {
                continue;
            }
            let src = parent.join(&clean);
            if src.is_file() {
                let opts = make_opts(&clean);
                pack.add_entry_file(&clean, &src, opts)?;
            } else if src.is_dir() {
                pack.add_directory(&clean, &src, make_opts)?;
            }
        }
    } else {
        pack.add_directory("", &base_input, make_opts)?;
    }

    let pb = if !cli.no_progress {
        let bar = ProgressBar::new(pack.entry_count() as u64);
        bar.set_style(
            ProgressStyle::default_bar()
                .template("[{bar:40}] {pos}/{len} {msg}")
                .unwrap(),
        );
        Some(bar)
    } else {
        None
    };

    let bake_opts = BakeOptions {
        zip_compression_type_override: comp,
        zip_compression_strength: cli.compression_level,
        vpk_generate_md5_entries: cli.gen_md5_entries,
    };
    pack.bake(None, &bake_opts, &mut |name, pos, _| {
        if let Some(ref b) = pb {
            b.set_position(pos as u64);
            b.set_message(name.to_string());
        }
    })?;
    if let Some(b) = pb {
        b.finish_with_message("Done");
    }

    if cli.file_tree {
        print_tree(&pack);
    }
    if let Some(ref key_path) = cli.sign {
        pack.sign_with_key(key_path)?;
    }
    if cli.verify_checksums.is_some() || cli.verify_signature {
        verify_pack(&pack, cli.verify_checksums.as_deref(), cli.verify_signature);
    }
    println!("Successfully created pack file at \"{}\".", pack.file_path().display());
    Ok(())
}

fn verify_pack(pack: &PackFile, checksums: Option<&str>, sig: bool) {
    if let Some(mode) = checksums {
        if mode == "all" || mode == "overall" {
            if !pack.has_pack_checksum() {
                println!("This pack file has no overall checksum(s).");
            } else if pack.verify_pack_checksum() {
                println!("Overall pack file checksums match their expected values.");
            } else {
                eprintln!("One or more pack file overall checksums do NOT match!");
            }
        }
        if mode == "all" || mode == "files" {
            if !pack.has_entry_checksums() {
                println!("This pack file format does not store checksums per file.");
            } else {
                let bad = pack.verify_entry_checksums();
                if bad.is_empty() {
                    println!("All file checksums match their expected values.");
                } else {
                    eprintln!("Some file checksums failed validation:");
                    for b in bad {
                        eprintln!("  {b}");
                    }
                }
            }
        }
    }
    if sig {
        if !pack.has_signature() {
            println!("Pack file does not have a signature.");
        } else if pack.verify_signature() {
            println!("Pack file signature is valid.");
        } else {
            eprintln!("Pack file signature is INVALID!");
        }
    }
}

#[derive(Default)]
struct TreeNode {
    children: BTreeMap<String, TreeNode>,
}

fn print_tree(pack: &PackFile) {
    let mut root = TreeNode::default();
    for path in pack.entries().keys() {
        let mut cur = &mut root;
        for part in path.split('/') {
            cur = cur.children.entry(part.to_string()).or_default();
        }
    }
    println!("{}", pack.truncated_filename());
    print_node(&root, "");
}

fn print_node(node: &TreeNode, prefix: &str) {
    let len = node.children.len();
    for (i, (name, child)) in node.children.iter().enumerate() {
        let last = i + 1 == len;
        let branch = if last { "└── " } else { "├── " };
        println!("{prefix}{branch}{name}");
        if !child.children.is_empty() {
            let next_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            print_node(child, &next_prefix);
        }
    }
}

fn decode_hex(hex: &str) -> Vec<u8> {
    let clean: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut bytes: Vec<u8> = (0..clean.len() / 2)
        .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
        .collect();
    bytes.resize(16, 0);
    bytes
}
