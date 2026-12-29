#include "tsedit_image_dsp.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::dsp {

static inline float clamp01(float v) { return std::clamp(v, 0.0f, 1.0f); }
static inline uint8_t f2u8(float v) {
    return static_cast<uint8_t>(std::clamp(std::round(v * 255.0f), 0.0f, 255.0f));
}

static inline void rgb_to_hsl(float r, float g, float b, float& h, float& s, float& l) {
    const float mx = std::max({r, g, b});
    const float mn = std::min({r, g, b});
    l = (mx + mn) * 0.5f;
    const float d = mx - mn;
    if (d < 1e-5f) {
        h = 0.0f;
        s = 0.0f;
        return;
    }
    s = (l > 0.5f) ? (d / (2.0f - mx - mn)) : (d / (mx + mn));
    if (std::fabs(mx - r) < 1e-5f) {
        h = (g - b) / d + ((g < b) ? 6.0f : 0.0f);
    } else if (std::fabs(mx - g) < 1e-5f) {
        h = (b - r) / d + 2.0f;
    } else {
        h = (r - g) / d + 4.0f;
    }
    h /= 6.0f;
}

static inline float hue2rgb(float p, float q, float t) {
    t = t - std::floor(t);
    if (t < 1.0f / 6.0f) return p + (q - p) * 6.0f * t;
    if (t < 0.5f) return q;
    if (t < 2.0f / 3.0f) return p + (q - p) * (2.0f / 3.0f - t) * 6.0f;
    return p;
}

static inline void hsl_to_rgb(float h, float s, float l, float& r, float& g, float& b) {
    if (s <= 1e-5f) {
        r = g = b = l;
        return;
    }
    const float q = (l < 0.5f) ? (l * (1.0f + s)) : (l + s - l * s);
    const float p = 2.0f * l - q;
    r = hue2rgb(p, q, h + 1.0f / 3.0f);
    g = hue2rgb(p, q, h);
    b = hue2rgb(p, q, h - 1.0f / 3.0f);
}

static inline void blend_pixel_src_over(uint8_t* dst, float sr, float sg, float sb, float sa) {
    if (sa <= 0.0001f) return;
    const float da = dst[3] / 255.0f;
    const float out_a = sa + da * (1.0f - sa);
    if (out_a <= 1e-5f) {
        dst[0] = dst[1] = dst[2] = dst[3] = 0;
        return;
    }
    const float dr = dst[0] / 255.0f, dg = dst[1] / 255.0f, db = dst[2] / 255.0f;
    dst[0] = f2u8((sr * sa + dr * da * (1.0f - sa)) / out_a);
    dst[1] = f2u8((sg * sa + dg * da * (1.0f - sa)) / out_a);
    dst[2] = f2u8((sb * sa + db * da * (1.0f - sa)) / out_a);
    dst[3] = f2u8(out_a);
}

}  // namespace tsedit::dsp

