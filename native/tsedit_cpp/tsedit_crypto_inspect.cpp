#include "tsedit_crypto_inspect.hpp"

#include <algorithm>
#include <cstring>

namespace tsedit::crypto {

static uint32_t g_sboxes[4][1024];
static bool g_sboxes_ready = false;

static uint32_t gf_mult(uint32_t a, uint32_t b, uint32_t m) {
    uint32_t res = 0;
    while (b > 0) {
        if (b & 1u) res ^= a;
        a <<= 1;
        b >>= 1;
        if (a >= 256u) a ^= m;
    }
    return res;
}

static uint32_t gf_exp7(uint32_t b, uint32_t m) {
    if (b == 0) return 0;
    uint32_t x = gf_mult(b, b, m);
    x = gf_mult(b, x, m);
    x = gf_mult(x, x, m);
    return gf_mult(b, x, m);
}

static uint32_t perm32(uint32_t x) {
    static constexpr uint32_t kPBox[32] = {
        0x00000001u, 0x00000080u, 0x00000400u, 0x00002000u, 0x00080000u, 0x00200000u, 0x01000000u, 0x40000000u,
        0x00000008u, 0x00000020u, 0x00000100u, 0x00004000u, 0x00010000u, 0x00800000u, 0x04000000u, 0x20000000u,
        0x00000004u, 0x00000010u, 0x00000200u, 0x00008000u, 0x00020000u, 0x00400000u, 0x08000000u, 0x10000000u,
        0x00000002u, 0x00000040u, 0x00000800u, 0x00001000u, 0x00040000u, 0x00100000u, 0x02000000u, 0x80000000u,
    };
    uint32_t res = 0;
    uint32_t i = 0;
    while (x != 0) {
        if (x & 1u) res |= kPBox[i];
        ++i;
        x >>= 1;
    }
    return res;
}

static void init_ice_sboxes() {
    if (g_sboxes_ready) return;
    static constexpr uint32_t kSMod[4][4] = {
        {333, 313, 505, 369},
        {379, 375, 319, 391},
        {361, 445, 451, 397},
        {397, 425, 395, 505},
    };
    static constexpr uint32_t kSXor[4][4] = {
        {0x83, 0x85, 0x9b, 0xcd},
        {0xcc, 0xa7, 0xad, 0x41},
        {0x4b, 0x2e, 0xd4, 0x33},
        {0xea, 0xcb, 0x2e, 0x04},
    };
    for (uint32_t i = 0; i < 1024u; ++i) {
        const uint32_t col = (i >> 1) & 0xFFu;
        const uint32_t row = (i & 0x1u) | ((i & 0x200u) >> 8);
        g_sboxes[0][i] = perm32(gf_exp7(col ^ kSXor[0][row], kSMod[0][row]) << 24);
        g_sboxes[1][i] = perm32(gf_exp7(col ^ kSXor[1][row], kSMod[1][row]) << 16);
        g_sboxes[2][i] = perm32(gf_exp7(col ^ kSXor[2][row], kSMod[2][row]) << 8);
        g_sboxes[3][i] = perm32(gf_exp7(col ^ kSXor[3][row], kSMod[3][row]));
    }
    g_sboxes_ready = true;
}

struct IceKeyState {
    uint32_t size;
    uint32_t rounds;
    uint32_t key_schedule[32][3];
};

static void ice_sched_build(IceKeyState& ik, const uint16_t kb_in[4], uint32_t n, const uint32_t keyrot[8]) {
    uint16_t kb[4] = { kb_in[0], kb_in[1], kb_in[2], kb_in[3] };
    for (uint32_t i = 0; i < 8; ++i) {
        const uint32_t kr = keyrot[i];
        uint32_t* isk = ik.key_schedule[n + i];
        isk[0] = isk[1] = isk[2] = 0;
        for (uint32_t j = 0; j < 15; ++j) {
            uint32_t* curr_sk = &isk[j % 3];
            for (int k = 0; k < 4; ++k) {
                uint16_t* curr_kb = &kb[(kr + j) & 3u];
                const uint16_t bit = *curr_kb & 1u;
                *curr_sk = (*curr_sk << 1) | bit;
                *curr_kb = static_cast<uint16_t>((*curr_kb >> 1) | ((bit ^ 1u) << 15));
            }
        }
    }
}

static inline uint32_t ice_f(uint32_t p, const uint32_t sk[3]) {
    const uint32_t tl = ((p >> 16) & 0x3FFu) | (((p >> 14) | (p << 18)) & 0xFFC00u);
    const uint32_t tr = (p & 0x3FFu) | ((p << 2) & 0xFFC00u);
    uint32_t al = sk[2] & (tl ^ tr);
    uint32_t ar = al ^ tr;
    al ^= tl;
    al ^= sk[0];
    ar ^= sk[1];
    return g_sboxes[0][al >> 10] | g_sboxes[1][al & 0x3FFu] | g_sboxes[2][ar >> 10] | g_sboxes[3][ar & 0x3FFu];
}

static inline uint32_t load_be32(const uint8_t* p) {
    return (static_cast<uint32_t>(p[0]) << 24) | (static_cast<uint32_t>(p[1]) << 16)
         | (static_cast<uint32_t>(p[2]) << 8)  |  static_cast<uint32_t>(p[3]);
}
static inline void store_be32(uint8_t* p, uint32_t v) {
    p[0] = static_cast<uint8_t>(v >> 24); p[1] = static_cast<uint8_t>(v >> 16);
    p[2] = static_cast<uint8_t>(v >> 8);  p[3] = static_cast<uint8_t>(v);
}

static inline uint32_t rotl32(uint32_t x, uint32_t n) {
    return (x << n) | (x >> (32u - n));
}

}  // namespace tsedit::crypto

