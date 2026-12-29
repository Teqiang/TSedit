#include "tsedit_vtf_codec.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::vtf {

static inline uint16_t read_u16_le(const uint8_t* p) {
    return static_cast<uint16_t>(p[0]) | (static_cast<uint16_t>(p[1]) << 8);
}

static inline uint32_t read_u32_le(const uint8_t* p) {
    return static_cast<uint32_t>(p[0])
        | (static_cast<uint32_t>(p[1]) << 8)
        | (static_cast<uint32_t>(p[2]) << 16)
        | (static_cast<uint32_t>(p[3]) << 24);
}

static inline uint64_t read_u64_le(const uint8_t* p) {
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) {
        v |= static_cast<uint64_t>(p[i]) << (8 * i);
    }
    return v;
}

static inline void write_u16_le(uint8_t* p, uint16_t v) {
    p[0] = static_cast<uint8_t>(v & 0xFF);
    p[1] = static_cast<uint8_t>((v >> 8) & 0xFF);
}

static inline void write_u32_le(uint8_t* p, uint32_t v) {
    p[0] = static_cast<uint8_t>(v & 0xFF);
    p[1] = static_cast<uint8_t>((v >> 8) & 0xFF);
    p[2] = static_cast<uint8_t>((v >> 16) & 0xFF);
    p[3] = static_cast<uint8_t>((v >> 24) & 0xFF);
}

static inline void write_u64_le(uint8_t* p, uint64_t v) {
    for (int i = 0; i < 8; ++i) {
        p[i] = static_cast<uint8_t>((v >> (8 * i)) & 0xFF);
    }
}

static inline void rgb565_to_rgb888(uint16_t c, uint8_t out[3]) {
    const uint8_t r = static_cast<uint8_t>((c >> 11) & 0x1F);
    const uint8_t g = static_cast<uint8_t>((c >> 5) & 0x3F);
    const uint8_t b = static_cast<uint8_t>(c & 0x1F);
    out[0] = static_cast<uint8_t>((r << 3) | (r >> 2));
    out[1] = static_cast<uint8_t>((g << 2) | (g >> 4));
    out[2] = static_cast<uint8_t>((b << 3) | (b >> 2));
}

static inline uint16_t rgb888_to_rgb565(uint8_t r, uint8_t g, uint8_t b) {
    return static_cast<uint16_t>(
        ((static_cast<uint16_t>(r) >> 3) << 11)
        | ((static_cast<uint16_t>(g) >> 2) << 5)
        | (static_cast<uint16_t>(b) >> 3)
    );
}

static void decode_bc4_block(const uint8_t* b, uint8_t out_vals[16]) {
    const uint8_t a0 = b[0];
    const uint8_t a1 = b[1];
    uint8_t lut[8] = { a0, a1, 0, 0, 0, 0, 0, 0 };
    if (a0 > a1) {
        for (int i = 1; i <= 6; ++i) {
            lut[1 + i] = static_cast<uint8_t>(((7 - i) * a0 + i * a1) / 7);
        }
    } else {
        for (int i = 1; i <= 4; ++i) {
            lut[1 + i] = static_cast<uint8_t>(((5 - i) * a0 + i * a1) / 5);
        }
        lut[6] = 0;
        lut[7] = 255;
    }
    uint64_t bits = 0;
    for (int i = 0; i < 6; ++i) {
        bits |= static_cast<uint64_t>(b[2 + i]) << (8 * i);
    }
    for (int i = 0; i < 16; ++i) {
        out_vals[i] = lut[(bits >> (3 * i)) & 0x7];
    }
}

static void extract_rgba_block(uint32_t w, uint32_t h, const uint8_t* src, uint32_t bx, uint32_t by, uint8_t block[16][4]) {
    for (uint32_t py = 0; py < 4; ++py) {
        const uint32_t y = std::min(by * 4 + py, h - 1);
        for (uint32_t px = 0; px < 4; ++px) {
            const uint32_t x = std::min(bx * 4 + px, w - 1);
            const size_t idx = (static_cast<size_t>(y) * w + x) * 4;
            std::memcpy(block[py * 4 + px], src + idx, 4);
        }
    }
}

