#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Computes closest points between line segments AB and CD.
/// Writes `[s, t, pax, pay, paz, pbx, pby, pbz]`.
void ts_closest_pts_seg_seg(
    const float a[3],
    const float b[3],
    const float c[3],
    const float d[3],
    float out_st_pa_pb[8]
);

/// Executes the XPBD floor-ragdoll physics step (8 substeps, distance constraints,
/// minimum-separation constraints, joint cone anti-foldback, solid capsule self-collision,
/// floor clamping & dead-sleep damping) in C++17.
///
/// Flat POD buffers keep Win7 zero-CRT compatibility:
/// - `pos_xyz`, `vel_xyz`, `pre_pos_xyz`: `nb * 3` floats
/// - `is_sim`, `frozen`: `nb` u8 booleans
/// - `bone_radius`: `nb` floats
/// - `constraints_ab`: `num_constraints * 2` u32; `constraints_param`: `num_constraints * 2` f32 (`rest_len, stiffness`)
/// - `min_c_ab`: `num_min_c * 2` u32; `min_c_param`: `num_min_c * 2` f32 (`min_len, stiffness`)
/// - `cone_gpc`: `num_cones * 3` u32; `cone_cos_max`: `num_cones` f32
/// - `colliders_ab`: `num_colliders * 2` u32
/// - `collider_pairs_ij`: `num_pairs * 2` u32; `collider_pairs_min_d`: `num_pairs` f32
void ts_step_floor_ragdoll_substeps(
    float dt,
    float floor_y,
    int32_t grabbed_bone,
    const float grabbed_target_xyz[3],
    uint32_t nb,
    float* pos_xyz,
    float* vel_xyz,
    float* pre_pos_xyz,
    const uint8_t* is_sim,
    const uint8_t* frozen,
    const float* bone_radius,
    uint32_t num_constraints,
    const uint32_t* constraints_ab,
    const float* constraints_param,
    uint32_t num_min_c,
    const uint32_t* min_c_ab,
    const float* min_c_param,
    uint32_t num_cones,
    const uint32_t* cone_gpc,
    const float* cone_cos_max,
    const uint32_t* colliders_ab,
    uint32_t num_pairs,
    const uint32_t* collider_pairs_ij,
    const float* collider_pairs_min_d
);

#ifdef __cplusplus
}
#endif
