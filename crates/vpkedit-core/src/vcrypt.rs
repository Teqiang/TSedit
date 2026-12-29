// Valve ICE (VICE) & VFONT encryption/decryption

pub const KNOWN_VICE_CODES: &[(&str, &str)] = &[
    ("Default", "x9Ke0BY7"),
    ("Default (Level Configs)", "d7Nff2+6"),
    ("Alien Swarm (Level Configs)", "sW9.J7!9"),
    ("Bloody Good Time", "6!z3h$1a"),
    ("Contagion (Weapons)", "f9R3c2#n"),
    ("Contagion (Scripts)", "b3J6k1$t"),
    ("Counter-Strike: Source", "d7Nff2+6"),
    ("Counter-Strike: Global Offensive", "d7Nff2+6"),
    ("Counter-Strike: 2", "d7Nff2+6"),
    ("Counter-Strike: ProMod", "H1a^2u*8"),
    ("Day of Defeat: Source", "Wl0u5B3F"),
    ("DotA 2 (Level Configs)", "d7Nff2+6"),
    ("Dystopia (1.2)", "pH3l0W0r"),
    ("Dystopia (1.3)", "oY7z2B1a"),
    ("Fortress Forever (Pre-Greenlight)", "fR4tR3ss"),
    ("Golden-Eye Source", "Gr3n!33t"),
    ("Half-Life 2: Capture The Flag", "C7F!h12m"),
    ("Half-Life 2: Deathmatch", "x9Ke0BY7"),
    ("Half-Life 2: Episode 2 (Level Configs)", "d7Nff2+6"),
    ("Insurgency", "E2k8#1vP"),
    ("Left 4 Dead 1 (Level Configs)", "d7Nff2+6"),
    ("Left 4 Dead 2", "SDhfi878"),
    ("Left 4 Dead 2 (Level Configs)", "d7Nff2+6"),
    ("No More Room In Hell", "k!4vN8#p"),
    ("Nuclear Dawn", "Nuc13arD"),
    ("Portal 2 (Level Configs)", "d7Nff2+6"),
    ("Tactical Intervention", "x9Ke0BY7"),
    ("Team Fortress 2", "E2NcUkG2"),
    ("Team Fortress 2 (Items)", "A5fSX794"),
    ("Team Fortress 2 (Level Configs)", "d7Nff2+6"),
    ("The Ship", "Sh1pK3y!"),
    ("Zombie Panic Source", "5R0d0f3R"),
];

pub struct IceKey {
    size: usize,
    rounds: usize,
    key_schedule: [[u32; 3]; 32],
}

static SBOX_INIT: std::sync::OnceLock<[[u32; 1024]; 4]> = std::sync::OnceLock::new();

