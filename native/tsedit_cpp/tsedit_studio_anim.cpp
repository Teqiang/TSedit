#include "tsedit_studio_anim.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::sanm {

static inline void norm_quat(float q[4]) {
    const float l = std::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if (l > 1e-6f) {
        const float inv = 1.0f / l;
        q[0] *= inv; q[1] *= inv; q[2] *= inv; q[3] *= inv;
    } else {
        q[0] = q[1] = q[2] = 0.0f; q[3] = 1.0f;
    }
}

static inline void mul_pt_3x4(const float* m, const float p[3], float out[3]) {
    out[0] = m[0] * p[0] + m[1] * p[1] + m[2]  * p[2] + m[3];
    out[1] = m[4] * p[0] + m[5] * p[1] + m[6]  * p[2] + m[7];
    out[2] = m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11];
}

static inline void mul_vec_3x4(const float* m, const float v[3], float out[3]) {
    out[0] = m[0] * v[0] + m[1] * v[1] + m[2]  * v[2];
    out[1] = m[4] * v[0] + m[5] * v[1] + m[6]  * v[2];
    out[2] = m[8] * v[0] + m[9] * v[1] + m[10] * v[2];
}

}  // namespace tsedit::sanm

extern "C" float ts_extract_anim_value(
    const uint8_t* src, uint32_t src_len, uint32_t ptr, int32_t frame_k, float scale
) {
    if (!src) return 0.0f;
    int32_t k = frame_k;
    while (ptr + 2 <= src_len) {
        const int32_t valid = static_cast<int32_t>(src[ptr]);
        const int32_t total = static_cast<int32_t>(src[ptr + 1]);
        if (total <= 0) return 0.0f;
        if (k < total) {
            const int32_t slot = (k >= valid) ? valid : (k + 1);
            const uint32_t val_off = ptr + static_cast<uint32_t>(std::max<int32_t>(slot, 0)) * 2u;
            if (val_off + 2 > src_len) return 0.0f;
            const int16_t raw = static_cast<int16_t>(src[val_off] | (src[val_off + 1] << 8));
            return static_cast<float>(raw) * scale;
        }
        k -= total;
        ptr += (static_cast<uint32_t>(std::max<int32_t>(valid, 0)) + 1u) * 2u;
    }
    return 0.0f;
}

extern "C" uint8_t ts_decode_quat48_rle(const uint8_t* bytes, uint32_t len, uint32_t off, float out_xyzw[4]) {
    if (!bytes || !out_xyzw || off + 6 > len) return 0;
    const uint16_t ux = static_cast<uint16_t>(bytes[off] | (bytes[off + 1] << 8));
    const uint16_t uy = static_cast<uint16_t>(bytes[off + 2] | (bytes[off + 3] << 8));
    const uint16_t uz = static_cast<uint16_t>(bytes[off + 4] | (bytes[off + 5] << 8));
    const float x = (static_cast<int32_t>(ux) - 32768) * (1.0f / 32768.0f);
    const float y = (static_cast<int32_t>(uy) - 32768) * (1.0f / 32768.0f);
    const float z = (static_cast<int32_t>(uz & 0x7FFFu) - 16384) * (1.0f / 16384.0f);
    const float w_abs = std::sqrt(std::max(1.0f - x * x - y * y - z * z, 0.0f));
    out_xyzw[0] = x; out_xyzw[1] = y; out_xyzw[2] = z;
    out_xyzw[3] = (uz & 0x8000u) ? -w_abs : w_abs;
    tsedit::sanm::norm_quat(out_xyzw);
    return 1;
}

extern "C" uint8_t ts_decode_quat64_rle(const uint8_t* bytes, uint32_t len, uint32_t off, float out_xyzw[4]) {
    if (!bytes || !out_xyzw || off + 8 > len) return 0;
    uint64_t raw = 0;
    for (int i = 0; i < 8; ++i) raw |= static_cast<uint64_t>(bytes[off + i]) << (i * 8);
    constexpr uint64_t mask = 0x1FFFFFull;
    const float x = (static_cast<int32_t>(raw & mask) - 1048576) * (1.0f / 1048576.5f);
    const float y = (static_cast<int32_t>((raw >> 21) & mask) - 1048576) * (1.0f / 1048576.5f);
    const float z = (static_cast<int32_t>((raw >> 42) & mask) - 1048576) * (1.0f / 1048576.5f);
    const float w_abs = std::sqrt(std::max(1.0f - x * x - y * y - z * z, 0.0f));
    out_xyzw[0] = x; out_xyzw[1] = y; out_xyzw[2] = z;
    out_xyzw[3] = ((raw >> 63) & 1u) ? -w_abs : w_abs;
    tsedit::sanm::norm_quat(out_xyzw);
    return 1;
}

