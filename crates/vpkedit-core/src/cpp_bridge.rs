//! Native C++17 geometry analysis & Blender-Workbench cavity curvature bridge.

use crate::mdl::{MdlSubMesh, MdlVertex};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeMeshStats {
    pub surface_area: f32,
    pub avg_edge_length: f32,
    pub bounding_radius: f32,
    pub centroid: [f32; 3],
    pub triangle_count: u32,
    pub degenerate_tris: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeJiggleBoneParams {
    pub bone_index: i32,
    pub parent_index: i32,
    pub flags: i32,
    pub length: f32,
    pub yaw_stiffness: f32,
    pub yaw_damping: f32,
    pub pitch_stiffness: f32,
    pub pitch_damping: f32,
    pub angle_limit_rad: f32,
    pub min_yaw_rad: f32,
    pub max_yaw_rad: f32,
    pub yaw_friction: f32,
    pub yaw_bounce: f32,
    pub min_pitch_rad: f32,
    pub max_pitch_rad: f32,
    pub pitch_friction: f32,
    pub pitch_bounce: f32,
    pub base_stiffness: f32,
    pub base_damping: f32,
    pub base_min_left: f32,
    pub base_max_left: f32,
    pub base_min_up: f32,
    pub base_max_up: f32,
    pub base_min_forward: f32,
    pub base_max_forward: f32,
    pub boing_impact_speed: f32,
    pub boing_damping_rate: f32,
    pub boing_frequency: f32,
    pub boing_amplitude: f32,
}

#[allow(dead_code)]
extern "C" {
    fn ts_analyze_mesh_and_cavity(
        positions: *const f32,
        normals: *const f32,
        vert_count: u32,
        indices: *const u32,
        idx_count: u32,
        scratch_accum_xyz: *mut f32,
        scratch_accum_w: *mut f32,
        out_cavity: *mut f32,
        out_stats: *mut NativeMeshStats,
    );

    fn ts_smooth_area_normals(
        positions: *const f32,
        vert_count: u32,
        indices: *const u32,
        idx_count: u32,
        scratch_normals_xyz: *mut f32,
        out_normals_xyz: *mut f32,
    );

    fn ts_decode_dxt1(w: u32, h: u32, src: *const u8, src_len: u32, out_rgba: *mut u8, one_bit_alpha: u8);
    fn ts_decode_dxt3(w: u32, h: u32, src: *const u8, src_len: u32, out_rgba: *mut u8);
    fn ts_decode_dxt5(w: u32, h: u32, src: *const u8, src_len: u32, out_rgba: *mut u8);
    fn ts_decode_ati1n(w: u32, h: u32, src: *const u8, src_len: u32, out_rgba: *mut u8);
    fn ts_decode_ati2n(w: u32, h: u32, src: *const u8, src_len: u32, out_rgba: *mut u8);

    fn ts_encode_dxt1(w: u32, h: u32, src_rgba: *const u8, out_dxt: *mut u8, one_bit_alpha: u8);
    fn ts_encode_dxt3(w: u32, h: u32, src_rgba: *const u8, out_dxt: *mut u8);
    fn ts_encode_dxt5(w: u32, h: u32, src_rgba: *const u8, out_dxt: *mut u8);

    fn ts_resize_rgba8888(
        src_rgba: *const u8,
        sw: u32,
        sh: u32,
        dst_rgba: *mut u8,
        dw: u32,
        dh: u32,
        filter_id: u32,
        srgb: u8,
        scratch_fsrc: *mut f32,
        scratch_temp: *mut f32,
    );

    fn ts_generate_normal_map_sobel(
        src_rgba: *const u8,
        w: u32,
        h: u32,
        scale: f32,
        wrap: u8,
        dst_rgba: *mut u8,
    );

    fn ts_composite_eyerefract(
        rgba: *mut u8,
        w: u32,
        h: u32,
        ao_rgba: *const u8,
        ao_w: u32,
        ao_h: u32,
    );

    fn ts_photocraft_levels_exposure(
        rgba: *mut u8,
        pixel_count: u32,
        black_pt: f32,
        white_pt: f32,
        gamma: f32,
        exposure_ev: f32,
        saturation: f32,
    );

    fn ts_photocraft_separable_blur(
        src_rgba: *const u8,
        w: u32,
        h: u32,
        radius: f32,
        scratch_rgba: *mut u8,
        dst_rgba: *mut u8,
    );

    fn ts_skin_vertices_yup(
        bind_pos_xyz: *const f32,
        bind_norm_xyz: *const f32,
        vert_count: u32,
        bone_ids_3: *const i32,
        bone_weights_3: *const f32,
        delta_mats_3x4: *const f32,
        bone_count: u32,
        out_pos_xyz: *mut f32,
        out_norm_xyz: *mut f32,
    );

    fn ts_synth_workbench_matcap(preset_id: u32, size: u32, out_rgba: *mut u8);
    fn ts_crc32_bytes(data: *const u8, len: u32, initial_crc: u32) -> u32;
    fn ts_compute_shannon_entropy(data: *const u8, len: u32) -> f32;
    fn ts_analyze_wav_pcm_envelope(
        wav_bytes: *const u8,
        wav_len: u32,
        frame_step_sec: f32,
        out_frames_tr_zcr_3: *mut f32,
        max_frames: u32,
    ) -> u32;

    // tsedit_image_dsp
    fn ts_img_paint_brush_segment(rgba: *mut u8, w: u32, h: u32, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, hardness: f32, opacity: f32, r: u8, g: u8, b: u8, erase: u8);
    fn ts_img_flood_fill(rgba: *mut u8, w: u32, h: u32, start_x: i32, start_y: i32, fill_r: u8, fill_g: u8, fill_b: u8, fill_a: u8, tolerance: u8, visited_buf: *mut u8, stack_xy_buf: *mut i32);
    fn ts_img_composite_layer_over(dst_rgba: *mut u8, src_rgba: *const u8, pixel_count: u32, blend_mode: u32, opacity: f32);
    fn ts_img_brightness_contrast_hsl(rgba: *mut u8, pixel_count: u32, brightness: f32, contrast: f32, hue_deg: f32, sat_pct: f32);
    fn ts_img_temperature_tint(rgba: *mut u8, pixel_count: u32, temperature: f32, tint: f32);
    fn ts_img_levels(rgba: *mut u8, pixel_count: u32, in_black: u8, gamma: f32, in_white: u8);
    fn ts_img_exposure(rgba: *mut u8, pixel_count: u32, ev: f32);
    fn ts_img_color_balance(rgba: *mut u8, pixel_count: u32, r_mid: f32, g_mid: f32, b_mid: f32, preserve_luma: u8);
    fn ts_img_posterize(rgba: *mut u8, pixel_count: u32, levels: u8);
    fn ts_img_threshold(rgba: *mut u8, pixel_count: u32, threshold: u8);
    fn ts_img_gaussian_blur(src_rgba: *const u8, w: u32, h: u32, sigma: f32, scratch_prem: *mut f32, scratch_tmp: *mut f32, dst_rgba: *mut u8);
    fn ts_img_sharpen(rgba: *mut u8, w: u32, h: u32, amount: f32, scratch_prem: *mut f32, scratch_tmp: *mut f32, scratch_blur_rgba: *mut u8);
    fn ts_img_pixelate(src_rgba: *const u8, dst_rgba: *mut u8, w: u32, h: u32, block_px: u32);
    fn ts_img_grayscale(rgba: *mut u8, pixel_count: u32);
    fn ts_img_invert(rgba: *mut u8, pixel_count: u32);
    fn ts_img_vignette(rgba: *mut u8, w: u32, h: u32, strength: f32);
    fn ts_img_auto_levels(rgba: *mut u8, pixel_count: u32);
    fn ts_img_shadows_highlights_vibrance(rgba: *mut u8, pixel_count: u32, shadows: f32, highlights: f32, vibrance: f32);
    fn ts_img_color_to_alpha(rgba: *mut u8, pixel_count: u32, tr: u8, tg: u8, tb: u8, tolerance: u8);
    fn ts_img_flip_horizontal(rgba: *mut u8, w: u32, h: u32);
    fn ts_img_flip_vertical(rgba: *mut u8, w: u32, h: u32);
    fn ts_img_rotate_90_cw(src_rgba: *const u8, w: u32, h: u32, dst_rgba: *mut u8);

    // tsedit_crypto_inspect
    fn ts_ice_crypt_bytes(key: *const u8, key_len: u32, level: u32, src: *const u8, dst: *mut u8, len: u32, encrypt: u8);
    fn ts_md5_digest(data: *const u8, len: u32, out_digest: *mut u8);
    fn ts_compile_speech_visemes(utf8_text: *const u8, text_len: u32, out_frames_11: *mut f32, max_frames: u32) -> u32;
    fn ts_phoneme_to_viseme_10(phoneme: *const u8, len: u32, out_10: *mut f32);

    // tsedit_ragdoll_solver
    fn ts_closest_pts_seg_seg(a: *const f32, b: *const f32, c: *const f32, d: *const f32, out_st_pa_pb: *mut f32);
    fn ts_step_floor_ragdoll_substeps(
        dt: f32, floor_y: f32, grabbed_bone: i32, grabbed_target_xyz: *const f32,
        nb: u32, pos_xyz: *mut f32, vel_xyz: *mut f32, pre_pos_xyz: *mut f32,
        is_sim: *const u8, frozen: *const u8, bone_radius: *const f32,
        num_constraints: u32, constraints_ab: *const u32, constraints_param: *const f32,
        num_min_c: u32, min_c_ab: *const u32, min_c_param: *const f32,
        num_cones: u32, cone_gpc: *const u32, cone_cos_max: *const f32,
        colliders_ab: *const u32, num_pairs: u32, collider_pairs_ij: *const u32, collider_pairs_min_d: *const f32,
    );

    // tsedit_vtf_pixel_formats
    fn ts_vtf_decode_uncompressed(fmt_id: i32, pixel_count: u32, src: *const u8, src_len: u32, out_rgba: *mut u8) -> u8;
    fn ts_vtf_encode_uncompressed(fmt_id: i32, pixel_count: u32, src_rgba: *const u8, dst: *mut u8, out_written: *mut u32) -> u8;
    fn ts_vtf_generate_normal_map(src_rgba: *const u8, w: u32, h: u32, kernel_id: u32, height_id: u32, alpha_id: u32, scale: f32, scratch_heights: *mut f32, dst_rgba: *mut u8);

    // tsedit_studio_anim
    fn ts_extract_anim_value(src: *const u8, src_len: u32, ptr: u32, frame_k: i32, scale: f32) -> f32;
    fn ts_decode_quat48_rle(bytes: *const u8, len: u32, off: u32, out_xyzw: *mut f32) -> u8;
    fn ts_decode_quat64_rle(bytes: *const u8, len: u32, off: u32, out_xyzw: *mut f32) -> u8;
    fn ts_skin_from_world_posed_flex(
        bind_pos_yup: *const f32, bind_norm_yup: *const f32,
        vw_bones_3: *const i32, vw_weights_3: *const f32, vw_counts: *const u8,
        vert_count: u32, skin_mats_3x4: *const f32, bone_count: u32,
        offset_yup: *const f32, flex_deltas_src_6: *const f32,
        out_pos_yup: *mut f32, out_norm_yup: *mut f32,
    );
    fn ts_step_jiggle_bones_v49(
        jiggle_list: *const NativeJiggleBoneParams, jiggle_count: u32, total_bones: u32,
        lin_acc_yup: *const f32, dt: f32, posed_axes_9: *const f32,
        io_angles_2: *mut f32, io_vels_2: *mut f32,
        io_base_offsets_3: *mut f32, io_base_vels_3: *mut f32, boing_phase: f32,
    ) -> u8;
}

/// Runs the native C++17 geometry analyzer over baked vertices and submeshes,
/// returning per-vertex cavity/curvature scalars (`[-1.0, 1.0]`) and mesh metrics.
pub fn analyze_baked_model_geometry(
    vertices: &[MdlVertex],
    meshes: &[MdlSubMesh],
) -> (Vec<f32>, NativeMeshStats) {
    let vcount = vertices.len();
    if vcount == 0 {
        return (Vec::new(), NativeMeshStats::default());
    }

    let mut positions = Vec::with_capacity(vcount * 3);
    let mut normals = Vec::with_capacity(vcount * 3);
    for v in vertices {
        positions.extend_from_slice(&v.pos);
        normals.extend_from_slice(&v.normal);
    }

    let total_indices: usize = meshes.iter().map(|m| m.indices.len()).sum();
    let mut flat_indices = Vec::with_capacity(total_indices);
    for m in meshes {
        flat_indices.extend_from_slice(&m.indices);
    }

    let mut scratch_xyz = vec![0.0f32; vcount * 3];
    let mut scratch_w = vec![0.0f32; vcount];
    let mut out_cavity = vec![0.0f32; vcount];
    let mut stats = NativeMeshStats::default();

    unsafe {
        ts_analyze_mesh_and_cavity(
            positions.as_ptr(),
            normals.as_ptr(),
            vcount as u32,
            flat_indices.as_ptr(),
            flat_indices.len() as u32,
            scratch_xyz.as_mut_ptr(),
            scratch_w.as_mut_ptr(),
            out_cavity.as_mut_ptr(),
            &mut stats,
        );
    }

    (out_cavity, stats)
}

/// Recomputes area-and-angle-weighted smooth vertex normals in C++17.
pub fn compute_smooth_area_normals(
    vertices: &[MdlVertex],
    meshes: &[MdlSubMesh],
) -> Vec<[f32; 3]> {
    let vcount = vertices.len();
    if vcount == 0 {
        return Vec::new();
    }

    let mut positions = Vec::with_capacity(vcount * 3);
    for v in vertices {
        positions.extend_from_slice(&v.pos);
    }

    let total_indices: usize = meshes.iter().map(|m| m.indices.len()).sum();
    let mut flat_indices = Vec::with_capacity(total_indices);
    for m in meshes {
        flat_indices.extend_from_slice(&m.indices);
    }

    let mut scratch = vec![0.0f32; vcount * 3];
    let mut out = vec![0.0f32; vcount * 3];
    unsafe {
        ts_smooth_area_normals(
            positions.as_ptr(),
            vcount as u32,
            flat_indices.as_ptr(),
            flat_indices.len() as u32,
            scratch.as_mut_ptr(),
            out.as_mut_ptr(),
        );
    }

    out.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
}

/// Decodes DXT1 / DXT3 / DXT5 / ATI1N / ATI2N block-compressed data to RGBA8888 via C++17 SIMD-friendly kernels.
pub fn dxt_decode_to_rgba8888(
    width: u32,
    height: u32,
    src: &[u8],
    mode: DxtCodecMode,
) -> Vec<u8> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
    unsafe {
        match mode {
            DxtCodecMode::Dxt1 => ts_decode_dxt1(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr(), 0),
            DxtCodecMode::Dxt1OneBitAlpha => ts_decode_dxt1(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr(), 1),
            DxtCodecMode::Dxt3 => ts_decode_dxt3(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr()),
            DxtCodecMode::Dxt5 => ts_decode_dxt5(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr()),
            DxtCodecMode::Ati1n => ts_decode_ati1n(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr()),
            DxtCodecMode::Ati2n => ts_decode_ati2n(width, height, src.as_ptr(), src.len() as u32, out.as_mut_ptr()),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxtCodecMode {
    Dxt1,
    Dxt1OneBitAlpha,
    Dxt3,
    Dxt5,
    Ati1n,
    Ati2n,
}

/// Encodes RGBA8888 into DXT1 / DXT3 / DXT5 blocks via native C++17 compressor.
pub fn dxt_encode_from_rgba8888(
    width: u32,
    height: u32,
    src_rgba: &[u8],
    mode: DxtCodecMode,
) -> Vec<u8> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let bx = (width as usize).div_ceil(4).max(1);
    let by = (height as usize).div_ceil(4).max(1);
    let bsize = match mode {
        DxtCodecMode::Dxt1 | DxtCodecMode::Dxt1OneBitAlpha => 8,
        DxtCodecMode::Dxt3 | DxtCodecMode::Dxt5 => 16,
        _ => return Vec::new(),
    };
    let mut out = vec![0u8; bx * by * bsize];
    if src_rgba.len() < (width as usize) * (height as usize) * 4 {
        return out;
    }
    unsafe {
        match mode {
            DxtCodecMode::Dxt1 => ts_encode_dxt1(width, height, src_rgba.as_ptr(), out.as_mut_ptr(), 0),
            DxtCodecMode::Dxt1OneBitAlpha => ts_encode_dxt1(width, height, src_rgba.as_ptr(), out.as_mut_ptr(), 1),
            DxtCodecMode::Dxt3 => ts_encode_dxt3(width, height, src_rgba.as_ptr(), out.as_mut_ptr()),
            DxtCodecMode::Dxt5 => ts_encode_dxt5(width, height, src_rgba.as_ptr(), out.as_mut_ptr()),
            DxtCodecMode::Ati1n | DxtCodecMode::Ati2n => {}
        }
    }
    out
}

/// Resizes an RGBA8888 image using the C++17 separable linear/sRGB mipmap filter kernel.
pub fn resize_rgba8888(
    src_rgba: &[u8],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    filter_id: u32,
    srgb: bool,
) -> Vec<u8> {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src_rgba.len() < (sw as usize) * (sh as usize) * 4 {
        return vec![0u8; (dw as usize) * (dh as usize) * 4];
    }
    let mut dst = vec![0u8; (dw as usize) * (dh as usize) * 4];
    let mut scratch_fsrc = if filter_id == 0 { Vec::new() } else { vec![0.0f32; (sw as usize) * (sh as usize) * 4] };
    let mut scratch_temp = if filter_id == 0 { Vec::new() } else { vec![0.0f32; (dw as usize) * (sh as usize) * 4] };
    unsafe {
        ts_resize_rgba8888(
            src_rgba.as_ptr(),
            sw,
            sh,
            dst.as_mut_ptr(),
            dw,
            dh,
            filter_id,
            u8::from(srgb),
            scratch_fsrc.as_mut_ptr(),
            scratch_temp.as_mut_ptr(),
        );
    }
    dst
}

/// Generates a tangent-space normal map from an RGBA8888 texture using BT.709 luminance Sobel gradients.
pub fn generate_normal_map_sobel(
    src_rgba: &[u8],
    w: u32,
    h: u32,
    scale: f32,
    wrap: bool,
) -> Vec<u8> {
    if w == 0 || h == 0 || src_rgba.len() < (w as usize) * (h as usize) * 4 {
        return Vec::new();
    }
    let mut dst = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        ts_generate_normal_map_sobel(src_rgba.as_ptr(), w, h, scale, u8::from(wrap), dst.as_mut_ptr());
    }
    dst
}

/// Composites a Source Engine EyeRefract iris + sclera + optional Ambient Occlusion map cleanly in C++.
pub fn composite_eyerefract(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    ao: Option<(&[u8], u32, u32)>,
) {
    if w == 0 || h == 0 || rgba.len() < (w as usize) * (h as usize) * 4 {
        return;
    }
    let (ao_ptr, ao_w, ao_h) = match ao {
        Some((buf, aw, ah)) if aw > 0 && ah > 0 && buf.len() >= (aw as usize) * (ah as usize) * 4 => {
            (buf.as_ptr(), aw, ah)
        }
        _ => (std::ptr::null(), 0, 0),
    };
    unsafe {
        ts_composite_eyerefract(rgba.as_mut_ptr(), w, h, ao_ptr, ao_w, ao_h);
    }
}

/// Photocraft in-place RGBA8888 Levels / Gamma / Exposure / Saturation pass via C++17.
pub fn photocraft_levels_exposure(
    rgba: &mut [u8],
    black_pt: f32,
    white_pt: f32,
    gamma: f32,
    exposure_ev: f32,
    saturation: f32,
) {
    let pixel_count = (rgba.len() / 4) as u32;
    if pixel_count == 0 {
        return;
    }
    unsafe {
        ts_photocraft_levels_exposure(
            rgba.as_mut_ptr(),
            pixel_count,
            black_pt,
            white_pt,
            gamma,
            exposure_ev,
            saturation,
        );
    }
}

/// Photocraft separable Gaussian blur pass on RGBA8888 via C++17.
pub fn photocraft_separable_blur(src_rgba: &[u8], w: u32, h: u32, radius: f32) -> Vec<u8> {
    let bytes = (w as usize) * (h as usize) * 4;
    if w == 0 || h == 0 || src_rgba.len() < bytes {
        return Vec::new();
    }
    let mut scratch = vec![0u8; bytes];
    let mut dst = vec![0u8; bytes];
    unsafe {
        ts_photocraft_separable_blur(src_rgba.as_ptr(), w, h, radius, scratch.as_mut_ptr(), dst.as_mut_ptr());
    }
    dst
}

/// Applies linear-blend bone skinning in C++17 using flat Y-up bind arrays and 3x4 bone delta matrices.
pub fn skin_vertices_yup(
    bind_pos_xyz: &[f32],
    bind_norm_xyz: &[f32],
    bone_ids_3: &[i32],
    bone_weights_3: &[f32],
    delta_mats_3x4: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let vcount = bind_pos_xyz.len() / 3;
    let bcount = (delta_mats_3x4.len() / 12) as u32;
    if vcount == 0
        || bind_norm_xyz.len() < vcount * 3
        || bone_ids_3.len() < vcount * 3
        || bone_weights_3.len() < vcount * 3
        || bcount == 0
    {
        return (bind_pos_xyz.to_vec(), bind_norm_xyz.to_vec());
    }
    let mut out_pos = vec![0.0f32; vcount * 3];
    let mut out_norm = vec![0.0f32; vcount * 3];
    unsafe {
        ts_skin_vertices_yup(
            bind_pos_xyz.as_ptr(),
            bind_norm_xyz.as_ptr(),
            vcount as u32,
            bone_ids_3.as_ptr(),
            bone_weights_3.as_ptr(),
            delta_mats_3x4.as_ptr(),
            bcount,
            out_pos.as_mut_ptr(),
            out_norm.as_mut_ptr(),
        );
    }
    (out_pos, out_norm)
}

/// Synthesizes a Blender Workbench style RGBA8888 MatCap lookup texture (`0 = Clay`, `1 = Red Wax`).
pub fn synth_workbench_matcap(preset_id: u32, size: u32) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; (size as usize) * (size as usize) * 4];
    unsafe {
        ts_synth_workbench_matcap(preset_id, size, out.as_mut_ptr());
    }
    out
}