extern "C" void ts_ice_crypt_bytes(
    const uint8_t* key, uint32_t key_len, uint32_t level,
    const uint8_t* src, uint8_t* dst, uint32_t len, uint8_t encrypt
) {
    if (!src || !dst || len == 0) return;
    tsedit::crypto::init_ice_sboxes();

    tsedit::crypto::IceKeyState ik{};
    if (level < 1) {
        ik.size = 1;
        ik.rounds = 8;
    } else {
        ik.size = std::min<uint32_t>(level, 2u);
        ik.rounds = ik.size * 16;
    }

    auto key_byte = [&](uint32_t idx) -> uint16_t {
        return (key && idx < key_len) ? key[idx] : 0;
    };

    if (ik.rounds == 8) {
        uint16_t kb[4] = {};
        for (uint32_t i = 0; i < 4; ++i) kb[3 - i] = static_cast<uint16_t>((key_byte(i * 2) << 8) | key_byte(i * 2 + 1));
        static constexpr uint32_t kRot0[8] = {0, 1, 2, 3, 0, 0, 0, 0};
        uint16_t tmp[4] = { kb[0], kb[1], kb[2], kb[3] };
        for (uint32_t i = 0; i < 4; ++i) {
            const uint32_t kr = kRot0[i];
            uint32_t* isk = ik.key_schedule[i];
            for (uint32_t j = 0; j < 15; ++j) {
                uint32_t* curr_sk = &isk[j % 3];
                for (int k = 0; k < 4; ++k) {
                    uint16_t* curr_kb = &tmp[(kr + j) & 3u];
                    const uint16_t bit = *curr_kb & 1u;
                    *curr_sk = (*curr_sk << 1) | bit;
                    *curr_kb = static_cast<uint16_t>((*curr_kb >> 1) | ((bit ^ 1u) << 15));
                }
            }
        }
    } else {
        static constexpr uint32_t kRotA[8] = {0, 1, 2, 3, 2, 1, 3, 0};
        static constexpr uint32_t kRotB[8] = {1, 3, 2, 0, 3, 1, 0, 2};
        for (uint32_t i = 0; i < ik.size; ++i) {
            uint16_t kb[4] = {};
            for (uint32_t j = 0; j < 4; ++j) {
                kb[3 - j] = static_cast<uint16_t>((key_byte(i * 8 + j * 2) << 8) | key_byte(i * 8 + j * 2 + 1));
            }
            tsedit::crypto::ice_sched_build(ik, kb, i * 8, kRotA);
            tsedit::crypto::ice_sched_build(ik, kb, ik.rounds - 8 - i * 8, kRotB);
        }
    }

    uint32_t off = 0;
    while (off + 8 <= len) {
        uint32_t l = tsedit::crypto::load_be32(src + off);
        uint32_t r = tsedit::crypto::load_be32(src + off + 4);
        if (encrypt) {
            for (uint32_t i = 0; i < ik.rounds; i += 2) {
                l ^= tsedit::crypto::ice_f(r, ik.key_schedule[i]);
                r ^= tsedit::crypto::ice_f(l, ik.key_schedule[i + 1]);
            }
        } else {
            for (int32_t i = static_cast<int32_t>(ik.rounds) - 2; i >= 0; i -= 2) {
                l ^= tsedit::crypto::ice_f(r, ik.key_schedule[i + 1]);
                r ^= tsedit::crypto::ice_f(l, ik.key_schedule[i]);
            }
        }
        tsedit::crypto::store_be32(dst + off, r);
        tsedit::crypto::store_be32(dst + off + 4, l);
        off += 8;
    }
    if (off < len) {
        std::memcpy(dst + off, src + off, len - off);
    }
}

