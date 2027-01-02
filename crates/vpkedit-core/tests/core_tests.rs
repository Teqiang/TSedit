use byteorder::{LittleEndian, WriteBytesExt};
use std::io::Write;
use vpkedit_core::bsp::parse_bsp_map;
use vpkedit_core::kv1::KV1;
use vpkedit_core::mdl::{parse_studio_model, StudioAnimLib};
use vpkedit_core::pack::vpk::generate_keypair_files;
use vpkedit_core::vcrypt::{vice_decrypt, vice_encrypt, vfont_decrypt, vfont_encrypt};
use vpkedit_core::vtf::{
    generate_normal_map_rgba8888, HeightConversionMethod, ImageFormat, KernelFilter, MipmapFilter,
    NormalAlphaResult, ResizeMethod, Vtf, VtfCreateOptions, TEXTUREFLAGS_CLAMPS,
    TEXTUREFLAGS_EIGHTBITALPHA, TEXTUREFLAGS_SRGB,
};
use vpkedit_core::{BakeOptions, EntryOptions, PackFile, PackFileKind};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("vpkedit_rs_test_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn vpk_v2_create_sign_verify_roundtrip() {
    let dir = temp_dir("vpk_v2");
    let vpk_path = dir.join("test_dir.vpk");
    let mut pack = PackFile::create(&vpk_path, PackFileKind::Vpk, 2, 1024 * 1024).unwrap();
    pack.add_entry_bytes(
        "materials/test/sample.vmt",
        b"\"LightmappedGeneric\"\n{\n\t\"$basetexture\" \"test/sample\"\n}\n".to_vec(),
        EntryOptions {
            vpk_preload_bytes: 16,
            vpk_save_to_directory: false,
            ..Default::default()
        },
    )
    .unwrap();
    pack.add_entry_bytes(
        "sound/ui/click.wav",
        vec![0x52, 0x49, 0x46, 0x46, 1, 2, 3, 4],
        EntryOptions {
            vpk_save_to_directory: true,
            ..Default::default()
        },
    )
    .unwrap();
    pack.bake(
        None,
        &BakeOptions {
            vpk_generate_md5_entries: true,
            ..Default::default()
        },
        &mut |_, _, _| {},
    )
    .unwrap();

    let (priv_key, pub_key) = generate_keypair_files(&dir.join("testkey.privatekey.vdf")).unwrap();
    assert!(priv_key.file_name().unwrap().to_string_lossy() == "testkey.privatekey.vdf");
    assert!(pub_key.file_name().unwrap().to_string_lossy() == "testkey.publickey.vdf");
    pack.sign_with_key(&priv_key).unwrap();

    let reopened = PackFile::open(&vpk_path, None).unwrap();
    assert_eq!(reopened.entry_count(), 2);
    assert!(reopened.has_pack_checksum());
    assert!(reopened.verify_pack_checksum());
    assert!(reopened.verify_entry_checksums().is_empty());
    assert!(reopened.has_signature());
    assert!(reopened.verify_signature());
    let text = reopened.read_text_entry("materials/test/sample.vmt").unwrap();
    assert!(text.contains("LightmappedGeneric"));

    // Corrupt a byte in the signed directory VPK and confirm verification detects it
    let mut raw = std::fs::read(&vpk_path).unwrap();
    let idx = raw.len().saturating_sub(80);
    raw[idx] ^= 0xFF;
    std::fs::write(&vpk_path, &raw).unwrap();
    let tampered = PackFile::open(&vpk_path, None).unwrap();
    assert!(!tampered.verify_signature());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pak_wad3_pck_gma_zip_roundtrip() {
    let dir = temp_dir("formats");
    for (fname, kind, entry_name) in [
        ("test.pak", PackFileKind::Pak, "hello.txt"),
        ("test.wad", PackFileKind::Wad3, "hello"),
        ("test.pck", PackFileKind::Pck, "hello.txt"),
        ("test.gma", PackFileKind::Gma, "hello.txt"),
        ("test.zip", PackFileKind::Zip, "hello.txt"),
    ] {
        let p = dir.join(fname);
        let mut pack = PackFile::create(&p, kind, 2, 1024 * 1024).unwrap();
        pack.add_entry_bytes(entry_name, b"hello rust".to_vec(), EntryOptions::default())
            .unwrap();
        pack.bake(None, &BakeOptions::default(), &mut |_, _, _| {}).unwrap();

        let reopened = PackFile::open(&p, None).unwrap();
        assert_eq!(reopened.entry_count(), 1);
        assert_eq!(reopened.read_entry(entry_name).unwrap(), b"hello rust");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kv1_and_vcrypt_roundtrip() {
    let kv = KV1::parse("\"Patch\"\n{\n\t\"include\" \"materials/base.vmt\"\n\t\"insert\"\n\t{\n\t\t\"$basetexture\" \"models/prop/tex\"\n\t\t\"$alphatest\" \"1\"\n\t}\n}\n");
    let root = &kv.children[0];
    assert_eq!(root.key, "Patch");
    assert_eq!(root.get("include").unwrap().value, "materials/base.vmt");
    assert!(root.get("insert").unwrap().get_bool("$alphatest"));

    // Valve VMT paths often use single backslashes before 't' or 'n' (e.g. \the_worker, \normal)
    let kv_bs = KV1::parse(
        r#""VertexLitGeneric" { "$baseTexture" "models\infected\the_worker\the_worker_body_color" "$bumpmap" "models\normal\test_n" }"#,
    );
    let r_bs = &kv_bs.children[0];
    assert_eq!(
        r_bs.get("$basetexture").unwrap().value,
        r"models\infected\the_worker\the_worker_body_color"
    );
    assert_eq!(
        r_bs.get("$bumpmap").unwrap().value,
        r"models\normal\test_n"
    );

    let plain = b"Valve ICE encryption test payload 1234567890!";
    let enc = vice_encrypt(plain, "x9Ke0BY7");
    let dec = vice_decrypt(&enc, "x9Ke0BY7");
    assert_eq!(dec, plain);

    let font_enc = vfont_encrypt(b"TTF_DUMMY_DATA");
    assert_eq!(vfont_decrypt(&font_enc).unwrap(), b"TTF_DUMMY_DATA");
}

#[test]
fn vtf_rgba8888_decode() {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"VTF\0");
    buf.write_u32::<LittleEndian>(7).unwrap();
    buf.write_u32::<LittleEndian>(2).unwrap();
    buf.write_u32::<LittleEndian>(80).unwrap(); // header size
    buf.write_u16::<LittleEndian>(2).unwrap(); // w
    buf.write_u16::<LittleEndian>(2).unwrap(); // h
    buf.write_u32::<LittleEndian>(0).unwrap(); // flags
    buf.write_u16::<LittleEndian>(1).unwrap(); // frames
    buf.write_u16::<LittleEndian>(0).unwrap(); // firstFrame
    buf.resize(52, 0);
    buf.write_i32::<LittleEndian>(ImageFormat::Rgba8888 as i32).unwrap();
    buf.write_u8(1).unwrap(); // mipmapCount
    buf.write_i32::<LittleEndian>(ImageFormat::None as i32).unwrap();
    buf.write_u8(0).unwrap();
    buf.write_u8(0).unwrap();
    buf.write_u16::<LittleEndian>(1).unwrap(); // depth
    buf.resize(80, 0);
    let pixels = [
        255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    buf.extend_from_slice(&pixels);

    let vtf = Vtf::parse(&buf).unwrap();
    assert_eq!(vtf.width, 2);
    assert_eq!(vtf.height, 2);
    assert_eq!(vtf.get_image_rgba8888(0, 0, 0, 0).unwrap(), pixels);
}

#[test]
fn mdl_vvd_vtx_synthetic_triangle() {
    // Build minimal valid MDL + VVD + VTX for a single triangle
    let mut mdl = vec![0u8; 512];
    mdl[0..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&48i32.to_le_bytes());
    mdl[12..20].copy_from_slice(b"tri.mdl\0");
    // hullMin/hullMax left 0 to test vertex AABB fallback!
    // numtextures=1 at 0xCC, textureindex=256 at 0xD0
    mdl[0xCC..0xD0].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xD0..0xD4].copy_from_slice(&256i32.to_le_bytes());
    // texture struct at 256 (64 bytes), sznameindex=64 -> string at 320
    mdl[256..260].copy_from_slice(&64i32.to_le_bytes());
    mdl[320..325].copy_from_slice(b"test\0");
    // numcdtextures=1 at 0xD4, cdtextureindex=336 at 0xD8
    mdl[0xD4..0xD8].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xD8..0xDC].copy_from_slice(&336i32.to_le_bytes());
    mdl[336..340].copy_from_slice(&340i32.to_le_bytes());
    mdl[340..346].copy_from_slice(b"props\0");
    // numbodyparts=1 at 0xE8, bodypartindex=352 at 0xEC
    mdl[0xE8..0xEC].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xEC..0xF0].copy_from_slice(&352i32.to_le_bytes());
    // bodypart at 352: nummodels=1 (+4), base=1 (+8), modelindex=16 (+12) -> model at 368
    mdl[356..360].copy_from_slice(&1i32.to_le_bytes());
    mdl[360..364].copy_from_slice(&1i32.to_le_bytes());
    mdl[364..368].copy_from_slice(&16i32.to_le_bytes());
    // model at 368 (148 bytes): nummeshes=1 at +72, meshindex=148 at +76 -> mesh at 516
    mdl.resize(640, 0);
    mdl[368 + 72..368 + 76].copy_from_slice(&1i32.to_le_bytes());
    mdl[368 + 76..368 + 80].copy_from_slice(&148i32.to_le_bytes());
    // mesh at 516: material=0 at +0, vertexoffset=0 at +12

    // VVD: header 64 bytes + 3 vertices (3 * 48 = 144 bytes)
    let mut vvd = vec![0u8; 64];
    vvd[0..4].copy_from_slice(b"IDSV");
    vvd[4..8].copy_from_slice(&4i32.to_le_bytes());
    vvd[12..16].copy_from_slice(&1i32.to_le_bytes()); // numLODs = 1
    vvd[16..20].copy_from_slice(&3i32.to_le_bytes()); // numLODVertexes[0] = 3
    vvd[56..60].copy_from_slice(&64i32.to_le_bytes()); // vertexDataStart = 64
    for (vx, vy, vz) in [(0.0f32, 0.0f32, 0.0f32), (10.0, 0.0, 0.0), (0.0, 10.0, 5.0)] {
        vvd.extend_from_slice(&[0u8; 16]); // bone weights
        vvd.extend_from_slice(&vx.to_le_bytes());
        vvd.extend_from_slice(&vy.to_le_bytes());
        vvd.extend_from_slice(&vz.to_le_bytes());
        vvd.extend_from_slice(&0.0f32.to_le_bytes());
        vvd.extend_from_slice(&0.0f32.to_le_bytes());
        vvd.extend_from_slice(&1.0f32.to_le_bytes());
        vvd.extend_from_slice(&0.0f32.to_le_bytes());
        vvd.extend_from_slice(&0.0f32.to_le_bytes());
    }

    // VTX
    let mut vtx = Vec::new();
    vtx.write_i32::<LittleEndian>(7).unwrap(); // version
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_u16::<LittleEndian>(0).unwrap();
    vtx.write_u16::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap(); // numLODs
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap(); // numBodyParts
    vtx.write_i32::<LittleEndian>(36).unwrap(); // bodyPartOffset
    // BodyPart (8 bytes) at 36: numModels=1, modelOffset=8 -> 44
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(8).unwrap();
    // Model (8 bytes) at 44: numLODs=1, lodOffset=8 -> 52
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(8).unwrap();
    // ModelLOD (12 bytes) at 52: numMeshes=1, meshOffset=12 -> 64, switchPoint=0
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(12).unwrap();
    vtx.write_all(&0.0f32.to_le_bytes()).unwrap();
    // Mesh (9 bytes) at 64: numStripGroups=1, sgOffset=9 -> 73, flags=0
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(9).unwrap();
    vtx.write_u8(0).unwrap();
    // StripGroup (25 bytes) at 73: verts at +25, indices at +25+27=52, strips at +52+6=58
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(25).unwrap();
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(52).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(58).unwrap();
    vtx.write_u8(0).unwrap();
    // 3 Vertex_t (9 bytes each)
    for id in 0u16..3 {
        vtx.extend_from_slice(&[0u8; 4]);
        vtx.write_u16::<LittleEndian>(id).unwrap();
        vtx.extend_from_slice(&[0u8; 3]);
    }
    // 3 u16 indices
    for idx in 0u16..3 {
        vtx.write_u16::<LittleEndian>(idx).unwrap();
    }
    // 1 StripHeader_t (27 bytes): numIndices=3, indexOffset=0, flags=0x01
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i16::<LittleEndian>(1).unwrap();
    vtx.write_u8(0x01).unwrap();
    vtx.extend_from_slice(&[0u8; 8]);

    let baked = parse_studio_model(&mdl, &vtx, &vvd, 0).unwrap();
    assert_eq!(baked.vertices.len(), 3);
    assert_eq!(baked.meshes.len(), 1);
    assert_eq!(baked.meshes[0].indices, vec![0, 2, 1]);
    assert!(baked.hull_max[0] >= 10.0);
    assert_eq!(baked.material_names, vec!["test"]);
    assert_eq!(baked.material_dirs, vec!["props/"]);
}