extern "C" void ts_skin_from_world_posed_flex(
    const float* bind_pos_yup, const float* bind_norm_yup,
    const int32_t* vw_bones_3, const float* vw_weights_3, const uint8_t* vw_counts,
    uint32_t vert_count, const float* skin_mats_3x4, uint32_t bone_count,
    const float offset_yup[3], const float* flex_deltas_src_6,
    float* out_pos_yup, float* out_norm_yup
) {
    if (!bind_pos_yup || !bind_norm_yup || !vw_bones_3 || !vw_weights_3 || !vw_counts || !skin_mats_3x4 || !out_pos_yup || !out_norm_yup) {
        return;
    }
    const float ox = offset_yup ? offset_yup[0] : 0.0f;
    const float oy = offset_yup ? offset_yup[1] : 0.0f;
    const float oz = offset_yup ? offset_yup[2] : 0.0f;

    for (uint32_t vi = 0; vi < vert_count; ++vi) {
        const size_t v3 = static_cast<size_t>(vi) * 3u;
        const float* fd = flex_deltas_src_6 ? (flex_deltas_src_6 + static_cast<size_t>(vi) * 6u) : nullptr;
        const float dpx = fd ? fd[0] : 0.0f, dpy = fd ? fd[1] : 0.0f, dpz = fd ? fd[2] : 0.0f;
        const float dnx = fd ? fd[3] : 0.0f, dny = fd ? fd[4] : 0.0f, dnz = fd ? fd[5] : 0.0f;

        const uint8_t cnt = std::min<uint8_t>(vw_counts[vi], 3);
        if (cnt == 0) {
            out_pos_yup[v3]     = bind_pos_yup[v3] + dpx + ox;
            out_pos_yup[v3 + 1] = bind_pos_yup[v3 + 1] + dpz + oy;
            out_pos_yup[v3 + 2] = bind_pos_yup[v3 + 2] - dpy + oz;
            out_norm_yup[v3]     = bind_norm_yup[v3];
            out_norm_yup[v3 + 1] = bind_norm_yup[v3 + 1];
            out_norm_yup[v3 + 2] = bind_norm_yup[v3 + 2];
            continue;
        }

        const float p_src[3] = {
            bind_pos_yup[v3] + dpx,
            -bind_pos_yup[v3 + 2] + dpy,
            bind_pos_yup[v3 + 1] + dpz
        };
        const float n_src[3] = {
            bind_norm_yup[v3] + dnx,
            -bind_norm_yup[v3 + 2] + dny,
            bind_norm_yup[v3 + 1] + dnz
        };

        float acc_p[3] = {}, acc_n[3] = {}, w_sum = 0.0f;
        for (uint8_t k = 0; k < cnt; ++k) {
            const int32_t bi = vw_bones_3[v3 + k];
            const float w = vw_weights_3[v3 + k];
            if (bi >= 0 && static_cast<uint32_t>(bi) < bone_count && w > 0.0f) {
                w_sum += w;
                const float* m = skin_mats_3x4 + static_cast<size_t>(bi) * 12u;
                float tp[3], tn[3];
                tsedit::sanm::mul_pt_3x4(m, p_src, tp);
                tsedit::sanm::mul_vec_3x4(m, n_src, tn);
                acc_p[0] += tp[0] * w; acc_p[1] += tp[1] * w; acc_p[2] += tp[2] * w;
                acc_n[0] += tn[0] * w; acc_n[1] += tn[1] * w; acc_n[2] += tn[2] * w;
            }
        }

        if (w_sum <= 1e-5f) {
            out_pos_yup[v3]     = bind_pos_yup[v3] + ox;
            out_pos_yup[v3 + 1] = bind_pos_yup[v3 + 1] + oy;
            out_pos_yup[v3 + 2] = bind_pos_yup[v3 + 2] + oz;
            out_norm_yup[v3]     = bind_norm_yup[v3];
            out_norm_yup[v3 + 1] = bind_norm_yup[v3 + 1];
            out_norm_yup[v3 + 2] = bind_norm_yup[v3 + 2];
            continue;
        }

        const float inv_w = 1.0f / w_sum;
        const float px = acc_p[0] * inv_w, py = acc_p[1] * inv_w, pz = acc_p[2] * inv_w;
        float nx = acc_n[0] * inv_w, ny = acc_n[1] * inv_w, nz = acc_n[2] * inv_w;
        const float nlen = std::sqrt(nx * nx + ny * ny + nz * nz);
        if (nlen > 1e-6f) {
            nx /= nlen; ny /= nlen; nz /= nlen;
        } else {
            nx = n_src[0]; ny = n_src[1]; nz = n_src[2];
        }
        out_pos_yup[v3]     = px + ox;
        out_pos_yup[v3 + 1] = pz + oy;
        out_pos_yup[v3 + 2] = -py + oz;
        out_norm_yup[v3]     = nx;
        out_norm_yup[v3 + 1] = nz;
        out_norm_yup[v3 + 2] = -ny;
    }
}

