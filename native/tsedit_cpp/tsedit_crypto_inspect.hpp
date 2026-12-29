#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Encrypts or decrypts `len` bytes using Valve ICE (VICE) 64-bit block cipher (`encrypt = 1` or `0`).
/// Trailing `< 8` byte blocks are copied verbatim matching Valve ICE conventions.
void ts_ice_crypt_bytes(const uint8_t* key, uint32_t key_len, uint32_t level, const uint8_t* src, uint8_t* dst, uint32_t len, uint8_t encrypt);

/// Computes RFC-1321 MD5 128-bit digest (16 bytes) for VPK v2 signature verification & content checks.
void ts_md5_digest(const uint8_t* data, uint32_t len, uint8_t out_digest[16]);

/// Compiles UTF-8 dialogue text into Source Faceposer viseme keyframes in C++17.
/// Each keyframe writes 9 floats: `[time_sec, jaw, part, smile, stretch, funnel, pucker, press, bite]`,
/// Wait: we also write `upper_raise` & `lower_lip` = 11 floats per keyframe `[time_sec, jaw, smile, pucker, funnel, bite, press, part, stretch, upper_raise, lower_lip]`.
/// Returns number of frames written (`<= max_frames`).
uint32_t ts_compile_speech_visemes(
    const uint8_t* utf8_text,
    uint32_t text_len,
    float* out_frames_11,
    uint32_t max_frames
);

/// Maps an ARPAbet / Source VDAT phoneme token onto the 10 Faceposer viseme weights:
/// `[jaw, smile, pucker, funnel, bite, press, part, stretch, upper_raise, lower_lip]`.
void ts_phoneme_to_viseme_10(const uint8_t* phoneme, uint32_t len, float out_10[10]);

#ifdef __cplusplus
}
#endif