static void encode_dxt_color_block(const uint8_t block[16][4], bool one_bit_alpha, uint8_t out[8]) {
    bool has_alpha = false;
    if (one_bit_alpha) {
        for (int i = 0; i < 16; ++i) {
            if (block[i][3] < 128) {
                has_alpha = true;
                break;
            }
        }
    }

    uint8_t min_rgb[3] = { 255, 255, 255 };
    uint8_t max_rgb[3] = { 0, 0, 0 };
    bool any_opaque = false;
    for (int i = 0; i < 16; ++i) {
        if (one_bit_alpha && block[i][3] < 128) {
            continue;
        }
        any_opaque = true;
        for (int c = 0; c < 3; ++c) {
            min_rgb[c] = std::min(min_rgb[c], block[i][c]);
            max_rgb[c] = std::max(max_rgb[c], block[i][c]);
        }
    }
    if (!any_opaque) {
        min_rgb[0] = min_rgb[1] = min_rgb[2] = 0;
        max_rgb[0] = max_rgb[1] = max_rgb[2] = 0;
    }

    uint16_t c0 = rgb888_to_rgb565(max_rgb[0], max_rgb[1], max_rgb[2]);
    uint16_t c1 = rgb888_to_rgb565(min_rgb[0], min_rgb[1], min_rgb[2]);
    if (has_alpha) {
        if (c0 > c1) std::swap(c0, c1);
    } else if (c0 < c1) {
        std::swap(c0, c1);
    } else if (c0 == c1 && c0 > 0) {
        --c1;
    }

    uint8_t rgb0[3], rgb1[3];
    rgb565_to_rgb888(c0, rgb0);
    rgb565_to_rgb888(c1, rgb1);
    uint8_t pal[4][3] = {};
    std::memcpy(pal[0], rgb0, 3);
    std::memcpy(pal[1], rgb1, 3);
    if (c0 > c1) {
        for (int c = 0; c < 3; ++c) {
            pal[2][c] = static_cast<uint8_t>((2 * rgb0[c] + rgb1[c]) / 3);
            pal[3][c] = static_cast<uint8_t>((rgb0[c] + 2 * rgb1[c]) / 3);
        }
    } else {
        for (int c = 0; c < 3; ++c) {
            pal[2][c] = static_cast<uint8_t>((rgb0[c] + rgb1[c]) / 2);
            pal[3][c] = 0;
        }
    }

    const int limit = (c0 > c1 || !has_alpha) ? 4 : 3;
    uint32_t code = 0;
    for (int i = 0; i < 16; ++i) {
        uint32_t best_idx = 0;
        if (has_alpha && block[i][3] < 128) {
            best_idx = 3;
        } else {
            int best_dist = 0x7FFFFFFF;
            for (int pi = 0; pi < limit; ++pi) {
                const int dr = static_cast<int>(block[i][0]) - pal[pi][0];
                const int dg = static_cast<int>(block[i][1]) - pal[pi][1];
                const int db = static_cast<int>(block[i][2]) - pal[pi][2];
                const int d = dr * dr + dg * dg + db * db;
                if (d < best_dist) {
                    best_dist = d;
                    best_idx = static_cast<uint32_t>(pi);
                }
            }
        }
        code |= best_idx << (2 * i);
    }

    write_u16_le(out, c0);
    write_u16_le(out + 2, c1);
    write_u32_le(out + 4, code);
}

static void encode_bc4_block(const uint8_t alphas[16], uint8_t out[8]) {
    uint8_t a0 = 0;
    uint8_t a1 = 255;
    for (int i = 0; i < 16; ++i) {
        a0 = std::max(a0, alphas[i]);
        a1 = std::min(a1, alphas[i]);
    }
    if (a0 == a1) {
        std::memset(out, 0, 8);
        out[0] = a0;
        out[1] = a1;
        return;
    }
    uint8_t lut[8];
    lut[0] = a0;
    lut[1] = a1;
    for (int i = 1; i <= 6; ++i) {
        lut[1 + i] = static_cast<uint8_t>(((7 - i) * a0 + i * a1) / 7);
    }
    uint64_t bits = 0;
    for (int i = 0; i < 16; ++i) {
        uint64_t best = 0;
        int best_d = 0x7FFFFFFF;
        for (int li = 0; li < 8; ++li) {
            const int d = std::abs(static_cast<int>(alphas[i]) - static_cast<int>(lut[li]));
            if (d < best_d) {
                best_d = d;
                best = static_cast<uint64_t>(li);
            }
        }
        bits |= best << (3 * i);
    }
    out[0] = a0;
    out[1] = a1;
    for (int i = 0; i < 6; ++i) {
        out[2 + i] = static_cast<uint8_t>((bits >> (8 * i)) & 0xFF);
    }
}