extern "C" void ts_img_paint_brush_segment(
    uint8_t* rgba, uint32_t w, uint32_t h,
    float x0, float y0, float x1, float y1,
    float radius, float hardness, float opacity,
    uint8_t r, uint8_t g, uint8_t b, uint8_t erase
) {
    if (!rgba || w == 0 || h == 0) return;
    const float rad = std::max(radius, 0.5f);
    const float step = std::clamp(rad * 0.30f, 0.5f, 6.0f);
    const float dx = x1 - x0;
    const float dy = y1 - y0;
    const float dist = std::sqrt(dx * dx + dy * dy);
    const uint32_t steps = static_cast<uint32_t>(std::max(std::ceil(dist / step), 1.0f));
    const float hard = std::clamp(hardness, 0.0f, 0.99f);
    const float base_op = tsedit::dsp::clamp01(opacity);
    const float cr = r / 255.0f, cg = g / 255.0f, cb = b / 255.0f;
    const int32_t iw = static_cast<int32_t>(w), ih = static_cast<int32_t>(h);

    for (uint32_t s = 0; s <= steps; ++s) {
        const float t = static_cast<float>(s) / static_cast<float>(steps);
        const float cx = x0 + dx * t;
        const float cy = y0 + dy * t;
        const int32_t min_x = std::max<int32_t>(0, static_cast<int32_t>(std::floor(cx - rad - 1.0f)));
        const int32_t max_x = std::min<int32_t>(iw - 1, static_cast<int32_t>(std::ceil(cx + rad + 1.0f)));
        const int32_t min_y = std::max<int32_t>(0, static_cast<int32_t>(std::floor(cy - rad - 1.0f)));
        const int32_t max_y = std::min<int32_t>(ih - 1, static_cast<int32_t>(std::ceil(cy + rad + 1.0f)));

        for (int32_t y = min_y; y <= max_y; ++y) {
            for (int32_t x = min_x; x <= max_x; ++x) {
                const float ox = (static_cast<float>(x) + 0.5f - cx);
                const float oy = (static_cast<float>(y) + 0.5f - cy);
                const float pd = std::sqrt(ox * ox + oy * oy) / rad;
                if (pd >= 1.0f) continue;
                float falloff = 1.0f;
                if (pd > hard) {
                    const float u = tsedit::dsp::clamp01((pd - hard) / (1.0f - hard));
                    falloff = 1.0f - u * u * (3.0f - 2.0f * u);
                }
                const float strength = tsedit::dsp::clamp01(falloff * base_op);
                uint8_t* p = rgba + (static_cast<size_t>(y) * w + x) * 4;
                if (erase) {
                    const float cur_a = p[3] / 255.0f;
                    p[3] = tsedit::dsp::f2u8(cur_a * (1.0f - strength));
                } else {
                    tsedit::dsp::blend_pixel_src_over(p, cr, cg, cb, strength);
                }
            }
        }
    }
}

extern "C" void ts_img_flood_fill(
    uint8_t* rgba, uint32_t w, uint32_t h,
    int32_t start_x, int32_t start_y,
    uint8_t fill_r, uint8_t fill_g, uint8_t fill_b, uint8_t fill_a,
    uint8_t tolerance, uint8_t* visited_buf, int32_t* stack_xy_buf
) {
    if (!rgba || !visited_buf || !stack_xy_buf || w == 0 || h == 0) return;
    if (start_x < 0 || start_y < 0 || start_x >= static_cast<int32_t>(w) || start_y >= static_cast<int32_t>(h)) return;
    const size_t total = static_cast<size_t>(w) * h;
    std::memset(visited_buf, 0, total);
    const size_t si = (static_cast<size_t>(start_y) * w + start_x) * 4;
    const int32_t sr = rgba[si], sg = rgba[si + 1], sb = rgba[si + 2], sa = rgba[si + 3];
    const int32_t tol = static_cast<int32_t>(tolerance);
    const int32_t iw = static_cast<int32_t>(w), ih = static_cast<int32_t>(h);

    size_t sp = 0;
    stack_xy_buf[sp * 2] = start_x;
    stack_xy_buf[sp * 2 + 1] = start_y;
    visited_buf[static_cast<size_t>(start_y) * w + start_x] = 1;
    ++sp;

    while (sp > 0) {
        --sp;
        const int32_t x = stack_xy_buf[sp * 2];
        const int32_t y = stack_xy_buf[sp * 2 + 1];
        const size_t idx = static_cast<size_t>(y) * w + x;
        const size_t pi = idx * 4;
        const int32_t dr = std::abs(static_cast<int32_t>(rgba[pi]) - sr);
        const int32_t dg = std::abs(static_cast<int32_t>(rgba[pi + 1]) - sg);
        const int32_t db = std::abs(static_cast<int32_t>(rgba[pi + 2]) - sb);
        const int32_t da = std::abs(static_cast<int32_t>(rgba[pi + 3]) - sa);
        if (std::max({dr, dg, db, da}) > tol) continue;

        rgba[pi] = fill_r; rgba[pi + 1] = fill_g; rgba[pi + 2] = fill_b; rgba[pi + 3] = fill_a;
        const int32_t nx[4] = { x + 1, x - 1, x, x };
        const int32_t ny[4] = { y, y, y + 1, y - 1 };
        for (int k = 0; k < 4; ++k) {
            if (nx[k] < 0 || ny[k] < 0 || nx[k] >= iw || ny[k] >= ih) continue;
            const size_t nidx = static_cast<size_t>(ny[k]) * w + nx[k];
            if (!visited_buf[nidx] && sp < total) {
                visited_buf[nidx] = 1;
                stack_xy_buf[sp * 2] = nx[k];
                stack_xy_buf[sp * 2 + 1] = ny[k];
                ++sp;
            }
        }
    }
}

