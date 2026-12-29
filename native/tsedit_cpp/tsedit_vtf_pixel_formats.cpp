#include "tsedit_vtf_pixel_formats.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::vtfpx {

static inline uint8_t f16_to_u8(uint16_t bits) {
    const uint32_t sign = (bits >> 15) & 1u;
    const int32_t exp = static_cast<int32_t>((bits >> 10) & 0x1Fu);
    const float frac = static_cast<float>(bits & 0x3FFu) / 1024.0f;
    float val;
    if (exp == 0) val = frac * std::ldexp(1.0f, -14);
    else if (exp == 31) val = 1.0f;
    else val = (1.0f + frac) * std::ldexp(1.0f, exp - 15);
    const float signed_v = sign ? -val : val;
    return static_cast<uint8_t>(std::clamp(signed_v, 0.0f, 1.0f) * 255.0f);
}

}  // namespace tsedit::vtfpx

extern "C" uint8_t ts_vtf_decode_uncompressed(
    int32_t fmt_id, uint32_t pixel_count, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba
) {
    if (!src || !out_rgba || pixel_count == 0) return 0;
    const size_t n = pixel_count;
    switch (fmt_id) {
        case 0: // Rgba8888
        case 32: // Rgbx8888
        case 23: // Uvwq8888
        case 26: { // Uvlx8888
            if (src_len < n * 4) return 0;
            std::memcpy(out_rgba, src, n * 4);
            if (fmt_id == 32) {
                for (size_t i = 0; i < n; ++i) out_rgba[i * 4 + 3] = 255;
            }
            return 1;
        }
        case 12: // Bgra8888
        case 16: { // Bgrx8888
            if (src_len < n * 4) return 0;
            const uint8_t force_a = (fmt_id == 16) ? 255 : 0;
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 4;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[2]; d[1] = s[1]; d[2] = s[0];
                d[3] = force_a ? 255 : s[3];
            }
            return 1;
        }
        case 1: { // Abgr8888
            if (src_len < n * 4) return 0;
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 4;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[3]; d[1] = s[2]; d[2] = s[1]; d[3] = s[0];
            }
            return 1;
        }
        case 11: { // Argb8888
            if (src_len < n * 4) return 0;
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 4;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[1]; d[1] = s[2]; d[2] = s[3]; d[3] = s[0];
            }
            return 1;
        }
        case 2: // Rgb888
        case 9: { // Rgb888Bluescreen
            if (src_len < n * 3) return 0;
            const bool bs = (fmt_id == 9);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 3;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[0]; d[1] = s[1]; d[2] = s[2];
                d[3] = (bs && s[0] == 0 && s[1] == 0 && s[2] == 255) ? 0 : 255;
            }
            return 1;
        }
        case 3: // Bgr888
        case 10: { // Bgr888Bluescreen
            if (src_len < n * 3) return 0;
            const bool bs = (fmt_id == 10);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 3;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[2]; d[1] = s[1]; d[2] = s[0];
                d[3] = (bs && s[2] == 0 && s[1] == 0 && s[0] == 255) ? 0 : 255;
            }
            return 1;
        }
        case 4: // Rgb565
        case 17: { // Bgr565
            if (src_len < n * 2) return 0;
            const bool rgb = (fmt_id == 4);
            for (size_t i = 0; i < n; ++i) {
                const uint16_t v = static_cast<uint16_t>(src[i * 2] | (src[i * 2 + 1] << 8));
                const uint8_t r = static_cast<uint8_t>(((v >> 11) & 0x1F) * 255 / 31);
                const uint8_t g = static_cast<uint8_t>(((v >> 5) & 0x3F) * 255 / 63);
                const uint8_t b = static_cast<uint8_t>((v & 0x1F) * 255 / 31);
                uint8_t* d = out_rgba + i * 4;
                if (rgb) { d[0] = r; d[1] = g; d[2] = b; } else { d[0] = b; d[1] = g; d[2] = r; }
                d[3] = 255;
            }
            return 1;
        }
        case 19: { // Bgra4444
            if (src_len < n * 2) return 0;
            for (size_t i = 0; i < n; ++i) {
                const uint16_t v = static_cast<uint16_t>(src[i * 2] | (src[i * 2 + 1] << 8));
                uint8_t* d = out_rgba + i * 4;
                d[2] = static_cast<uint8_t>((v & 0xF) * 17);
                d[1] = static_cast<uint8_t>(((v >> 4) & 0xF) * 17);
                d[0] = static_cast<uint8_t>(((v >> 8) & 0xF) * 17);
                d[3] = static_cast<uint8_t>(((v >> 12) & 0xF) * 17);
            }
            return 1;
        }
        case 21: // Bgra5551
        case 18: { // Bgrx5551
            if (src_len < n * 2) return 0;
            const bool force_a = (fmt_id == 18);
            for (size_t i = 0; i < n; ++i) {
                const uint16_t v = static_cast<uint16_t>(src[i * 2] | (src[i * 2 + 1] << 8));
                uint8_t* d = out_rgba + i * 4;
                d[2] = static_cast<uint8_t>((v & 0x1F) * 255 / 31);
                d[1] = static_cast<uint8_t>(((v >> 5) & 0x1F) * 255 / 31);
                d[0] = static_cast<uint8_t>(((v >> 10) & 0x1F) * 255 / 31);
                d[3] = (force_a || (v & 0x8000u)) ? 255 : 0;
            }
            return 1;
        }
        case 5: // I8
        case 69: { // R8
            if (src_len < n) return 0;
            const bool is_i8 = (fmt_id == 5);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t v = src[i];
                uint8_t* d = out_rgba + i * 4;
                d[0] = v; d[1] = is_i8 ? v : 0; d[2] = is_i8 ? v : 0; d[3] = 255;
            }
            return 1;
        }
        case 6: { // Ia88
            if (src_len < n * 2) return 0;
            for (size_t i = 0; i < n; ++i) {
                uint8_t* d = out_rgba + i * 4;
                d[0] = d[1] = d[2] = src[i * 2];
                d[3] = src[i * 2 + 1];
            }
            return 1;
        }
        case 8: { // A8
            if (src_len < n) return 0;
            for (size_t i = 0; i < n; ++i) {
                uint8_t* d = out_rgba + i * 4;
                d[0] = d[1] = d[2] = 255;
                d[3] = src[i];
            }
            return 1;
        }
        case 22: { // Uv88
            if (src_len < n * 2) return 0;
            for (size_t i = 0; i < n; ++i) {
                uint8_t* d = out_rgba + i * 4;
                d[0] = src[i * 2]; d[1] = src[i * 2 + 1]; d[2] = 128; d[3] = 255;
            }
            return 1;
        }
        case 25: { // Rgba16161616
            if (src_len < n * 8) return 0;
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 8;
                uint8_t* d = out_rgba + i * 4;
                d[0] = s[1]; d[1] = s[3]; d[2] = s[5]; d[3] = s[7];
            }
            return 1;
        }
        case 24: { // Rgba16161616f
            if (src_len < n * 8) return 0;
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src + i * 8;
                uint8_t* d = out_rgba + i * 4;
                d[0] = tsedit::vtfpx::f16_to_u8(static_cast<uint16_t>(s[0] | (s[1] << 8)));
                d[1] = tsedit::vtfpx::f16_to_u8(static_cast<uint16_t>(s[2] | (s[3] << 8)));
                d[2] = tsedit::vtfpx::f16_to_u8(static_cast<uint16_t>(s[4] | (s[5] << 8)));
                d[3] = tsedit::vtfpx::f16_to_u8(static_cast<uint16_t>(s[6] | (s[7] << 8)));
            }
            return 1;
        }
        default:
            return 0;
    }
}

