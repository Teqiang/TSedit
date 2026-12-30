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
            let win7_asm = workspace_root.join("assets").join("win7_compat_x86.asm");
            println!("cargo:rerun-if-changed={}", win7_asm.display());
            if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86") && win7_asm.exists() {
                let x86_obj = Path::new(&out_dir).join("win7_compat_x86.obj");
                let ml_exe = build.get_compiler().path().with_file_name("ml.exe");
                if let Ok(st) = std::process::Command::new(ml_exe)
                    .args(["/nologo", "/c", "/coff", "/safeseh"])
                    .arg(format!("/Fo{}", x86_obj.display()))
                    .arg(&win7_asm)
                    .status()
                {
                    if st.success() && x86_obj.exists() {
                        println!("cargo:rustc-link-arg-bins={}", x86_obj.display());
                    }
                }
            }
        }
    }
}
