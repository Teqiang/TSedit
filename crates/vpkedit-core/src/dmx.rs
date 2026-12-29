use crate::kv1::KV1;
use crate::{Result, VpkError};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

#[derive(Debug, Clone)]
pub struct DmxAttribute {
    pub name: String,
    pub value_type: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct DmxElement {
    pub type_name: String,
    pub name: String,
    pub uuid: String,
    pub attributes: Vec<DmxAttribute>,
}

#[derive(Debug, Clone)]
pub struct DmxDocument {
    pub encoding: String,
    pub encoding_version: u32,
    pub format_type: String,
    pub format_version: u32,
    pub elements: Vec<DmxElement>,
}

const MAX_DMX_STRINGS: usize = 2_000_000;
const MAX_DMX_ELEMENTS: usize = 500_000;
const MAX_DMX_ATTRS_PER_ELEM: usize = 65_536;
const MAX_DMX_ARRAY_ITEMS: usize = 500_000;
const MAX_DMX_BINARY_BYTES: usize = 64 * 1024 * 1024;

impl DmxDocument {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let nl = bytes
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| VpkError::InvalidFormat("Invalid DMX header".into()))?;
        let header = std::str::from_utf8(&bytes[..nl])
            .unwrap_or("")
            .trim();
        if !header.starts_with("<!-- dmx encoding ") {
            return Err(VpkError::InvalidFormat("Missing DMX encoding header".into()));
        }

        let parts: Vec<&str> = header.split_whitespace().collect();
        // <!-- dmx encoding <enc> <enc_ver> format <fmt> <fmt_ver> -->
        let encoding = parts.get(3).copied().unwrap_or("binary").to_string();
        let encoding_version = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
        let format_type = parts.get(6).copied().unwrap_or("dmx").to_string();
        let format_version = parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(1);

        let mut body = &bytes[nl + 1..];
        while let Some(&b) = body.first() {
            if b == b'\0' || b == b'\r' || b == b'\n' {
                body = &body[1..];
            } else {
                break;
            }
        }

        if encoding.eq_ignore_ascii_case("keyvalues2") {
            let text = String::from_utf8_lossy(body);
            let kv = KV1::parse(&text);
            let elements = kv
                .children
                .into_iter()
                .map(|c| {
                    let type_name = c.key.clone();
                    let name = c
                        .get("name")
                        .map(|n| n.value.clone())
                        .unwrap_or_else(|| c.key.clone());
                    let uuid = c
                        .get("id")
                        .map(|n| n.value.clone())
                        .unwrap_or_default();
                    let attributes = c
                        .children
                        .into_iter()
                        .map(|a| DmxAttribute {
                            name: a.key,
                            value_type: "kv".into(),
                            value: if a.value.is_empty() {
                                format!("({} items)", a.children.len())
                            } else {
                                a.value
                            },
                        })
                        .collect();
                    DmxElement {
                        type_name,
                        name,
                        uuid,
                        attributes,
                    }
                })
                .collect();
            return Ok(Self {
                encoding,
                encoding_version,
                format_type,
                format_version,
                elements,
            });
        }

        // Binary DMX / PCF (`encoding binary 1..=9`)
        // Note: binary 2..=9 prepend a single `\0` byte between `\n` and string dictionary count.
        // We keep exact stream alignment from `nl + 1` (advance past single leading NUL if present).
        let bin_start = if bytes.get(nl + 1) == Some(&0) {
            &bytes[nl + 2..]
        } else {
            &bytes[nl + 1..]
        };
        let mut cur = Cursor::new(bin_start);
        let enc_ver = encoding_version;

        // `binary 9` (Source 2) includes prefix elements before the string dictionary
        if enc_ver >= 9 {
            let prefix_cnt = cur.read_i32::<LittleEndian>().unwrap_or(0);
            if prefix_cnt < 0 || prefix_cnt as usize > 4096 {
                return Err(VpkError::InvalidFormat("Invalid DMX binary 9 prefix count".into()));
            }
            for _ in 0..prefix_cnt {
                let ac = cur.read_i32::<LittleEndian>().unwrap_or(0);
                if ac < 0 || ac as usize > MAX_DMX_ATTRS_PER_ELEM {
                    return Err(VpkError::InvalidFormat("Invalid DMX prefix attribute count".into()));
                }
                for _ in 0..ac {
                    let _ = read_cstr(&mut cur)?;
                    let t = cur.read_u8()?;
                    let _ = read_dmx_value(&mut cur, t, &[], enc_ver, false)?;
                }
            }
        }