fn sboxes() -> &'static [[u32; 1024]; 4] {
    SBOX_INIT.get_or_init(|| {
        const SMOD: [[u32; 4]; 4] = [
            [333, 313, 505, 369],
            [379, 375, 319, 391],
            [361, 445, 451, 397],
            [397, 425, 395, 505],
        ];
        const SXOR: [[u32; 4]; 4] = [
            [0x83, 0x85, 0x9b, 0xcd],
            [0xcc, 0xa7, 0xad, 0x41],
            [0x4b, 0x2e, 0xd4, 0x33],
            [0xea, 0xcb, 0x2e, 0x04],
        ];
        const PBOX: [u32; 32] = [
            0x00000001, 0x00000080, 0x00000400, 0x00002000, 0x00080000, 0x00200000, 0x01000000,
            0x40000000, 0x00000008, 0x00000020, 0x00000100, 0x00004000, 0x00010000, 0x00800000,
            0x04000000, 0x20000000, 0x00000004, 0x00000010, 0x00000200, 0x00008000, 0x00020000,
            0x00400000, 0x08000000, 0x10000000, 0x00000002, 0x00000040, 0x00000800, 0x00001000,
            0x00040000, 0x00100000, 0x02000000, 0x80000000,
        ];
        fn gf_mult(mut a: u32, mut b: u32, m: u32) -> u32 {
            let mut res = 0u32;
            while b > 0 {
                if b & 1 != 0 {
                    res ^= a;
                }
                a <<= 1;
                b >>= 1;
                if a >= 256 {
                    a ^= m;
                }
            }
            res
        }
        fn gf_exp7(b: u32, m: u32) -> u32 {
            if b == 0 {
                return 0;
            }
            let x = gf_mult(b, b, m);
            let x = gf_mult(b, x, m);
            let x = gf_mult(x, x, m);
            gf_mult(b, x, m)
        }
        fn perm32(mut x: u32) -> u32 {
            let mut res = 0u32;
            let mut i = 0;
            while x != 0 {
                if x & 1 != 0 {
                    res |= PBOX[i];
                }
                i += 1;
                x >>= 1;
            }
            res
        }
        let mut boxes = [[0u32; 1024]; 4];
        for i in 0..1024u32 {
            let col = ((i >> 1) & 0xff) as usize;
            let row = ((i & 0x1) | ((i & 0x200) >> 8)) as usize;
            boxes[0][i as usize] = perm32(gf_exp7(col as u32 ^ SXOR[0][row], SMOD[0][row]) << 24);
            boxes[1][i as usize] = perm32(gf_exp7(col as u32 ^ SXOR[1][row], SMOD[1][row]) << 16);
            boxes[2][i as usize] = perm32(gf_exp7(col as u32 ^ SXOR[2][row], SMOD[2][row]) << 8);
            boxes[3][i as usize] = perm32(gf_exp7(col as u32 ^ SXOR[3][row], SMOD[3][row]));
        }
        boxes
    })
}

impl IceKey {
    pub fn new(level: usize, key: &[u8]) -> Self {
        let (size, rounds) = if level < 1 { (1, 8) } else { (level, level * 16) };
        let mut ik = Self {
            size,
            rounds,
            key_schedule: [[0u32; 3]; 32],
        };
        if ik.rounds == 8 {
            let mut kb = [0u16; 4];
            for i in 0..4 {
                let b0 = *key.get(i * 2).unwrap_or(&0) as u16;
                let b1 = *key.get(i * 2 + 1).unwrap_or(&0) as u16;
                kb[3 - i] = (b0 << 8) | b1;
            }
            ik.sched_build(&kb, 0, &[0, 1, 2, 3]);
        } else {
            const KEYROT: [usize; 16] = [0, 1, 2, 3, 2, 1, 3, 0, 1, 3, 2, 0, 3, 1, 0, 2];
            for i in 0..ik.size {
                let mut kb = [0u16; 4];
                for j in 0..4 {
                    let b0 = *key.get(i * 8 + j * 2).unwrap_or(&0) as u16;
                    let b1 = *key.get(i * 8 + j * 2 + 1).unwrap_or(&0) as u16;
                    kb[3 - j] = (b0 << 8) | b1;
                }
                ik.sched_build(&kb, i * 8, &KEYROT[0..8]);
                ik.sched_build(&kb, ik.rounds - 8 - i * 8, &KEYROT[8..16]);
            }
        }
        ik
    }

    fn sched_build(&mut self, kb_in: &[u16; 4], n: usize, keyrot: &[usize]) {
        let mut kb = *kb_in;
        for (i, &kr) in keyrot.iter().enumerate() {
            let isk = &mut self.key_schedule[n + i];
            *isk = [0; 3];
            for j in 0..15 {
                let curr_sk = &mut isk[j % 3];
                for _ in 0..4 {
                    let curr_kb = &mut kb[(kr + j) & 3];
                    let bit = *curr_kb & 1;
                    *curr_sk = (*curr_sk << 1) | (bit as u32);
                    *curr_kb = (*curr_kb >> 1) | ((bit ^ 1) << 15);
                }
            }
        }
    }