extern "C" void ts_md5_digest(const uint8_t* data, uint32_t len, uint8_t out_digest[16]) {
    if (!out_digest) return;
    static constexpr uint32_t kShifts[64] = {
        7,12,17,22, 7,12,17,22, 7,12,17,22, 7,12,17,22,
        5, 9,14,20, 5, 9,14,20, 5, 9,14,20, 5, 9,14,20,
        4,11,16,23, 4,11,16,23, 4,11,16,23, 4,11,16,23,
        6,10,15,21, 6,10,15,21, 6,10,15,21, 6,10,15,21
    };
    static constexpr uint32_t kK[64] = {
        0xd76aa478u,0xe8c7b756u,0x242070dbu,0xc1bdceeeu,0xf57c0fafu,0x4787c62au,0xa8304613u,0xfd469501u,
        0x698098d8u,0x8b44f7afu,0xffff5bb1u,0x895cd7beu,0x6b901122u,0xfd987193u,0xa679438eu,0x49b40821u,
        0xf61e2562u,0xc040b340u,0x265e5a51u,0xe9b6c7aau,0xd62f105du,0x02441453u,0xd8a1e681u,0xe7d3fbc8u,
        0x21e1cde6u,0xc33707d6u,0xf4d50d87u,0x455a14edu,0xa9e3e905u,0xfcefa3f8u,0x676f02d9u,0x8d2a4c8au,
        0xfffa3942u,0x8771f681u,0x6d9d6122u,0xfde5380cu,0xa4beea44u,0x4bdecfa9u,0xf6bb4b60u,0xbebfbc70u,
        0x289b7ec6u,0xeaa127fau,0xd4ef3085u,0x04881d05u,0xd9d4d039u,0xe6db99e5u,0x1fa27cf8u,0xc4ac5665u,
        0xf4292244u,0x432aff97u,0xab9423a7u,0xfc93a039u,0x655b59c3u,0x8f0ccc92u,0xffeff47du,0x85845dd1u,
        0x6fa87e4fu,0xfe2ce6e0u,0xa3014314u,0x4e0811a1u,0xf7537e82u,0xbd3af235u,0x2ad7d2bbu,0xeb86d391u
    };
    uint32_t a0 = 0x67452301u, b0 = 0xefcdab89u, c0 = 0x98badcfeu, d0 = 0x10325476u;
    const uint64_t bit_len = static_cast<uint64_t>(len) * 8ULL;
    const uint32_t num_blocks = (len + 8u) / 64u + 1u;

    for (uint32_t blk = 0; blk < num_blocks; ++blk) {
        uint8_t block[64] = {};
        const uint32_t base = blk * 64u;
        for (uint32_t i = 0; i < 64u; ++i) {
            const uint32_t pos = base + i;
            if (data && pos < len) block[i] = data[pos];
            else if (pos == len) block[i] = 0x80u;
        }
        if (blk == num_blocks - 1u) {
            for (int k = 0; k < 8; ++k) block[56 + k] = static_cast<uint8_t>((bit_len >> (k * 8)) & 0xFFu);
        }
        uint32_t M[16];
        for (int i = 0; i < 16; ++i) {
            M[i] = static_cast<uint32_t>(block[i * 4])
                 | (static_cast<uint32_t>(block[i * 4 + 1]) << 8)
                 | (static_cast<uint32_t>(block[i * 4 + 2]) << 16)
                 | (static_cast<uint32_t>(block[i * 4 + 3]) << 24);
        }
        uint32_t A = a0, B = b0, C = c0, D = d0;
        for (uint32_t i = 0; i < 64u; ++i) {
            uint32_t F, g;
            if (i < 16u) { F = (B & C) | ((~B) & D); g = i; }
            else if (i < 32u) { F = (D & B) | ((~D) & C); g = (5u * i + 1u) & 15u; }
            else if (i < 48u) { F = B ^ C ^ D; g = (3u * i + 5u) & 15u; }
            else { F = C ^ (B | (~D)); g = (7u * i) & 15u; }
            F += A + kK[i] + M[g];
            A = D; D = C; C = B;
            B += tsedit::crypto::rotl32(F, kShifts[i]);
        }
        a0 += A; b0 += B; c0 += C; d0 += D;
    }
    const uint32_t words[4] = {a0, b0, c0, d0};
    for (int i = 0; i < 4; ++i) {
        out_digest[i * 4] = static_cast<uint8_t>(words[i]);
        out_digest[i * 4 + 1] = static_cast<uint8_t>(words[i] >> 8);
        out_digest[i * 4 + 2] = static_cast<uint8_t>(words[i] >> 16);
        out_digest[i * 4 + 3] = static_cast<uint8_t>(words[i] >> 24);
    }
}