/// IEEE-802.3 CRC32 computed via native C++17 lookup table.
pub fn crc32(data: &[u8]) -> u32 {
    unsafe { ts_crc32_bytes(data.as_ptr(), data.len() as u32, 0) }
}

/// 256-bin Shannon entropy [0.0..8.0 bits/byte] for PE/DLL & asset inspection.
pub fn shannon_entropy(data: &[u8]) -> f32 {
    unsafe { ts_compute_shannon_entropy(data.as_ptr(), data.len() as u32) }
}

/// Extracts `(time_sec, rms, zcr)` energy envelope tuples from WAV PCM audio via C++17.
pub fn analyze_wav_pcm_envelope(wav_bytes: &[u8], frame_step_sec: f32, max_frames: usize) -> Vec<[f32; 3]> {
    if wav_bytes.is_empty() || max_frames == 0 {
        return Vec::new();
    }
    let mut flat = vec![0.0f32; max_frames * 3];
    let count = unsafe {
        ts_analyze_wav_pcm_envelope(
            wav_bytes.as_ptr(),
            wav_bytes.len() as u32,
            frame_step_sec,
            flat.as_mut_ptr(),
            max_frames as u32,
        )
    } as usize;
    flat.truncate(count.min(max_frames) * 3);
    flat.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpp_cavity_and_stats_compute_cleanly() {
        // Pyramid spike: apex sticks out (+Y) relative to 4 base vertices on XZ plane -> convex ridge > 0
        let vertices = vec![
            MdlVertex { pos: [0.0, 4.0, 0.0], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0] },
            MdlVertex { pos: [-2.0, 0.0, -2.0], normal: [-0.5, 0.5, -0.5], uv: [0.0, 0.0] },
            MdlVertex { pos: [2.0, 0.0, -2.0], normal: [0.5, 0.5, -0.5], uv: [1.0, 0.0] },
            MdlVertex { pos: [2.0, 0.0, 2.0], normal: [0.5, 0.5, 0.5], uv: [1.0, 1.0] },
            MdlVertex { pos: [-2.0, 0.0, 2.0], normal: [-0.5, 0.5, 0.5], uv: [0.0, 1.0] },
        ];
        let meshes = vec![MdlSubMesh {
            material_index: 0,
            indices: vec![0, 4, 3, 0, 3, 2, 0, 2, 1, 0, 1, 4],
            bodypart_idx: 0,
            submodel_idx: 0,
        }];
        let (cavity, stats) = analyze_baked_model_geometry(&vertices, &meshes);
        assert_eq!(cavity.len(), 5);
        assert!(cavity[0] > 0.2, "apex should have positive ridge curvature, got {}", cavity[0]);
        assert!(stats.surface_area > 10.0);
        assert_eq!(stats.triangle_count, 4);
        assert_eq!(stats.degenerate_tris, 0);

        let smooth = compute_smooth_area_normals(&vertices, &meshes);
        assert_eq!(smooth.len(), 5);
        assert!(smooth[0][1] > 0.9, "apex smooth normal should point +Y");
    }

    #[test]
    fn cpp_dxt_roundtrip_and_resize_sobel_work() {
        let mut src = vec![0u8; 8 * 8 * 4];
        for y in 0..8usize {
            for x in 0..8usize {
                let i = (y * 8 + x) * 4;
                src[i] = (x * 32) as u8;
                src[i + 1] = (y * 32) as u8;
                src[i + 2] = 180;
                src[i + 3] = 200;
            }
        }
        for mode in [DxtCodecMode::Dxt1, DxtCodecMode::Dxt3, DxtCodecMode::Dxt5] {
            let encoded = dxt_encode_from_rgba8888(8, 8, &src, mode);
            assert!(!encoded.is_empty());
            let decoded = dxt_decode_to_rgba8888(8, 8, &encoded, mode);
            assert_eq!(decoded.len(), src.len());
            if mode == DxtCodecMode::Dxt5 {
                let avg_a: u32 = decoded.chunks_exact(4).map(|p| p[3] as u32).sum::<u32>() / 64;
                assert!((avg_a as i32 - 200).abs() <= 8, "DXT5 alpha avg {avg_a}");
            }
        }

        let resized = resize_rgba8888(&src, 8, 8, 4, 4, 5, true);
        assert_eq!(resized.len(), 4 * 4 * 4);
        let normals = generate_normal_map_sobel(&src, 8, 8, 2.0, true);
        assert_eq!(normals.len(), src.len());
        let blurred = photocraft_separable_blur(&src, 8, 8, 2.0);
        assert_eq!(blurred.len(), src.len());
    }

    #[test]
    fn cpp_skinning_crc_entropy_and_matcap_work() {
        // Translation +10 on X for bone 0
        let delta = [1.0, 0.0, 0.0, 10.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let (pos, norm) = skin_vertices_yup(
            &[1.0, 2.0, 3.0],
            &[0.0, 1.0, 0.0],
            &[0, -1, -1],
            &[1.0, 0.0, 0.0],
            &delta,
        );
        assert!((pos[0] - 11.0).abs() < 1e-4);
        assert!((norm[1] - 1.0).abs() < 1e-4);

        assert_eq!(crc32(b"123456789"), 0xCBF43926);
        assert!(shannon_entropy(&[0xAAu8; 64]) < 0.01);
        let mc = synth_workbench_matcap(1, 32);
        assert_eq!(mc.len(), 32 * 32 * 4);
        assert!(mc[(16 * 32 + 16) * 4] > mc[(16 * 32 + 16) * 4 + 2]); // Red Wax has stronger R than B
    }

    #[test]
    fn cpp_ice_md5_visemes_and_image_dsp_work() {
        let pt = b"\"TestKV\"\n{\n\t\"key\"\t\"val\"\n}\n";
        let ct = ice_crypt_bytes(b"SDhfi878", 0, pt, true);
        assert_ne!(&ct[..8], &pt[..8]);
        let rt = ice_crypt_bytes(b"SDhfi878", 0, &ct, false);
        assert_eq!(rt, pt);

        // RFC-1321 test vector MD5("abc") = 900150983cd24fb0d6963f7d28e17f72
        let md5 = md5_digest(b"abc");
        assert_eq!(md5[0], 0x90);
        assert_eq!(md5[15], 0x72);

        let frames = compile_speech_visemes("Hola amigos!");
        assert!(frames.len() >= 5);
        assert_eq!(frames[0][0], 0.0);

        let mut rgba = vec![100u8; 16 * 16 * 4];
        img_paint_brush_segment(&mut rgba, 16, 16, [2.0, 2.0], [12.0, 12.0], 3.0, 0.7, 1.0, [240, 20, 20], false);
        let mid = (8 * 16 + 8) * 4;
        assert!(rgba[mid] > 200);
        img_invert(&mut rgba);
        assert!(rgba[mid] < 60);
    }

    #[test]
    fn cpp_ragdoll_seg_and_substep_work() {
        let (s, t, _, _) = closest_pts_seg_seg([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]);
        assert!((s - 0.5).abs() < 1e-4 && (t - 0.5).abs() < 1e-4);

        let mut pos = vec![0.0f32, 40.0, 0.0, 0.0, 50.0, 0.0];
        let mut vel = vec![0.0f32; 6];
        let is_sim = [1u8, 1u8];
        let frozen = [0u8, 0u8];
        let rad = [2.0f32, 2.0f32];
        step_floor_ragdoll_substeps(
            0.016, 0.0, None, &mut pos, &mut vel, &is_sim, &frozen, &rad,
            &[[0, 1]], &[[10.0, 0.96]], &[], &[], &[], &[], &[], &[], &[],
        );
        assert!(pos[1] < 40.0);
        let dist = ((pos[3] - pos[0]).powi(2) + (pos[4] - pos[1]).powi(2) + (pos[5] - pos[2]).powi(2)).sqrt();
        assert!((dist - 10.0).abs() < 0.6);
    }

    #[test]
    fn cpp_vtf_pixel_codecs_and_studio_anim_work() {
        let px = [200u8, 120, 40, 255];
        let enc = vtf_encode_uncompressed(12, 1, &px).unwrap(); // BGRA8888
        assert_eq!(enc, vec![40, 120, 200, 255]);
        let dec = vtf_decode_uncompressed(12, 1, &enc).unwrap();
        assert_eq!(dec, px.to_vec());

        let rle = [2u8, 4u8, 100, 0, 200, 0];
        assert!((extract_anim_value(&rle, 0, 0, 0.5) - 50.0).abs() < 1e-4);
        assert!((extract_anim_value(&rle, 0, 3, 0.5) - 100.0).abs() < 1e-4);
    }
}

