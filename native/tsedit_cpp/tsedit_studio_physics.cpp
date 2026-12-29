#include "tsedit_studio_physics.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::studio {

static uint32_t g_crc_table[256];
static bool g_crc_ready = false;

static void init_crc_table() {
    if (g_crc_ready) return;
    for (uint32_t i = 0; i < 256; ++i) {
        uint32_t c = i;
        for (int k = 0; k < 8; ++k) {
            c = (c & 1) ? (0xEDB88320u ^ (c >> 1)) : (c >> 1);
        }
        g_crc_table[i] = c;
    }
    g_crc_ready = true;
}

}  // namespace tsedit::studio

extern "C" void ts_angle_quaternion_source(const float euler_rad[3], float out_quat_xyzw[4]) {
    if (!euler_rad || !out_quat_xyzw) return;
    const float sx = std::sin(euler_rad[0] * 0.5f), cx = std::cos(euler_rad[0] * 0.5f);
    const float sy = std::sin(euler_rad[1] * 0.5f), cy = std::cos(euler_rad[1] * 0.5f);
    const float sz = std::sin(euler_rad[2] * 0.5f), cz = std::cos(euler_rad[2] * 0.5f);

    float qx = sx * cy * cz - cx * sy * sz;
    float qy = cx * sy * cz + sx * cy * sz;
    float qz = cx * cy * sz - sx * sy * cz;
    float qw = cx * cy * cz + sx * sy * sz;
    const float norm = std::sqrt(qx * qx + qy * qy + qz * qz + qw * qw);
    const float inv = (norm > 1e-8f) ? (1.0f / norm) : 1.0f;
    out_quat_xyzw[0] = qx * inv;
    out_quat_xyzw[1] = qy * inv;
    out_quat_xyzw[2] = qz * inv;
    out_quat_xyzw[3] = qw * inv;
}

extern "C" void ts_quat_slerp(const float a_xyzw[4], const float b_xyzw[4], float t, float out_xyzw[4]) {
    if (!a_xyzw || !b_xyzw || !out_xyzw) return;
    float bx = b_xyzw[0], by = b_xyzw[1], bz = b_xyzw[2], bw = b_xyzw[3];
    float dot = a_xyzw[0] * bx + a_xyzw[1] * by + a_xyzw[2] * bz + a_xyzw[3] * bw;
    if (dot < 0.0f) {
        dot = -dot;
        bx = -bx; by = -by; bz = -bz; bw = -bw;
    }
    float s0, s1;
    if (dot > 0.9995f) {
        s0 = 1.0f - t;
        s1 = t;
    } else {
        const float theta = std::acos(std::clamp(dot, -1.0f, 1.0f));
        const float sin_t = std::sin(theta);
        s0 = std::sin((1.0f - t) * theta) / sin_t;
        s1 = std::sin(t * theta) / sin_t;
    }
    float rx = s0 * a_xyzw[0] + s1 * bx;
    float ry = s0 * a_xyzw[1] + s1 * by;
    float rz = s0 * a_xyzw[2] + s1 * bz;
    float rw = s0 * a_xyzw[3] + s1 * bw;
    const float inv = 1.0f / std::max(std::sqrt(rx * rx + ry * ry + rz * rz + rw * rw), 1e-8f);
    out_xyzw[0] = rx * inv;
    out_xyzw[1] = ry * inv;
    out_xyzw[2] = rz * inv;
    out_xyzw[3] = rw * inv;
}