extern "C" void ts_img_composite_layer_over(
    uint8_t* dst_rgba, const uint8_t* src_rgba, uint32_t pixel_count, uint32_t blend_mode, float opacity
) {
    if (!dst_rgba || !src_rgba || pixel_count == 0) return;
    const float op = tsedit::dsp::clamp01(opacity);
    auto ov = [](float a, float b) { return (a < 0.5f) ? (2.0f * a * b) : (1.0f - 2.0f * (1.0f - a) * (1.0f - b)); };
    auto sl = [](float d, float s) {
        if (s <= 0.5f) return d - (1.0f - 2.0f * s) * d * (1.0f - d);
        const float g = (d <= 0.25f) ? (((16.0f * d - 12.0f) * d + 4.0f) * d) : std::sqrt(d);
        return d + (2.0f * s - 1.0f) * (g - d);
    };
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* d = dst_rgba + static_cast<size_t>(i) * 4;
        const uint8_t* s = src_rgba + static_cast<size_t>(i) * 4;
        const float sa = (s[3] / 255.0f) * op;
        if (sa <= 0.0001f) continue;
        const float dr = d[0] / 255.0f, dg = d[1] / 255.0f, db = d[2] / 255.0f, da = d[3] / 255.0f;
        const float sr = s[0] / 255.0f, sg = s[1] / 255.0f, sb = s[2] / 255.0f;
        float br = sr, bg = sg, bb = sb;
        switch (blend_mode) {
            case TS_BLEND_MULTIPLY: br = dr * sr; bg = dg * sg; bb = db * sb; break;
            case TS_BLEND_SCREEN: br = 1.0f - (1.0f - dr) * (1.0f - sr); bg = 1.0f - (1.0f - dg) * (1.0f - sg); bb = 1.0f - (1.0f - db) * (1.0f - sb); break;
            case TS_BLEND_OVERLAY: br = ov(dr, sr); bg = ov(dg, sg); bb = ov(db, sb); break;
            case TS_BLEND_SOFT_LIGHT: br = sl(dr, sr); bg = sl(dg, sg); bb = sl(db, sb); break;
            case TS_BLEND_HARD_LIGHT: br = ov(sr, dr); bg = ov(sg, dg); bb = ov(sb, db); break;
            case TS_BLEND_DARKEN: br = std::min(dr, sr); bg = std::min(dg, sg); bb = std::min(db, sb); break;
            case TS_BLEND_LIGHTEN: br = std::max(dr, sr); bg = std::max(dg, sg); bb = std::max(db, sb); break;
            case TS_BLEND_DIFFERENCE: br = std::fabs(dr - sr); bg = std::fabs(dg - sg); bb = std::fabs(db - sb); break;
            case TS_BLEND_ADD: br = std::min(dr + sr, 1.0f); bg = std::min(dg + sg, 1.0f); bb = std::min(db + sb, 1.0f); break;
            default: break;
        }
        const float out_a = sa + da * (1.0f - sa);
        if (out_a <= 1e-5f) continue;
        d[0] = tsedit::dsp::f2u8((sa * ((1.0f - da) * sr + da * br) + (1.0f - sa) * da * dr) / out_a);
        d[1] = tsedit::dsp::f2u8((sa * ((1.0f - da) * sg + da * bg) + (1.0f - sa) * da * dg) / out_a);
        d[2] = tsedit::dsp::f2u8((sa * ((1.0f - da) * sb + da * bb) + (1.0f - sa) * da * db) / out_a);
        d[3] = tsedit::dsp::f2u8(out_a);
    }
}

