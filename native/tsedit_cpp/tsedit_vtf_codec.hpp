#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Filter IDs matching vpkedit_core::vtf::MipmapFilter
typedef enum TsMipFilter {
    TS_MIP_POINT = 0,
    TS_MIP_BOX = 1,
    TS_MIP_TRIANGLE = 2,
    TS_MIP_QUADRATIC = 3,
    TS_MIP_CUBIC = 4,
    TS_MIP_CATMULL_ROM = 5,
    TS_MIP_MITCHELL = 6,
    TS_MIP_GAUSSIAN = 7,
    TS_MIP_KAISER = 8,
} TsMipFilter;

void ts_decode_dxt1(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba, uint8_t one_bit_alpha);
void ts_decode_dxt3(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba);
void ts_decode_dxt5(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba);
void ts_decode_ati1n(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba);
void ts_decode_ati2n(uint32_t w, uint32_t h, const uint8_t* src, uint32_t src_len, uint8_t* out_rgba);

void ts_encode_dxt1(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt, uint8_t one_bit_alpha);
void ts_encode_dxt3(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt);
void ts_encode_dxt5(uint32_t w, uint32_t h, const uint8_t* src_rgba, uint8_t* out_dxt);

/// Separable linear/sRGB RGBA8888 resizer.
/// `scratch_fsrc`: 4 * sw * sh floats; `scratch_temp`: 4 * dw * sh floats (only used when filter != POINT).
void ts_resize_rgba8888(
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
);

/// Generates a tangent-space normal map from an RGBA8888 height/diffuse map using BT.709 luminance Sobel gradients.
void ts_generate_normal_map_sobel(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    float scale,
    uint8_t wrap,
    uint8_t* dst_rgba
);

/// Applies L4D2 / Source EyeRefract sclera + AO + iris transition cleanup in place.
void ts_composite_eyerefract(
    uint8_t* rgba,
    uint32_t w,
    uint32_t h,
    const uint8_t* ao_rgba,
    uint32_t ao_w,
    uint32_t ao_h
);

/// Fast C++ Photoshop-style pixel adjustments in-place on RGBA8888 canvas.
void ts_photocraft_levels_exposure(
    uint8_t* rgba,
    uint32_t pixel_count,
    float black_pt,
    float white_pt,
    float gamma,
    float exposure_ev,
    float saturation
);

void ts_photocraft_separable_blur(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    float radius,
    uint8_t* scratch_rgba,
    uint8_t* dst_rgba
);

#ifdef __cplusplus
}
#endif