static inline float mip_filter_weight(float x, uint32_t filter_id, float* out_support) {
    const float ax = std::fabs(x);
    switch (filter_id) {
        case TS_MIP_POINT:
            if (out_support) *out_support = 0.5f;
            return (ax < 0.5f) ? 1.0f : 0.0f;
        case TS_MIP_BOX:
            if (out_support) *out_support = 0.5f;
            return (ax <= 0.5f) ? 1.0f : 0.0f;
        case TS_MIP_TRIANGLE:
            if (out_support) *out_support = 1.0f;
            return std::max(1.0f - ax, 0.0f);
        case TS_MIP_QUADRATIC:
            if (out_support) *out_support = 1.5f;
            if (ax <= 0.5f) return 0.75f - ax * ax;
            if (ax <= 1.5f) { const float t = 1.5f - ax; return 0.5f * t * t; }
            return 0.0f;
        case TS_MIP_CUBIC:
            if (out_support) *out_support = 2.0f;
            if (ax < 1.0f) return (2.0f / 3.0f) - ax * ax + 0.5f * ax * ax * ax;
            if (ax < 2.0f) { const float t = 2.0f - ax; return (1.0f / 6.0f) * t * t * t; }
            return 0.0f;
        case TS_MIP_CATMULL_ROM:
            if (out_support) *out_support = 2.0f;
            if (ax < 1.0f) return 1.5f * ax * ax * ax - 2.5f * ax * ax + 1.0f;
            if (ax < 2.0f) return -0.5f * ax * ax * ax + 2.5f * ax * ax - 4.0f * ax + 2.0f;
            return 0.0f;
        case TS_MIP_MITCHELL: {
            if (out_support) *out_support = 2.0f;
            constexpr float B = 1.0f / 3.0f;
            constexpr float C = 1.0f / 3.0f;
            const float ax2 = ax * ax;
            const float ax3 = ax2 * ax;
            if (ax < 1.0f) {
                return ((12.0f - 9.0f * B - 6.0f * C) * ax3 + (-18.0f + 12.0f * B + 6.0f * C) * ax2 + (6.0f - 2.0f * B)) / 6.0f;
            }
            if (ax < 2.0f) {
                return ((-B - 6.0f * C) * ax3 + (6.0f * B + 30.0f * C) * ax2 + (-12.0f * B - 48.0f * C) * ax + (8.0f * B + 24.0f * C)) / 6.0f;
            }
            return 0.0f;
        }
        case TS_MIP_GAUSSIAN:
            if (out_support) *out_support = 2.0f;
            return (ax < 2.0f) ? std::exp(-2.0f * ax * ax) : 0.0f;
        case TS_MIP_KAISER:
        default: {
            if (out_support) *out_support = 3.0f;
            if (ax == 0.0f) return 1.0f;
            if (ax < 3.0f) {
                constexpr float PI = 3.14159265358979323846f;
                const float px = PI * ax;
                const float rad = std::max(1.0f - (ax / 3.0f) * (ax / 3.0f), 0.0f);
                return (std::sin(px) / px) * std::sqrt(rad);
            }
            return 0.0f;
        }
    }
}

static inline void sample_bilinear_rgba(const uint8_t* rgba, uint32_t w, uint32_t h, float u, float v, float out[4]) {
    const float fu = std::clamp(u, 0.0f, 1.0f) * static_cast<float>(std::max<uint32_t>(w, 1) - 1);
    const float fv = std::clamp(v, 0.0f, 1.0f) * static_cast<float>(std::max<uint32_t>(h, 1) - 1);
    const uint32_t x0 = static_cast<uint32_t>(fu);
    const uint32_t y0 = static_cast<uint32_t>(fv);
    const uint32_t x1 = std::min(x0 + 1, w - 1);
    const uint32_t y1 = std::min(y0 + 1, h - 1);
    const float tx = fu - static_cast<float>(x0);
    const float ty = fv - static_cast<float>(y0);

    const uint8_t* p00 = rgba + (static_cast<size_t>(y0) * w + x0) * 4;
    const uint8_t* p10 = rgba + (static_cast<size_t>(y0) * w + x1) * 4;
    const uint8_t* p01 = rgba + (static_cast<size_t>(y1) * w + x0) * 4;
    const uint8_t* p11 = rgba + (static_cast<size_t>(y1) * w + x1) * 4;
    for (int c = 0; c < 4; ++c) {
        const float top = static_cast<float>(p00[c]) * (1.0f - tx) + static_cast<float>(p10[c]) * tx;
        const float bot = static_cast<float>(p01[c]) * (1.0f - tx) + static_cast<float>(p11[c]) * tx;
        out[c] = top * (1.0f - ty) + bot * ty;
    }
}

}  // namespace tsedit::vtf

extern "C" void ts_decode_dxt1(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba, uint8_t one_bit_alpha) {
    using namespace tsedit::vtf;
    if (!src || !out_rgba || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            const size_t block_idx = (static_cast<size_t>(by) * bw + bx) * 8;
            if (block_idx + 8 > src_len) continue;
            const uint8_t* b = src + block_idx;
            const uint16_t c0 = read_u16_le(b);
            const uint16_t c1 = read_u16_le(b + 2);
            const uint32_t code = read_u32_le(b + 4);
            uint8_t rgb0[3], rgb1[3];
            rgb565_to_rgb888(c0, rgb0);
            rgb565_to_rgb888(c1, rgb1);
            uint8_t pal[4][4];
            pal[0][0] = rgb0[0]; pal[0][1] = rgb0[1]; pal[0][2] = rgb0[2]; pal[0][3] = 255;
            pal[1][0] = rgb1[0]; pal[1][1] = rgb1[1]; pal[1][2] = rgb1[2]; pal[1][3] = 255;
            if (c0 > c1) {
                for (int c = 0; c < 3; ++c) {
                    pal[2][c] = static_cast<uint8_t>((2 * rgb0[c] + rgb1[c]) / 3);
                    pal[3][c] = static_cast<uint8_t>((rgb0[c] + 2 * rgb1[c]) / 3);
                }
                pal[2][3] = 255;
                pal[3][3] = 255;
            } else {
                for (int c = 0; c < 3; ++c) {
                    pal[2][c] = static_cast<uint8_t>((rgb0[c] + rgb1[c]) / 2);
                    pal[3][c] = 0;
                }
                pal[2][3] = 255;
                pal[3][3] = one_bit_alpha ? 0 : 255;
            }
            for (uint32_t py = 0; py < 4; ++py) {
                const uint32_t y = by * 4 + py;
                if (y >= h) continue;
                for (uint32_t px = 0; px < 4; ++px) {
                    const uint32_t x = bx * 4 + px;
                    if (x >= w) continue;
                    const uint32_t idx = (code >> (2 * (py * 4 + px))) & 0x3;
                    std::memcpy(out_rgba + (static_cast<size_t>(y) * w + x) * 4, pal[idx], 4);
                }
            }
        }
    }
}