extern "C" void ts_img_brightness_contrast_hsl(
    uint8_t* rgba, uint32_t pixel_count, float brightness, float contrast, float hue_deg, float sat_pct
) {
    if (!rgba || pixel_count == 0) return;
    const float b_shift = brightness / 100.0f;
    const float c_val = std::clamp(contrast, -100.0f, 100.0f);
    const float c_factor = (259.0f * (c_val * 2.55f + 255.0f)) / (255.0f * std::max(259.0f - c_val * 2.55f, 1.0f));
    const float h_shift = hue_deg / 360.0f;
    const float s_pct = sat_pct / 100.0f;

    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        float r = tsedit::dsp::clamp01((p[0] / 255.0f - 0.5f) * c_factor + 0.5f + b_shift);
        float g = tsedit::dsp::clamp01((p[1] / 255.0f - 0.5f) * c_factor + 0.5f + b_shift);
        float b = tsedit::dsp::clamp01((p[2] / 255.0f - 0.5f) * c_factor + 0.5f + b_shift);
        if (std::fabs(h_shift) > 0.001f || std::fabs(s_pct) > 0.001f) {
            float hh, ss, ll;
            tsedit::dsp::rgb_to_hsl(r, g, b, hh, ss, ll);
            const float new_s = tsedit::dsp::clamp01((s_pct >= 0.0f) ? (ss + (1.0f - ss) * s_pct) : (ss * (1.0f + s_pct)));
            const float nh = hh + h_shift - std::floor(hh + h_shift);
            tsedit::dsp::hsl_to_rgb(nh, new_s, ll, r, g, b);
        }
        p[0] = tsedit::dsp::f2u8(r); p[1] = tsedit::dsp::f2u8(g); p[2] = tsedit::dsp::f2u8(b);
    }
}

extern "C" void ts_img_temperature_tint(uint8_t* rgba, uint32_t pixel_count, float temperature, float tint) {
    if (!rgba || pixel_count == 0) return;
    const float temp_n = std::clamp(temperature / 100.0f, -1.0f, 1.0f);
    const float tint_n = std::clamp(tint / 100.0f, -1.0f, 1.0f);
    const float r_scale = 1.0f + temp_n * 0.24f + tint_n * 0.10f;
    const float g_scale = 1.0f - tint_n * 0.18f + temp_n * 0.04f;
    const float b_scale = 1.0f - temp_n * 0.26f + tint_n * 0.10f;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        const float luma_b = 0.2126f * p[0] + 0.7152f * p[1] + 0.0722f * p[2];
        const float rr = p[0] * r_scale, gg = p[1] * g_scale, bb = p[2] * b_scale;
        const float luma_a = std::max(0.2126f * rr + 0.7152f * gg + 0.0722f * bb, 0.001f);
        const float luma_c = std::clamp(luma_b / luma_a, 0.7f, 1.35f);
        const float k = 0.35f + 0.65f * luma_c;
        p[0] = static_cast<uint8_t>(std::clamp(std::round(rr * k), 0.0f, 255.0f));
        p[1] = static_cast<uint8_t>(std::clamp(std::round(gg * k), 0.0f, 255.0f));
        p[2] = static_cast<uint8_t>(std::clamp(std::round(bb * k), 0.0f, 255.0f));
    }
}

extern "C" void ts_img_levels(uint8_t* rgba, uint32_t pixel_count, uint8_t in_black, float gamma, uint8_t in_white) {
    if (!rgba || pixel_count == 0) return;
    const float ib = std::clamp(in_black / 255.0f, 0.0f, 0.98f);
    const float iw = std::clamp(in_white / 255.0f, ib + (1.0f / 255.0f), 1.0f);
    const float range = std::max(iw - ib, 1e-6f);
    const float g = std::clamp(gamma, 0.1f, 4.0f);
    const float c = 1.0f / g;
    const float a = std::pow(2.0f, g);
    const float q = 2.2f;
    const float u1 = std::pow((1.0f - c / q) / (a * (1.0f - 1.0f / q)), 1.0f / (1.0f - c));
    const float b_coef = (u1 > 0.0f && std::isfinite(u1)) ? ((a * u1 - std::pow(u1, c)) / std::pow(u1, q)) : 0.0f;

    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        for (int k = 0; k < 3; ++k) {
            const float u = tsedit::dsp::clamp01((p[k] / 255.0f - ib) / range);
            float out;
            if (g <= 1.0f || u >= u1 || u1 <= 0.0f || !std::isfinite(u1) || !std::isfinite(b_coef)) {
                out = std::pow(u, c);
            } else {
                out = a * u - b_coef * std::pow(u, q);
            }
            p[k] = static_cast<uint8_t>(std::clamp(std::floor(tsedit::dsp::clamp01(out) * 255.0f + 0.5f), 0.0f, 255.0f));
        }
    }
}