extern "C" void ts_phoneme_to_viseme_10(const uint8_t* phoneme, uint32_t len, float out_10[10]) {
    if (!out_10) return;
    std::memset(out_10, 0, sizeof(float) * 10);
    if (!phoneme || len == 0) return;
    char buf[8] = {};
    const uint32_t n = std::min<uint32_t>(len, 7u);
    for (uint32_t i = 0; i < n; ++i) {
        char c = static_cast<char>(phoneme[i]);
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c - 'A' + 'a');
        if (c >= 'a' && c <= 'z') buf[i] = c;
    }
    auto eq = [&](const char* s) { return std::strcmp(buf, s) == 0; };
    // [0:jaw, 1:smile, 2:pucker, 3:funnel, 4:bite, 5:press, 6:part, 7:stretch, 8:upper_raise, 9:lower_lip]
    if (eq("aa") || eq("ae") || eq("ah") || eq("ao") || eq("ax") || eq("ay")) {
        out_10[0] = 0.72f; out_10[6] = 0.65f; out_10[9] = 0.35f;
    } else if (eq("eh") || eq("ey")) {
        out_10[0] = 0.42f; out_10[6] = 0.50f; out_10[7] = 0.55f;
    } else if (eq("ih") || eq("iy") || eq("y")) {
        out_10[0] = 0.25f; out_10[1] = 0.35f; out_10[6] = 0.45f; out_10[7] = 0.72f;
    } else if (eq("ow") || eq("oy") || eq("aw")) {
        out_10[0] = 0.52f; out_10[2] = 0.42f; out_10[3] = 0.76f;
    } else if (eq("uh") || eq("uw") || eq("w") || eq("er")) {
        out_10[0] = 0.22f; out_10[2] = 0.88f; out_10[3] = 0.58f;
    } else if (eq("b") || eq("m") || eq("p")) {
        out_10[5] = 0.90f;
    } else if (eq("f") || eq("v")) {
        out_10[0] = 0.14f; out_10[4] = 0.85f; out_10[8] = 0.30f;
    } else if (eq("s") || eq("z") || eq("sh") || eq("zh") || eq("ch") || eq("jh") || eq("th") || eq("dh")) {
        out_10[0] = 0.18f; out_10[6] = 0.36f; out_10[7] = 0.46f; out_10[3] = 0.22f;
    } else {
        out_10[0] = 0.32f; out_10[6] = 0.40f;
    }
}