#[test]
fn mdl_skeleton_pose_vertices_rotates_around_bone() {
    use vpkedit_core::mdl::{BakedModel, MdlBone, MdlSubMesh, MdlVertex, MdlVertexWeight};

    let model = BakedModel {
        name: "skel_test".into(),
        vertices: vec![MdlVertex {
            pos: [10.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
        }],
        vertex_weights: vec![MdlVertexWeight {
            bones: [0, 0, 0],
            weights: [1.0, 0.0, 0.0],
            num_bones: 1,
        }],
        bones: vec![MdlBone {
            name: "root".into(),
            parent: -1,
            pose_to_bone: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            bind_pos_yup: [0.0, 0.0, 0.0],
            jiggle: None,
            ..Default::default()
        }],
        meshes: vec![MdlSubMesh {
            material_index: 0,
            indices: vec![],
            bodypart_idx: 0,
            submodel_idx: 0,
        }],
        material_names: vec![],
        material_dirs: vec![],
        skins: vec![],
        hull_min: [0.0; 3],
        hull_max: [10.0, 1.0, 1.0],
        lod_count: 1,
        vtx_version: 7,
        mdl_version: 48,
        include_models: Vec::new(),
        eyeballs: Vec::new(),
        flex_descs: Vec::new(),
        flex_controllers: Vec::new(),
        flex_rules: Vec::new(),
        flex_morphs: Vec::new(),
        bodyparts: Vec::new(),
        embedded_textures: Vec::new(),
        ..Default::default()
    };

    let (bind_v, bind_b) = model.pose_vertices(&[[0.0, 0.0, 0.0]]);
    assert!((bind_v[0].pos[0] - 10.0).abs() < 1e-4);
    assert_eq!(bind_b.len(), 1);

    // 90 deg around Source Z maps Source +X (10,0,0) -> Source +Y (0,10,0) -> Y-up (0, 0, -10)
    let (rot_v, _) = model.pose_vertices(&[[0.0, 0.0, 90.0]]);
    assert!(rot_v[0].pos[0].abs() < 1e-3);
    assert!((rot_v[0].pos[2] + 10.0).abs() < 1e-3);
}

#[test]
fn vtf_encode_dxt5_mipmaps_and_normal_map() {
    let w = 16u32;
    let h = 16u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = ((x * 16) % 256) as u8;
            rgba[i + 1] = ((y * 16) % 256) as u8;
            rgba[i + 2] = 180;
            rgba[i + 3] = 200;
        }
    }

    let opts = VtfCreateOptions {
        version_minor: 4,
        format: ImageFormat::Dxt5,
        flags: TEXTUREFLAGS_CLAMPS | TEXTUREFLAGS_SRGB,
        generate_mipmaps: true,
        mipmap_filter: MipmapFilter::CatmullRom,
        generate_thumbnail: true,
        compute_reflectivity: true,
        resize_method: ResizeMethod::None,
        ..Default::default()
    };

    let vtf = Vtf::from_rgba8888(w, h, &rgba, &opts).unwrap();
    assert_eq!(vtf.version_minor, 4);
    assert_eq!(vtf.width, 16);
    assert_eq!(vtf.height, 16);
    assert_eq!(vtf.mipmap_count, 5);
    assert_eq!(vtf.format, ImageFormat::Dxt5);
    assert!((vtf.flags & TEXTUREFLAGS_CLAMPS) != 0);
    assert!((vtf.flags & TEXTUREFLAGS_EIGHTBITALPHA) != 0);

    let reparsed = Vtf::parse(vtf.to_bytes()).unwrap();
    let mip0 = reparsed.get_image_rgba8888(0, 0, 0, 0).unwrap();
    assert_eq!(mip0.len(), (w * h * 4) as usize);

    let normal = generate_normal_map_rgba8888(
        &rgba,
        w,
        h,
        KernelFilter::Filter3x3,
        HeightConversionMethod::AverageRgb,
        NormalAlphaResult::White,
        2.0,
    );
    assert_eq!(normal.len(), rgba.len());
    assert_eq!(normal[3], 255);
}