extern "C" void ts_img_exposure(uint8_t* rgba, uint32_t pixel_count, float ev) {
    if (!rgba || pixel_count == 0) return;
    const float gain = std::pow(2.0f, std::clamp(ev, -5.0f, 5.0f));
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        for (int k = 0; k < 3; ++k) {
            const float lin = tsedit::dsp::clamp01(std::pow(p[k] / 255.0f, 2.2f) * gain);
            p[k] = tsedit::dsp::f2u8(std::pow(lin, 1.0f / 2.2f));
        }
    }
}

extern "C" void ts_img_color_balance(uint8_t* rgba, uint32_t pixel_count, float r_mid, float g_mid, float b_mid, uint8_t preserve_luma) {
    if (!rgba || pixel_count == 0) return;
    const float m[3] = { std::clamp(r_mid, -100.0f, 100.0f), std::clamp(g_mid, -100.0f, 100.0f), std::clamp(b_mid, -100.0f, 100.0f) };
    const float mx = std::max({m[0], m[1], m[2]}), mn = std::min({m[0], m[1], m[2]});
    float gammas[3];
    for (int ch = 0; ch < 3; ++ch) {
        const float eff = preserve_luma ? (m[ch] - 0.5f * (mx + mn)) : m[ch];
        gammas[ch] = std::max(std::pow(2.0f, eff / 100.0f), 0.05f);
    }
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        for (int ch = 0; ch < 3; ++ch) {
            p[ch] = tsedit::dsp::f2u8(std::pow(tsedit::dsp::clamp01(p[ch] / 255.0f), 1.0f / gammas[ch]));
        }
    }
}

extern "C" void ts_img_posterize(uint8_t* rgba, uint32_t pixel_count, uint8_t levels) {
    if (!rgba || pixel_count == 0) return;
    const float n = static_cast<float>(std::max<uint8_t>(levels, 2) - 1);
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        for (int k = 0; k < 3; ++k) {
            p[k] = tsedit::dsp::f2u8(tsedit::dsp::clamp01(std::round((p[k] / 255.0f) * n) / n));
        }
    }
}

extern "C" void ts_img_threshold(uint8_t* rgba, uint32_t pixel_count, uint8_t threshold) {
    if (!rgba || pixel_count == 0) return;
    const float rhs = 100.0f * threshold - 50.0f;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        const uint8_t v = (30.0f * p[0] + 59.0f * p[1] + 11.0f * p[2] > rhs) ? 255 : 0;
        p[0] = p[1] = p[2] = v;
    }
}