/// Encrypts/decrypts bytes via C++17 Valve ICE (VICE) cipher.
pub fn ice_crypt_bytes(key: &[u8], level: u32, src: &[u8], encrypt: bool) -> Vec<u8> {
    let mut dst = vec![0u8; src.len()];
    unsafe {
        ts_ice_crypt_bytes(
            key.as_ptr(),
            key.len() as u32,
            level,
            src.as_ptr(),
            dst.as_mut_ptr(),
            src.len() as u32,
            u8::from(encrypt),
        );
    }
    dst
}

/// RFC-1321 MD5 128-bit digest in C++17.
pub fn md5_digest(data: &[u8]) -> [u8; 16] {
    let mut out = [0u8; 16];
    unsafe { ts_md5_digest(data.as_ptr(), data.len() as u32, out.as_mut_ptr()) };
    out
}

/// Compiles UTF-8 dialogue text into `[time_sec, jaw, smile, pucker, funnel, bite, press, part, stretch, upper_raise, lower_lip]` keyframes in C++17.
pub fn compile_speech_visemes(text: &str) -> Vec<[f32; 11]> {
    let bytes = text.as_bytes();
    let cap = bytes.len() + 4;
    let mut buf = vec![0.0f32; cap * 11];
    let n = unsafe {
        ts_compile_speech_visemes(bytes.as_ptr(), bytes.len() as u32, buf.as_mut_ptr(), cap as u32)
    } as usize;
    buf.truncate(n.min(cap) * 11);
    buf.chunks_exact(11).map(|c| c.try_into().unwrap()).collect()
}