#[test]
fn bsp_parse_triangle_and_entity() {
    let mut bsp = vec![0u8; 8 + 64 * 16 + 4];
    bsp[0..4].copy_from_slice(b"VBSP");
    bsp[4..8].copy_from_slice(&20i32.to_le_bytes());

    let mut set_lump = |idx: usize, payload: &[u8]| {
        let ofs = bsp.len() as i32;
        let len = payload.len() as i32;
        bsp.extend_from_slice(payload);
        let base = 8 + idx * 16;
        bsp[base..base + 4].copy_from_slice(&ofs.to_le_bytes());
        bsp[base + 4..base + 8].copy_from_slice(&len.to_le_bytes());
    };

    // Entity lump (0)
    set_lump(0, b"{\n\"classname\" \"info_player_start\"\n\"origin\" \"0 64 32\"\n}\n");

    // Vertexes (3): 3 points
    let mut verts = Vec::new();
    for &(x, y, z) in &[(0.0f32, 0.0f32, 0.0f32), (64.0, 0.0, 0.0), (0.0, 64.0, 0.0)] {
        verts.extend_from_slice(&x.to_le_bytes());
        verts.extend_from_slice(&y.to_le_bytes());
        verts.extend_from_slice(&z.to_le_bytes());
    }
    set_lump(3, &verts);

    // Edges (12)
    let mut edges = Vec::new();
    for &(a, b) in &[(0u16, 1u16), (1, 2), (2, 0)] {
        edges.extend_from_slice(&a.to_le_bytes());
        edges.extend_from_slice(&b.to_le_bytes());
    }
    set_lump(12, &edges);

    // Surfedges (13)
    let mut surf = Vec::new();
    for se in [0i32, 1, 2] {
        surf.extend_from_slice(&se.to_le_bytes());
    }
    set_lump(13, &surf);

    // TexData String Data (43) + Table (44)
    set_lump(43, b"BRICK/WALL01\0");
    set_lump(44, &0i32.to_le_bytes());

    // TexData (2): 32 bytes
    let mut td = Vec::new();
    for c in [0.5f32, 0.3, 0.2] {
        td.extend_from_slice(&c.to_le_bytes());
    }
    td.extend_from_slice(&0i32.to_le_bytes()); // string table id
    td.extend_from_slice(&512i32.to_le_bytes());
    td.extend_from_slice(&512i32.to_le_bytes());
    td.extend_from_slice(&512i32.to_le_bytes());
    td.extend_from_slice(&512i32.to_le_bytes());
    set_lump(2, &td);

    // TexInfo (6): 72 bytes
    let mut ti = vec![0u8; 72];
    ti[0..4].copy_from_slice(&1.0f32.to_le_bytes()); // s.x
    ti[20..24].copy_from_slice(&1.0f32.to_le_bytes()); // t.y
    set_lump(6, &ti);

    // Face (7): 56 bytes (fstedge=0, numedge=3, texinfo=0)
    let mut face = vec![0u8; 56];
    face[4..8].copy_from_slice(&0i32.to_le_bytes());
    face[8..10].copy_from_slice(&3i16.to_le_bytes());
    face[10..12].copy_from_slice(&0i16.to_le_bytes());
    set_lump(7, &face);

    let parsed = parse_bsp_map(&bsp).unwrap();
    assert_eq!(parsed.version, 20);
    assert_eq!(parsed.entities.len(), 1);
    assert_eq!(parsed.entities[0].classname, "info_player_start");
    assert_eq!(parsed.vertices.len(), 3);
    assert_eq!(parsed.meshes.len(), 1);
    assert_eq!(parsed.meshes[0].indices.len(), 3);
    assert_eq!(parsed.materials.len(), 1);
    assert_eq!(parsed.materials[0].name, "BRICK/WALL01");
}

#[test]
fn studio_anim_lib_frameanim_quat48s_vec48_sampling() {
    // Construct a minimal MDL v49 + .ani with 1 bone and 1 STUDIO_FRAMEANIM (0x40) block-1 anim
    let mdl_header_len = 0x180usize;
    let bone_off = mdl_header_len;
    let animblock_off = bone_off + 216;
    let animdesc_off = animblock_off + 16; // 2 blocks (block 0 + block 1)
    let strings_off = animdesc_off + 100;
    let bone_name_off = strings_off;
    let anim_name_off = strings_off + 32;
    let mut mdl = vec![0u8; anim_name_off + 32];

    mdl[0..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&49i32.to_le_bytes());
    // Bones: count=1 @ 0x9C, index @ 0xA0
    mdl[0x9C..0xA0].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xA0..0xA4].copy_from_slice(&(bone_off as i32).to_le_bytes());
    // Local anims: count=1 @ 0xB4, index @ 0xB8
    mdl[0xB4..0xB8].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xB8..0xBC].copy_from_slice(&(animdesc_off as i32).to_le_bytes());
    // Anim blocks: count=2 @ 0x160, index @ 0x164
    mdl[0x160..0x164].copy_from_slice(&2i32.to_le_bytes());
    mdl[0x164..0x168].copy_from_slice(&(animblock_off as i32).to_le_bytes());

    // Bone 0 ("ValveBiped.Bip01_Pelvis", parent=-1, identity default rot)
    mdl[bone_off..bone_off + 4].copy_from_slice(&((bone_name_off - bone_off) as i32).to_le_bytes());
    mdl[bone_off + 4..bone_off + 8].copy_from_slice(&(-1i32).to_le_bytes());
    mdl[bone_off + 0x38..bone_off + 0x3C].copy_from_slice(&1.0f32.to_le_bytes()); // default quat.w = 1
    let bname = b"ValveBiped.Bip01_Pelvis\0";
    mdl[bone_name_off..bone_name_off + bname.len()].copy_from_slice(bname);

    // Anim block 1 starts at offset 0x20 inside ani_bytes
    mdl[animblock_off + 8..animblock_off + 12].copy_from_slice(&0x20i32.to_le_bytes());
    mdl[animblock_off + 12..animblock_off + 16].copy_from_slice(&128i32.to_le_bytes());

    // AnimDesc 0: "@Idle_Standing_Rifle", fps=30, flags=0x41 (LOOPING | FRAMEANIM), frames=2, anim_block=1, anim_index=0
    mdl[animdesc_off + 4..animdesc_off + 8].copy_from_slice(&((anim_name_off - animdesc_off) as i32).to_le_bytes());
    mdl[animdesc_off + 8..animdesc_off + 12].copy_from_slice(&30.0f32.to_le_bytes());
    mdl[animdesc_off + 12..animdesc_off + 16].copy_from_slice(&0x41i32.to_le_bytes());
    mdl[animdesc_off + 16..animdesc_off + 20].copy_from_slice(&2i32.to_le_bytes());
    mdl[animdesc_off + 52..animdesc_off + 56].copy_from_slice(&1i32.to_le_bytes());
    mdl[animdesc_off + 56..animdesc_off + 60].copy_from_slice(&0i32.to_le_bytes());
    let aname = b"@Idle_Standing_Rifle\0";
    mdl[anim_name_off..anim_name_off + aname.len()].copy_from_slice(aname);

    // Build .ani starting at 0x20:
    // studio_frameanim_t: const_off=25, frame_off=32, frame_len=12; bone[0] flags = 0x04 | 0x80 (FRAME_POS | FRAME_ROT2 Quaternion48S)
    let mut ani = vec![0u8; 0x20 + 64];
    let fa = 0x20usize;
    ani[fa..fa + 4].copy_from_slice(&25i32.to_le_bytes());
    ani[fa + 4..fa + 8].copy_from_slice(&32i32.to_le_bytes());
    ani[fa + 8..fa + 12].copy_from_slice(&12i32.to_le_bytes());
    ani[fa + 24] = 0x04 | 0x80;

    // Frame 0: identity quat48s ([0,0,0,1] -> missing idx m=3 => val=0 => top bits 0,0,0; a=b=c=16384), pos = (0, 0, 10)
    // IEEE-754 float16(10.0) = 0x4900, float16(20.0) = 0x4D00
    let f0 = fa + 32;
    ani[f0..f0 + 2].copy_from_slice(&16384u16.to_le_bytes());
    ani[f0 + 2..f0 + 4].copy_from_slice(&16384u16.to_le_bytes());
    ani[f0 + 4..f0 + 6].copy_from_slice(&16384u16.to_le_bytes());
    ani[f0 + 6..f0 + 8].copy_from_slice(&0u16.to_le_bytes());
    ani[f0 + 8..f0 + 10].copy_from_slice(&0u16.to_le_bytes());
    ani[f0 + 10..f0 + 12].copy_from_slice(&0x4900u16.to_le_bytes());

    // Frame 1: rotated 90 deg around Z: [0,0,0.7071,0.7071], m=3 (val=0), c=floor(0.70710678*23170.5)+16384 = 16384+16384=32768 (clamp 32767)
    let f1 = f0 + 12;
    ani[f1..f1 + 2].copy_from_slice(&16384u16.to_le_bytes());
    ani[f1 + 2..f1 + 4].copy_from_slice(&16384u16.to_le_bytes());
    ani[f1 + 4..f1 + 6].copy_from_slice(&32767u16.to_le_bytes());
    ani[f1 + 6..f1 + 8].copy_from_slice(&0u16.to_le_bytes());
    ani[f1 + 8..f1 + 10].copy_from_slice(&0u16.to_le_bytes());
    ani[f1 + 10..f1 + 12].copy_from_slice(&0x4D00u16.to_le_bytes());

    let lib = StudioAnimLib::parse(&mdl).unwrap();
    assert_eq!(lib.bones.len(), 1);
    let idx = lib.find_anim(&["@Idle_Standing_Rifle"]).unwrap();
    let s0 = lib.sample(idx, &mdl, &ani, 0.0).unwrap();
    let (p0, q0) = s0[0].unwrap();
    assert!((p0[2] - 10.0).abs() < 0.01);
    assert!((q0[3] - 1.0).abs() < 0.01);

    let shalf = lib.sample(idx, &mdl, &ani, 0.5 / 30.0).unwrap();
    let (ph, qh) = shalf[0].unwrap();
    assert!((ph[2] - 15.0).abs() < 0.05);
    assert!((qh[2] - 0.38268).abs() < 0.02);
    assert!((qh[3] - 0.92388).abs() < 0.02);
}