extern "C" uint8_t ts_vtf_encode_uncompressed(
    int32_t fmt_id, uint32_t pixel_count, const uint8_t* src_rgba, uint8_t* dst, uint32_t* out_written
) {
    if (!src_rgba || !dst || !out_written || pixel_count == 0) return 0;
    const size_t n = pixel_count;
    switch (fmt_id) {
        case 0: // Rgba8888
            std::memcpy(dst, src_rgba, n * 4);
            *out_written = static_cast<uint32_t>(n * 4);
            return 1;
        case 32: // Rgbx8888
            std::memcpy(dst, src_rgba, n * 4);
            for (size_t i = 0; i < n; ++i) dst[i * 4 + 3] = 255;
            *out_written = static_cast<uint32_t>(n * 4);
            return 1;
        case 12: // Bgra8888
        case 16: { // Bgrx8888
            const bool force_a = (fmt_id == 16);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                uint8_t* d = dst + i * 4;
                d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = force_a ? 255 : s[3];
            }
            *out_written = static_cast<uint32_t>(n * 4);
            return 1;
        }
        case 1: // Abgr8888
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                uint8_t* d = dst + i * 4;
                d[0] = s[3]; d[1] = s[2]; d[2] = s[1]; d[3] = s[0];
            }
            *out_written = static_cast<uint32_t>(n * 4);
            return 1;
        case 11: // Argb8888
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                uint8_t* d = dst + i * 4;
                d[0] = s[3]; d[1] = s[0]; d[2] = s[1]; d[3] = s[2];
            }
            *out_written = static_cast<uint32_t>(n * 4);
            return 1;
        case 2: // Rgb888
            for (size_t i = 0; i < n; ++i) {
                dst[i * 3] = src_rgba[i * 4]; dst[i * 3 + 1] = src_rgba[i * 4 + 1]; dst[i * 3 + 2] = src_rgba[i * 4 + 2];
            }
            *out_written = static_cast<uint32_t>(n * 3);
            return 1;
        case 3: // Bgr888
            for (size_t i = 0; i < n; ++i) {
                dst[i * 3] = src_rgba[i * 4 + 2]; dst[i * 3 + 1] = src_rgba[i * 4 + 1]; dst[i * 3 + 2] = src_rgba[i * 4];
            }
            *out_written = static_cast<uint32_t>(n * 3);
            return 1;
        case 4: // Rgb565
        case 17: { // Bgr565
            const bool rgb = (fmt_id == 4);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                const uint16_t c0 = rgb ? s[0] : s[2], c2 = rgb ? s[2] : s[0];
                const uint16_t v = ((c0 >> 3) << 11) | ((static_cast<uint16_t>(s[1]) >> 2) << 5) | (c2 >> 3);
                dst[i * 2] = static_cast<uint8_t>(v & 0xFFu);
                dst[i * 2 + 1] = static_cast<uint8_t>(v >> 8);
            }
            *out_written = static_cast<uint32_t>(n * 2);
            return 1;
        }
        case 19: // Bgra4444
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                const uint16_t v = ((static_cast<uint16_t>(s[3]) >> 4) << 12)
                    | ((static_cast<uint16_t>(s[0]) >> 4) << 8)
                    | ((static_cast<uint16_t>(s[1]) >> 4) << 4)
                    | (static_cast<uint16_t>(s[2]) >> 4);
                dst[i * 2] = static_cast<uint8_t>(v & 0xFFu);
                dst[i * 2 + 1] = static_cast<uint8_t>(v >> 8);
            }
            *out_written = static_cast<uint32_t>(n * 2);
            return 1;
        case 21: // Bgra5551
        case 18: { // Bgrx5551
            const bool force_a = (fmt_id == 18);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                const uint16_t a = (force_a || s[3] >= 128) ? 0x8000u : 0u;
                const uint16_t v = a | ((static_cast<uint16_t>(s[0]) >> 3) << 10)
                    | ((static_cast<uint16_t>(s[1]) >> 3) << 5)
                    | (static_cast<uint16_t>(s[2]) >> 3);
                dst[i * 2] = static_cast<uint8_t>(v & 0xFFu);
                dst[i * 2 + 1] = static_cast<uint8_t>(v >> 8);
            }
            *out_written = static_cast<uint32_t>(n * 2);
            return 1;
        }
        case 5: // I8
        case 69: { // R8
            const bool is_i8 = (fmt_id == 5);
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                dst[i] = is_i8 ? static_cast<uint8_t>((s[0] + s[1] + s[2]) / 3) : s[0];
            }
            *out_written = static_cast<uint32_t>(n);
            return 1;
        }
        case 6: // Ia88
            for (size_t i = 0; i < n; ++i) {
                const uint8_t* s = src_rgba + i * 4;
                dst[i * 2] = static_cast<uint8_t>((s[0] + s[1] + s[2]) / 3);
                dst[i * 2 + 1] = s[3];
            }
            *out_written = static_cast<uint32_t>(n * 2);
            return 1;
        case 8: // A8
            for (size_t i = 0; i < n; ++i) dst[i] = src_rgba[i * 4 + 3];
            *out_written = static_cast<uint32_t>(n);
            return 1;
        case 22: // Uv88
            for (size_t i = 0; i < n; ++i) {
                dst[i * 2] = src_rgba[i * 4]; dst[i * 2 + 1] = src_rgba[i * 4 + 1];
            }
            *out_written = static_cast<uint32_t>(n * 2);
            return 1;
        default:
            return 0;
    }
}