extern "C" void ts_img_gaussian_blur(
    const uint8_t* src_rgba, uint32_t w, uint32_t h, float sigma,
    float* scratch_prem, float* scratch_tmp, uint8_t* dst_rgba
) {
    if (!src_rgba || !scratch_prem || !scratch_tmp || !dst_rgba || w == 0 || h == 0) return;
    const size_t n = static_cast<size_t>(w) * h;
    if (sigma < 0.1f) {
        std::memcpy(dst_rgba, src_rgba, n * 4);
        return;
    }
    const int32_t r = std::clamp(static_cast<int32_t>(std::ceil(sigma * 3.0f)), 1, 56);
    float kernel[115];
    float ksum = 0.0f;
    for (int32_t i = -r; i <= r; ++i) {
        const float kv = std::exp(-static_cast<float>(i * i) / (2.0f * sigma * sigma));
        kernel[i + r] = kv;
        ksum += kv;
    }
    for (int32_t i = 0; i <= 2 * r; ++i) kernel[i] /= ksum;

    for (size_t i = 0; i < n; ++i) {
        const float a = src_rgba[i * 4 + 3] / 255.0f;
        scratch_prem[i * 4] = (src_rgba[i * 4] / 255.0f) * a;
        scratch_prem[i * 4 + 1] = (src_rgba[i * 4 + 1] / 255.0f) * a;
        scratch_prem[i * 4 + 2] = (src_rgba[i * 4 + 2] / 255.0f) * a;
        scratch_prem[i * 4 + 3] = a;
    }

    const int32_t iw = static_cast<int32_t>(w), ih = static_cast<int32_t>(h);
    for (int32_t y = 0; y < ih; ++y) {
        for (int32_t x = 0; x < iw; ++x) {
            float acc[4] = {};
            for (int32_t k = -r; k <= r; ++k) {
                const int32_t sx = std::clamp(x + k, 0, iw - 1);
                const float* s = scratch_prem + (static_cast<size_t>(y) * w + sx) * 4;
                const float kv = kernel[k + r];
                for (int c = 0; c < 4; ++c) acc[c] += s[c] * kv;
            }
            float* d = scratch_tmp + (static_cast<size_t>(y) * w + x) * 4;
            d[0] = acc[0]; d[1] = acc[1]; d[2] = acc[2]; d[3] = acc[3];
        }
    }
    for (int32_t y = 0; y < ih; ++y) {
        for (int32_t x = 0; x < iw; ++x) {
            float acc[4] = {};
            for (int32_t k = -r; k <= r; ++k) {
                const int32_t sy = std::clamp(y + k, 0, ih - 1);
                const float* s = scratch_tmp + (static_cast<size_t>(sy) * w + x) * 4;
                const float kv = kernel[k + r];
                for (int c = 0; c < 4; ++c) acc[c] += s[c] * kv;
            }
            const float a = tsedit::dsp::clamp01(acc[3]);
            uint8_t* d = dst_rgba + (static_cast<size_t>(y) * w + x) * 4;
            if (a > 1e-4f) {
                d[0] = tsedit::dsp::f2u8(tsedit::dsp::clamp01(acc[0] / a));
                d[1] = tsedit::dsp::f2u8(tsedit::dsp::clamp01(acc[1] / a));
                d[2] = tsedit::dsp::f2u8(tsedit::dsp::clamp01(acc[2] / a));
                d[3] = tsedit::dsp::f2u8(a);
            } else {
                d[0] = d[1] = d[2] = d[3] = 0;
            }
        }
    }
}

extern "C" void ts_img_sharpen(
    uint8_t* rgba, uint32_t w, uint32_t h, float amount,
    float* scratch_prem, float* scratch_tmp, uint8_t* scratch_blur_rgba
) {
    if (!rgba || !scratch_blur_rgba || w == 0 || h == 0) return;
    ts_img_gaussian_blur(rgba, w, h, 1.2f, scratch_prem, scratch_tmp, scratch_blur_rgba);
    const float amt = std::clamp(amount, 0.1f, 3.0f);
    const size_t n = static_cast<size_t>(w) * h;
    for (size_t i = 0; i < n; ++i) {
        for (int k = 0; k < 3; ++k) {
            const float orig = rgba[i * 4 + k];
            const float diff = orig - scratch_blur_rgba[i * 4 + k];
            rgba[i * 4 + k] = static_cast<uint8_t>(std::clamp(std::round(orig + diff * amt), 0.0f, 255.0f));
        }
    }
}

extern "C" void ts_img_pixelate(const uint8_t* src_rgba, uint8_t* dst_rgba, uint32_t w, uint32_t h, uint32_t block_px) {
    if (!src_rgba || !dst_rgba || w == 0 || h == 0) return;
    const uint32_t bs = std::clamp<uint32_t>(block_px, 2, 64);
    for (uint32_t by = 0; by < h; by += bs) {
        for (uint32_t bx = 0; bx < w; bx += bs) {
            const uint32_t ey = std::min(by + bs, h), ex = std::min(bx + bs, w);
            uint64_t sum[4] = {}; uint64_t cnt = 0;
            for (uint32_t y = by; y < ey; ++y) {
                for (uint32_t x = bx; x < ex; ++x) {
                    const size_t si = (static_cast<size_t>(y) * w + x) * 4;
                    sum[0] += src_rgba[si]; sum[1] += src_rgba[si + 1]; sum[2] += src_rgba[si + 2]; sum[3] += src_rgba[si + 3];
                    ++cnt;
                }
            }
            const uint8_t avg[4] = {
                static_cast<uint8_t>(sum[0] / cnt), static_cast<uint8_t>(sum[1] / cnt),
                static_cast<uint8_t>(sum[2] / cnt), static_cast<uint8_t>(sum[3] / cnt),
            };
            for (uint32_t y = by; y < ey; ++y) {
                for (uint32_t x = bx; x < ex; ++x) {
                    const size_t di = (static_cast<size_t>(y) * w + x) * 4;
                    dst_rgba[di] = avg[0]; dst_rgba[di + 1] = avg[1]; dst_rgba[di + 2] = avg[2]; dst_rgba[di + 3] = avg[3];
                }
            }
        }
    }
}