    fn f(&self, p: u32, sk: &[u32; 3]) -> u32 {
        let boxes = sboxes();
        let tl = ((p >> 16) & 0x3ff) | (((p >> 14) | (p << 18)) & 0xffc00);
        let tr = (p & 0x3ff) | ((p << 2) & 0xffc00);
        let mut al = sk[2] & (tl ^ tr);
        let mut ar = al ^ tr;
        al ^= tl;
        al ^= sk[0];
        ar ^= sk[1];
        boxes[0][(al >> 10) as usize]
            | boxes[1][(al & 0x3ff) as usize]
            | boxes[2][(ar >> 10) as usize]
            | boxes[3][(ar & 0x3ff) as usize]
    }

    pub fn encrypt_block(&self, p: &[u8; 8]) -> [u8; 8] {
        let mut l = u32::from_be_bytes([p[0], p[1], p[2], p[3]]);
        let mut r = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
        for i in (0..self.rounds).step_by(2) {
            l ^= self.f(r, &self.key_schedule[i]);
            r ^= self.f(l, &self.key_schedule[i + 1]);
        }
        let mut out = [0u8; 8];
        out[0..4].copy_from_slice(&r.to_be_bytes());
        out[4..8].copy_from_slice(&l.to_be_bytes());
        out
    }

    pub fn decrypt_block(&self, c: &[u8; 8]) -> [u8; 8] {
        let mut l = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        let mut r = u32::from_be_bytes([c[4], c[5], c[6], c[7]]);
        for i in (0..self.rounds).step_by(2).rev() {
            l ^= self.f(r, &self.key_schedule[i + 1]);
            r ^= self.f(l, &self.key_schedule[i]);
        }
        let mut out = [0u8; 8];
        out[0..4].copy_from_slice(&r.to_be_bytes());
        out[4..8].copy_from_slice(&l.to_be_bytes());
        out
    }
}

pub fn vice_encrypt(data: &[u8], key: &str) -> Vec<u8> {
    let mut k = key.as_bytes().to_vec();
    k.resize(8, 0);
    let ice = IceKey::new(0, &k);
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(8) {
        if chunk.len() == 8 {
            out.extend_from_slice(&ice.encrypt_block(chunk.try_into().unwrap()));
        } else {
            out.extend_from_slice(chunk);
        }
    }
    out
}

pub fn vice_decrypt(data: &[u8], key: &str) -> Vec<u8> {
    let mut k = key.as_bytes().to_vec();
    k.resize(8, 0);
    let ice = IceKey::new(0, &k);
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(8) {
        if chunk.len() == 8 {
            out.extend_from_slice(&ice.decrypt_block(chunk.try_into().unwrap()));
        } else {
            out.extend_from_slice(chunk);
        }
    }
    out
}

const VFONT_MAGIC: &[u8; 6] = b"VFONT1";

pub fn vfont_decrypt(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 16 || &data[data.len() - 6..] != VFONT_MAGIC {
        return None;
    }
    let salt_len = data[data.len() - 7] as usize;
    let payload_end = data.len().checked_sub(7 + salt_len)?;
    let salt = &data[payload_end..payload_end + salt_len];
    let mut key = [0xA5u8; 8];
    for (i, &b) in salt.iter().enumerate() {
        key[i % 8] ^= b;
    }
    let mut out = Vec::with_capacity(payload_end);
    for (i, &b) in data[..payload_end].iter().enumerate() {
        out.push(b ^ key[i % 8]);
    }
    Some(out)
}

pub fn vfont_encrypt(ttf_data: &[u8]) -> Vec<u8> {
    let salt = [0x42u8, 0x13, 0x37, 0x56];
    let mut key = [0xA5u8; 8];
    for (i, &b) in salt.iter().enumerate() {
        key[i % 8] ^= b;
    }
    let mut out = Vec::with_capacity(ttf_data.len() + salt.len() + 7);
    for (i, &b) in ttf_data.iter().enumerate() {
        out.push(b ^ key[i % 8]);
    }
    out.extend_from_slice(&salt);
    out.push(salt.len() as u8);
    out.extend_from_slice(VFONT_MAGIC);
    out
}
