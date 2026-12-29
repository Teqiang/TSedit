#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit CLI supports Windows (7/10/11) and Linux.");

fn main() {
    #[cfg(windows)]
    {
        use std::path::Path;
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let workspace_root = Path::new(&manifest_dir).parent().unwrap().parent().unwrap();
        let win7_c = workspace_root.join("assets").join("win7_compat.c");
        println!("cargo:rerun-if-changed={}", win7_c.display());
        if win7_c.exists() {
            let out_dir = std::env::var("OUT_DIR").unwrap();
            let obj_path = Path::new(&out_dir).join("win7_compat.obj");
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
    }
}