extern "C" void ts_img_grayscale(uint8_t* rgba, uint32_t pixel_count) {
    if (!rgba) return;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        const uint8_t y = static_cast<uint8_t>(std::clamp(std::round(0.299f * p[0] + 0.587f * p[1] + 0.114f * p[2]), 0.0f, 255.0f));
        p[0] = p[1] = p[2] = y;
    }
}

extern "C" void ts_img_invert(uint8_t* rgba, uint32_t pixel_count) {
    if (!rgba) return;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        p[0] = 255 - p[0]; p[1] = 255 - p[1]; p[2] = 255 - p[2];
    }
}

extern "C" void ts_img_vignette(uint8_t* rgba, uint32_t w, uint32_t h, float strength) {
    if (!rgba || w == 0 || h == 0) return;
    const float s = tsedit::dsp::clamp01(strength);
    const float fw = static_cast<float>(w), fh = static_cast<float>(h);
    for (uint32_t y = 0; y < h; ++y) {
        const float ny = (y + 0.5f) / fh * 2.0f - 1.0f;
        for (uint32_t x = 0; x < w; ++x) {
            const float nx = (x + 0.5f) / fw * 2.0f - 1.0f;
            const float r2 = std::clamp((nx * nx + ny * ny) * 0.5f, 0.0f, 1.5f);
            const float factor = std::clamp(1.0f - s * std::max(r2 - 0.18f, 0.0f) * 0.95f, 0.12f, 1.0f);
            uint8_t* p = rgba + (static_cast<size_t>(y) * w + x) * 4;
            p[0] = static_cast<uint8_t>(std::clamp(std::round(p[0] * factor), 0.0f, 255.0f));
            p[1] = static_cast<uint8_t>(std::clamp(std::round(p[1] * factor), 0.0f, 255.0f));
            p[2] = static_cast<uint8_t>(std::clamp(std::round(p[2] * factor), 0.0f, 255.0f));
        }
    }
}

extern "C" void ts_img_auto_levels(uint8_t* rgba, uint32_t pixel_count) {
    if (!rgba || pixel_count < 4) return;
    uint32_t hist[3][256] = {};
    uint32_t count = 0;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        const uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        if (p[3] > 8) {
            ++hist[0][p[0]]; ++hist[1][p[1]]; ++hist[2][p[2]];
            ++count;
        }
    }
    if (count < 4) return;
    const uint32_t lo_cut = static_cast<uint32_t>(count * 0.005f);
    const uint32_t hi_cut = static_cast<uint32_t>(count * 0.995f);
    uint8_t min_c[3] = {0, 0, 0}, max_c[3] = {255, 255, 255};
    for (int ch = 0; ch < 3; ++ch) {
        uint32_t acc = 0;
        for (int v = 0; v < 256; ++v) {
            acc += hist[ch][v];
            if (acc >= lo_cut) { min_c[ch] = static_cast<uint8_t>(v); break; }
        }
        acc = 0;
        for (int v = 0; v < 256; ++v) {
            acc += hist[ch][v];
            if (acc >= hi_cut) { max_c[ch] = static_cast<uint8_t>(v); break; }
        }
    }
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        for (int ch = 0; ch < 3; ++ch) {
            const float lo = min_c[ch], span = std::max(max_c[ch] - lo, 1.0f);
            p[ch] = static_cast<uint8_t>(std::clamp(std::round(((p[ch] - lo) / span) * 255.0f), 0.0f, 255.0f));
        }
    }
}