/// Maps a Source VDAT phoneme token to 10 Faceposer weights in C++17.
pub fn phoneme_to_viseme_10(phoneme: &str) -> [f32; 10] {
    let mut out = [0.0f32; 10];
    let b = phoneme.as_bytes();
    unsafe { ts_phoneme_to_viseme_10(b.as_ptr(), b.len() as u32, out.as_mut_ptr()) };
    out
}

pub fn img_paint_brush_segment(rgba: &mut [u8], w: u32, h: u32, p0: [f32; 2], p1: [f32; 2], radius: f32, hardness: f32, opacity: f32, rgb: [u8; 3], erase: bool) {
    if rgba.len() < (w as usize) * (h as usize) * 4 { return; }
    unsafe { ts_img_paint_brush_segment(rgba.as_mut_ptr(), w, h, p0[0], p0[1], p1[0], p1[1], radius, hardness, opacity, rgb[0], rgb[1], rgb[2], u8::from(erase)) };
}

pub fn img_flood_fill(rgba: &mut [u8], w: u32, h: u32, start_x: i32, start_y: i32, fill_rgba: [u8; 4], tolerance: u8) {
    let n = (w as usize) * (h as usize);
    if n == 0 || rgba.len() < n * 4 { return; }
    let mut vis = vec![0u8; n];
    let mut stk = vec![0i32; n * 2];
    unsafe { ts_img_flood_fill(rgba.as_mut_ptr(), w, h, start_x, start_y, fill_rgba[0], fill_rgba[1], fill_rgba[2], fill_rgba[3], tolerance, vis.as_mut_ptr(), stk.as_mut_ptr()) };
}

