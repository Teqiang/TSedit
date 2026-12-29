#include "tsedit_mesh.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::geo {

struct Vec3 {
    float x;
    float y;
    float z;

    constexpr Vec3() : x(0.0f), y(0.0f), z(0.0f) {}
    constexpr Vec3(float px, float py, float pz) : x(px), y(py), z(pz) {}

    constexpr Vec3 operator+(const Vec3& r) const { return Vec3(x + r.x, y + r.y, z + r.z); }
    constexpr Vec3 operator-(const Vec3& r) const { return Vec3(x - r.x, y - r.y, z - r.z); }
    constexpr Vec3 operator*(float s) const { return Vec3(x * s, y * s, z * s); }

    constexpr float dot(const Vec3& r) const { return x * r.x + y * r.y + z * r.z; }
    constexpr Vec3 cross(const Vec3& r) const {
        return Vec3(
            y * r.z - z * r.y,
            z * r.x - x * r.z,
            x * r.y - y * r.x
        );
    }
    inline float length() const { return std::sqrt(x * x + y * y + z * z); }
    inline Vec3 normalized_or(const Vec3& fallback) const {
        const float len2 = x * x + y * y + z * z;
        if (len2 <= 1e-12f) {
            return fallback;
        }
        const float inv = 1.0f / std::sqrt(len2);
        return Vec3(x * inv, y * inv, z * inv);
    }
};

static inline Vec3 load_vec3(const float* buf, uint32_t idx) {
    const size_t base = static_cast<size_t>(idx) * 3;
    return Vec3(buf[base], buf[base + 1], buf[base + 2]);
}

static inline void accum_vec3(float* buf, uint32_t idx, const Vec3& v) {
    const size_t base = static_cast<size_t>(idx) * 3;
    buf[base] += v.x;
    buf[base + 1] += v.y;
    buf[base + 2] += v.z;
}

static inline void store_vec3(float* buf, uint32_t idx, const Vec3& v) {
    const size_t base = static_cast<size_t>(idx) * 3;
    buf[base] = v.x;
    buf[base + 1] = v.y;
    buf[base + 2] = v.z;
}

static inline float corner_angle(const Vec3& a, const Vec3& b) {
    const float da = a.length();
    const float db = b.length();
    if (da <= 1e-8f || db <= 1e-8f) {
        return 0.0f;
    }
    const float c = std::clamp(a.dot(b) / (da * db), -1.0f, 1.0f);
    return std::acos(c);
}

}  // namespace tsedit::geo