extern "C" uint8_t ts_step_jiggle_bones_v49(
    const TsJiggleBoneParams* jiggle_list, uint32_t jiggle_count, uint32_t total_bones,
    const float lin_acc_yup[3], float dt_in, const float* posed_axes_9,
    float* io_angles_2, float* io_vels_2, float* io_base_offsets_3, float* io_base_vels_3, float boing_phase
) {
    if (!jiggle_list || jiggle_count == 0 || !io_angles_2 || !io_vels_2) return 0;
    const float dt = std::clamp(dt_in, 1.0f / 240.0f, 1.0f / 20.0f);
    constexpr float kRad2Deg = 57.295779513f;
    constexpr float kTau = 6.283185307f;
    const float lx = lin_acc_yup ? lin_acc_yup[0] : 0.0f;
    const float ly = lin_acc_yup ? lin_acc_yup[1] : 0.0f;
    const float lz = lin_acc_yup ? lin_acc_yup[2] : 0.0f;
    const float acc_len = std::sqrt(lx * lx + ly * ly + lz * lz);

    uint8_t active = 0;
    for (uint32_t ji = 0; ji < jiggle_count; ++ji) {
        const TsJiggleBoneParams& jg = jiggle_list[ji];
        if (jg.bone_index < 0 || static_cast<uint32_t>(jg.bone_index) >= total_bones) continue;
        const uint32_t bi = static_cast<uint32_t>(jg.bone_index);

        const float* ax = posed_axes_9 ? (posed_axes_9 + static_cast<size_t>(bi) * 9u) : nullptr;
        const float ax0 = ax ? ax[0] : 1.0f, ax1 = ax ? ax[1] : 0.0f, ax2 = ax ? ax[2] : 0.0f;
        const float ay0 = ax ? ax[3] : 0.0f, ay1 = ax ? ax[4] : 1.0f, ay2 = ax ? ax[5] : 0.0f;

        float pc0 = 0.0f, pc1 = 0.0f;
        if (jg.parent_index >= 0 && static_cast<uint32_t>(jg.parent_index) < total_bones) {
            const uint32_t pi = static_cast<uint32_t>(jg.parent_index);
            pc0 = io_vels_2[pi * 2] * 0.22f;
            pc1 = io_vels_2[pi * 2 + 1] * 0.22f;
        }

        const float yaw_stiff = std::clamp(jg.yaw_stiffness, 12.0f, 320.0f);
        const float yaw_damp = std::clamp(jg.yaw_damping, 2.5f, 28.0f);
        const float pitch_stiff = std::clamp(jg.pitch_stiffness, 12.0f, 320.0f);
        const float pitch_damp = std::clamp(jg.pitch_damping, 2.5f, 28.0f);

        const float inv_len = std::clamp(18.0f / std::max(jg.length, 2.0f), 0.4f, 2.2f);
        float drive_yaw = -(lx * ax0 + ly * ax1 + lz * ax2) * 0.052f * inv_len + pc0;
        float drive_pitch = -(lx * ay0 + ly * ay1 + lz * ay2) * 0.052f * inv_len + pc1;

        if ((jg.flags & 0x80) != 0 && acc_len > std::max(jg.boing_impact_speed, 8.0f)) {
            const float amp = std::clamp(jg.boing_amplitude, 0.1f, 6.0f);
            const float freq = std::clamp(jg.boing_frequency, 1.0f, 24.0f);
            const float wave = std::sin(boing_phase * freq * kTau) * std::exp(-dt * std::max(jg.boing_damping_rate, 0.5f));
            drive_yaw += wave * amp * 12.0f;
            drive_pitch += wave * amp * 9.0f;
        }

        const size_t b2 = static_cast<size_t>(bi) * 2u;
        const float acc_y = drive_yaw - yaw_stiff * io_angles_2[b2] - yaw_damp * io_vels_2[b2];
        const float acc_p = drive_pitch - pitch_stiff * io_angles_2[b2 + 1] - pitch_damp * io_vels_2[b2 + 1];
        io_vels_2[b2] += acc_y * dt;
        io_vels_2[b2 + 1] += acc_p * dt;
        if (jg.yaw_friction > 0.001f) io_vels_2[b2] *= std::max(1.0f - std::clamp(jg.yaw_friction, 0.0f, 12.0f) * dt, 0.0f);
        if (jg.pitch_friction > 0.001f) io_vels_2[b2 + 1] *= std::max(1.0f - std::clamp(jg.pitch_friction, 0.0f, 12.0f) * dt, 0.0f);
        io_angles_2[b2] += io_vels_2[b2] * dt;
        io_angles_2[b2 + 1] += io_vels_2[b2 + 1] * dt;

        const float ang_lim = (jg.angle_limit_rad > 0.01f) ? std::clamp(jg.angle_limit_rad * kRad2Deg, 4.0f, 55.0f) : 28.0f;
        const float ymin = (jg.flags & 0x04) ? std::clamp(jg.min_yaw_rad * kRad2Deg, -ang_lim, -1.0f) : -ang_lim;
        const float ymax = (jg.flags & 0x04) ? std::clamp(jg.max_yaw_rad * kRad2Deg, 1.0f, ang_lim) : ang_lim;
        const float pmin = (jg.flags & 0x08) ? std::clamp(jg.min_pitch_rad * kRad2Deg, -ang_lim, -1.0f) : -ang_lim;
        const float pmax = (jg.flags & 0x08) ? std::clamp(jg.max_pitch_rad * kRad2Deg, 1.0f, ang_lim) : ang_lim;

        const float cy = std::clamp(io_angles_2[b2], ymin, ymax);
        if (std::fabs(cy - io_angles_2[b2]) > 1e-4f) {
            io_angles_2[b2] = cy;
            io_vels_2[b2] = -io_vels_2[b2] * std::clamp(jg.yaw_bounce, 0.0f, 0.85f);
        }
        const float cp = std::clamp(io_angles_2[b2 + 1], pmin, pmax);
        if (std::fabs(cp - io_angles_2[b2 + 1]) > 1e-4f) {
            io_angles_2[b2 + 1] = cp;
            io_vels_2[b2 + 1] = -io_vels_2[b2 + 1] * std::clamp(jg.pitch_bounce, 0.0f, 0.85f);
        }

        if ((jg.flags & 0x40) != 0 && io_base_offsets_3 && io_base_vels_3) {
            const float bs = std::clamp(jg.base_stiffness, 12.0f, 260.0f);
            const float bd = std::clamp(jg.base_damping, 2.5f, 24.0f);
            const float db[3] = { -lx * 0.015f, -ly * 0.015f, -lz * 0.015f };
            const float mins[3] = { std::min(jg.base_min_left, -0.25f), std::min(jg.base_min_up, -0.25f), std::min(jg.base_min_forward, -0.25f) };
            const float maxs[3] = { std::max(jg.base_max_left, 0.25f), std::max(jg.base_max_up, 0.25f), std::max(jg.base_max_forward, 0.25f) };
            const size_t b3 = static_cast<size_t>(bi) * 3u;
            for (int k = 0; k < 3; ++k) {
                const float ab = db[k] - bs * io_base_offsets_3[b3 + k] - bd * io_base_vels_3[b3 + k];
                io_base_vels_3[b3 + k] += ab * dt;
                io_base_offsets_3[b3 + k] = std::clamp(io_base_offsets_3[b3 + k] + io_base_vels_3[b3 + k] * dt, mins[k], maxs[k]);
            }
        }

        if (std::fabs(io_angles_2[b2]) > 0.04f || std::fabs(io_angles_2[b2 + 1]) > 0.04f
            || std::fabs(io_vels_2[b2]) > 0.08f || std::fabs(io_vels_2[b2 + 1]) > 0.08f) {
            active = 1;
        }
    }
    return active;
}