extern "C" void ts_decode_dxt3(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba) {
    using namespace tsedit::vtf;
    if (!src || !out_rgba || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            const size_t block_idx = (static_cast<size_t>(by) * bw + bx) * 16;
            if (block_idx + 16 > src_len) continue;
            const uint8_t* b = src + block_idx;
            const uint64_t alpha_bits = read_u64_le(b);
            const uint16_t c0 = read_u16_le(b + 8);
            const uint16_t c1 = read_u16_le(b + 10);
            const uint32_t code = read_u32_le(b + 12);
            uint8_t pal[4][3];
            rgb565_to_rgb888(c0, pal[0]);
            rgb565_to_rgb888(c1, pal[1]);
            for (int c = 0; c < 3; ++c) {
                pal[2][c] = static_cast<uint8_t>((2 * pal[0][c] + pal[1][c]) / 3);
                pal[3][c] = static_cast<uint8_t>((pal[0][c] + 2 * pal[1][c]) / 3);
            }
            for (uint32_t py = 0; py < 4; ++py) {
                const uint32_t y = by * 4 + py;
                if (y >= h) continue;
                for (uint32_t px = 0; px < 4; ++px) {
                    const uint32_t x = bx * 4 + px;
                    if (x >= w) continue;
                    const uint32_t bit_i = py * 4 + px;
                    const uint32_t idx = (code >> (2 * bit_i)) & 0x3;
                    const uint8_t a4 = static_cast<uint8_t>((alpha_bits >> (4 * bit_i)) & 0xF);
                    uint8_t* dst = out_rgba + (static_cast<size_t>(y) * w + x) * 4;
                    dst[0] = pal[idx][0];
                    dst[1] = pal[idx][1];
                    dst[2] = pal[idx][2];
                    dst[3] = static_cast<uint8_t>((a4 << 4) | a4);
                }
            }
        }
    }
}

extern "C" void ts_decode_dxt5(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba) {
    using namespace tsedit::vtf;
    if (!src || !out_rgba || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            const size_t block_idx = (static_cast<size_t>(by) * bw + bx) * 16;
            if (block_idx + 16 > src_len) continue;
            const uint8_t* b = src + block_idx;
            uint8_t alphas[16];
            decode_bc4_block(b, alphas);
            const uint16_t c0 = read_u16_le(b + 8);
            const uint16_t c1 = read_u16_le(b + 10);
            const uint32_t code = read_u32_le(b + 12);
            uint8_t pal[4][3];
            rgb565_to_rgb888(c0, pal[0]);
            rgb565_to_rgb888(c1, pal[1]);
            for (int c = 0; c < 3; ++c) {
                pal[2][c] = static_cast<uint8_t>((2 * pal[0][c] + pal[1][c]) / 3);
                pal[3][c] = static_cast<uint8_t>((pal[0][c] + 2 * pal[1][c]) / 3);
            }
            for (uint32_t py = 0; py < 4; ++py) {
                const uint32_t y = by * 4 + py;
                if (y >= h) continue;
                for (uint32_t px = 0; px < 4; ++px) {
                    const uint32_t x = bx * 4 + px;
                    if (x >= w) continue;
                    const uint32_t bit_i = py * 4 + px;
                    const uint32_t idx = (code >> (2 * bit_i)) & 0x3;
                    uint8_t* dst = out_rgba + (static_cast<size_t>(y) * w + x) * 4;
                    dst[0] = pal[idx][0];
                    dst[1] = pal[idx][1];
                    dst[2] = pal[idx][2];
                    dst[3] = alphas[bit_i];
                }
            }
        }
    }
}

extern "C" void ts_decode_ati1n(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba) {
    using namespace tsedit::vtf;
    if (!src || !out_rgba || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            const size_t block_idx = (static_cast<size_t>(by) * bw + bx) * 8;
            if (block_idx + 8 > src_len) continue;
            uint8_t vals[16];
            decode_bc4_block(src + block_idx, vals);
            for (uint32_t py = 0; py < 4; ++py) {
                const uint32_t y = by * 4 + py;
                if (y >= h) continue;
                for (uint32_t px = 0; px < 4; ++px) {
                    const uint32_t x = bx * 4 + px;
                    if (x >= w) continue;
                    const uint8_t v = vals[py * 4 + px];
                    uint8_t* dst = out_rgba + (static_cast<size_t>(y) * w + x) * 4;
                    dst[0] = v; dst[1] = v; dst[2] = v; dst[3] = 255;
                }
            }
        }
    }
}