extern "C" void ts_vtf_generate_normal_map(
    const uint8_t* src_rgba, uint32_t w, uint32_t h,
    uint32_t kernel_id, uint32_t height_id, uint32_t alpha_id,
    float scale, float* heights, uint8_t* dst_rgba
) {
    if (!src_rgba || !heights || !dst_rgba || w == 0 || h == 0) return;
    const int32_t wi = static_cast<int32_t>(w), hi = static_cast<int32_t>(h);
    const size_t n = static_cast<size_t>(w) * h;

    for (size_t i = 0; i < n; ++i) {
        const float r = src_rgba[i * 4] / 255.0f;
        const float g = src_rgba[i * 4 + 1] / 255.0f;
        const float b = src_rgba[i * 4 + 2] / 255.0f;
        const float a = src_rgba[i * 4 + 3] / 255.0f;
        float hv;
        switch (height_id) {
            case 2: hv = a; break;
            case 0: hv = (r + g + b) / 3.0f; break;
            case 1: hv = 0.299f * r + 0.587f * g + 0.114f * b; break;
            case 3: hv = r; break;
            case 4: hv = g; break;
            case 5: hv = b; break;
            case 6: hv = std::max({r, g, b}); break;
            default: hv = std::pow(r * 0.2126f + g * 0.7152f + b * 0.0722f, 2.2f); break;
        }
        heights[i] = hv;
    }

    auto wrap_idx = [](int32_t v, int32_t lim) -> int32_t {
        int32_t m = v % lim;
        return (m < 0) ? (m + lim) : m;
    };
    auto sample_h = [&](int32_t x, int32_t y) -> float {
        return heights[static_cast<size_t>(wrap_idx(y, hi)) * w + wrap_idx(x, wi)];
    };

    const int32_t radius = (kernel_id == 4) ? 4 : (kernel_id == 3) ? 3 : (kernel_id == 2) ? 2 : 1;
    for (int32_t y = 0; y < hi; ++y) {
        for (int32_t x = 0; x < wi; ++x) {
            float dx = 0.0f, dy = 0.0f;
            if (kernel_id == 0) {
                dx = (sample_h(x + 1, y) - sample_h(x - 1, y)) * 0.5f;
                dy = (sample_h(x, y + 1) - sample_h(x, y - 1)) * 0.5f;
            } else {
                float sx = 0.0f, sy = 0.0f, norm = 0.0f;
                for (int32_t ky = -radius; ky <= radius; ++ky) {
                    for (int32_t kx = -radius; kx <= radius; ++kx) {
                        if (kx == 0 && ky == 0) continue;
                        const float dist2 = static_cast<float>(kx * kx + ky * ky);
                        const float hv = sample_h(x + kx, y + ky);
                        sx += (static_cast<float>(kx) / dist2) * hv;
                        sy += (static_cast<float>(ky) / dist2) * hv;
                        norm += std::fabs(static_cast<float>(kx)) / dist2;
                    }
                }
                const float inv = (norm > 0.0f) ? (1.0f / norm) : 1.0f;
                dx = sx * inv;
                dy = sy * inv;
            }
            const float nx = -dx * scale, ny = -dy * scale, nz = 1.0f;
            const float len = std::max(std::sqrt(nx * nx + ny * ny + nz * nz), 1e-6f);
            const size_t idx = (static_cast<size_t>(y) * w + x) * 4;
            dst_rgba[idx]     = static_cast<uint8_t>(std::clamp(std::round(((nx / len) * 0.5f + 0.5f) * 255.0f), 0.0f, 255.0f));
            dst_rgba[idx + 1] = static_cast<uint8_t>(std::clamp(std::round(((ny / len) * 0.5f + 0.5f) * 255.0f), 0.0f, 255.0f));
            dst_rgba[idx + 2] = static_cast<uint8_t>(std::clamp(std::round(((nz / len) * 0.5f + 0.5f) * 255.0f), 0.0f, 255.0f));
            if (alpha_id == 1) dst_rgba[idx + 3] = static_cast<uint8_t>(std::clamp(std::round(sample_h(x, y) * 255.0f), 0.0f, 255.0f));
            else if (alpha_id == 2) dst_rgba[idx + 3] = 0;
            else if (alpha_id == 3) dst_rgba[idx + 3] = 255;
            else dst_rgba[idx + 3] = src_rgba[idx + 3];
        }
    }
}