extern "C" uint32_t ts_compile_speech_visemes(
    const uint8_t* utf8_text, uint32_t text_len, float* out_frames_11, uint32_t max_frames
) {
    if (!out_frames_11 || max_frames < 2) return 0;
    uint32_t cnt = 0;
    auto push_frame = [&](float t, float jaw, float smile, float pucker, float funnel, float bite, float press, float part, float stretch, float ur, float ll) {
        if (cnt >= max_frames) return;
        float* f = out_frames_11 + static_cast<size_t>(cnt) * 11u;
        f[0] = t; f[1] = jaw; f[2] = smile; f[3] = pucker; f[4] = funnel; f[5] = bite;
        f[6] = press; f[7] = part; f[8] = stretch; f[9] = ur; f[10] = ll;
        ++cnt;
    };
    push_frame(0.0f, 0,0,0,0,0,0,0,0,0,0);
    if (!utf8_text || text_len == 0) return cnt;

    float t = 0.0f;
    uint32_t idx = 0;
    while (idx < text_len && cnt + 1 < max_frames) {
        const uint8_t raw = utf8_text[idx];
        // Handle multi-byte UTF-8 accented Latin vowels commonly appearing in Spanish/Portuguese
        if (raw == 0xC3u && idx + 1 < text_len) {
            const uint8_t b2 = utf8_text[idx + 1];
            idx += 2;
            if (b2 == 0xA1u || b2 == 0x81u || b2 == 0xA0u || b2 == 0x80u || b2 == 0xA4u || b2 == 0x84u) {
                t += 0.115f; push_frame(t, 0.78f, 0,0,0,0,0, 0.68f, 0,0, 0.42f);
            } else if (b2 == 0xA9u || b2 == 0x89u || b2 == 0xA8u || b2 == 0x88u || b2 == 0xABu) {
                t += 0.105f; push_frame(t, 0.44f, 0,0,0,0,0, 0.52f, 0.58f, 0,0);
            } else if (b2 == 0xADu || b2 == 0x8Du || b2 == 0xACu || b2 == 0xAFu) {
                t += 0.10f;  push_frame(t, 0.26f, 0.34f, 0,0,0,0, 0.45f, 0.76f, 0,0);
            } else if (b2 == 0xB3u || b2 == 0x93u || b2 == 0xB2u || b2 == 0xB6u) {
                t += 0.115f; push_frame(t, 0.56f, 0, 0.46f, 0.78f, 0,0,0,0,0,0);
            } else if (b2 == 0xBAu || b2 == 0x9Au || b2 == 0xB9u || b2 == 0xBCu) {
                t += 0.11f;  push_frame(t, 0.22f, 0, 0.92f, 0.62f, 0,0,0,0,0,0);
            } else {
                t += 0.08f;  push_frame(t, 0.35f, 0,0,0,0,0, 0.42f, 0,0,0);
            }
            continue;
        }
        char c = static_cast<char>(raw);
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c - 'A' + 'a');
        char nxt = (idx + 1 < text_len) ? static_cast<char>(utf8_text[idx + 1]) : '\0';
        if (nxt >= 'A' && nxt <= 'Z') nxt = static_cast<char>(nxt - 'A' + 'a');

        if ((c == 'c' || c == 's') && nxt == 'h') {
            t += 0.095f; push_frame(t, 0.22f, 0,0, 0.45f, 0,0, 0.35f, 0,0,0); idx += 2;
        } else if (c == 'q' && nxt == 'u') {
            t += 0.09f;  push_frame(t, 0.24f, 0, 0.65f, 0.40f, 0,0,0,0,0,0); idx += 2;
        } else if (c == 'a') {
            t += 0.115f; push_frame(t, 0.78f, 0,0,0,0,0, 0.68f, 0,0, 0.42f); idx += 1;
        } else if (c == 'e') {
            t += 0.105f; push_frame(t, 0.44f, 0,0,0,0,0, 0.52f, 0.58f, 0,0); idx += 1;
        } else if (c == 'i' || c == 'y') {
            t += 0.10f;  push_frame(t, 0.26f, 0.34f, 0,0,0,0, 0.45f, 0.76f, 0,0); idx += 1;
        } else if (c == 'o') {
            t += 0.115f; push_frame(t, 0.56f, 0, 0.46f, 0.78f, 0,0,0,0,0,0); idx += 1;
        } else if (c == 'u' || c == 'w') {
            t += 0.11f;  push_frame(t, 0.22f, 0, 0.92f, 0.62f, 0,0,0,0,0,0); idx += 1;
        } else if (c == 'b' || c == 'm' || c == 'p') {
            t += 0.085f; push_frame(t, 0,0,0,0,0, 0.92f, 0,0,0,0); idx += 1;
        } else if (c == 'f' || c == 'v') {
            t += 0.09f;  push_frame(t, 0.14f, 0,0,0, 0.85f, 0,0,0, 0.32f, 0); idx += 1;
        } else if (c == 's' || c == 'z' || c == 'x') {
            t += 0.085f; push_frame(t, 0.16f, 0,0,0,0,0, 0.36f, 0.45f, 0,0); idx += 1;
        } else if (c == ' ' || c == ',' || c == ';' || c == ':' || c == '.' || c == '!' || c == '?') {
            t += 0.075f; push_frame(t, 0,0,0,0,0,0,0,0,0,0); idx += 1;
        } else if (c >= 'a' && c <= 'z') {
            t += 0.08f;  push_frame(t, 0.35f, 0,0,0,0,0, 0.42f, 0,0,0); idx += 1;
        } else {
            t += 0.05f;  push_frame(t, 0,0,0,0,0,0,0,0,0,0); idx += 1;
        }
    }
    push_frame(t + 0.10f, 0,0,0,0,0,0,0,0,0,0);
    return cnt;
}