extern "C" void ts_skin_vertices_yup(
    const float* bind_pos_xyz,
    const float* bind_norm_xyz,
    uint32_t vert_count,
    const int32_t* bone_ids_3,
    const float* bone_weights_3,
    const float* delta_mats_3x4,
    uint32_t bone_count,
    float* out_pos_xyz,
    float* out_norm_xyz
) {
    if (!bind_pos_xyz || !bind_norm_xyz || !bone_ids_3 || !bone_weights_3 || !delta_mats_3x4 || !out_pos_xyz || !out_norm_xyz) {
        return;
    }
    for (uint32_t v = 0; v < vert_count; ++v) {
        const size_t v3 = static_cast<size_t>(v) * 3;
        const float px = bind_pos_xyz[v3];
        const float py = bind_pos_xyz[v3 + 1];
        const float pz = bind_pos_xyz[v3 + 2];
        const float nx = bind_norm_xyz[v3];
        const float ny = bind_norm_xyz[v3 + 1];
        const float nz = bind_norm_xyz[v3 + 2];

        float spx = 0.0f, spy = 0.0f, spz = 0.0f;
        float snx = 0.0f, sny = 0.0f, snz = 0.0f;
        float wsum = 0.0f;

        for (int k = 0; k < 3; ++k) {
            const float w = bone_weights_3[v3 + k];
            const int32_t bi = bone_ids_3[v3 + k];
            if (w <= 0.0f || bi < 0 || static_cast<uint32_t>(bi) >= bone_count) {
                continue;
            }
            const float* m = delta_mats_3x4 + static_cast<size_t>(bi) * 12;
            spx += (m[0] * px + m[1] * py + m[2]  * pz + m[3])  * w;
            spy += (m[4] * px + m[5] * py + m[6]  * pz + m[7])  * w;
            spz += (m[8] * px + m[9] * py + m[10] * pz + m[11]) * w;

            snx += (m[0] * nx + m[1] * ny + m[2]  * nz) * w;
            sny += (m[4] * nx + m[5] * ny + m[6]  * nz) * w;
            snz += (m[8] * nx + m[9] * ny + m[10] * nz) * w;
            wsum += w;
        }

        if (wsum > 1e-5f) {
            const float inv_w = 1.0f / wsum;
            out_pos_xyz[v3]     = spx * inv_w;
            out_pos_xyz[v3 + 1] = spy * inv_w;
            out_pos_xyz[v3 + 2] = spz * inv_w;
            const float nlen = std::sqrt(snx * snx + sny * sny + snz * snz);
            if (nlen > 1e-6f) {
                const float inv_n = 1.0f / nlen;
                out_norm_xyz[v3]     = snx * inv_n;
                out_norm_xyz[v3 + 1] = sny * inv_n;
                out_norm_xyz[v3 + 2] = snz * inv_n;
            } else {
                out_norm_xyz[v3] = nx; out_norm_xyz[v3 + 1] = ny; out_norm_xyz[v3 + 2] = nz;
            }
        } else {
            out_pos_xyz[v3] = px; out_pos_xyz[v3 + 1] = py; out_pos_xyz[v3 + 2] = pz;
            out_norm_xyz[v3] = nx; out_norm_xyz[v3 + 1] = ny; out_norm_xyz[v3 + 2] = nz;
        }
    }
}

extern "C" void ts_synth_workbench_matcap(uint32_t preset_id, uint32_t size, uint8_t* out_rgba) {
    if (!out_rgba || size == 0) return;
    for (uint32_t y = 0; y < size; ++y) {
        const float ny = 1.0f - 2.0f * ((static_cast<float>(y) + 0.5f) / static_cast<float>(size));
        for (uint32_t x = 0; x < size; ++x) {
            const float nx = 2.0f * ((static_cast<float>(x) + 0.5f) / static_cast<float>(size)) - 1.0f;
            const float r2 = nx * nx + ny * ny;
            const float nz = std::sqrt(std::max(1.0f - std::min(r2, 1.0f), 0.0f));
            const float ndl = std::max(nx * 0.44f + ny * 0.68f + nz * 0.58f, 0.0f);
            const float rim = std::pow(1.0f - nz, 2.6f);

            float cr = 0.72f, cg = 0.72f, cb = 0.74f;
            if (preset_id == 1) {
                // Red Wax Sculpt
                const float wrap = std::pow(std::clamp(ndl * 0.6f + 0.4f, 0.0f, 1.0f), 1.5f);
                const float spec = std::pow(std::max(nx * 0.25f + ny * 0.42f + nz * 0.87f, 0.0f), 42.0f) * 0.48f;
                cr = 0.68f * wrap + spec + 0.22f * rim;
                cg = 0.23f * wrap + spec * 0.88f + 0.11f * rim;
                cb = 0.18f * wrap + spec * 0.82f + 0.08f * rim;
            } else {
                const float spec = std::pow(std::max(nx * 0.24f + ny * 0.40f + nz * 0.88f, 0.0f), 28.0f) * 0.32f;
                const float diff = 0.28f + 0.72f * ndl;
                cr = cg = cb = diff * 0.78f + spec + rim * 0.16f;
            }

            uint8_t* p = out_rgba + (static_cast<size_t>(y) * size + x) * 4;
            p[0] = static_cast<uint8_t>(std::clamp(cr * 255.0f, 0.0f, 255.0f));
            p[1] = static_cast<uint8_t>(std::clamp(cg * 255.0f, 0.0f, 255.0f));
            p[2] = static_cast<uint8_t>(std::clamp(cb * 255.0f, 0.0f, 255.0f));
            p[3] = 255;
        }
    }
}

extern "C" uint32_t ts_crc32_bytes(const uint8_t* data, uint32_t len, uint32_t initial_crc) {
    tsedit::studio::init_crc_table();
    if (!data || len == 0) return initial_crc;
    uint32_t crc = initial_crc ^ 0xFFFFFFFFu;
    for (uint32_t i = 0; i < len; ++i) {
        crc = tsedit::studio::g_crc_table[(crc ^ data[i]) & 0xFFu] ^ (crc >> 8);
    }
    return crc ^ 0xFFFFFFFFu;
}

