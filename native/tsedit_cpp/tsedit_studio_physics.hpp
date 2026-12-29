#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Vertex skinning & StudioMDL bone-matrix math in native C++17.
void ts_angle_quaternion_source(const float euler_rad[3], float out_quat_xyzw[4]);
void ts_quat_slerp(const float a_xyzw[4], const float b_xyzw[4], float t, float out_xyzw[4]);

/// Applies linear-blend bone skinning over vertex arrays using precomputed 3x4 Y-up delta matrices.
/// `delta_mats`: 12 floats per bone (row-major 3x4: [r00,r01,r02,tx, r10,r11,r12,ty, r20,r21,r22,tz]).
/// `weights_indices`: 3 bone indices (i32) + 3 weights (f32) interleaved or passed as separate flat arrays.
void ts_skin_vertices_yup(
    const float* bind_pos_xyz,
    const float* bind_norm_xyz,
    uint32_t vert_count,
    const int32_t* bone_ids_3,
    const float* bone_weights_3,
    const float* delta_mats_3x4,
    uint32_t bone_count,
    float* out_pos_xyz,
    float* out_norm_xyz
);

/// Synthesizes a Blender Workbench style 256x256 RGBA8888 MatCap lookup texture cleanly in C++.
void ts_synth_workbench_matcap(uint32_t preset_id, uint32_t size, uint8_t* out_rgba);

/// Computes IEEE-802.3 CRC32 over an arbitrary byte span in C++17.
uint32_t ts_crc32_bytes(const uint8_t* data, uint32_t len, uint32_t initial_crc);

/// Computes 256-bin Shannon entropy [0.0..8.0 bits/byte] for PE/DLL & binary file inspection.
float ts_compute_shannon_entropy(const uint8_t* data, uint32_t len);

/// Analyzes WAV PCM 16-bit mono/stereo audio and writes up to `max_frames` RMS/ZCR energy envelope tuples (time_sec, rms, zcr).
uint32_t ts_analyze_wav_pcm_envelope(
    const uint8_t* wav_bytes,
    uint32_t wav_len,
    float frame_step_sec,
    float* out_frames_tr_zcr_3,
    uint32_t max_frames
);

#ifdef __cplusplus
}
#endif