        // String dictionary layout by encoding version (matching SourceIO binary codec):
        // - binary 1: no string dictionary
        // - binary 2..=3: u16 dictionary string count
        // - binary >= 4: i32 dictionary string count
        let str_count: usize = if enc_ver <= 1 {
            0
        } else if enc_ver <= 3 {
            cur.read_u16::<LittleEndian>().unwrap_or(0) as usize
        } else {
            let raw = cur.read_i32::<LittleEndian>().unwrap_or(0);
            if raw < 0 || raw as usize > MAX_DMX_STRINGS || raw as usize > remaining(&cur) {
                return Err(VpkError::InvalidFormat(format!(
                    "Invalid DMX string table count ({raw})"
                )));
            }
            raw as usize
        };

        let mut strings = Vec::with_capacity(str_count.min(4096));
        for _ in 0..str_count {
            strings.push(read_cstr(&mut cur)?);
        }

        let elem_count_i32 = cur.read_i32::<LittleEndian>().unwrap_or(0);
        if elem_count_i32 < 0
            || elem_count_i32 as usize > MAX_DMX_ELEMENTS
            || (elem_count_i32 as usize).saturating_mul(18) > remaining(&cur)
        {
            return Err(VpkError::InvalidFormat(format!(
                "Invalid DMX element count ({elem_count_i32})"
            )));
        }
        let elem_count = elem_count_i32 as usize;

        let mut elements = Vec::with_capacity(elem_count.min(4096));
        for _ in 0..elem_count {
            let type_name = read_dict_or_cstr(&mut cur, &strings, enc_ver, false)?;
            // `enc_ver < 4` stores element name inline as cstr; `enc_ver >= 4` uses string dict index
            let name = read_dict_or_cstr(&mut cur, &strings, enc_ver, enc_ver < 4)?;
            let mut uuid_bytes = [0u8; 16];
            if std::io::Read::read_exact(&mut cur, &mut uuid_bytes).is_err() {
                break;
            }
            let uuid = format!(
                "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                uuid_bytes[0], uuid_bytes[1], uuid_bytes[2], uuid_bytes[3],
                uuid_bytes[4], uuid_bytes[5], uuid_bytes[6], uuid_bytes[7],
                uuid_bytes[8], uuid_bytes[9], uuid_bytes[10], uuid_bytes[11],
                uuid_bytes[12], uuid_bytes[13], uuid_bytes[14], uuid_bytes[15]
            );
            elements.push(DmxElement {
                type_name,
                name,
                uuid,
                attributes: Vec::new(),
            });
        }

        for elem in &mut elements {
            if remaining(&cur) < 4 {
                break;
            }
            let attr_count_i32 = match cur.read_i32::<LittleEndian>() {
                Ok(n) => n,
                Err(_) => break,
            };
            if attr_count_i32 < 0 || attr_count_i32 as usize > MAX_DMX_ATTRS_PER_ELEM {
                return Err(VpkError::InvalidFormat(format!(
                    "Corrupt DMX attribute count ({attr_count_i32}) in element '{}'",
                    elem.name
                )));
            }
            let attr_count = attr_count_i32 as usize;
            if attr_count.saturating_mul(3) > remaining(&cur) {
                return Err(VpkError::InvalidFormat(format!(
                    "Truncated DMX attribute table in element '{}'",
                    elem.name
                )));
            }
            elem.attributes.reserve(attr_count.min(64));
            for _ in 0..attr_count {
                if remaining(&cur) < 2 {
                    break;
                }
                let attr_name = read_dict_or_cstr(&mut cur, &strings, enc_ver, false)?;
                let type_id = cur.read_u8()?;
                let (vtype, val) = read_dmx_value(&mut cur, type_id, &strings, enc_ver, false)?;
                elem.attributes.push(DmxAttribute {
                    name: attr_name,
                    value_type: vtype,
                    value: val,
                });
            }
        }

