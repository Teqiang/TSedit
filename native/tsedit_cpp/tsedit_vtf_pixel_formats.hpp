#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Decodes uncompressed VTF pixel formats (`ImageFormat` i32 IDs) into RGBA8888.
/// Returns 1 if decoded by C++, 0 if `fmt_id` is compressed or unsupported here.
uint8_t ts_vtf_decode_uncompressed(
    int32_t fmt_id,
    uint32_t pixel_count,
    const uint8_t* src,
    uint32_t src_len,
    uint8_t* out_rgba
);

/// Encodes RGBA8888 into uncompressed VTF pixel formats (`ImageFormat` i32 IDs).
/// Writes byte length into `*out_written` and returns 1 if handled, 0 otherwise.
uint8_t ts_vtf_encode_uncompressed(
    int32_t fmt_id,
    uint32_t pixel_count,
    const uint8_t* src_rgba,
    uint8_t* dst,
    uint32_t* out_written
);

/// Multi-kernel Source VTF normal-map generator matching VTFEdit (`kernel_id`: 0=4x, 1=3x3, 2=5x5, 3=7x7, 4=9x9;
/// `height_id`: 0=Avg, 1=Biased, 2=Alpha, 3=R, 4=G, 5=B, 6=Max, 7=Colorspace;
/// `alpha_id`: 0=NoChange, 1=Height, 2=Black, 3=White).
void ts_vtf_generate_normal_map(
    const uint8_t* src_rgba,
    uint32_t w,
    uint32_t h,
    uint32_t kernel_id,
    uint32_t height_id,
    uint32_t alpha_id,
    float scale,
    float* scratch_heights,
    uint8_t* dst_rgba
);

#ifdef __cplusplus
}
#endif