pub fn img_composite_layer_over(dst_rgba: &mut [u8], src_rgba: &[u8], blend_mode: u32, opacity: f32) {
    let px = (dst_rgba.len().min(src_rgba.len()) / 4) as u32;
    if px == 0 { return; }
    unsafe { ts_img_composite_layer_over(dst_rgba.as_mut_ptr(), src_rgba.as_ptr(), px, blend_mode, opacity) };
}

pub fn img_brightness_contrast_hsl(rgba: &mut [u8], brightness: f32, contrast: f32, hue_deg: f32, sat_pct: f32) {
    unsafe { ts_img_brightness_contrast_hsl(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, brightness, contrast, hue_deg, sat_pct) };
}

pub fn img_temperature_tint(rgba: &mut [u8], temperature: f32, tint: f32) {
    unsafe { ts_img_temperature_tint(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, temperature, tint) };
}

pub fn img_levels(rgba: &mut [u8], in_black: u8, gamma: f32, in_white: u8) {
    unsafe { ts_img_levels(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, in_black, gamma, in_white) };
}

pub fn img_exposure(rgba: &mut [u8], ev: f32) {
    unsafe { ts_img_exposure(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, ev) };
}

pub fn img_color_balance(rgba: &mut [u8], midtones: [f32; 3], preserve_luma: bool) {
    unsafe { ts_img_color_balance(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, midtones[0], midtones[1], midtones[2], u8::from(preserve_luma)) };
}