        Ok(Self {
            encoding,
            encoding_version,
            format_type,
            format_version,
            elements,
        })
    }
}

#[inline]
fn remaining(cur: &Cursor<&[u8]>) -> usize {
    let len = cur.get_ref().len();
    let pos = cur.position() as usize;
    len.saturating_sub(pos)
}

fn read_cstr(cur: &mut Cursor<&[u8]>) -> Result<String> {
    let mut buf = Vec::new();
    loop {
        match cur.read_u8() {
            Ok(0) => break,
            Ok(b) => {
                buf.push(b);
                if buf.len() > 65_536 {
                    return Err(VpkError::InvalidFormat("Unterminated DMX string".into()));
                }
            }
            Err(_) => return Err(VpkError::InvalidFormat("Unexpected EOF reading DMX string".into())),
        }
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Reads either a null-terminated string or a dictionary index string:
/// - `enc_ver <= 1` or `force_cstr`: inline cstr
/// - `enc_ver in 2..=4`: `u16` index into `strings`
/// - `enc_ver >= 5`: `i32` index into `strings`
fn read_dict_or_cstr(
    cur: &mut Cursor<&[u8]>,
    strings: &[String],
    enc_ver: u32,
    force_cstr: bool,
) -> Result<String> {
    if enc_ver <= 1 || force_cstr {
        return read_cstr(cur);
    }
    let idx_opt: Option<usize> = if enc_ver <= 4 {
        let raw = cur.read_u16::<LittleEndian>()?;
        if raw == u16::MAX {
            None
        } else {
            Some(raw as usize)
        }
    } else {
        let raw = cur.read_i32::<LittleEndian>()?;
        if raw < 0 {
            None
        } else {
            Some(raw as usize)
        }
    };
    Ok(idx_opt
        .and_then(|i| strings.get(i).cloned())
        .unwrap_or_default())
}

fn scalar_type_id_v1_to_v8(type_id: u8) -> Option<u8> {
    if (1..=14).contains(&type_id) {
        Some(type_id)
    } else if (15..=28).contains(&type_id) {
        Some(type_id - 14)
    } else {
        None
    }
}

fn scalar_type_id_v9(type_id: u8) -> Option<(u8, bool)> {
    // Source 2 binary 9: scalar 1..=16, arrays 33..=48 (`type - 32`)
    if (1..=16).contains(&type_id) {
        Some((type_id, false))
    } else if (33..=48).contains(&type_id) {
        Some((type_id - 32, true))
    } else {
        None
    }
}

fn read_dmx_value(
    cur: &mut Cursor<&[u8]>,
    type_id: u8,
    strings: &[String],
    enc_ver: u32,
    in_array: bool,
) -> Result<(String, String)> {
    let (base_id, is_array) = if enc_ver >= 9 {
        match scalar_type_id_v9(type_id) {
            Some((b, a)) => (b, a),
            None => {
                return Err(VpkError::InvalidFormat(format!(
                    "Unsupported DMX binary v9 attribute type {type_id}"
                )));
            }
        }
    } else {
        match scalar_type_id_v1_to_v8(type_id) {
            Some(b) => (b, type_id >= 15),
            None => {
                return Err(VpkError::InvalidFormat(format!(
                    "Unsupported DMX binary v{enc_ver} attribute type {type_id}"
                )));
            }
        }
    };

    if is_array && !in_array {
        let count_i32 = cur.read_i32::<LittleEndian>()?;
        if count_i32 < 0 || count_i32 as usize > MAX_DMX_ARRAY_ITEMS {
            return Err(VpkError::InvalidFormat(format!(
                "Invalid DMX array element count ({count_i32})"
            )));
        }
        let count = count_i32 as usize;
        if count > remaining(cur) {
            return Err(VpkError::InvalidFormat(format!(
                "DMX array count ({count}) exceeds remaining stream ({} bytes)",
                remaining(cur)
            )));
        }
        let mut items = Vec::with_capacity(count.min(32));
        for i in 0..count {
            let (_, v) = read_dmx_value(cur, base_id, strings, enc_ver, true)?;
            if i < 16 {
                items.push(v);
            }
        }
        let preview = if count > 16 {
            format!("[{}, ... ({count} total)]", items.join(", "))
        } else {
            format!("[{}]", items.join(", "))
        };
        let label = format!("{}[]", scalar_type_label(base_id));
        return Ok((label, preview));
    }

    match base_id {
        1 => {
            let idx = cur.read_i32::<LittleEndian>()?;
            if idx == -1 {
                Ok(("element".into(), "null".into()))
            } else if idx == -2 {
                // External / stub element GUID string follows `-2`
                let stub_guid = read_cstr(cur)?;
                Ok(("element".into(), format!("stub({stub_guid})")))
            } else {
                Ok(("element".into(), format!("Element#{idx}")))
            }
        }
        2 => {
            let v = cur.read_i32::<LittleEndian>()?;
            Ok(("int".into(), v.to_string()))
        }
        3 => {
            let v = cur.read_f32::<LittleEndian>()?;
            Ok(("float".into(), format!("{v:.4}")))
        }
        4 => {
            let b = cur.read_u8()?;
            Ok(("bool".into(), (b != 0).to_string()))
        }
        5 => {
            // In binary >= 4, scalar strings use dictionary indices, whereas array strings are inline cstrs.
            let s = read_dict_or_cstr(cur, strings, enc_ver, in_array || enc_ver < 4)?;
            Ok(("string".into(), s))
        }
        6 => {
            let len_i32 = cur.read_i32::<LittleEndian>()?;
            if len_i32 < 0
                || len_i32 as usize > MAX_DMX_BINARY_BYTES
                || len_i32 as usize > remaining(cur)
            {
                return Err(VpkError::InvalidFormat(format!(
                    "Invalid DMX binary blob length ({len_i32})"
                )));
            }
            let len = len_i32 as usize;
            cur.set_position(cur.position() + len as u64);
            Ok(("binary".into(), format!("<{len} bytes>")))
        }
        7 => {
            let t_raw = cur.read_i32::<LittleEndian>()?;
            if enc_ver <= 2 {
                Ok(("objectid".into(), format!("Obj#{t_raw}")))
            } else {
                let secs = (t_raw as f64) / 10_000.0;
                Ok(("time".into(), format!("{secs:.4}s")))
            }
        }
        8 => {
            let mut rgba = [0u8; 4];
            std::io::Read::read_exact(cur, &mut rgba)?;
            Ok((
                "color".into(),
                format!("({}, {}, {}, {})", rgba[0], rgba[1], rgba[2], rgba[3]),
            ))
        }
        9 => {
            let x = cur.read_f32::<LittleEndian>()?;
            let y = cur.read_f32::<LittleEndian>()?;
            Ok(("vec2".into(), format!("({x:.3}, {y:.3})")))
        }
        10 => {
            let x = cur.read_f32::<LittleEndian>()?;
            let y = cur.read_f32::<LittleEndian>()?;
            let z = cur.read_f32::<LittleEndian>()?;
            Ok(("vec3".into(), format!("({x:.3}, {y:.3}, {z:.3})")))
        }
        11 => {
            let x = cur.read_f32::<LittleEndian>()?;
            let y = cur.read_f32::<LittleEndian>()?;
            let z = cur.read_f32::<LittleEndian>()?;
            let w = cur.read_f32::<LittleEndian>()?;
            Ok(("vec4".into(), format!("({x:.3}, {y:.3}, {z:.3}, {w:.3})")))
        }
        12 => {
            let p = cur.read_f32::<LittleEndian>()?;
            let y = cur.read_f32::<LittleEndian>()?;
            let r = cur.read_f32::<LittleEndian>()?;
            Ok(("qangle".into(), format!("({p:.2}, {y:.2}, {r:.2})")))
        }
        13 => {
            let x = cur.read_f32::<LittleEndian>()?;
            let y = cur.read_f32::<LittleEndian>()?;
            let z = cur.read_f32::<LittleEndian>()?;
            let w = cur.read_f32::<LittleEndian>()?;
            Ok(("quat".into(), format!("({x:.3}, {y:.3}, {z:.3}, {w:.3})")))
        }
        14 => {
            if remaining(cur) < 64 {
                return Err(VpkError::InvalidFormat("Truncated DMX vmatrix".into()));
            }
            cur.set_position(cur.position() + 64);
            Ok(("matrix".into(), "<4x4 Matrix>".into()))
        }
        15 => {
            let v = cur.read_u64::<LittleEndian>()?;
            Ok(("uint64".into(), v.to_string()))
        }
        16 => {
            let v = cur.read_u8()?;
            Ok(("uint8".into(), v.to_string()))
        }
        _ => Err(VpkError::InvalidFormat(format!(
            "Unknown DMX base attribute type {base_id}"
        ))),
    }
}

fn scalar_type_label(base_id: u8) -> &'static str {
    match base_id {
        1 => "element",
        2 => "int",
        3 => "float",
        4 => "bool",
        5 => "string",
        6 => "binary",
        7 => "time",
        8 => "color",
        9 => "vec2",
        10 => "vec3",
        11 => "vec4",
        12 => "qangle",
        13 => "quat",
        14 => "matrix",
        15 => "uint64",
        16 => "uint8",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_binary_v4_pcf_cleanly_without_hanging() {
        // Synthetic binary 4 PCF 2 stream matching L4D2 `spitter_fx.pcf` layout:
        // string dict count (i32), 2-byte u16 string indices, attribute types (7=Time, 8=Color, 14=Matrix, etc.)
        let mut buf = Vec::new();
        buf.extend_from_slice(b"<!-- dmx encoding binary 4 format pcf 2 -->\n\0");

        let dict = ["DmeParticleSystemDefinition", "spitter_acid", "color_tint", "lifetime"];
        buf.extend_from_slice(&(dict.len() as i32).to_le_bytes());
        for s in dict {
            buf.extend_from_slice(s.as_bytes());
            buf.push(0);
        }

        // 1 element
        buf.extend_from_slice(&1i32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // type_name = dict[0]
        buf.extend_from_slice(&1u16.to_le_bytes()); // name = dict[1]
        buf.extend_from_slice(&[0x11u8; 16]); // uuid

        // 2 attributes
        buf.extend_from_slice(&2i32.to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes()); // color_tint
        buf.push(8); // Color (4 bytes)
        buf.extend_from_slice(&[0, 255, 64, 255]);

        buf.extend_from_slice(&3u16.to_le_bytes()); // lifetime
        buf.push(3); // Float (4 bytes)
        buf.extend_from_slice(&2.5f32.to_le_bytes());

        let doc = DmxDocument::parse(&buf).expect("valid binary 4 PCF must parse");
        assert_eq!(doc.encoding_version, 4);
        assert_eq!(doc.format_type, "pcf");
        assert_eq!(doc.format_version, 2);
        assert_eq!(doc.elements.len(), 1);
        assert_eq!(doc.elements[0].name, "spitter_acid");
        assert_eq!(doc.elements[0].attributes.len(), 2);
        assert_eq!(doc.elements[0].attributes[0].value_type, "color");
    }

    #[test]
    fn parses_real_l4d2_spitter_fx_pcf_if_present() {
        let vpk_path = std::path::Path::new(
            r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\workshop\2905300885.vpk",
        );
        if !vpk_path.exists() {
            return;
        }
        let pack = crate::PackFile::open(vpk_path, None).expect("open workshop vpk");
        if let Ok(pcf_bytes) = pack.read_entry("particles/spitter_fx.pcf") {
            let doc = DmxDocument::parse(&pcf_bytes).expect("real spitter_fx.pcf must parse without hang");
            assert_eq!(doc.encoding_version, 4);
            assert_eq!(doc.format_type, "pcf");
            assert_eq!(doc.elements.len(), 564);
        }
    }
}
