#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct TsMeshStats {
    float surface_area;
    float avg_edge_length;
    float bounding_radius;
    float centroid[3];
    uint32_t triangle_count;
    uint32_t degenerate_tris;
} TsMeshStats;

/// Computes geometric diagnostics (surface area, average edge length, bounding sphere,
/// centroid, degenerate count) and Blender-Workbench-style discrete Laplace-Beltrami
/// vertex curvature/cavity values in [-1.0, +1.0] (negative = valley/crevice, positive = ridge).
void ts_analyze_mesh_and_cavity(
    const float* positions,
    const float* normals,
    uint32_t vert_count,
    const uint32_t* indices,
    uint32_t idx_count,
    float* scratch_accum_xyz,
    float* scratch_accum_w,
    float* out_cavity,
    TsMeshStats* out_stats
);

/// Computes area-and-angle-weighted smooth normals across indexed triangle soup.
void ts_smooth_area_normals(
    const float* positions,
    uint32_t vert_count,
    const uint32_t* indices,
    uint32_t idx_count,
    float* scratch_normals_xyz,
    float* out_normals_xyz
);

#ifdef __cplusplus
}
#endif