extern "C" void ts_decode_ati2n(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba) {
    using namespace tsedit::vtf;
    if (!src || !out_rgba || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            const size_t block_idx = (static_cast<size_t>(by) * bw + bx) * 16;
            if (block_idx + 16 > src_len) continue;
            uint8_t r[16], g[16];
            decode_bc4_block(src + block_idx, r);
            decode_bc4_block(src + block_idx + 8, g);
            for (uint32_t py = 0; py < 4; ++py) {
                const uint32_t y = by * 4 + py;
                if (y >= h) continue;
                for (uint32_t px = 0; px < 4; ++px) {
                    const uint32_t x = bx * 4 + px;
                    if (x >= w) continue;
                    const uint32_t i = py * 4 + px;
                    uint8_t* dst = out_rgba + (static_cast<size_t>(y) * w + x) * 4;
                    dst[0] = r[i]; dst[1] = g[i]; dst[2] = 255; dst[3] = 255;
                }
            }
        }
    }
}

extern "C" void ts_encode_dxt1(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt, uint8_t one_bit_alpha) {
    using namespace tsedit::vtf;
    if (!src_rgba || !out_dxt || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    size_t offset = 0;
    uint8_t block[16][4];
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            extract_rgba_block(w, h, src_rgba, bx, by, block);
            encode_dxt_color_block(block, one_bit_alpha != 0, out_dxt + offset);
            offset += 8;
        }
    }
}

extern "C" void ts_encode_dxt3(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt) {
    using namespace tsedit::vtf;
    if (!src_rgba || !out_dxt || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    size_t offset = 0;
    uint8_t block[16][4];
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            extract_rgba_block(w, h, src_rgba, bx, by, block);
            uint64_t alpha_bits = 0;
            for (int i = 0; i < 16; ++i) {
                alpha_bits |= static_cast<uint64_t>(block[i][3] >> 4) << (4 * i);
            }
            write_u64_le(out_dxt + offset, alpha_bits);
            encode_dxt_color_block(block, false, out_dxt + offset + 8);
            offset += 16;
        }
    }
}

extern "C" void ts_encode_dxt5(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt) {
    using namespace tsedit::vtf;
    if (!src_rgba || !out_dxt || w == 0 || h == 0) return;
    const uint32_t bw = (w + 3) / 4;
    const uint32_t bh = (h + 3) / 4;
    size_t offset = 0;
    uint8_t block[16][4];
    uint8_t alphas[16];
    for (uint32_t by = 0; by < bh; ++by) {
        for (uint32_t bx = 0; bx < bw; ++bx) {
            extract_rgba_block(w, h, src_rgba, bx, by, block);
            for (int i = 0; i < 16; ++i) alphas[i] = block[i][3];
            encode_bc4_block(alphas, out_dxt + offset);
            encode_dxt_color_block(block, false, out_dxt + offset + 8);
            offset += 16;
        }
    }
}