#[test]
fn studio_anim_lib_rle_and_plus_z_retargeting() {
    // Build a synthetic 2-bone RLE MDL (`flags = 0x0`, no STUDIO_FRAMEANIM):
    // bone 0: L_Thigh at (+4, 0, 30) in bind facing -Y_src (+Z_yup), bone 1: R_Thigh at (-4, 0, 30)
    // In the RLE animation (frame 0), character is turned +90 deg (+X_src = +X_yup):
    //   bone 0 pos = (0, +4, 30), bone 1 pos = (0, -4, 30) -> compute_plus_z_yaw_offset aligns back to +Z_yup!
    let mut mdl = vec![0u8; 0x168];
    mdl[0..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&49i32.to_le_bytes());

    let bone_idx = mdl.len();
    mdl[0x9C..0xA0].copy_from_slice(&2i32.to_le_bytes());
    mdl[0xA0..0xA4].copy_from_slice(&(bone_idx as i32).to_le_bytes());
    mdl.resize(bone_idx + 2 * 216 + 64, 0);

    let names_off = bone_idx + 2 * 216;
    let n0 = b"ValveBiped.Bip01_L_Thigh\0";
    let n1 = b"ValveBiped.Bip01_R_Thigh\0";
    mdl[names_off..names_off + n0.len()].copy_from_slice(n0);
    mdl[names_off + n0.len()..names_off + n0.len() + n1.len()].copy_from_slice(n1);

    // Bone 0 bind at (4, 0, 30)
    let b0 = bone_idx;
    mdl[b0..b0 + 4].copy_from_slice(&((names_off - b0) as i32).to_le_bytes());
    mdl[b0 + 4..b0 + 8].copy_from_slice(&(-1i32).to_le_bytes());
    for (k, v) in [4.0f32, 0.0, 30.0].into_iter().enumerate() {
        mdl[b0 + 0x20 + k * 4..b0 + 0x24 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    for (k, v) in [0.0f32, 0.0, 0.0, 1.0].into_iter().enumerate() {
        mdl[b0 + 0x2C + k * 4..b0 + 0x30 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    // pos_scale = [1.0, 1.0, 1.0], rot_scale = [0.01, 0.01, 0.01]
    for k in 0..3 {
        mdl[b0 + 0x48 + k * 4..b0 + 0x4C + k * 4].copy_from_slice(&1.0f32.to_le_bytes());
        mdl[b0 + 0x54 + k * 4..b0 + 0x58 + k * 4].copy_from_slice(&0.01f32.to_le_bytes());
    }

    // Bone 1 bind at (-4, 0, 30)
    let b1 = bone_idx + 216;
    mdl[b1..b1 + 4].copy_from_slice(&(((names_off + n0.len()) - b1) as i32).to_le_bytes());
    mdl[b1 + 4..b1 + 8].copy_from_slice(&(-1i32).to_le_bytes());
    for (k, v) in [-4.0f32, 0.0, 30.0].into_iter().enumerate() {
        mdl[b1 + 0x20 + k * 4..b1 + 0x24 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    for (k, v) in [0.0f32, 0.0, 0.0, 1.0].into_iter().enumerate() {
        mdl[b1 + 0x2C + k * 4..b1 + 0x30 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    for k in 0..3 {
        mdl[b1 + 0x48 + k * 4..b1 + 0x4C + k * 4].copy_from_slice(&1.0f32.to_le_bytes());
        mdl[b1 + 0x54 + k * 4..b1 + 0x58 + k * 4].copy_from_slice(&0.01f32.to_le_bytes());
    }

    let anim_desc_off = mdl.len();
    mdl[0xB4..0xB8].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xB8..0xBC].copy_from_slice(&(anim_desc_off as i32).to_le_bytes());
    mdl.resize(anim_desc_off + 100 + 32, 0);
    let aname_off = anim_desc_off + 100;
    let aname = b"@party_rle\0";
    mdl[aname_off..aname_off + aname.len()].copy_from_slice(aname);

    let rle_start = mdl.len();
    mdl[anim_desc_off + 4..anim_desc_off + 8].copy_from_slice(&((aname_off - anim_desc_off) as i32).to_le_bytes());
    mdl[anim_desc_off + 8..anim_desc_off + 12].copy_from_slice(&30.0f32.to_le_bytes());
    mdl[anim_desc_off + 12..anim_desc_off + 16].copy_from_slice(&0x01i32.to_le_bytes()); // looping RLE
    mdl[anim_desc_off + 16..anim_desc_off + 20].copy_from_slice(&1i32.to_le_bytes());
    mdl[anim_desc_off + 52..anim_desc_off + 56].copy_from_slice(&0i32.to_le_bytes());
    mdl[anim_desc_off + 56..anim_desc_off + 60].copy_from_slice(&((rle_start - anim_desc_off) as i32).to_le_bytes());

    // Entry 0: bone=0, flags=0x04 (ANIMPOS), nextoffset=18:
    // header(4) + 3*i16 pos offsets [6, 10, 0] + [valid=1,total=1, val=-4] + [valid=1,total=1, val=+4]
    let e0_next = 18i16;
    mdl.extend_from_slice(&[0u8, 0x04u8]);
    mdl.extend_from_slice(&e0_next.to_le_bytes());
    mdl.extend_from_slice(&6i16.to_le_bytes());
    mdl.extend_from_slice(&10i16.to_le_bytes());
    mdl.extend_from_slice(&0i16.to_le_bytes());
    mdl.extend_from_slice(&[1u8, 1u8]);
    mdl.extend_from_slice(&(-4i16).to_le_bytes()); // default_pos[0]=4 + (-4) = 0
    mdl.extend_from_slice(&[1u8, 1u8]);
    mdl.extend_from_slice(&(4i16).to_le_bytes());  // default_pos[1]=0 + 4 = 4 -> (0, +4, 30)
    // Entry 1: bone=1, flags=0x04 (ANIMPOS), nextoffset=0:
    mdl.extend_from_slice(&[1u8, 0x04u8, 0u8, 0u8]);
    mdl.extend_from_slice(&6i16.to_le_bytes());
    mdl.extend_from_slice(&10i16.to_le_bytes());
    mdl.extend_from_slice(&0i16.to_le_bytes());
    mdl.extend_from_slice(&[1u8, 1u8]);
    mdl.extend_from_slice(&(4i16).to_le_bytes());  // default_pos[0]=-4 + 4 = 0
    mdl.extend_from_slice(&[1u8, 1u8]);
    mdl.extend_from_slice(&(-4i16).to_le_bytes()); // default_pos[1]=0 + (-4) = -4 -> (0, -4, 30)

    let lib = StudioAnimLib::parse(&mdl).unwrap();
    let idx = lib.find_anim(&["@party_rle"]).unwrap();
    let sample = lib.sample(idx, &mdl, &[], 0.0).unwrap();
    let (p0, _) = sample[0].unwrap();
    let (p1, _) = sample[1].unwrap();
    assert!((p0[0] - 0.0).abs() < 0.01 && (p0[1] - 4.0).abs() < 0.01 && (p0[2] - 30.0).abs() < 0.01);
    assert!((p1[0] - 0.0).abs() < 0.01 && (p1[1] + 4.0).abs() < 0.01 && (p1[2] - 30.0).abs() < 0.01);

    // Character faces +X_src (+X_yup), so yaw_offset must be -PI/2 to align back to +Z_yup
    let yaw = lib.compute_plus_z_yaw_offset(idx, &mdl, &[]);
    assert!((yaw + std::f32::consts::FRAC_PI_2).abs() < 0.02, "unexpected yaw {yaw}");
}

#[test]
fn mdl_faceposer_flex_rules_and_vertex_morphs() {
    use vpkedit_core::mdl::{
        BakedModel, MdlBone, MdlFlexController, MdlFlexMorph, MdlFlexOp, MdlFlexRule,
        MdlFlexVertDelta, MdlSubMesh, MdlVertex, MdlVertexWeight,
    };

    let model = BakedModel {
        name: "face_test".into(),
        vertices: vec![MdlVertex {
            pos: [0.0, 10.0, 0.0], // Y-up -> Source (0, 0, 10)
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 0.5],
        }],
        vertex_weights: vec![MdlVertexWeight {
            bones: [0, 0, 0],
            weights: [1.0, 0.0, 0.0],
            num_bones: 1,
        }],
        bones: vec![MdlBone {
            name: "head".into(),
            parent: -1,
            pose_to_bone: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            bind_pos_yup: [0.0, 0.0, 0.0],
            jiggle: None,
            ..Default::default()
        }],
        meshes: vec![MdlSubMesh {
            material_index: 0,
            indices: vec![],
            bodypart_idx: 0,
            submodel_idx: 0,
        }],
        material_names: vec![],
        material_dirs: vec![],
        skins: vec![],
        hull_min: [-5.0; 3],
        hull_max: [5.0; 3],
        lod_count: 1,
        vtx_version: 7,
        mdl_version: 49,
        include_models: vec![],
        eyeballs: vec![],
        flex_descs: vec!["jaw_open".into(), "smile_combo".into()],
        flex_controllers: vec![
            MdlFlexController {
                name: "jaw_drop".into(),
                group: "mouth".into(),
                min: 0.0,
                max: 1.0,
            },
            MdlFlexController {
                name: "blink".into(),
                group: "eyelid".into(),
                min: 0.0,
                max: 1.0,
            },
        ],
        flex_rules: vec![
            MdlFlexRule {
                flex_desc: 0,
                ops: vec![
                    MdlFlexOp::Fetch1(0),
                    MdlFlexOp::Const(0.5),
                    MdlFlexOp::Mul,
                ],
            },
            MdlFlexRule {
                flex_desc: 1,
                ops: vec![
                    MdlFlexOp::Fetch1(1),
                    MdlFlexOp::Fetch2(0),
                    MdlFlexOp::Add,
                ],
            },
        ],
        flex_morphs: vec![MdlFlexMorph {
            flex_desc: 0,
            target0: 0.0,
            target1: 1.0,
            target2: 10.0,
            target3: 11.0,
            deltas: vec![MdlFlexVertDelta {
                vert_idx: 0,
                delta_src: [0.0, 0.0, -2.0], // shifts Source Z (-2) -> Y-up Y (-2)
                ndelta_src: [0.0; 3],
                side: 0,
            }],
        }],
        bodyparts: vec![],
        embedded_textures: vec![],
        ..Default::default()
    };

    assert!(model.has_faceposer());
    let w = model.evaluate_flex_weights(&[0.8, 0.25]);
    assert!((w[0] - 0.4).abs() < 1e-4);
    assert!((w[1] - 0.65).abs() < 1e-4);

    let deltas = model.compute_flex_deltas_src(&[1.0, 0.0]);
    assert!((deltas[0].0[2] + 1.0).abs() < 1e-4); // 0.5 * -2.0 = -1.0 in Source Z

    let (morphed, _, _) = model.pose_vertices_full_flex(&[[0.0; 3]], None, [0.0; 3], Some(&deltas));
    assert!((morphed[0].pos[1] - 9.0).abs() < 1e-4, "expected 10 - 1 = 9, got {}", morphed[0].pos[1]);
}

#[test]
fn studio_frameanim_q48_0x08_and_0x02_decode_upright() {
    use vpkedit_core::mdl::StudioAnimLib;

    // Synthetic STUDIO_FRAMEANIM MDL with 2 bones:
    // bone 0 uses bf=0x08 (FRAME Quaternion48, NOT Quaternion48S)
    // bone 1 uses bf=0x02 (CONST Quaternion48, NOT Quaternion48S)
    // Quat48 encoding: 3 signed 16-bit ints biased by 32768 (1/32768 scale) + wsign bit in y>>15:
    // identity [0, 0, 0, 1] => x_u16=32768, y_u16=32768 (w_pos -> 0x8000 | ... Wait: w_neg = (w1 & 0x8000)!=0):
    // For w_pos (+1.0): w0=32768, w1=32768 (actually bit 15 = 1 sets w_neg in decode_quat48_rle; wait let's check!)
    // Actually w1 without w_neg: z_enc = 32768..65535 -> 0..32767 in 15 bits?
    // decode_quat48_rle: x = ((w0 as i32)-32768)/32768, y_15 = ((w1 & 0x7FFF)-16384)/16384 or similar?
    // Let's test real roundtrip bytes observed from anim_gambler.ani a_RunNW: Pelvis [220,255, 62,193, 198,159]!
    let mut mdl = vec![0u8; 0x168];
    mdl[0..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&49i32.to_le_bytes());

    let bone_off = 0x168usize;
    let animdesc_off = bone_off + 2 * 216;
    let animblock_off = animdesc_off + 100;
    let bone0_name = animblock_off + 64;
    let bone1_name = bone0_name + 24;
    let anim_name = bone1_name + 24;
    mdl.resize(anim_name + 32, 0);

    mdl[0x9C..0xA0].copy_from_slice(&2i32.to_le_bytes());
    mdl[0xA0..0xA4].copy_from_slice(&(bone_off as i32).to_le_bytes());
    mdl[0xB4..0xB8].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xB8..0xBC].copy_from_slice(&(animdesc_off as i32).to_le_bytes());
    mdl[0x160..0x164].copy_from_slice(&2i32.to_le_bytes());
    mdl[0x164..0x168].copy_from_slice(&(animblock_off as i32).to_le_bytes());

    // Bone 0 ("ValveBiped.Bip01_Pelvis") + Bone 1 ("ValveBiped.Bip01_L_Calf")
    mdl[bone_off..bone_off + 4].copy_from_slice(&((bone0_name - bone_off) as i32).to_le_bytes());
    mdl[bone_off + 4..bone_off + 8].copy_from_slice(&(-1i32).to_le_bytes());
    mdl[bone_off + 0x38..bone_off + 0x3C].copy_from_slice(&1.0f32.to_le_bytes());
    let b1 = bone_off + 216;
    mdl[b1..b1 + 4].copy_from_slice(&((bone1_name - b1) as i32).to_le_bytes());
    mdl[b1 + 4..b1 + 8].copy_from_slice(&0i32.to_le_bytes());
    mdl[b1 + 0x38..b1 + 0x3C].copy_from_slice(&1.0f32.to_le_bytes());

    mdl[bone0_name..bone0_name + 24].copy_from_slice(b"ValveBiped.Bip01_Pelvis\0");
    mdl[bone1_name..bone1_name + 24].copy_from_slice(b"ValveBiped.Bip01_L_Calf\0");

    // AnimBlock 1 at offset 0x20 inside ani
    mdl[animblock_off + 8..animblock_off + 12].copy_from_slice(&0x20i32.to_le_bytes());
    mdl[animblock_off + 12..animblock_off + 16].copy_from_slice(&64i32.to_le_bytes());

    // AnimDesc 0: "a_RunNW", flags = 0x41 (LOOPING | FRAMEANIM), frames=1, block=1, index=0
    mdl[animdesc_off + 4..animdesc_off + 8].copy_from_slice(&((anim_name - animdesc_off) as i32).to_le_bytes());
    mdl[animdesc_off + 8..animdesc_off + 12].copy_from_slice(&30.0f32.to_le_bytes());
    mdl[animdesc_off + 12..animdesc_off + 16].copy_from_slice(&0x41i32.to_le_bytes());
    mdl[animdesc_off + 16..animdesc_off + 20].copy_from_slice(&1i32.to_le_bytes());
    mdl[animdesc_off + 52..animdesc_off + 56].copy_from_slice(&1i32.to_le_bytes());
    mdl[animdesc_off + 56..animdesc_off + 60].copy_from_slice(&0i32.to_le_bytes());
    mdl[anim_name..anim_name + 8].copy_from_slice(b"a_RunNW\0");

    let mut ani = vec![0u8; 0x20 + 64];
    let fa = 0x20usize;
    // const_off=26 (after 2-byte bone flags), frame_off=32, frame_len=6
    ani[fa..fa + 4].copy_from_slice(&26i32.to_le_bytes());
    ani[fa + 4..fa + 8].copy_from_slice(&32i32.to_le_bytes());
    ani[fa + 8..fa + 12].copy_from_slice(&6i32.to_le_bytes());
    ani[fa + 24] = 0x08; // bone 0: FRAME Q48
    ani[fa + 25] = 0x02; // bone 1: CONST Q48

    // Bone 1 const Q48 from real SFM anim_gambler L_Calf (0x8000, 0x8000, 0x57dc) -> [0.0, 0.0, 0.373, 0.928]
    ani[fa + 26..fa + 32].copy_from_slice(&[0x00, 0x80, 0x00, 0x80, 0xDC, 0x57]);
    // Bone 0 frame Q48 from real SFM anim_gambler a_RunNW Pelvis (0xc824, 0xbdf6, 0x5dc2) -> [0.564, 0.484, 0.465, 0.481]
    ani[fa + 32..fa + 38].copy_from_slice(&[0x24, 0xC8, 0xF6, 0xBD, 0xC2, 0x5D]);

    let lib = StudioAnimLib::parse(&mdl).unwrap();
    let sample = lib.sample(0, &mdl, &ani, 0.0).unwrap();
    let (_, q_pelvis) = sample[0].unwrap();
    let (_, q_calf) = sample[1].unwrap();
    assert!((q_pelvis[0] - 0.564).abs() < 0.03 && q_pelvis[3] > 0.4, "pelvis q={q_pelvis:?}");
    assert!(q_calf[0].abs() < 0.02 && (q_calf[2] - 0.373).abs() < 0.03 && q_calf[3] > 0.9, "calf q={q_calf:?}");
}

#[test]
fn vtf_v73_resources_parse_lod_crc_kvd() {
    use byteorder::{LittleEndian, WriteBytesExt};
    use std::io::Write;
    use vpkedit_core::vtf::Vtf;

    let kvd_text = b"\"author\" \"Teqiang\"";
    let num_res = 4u32;
    let header_size = 80 + num_res * 8; // 112
    let kvd_offset = header_size;
    let image_offset = kvd_offset + 4 + kvd_text.len() as u32;

    let mut buf = Vec::new();
    buf.extend_from_slice(b"VTF\0");
    buf.write_u32::<LittleEndian>(7).unwrap();
    buf.write_u32::<LittleEndian>(5).unwrap();
    buf.write_u32::<LittleEndian>(header_size).unwrap();
    buf.write_u16::<LittleEndian>(1).unwrap();
    buf.write_u16::<LittleEndian>(1).unwrap();
    buf.write_u32::<LittleEndian>(0).unwrap();
    buf.write_u16::<LittleEndian>(1).unwrap();
    buf.write_u16::<LittleEndian>(0).unwrap();
    buf.extend_from_slice(&[0u8; 4]);
    for _ in 0..3 {
        buf.write_f32::<LittleEndian>(0.5).unwrap();
    }
    buf.extend_from_slice(&[0u8; 4]);
    buf.write_f32::<LittleEndian>(1.0).unwrap();
    buf.write_i32::<LittleEndian>(0).unwrap(); // RGBA8888
    buf.write_u8(1).unwrap();
    buf.write_i32::<LittleEndian>(-1).unwrap();
    buf.write_u8(0).unwrap();
    buf.write_u8(0).unwrap();
    buf.write_u16::<LittleEndian>(1).unwrap(); // depth
    buf.extend_from_slice(&[0u8; 3]);
    buf.write_u32::<LittleEndian>(num_res).unwrap();
    buf.extend_from_slice(&[0u8; 8]);

    // 1) Image data chunk
    buf.extend_from_slice(&[0x30, 0x00, 0x00, 0x00]);
    buf.write_u32::<LittleEndian>(image_offset).unwrap();
    // 2) LOD clamp control inline resource (U=9, V=8)
    buf.extend_from_slice(b"LOD\x02");
    buf.write_u32::<LittleEndian>(9 | (8 << 8)).unwrap();
    // 3) CRC inline resource
    buf.extend_from_slice(b"CRC\x02");
    buf.write_u32::<LittleEndian>(0xCAFE_BABEu32).unwrap();
    // 4) KVD KeyValues block resource
    buf.extend_from_slice(b"KVD\x00");
    buf.write_u32::<LittleEndian>(kvd_offset).unwrap();

    buf.write_u32::<LittleEndian>(kvd_text.len() as u32).unwrap();
    buf.write_all(kvd_text).unwrap();
    buf.extend_from_slice(&[255, 128, 64, 255]); // 1x1 RGBA

    let vtf = Vtf::parse(&buf).unwrap();
    assert_eq!(vtf.lod_clamp, Some((9, 8)));
    assert_eq!(vtf.crc, Some(0xCAFE_BABEu32));
    assert_eq!(vtf.kvd_info.as_deref(), Some("\"author\" \"Teqiang\""));
    assert_eq!(vtf.get_image_rgba8888(0, 0, 0, 0).unwrap(), vec![255, 128, 64, 255]);
}

#[test]
fn phy_collision_parser_extracts_hull_solid_and_constraint() {
    use byteorder::{LittleEndian, WriteBytesExt};
    use std::io::Write;
    use vpkedit_core::mdl::parse_phy_collision;

    let mut phy = Vec::new();
    // phyheader_t (16 bytes): size=16, id=0, solidCount=1, checkSum=0
    phy.write_i32::<LittleEndian>(16).unwrap();
    phy.write_i32::<LittleEndian>(0).unwrap();
    phy.write_i32::<LittleEndian>(1).unwrap();
    phy.write_i32::<LittleEndian>(0).unwrap();

    // Solid 0 blob: 28B VPHY + 48B IVP_Compact_Surface + 28B leaf node + 32B ledge(1 tri) + 48B points(3 pts) = 184B
    phy.write_i32::<LittleEndian>(184).unwrap();
    // 28B VPHY compact header
    phy.write_all(b"VPHY").unwrap();
    phy.write_i16::<LittleEndian>(0x0100).unwrap(); // version
    phy.write_i16::<LittleEndian>(0).unwrap();      // model_type = 0 (IVP)
    phy.extend_from_slice(&[0u8; 20]);
    // 48B IVP_Compact_Surface header: off_root at surf+32 pointing +48 to ledge node
    let mut surf = [0u8; 48];
    surf[32..36].copy_from_slice(&48i32.to_le_bytes());
    phy.extend_from_slice(&surf);
    // 28B leaf node at surf+48: off_right=0, off_ledge=+28 -> ledge at +76
    phy.write_i32::<LittleEndian>(0).unwrap();
    phy.write_i32::<LittleEndian>(28).unwrap();
    phy.extend_from_slice(&[0u8; 20]);
    // 16B Ledge header: c_pt_off=+32 (points right after 16B tri), client_data=2 (bone 2), n_tri=1 at +12
    phy.write_i32::<LittleEndian>(32).unwrap();
    phy.write_i32::<LittleEndian>(2).unwrap();
    phy.write_i32::<LittleEndian>(0).unwrap();
    phy.write_i16::<LittleEndian>(1).unwrap();
    phy.write_i16::<LittleEndian>(0).unwrap();
    // 16B Triangle (4B flags + 3x 4B edge vertex indices: 0, 1, 2)
    phy.write_u32::<LittleEndian>(0).unwrap();
    phy.write_u32::<LittleEndian>(0).unwrap();
    phy.write_u32::<LittleEndian>(1).unwrap();
    phy.write_u32::<LittleEndian>(2).unwrap();
    // 3x 16B Compact_Poly_Point (0.0254 m = 1 Source unit)
    for pt in [[0.0f32, 0.0, 0.0], [0.0254, 0.0, 0.0], [0.0, -0.0254, 0.0]] {
        phy.write_f32::<LittleEndian>(pt[0]).unwrap();
        phy.write_f32::<LittleEndian>(pt[1]).unwrap();
        phy.write_f32::<LittleEndian>(pt[2]).unwrap();
        phy.write_f32::<LittleEndian>(0.0).unwrap();
    }
    // KV1 text tail with solid + ragdollconstraint
    phy.write_all(
        b"solid {\n\t\"index\" \"0\"\n\t\"name\" \"ValveBiped.Bip01_Spine\"\n\t\"mass\" \"18.5\"\n\t\"surfaceprop\" \"flesh\"\n}\nragdollconstraint {\n\t\"parent\" \"0\"\n\t\"child\" \"1\"\n\t\"xmin\" \"-25\"\n\t\"xmax\" \"25\"\n}\n",
    )
    .unwrap();

    let parsed = parse_phy_collision(&phy).expect("parse synthetic .phy collision");
    assert_eq!(parsed.hulls.len(), 1);
    assert_eq!(parsed.hulls[0].bone, 1);
    assert_eq!(parsed.hulls[0].tris, vec![0, 1, 2]);
    assert!((parsed.hulls[0].verts_src[1][0] - 1.0).abs() < 1e-3);
    assert_eq!(parsed.solids.len(), 1);
    assert_eq!(parsed.solids[0].name, "ValveBiped.Bip01_Spine");
    assert_eq!(parsed.constraints.len(), 1);
    assert!((parsed.constraints[0].xmax - 25.0).abs() < 1e-4);
}

#[test]
fn mdl_bodygroup_preset_decodes_mixed_radix_submodels() {
    use vpkedit_core::mdl::{MdlBodyGroupPreset, MdlBodyPartMeta};

    let bodyparts = vec![
        MdlBodyPartMeta {
            name: "head".into(),
            model_names: vec!["base".into(), "glasses".into(), "hat".into()], // radix 3, base 1
        },
        MdlBodyPartMeta {
            name: "jacket".into(),
            model_names: vec!["open".into(), "closed".into()], // radix 2, base 3
        },
    ];
    let preset = MdlBodyGroupPreset {
        name: "hat_closed".into(),
        // digit0 = 2 (hat), digit1 = 1 (closed) -> value = 2*1 + 1*3 = 5; mask updates both -> 1*1 + 1*3 = 4
        value: 5,
        mask: 4,
    };
    let decoded = preset.decode_submodels(&bodyparts, &[0, 0]);
    assert_eq!(decoded, vec![2, 1]);
}

#[test]
fn mdl_quatinterp_procedural_bone_triggers_from_control_rotation() {
    use vpkedit_core::mdl::{
        BakedModel, MdlBone, MdlBoneProc, MdlQuatInterpBone, MdlQuatInterpTrigger, MdlVertex,
        MdlVertexWeight,
    };

    let s = std::f32::consts::FRAC_1_SQRT_2;
    let model = BakedModel {
        name: "quatinterp_test".into(),
        vertices: vec![MdlVertex {
            pos: [0.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
        }],
        vertex_weights: vec![MdlVertexWeight {
            bones: [1, 0, 0],
            weights: [1.0, 0.0, 0.0],
            num_bones: 1,
        }],
        bones: vec![
            MdlBone {
                name: "forearm".into(),
                parent: -1,
                pose_to_bone: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                ],
                ..Default::default()
            },
            MdlBone {
                name: "wrist_helper".into(),
                parent: 0,
                pose_to_bone: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                ],
                proc_bone: Some(MdlBoneProc::QuatInterp(MdlQuatInterpBone {
                    control_bone: 0,
                    triggers: vec![MdlQuatInterpTrigger {
                        inv_tolerance: 1.0 / (std::f32::consts::FRAC_PI_2),
                        trigger_quat: [0.0, 0.0, s, s], // 90 deg around Z
                        pos_src: [0.0, 0.0, 4.0],
                        quat: [0.0, 0.0, 0.0, 1.0],
                    }],
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    // Rotate control bone 0 by 90 deg around Z -> helper bone shifts +4 in Source Z (+4 in Y-up Y!)
    let (verts, _) = model.pose_vertices(&[[0.0, 0.0, 90.0], [0.0, 0.0, 0.0]]);
    assert!(
        (verts[0].pos[1] - 4.0).abs() < 0.05,
        "Expected QuatInterp helper offset +4.0 in Y-up Y, got {:?}",
        verts[0].pos
    );
}

#[test]
fn vtf_v76_axc_zstd_deflate_bc7_bc6h_sdf_and_dudv_roundtrip() {
    use vpkedit_core::vtf::{
        generate_normal_map_rgba8888, HeightConversionMethod, ImageFormat, KernelFilter,
        MipmapFilter, NormalAlphaResult, ResizeMethod, Vtf, VtfCreateOptions,
        AUX_COMPRESSION_METHOD_DEFLATE, AUX_COMPRESSION_METHOD_ZSTD,
    };

    let w = 16u32;
    let h = 16u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = (x * 16) as u8;
            rgba[i + 1] = (y * 16) as u8;
            rgba[i + 2] = if x >= 4 && x < 12 && y >= 4 && y < 12 { 220 } else { 40 };
            rgba[i + 3] = if x >= 4 && x < 12 && y >= 4 && y < 12 { 255 } else { 0 };
        }
    }

    // 1) VTF v7.6 with ZSTD AXC + BC7 + NICE mip filter + Distance Field Alpha
    let opts_zstd = VtfCreateOptions {
        version_minor: 6,
        format: ImageFormat::Bc7,
        mipmap_filter: MipmapFilter::Nice,
        resize_method: ResizeMethod::None,
        distance_field_alpha: true,
        distance_field_radius: 4.0,
        aux_compression_level: 5,
        aux_compression_method: AUX_COMPRESSION_METHOD_ZSTD,
        lod_clamp: Some((7, 7)),
        kvd_info: Some("\"tool\" \"TSedit 0.7\"".into()),
        ..Default::default()
    };
    let vtf_zstd = Vtf::from_rgba8888(w, h, &rgba, &opts_zstd).unwrap();
    assert_eq!(vtf_zstd.version_minor, 6);
    assert_eq!(vtf_zstd.aux_compression, 5);
    assert_eq!(vtf_zstd.aux_compression_method, AUX_COMPRESSION_METHOD_ZSTD);
    assert_eq!(vtf_zstd.lod_clamp, Some((7, 7)));
    let dec_zstd = vtf_zstd.get_image_rgba8888(0, 0, 0, 0).unwrap();
    assert_eq!(dec_zstd.len(), rgba.len());
    // SDF alpha should produce intermediate values around borders rather than hard 0/255 step only
    assert!(dec_zstd[((8 * w + 8) * 4 + 3) as usize] > 180);
    assert!(dec_zstd[((0 * w + 0) * 4 + 3) as usize] < 80);

    // 2) VTF v7.6 with DEFLATE AXC + BC6H
    let opts_def = VtfCreateOptions {
        version_minor: 6,
        format: ImageFormat::Bc6hUnsigned,
        mipmap_filter: MipmapFilter::Sinc,
        resize_method: ResizeMethod::None,
        aux_compression_level: 6,
        aux_compression_method: AUX_COMPRESSION_METHOD_DEFLATE,
        ..Default::default()
    };
    let vtf_def = Vtf::from_rgba8888(w, h, &rgba, &opts_def).unwrap();
    assert_eq!(vtf_def.aux_compression_method, AUX_COMPRESSION_METHOD_DEFLATE);
    let dec_def = vtf_def.get_image_rgba8888(0, 0, 0, 0).unwrap();
    assert_eq!(dec_def.len(), rgba.len());

    // 3) DuDv kernel + BC4/BC5 roundtrip
    let dudv = generate_normal_map_rgba8888(
        &rgba,
        w,
        h,
        KernelFilter::DuDv,
        HeightConversionMethod::Alpha,
        NormalAlphaResult::White,
        1.5,
    );
    assert_eq!(dudv.len(), rgba.len());
    let bc5 = Vtf::from_rgba8888(
        w,
        h,
        &dudv,
        &VtfCreateOptions {
            format: ImageFormat::Bc5,
            resize_method: ResizeMethod::None,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(bc5.get_image_rgba8888(0, 0, 0, 0).unwrap().len(), rgba.len());
}

#[test]
fn mdl_decompile_generates_qc_smd_and_inventory_cleanly() {
    use byteorder::{LittleEndian, WriteBytesExt};
    use vpkedit_core::mdl_decompile::{
        decompile_mdl_to_files, inspect_mdl_decompile_inventory, DecompileMdlOptions,
        DecompiledFileKind,
    };

    let mut mdl = vec![0u8; 640];
    mdl[0..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&49i32.to_le_bytes());
    let name = b"props/test_prop.mdl";
    mdl[12..12 + name.len()].copy_from_slice(name);
    // 1 bone at 0x9C/0xA0 (216B -> put after 640 if needed, extend buffer)
    mdl.resize(1024, 0);
    mdl[0x9C..0xA0].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xA0..0xA4].copy_from_slice(&640i32.to_le_bytes());
    mdl[640..644].copy_from_slice(&216i32.to_le_bytes());
    mdl[644..648].copy_from_slice(&(-1i32).to_le_bytes());
    mdl[640 + 216..640 + 225].copy_from_slice(b"rootbone\0");
    // 1 texture at 256
    mdl[0xCC..0xD0].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xD0..0xD4].copy_from_slice(&256i32.to_le_bytes());
    mdl[256..260].copy_from_slice(&64i32.to_le_bytes());
    mdl[320..330].copy_from_slice(b"test_mat\0\0");
    // 1 cdmaterial at 336
    mdl[0xD4..0xD8].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xD8..0xDC].copy_from_slice(&336i32.to_le_bytes());
    mdl[336..340].copy_from_slice(&340i32.to_le_bytes());
    mdl[340..350].copy_from_slice(b"models/p/\0");
    // 1 bodypart at 352
    mdl[0xE8..0xEC].copy_from_slice(&1i32.to_le_bytes());
    mdl[0xEC..0xF0].copy_from_slice(&352i32.to_le_bytes());
    mdl[356..360].copy_from_slice(&1i32.to_le_bytes());
    mdl[360..364].copy_from_slice(&1i32.to_le_bytes());
    mdl[364..368].copy_from_slice(&16i32.to_le_bytes());
    let mname = b"test_prop_ref";
    mdl[368..368 + mname.len()].copy_from_slice(mname);
    mdl[368 + 72..368 + 76].copy_from_slice(&1i32.to_le_bytes());
    mdl[368 + 76..368 + 80].copy_from_slice(&148i32.to_le_bytes());

    let mut vvd = vec![0u8; 64];
    vvd[0..4].copy_from_slice(b"IDSV");
    vvd[4..8].copy_from_slice(&4i32.to_le_bytes());
    vvd[12..16].copy_from_slice(&1i32.to_le_bytes());
    vvd[16..20].copy_from_slice(&3i32.to_le_bytes());
    vvd[56..60].copy_from_slice(&64i32.to_le_bytes());
    for (vx, vy, vz) in [(0.0f32, 0.0f32, 0.0f32), (8.0, 0.0, 0.0), (0.0, 8.0, 4.0)] {
        vvd.extend_from_slice(&[0u8; 16]);
        vvd.write_f32::<LittleEndian>(vx).unwrap();
        vvd.write_f32::<LittleEndian>(vy).unwrap();
        vvd.write_f32::<LittleEndian>(vz).unwrap();
        vvd.write_f32::<LittleEndian>(0.0).unwrap();
        vvd.write_f32::<LittleEndian>(0.0).unwrap();
        vvd.write_f32::<LittleEndian>(1.0).unwrap();
        vvd.write_f32::<LittleEndian>(0.25).unwrap();
        vvd.write_f32::<LittleEndian>(0.75).unwrap();
    }

    let mut vtx = Vec::new();
    vtx.write_i32::<LittleEndian>(7).unwrap();
    vtx.extend_from_slice(&[0u8; 16]);
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.extend_from_slice(&[0u8; 4]);
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(36).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(8).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(8).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(12).unwrap();
    vtx.write_f32::<LittleEndian>(0.0).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(9).unwrap();
    vtx.write_u8(0).unwrap();
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(25).unwrap();
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(52).unwrap();
    vtx.write_i32::<LittleEndian>(1).unwrap();
    vtx.write_i32::<LittleEndian>(58).unwrap();
    vtx.write_u8(0).unwrap();
    for id in 0u16..3 {
        vtx.extend_from_slice(&[0u8; 4]);
        vtx.write_u16::<LittleEndian>(id).unwrap();
        vtx.extend_from_slice(&[0u8; 3]);
    }
    for idx in 0u16..3 {
        vtx.write_u16::<LittleEndian>(idx).unwrap();
    }
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i32::<LittleEndian>(3).unwrap();
    vtx.write_i32::<LittleEndian>(0).unwrap();
    vtx.write_i16::<LittleEndian>(1).unwrap();
    vtx.write_u8(0x01).unwrap();
    vtx.extend_from_slice(&[0u8; 8]);

    let opts = DecompileMdlOptions::default();
    let inv = inspect_mdl_decompile_inventory(
        "models/props/test_prop.mdl",
        &mdl,
        Some(&vvd),
        Some(&vtx),
        None,
        None,
        &opts,
    )
    .unwrap();
    assert_eq!(inv.model_stem, "test_prop");
    assert_eq!(inv.qc_file, "test_prop.qc");
    assert_eq!(inv.reference_smds.len(), 1);
    assert!(inv.has_vvd && inv.has_vtx);

    let files = decompile_mdl_to_files(
        "models/props/test_prop.mdl",
        &mdl,
        Some(&vvd),
        Some(&vtx),
        None,
        None,
        &opts,
    )
    .unwrap();
    let qc = files.iter().find(|f| f.category == DecompiledFileKind::Qc).unwrap();
    let qc_str = std::str::from_utf8(&qc.contents).unwrap();
    assert!(qc_str.contains("$modelname \"props/test_prop.mdl\""));
    assert!(qc_str.contains("$cdmaterials \"models/p/\""));
    let smd = files
        .iter()
        .find(|f| f.category == DecompiledFileKind::ReferenceMesh)
        .unwrap();
    let smd_str = std::str::from_utf8(&smd.contents).unwrap();
    assert!(smd_str.contains("version 1\nnodes\n"));
    assert!(smd_str.contains("triangles\ntest_mat\n"));
    let _ = std::io::Write::flush(&mut std::io::sink());
}


#[test]
fn vpk_neutral_pak01_000_single_file_and_merge_vpk_rules() {
    use vpkedit_core::pack::vpk::merge_vpk_files;
    let tmp = temp_dir("neutral_merge_vpk_test");

    // 1. Neutral single-file v2 VPK (pak01_000.vpk), 0 B -> grows -> single-file bake
    let mut neutral = PackFile::new_neutral_vpk(2, true, "pak01_000.vpk");
    assert!(neutral.is_unsaved_neutral());
    assert_eq!(neutral.vpk_version(), Some(2));
    assert_eq!(neutral.entry_count(), 0);

    let pak_out = tmp.join("pak01_000.vpk");
    neutral
        .add_entry_bytes("materials/wall.vtf", vec![0xAA; 64], EntryOptions::default())
        .unwrap();
    neutral
        .bake(Some(&pak_out), &BakeOptions::default(), &mut |_, _, _| {})
        .unwrap();
    assert!(!neutral.is_unsaved_neutral());
    assert!(pak_out.is_file());
    assert!(!tmp.join("pak01_000_dir.vpk").exists());
    let reopened_neutral = PackFile::open(&pak_out, None).unwrap();
    assert_eq!(reopened_neutral.read_entry("materials/wall.vtf").unwrap(), vec![0xAA; 64]);

    // 2. Merge VPK collision rules into pak01_dir.vpk:
    // - larger size overwrites smaller size
    // - equal size keeps earlier alphabetically & renames lesser alphabetical with `_copy` before extension
    let src_a = tmp.join("alpha_mod.vpk");
    let src_b = tmp.join("zeta_mod.vpk");

    let mut p_a = PackFile::create(&src_a, PackFileKind::Vpk, 2, 200 * 1024 * 1024).unwrap();
    p_a.add_entry_bytes("materials/only_a.vmt", b"from_a".to_vec(), EntryOptions::default()).unwrap();
    p_a.add_entry_bytes("materials/shared_size.vtf", vec![1u8; 32], EntryOptions::default()).unwrap();
    p_a.add_entry_bytes("materials/textureface.vtf", vec![2u8; 48], EntryOptions::default()).unwrap();
    p_a.bake(None, &BakeOptions::default(), &mut |_, _, _| {}).unwrap();

    let mut p_b = PackFile::create(&src_b, PackFileKind::Vpk, 2, 200 * 1024 * 1024).unwrap();
    p_b.add_entry_bytes("materials/only_b.vmt", b"from_b".to_vec(), EntryOptions::default()).unwrap();
    p_b.add_entry_bytes("materials/shared_size.vtf", vec![9u8; 128], EntryOptions::default()).unwrap();
    p_b.add_entry_bytes("materials/textureface.vtf", vec![3u8; 48], EntryOptions::default()).unwrap();
    p_b.bake(None, &BakeOptions::default(), &mut |_, _, _| {}).unwrap();

    let merged_out = tmp.join("pak01_dir.vpk");
    let report = merge_vpk_files(&[src_a, src_b], &merged_out).unwrap();
    assert_eq!(report.total_source_vpks, 2);
    assert_eq!(report.overwritten_by_larger_count, 1);
    assert_eq!(report.equal_size_copy_count, 1);
    assert!(merged_out.is_file());

    let merged = PackFile::open(&merged_out, None).unwrap();
    assert_eq!(merged.read_entry("materials/only_a.vmt").unwrap(), b"from_a");
    assert_eq!(merged.read_entry("materials/only_b.vmt").unwrap(), b"from_b");
    assert_eq!(merged.read_entry("materials/shared_size.vtf").unwrap(), vec![9u8; 128]);
    assert_eq!(merged.read_entry("materials/textureface.vtf").unwrap(), vec![2u8; 48]);
    assert_eq!(merged.read_entry("materials/textureface_copy.vtf").unwrap(), vec![3u8; 48]);

    let _ = std::fs::remove_dir_all(&tmp);
}
