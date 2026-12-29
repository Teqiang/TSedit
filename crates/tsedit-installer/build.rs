#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit Installer supports Windows (7/10/11) and Linux.");

fn main() {
    use flate2::{write::GzEncoder, Compression};
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::Path;

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let workspace_root = Path::new(&manifest_dir).parent().unwrap().parent().unwrap();
    let release_dir = workspace_root.join("target").join("release");
    let out_dir_str = std::env::var("OUT_DIR").unwrap();
    let out_dir = Path::new(&out_dir_str);

    let targets = if cfg!(windows) {
        [("tsedit.exe", "tsedit.exe.gz"), ("tseditcli.exe", "tseditcli.exe.gz")]
    } else {
        [("tsedit", "tsedit.exe.gz"), ("tseditcli", "tseditcli.exe.gz")]
    };

    for (src_name, dst_name) in targets {
        let src_path = release_dir.join(src_name);
        println!("cargo:rerun-if-changed={}", src_path.display());
        let dst_path = out_dir.join(dst_name);
        if src_path.is_file() {
            if let Ok(bytes) = fs::read(&src_path) {
                if let Ok(f) = File::create(&dst_path) {
                    let mut enc = GzEncoder::new(f, Compression::best());
                    let _ = enc.write_all(&bytes);
                    let _ = enc.finish();
                    continue;
                }
            }
        }
        let _ = fs::write(&dst_path, b"");
    }

    #[cfg(windows)]
    {
        let win7_c = workspace_root.join("assets").join("win7_compat.c");
        let manifest_xml = workspace_root.join("assets").join("tsedit.manifest");
        println!("cargo:rerun-if-changed={}", win7_c.display());
        println!("cargo:rerun-if-changed={}", manifest_xml.display());
        if win7_c.exists() {
            let obj_path = out_dir.join("win7_compat.obj");
            let mut build = cc::Build::new();
            build.file(&win7_c).warnings(false).flag_if_supported("/Zl");
            let mut cmd = build.get_compiler().to_command();
            cmd.arg("/c")
                .arg(&win7_c)
                .arg(format!("/Fo{}", obj_path.display()));
            if let Ok(status) = cmd.status() {
                if status.success() && obj_path.exists() {
                    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
                }
            }
        }

        let logo_ico = workspace_root.join("assets").join("logo.ico");
        println!("cargo:rerun-if-changed={}", logo_ico.display());
        if logo_ico.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(logo_ico.to_str().unwrap());
            if manifest_xml.exists() {
                if let Ok(xml) = fs::read_to_string(&manifest_xml) {
                    res.set_manifest(&xml);
                }
            }
            res.set("ProductName", "TSedit Setup & Portable");
            res.set("FileDescription", "TSedit v0.5 (BETA) Installer & Portable Extractor");
            res.set("CompanyName", "Teqiang");
            let _ = res.compile();
        }
    }
}