extern "C" void ts_resize_rgba8888(
    const uint8_t* src_rgba,
    uint32_t sw,
    uint32_t sh,
    uint8_t* dst_rgba,
    uint32_t dw,
    uint32_t dh,
    uint32_t filter_id,
    uint8_t srgb,
    float* scratch_fsrc,
    float* scratch_temp
) {
    using namespace tsedit::vtf;
    if (!src_rgba || !dst_rgba || sw == 0 || sh == 0 || dw == 0 || dh == 0) return;

    if (filter_id == TS_MIP_POINT || !scratch_fsrc || !scratch_temp) {
        for (uint32_t dy = 0; dy < dh; ++dy) {
            const uint32_t sy = std::min((dy * sh) / dh, sh - 1);
            for (uint32_t dx = 0; dx < dw; ++dx) {
                const uint32_t sx = std::min((dx * sw) / dw, sw - 1);
                std::memcpy(
                    dst_rgba + (static_cast<size_t>(dy) * dw + dx) * 4,
                    src_rgba + (static_cast<size_t>(sy) * sw + sx) * 4,
                    4
                );
            }
        }
        return;
    }

    const size_t src_px = static_cast<size_t>(sw) * sh;
    for (size_t i = 0; i < src_px; ++i) {
        for (int c = 0; c < 4; ++c) {
            const float v = static_cast<float>(src_rgba[i * 4 + c]) / 255.0f;
            scratch_fsrc[i * 4 + c] = (srgb && c < 3) ? std::pow(v, 2.2f) : v;
        }
    }

    float support = 1.0f;
    mip_filter_weight(0.0f, filter_id, &support);

    const float x_scale = static_cast<float>(sw) / static_cast<float>(dw);
    const float x_inv_scale = 1.0f / std::max(x_scale, 1.0f);
    const float x_rad = support * std::max(x_scale, 1.0f);
    for (uint32_t dx = 0; dx < dw; ++dx) {
        const float cx = (static_cast<float>(dx) + 0.5f) * x_scale - 0.5f;
        const int32_t x0 = static_cast<int32_t>(std::floor(cx - x_rad));
        const int32_t x1 = static_cast<int32_t>(std::ceil(cx + x_rad));
        for (uint32_t sy = 0; sy < sh; ++sy) {
            float acc[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
            float wsum = 0.0f;
            for (int32_t sx = x0; sx <= x1; ++sx) {
                const float dist = (static_cast<float>(sx) - cx) * x_inv_scale;
                const float w = mip_filter_weight(dist, filter_id, nullptr);
                if (w == 0.0f) continue;
                const uint32_t csx = static_cast<uint32_t>(std::clamp<int32_t>(sx, 0, static_cast<int32_t>(sw) - 1));
                const float* p = scratch_fsrc + (static_cast<size_t>(sy) * sw + csx) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += p[c] * w;
                wsum += w;
            }
            const float inv = (std::fabs(wsum) > 1e-6f) ? (1.0f / wsum) : 1.0f;
            float* out_t = scratch_temp + (static_cast<size_t>(sy) * dw + dx) * 4;
            for (int c = 0; c < 4; ++c) out_t[c] = acc[c] * inv;
        }
    }

    const float y_scale = static_cast<float>(sh) / static_cast<float>(dh);
    const float y_inv_scale = 1.0f / std::max(y_scale, 1.0f);
    const float y_rad = support * std::max(y_scale, 1.0f);
    for (uint32_t dy = 0; dy < dh; ++dy) {
        const float cy = (static_cast<float>(dy) + 0.5f) * y_scale - 0.5f;
        const int32_t y0 = static_cast<int32_t>(std::floor(cy - y_rad));
        const int32_t y1 = static_cast<int32_t>(std::ceil(cy + y_rad));
        for (uint32_t dx = 0; dx < dw; ++dx) {
            float acc[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
            float wsum = 0.0f;
            for (int32_t sy = y0; sy <= y1; ++sy) {
                const float dist = (static_cast<float>(sy) - cy) * y_inv_scale;
                const float w = mip_filter_weight(dist, filter_id, nullptr);
                if (w == 0.0f) continue;
                const uint32_t csy = static_cast<uint32_t>(std::clamp<int32_t>(sy, 0, static_cast<int32_t>(sh) - 1));
                const float* p = scratch_temp + (static_cast<size_t>(csy) * dw + dx) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += p[c] * w;
                wsum += w;
            }
            const float inv = (std::fabs(wsum) > 1e-6f) ? (1.0f / wsum) : 1.0f;
            uint8_t* dst = dst_rgba + (static_cast<size_t>(dy) * dw + dx) * 4;
            for (int c = 0; c < 4; ++c) {
                float v = std::clamp(acc[c] * inv, 0.0f, 1.0f);
                if (srgb && c < 3) v = std::pow(v, 1.0f / 2.2f);
                dst[c] = static_cast<uint8_t>(std::clamp(std::round(v * 255.0f), 0.0f, 255.0f));
            }
        }
    }
}

extern "C" void ts_generate_normal_map_sobel(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    float scale,
    uint8_t wrap,
    uint8_t* dst_rgba
) {
    if (!src_rgba || !dst_rgba || w == 0 || h == 0) return;
    auto sample_luma = [&](int32_t x, int32_t y) -> float {
        int32_t cx = wrap ? ((x % static_cast<int32_t>(w) + static_cast<int32_t>(w)) % static_cast<int32_t>(w))
                          : std::clamp<int32_t>(x, 0, static_cast<int32_t>(w) - 1);
        int32_t cy = wrap ? ((y % static_cast<int32_t>(h) + static_cast<int32_t>(h)) % static_cast<int32_t>(h))
                          : std::clamp<int32_t>(y, 0, static_cast<int32_t>(h) - 1);
        const uint8_t* p = src_rgba + (static_cast<size_t>(cy) * w + static_cast<uint32_t>(cx)) * 4;
        return (0.2126f * p[0] + 0.7152f * p[1] + 0.0722f * p[2]) / 255.0f;
    };

    for (uint32_t y = 0; y < h; ++y) {
        for (uint32_t x = 0; x < w; ++x) {
            const int32_t ix = static_cast<int32_t>(x);
            const int32_t iy = static_cast<int32_t>(y);
            const float tl = sample_luma(ix - 1, iy - 1);
            const float t  = sample_luma(ix,     iy - 1);
            const float tr = sample_luma(ix + 1, iy - 1);
            const float l  = sample_luma(ix - 1, iy);
            const float r  = sample_luma(ix + 1, iy);
            const float bl = sample_luma(ix - 1, iy + 1);
            const float b  = sample_luma(ix,     iy + 1);
            const float br = sample_luma(ix + 1, iy + 1);

            const float gx = (tr + 2.0f * r + br) - (tl + 2.0f * l + bl);
            const float gy = (bl + 2.0f * b + br) - (tl + 2.0f * t + tr);
            float nx = -gx * scale;
            float ny = -gy * scale;
            float nz = 1.0f;
            const float inv = 1.0f / std::sqrt(nx * nx + ny * ny + nz * nz);
            nx *= inv; ny *= inv; nz *= inv;

            uint8_t* dst = dst_rgba + (static_cast<size_t>(y) * w + x) * 4;
            dst[0] = static_cast<uint8_t>(std::clamp((nx * 0.5f + 0.5f) * 255.0f, 0.0f, 255.0f));
            dst[1] = static_cast<uint8_t>(std::clamp((ny * 0.5f + 0.5f) * 255.0f, 0.0f, 255.0f));
            dst[2] = static_cast<uint8_t>(std::clamp((nz * 0.5f + 0.5f) * 255.0f, 0.0f, 255.0f));
            dst[3] = src_rgba[(static_cast<size_t>(y) * w + x) * 4 + 3];
        }
    }
}

extern "C" void ts_composite_eyerefract(
    uint8_t* rgba,
    uint32_t w,
    uint32_t h,
    const uint8_t* ao_rgba,
    uint32_t ao_w,
    uint32_t ao_h
) {
    using namespace tsedit::vtf;
    if (!rgba || w == 0 || h == 0) return;

    float center_a_sum = 0.0f; uint32_t center_n = 0;
    float border_a_sum = 0.0f; float border_luma_sum = 0.0f; uint32_t border_n = 0;
    for (uint32_t y = 0; y < h; ++y) {
        const float v = (static_cast<float>(y) + 0.5f) / static_cast<float>(h);
        for (uint32_t x = 0; x < w; ++x) {
            const float u = (static_cast<float>(x) + 0.5f) / static_cast<float>(w);
            const size_t i = (static_cast<size_t>(y) * w + x) * 4;
            const float r = std::sqrt((u - 0.5f) * (u - 0.5f) + (v - 0.5f) * (v - 0.5f));
            if (r <= 0.16f) {
                center_a_sum += static_cast<float>(rgba[i + 3]) / 255.0f;
                ++center_n;
            }
            if (x < 2 || x + 2 >= w || y < 2 || y + 2 >= h) {
                border_a_sum += static_cast<float>(rgba[i + 3]) / 255.0f;
                border_luma_sum += rgba[i] * 0.299f + rgba[i + 1] * 0.587f + rgba[i + 2] * 0.114f;
                ++border_n;
            }
        }
    }
    const float ca = center_n ? (center_a_sum / center_n) : 1.0f;
    const float ba = border_n ? (border_a_sum / border_n) : 1.0f;
    const float bl = border_n ? (border_luma_sum / border_n) : 230.0f;

    const bool normal_cutout = (ca > 0.55f && ba < 0.35f);
    const bool needs_outer_sclera = !normal_cutout && (ca + 0.08f < ba || bl < 175.0f || ba < 0.90f);

    float iris_edge_r = 0.43f;
    if (needs_outer_sclera) {
        iris_edge_r = 0.22f;
        if (w >= 8 && h >= 8) {
            const float dirs[4][2] = { {1.0f, 0.0f}, {-1.0f, 0.0f}, {0.0f, 1.0f}, {0.0f, -1.0f} };
            for (int s = 6; s <= 28; ++s) {
                const float r = std::clamp(static_cast<float>(s) / 64.0f, 0.10f, 0.44f);
                float a_sum = 0.0f;
                for (int d = 0; d < 4; ++d) {
                    float smp[4];
                    sample_bilinear_rgba(rgba, w, h, 0.5f + dirs[d][0] * r, 0.5f + dirs[d][1] * r, smp);
                    a_sum += smp[3] / 255.0f;
                }
                if (a_sum * 0.25f >= 0.20f) {
                    iris_edge_r = std::clamp(r, 0.18f, 0.43f);
                    break;
                }
            }
        }
    }

    for (uint32_t y = 0; y < h; ++y) {
        const float v = (static_cast<float>(y) + 0.5f) / static_cast<float>(h);
        for (uint32_t x = 0; x < w; ++x) {
            const float u = (static_cast<float>(x) + 0.5f) / static_cast<float>(w);
            const size_t i = (static_cast<size_t>(y) * w + x) * 4;
            float ao_tint[3];
            if (ao_rgba && ao_w > 0 && ao_h > 0) {
                float s[4];
                sample_bilinear_rgba(ao_rgba, ao_w, ao_h, u, v, s);
                const float ao_l = (s[0] * 0.299f + s[1] * 0.587f + s[2] * 0.114f) / 255.0f;
                const float factor = std::clamp(0.74f + 0.26f * ao_l, 0.72f, 1.0f);
                ao_tint[0] = 235.0f * factor;
                ao_tint[1] = 231.0f * factor;
                ao_tint[2] = 227.0f * factor;
            } else {
                const float edge_dist = std::max(std::fabs(u - 0.5f), std::fabs(v - 0.5f));
                const float edge_ao = std::clamp(1.0f - std::max(edge_dist - 0.36f, 0.0f) * 1.1f, 0.80f, 1.0f);
                ao_tint[0] = 235.0f * edge_ao;
                ao_tint[1] = 231.0f * edge_ao;
                ao_tint[2] = 227.0f * edge_ao;
            }

            if (normal_cutout) {
                const float a = static_cast<float>(rgba[i + 3]) / 255.0f;
                for (int c = 0; c < 3; ++c) {
                    rgba[i + c] = static_cast<uint8_t>(std::clamp(std::round(rgba[i + c] * a + ao_tint[c] * (1.0f - a)), 0.0f, 255.0f));
                }
            } else if (needs_outer_sclera) {
                const float r = std::sqrt((u - 0.5f) * (u - 0.5f) + (v - 0.5f) * (v - 0.5f));
                const float t = std::clamp((r - iris_edge_r) / 0.045f, 0.0f, 1.0f);
                const float sclera_mix = t * t * (3.0f - 2.0f * t);
                for (int c = 0; c < 3; ++c) {
                    rgba[i + c] = static_cast<uint8_t>(std::clamp(std::round(rgba[i + c] * (1.0f - sclera_mix) + ao_tint[c] * sclera_mix), 0.0f, 255.0f));
                }
            }
            rgba[i + 3] = 255;
        }
    }
}

extern "C" void ts_photocraft_levels_exposure(
    uint8_t* rgba,
    uint32_t pixel_count,
    float black_pt,
    float white_pt,
    float gamma,
    float exposure_ev,
    float saturation
) {
    if (!rgba || pixel_count == 0) return;
    const float span = std::max(white_pt - black_pt, 1e-4f);
    const float inv_gamma = 1.0f / std::max(gamma, 0.05f);
    const float exp_mul = std::exp2(exposure_ev);
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        float r = std::pow(std::clamp((p[0] / 255.0f - black_pt) / span, 0.0f, 1.0f), inv_gamma) * exp_mul;
        float g = std::pow(std::clamp((p[1] / 255.0f - black_pt) / span, 0.0f, 1.0f), inv_gamma) * exp_mul;
        float b = std::pow(std::clamp((p[2] / 255.0f - black_pt) / span, 0.0f, 1.0f), inv_gamma) * exp_mul;
        const float lum = 0.2126f * r + 0.7152f * g + 0.0722f * b;
        r = std::clamp(lum + (r - lum) * saturation, 0.0f, 1.0f);
        g = std::clamp(lum + (g - lum) * saturation, 0.0f, 1.0f);
        b = std::clamp(lum + (b - lum) * saturation, 0.0f, 1.0f);
        p[0] = static_cast<uint8_t>(std::round(r * 255.0f));
        p[1] = static_cast<uint8_t>(std::round(g * 255.0f));
        p[2] = static_cast<uint8_t>(std::round(b * 255.0f));
    }
}

extern "C" void ts_photocraft_separable_blur(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    float radius,
    uint8_t* scratch_rgba,
    uint8_t* dst_rgba
) {
    if (!src_rgba || !scratch_rgba || !dst_rgba || w == 0 || h == 0) return;
    const int32_t rad = std::clamp(static_cast<int32_t>(std::round(radius)), 0, 12);
    if (rad == 0) {
        std::memcpy(dst_rgba, src_rgba, static_cast<size_t>(w) * h * 4);
        return;
    }
    const float sigma = std::max(radius * 0.5f, 0.5f);
    const float denom = 2.0f * sigma * sigma;
    for (uint32_t y = 0; y < h; ++y) {
        for (uint32_t x = 0; x < w; ++x) {
            float acc[4] = {}; float wsum = 0.0f;
            for (int32_t k = -rad; k <= rad; ++k) {
                const uint32_t sx = static_cast<uint32_t>(std::clamp<int32_t>(static_cast<int32_t>(x) + k, 0, static_cast<int32_t>(w) - 1));
                const float wt = std::exp(-static_cast<float>(k * k) / denom);
                const uint8_t* p = src_rgba + (static_cast<size_t>(y) * w + sx) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += p[c] * wt;
                wsum += wt;
            }
            uint8_t* d = scratch_rgba + (static_cast<size_t>(y) * w + x) * 4;
            for (int c = 0; c < 4; ++c) d[c] = static_cast<uint8_t>(std::clamp(std::round(acc[c] / wsum), 0.0f, 255.0f));
        }
    }
    for (uint32_t y = 0; y < h; ++y) {
        for (uint32_t x = 0; x < w; ++x) {
            float acc[4] = {}; float wsum = 0.0f;
            for (int32_t k = -rad; k <= rad; ++k) {
                const uint32_t sy = static_cast<uint32_t>(std::clamp<int32_t>(static_cast<int32_t>(y) + k, 0, static_cast<int32_t>(h) - 1));
                const float wt = std::exp(-static_cast<float>(k * k) / denom);
                const uint8_t* p = scratch_rgba + (static_cast<size_t>(sy) * w + x) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += p[c] * wt;
                wsum += wt;
            }
            uint8_t* d = dst_rgba + (static_cast<size_t>(y) * w + x) * 4;
            for (int c = 0; c < 4; ++c) d[c] = static_cast<uint8_t>(std::clamp(std::round(acc[c] / wsum), 0.0f, 255.0f));
        }
    }
}