extern "C" void ts_img_shadows_highlights_vibrance(
    uint8_t* rgba, uint32_t pixel_count, float shadows, float highlights, float vibrance
) {
    if (!rgba || pixel_count == 0) return;
    const float sh = std::clamp(shadows / 100.0f, -1.0f, 1.0f);
    const float hi = std::clamp(highlights / 100.0f, -1.0f, 1.0f);
    const float vib = std::clamp(vibrance / 100.0f, -1.0f, 1.0f);
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        float r = p[0] / 255.0f, g = p[1] / 255.0f, b = p[2] / 255.0f;
        const float lum = 0.299f * r + 0.587f * g + 0.114f * b;
        const float dl = sh * 0.38f * (1.0f - lum) * (1.0f - lum) - hi * 0.38f * lum * lum;
        r = tsedit::dsp::clamp01(r + dl);
        g = tsedit::dsp::clamp01(g + dl);
        b = tsedit::dsp::clamp01(b + dl);
        if (std::fabs(vib) > 0.001f) {
            const float cur_sat = std::max({r, g, b}) - std::min({r, g, b});
            const float boost = vib * (1.0f - cur_sat);
            const float avg = (r + g + b) / 3.0f;
            r = tsedit::dsp::clamp01(r + (r - avg) * boost);
            g = tsedit::dsp::clamp01(g + (g - avg) * boost);
            b = tsedit::dsp::clamp01(b + (b - avg) * boost);
        }
        p[0] = tsedit::dsp::f2u8(r); p[1] = tsedit::dsp::f2u8(g); p[2] = tsedit::dsp::f2u8(b);
    }
}

extern "C" void ts_img_color_to_alpha(uint8_t* rgba, uint32_t pixel_count, uint8_t tr, uint8_t tg, uint8_t tb, uint8_t tolerance) {
    if (!rgba) return;
    const float max_d = std::max<uint8_t>(tolerance, 1) * 1.732f;
    for (uint32_t i = 0; i < pixel_count; ++i) {
        uint8_t* p = rgba + static_cast<size_t>(i) * 4;
        const float dr = static_cast<float>(p[0]) - tr;
        const float dg = static_cast<float>(p[1]) - tg;
        const float db = static_cast<float>(p[2]) - tb;
        const float keep = tsedit::dsp::clamp01(std::sqrt(dr * dr + dg * dg + db * db) / max_d);
        p[3] = static_cast<uint8_t>(std::clamp(std::round(p[3] * keep), 0.0f, 255.0f));
    }
}

extern "C" void ts_img_flip_horizontal(uint8_t* rgba, uint32_t w, uint32_t h) {
    if (!rgba || w == 0 || h == 0) return;
    for (uint32_t y = 0; y < h; ++y) {
        for (uint32_t x = 0; x < w / 2; ++x) {
            const size_t a = (static_cast<size_t>(y) * w + x) * 4;
            const size_t b = (static_cast<size_t>(y) * w + (w - 1 - x)) * 4;
            for (int k = 0; k < 4; ++k) std::swap(rgba[a + k], rgba[b + k]);
        }
    }
}

extern "C" void ts_img_flip_vertical(uint8_t* rgba, uint32_t w, uint32_t h) {
    if (!rgba || w == 0 || h == 0) return;
    const size_t row_bytes = static_cast<size_t>(w) * 4;
    for (uint32_t y = 0; y < h / 2; ++y) {
        const size_t r1 = static_cast<size_t>(y) * row_bytes;
        const size_t r2 = static_cast<size_t>(h - 1 - y) * row_bytes;
        for (size_t i = 0; i < row_bytes; ++i) std::swap(rgba[r1 + i], rgba[r2 + i]);
    }
}

extern "C" void ts_img_rotate_90_cw(const uint8_t* src_rgba, uint32_t w, uint32_t h, uint8_t* dst_rgba) {
    if (!src_rgba || !dst_rgba || w == 0 || h == 0) return;
    const uint32_t new_w = h;
    for (uint32_t y = 0; y < h; ++y) {
        for (uint32_t x = 0; x < w; ++x) {
            const size_t si = (static_cast<size_t>(y) * w + x) * 4;
            const uint32_t nx = h - 1 - y;
            const uint32_t ny = x;
            const size_t di = (static_cast<size_t>(ny) * new_w + nx) * 4;
            std::memcpy(dst_rgba + di, src_rgba + si, 4);
        }
    }
}
