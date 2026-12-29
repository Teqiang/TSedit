use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let workspace_root = Path::new(&manifest_dir).parent().unwrap().parent().unwrap();
    let cpp_dir = workspace_root.join("native").join("tsedit_cpp");
    let sources = [
        "tsedit_mesh.cpp",
        "tsedit_vtf_codec.cpp",
        "tsedit_studio_physics.cpp",
        "tsedit_image_dsp.cpp",
        "tsedit_crypto_inspect.cpp",
        "tsedit_ragdoll_solver.cpp",
        "tsedit_vtf_pixel_formats.cpp",
        "tsedit_studio_anim.cpp",
    ];
    let headers = [
        "tsedit_mesh.hpp",
        "tsedit_vtf_codec.hpp",
        "tsedit_studio_physics.hpp",
        "tsedit_image_dsp.hpp",
        "tsedit_crypto_inspect.hpp",
        "tsedit_ragdoll_solver.hpp",
        "tsedit_vtf_pixel_formats.hpp",
        "tsedit_studio_anim.hpp",
    ];

    for h in &headers {
        println!("cargo:rerun-if-changed={}", cpp_dir.join(h).display());
    }

    let mut build = cc::Build::new();
    build.cpp(true).include(&cpp_dir).warnings(false);
    for s in &sources {
        let p = cpp_dir.join(s);
        println!("cargo:rerun-if-changed={}", p.display());
        build.file(&p);
    }

    #[cfg(target_env = "msvc")]
    {
        build.static_crt(true).flag("/std:c++17").flag("/EHsc-");
    }
    #[cfg(not(target_env = "msvc"))]
    {
        build
            .flag("-std=c++17")
            .flag("-fno-exceptions")
            .flag("-fno-rtti");
    }

    build.compile("tsedit_cpp");
}