pub fn img_posterize(rgba: &mut [u8], levels: u8) {
    unsafe { ts_img_posterize(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, levels) };
}

pub fn img_threshold(rgba: &mut [u8], threshold: u8) {
    unsafe { ts_img_threshold(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, threshold) };
}

pub fn img_gaussian_blur(src_rgba: &[u8], w: u32, h: u32, sigma: f32) -> Vec<u8> {
    let n = (w as usize) * (h as usize);
    if n == 0 || src_rgba.len() < n * 4 { return src_rgba.to_vec(); }
    let mut prem = vec![0.0f32; n * 4];
    let mut tmp = vec![0.0f32; n * 4];
    let mut dst = vec![0u8; n * 4];
    unsafe { ts_img_gaussian_blur(src_rgba.as_ptr(), w, h, sigma, prem.as_mut_ptr(), tmp.as_mut_ptr(), dst.as_mut_ptr()) };
    dst
}

pub fn img_sharpen(rgba: &mut [u8], w: u32, h: u32, amount: f32) {
    let n = (w as usize) * (h as usize);
    if n == 0 || rgba.len() < n * 4 { return; }
    let mut prem = vec![0.0f32; n * 4];
    let mut tmp = vec![0.0f32; n * 4];
    let mut blur = vec![0u8; n * 4];
    unsafe { ts_img_sharpen(rgba.as_mut_ptr(), w, h, amount, prem.as_mut_ptr(), tmp.as_mut_ptr(), blur.as_mut_ptr()) };
}

