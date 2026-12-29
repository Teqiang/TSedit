#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// POD mirror of MDL v49 `mstudiojigglebone_t` parameters used by `ts_step_jiggle_bones_v49`.
typedef struct TsJiggleBoneParams {
    int32_t bone_index;
    int32_t parent_index;
    int32_t flags;
    float length;
    float yaw_stiffness;
    float yaw_damping;
    float pitch_stiffness;
    float pitch_damping;
    float angle_limit_rad;
    float min_yaw_rad;
    float max_yaw_rad;
    float yaw_friction;
    float yaw_bounce;
    float min_pitch_rad;
    float max_pitch_rad;
    float pitch_friction;
    float pitch_bounce;
    float base_stiffness;
    float base_damping;
    float base_min_left;
    float base_max_left;
    float base_min_up;
    float base_max_up;
    float base_min_forward;
    float base_max_forward;
    float boing_impact_speed;
    float boing_damping_rate;
    float boing_frequency;
    float boing_amplitude;
} TsJiggleBoneParams;

/// Source `ExtractAnimValue` for `mstudioanimvalue_t` RLE streams.
float ts_extract_anim_value(const uint8_t* src, uint32_t src_len, uint32_t ptr, int32_t frame_k, float scale);

/// Source `Quaternion48` (16:16:15:1) unpacker (`STUDIO_ANIM_RAWROT`).
uint8_t ts_decode_quat48_rle(const uint8_t* bytes, uint32_t len, uint32_t off, float out_xyzw[4]);

/// Source `Quaternion64` (21:21:21:1) unpacker (`STUDIO_ANIM_RAWROT2`).
uint8_t ts_decode_quat64_rle(const uint8_t* bytes, uint32_t len, uint32_t off, float out_xyzw[4]);

/// Skins Y-up model vertices using precomputed Source 3x4 `skin_mats` (`nb * 12` floats) and optional `flex_deltas_src` (`nv * 6` floats).
void ts_skin_from_world_posed_flex(
    const float* bind_pos_yup,
    const float* bind_norm_yup,
    const int32_t* vw_bones_3,
    const float* vw_weights_3,
    const uint8_t* vw_counts,
    uint32_t vert_count,
    const float* skin_mats_3x4,
    uint32_t bone_count,
    const float offset_yup[3],
    const float* flex_deltas_src_6,
    float* out_pos_yup,
    float* out_norm_yup
);

/// Evaluates sorted MDL v49 jigglebones in parent-to-child order. Returns 1 if any bone remains active.
uint8_t ts_step_jiggle_bones_v49(
    const TsJiggleBoneParams* jiggle_list,
    uint32_t jiggle_count,
    uint32_t total_bones,
    const float lin_acc_yup[3],
    float dt,
    const float* posed_axes_9,
    float* io_angles_2,
    float* io_vels_2,
    float* io_base_offsets_3,
    float* io_base_vels_3,
    float boing_phase
);

#ifdef __cplusplus
}
#endif
