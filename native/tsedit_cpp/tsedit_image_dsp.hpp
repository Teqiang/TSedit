#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Blend mode IDs matching vtf_image_editor::BlendMode
typedef enum TsBlendMode {
    TS_BLEND_NORMAL = 0,
    TS_BLEND_MULTIPLY = 1,
    TS_BLEND_SCREEN = 2,
    TS_BLEND_OVERLAY = 3,
    TS_BLEND_SOFT_LIGHT = 4,
    TS_BLEND_HARD_LIGHT = 5,
    TS_BLEND_DARKEN = 6,
    TS_BLEND_LIGHTEN = 7,
    TS_BLEND_DIFFERENCE = 8,
    TS_BLEND_ADD = 9,
} TsBlendMode;

void ts_img_paint_brush_segment(
    uint8_t* rgba,
    uint32_t w,
    uint32_t h,
    float x0,
    float y0,
    float x1,
    float y1,
    float radius,
    float hardness,
    float opacity,
    uint8_t r,
    uint8_t g,
    uint8_t b,
    uint8_t erase
);

/// Caller provides `visited_buf` (`pixel_count` bytes) and `stack_xy_buf` (`pixel_count * 2` int32 entries).
void ts_img_flood_fill(
    uint8_t* rgba,
    uint32_t w,
    uint32_t h,
    int32_t start_x,
    int32_t start_y,
    uint8_t fill_r,
    uint8_t fill_g,
    uint8_t fill_b,
    uint8_t fill_a,
    uint8_t tolerance,
    uint8_t* visited_buf,
    int32_t* stack_xy_buf
);

void ts_img_composite_layer_over(
    uint8_t* dst_rgba,
    const uint8_t* src_rgba,
    uint32_t pixel_count,
    uint32_t blend_mode,
    float opacity
);

void ts_img_brightness_contrast_hsl(
    uint8_t* rgba,
    uint32_t pixel_count,
    float brightness,
    float contrast,
    float hue_deg,
    float sat_pct
);

void ts_img_temperature_tint(uint8_t* rgba, uint32_t pixel_count, float temperature, float tint);
void ts_img_levels(uint8_t* rgba, uint32_t pixel_count, uint8_t in_black, float gamma, uint8_t in_white);
void ts_img_exposure(uint8_t* rgba, uint32_t pixel_count, float ev);
void ts_img_color_balance(uint8_t* rgba, uint32_t pixel_count, float r_mid, float g_mid, float b_mid, uint8_t preserve_luma);
void ts_img_posterize(uint8_t* rgba, uint32_t pixel_count, uint8_t levels);
void ts_img_threshold(uint8_t* rgba, uint32_t pixel_count, uint8_t threshold);

/// Caller provides `scratch_prem` (`4 * w * h` floats) and `scratch_tmp` (`4 * w * h` floats).
void ts_img_gaussian_blur(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    float sigma,
    float* scratch_prem,
    float* scratch_tmp,
    uint8_t* dst_rgba
);

void ts_img_sharpen(
    uint8_t* rgba,
    uint32_t w,
    uint32_t h,
    float amount,
    float* scratch_prem,
    float* scratch_tmp,
    uint8_t* scratch_blur_rgba
);

void ts_img_pixelate(const uint8_t* src_rgba, uint8_t* dst_rgba, uint32_t w, uint32_t h, uint32_t block_px);
void ts_img_grayscale(uint8_t* rgba, uint32_t pixel_count);
void ts_img_invert(uint8_t* rgba, uint32_t pixel_count);
void ts_img_vignette(uint8_t* rgba, uint32_t w, uint32_t h, float strength);
void ts_img_auto_levels(uint8_t* rgba, uint32_t pixel_count);
void ts_img_shadows_highlights_vibrance(uint8_t* rgba, uint32_t pixel_count, float shadows, float highlights, float vibrance);
void ts_img_color_to_alpha(uint8_t* rgba, uint32_t pixel_count, uint8_t tr, uint8_t tg, uint8_t tb, uint8_t tolerance);
void ts_img_flip_horizontal(uint8_t* rgba, uint32_t w, uint32_t h);
void ts_img_flip_vertical(uint8_t* rgba, uint32_t w, uint32_t h);
void ts_img_rotate_90_cw(const uint8_t* src_rgba, uint32_t w, uint32_t h, uint8_t* dst_rgba);

#ifdef __cplusplus
}
#endif