pub fn img_pixelate(src_rgba: &[u8], w: u32, h: u32, block_px: u32) -> Vec<u8> {
    let n = (w as usize) * (h as usize);
    if n == 0 || src_rgba.len() < n * 4 { return src_rgba.to_vec(); }
    let mut dst = vec![0u8; n * 4];
    unsafe { ts_img_pixelate(src_rgba.as_ptr(), dst.as_mut_ptr(), w, h, block_px) };
    dst
}

pub fn img_grayscale(rgba: &mut [u8]) {
    unsafe { ts_img_grayscale(rgba.as_mut_ptr(), (rgba.len() / 4) as u32) };
}

pub fn img_invert(rgba: &mut [u8]) {
    unsafe { ts_img_invert(rgba.as_mut_ptr(), (rgba.len() / 4) as u32) };
}

pub fn img_vignette(rgba: &mut [u8], w: u32, h: u32, strength: f32) {
    if rgba.len() < (w as usize) * (h as usize) * 4 { return; }
    unsafe { ts_img_vignette(rgba.as_mut_ptr(), w, h, strength) };
}

pub fn img_auto_levels(rgba: &mut [u8]) {
    unsafe { ts_img_auto_levels(rgba.as_mut_ptr(), (rgba.len() / 4) as u32) };
}

pub fn img_shadows_highlights_vibrance(rgba: &mut [u8], shadows: f32, highlights: f32, vibrance: f32) {
    unsafe { ts_img_shadows_highlights_vibrance(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, shadows, highlights, vibrance) };
}

pub fn img_color_to_alpha(rgba: &mut [u8], target_rgb: [u8; 3], tolerance: u8) {
    unsafe { ts_img_color_to_alpha(rgba.as_mut_ptr(), (rgba.len() / 4) as u32, target_rgb[0], target_rgb[1], target_rgb[2], tolerance) };
}

pub fn img_flip_horizontal(rgba: &mut [u8], w: u32, h: u32) {
    if rgba.len() < (w as usize) * (h as usize) * 4 { return; }
    unsafe { ts_img_flip_horizontal(rgba.as_mut_ptr(), w, h) };
}

pub fn img_flip_vertical(rgba: &mut [u8], w: u32, h: u32) {
    if rgba.len() < (w as usize) * (h as usize) * 4 { return; }
    unsafe { ts_img_flip_vertical(rgba.as_mut_ptr(), w, h) };
}

pub fn img_rotate_90_cw(src_rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let n = (w as usize) * (h as usize);
    if n == 0 || src_rgba.len() < n * 4 { return Vec::new(); }
    let mut dst = vec![0u8; n * 4];
    unsafe { ts_img_rotate_90_cw(src_rgba.as_ptr(), w, h, dst.as_mut_ptr()) };
    dst
}