extern "C" float ts_compute_shannon_entropy(const uint8_t* data, uint32_t len) {
    if (!data || len == 0) return 0.0f;
    uint32_t counts[256] = {};
    for (uint32_t i = 0; i < len; ++i) {
        ++counts[data[i]];
    }
    const double inv_n = 1.0 / static_cast<double>(len);
    double ent = 0.0;
    for (int i = 0; i < 256; ++i) {
        if (counts[i] == 0) continue;
        const double p = static_cast<double>(counts[i]) * inv_n;
        ent -= p * std::log2(p);
    }
    return static_cast<float>(ent);
}

extern "C" uint32_t ts_analyze_wav_pcm_envelope(
    const uint8_t* wav_bytes,
    uint32_t wav_len,
    float frame_step_sec,
    float* out_frames_tr_zcr_3,
    uint32_t max_frames
) {
    if (!wav_bytes || wav_len < 44 || !out_frames_tr_zcr_3 || max_frames == 0) return 0;
    if (std::memcmp(wav_bytes, "RIFF", 4) != 0 || std::memcmp(wav_bytes + 8, "WAVE", 4) != 0) {
        return 0;
    }
    uint16_t audio_fmt = 0, channels = 0, bits_per_sample = 0;
    uint32_t sample_rate = 0, data_off = 0, data_sz = 0;
    uint32_t pos = 12;
    while (pos + 8 <= wav_len) {
        const uint32_t chunk_sz = static_cast<uint32_t>(wav_bytes[pos + 4])
            | (static_cast<uint32_t>(wav_bytes[pos + 5]) << 8)
            | (static_cast<uint32_t>(wav_bytes[pos + 6]) << 16)
            | (static_cast<uint32_t>(wav_bytes[pos + 7]) << 24);
        if (std::memcmp(wav_bytes + pos, "fmt ", 4) == 0 && pos + 24 <= wav_len) {
            audio_fmt = static_cast<uint16_t>(wav_bytes[pos + 8] | (wav_bytes[pos + 9] << 8));
            channels = static_cast<uint16_t>(wav_bytes[pos + 10] | (wav_bytes[pos + 11] << 8));
            sample_rate = static_cast<uint32_t>(wav_bytes[pos + 12])
                | (static_cast<uint32_t>(wav_bytes[pos + 13]) << 8)
                | (static_cast<uint32_t>(wav_bytes[pos + 14]) << 16)
                | (static_cast<uint32_t>(wav_bytes[pos + 15]) << 24);
            bits_per_sample = static_cast<uint16_t>(wav_bytes[pos + 22] | (wav_bytes[pos + 23] << 8));
        } else if (std::memcmp(wav_bytes + pos, "data", 4) == 0) {
            data_off = pos + 8;
            data_sz = std::min(chunk_sz, wav_len - data_off);
        }
        pos += 8 + chunk_sz + (chunk_sz & 1u);
    }
    if (audio_fmt != 1 || channels == 0 || sample_rate == 0 || (bits_per_sample != 16 && bits_per_sample != 8) || data_sz == 0) {
        return 0;
    }

    const uint32_t frame_bytes = static_cast<uint32_t>(channels) * (bits_per_sample / 8);
    const uint32_t total_samples = data_sz / std::max<uint32_t>(frame_bytes, 1);
    const uint32_t step = std::max<uint32_t>(static_cast<uint32_t>(std::round(static_cast<float>(sample_rate) * std::max(frame_step_sec, 0.01f))), 1);

    uint32_t count = 0;
    for (uint32_t start = 0; start < total_samples && count < max_frames; start += step) {
        const uint32_t end = std::min(start + step, total_samples);
        const uint32_t n = end - start;
        if (n == 0) break;
        double sq_sum = 0.0;
        uint32_t zcr = 0;
        float prev_s = 0.0f;
        for (uint32_t s = start; s < end; ++s) {
            const size_t off = data_off + static_cast<size_t>(s) * frame_bytes;
            float val = 0.0f;
            if (bits_per_sample == 16 && off + 1 < wav_len) {
                const int16_t pcm = static_cast<int16_t>(wav_bytes[off] | (wav_bytes[off + 1] << 8));
                val = static_cast<float>(pcm) / 32768.0f;
            } else if (bits_per_sample == 8 && off < wav_len) {
                val = (static_cast<float>(wav_bytes[off]) - 128.0f) / 128.0f;
            }
            sq_sum += static_cast<double>(val) * val;
            if (s > start && ((val >= 0.0f && prev_s < 0.0f) || (val < 0.0f && prev_s >= 0.0f))) {
                ++zcr;
            }
            prev_s = val;
        }
        const size_t o = static_cast<size_t>(count) * 3;
        out_frames_tr_zcr_3[o]     = static_cast<float>(start) / static_cast<float>(sample_rate);
        out_frames_tr_zcr_3[o + 1] = static_cast<float>(std::sqrt(sq_sum / n));
        out_frames_tr_zcr_3[o + 2] = static_cast<float>(zcr) / static_cast<float>(n);
        ++count;
    }
    return count;
}
