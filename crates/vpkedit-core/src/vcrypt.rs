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
    level: u32,
    key: [u8; 16],
    key_len: usize,
}

impl IceKey {
    pub fn new(level: usize, key: &[u8]) -> Self {
        let mut buf = [0u8; 16];
        let take = key.len().min(16);
        buf[..take].copy_from_slice(&key[..take]);
        Self {
            level: level as u32,
            key: buf,
            key_len: take,
        }
    }

    pub fn encrypt_block(&self, p: &[u8; 8]) -> [u8; 8] {
        let out = crate::cpp_bridge::ice_crypt_bytes(&self.key[..self.key_len], self.level, p, true);
        out.try_into().unwrap_or(*p)
    }

    pub fn decrypt_block(&self, c: &[u8; 8]) -> [u8; 8] {
        let out = crate::cpp_bridge::ice_crypt_bytes(&self.key[..self.key_len], self.level, c, false);
        out.try_into().unwrap_or(*c)
    }
}

pub fn vice_encrypt(data: &[u8], key: &str) -> Vec<u8> {
    let mut k = key.as_bytes().to_vec();
    k.resize(8, 0);
    crate::cpp_bridge::ice_crypt_bytes(&k, 0, data, true)
}

pub fn vice_decrypt(data: &[u8], key: &str) -> Vec<u8> {
    let mut k = key.as_bytes().to_vec();
    k.resize(8, 0);
    crate::cpp_bridge::ice_crypt_bytes(&k, 0, data, false)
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