extern "C" void ts_analyze_mesh_and_cavity(
    const float* positions,
    const float* normals,
    uint32_t vert_count,
    const uint32_t* indices,
    uint32_t idx_count,
    float* scratch_accum_xyz,
    float* scratch_accum_w,
    float* out_cavity,
    TsMeshStats* out_stats
) {
    using namespace tsedit::geo;

    if (out_stats != nullptr) {
        std::memset(out_stats, 0, sizeof(TsMeshStats));
    }
    if (!positions || !normals || vert_count == 0) {
        return;
    }
    if (out_cavity) {
        std::memset(out_cavity, 0, static_cast<size_t>(vert_count) * sizeof(float));
    }
    if (scratch_accum_xyz && scratch_accum_w) {
        std::memset(scratch_accum_xyz, 0, static_cast<size_t>(vert_count) * 3 * sizeof(float));
        std::memset(scratch_accum_w, 0, static_cast<size_t>(vert_count) * sizeof(float));
    }

    Vec3 min_b = load_vec3(positions, 0);
    Vec3 max_b = min_b;
    Vec3 sum_p(0.0f, 0.0f, 0.0f);
    for (uint32_t i = 0; i < vert_count; ++i) {
        const Vec3 p = load_vec3(positions, i);
        min_b.x = std::min(min_b.x, p.x);
        min_b.y = std::min(min_b.y, p.y);
        min_b.z = std::min(min_b.z, p.z);
        max_b.x = std::max(max_b.x, p.x);
        max_b.y = std::max(max_b.y, p.y);
        max_b.z = std::max(max_b.z, p.z);
        sum_p = sum_p + p;
    }
    const Vec3 centroid = sum_p * (1.0f / static_cast<float>(vert_count));
    float max_r2 = 0.0f;
    for (uint32_t i = 0; i < vert_count; ++i) {
        const Vec3 d = load_vec3(positions, i) - centroid;
        max_r2 = std::max(max_r2, d.dot(d));
    }

    double total_area = 0.0;
    double edge_len_sum = 0.0;
    uint32_t tri_count = 0;
    uint32_t deg_count = 0;

    if (indices && idx_count >= 3) {
        const uint32_t tri_total = idx_count / 3;
        tri_count = tri_total;
        for (uint32_t t = 0; t < tri_total; ++t) {
            const uint32_t i0 = indices[static_cast<size_t>(t) * 3];
            const uint32_t i1 = indices[static_cast<size_t>(t) * 3 + 1];
            const uint32_t i2 = indices[static_cast<size_t>(t) * 3 + 2];
            if (i0 >= vert_count || i1 >= vert_count || i2 >= vert_count) {
                ++deg_count;
                continue;
            }
            const Vec3 p0 = load_vec3(positions, i0);
            const Vec3 p1 = load_vec3(positions, i1);
            const Vec3 p2 = load_vec3(positions, i2);

            const Vec3 e0 = p1 - p0;
            const Vec3 e1 = p2 - p1;
            const Vec3 e2 = p0 - p2;
            const float l0 = e0.length();
            const float l1 = e1.length();
            const float l2 = e2.length();
            edge_len_sum += static_cast<double>(l0 + l1 + l2);

            const float double_area = e0.cross(p2 - p0).length();
            const float area = 0.5f * double_area;
            if (area <= 1e-8f || i0 == i1 || i1 == i2 || i2 == i0) {
                ++deg_count;
                continue;
            }
            total_area += static_cast<double>(area);

            if (scratch_accum_xyz && scratch_accum_w && out_cavity) {
                const float w01 = 1.0f / std::max(l0, 1e-4f);
                const float w12 = 1.0f / std::max(l1, 1e-4f);
                const float w20 = 1.0f / std::max(l2, 1e-4f);

                accum_vec3(scratch_accum_xyz, i0, p1 * w01 + p2 * w20);
                scratch_accum_w[i0] += (w01 + w20);

                accum_vec3(scratch_accum_xyz, i1, p0 * w01 + p2 * w12);
                scratch_accum_w[i1] += (w01 + w12);

                accum_vec3(scratch_accum_xyz, i2, p0 * w20 + p1 * w12);
                scratch_accum_w[i2] += (w20 + w12);
            }
        }
    }

    const float avg_edge = (tri_count > 0)
        ? static_cast<float>(edge_len_sum / static_cast<double>(tri_count * 3))
        : 1.0f;
    const float curv_scale = std::max(avg_edge * 0.42f, 1e-3f);

    if (scratch_accum_xyz && scratch_accum_w && out_cavity) {
        for (uint32_t v = 0; v < vert_count; ++v) {
            const float w = scratch_accum_w[v];
            if (w <= 1e-8f) {
                out_cavity[v] = 0.0f;
                continue;
            }
            const Vec3 p = load_vec3(positions, v);
            const Vec3 n = load_vec3(normals, v).normalized_or(Vec3(0.0f, 1.0f, 0.0f));
            const Vec3 avg_neighbor = load_vec3(scratch_accum_xyz, v) * (1.0f / w);
            // Positive => vertex sticks outward relative to neighbors (convex ridge)
            // Negative => vertex sits recessed relative to neighbors (concave valley/cavity)
            const float raw_curv = -(avg_neighbor - p).dot(n);
            out_cavity[v] = std::tanh(raw_curv / curv_scale);
        }
    }

    if (out_stats != nullptr) {
        out_stats->surface_area = static_cast<float>(total_area);
        out_stats->avg_edge_length = (tri_count > 0) ? avg_edge : 0.0f;
        out_stats->bounding_radius = std::sqrt(max_r2);
        out_stats->centroid[0] = centroid.x;
        out_stats->centroid[1] = centroid.y;
        out_stats->centroid[2] = centroid.z;
        out_stats->triangle_count = tri_count;
        out_stats->degenerate_tris = deg_count;
    }
}

extern "C" void ts_smooth_area_normals(
    const float* positions,
    uint32_t vert_count,
    const uint32_t* indices,
    uint32_t idx_count,
    float* scratch_normals_xyz,
    float* out_normals_xyz
) {
    using namespace tsedit::geo;

    if (!positions || !scratch_normals_xyz || !out_normals_xyz || vert_count == 0) {
        return;
    }
    std::memset(scratch_normals_xyz, 0, static_cast<size_t>(vert_count) * 3 * sizeof(float));

    if (indices && idx_count >= 3) {
        const uint32_t tri_total = idx_count / 3;
        for (uint32_t t = 0; t < tri_total; ++t) {
            const uint32_t i0 = indices[static_cast<size_t>(t) * 3];
            const uint32_t i1 = indices[static_cast<size_t>(t) * 3 + 1];
            const uint32_t i2 = indices[static_cast<size_t>(t) * 3 + 2];
            if (i0 >= vert_count || i1 >= vert_count || i2 >= vert_count) {
                continue;
            }
            const Vec3 p0 = load_vec3(positions, i0);
            const Vec3 p1 = load_vec3(positions, i1);
            const Vec3 p2 = load_vec3(positions, i2);

            const Vec3 face_vec = (p1 - p0).cross(p2 - p0);
            const Vec3 fn = face_vec.normalized_or(Vec3(0.0f, 1.0f, 0.0f));
            const float area = 0.5f * face_vec.length();
            if (area <= 1e-10f) {
                continue;
            }

            const float a0 = corner_angle(p1 - p0, p2 - p0);
            const float a1 = corner_angle(p2 - p1, p0 - p1);
            const float a2 = corner_angle(p0 - p2, p1 - p2);

            accum_vec3(scratch_normals_xyz, i0, fn * (area * a0));
            accum_vec3(scratch_normals_xyz, i1, fn * (area * a1));
            accum_vec3(scratch_normals_xyz, i2, fn * (area * a2));
        }
    }

    for (uint32_t v = 0; v < vert_count; ++v) {
        const Vec3 n = load_vec3(scratch_normals_xyz, v).normalized_or(Vec3(0.0f, 1.0f, 0.0f));
        store_vec3(out_normals_xyz, v, n);
    }
}