pub fn closest_pts_seg_seg(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> (f32, f32, [f32; 3], [f32; 3]) {
    let mut out = [0.0f32; 8];
    unsafe { ts_closest_pts_seg_seg(a.as_ptr(), b.as_ptr(), c.as_ptr(), d.as_ptr(), out.as_mut_ptr()) };
    (out[0], out[1], [out[2], out[3], out[4]], [out[5], out[6], out[7]])
}

#[allow(clippy::too_many_arguments)]
pub fn step_floor_ragdoll_substeps(
    dt: f32,
    floor_y: f32,
    grabbed: Option<(usize, [f32; 3])>,
    pos_xyz: &mut [f32],
    vel_xyz: &mut [f32],
    is_sim: &[u8],
    frozen: &[u8],
    bone_radius: &[f32],
    constraints_ab: &[[u32; 2]],
    constraints_param: &[[f32; 2]],
    min_c_ab: &[[u32; 2]],
    min_c_param: &[[f32; 2]],
    cone_gpc: &[[u32; 3]],
    cone_cos_max: &[f32],
    colliders_ab: &[[u32; 2]],
    collider_pairs_ij: &[[u32; 2]],
    collider_pairs_min_d: &[f32],
) {
    let nb = is_sim.len();
    if nb == 0 || pos_xyz.len() < nb * 3 || vel_xyz.len() < nb * 3 { return; }
    let mut pre = vec![0.0f32; nb * 3];
    let (gb, gp_arr) = match grabbed {
        Some((idx, p)) => (idx as i32, p),
        None => (-1, [0.0; 3]),
    };
    let gptr = if gb >= 0 { gp_arr.as_ptr() } else { std::ptr::null() };
    unsafe {
        ts_step_floor_ragdoll_substeps(
            dt, floor_y, gb, gptr, nb as u32,
            pos_xyz.as_mut_ptr(), vel_xyz.as_mut_ptr(), pre.as_mut_ptr(),
            is_sim.as_ptr(), frozen.as_ptr(), bone_radius.as_ptr(),
            constraints_ab.len().min(constraints_param.len()) as u32,
            constraints_ab.as_ptr() as *const u32, constraints_param.as_ptr() as *const f32,
            min_c_ab.len().min(min_c_param.len()) as u32,
            min_c_ab.as_ptr() as *const u32, min_c_param.as_ptr() as *const f32,
            cone_gpc.len().min(cone_cos_max.len()) as u32,
            cone_gpc.as_ptr() as *const u32, cone_cos_max.as_ptr(),
            colliders_ab.as_ptr() as *const u32,
            collider_pairs_ij.len().min(collider_pairs_min_d.len()) as u32,
            collider_pairs_ij.as_ptr() as *const u32, collider_pairs_min_d.as_ptr(),
        );
    }
}

pub fn vtf_decode_uncompressed(fmt_id: i32, pixel_count: u32, src: &[u8]) -> Option<Vec<u8>> {
    if pixel_count == 0 {
        return Some(Vec::new());
    }
    let mut out = vec![0u8; (pixel_count as usize) * 4];
    let ok = unsafe { ts_vtf_decode_uncompressed(fmt_id, pixel_count, src.as_ptr(), src.len() as u32, out.as_mut_ptr()) };
    (ok != 0).then_some(out)
}

pub fn vtf_encode_uncompressed(fmt_id: i32, pixel_count: u32, src_rgba: &[u8]) -> Option<Vec<u8>> {
    if pixel_count == 0 {
        return Some(Vec::new());
    }
    if src_rgba.len() < (pixel_count as usize) * 4 {
        return None;
    }
    let mut dst = vec![0u8; (pixel_count as usize) * 16];
    let mut written = 0u32;
    let ok = unsafe { ts_vtf_encode_uncompressed(fmt_id, pixel_count, src_rgba.as_ptr(), dst.as_mut_ptr(), &mut written) };
    if ok != 0 {
        dst.truncate(written as usize);
        Some(dst)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub fn vtf_generate_normal_map(
    src_rgba: &[u8], w: u32, h: u32, kernel_id: u32, height_id: u32, alpha_id: u32, scale: f32,
) -> Vec<u8> {
    let n = (w as usize) * (h as usize);
    if n == 0 || src_rgba.len() < n * 4 {
        return Vec::new();
    }
    let mut heights = vec![0.0f32; n];
    let mut dst = vec![0u8; n * 4];
    unsafe {
        ts_vtf_generate_normal_map(src_rgba.as_ptr(), w, h, kernel_id, height_id, alpha_id, scale, heights.as_mut_ptr(), dst.as_mut_ptr());
    }
    dst
}

pub fn extract_anim_value(src: &[u8], ptr: usize, frame_k: i32, scale: f32) -> f32 {
    unsafe { ts_extract_anim_value(src.as_ptr(), src.len() as u32, ptr as u32, frame_k, scale) }
}

pub fn decode_quat48_rle(bytes: &[u8], off: usize) -> Option<[f32; 4]> {
    let mut q = [0.0f32; 4];
    let ok = unsafe { ts_decode_quat48_rle(bytes.as_ptr(), bytes.len() as u32, off as u32, q.as_mut_ptr()) };
    (ok != 0).then_some(q)
}

pub fn decode_quat64_rle(bytes: &[u8], off: usize) -> Option<[f32; 4]> {
    let mut q = [0.0f32; 4];
    let ok = unsafe { ts_decode_quat64_rle(bytes.as_ptr(), bytes.len() as u32, off as u32, q.as_mut_ptr()) };
    (ok != 0).then_some(q)
}

#[allow(clippy::too_many_arguments)]
pub fn skin_from_world_posed_flex(
    bind_pos_yup: &[[f32; 3]],
    bind_norm_yup: &[[f32; 3]],
    vw_bones_3: &[[i32; 3]],
    vw_weights_3: &[[f32; 3]],
    vw_counts: &[u8],
    skin_mats_3x4: &[[[f32; 4]; 3]],
    offset_yup: [f32; 3],
    flex_deltas_src: Option<&[([f32; 3], [f32; 3])]>,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let vc = bind_pos_yup.len();
    let bc = skin_mats_3x4.len() as u32;
    if vc == 0 || bc == 0 {
        return (bind_pos_yup.to_vec(), bind_norm_yup.to_vec());
    }
    let mut out_pos = vec![[0.0f32; 3]; vc];
    let mut out_norm = vec![[0.0f32; 3]; vc];
    let flex_ptr = match flex_deltas_src {
        Some(f) if f.len() >= vc => f.as_ptr() as *const f32,
        _ => std::ptr::null(),
    };
    unsafe {
        ts_skin_from_world_posed_flex(
            bind_pos_yup.as_ptr() as *const f32,
            bind_norm_yup.as_ptr() as *const f32,
            vw_bones_3.as_ptr() as *const i32,
            vw_weights_3.as_ptr() as *const f32,
            vw_counts.as_ptr(),
            vc as u32,
            skin_mats_3x4.as_ptr() as *const f32,
            bc,
            offset_yup.as_ptr(),
            flex_ptr,
            out_pos.as_mut_ptr() as *mut f32,
            out_norm.as_mut_ptr() as *mut f32,
        );
    }
    (out_pos, out_norm)
}

#[allow(clippy::too_many_arguments)]
pub fn step_jiggle_bones_v49(
    jiggle_list: &[NativeJiggleBoneParams],
    total_bones: usize,
    lin_acc_yup: [f32; 3],
    dt: f32,
    posed_axes: &[[[f32; 3]; 3]],
    jiggle_angles: &mut [[f32; 2]],
    jiggle_vels: &mut [[f32; 2]],
    base_offsets: &mut [[f32; 3]],
    base_vels: &mut [[f32; 3]],
    boing_phase: f32,
) -> bool {
    if jiggle_list.is_empty() || jiggle_angles.len() < total_bones || jiggle_vels.len() < total_bones {
        return false;
    }
    let bo_ptr = if base_offsets.len() >= total_bones { base_offsets.as_mut_ptr() as *mut f32 } else { std::ptr::null_mut() };
    let bv_ptr = if base_vels.len() >= total_bones { base_vels.as_mut_ptr() as *mut f32 } else { std::ptr::null_mut() };
    let res = unsafe {
        ts_step_jiggle_bones_v49(
            jiggle_list.as_ptr(),
            jiggle_list.len() as u32,
            total_bones as u32,
            lin_acc_yup.as_ptr(),
            dt,
            posed_axes.as_ptr() as *const f32,
            jiggle_angles.as_mut_ptr() as *mut f32,
            jiggle_vels.as_mut_ptr() as *mut f32,
            bo_ptr,
            bv_ptr,
            boing_phase,
        )
    };
    res != 0
}
