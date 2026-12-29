use crate::{Result, VpkError};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::io::{Cursor, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ImageFormat {
    None = -1,
    Rgba8888 = 0,
    Abgr8888 = 1,
    Rgb888 = 2,
    Bgr888 = 3,
    Rgb565 = 4,
    I8 = 5,
    Ia88 = 6,
    P8 = 7,
    A8 = 8,
    Rgb888Bluescreen = 9,
    Bgr888Bluescreen = 10,
    Argb8888 = 11,
    Bgra8888 = 12,
    Dxt1 = 13,
    Dxt3 = 14,
    Dxt5 = 15,
    Bgrx8888 = 16,
    Bgr565 = 17,
    Bgrx5551 = 18,
    Bgra4444 = 19,
    Dxt1OneBitAlpha = 20,
    Bgra5551 = 21,
    Uv88 = 22,
    Uvwq8888 = 23,
    Rgba16161616f = 24,
    Rgba16161616 = 25,
    Uvlx8888 = 26,
    R32f = 27,
    Rgb323232f = 28,
    Rgba32323232f = 29,
    Rg1616f = 30,
    Rg3232f = 31,
    Rgbx8888 = 32,
    Empty = 33,
    Ati2n = 34,
    Ati1n = 35,
    Rgba1010102 = 36,
    Bgra1010102 = 37,
    R16f = 38,
    R8 = 69,
    Bc7 = 70,
    Bc6h = 71,
    Unknown = 999,
}

impl ImageFormat {
    pub fn from_i32(v: i32) -> Self {
        match v {
            -1 => Self::None,
            0 => Self::Rgba8888,
            1 => Self::Abgr8888,
            2 => Self::Rgb888,
            3 => Self::Bgr888,
            4 => Self::Rgb565,
            5 => Self::I8,
            6 => Self::Ia88,
            7 => Self::P8,
            8 => Self::A8,
            9 => Self::Rgb888Bluescreen,
            10 => Self::Bgr888Bluescreen,
            11 => Self::Argb8888,
            12 => Self::Bgra8888,
            13 => Self::Dxt1,
            14 => Self::Dxt3,
            15 => Self::Dxt5,
            16 => Self::Bgrx8888,
            17 => Self::Bgr565,
            18 => Self::Bgrx5551,
            19 => Self::Bgra4444,
            20 => Self::Dxt1OneBitAlpha,
            21 => Self::Bgra5551,
            22 => Self::Uv88,
            23 => Self::Uvwq8888,
            24 => Self::Rgba16161616f,
            25 => Self::Rgba16161616,
            26 => Self::Uvlx8888,
            27 => Self::R32f,
            28 => Self::Rgb323232f,
            29 => Self::Rgba32323232f,
            30 => Self::Rg1616f,
            31 => Self::Rg3232f,
            32 => Self::Rgbx8888,
            33 => Self::Empty,
            34 | 73 => Self::Ati2n,
            35 | 74 => Self::Ati1n,
            36 => Self::Rgba1010102,
            37 => Self::Bgra1010102,
            38 => Self::R16f,
            64 | 69 => Self::R8,
            70 => Self::Bc7,
            71 | 72 => Self::Bc6h,
            _ => Self::Unknown,
        }
    }

    pub fn writable_formats() -> &'static [ImageFormat] {
        &[
            Self::Dxt1,
            Self::Dxt1OneBitAlpha,
            Self::Dxt3,
            Self::Dxt5,
            Self::Rgba8888,
            Self::Bgra8888,
            Self::Rgb888,
            Self::Bgr888,
            Self::Argb8888,
            Self::Abgr8888,
            Self::Bgrx8888,
            Self::Rgbx8888,
            Self::Rgb565,
            Self::Bgr565,
            Self::Bgra4444,
            Self::Bgra5551,
            Self::Bgrx5551,
            Self::I8,
            Self::Ia88,
            Self::A8,
            Self::Uv88,
            Self::R8,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Rgba8888 => "RGBA8888",
            Self::Abgr8888 => "ABGR8888",
            Self::Rgb888 => "RGB888",
            Self::Bgr888 => "BGR888",
            Self::Rgb565 => "RGB565",
            Self::I8 => "I8",
            Self::Ia88 => "IA88",
            Self::P8 => "P8",
            Self::A8 => "A8",
            Self::Rgb888Bluescreen => "RGB888_BLUESCREEN",
            Self::Bgr888Bluescreen => "BGR888_BLUESCREEN",
            Self::Argb8888 => "ARGB8888",
            Self::Bgra8888 => "BGRA8888",
            Self::Dxt1 => "DXT1",
            Self::Dxt3 => "DXT3",
            Self::Dxt5 => "DXT5",
            Self::Bgrx8888 => "BGRX8888",
            Self::Bgr565 => "BGR565",
            Self::Bgrx5551 => "BGRX5551",
            Self::Bgra4444 => "BGRA4444",
            Self::Dxt1OneBitAlpha => "DXT1_ONEBITALPHA",
            Self::Bgra5551 => "BGRA5551",
            Self::Uv88 => "UV88",
            Self::Uvwq8888 => "UVWQ8888",
            Self::Rgba16161616f => "RGBA16161616F",
            Self::Rgba16161616 => "RGBA16161616",
            Self::Uvlx8888 => "UVLX8888",
            Self::R32f => "R32F",
            Self::Rgb323232f => "RGB323232F",
            Self::Rgba32323232f => "RGBA32323232F",
            Self::Rg1616f => "RG1616F",
            Self::Rg3232f => "RG3232F",
            Self::Rgbx8888 => "RGBX8888",
            Self::Empty => "EMPTY",
            Self::Ati2n => "ATI2N",
            Self::Ati1n => "ATI1N",
            Self::Rgba1010102 => "RGBA1010102",
            Self::Bgra1010102 => "BGRA1010102",
            Self::R16f => "R16F",
            Self::R8 => "R8",
            Self::Bc7 => "BC7",
            Self::Bc6h => "BC6H",
            _ => "UNKNOWN",
        }
    }

    pub fn is_transparent(self) -> bool {
        matches!(
            self,
            Self::Rgba8888
                | Self::Abgr8888
                | Self::Ia88
                | Self::A8
                | Self::Rgb888Bluescreen
                | Self::Bgr888Bluescreen
                | Self::Argb8888
                | Self::Bgra8888
                | Self::Dxt3
                | Self::Dxt5
                | Self::Bgra4444
                | Self::Dxt1OneBitAlpha
                | Self::Bgra5551
                | Self::Uvwq8888
                | Self::Rgba16161616f
                | Self::Rgba16161616
                | Self::Rgba32323232f
                | Self::Rgba1010102
                | Self::Bgra1010102
                | Self::Bc7
        )
    }

    pub fn data_size(self, w: u32, h: u32, d: u32) -> usize {
        let w = w.max(1) as usize;
        let h = h.max(1) as usize;
        let d = d.max(1) as usize;
        match self {
            Self::Dxt1 | Self::Dxt1OneBitAlpha | Self::Ati1n => {
                w.div_ceil(4) * h.div_ceil(4) * 8 * d
            }
            Self::Dxt3 | Self::Dxt5 | Self::Ati2n | Self::Bc7 | Self::Bc6h => {
                w.div_ceil(4) * h.div_ceil(4) * 16 * d
            }
            Self::Rgba8888
            | Self::Abgr8888
            | Self::Argb8888
            | Self::Bgra8888
            | Self::Bgrx8888
            | Self::Rgbx8888
            | Self::Uvwq8888
            | Self::Uvlx8888
            | Self::R32f
            | Self::Rg1616f
            | Self::Rgba1010102
            | Self::Bgra1010102 => w * h * 4 * d,
            Self::Rgb888 | Self::Bgr888 | Self::Rgb888Bluescreen | Self::Bgr888Bluescreen => {
                w * h * 3 * d
            }
            Self::Rgb565
            | Self::Bgr565
            | Self::Bgrx5551
            | Self::Bgra5551
            | Self::Bgra4444
            | Self::Ia88
            | Self::Uv88
            | Self::R16f => w * h * 2 * d,
            Self::I8 | Self::A8 | Self::P8 | Self::R8 => w * h * d,
            Self::Rgba16161616f | Self::Rgba16161616 | Self::Rg3232f => w * h * 8 * d,
            Self::Rgb323232f => w * h * 12 * d,
            Self::Rgba32323232f => w * h * 16 * d,
            _ => 0,
        }
    }
}

// VTFLib-4.3.2 VTFImageFlag constants
pub const TEXTUREFLAGS_POINTSAMPLE: u32 = 0x00000001;
pub const TEXTUREFLAGS_TRILINEAR: u32 = 0x00000002;
pub const TEXTUREFLAGS_CLAMPS: u32 = 0x00000004;
pub const TEXTUREFLAGS_CLAMPT: u32 = 0x00000008;
pub const TEXTUREFLAGS_ANISOTROPIC: u32 = 0x00000010;
pub const TEXTUREFLAGS_HINT_DXT5: u32 = 0x00000020;
pub const TEXTUREFLAGS_SRGB: u32 = 0x00000040;
pub const TEXTUREFLAGS_NORMAL: u32 = 0x00000080;
pub const TEXTUREFLAGS_NOMIP: u32 = 0x00000100;
pub const TEXTUREFLAGS_NOLOD: u32 = 0x00000200;
pub const TEXTUREFLAGS_MINMIP: u32 = 0x00000400;
pub const TEXTUREFLAGS_PROCEDURAL: u32 = 0x00000800;
pub const TEXTUREFLAGS_ONEBITALPHA: u32 = 0x00001000;
pub const TEXTUREFLAGS_EIGHTBITALPHA: u32 = 0x00002000;
pub const TEXTUREFLAGS_ENVMAP: u32 = 0x00004000;
pub const TEXTUREFLAGS_RENDERTARGET: u32 = 0x00008000;
pub const TEXTUREFLAGS_DEPTHRENDERTARGET: u32 = 0x00010000;
pub const TEXTUREFLAGS_NODEBUGOVERRIDE: u32 = 0x00020000;
pub const TEXTUREFLAGS_SINGLECOPY: u32 = 0x00040000;
pub const TEXTUREFLAGS_NODEPTHBUFFER: u32 = 0x00800000;
pub const TEXTUREFLAGS_CLAMPU: u32 = 0x02000000;
pub const TEXTUREFLAGS_VERTEXTEXTURE: u32 = 0x04000000;
pub const TEXTUREFLAGS_SSBUMP: u32 = 0x08000000;
pub const TEXTUREFLAGS_BORDER: u32 = 0x20000000;

pub const ALL_VTF_FLAGS: &[(u32, &str)] = &[
    (TEXTUREFLAGS_POINTSAMPLE, "Point Sample"),
    (TEXTUREFLAGS_TRILINEAR, "Trilinear"),
    (TEXTUREFLAGS_CLAMPS, "Clamp S"),
    (TEXTUREFLAGS_CLAMPT, "Clamp T"),
    (TEXTUREFLAGS_ANISOTROPIC, "Anisotropic"),
    (TEXTUREFLAGS_HINT_DXT5, "Hint DXT5"),
    (TEXTUREFLAGS_SRGB, "sRGB"),
    (TEXTUREFLAGS_NORMAL, "Normal Map"),
    (TEXTUREFLAGS_NOMIP, "No Mipmap"),
    (TEXTUREFLAGS_NOLOD, "No Level Of Detail"),
    (TEXTUREFLAGS_MINMIP, "No Minimum Mipmap"),
    (TEXTUREFLAGS_PROCEDURAL, "Procedural"),
    (TEXTUREFLAGS_ONEBITALPHA, "One Bit Alpha"),
    (TEXTUREFLAGS_EIGHTBITALPHA, "Eight Bit Alpha"),
    (TEXTUREFLAGS_ENVMAP, "Environment Map"),
    (TEXTUREFLAGS_RENDERTARGET, "Render Target"),
    (TEXTUREFLAGS_DEPTHRENDERTARGET, "Depth Render Target"),
    (TEXTUREFLAGS_NODEBUGOVERRIDE, "No Debug Override"),
    (TEXTUREFLAGS_SINGLECOPY, "Single Copy"),
    (TEXTUREFLAGS_NODEPTHBUFFER, "No Depth Buffer"),
    (TEXTUREFLAGS_CLAMPU, "Clamp U"),
    (TEXTUREFLAGS_VERTEXTEXTURE, "Vertex Texture"),
    (TEXTUREFLAGS_SSBUMP, "SSBump"),
    (TEXTUREFLAGS_BORDER, "Border"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MipmapFilter {
    Point,
    Box,
    Triangle,
    Quadratic,
    Cubic,
    CatmullRom,
    Mitchell,
    Gaussian,
    Kaiser,
}

impl MipmapFilter {
    pub fn all() -> &'static [MipmapFilter] {
        &[
            Self::Point,
            Self::Box,
            Self::Triangle,
            Self::Quadratic,
            Self::Cubic,
            Self::CatmullRom,
            Self::Mitchell,
            Self::Gaussian,
            Self::Kaiser,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Point => "Point",
            Self::Box => "Box",
            Self::Triangle => "Triangle",
            Self::Quadratic => "Quadratic",
            Self::Cubic => "Cubic",
            Self::CatmullRom => "Catmull-Rom",
            Self::Mitchell => "Mitchell",
            Self::Gaussian => "Gaussian",
            Self::Kaiser => "Kaiser",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelFilter {
    Filter4x,
    Filter3x3,
    Filter5x5,
    Filter7x7,
    Filter9x9,
}

impl KernelFilter {
    pub fn all() -> &'static [KernelFilter] {
        &[
            Self::Filter4x,
            Self::Filter3x3,
            Self::Filter5x5,
            Self::Filter7x7,
            Self::Filter9x9,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Filter4x => "4x",
            Self::Filter3x3 => "3x3",
            Self::Filter5x5 => "5x5",
            Self::Filter7x7 => "7x7",
            Self::Filter9x9 => "9x9",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightConversionMethod {
    Alpha,
    AverageRgb,
    BiasedRgb,
    Red,
    Green,
    Blue,
    MaxRgb,
    Colorspace,
}

impl HeightConversionMethod {
    pub fn all() -> &'static [HeightConversionMethod] {
        &[
            Self::AverageRgb,
            Self::BiasedRgb,
            Self::Alpha,
            Self::Red,
            Self::Green,
            Self::Blue,
            Self::MaxRgb,
            Self::Colorspace,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Alpha => "Alpha",
            Self::AverageRgb => "Average RGB",
            Self::BiasedRgb => "Biased RGB",
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::MaxRgb => "Max RGB",
            Self::Colorspace => "Colorspace",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalAlphaResult {
    NoChange,
    Height,
    Black,
    White,
}

impl NormalAlphaResult {
    pub fn all() -> &'static [NormalAlphaResult] {
        &[Self::NoChange, Self::Height, Self::Black, Self::White]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::NoChange => "No Change",
            Self::Height => "Height",
            Self::Black => "Black",
            Self::White => "White",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeMethod {
    None,
    NearestPower2,
    BiggestPower2,
    SmallestPower2,
    NearestMultiple4,
    BiggestMultiple4,
    SmallestMultiple4,
}

impl ResizeMethod {
    pub fn all() -> &'static [ResizeMethod] {
        &[
            Self::None,
            Self::NearestPower2,
            Self::BiggestPower2,
            Self::SmallestPower2,
            Self::NearestMultiple4,
            Self::BiggestMultiple4,
            Self::SmallestMultiple4,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::NearestPower2 => "Nearest Power of 2",
            Self::BiggestPower2 => "Biggest Power of 2",
            Self::SmallestPower2 => "Smallest Power of 2",
            Self::NearestMultiple4 => "Nearest Multiple of 4",
            Self::BiggestMultiple4 => "Biggest Multiple of 4",
            Self::SmallestMultiple4 => "Smallest Multiple of 4",
        }
    }

    pub fn compute_dim(self, v: u32) -> u32 {
        let v = v.max(1);
        match self {
            Self::None => v,
            Self::BiggestPower2 => v.next_power_of_two(),
            Self::SmallestPower2 => {
                if v.is_power_of_two() {
                    v
                } else {
                    v.next_power_of_two() / 2
                }
            }
            Self::NearestPower2 => {
                let hi = v.next_power_of_two();
                let lo = hi / 2;
                if hi - v <= v - lo || lo == 0 {
                    hi
                } else {
                    lo
                }
            }
            Self::BiggestMultiple4 => ((v + 3) / 4) * 4,
            Self::SmallestMultiple4 => ((v / 4) * 4).max(4),
            Self::NearestMultiple4 => (((v + 2) / 4) * 4).max(4),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VtfCreateOptions {
    pub version_minor: u32,
    pub format: ImageFormat,
    pub flags: u32,
    pub start_frame: u16,
    pub bump_scale: f32,
    pub reflectivity: [f32; 3],
    pub compute_reflectivity: bool,
    pub generate_mipmaps: bool,
    pub mipmap_filter: MipmapFilter,
    pub srgb_mips: bool,
    pub generate_thumbnail: bool,
    pub resize_method: ResizeMethod,
    pub gamma_correction: Option<f32>,
}

impl Default for VtfCreateOptions {
    fn default() -> Self {
        Self {
            version_minor: 4,
            format: ImageFormat::Dxt5,
            flags: 0,
            start_frame: 0,
            bump_scale: 1.0,
            reflectivity: [1.0, 1.0, 1.0],
            compute_reflectivity: true,
            generate_mipmaps: true,
            mipmap_filter: MipmapFilter::Box,
            srgb_mips: false,
            generate_thumbnail: true,
            resize_method: ResizeMethod::NearestPower2,
            gamma_correction: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Vtf {
    pub version_major: u32,
    pub version_minor: u32,
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub flags: u32,
    pub frames: u16,
    pub start_frame: u16,
    pub reflectivity: [f32; 3],
    pub bumpmap_scale: f32,
    pub format: ImageFormat,
    pub mipmap_count: u8,
    pub low_res_format: ImageFormat,
    pub low_res_width: u8,
    pub low_res_height: u8,
    pub aux_compression: i32,
    pub lod_clamp: Option<(u8, u8)>,
    pub crc: Option<u32>,
    pub kvd_info: Option<String>,
    data: Vec<u8>,
    image_data_offset: usize,
}

impl Vtf {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 64 || &bytes[0..4] != b"VTF\0" {
            return Err(VpkError::InvalidFormat("Not a VTF file".into()));
        }
        let mut cur = Cursor::new(bytes);
        cur.set_position(4);
        let version_major = cur.read_u32::<LittleEndian>()?;
        let version_minor = cur.read_u32::<LittleEndian>()?;
        let header_size = cur.read_u32::<LittleEndian>()? as usize;
        let width = cur.read_u16::<LittleEndian>()?;
        let height = cur.read_u16::<LittleEndian>()?;
        let flags = cur.read_u32::<LittleEndian>()?;
        let frames = cur.read_u16::<LittleEndian>()?.max(1);
        let start_frame = cur.read_u16::<LittleEndian>()?;
        cur.set_position(cur.position() + 4);
        let rx = cur.read_f32::<LittleEndian>()?;
        let ry = cur.read_f32::<LittleEndian>()?;
        let rz = cur.read_f32::<LittleEndian>()?;
        cur.set_position(cur.position() + 4);
        let bumpmap_scale = cur.read_f32::<LittleEndian>()?;
        let format = ImageFormat::from_i32(cur.read_i32::<LittleEndian>()?);
        let mipmap_count = cur.read_u8()?.max(1);
        let low_res_format = ImageFormat::from_i32(cur.read_i32::<LittleEndian>()?);
        let low_res_w = cur.read_u8()?;
        let low_res_h = cur.read_u8()?;

        let depth = if version_major > 7 || (version_major == 7 && version_minor >= 2) {
            cur.read_u16::<LittleEndian>()?.max(1)
        } else {
            1
        };

        let mut image_data_offset = None;
        let mut aux_compression = 0;
        let mut lod_clamp = None;
        let mut crc = None;
        let mut kvd_info = None;

        if version_major > 7 || (version_major == 7 && version_minor >= 3) {
            cur.set_position(cur.position() + 3);
            let num_resources = cur.read_u32::<LittleEndian>()?;
            cur.set_position(cur.position() + 8);
            for _ in 0..num_resources {
                if cur.position() as usize + 8 > bytes.len() {
                    break;
                }
                let mut tag = [0u8; 3];
                cur.read_exact(&mut tag)?;
                let rflags = cur.read_u8()?;
                let offset = cur.read_u32::<LittleEndian>()?;
                if tag == [0x30, 0x00, 0x00] {
                    image_data_offset = Some(offset as usize);
                } else if &tag == b"AXC" && (offset as usize) + 8 <= bytes.len() {
                    let mut acur = Cursor::new(&bytes[offset as usize..]);
                    let _sz = acur.read_u32::<LittleEndian>().unwrap_or(0);
                    aux_compression = acur.read_i32::<LittleEndian>().unwrap_or(0);
                } else if &tag == b"LOD" {
                    // Inline 4-byte LOD clamp control resource: [U_clamp, V_clamp, 0, 0]
                    lod_clamp = Some(((offset & 0xFF) as u8, ((offset >> 8) & 0xFF) as u8));
                } else if &tag == b"CRC" {
                    if (rflags & 0x02) != 0 {
                        crc = Some(offset);
                    } else if (offset as usize) + 8 <= bytes.len() {
                        let mut ccur = Cursor::new(&bytes[offset as usize..]);
                        let _sz = ccur.read_u32::<LittleEndian>().unwrap_or(0);
                        crc = ccur.read_u32::<LittleEndian>().ok();
                    }
                } else if &tag == b"KVD" && (offset as usize) + 4 <= bytes.len() {
                    let mut kcur = Cursor::new(&bytes[offset as usize..]);
                    let sz = kcur.read_u32::<LittleEndian>().unwrap_or(0) as usize;
                    let start = offset as usize + 4;
                    if sz > 0 && sz <= 65536 && start + sz <= bytes.len() {
                        let txt = String::from_utf8_lossy(&bytes[start..start + sz])
                            .trim_end_matches('\0')
                            .trim()
                            .to_string();
                        if !txt.is_empty() {
                            kvd_info = Some(txt);
                        }
                    }
                }
            }
        }

        let fallback_offset = header_size
            + if low_res_format != ImageFormat::None && low_res_w > 0 && low_res_h > 0 {
                low_res_format.data_size(low_res_w as u32, low_res_h as u32, 1)
            } else {
                0
            };

        Ok(Self {
            version_major,
            version_minor,
            width,
            height,
            depth,
            flags,
            frames,
            start_frame,
            reflectivity: [rx, ry, rz],
            bumpmap_scale,
            format,
            mipmap_count,
            low_res_format,
            low_res_width: low_res_w,
            low_res_height: low_res_h,
            aux_compression,
            lod_clamp,
            crc,
            kvd_info,
            data: bytes.to_vec(),
            image_data_offset: image_data_offset.unwrap_or(fallback_offset),
        })
    }

    pub fn from_rgba8888(w: u32, h: u32, rgba: &[u8], opts: &VtfCreateOptions) -> Result<Self> {
        Self::from_rgba8888_frames(w, h, 1, 1, 1, &[rgba.to_vec()], opts)
    }

    pub fn from_rgba8888_frames(
        w: u32,
        h: u32,
        frames: u16,
        faces: u16,
        depth: u16,
        frame_face_slice_rgba: &[Vec<u8>],
        opts: &VtfCreateOptions,
    ) -> Result<Self> {
        let frames = frames.max(1);
        let faces = faces.max(1);
        let depth = depth.max(1);
        let target_w = opts.resize_method.compute_dim(w).clamp(1, 16384);
        let target_h = opts.resize_method.compute_dim(h).clamp(1, 16384);

        let mut base_images = Vec::with_capacity(frame_face_slice_rgba.len());
        for src in frame_face_slice_rgba {
            let mut img = if target_w != w || target_h != h {
                resize_rgba8888(src, w, h, target_w, target_h, opts.mipmap_filter)
            } else {
                src.clone()
            };
            if let Some(gamma) = opts.gamma_correction {
                correct_gamma_rgba8888(&mut img, gamma);
            }
            base_images.push(img);
        }

        let reflectivity = if opts.compute_reflectivity && !base_images.is_empty() {
            let mut acc = [0.0f32; 3];
            for img in &base_images {
                let r = compute_image_reflectivity(img, target_w, target_h);
                acc[0] += r[0];
                acc[1] += r[1];
                acc[2] += r[2];
            }
            let inv = 1.0 / base_images.len() as f32;
            [acc[0] * inv, acc[1] * inv, acc[2] * inv]
        } else {
            opts.reflectivity
        };

        let mut flags = opts.flags;
        if faces == 6 {
            flags |= TEXTUREFLAGS_ENVMAP;
        }
        if !opts.generate_mipmaps {
            flags |= TEXTUREFLAGS_NOMIP;
        } else {
            flags &= !TEXTUREFLAGS_NOMIP;
        }
        match opts.format {
            ImageFormat::Dxt1OneBitAlpha => {
                flags |= TEXTUREFLAGS_ONEBITALPHA;
                flags &= !TEXTUREFLAGS_EIGHTBITALPHA;
            }
            ImageFormat::Dxt3
            | ImageFormat::Dxt5
            | ImageFormat::Rgba8888
            | ImageFormat::Bgra8888
            | ImageFormat::Argb8888
            | ImageFormat::Abgr8888 => {
                flags |= TEXTUREFLAGS_EIGHTBITALPHA;
                flags &= !TEXTUREFLAGS_ONEBITALPHA;
            }
            _ => {}
        }

        let mip_count = if opts.generate_mipmaps {
            compute_mipmap_count(target_w, target_h, depth as u32)
        } else {
            1
        };

        // Generate thumbnail (<= 16x16 DXT1)
        let (low_res_fmt, low_res_w, low_res_h, low_res_bytes) =
            if opts.generate_thumbnail && !base_images.is_empty() {
                let tw = target_w.min(16);
                let th = target_h.min(16);
                let thumb_rgba = resize_rgba8888(&base_images[0], target_w, target_h, tw, th, MipmapFilter::Box);
                let enc = encode_rgba8888_to_format(ImageFormat::Dxt1, tw, th, &thumb_rgba)?;
                (ImageFormat::Dxt1, tw as u8, th as u8, enc)
            } else {
                (ImageFormat::None, 0, 0, Vec::new())
            };

        // Build mipmaps (smallest mip first!)
        let mut per_slice_mips: Vec<Vec<Vec<u8>>> = vec![Vec::with_capacity(mip_count as usize); base_images.len()];
        for (idx, base) in base_images.iter().enumerate() {
            let mut mips = Vec::with_capacity(mip_count as usize);
            mips.push(base.clone());
            for m in 1..mip_count {
                let mw = (target_w >> m).max(1);
                let mh = (target_h >> m).max(1);
                let pw = (target_w >> (m - 1)).max(1);
                let ph = (target_h >> (m - 1)).max(1);
                let prev = mips.last().unwrap();
                let next = if opts.srgb_mips {
                    resize_rgba8888_srgb(prev, pw, ph, mw, mh, opts.mipmap_filter)
                } else {
                    resize_rgba8888(prev, pw, ph, mw, mh, opts.mipmap_filter)
                };
                mips.push(next);
            }
            per_slice_mips[idx] = mips;
        }

        let mut high_res_bytes = Vec::new();
        for m in (0..mip_count).rev() {
            let mw = (target_w >> m).max(1);
            let mh = (target_h >> m).max(1);
            for f in 0..frames as usize {
                for face in 0..faces as usize {
                    for s in 0..depth as usize {
                        let slot = (f * faces as usize + face) * depth as usize + s;
                        let src_rgba = &per_slice_mips[slot.min(per_slice_mips.len() - 1)][m as usize];
                        let enc = encode_rgba8888_to_format(opts.format, mw, mh, src_rgba)?;
                        high_res_bytes.extend_from_slice(&enc);
                    }
                }
            }
        }

        let ver_minor = opts.version_minor.clamp(0, 5);
        let use_resources = ver_minor >= 3;
        let has_thumb = !low_res_bytes.is_empty();
        let resource_count: u32 = if use_resources {
            1 + if has_thumb { 1 } else { 0 } + 1 // thumb + image + CRC
        } else {
            0
        };

        let header_size: u32 = if ver_minor < 2 {
            64
        } else if ver_minor == 2 {
            80 // padded to 80 in standard VTF 7.2
        } else {
            80 + resource_count * 8
        };

        let mut out = Vec::new();
        out.extend_from_slice(b"VTF\0");
        out.write_u32::<LittleEndian>(7)?;
        out.write_u32::<LittleEndian>(ver_minor)?;
        out.write_u32::<LittleEndian>(header_size)?;
        out.write_u16::<LittleEndian>(target_w as u16)?;
        out.write_u16::<LittleEndian>(target_h as u16)?;
        out.write_u32::<LittleEndian>(flags)?;
        out.write_u16::<LittleEndian>(frames)?;
        out.write_u16::<LittleEndian>(opts.start_frame)?;
        out.extend_from_slice(&[0u8; 4]);
        out.write_f32::<LittleEndian>(reflectivity[0])?;
        out.write_f32::<LittleEndian>(reflectivity[1])?;
        out.write_f32::<LittleEndian>(reflectivity[2])?;
        out.extend_from_slice(&[0u8; 4]);
        out.write_f32::<LittleEndian>(opts.bump_scale)?;
        // Note: DXT1_ONEBITALPHA is stored as DXT1 (13) with ONEBITALPHA flag set, or 20; VTFLib uses 20 or 13
        let stored_fmt = if opts.format == ImageFormat::Dxt1OneBitAlpha {
            ImageFormat::Dxt1 as i32
        } else {
            opts.format as i32
        };
        out.write_i32::<LittleEndian>(stored_fmt)?;
        out.write_u8(mip_count)?;
        out.write_i32::<LittleEndian>(low_res_fmt as i32)?;
        out.write_u8(low_res_w)?;
        out.write_u8(low_res_h)?;

        if ver_minor >= 2 {
            out.write_u16::<LittleEndian>(depth)?;
        } else {
            while out.len() < header_size as usize {
                out.push(0);
            }
        }

        if ver_minor == 2 {
            while out.len() < header_size as usize {
                out.push(0);
            }
        }

        let thumb_offset = header_size;
        let image_offset = header_size + low_res_bytes.len() as u32;

        if use_resources {
            out.extend_from_slice(&[0u8; 3]);
            out.write_u32::<LittleEndian>(resource_count)?;
            out.extend_from_slice(&[0u8; 8]);
            if has_thumb {
                out.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
                out.write_u32::<LittleEndian>(thumb_offset)?;
            }
            out.extend_from_slice(&[0x30, 0x00, 0x00, 0x00]);
            out.write_u32::<LittleEndian>(image_offset)?;
            let crc = crc32fast::hash(&high_res_bytes);
            out.extend_from_slice(b"CRC\x02");
            out.write_u32::<LittleEndian>(crc)?;
        }

        out.extend_from_slice(&low_res_bytes);
        out.extend_from_slice(&high_res_bytes);
        Self::parse(&out)
    }

    pub fn to_bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn rebuild_with(&self, opts: &VtfCreateOptions) -> Result<Self> {
        let faces = self.face_count();
        let mut slices = Vec::with_capacity(self.frames as usize * faces as usize * self.depth as usize);
        for f in 0..self.frames {
            for face in 0..faces {
                for s in 0..self.depth {
                    slices.push(self.get_image_rgba8888(0, f, face, s)?);
                }
            }
        }
        Self::from_rgba8888_frames(
            self.width as u32,
            self.height as u32,
            self.frames,
            faces,
            self.depth,
            &slices,
            opts,
        )
    }

    pub fn face_count(&self) -> u16 {
        if (self.flags & TEXTUREFLAGS_ENVMAP) != 0 {
            6
        } else {
            1
        }
    }

    pub fn mip_dimensions(&self, mip: u8) -> (u32, u32, u32) {
        let w = (self.width as u32 >> mip).max(1);
        let h = (self.height as u32 >> mip).max(1);
        let d = (self.depth as u32 >> mip).max(1);
        (w, h, d)
    }

    pub fn decode_format(&self) -> ImageFormat {
        if self.format == ImageFormat::Dxt1 && (self.flags & TEXTUREFLAGS_ONEBITALPHA) != 0 {
            ImageFormat::Dxt1OneBitAlpha
        } else {
            self.format
        }
    }

    pub fn get_image_rgba8888(&self, mip: u8, frame: u16, face: u16, slice: u16) -> Result<Vec<u8>> {
        let mip = mip.min(self.mipmap_count.saturating_sub(1));
        let frame = frame.min(self.frames.saturating_sub(1));
        let faces = self.face_count();
        let face = face.min(faces.saturating_sub(1));
        let fmt = self.decode_format();

        let mut offset = self.image_data_offset;
        for m in (mip + 1..self.mipmap_count).rev() {
            let (mw, mh, md) = self.mip_dimensions(m);
            let slice_sz = fmt.data_size(mw, mh, 1);
            offset += slice_sz * (md as usize) * (faces as usize) * (self.frames as usize);
        }

        let (w, h, d) = self.mip_dimensions(mip);
        let slice_sz = fmt.data_size(w, h, 1);
        if slice_sz == 0 {
            return Err(VpkError::Unsupported(format!(
                "Unsupported VTF image format: {}",
                fmt.name()
            )));
        }
        let slice = (slice as u32).min(d.saturating_sub(1)) as usize;
        offset += (frame as usize) * (faces as usize) * (d as usize) * slice_sz
            + (face as usize) * (d as usize) * slice_sz
            + slice * slice_sz;

        if offset + slice_sz > self.data.len() {
            return Err(VpkError::InvalidFormat("VTF image slice out of bounds".into()));
        }
        decode_format_to_rgba8888(fmt, w, h, &self.data[offset..offset + slice_sz])
    }
}

pub fn compute_mipmap_count(w: u32, h: u32, d: u32) -> u8 {
    let mut m = w.max(h).max(d).max(1);
    let mut count = 1u8;
    while m > 1 {
        m >>= 1;
        count += 1;
    }
    count
}

pub fn compute_image_reflectivity(rgba: &[u8], w: u32, h: u32) -> [f32; 3] {
    let mut table = [0.0f32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (i as f32 / 255.0).powf(2.2);
    }
    let w = w.max(1) as usize;
    let h = h.max(1) as usize;
    let (mut sx, mut sy, mut sz) = (0.0f32, 0.0f32, 0.0f32);
    for y in 0..h {
        let (mut tx, mut ty, mut tz) = (0.0f32, 0.0f32, 0.0f32);
        for x in 0..w {
            let idx = (y * w + x) * 4;
            if idx + 3 < rgba.len() {
                tx += table[rgba[idx] as usize];
                ty += table[rgba[idx + 1] as usize];
                tz += table[rgba[idx + 2] as usize];
            }
        }
        let inv_w = 1.0 / w as f32;
        sx += tx * inv_w;
        sy += ty * inv_w;
        sz += tz * inv_w;
    }
    let inv_h = 1.0 / h as f32;
    [sx * inv_h, sy * inv_h, sz * inv_h]
}

pub fn correct_gamma_rgba8888(rgba: &mut [u8], gamma: f32) {
    if (gamma - 1.0).abs() < 1e-4 || gamma <= 0.0 {
        return;
    }
    let inv = 1.0 / gamma;
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = ((i as f32 / 255.0).powf(inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    for px in rgba.chunks_exact_mut(4) {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

pub fn dilate_rgba8888(rgba: &mut [u8], w: u32, h: u32) {
    let w = w as usize;
    let h = h as usize;
    let count = w * h;
    if rgba.len() < count * 4 {
        return;
    }
    let mut filled = vec![0u8; count];
    let mut any_filled = false;
    let mut any_empty = false;
    for i in 0..count {
        if rgba[i * 4 + 3] > 0 {
            filled[i] = 1;
            any_filled = true;
        } else {
            any_empty = true;
        }
    }
    if !any_filled || !any_empty {
        return;
    }
    let mut frontier = Vec::new();
    for i in 0..count {
        if filled[i] != 1 {
            continue;
        }
        let x = (i % w) as isize;
        let y = (i / w) as isize;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let nx = x + dx;
                let ny = y + dy;
                if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize {
                    let ni = ny as usize * w + nx as usize;
                    if filled[ni] == 0 {
                        filled[ni] = 2;
                        frontier.push(ni);
                    }
                }
            }
        }
    }
    let mut next = Vec::new();
    while !frontier.is_empty() {
        for &i in &frontier {
            let x = (i % w) as isize;
            let y = (i / w) as isize;
            let mut sum = [0u32; 3];
            let mut samples = 0u32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize {
                        let ni = ny as usize * w + nx as usize;
                        if filled[ni] == 1 {
                            sum[0] += rgba[ni * 4] as u32;
                            sum[1] += rgba[ni * 4 + 1] as u32;
                            sum[2] += rgba[ni * 4 + 2] as u32;
                            samples += 1;
                        }
                    }
                }
            }
            if samples > 0 {
                rgba[i * 4] = (sum[0] / samples) as u8;
                rgba[i * 4 + 1] = (sum[1] / samples) as u8;
                rgba[i * 4 + 2] = (sum[2] / samples) as u8;
            }
        }
        next.clear();
        for &i in &frontier {
            filled[i] = 1;
        }
        for &i in &frontier {
            let x = (i % w) as isize;
            let y = (i / w) as isize;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize {
                        let ni = ny as usize * w + nx as usize;
                        if filled[ni] == 0 {
                            filled[ni] = 2;
                            next.push(ni);
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next);
    }
}

pub fn generate_normal_map_rgba8888(
    rgba: &[u8],
    w: u32,
    h: u32,
    kernel: KernelFilter,
    height_method: HeightConversionMethod,
    alpha_result: NormalAlphaResult,
    scale: f32,
) -> Vec<u8> {
    let wi = w.max(1) as isize;
    let hi = h.max(1) as isize;
    let mut heights = vec![0.0f32; (wi * hi) as usize];
    for y in 0..hi {
        for x in 0..wi {
            let i = ((y * wi + x) * 4) as usize;
            let r = rgba[i] as f32 / 255.0;
            let g = rgba[i + 1] as f32 / 255.0;
            let b = rgba[i + 2] as f32 / 255.0;
            let a = rgba[i + 3] as f32 / 255.0;
            heights[(y * wi + x) as usize] = match height_method {
                HeightConversionMethod::Alpha => a,
                HeightConversionMethod::AverageRgb => (r + g + b) / 3.0,
                HeightConversionMethod::BiasedRgb => 0.299 * r + 0.587 * g + 0.114 * b,
                HeightConversionMethod::Red => r,
                HeightConversionMethod::Green => g,
                HeightConversionMethod::Blue => b,
                HeightConversionMethod::MaxRgb => r.max(g).max(b),
                HeightConversionMethod::Colorspace => (r * 0.2126 + g * 0.7152 + b * 0.0722).powf(2.2),
            };
        }
    }

    let sample_h = |x: isize, y: isize| -> f32 {
        let wx = x.rem_euclid(wi);
        let wy = y.rem_euclid(hi);
        heights[(wy * wi + wx) as usize]
    };

    let radius = match kernel {
        KernelFilter::Filter4x | KernelFilter::Filter3x3 => 1isize,
        KernelFilter::Filter5x5 => 2,
        KernelFilter::Filter7x7 => 3,
        KernelFilter::Filter9x9 => 4,
    };

    let mut out = vec![0u8; rgba.len()];
    for y in 0..hi {
        for x in 0..wi {
            let (dx, dy) = if kernel == KernelFilter::Filter4x {
                let ddx = (sample_h(x + 1, y) - sample_h(x - 1, y)) * 0.5;
                let ddy = (sample_h(x, y + 1) - sample_h(x, y - 1)) * 0.5;
                (ddx, ddy)
            } else {
                let mut sx = 0.0f32;
                let mut sy = 0.0f32;
                let mut norm = 0.0f32;
                for ky in -radius..=radius {
                    for kx in -radius..=radius {
                        if kx == 0 && ky == 0 {
                            continue;
                        }
                        let dist2 = (kx * kx + ky * ky) as f32;
                        let hv = sample_h(x + kx, y + ky);
                        sx += (kx as f32 / dist2) * hv;
                        sy += (ky as f32 / dist2) * hv;
                        norm += kx.abs() as f32 / dist2;
                    }
                }
                let inv = if norm > 0.0 { 1.0 / norm } else { 1.0 };
                (sx * inv, sy * inv)
            };

            let nx = -dx * scale;
            let ny = -dy * scale;
            let nz = 1.0f32;
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            let idx = ((y * wi + x) * 4) as usize;
            out[idx] = (((nx / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            out[idx + 1] = (((ny / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            out[idx + 2] = (((nz / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            out[idx + 3] = match alpha_result {
                NormalAlphaResult::NoChange => rgba[idx + 3],
                NormalAlphaResult::Height => (sample_h(x, y) * 255.0).round().clamp(0.0, 255.0) as u8,
                NormalAlphaResult::Black => 0,
                NormalAlphaResult::White => 255,
            };
        }
    }
    out
}

pub fn resize_rgba8888(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, filter: MipmapFilter) -> Vec<u8> {
    resize_impl(src, sw, sh, dw, dh, filter, false)
}

pub fn resize_rgba8888_srgb(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, filter: MipmapFilter) -> Vec<u8> {
    resize_impl(src, sw, sh, dw, dh, filter, true)
}

fn filter_weight(x: f32, filter: MipmapFilter) -> (f32, f32) {
    let ax = x.abs();
    match filter {
        MipmapFilter::Point => (0.5, if ax < 0.5 { 1.0 } else { 0.0 }),
        MipmapFilter::Box => (0.5, if ax <= 0.5 { 1.0 } else { 0.0 }),
        MipmapFilter::Triangle => (1.0, (1.0 - ax).max(0.0)),
        MipmapFilter::Quadratic => {
            let w = if ax <= 0.5 {
                0.75 - ax * ax
            } else if ax <= 1.5 {
                0.5 * (1.5 - ax).powi(2)
            } else {
                0.0
            };
            (1.5, w)
        }
        MipmapFilter::Cubic => {
            let w = if ax < 1.0 {
                (2.0 / 3.0) - ax * ax + 0.5 * ax * ax * ax
            } else if ax < 2.0 {
                (1.0 / 6.0) * (2.0 - ax).powi(3)
            } else {
                0.0
            };
            (2.0, w)
        }
        MipmapFilter::CatmullRom => {
            let w = if ax < 1.0 {
                1.5 * ax * ax * ax - 2.5 * ax * ax + 1.0
            } else if ax < 2.0 {
                -0.5 * ax * ax * ax + 2.5 * ax * ax - 4.0 * ax + 2.0
            } else {
                0.0
            };
            (2.0, w)
        }
        MipmapFilter::Mitchell => {
            let (b, c) = (1.0 / 3.0, 1.0 / 3.0);
            let w = if ax < 1.0 {
                ((12.0 - 9.0 * b - 6.0 * c) * ax.powi(3)
                    + (-18.0 + 12.0 * b + 6.0 * c) * ax.powi(2)
                    + (6.0 - 2.0 * b))
                    / 6.0
            } else if ax < 2.0 {
                ((-b - 6.0 * c) * ax.powi(3)
                    + (6.0 * b + 30.0 * c) * ax.powi(2)
                    + (-12.0 * b - 48.0 * c) * ax
                    + (8.0 * b + 24.0 * c))
                    / 6.0
            } else {
                0.0
            };
            (2.0, w)
        }
        MipmapFilter::Gaussian => (2.0, if ax < 2.0 { (-2.0 * ax * ax).exp() } else { 0.0 }),
        MipmapFilter::Kaiser => {
            let w = if ax == 0.0 {
                1.0
            } else if ax < 3.0 {
                let pi_x = std::f32::consts::PI * ax;
                (pi_x.sin() / pi_x) * (1.0 - (ax / 3.0).powi(2)).max(0.0).sqrt()
            } else {
                0.0
            };
            (3.0, w)
        }
    }
}

fn resize_impl(
    src: &[u8],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    filter: MipmapFilter,
    srgb: bool,
) -> Vec<u8> {
    let sw = sw.max(1) as usize;
    let sh = sh.max(1) as usize;
    let dw = dw.max(1) as usize;
    let dh = dh.max(1) as usize;

    let mut fsrc = vec![0.0f32; sw * sh * 4];
    for i in 0..(sw * sh) {
        for c in 0..4 {
            let v = src.get(i * 4 + c).copied().unwrap_or(255) as f32 / 255.0;
            fsrc[i * 4 + c] = if srgb && c < 3 { v.powf(2.2) } else { v };
        }
    }

    if filter == MipmapFilter::Point {
        let mut out = vec![0u8; dw * dh * 4];
        for dy in 0..dh {
            let sy = (dy * sh / dh).min(sh - 1);
            for dx in 0..dw {
                let sx = (dx * sw / dw).min(sw - 1);
                let si = (sy * sw + sx) * 4;
                let di = (dy * dw + dx) * 4;
                out[di..di + 4].copy_from_slice(&src[si..si + 4]);
            }
        }
        return out;
    }

    let (support, _) = filter_weight(0.0, filter);
    // Horizontal pass -> temp buffer [dw x sh]
    let mut temp = vec![0.0f32; dw * sh * 4];
    let x_scale = sw as f32 / dw as f32;
    let x_rad = support * x_scale.max(1.0);
    for dx in 0..dw {
        let cx = (dx as f32 + 0.5) * x_scale - 0.5;
        let x0 = (cx - x_rad).floor() as isize;
        let x1 = (cx + x_rad).ceil() as isize;
        for sy in 0..sh {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            for sx in x0..=x1 {
                let dist = (sx as f32 - cx) / x_scale.max(1.0);
                let (_, w) = filter_weight(dist, filter);
                if w == 0.0 {
                    continue;
                }
                let csx = sx.clamp(0, sw as isize - 1) as usize;
                let si = (sy * sw + csx) * 4;
                for c in 0..4 {
                    acc[c] += fsrc[si + c] * w;
                }
                wsum += w;
            }
            let ti = (sy * dw + dx) * 4;
            let inv = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
            for c in 0..4 {
                temp[ti + c] = acc[c] * inv;
            }
        }
    }

    // Vertical pass -> out [dw x dh]
    let mut out = vec![0u8; dw * dh * 4];
    let y_scale = sh as f32 / dh as f32;
    let y_rad = support * y_scale.max(1.0);
    for dy in 0..dh {
        let cy = (dy as f32 + 0.5) * y_scale - 0.5;
        let y0 = (cy - y_rad).floor() as isize;
        let y1 = (cy + y_rad).ceil() as isize;
        for dx in 0..dw {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            for sy in y0..=y1 {
                let dist = (sy as f32 - cy) / y_scale.max(1.0);
                let (_, w) = filter_weight(dist, filter);
                if w == 0.0 {
                    continue;
                }
                let csy = sy.clamp(0, sh as isize - 1) as usize;
                let ti = (csy * dw + dx) * 4;
                for c in 0..4 {
                    acc[c] += temp[ti + c] * w;
                }
                wsum += w;
            }
            let oi = (dy * dw + dx) * 4;
            let inv = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
            for c in 0..4 {
                let mut v = (acc[c] * inv).clamp(0.0, 1.0);
                if srgb && c < 3 {
                    v = v.powf(1.0 / 2.2);
                }
                out[oi + c] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

pub fn encode_rgba8888_to_format(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    match fmt {
        ImageFormat::Rgba8888 => Ok(src[..pixel_count * 4].to_vec()),
        ImageFormat::Rgbx8888 => {
            let mut out = src[..pixel_count * 4].to_vec();
            for p in out.chunks_exact_mut(4) {
                p[3] = 255;
            }
            Ok(out)
        }
        ImageFormat::Bgra8888 | ImageFormat::Bgrx8888 => {
            let mut out = vec![0u8; pixel_count * 4];
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[2];
                dst[1] = s[1];
                dst[2] = s[0];
                dst[3] = if fmt == ImageFormat::Bgrx8888 { 255 } else { s[3] };
            }
            Ok(out)
        }
        ImageFormat::Abgr8888 => {
            let mut out = vec![0u8; pixel_count * 4];
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[3];
                dst[1] = s[2];
                dst[2] = s[1];
                dst[3] = s[0];
            }
            Ok(out)
        }
        ImageFormat::Argb8888 => {
            let mut out = vec![0u8; pixel_count * 4];
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[3];
                dst[1] = s[0];
                dst[2] = s[1];
                dst[3] = s[2];
            }
            Ok(out)
        }
        ImageFormat::Rgb888 => {
            let mut out = vec![0u8; pixel_count * 3];
            for (dst, s) in out.chunks_exact_mut(3).zip(src.chunks_exact(4)) {
                dst[0] = s[0];
                dst[1] = s[1];
                dst[2] = s[2];
            }
            Ok(out)
        }
        ImageFormat::Bgr888 => {
            let mut out = vec![0u8; pixel_count * 3];
            for (dst, s) in out.chunks_exact_mut(3).zip(src.chunks_exact(4)) {
                dst[0] = s[2];
                dst[1] = s[1];
                dst[2] = s[0];
            }
            Ok(out)
        }
        ImageFormat::Rgb565 | ImageFormat::Bgr565 => {
            let mut out = vec![0u8; pixel_count * 2];
            for (dst, s) in out.chunks_exact_mut(2).zip(src.chunks_exact(4)) {
                let (c0, c2) = if fmt == ImageFormat::Rgb565 {
                    (s[0], s[2])
                } else {
                    (s[2], s[0])
                };
                let v = (((c0 as u16) >> 3) << 11) | (((s[1] as u16) >> 2) << 5) | ((c2 as u16) >> 3);
                dst.copy_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        ImageFormat::Bgra4444 => {
            let mut out = vec![0u8; pixel_count * 2];
            for (dst, s) in out.chunks_exact_mut(2).zip(src.chunks_exact(4)) {
                let v = (((s[3] as u16) >> 4) << 12)
                    | (((s[0] as u16) >> 4) << 8)
                    | (((s[1] as u16) >> 4) << 4)
                    | ((s[2] as u16) >> 4);
                dst.copy_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        ImageFormat::Bgra5551 | ImageFormat::Bgrx5551 => {
            let mut out = vec![0u8; pixel_count * 2];
            for (dst, s) in out.chunks_exact_mut(2).zip(src.chunks_exact(4)) {
                let a = if fmt == ImageFormat::Bgrx5551 || s[3] >= 128 {
                    0x8000u16
                } else {
                    0
                };
                let v = a | (((s[0] as u16) >> 3) << 10) | (((s[1] as u16) >> 3) << 5) | ((s[2] as u16) >> 3);
                dst.copy_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        ImageFormat::I8 | ImageFormat::R8 => {
            let mut out = vec![0u8; pixel_count];
            for (dst, s) in out.iter_mut().zip(src.chunks_exact(4)) {
                *dst = if fmt == ImageFormat::I8 {
                    ((s[0] as u16 + s[1] as u16 + s[2] as u16) / 3) as u8
                } else {
                    s[0]
                };
            }
            Ok(out)
        }
        ImageFormat::Ia88 => {
            let mut out = vec![0u8; pixel_count * 2];
            for (dst, s) in out.chunks_exact_mut(2).zip(src.chunks_exact(4)) {
                dst[0] = ((s[0] as u16 + s[1] as u16 + s[2] as u16) / 3) as u8;
                dst[1] = s[3];
            }
            Ok(out)
        }
        ImageFormat::A8 => {
            let mut out = vec![0u8; pixel_count];
            for (dst, s) in out.iter_mut().zip(src.chunks_exact(4)) {
                *dst = s[3];
            }
            Ok(out)
        }
        ImageFormat::Uv88 => {
            let mut out = vec![0u8; pixel_count * 2];
            for (dst, s) in out.chunks_exact_mut(2).zip(src.chunks_exact(4)) {
                dst[0] = s[0];
                dst[1] = s[1];
            }
            Ok(out)
        }
        ImageFormat::Dxt1 | ImageFormat::Dxt1OneBitAlpha => {
            Ok(encode_dxt1(w as usize, h as usize, src, fmt == ImageFormat::Dxt1OneBitAlpha))
        }
        ImageFormat::Dxt3 => Ok(encode_dxt3(w as usize, h as usize, src)),
        ImageFormat::Dxt5 => Ok(encode_dxt5(w as usize, h as usize, src)),
        _ => Err(VpkError::Unsupported(format!(
            "Encoding to VTF format {} is not supported",
            fmt.name()
        ))),
    }
}

fn rgb888_to_rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3)
}

fn extract_block(w: usize, h: usize, src: &[u8], bx: usize, by: usize) -> [[u8; 4]; 16] {
    let mut block = [[0u8; 4]; 16];
    for py in 0..4 {
        let y = (by * 4 + py).min(h - 1);
        for px in 0..4 {
            let x = (bx * 4 + px).min(w - 1);
            let idx = (y * w + x) * 4;
            block[py * 4 + px].copy_from_slice(&src[idx..idx + 4]);
        }
    }
    block
}

fn encode_dxt_color_block(block: &[[u8; 4]; 16], one_bit_alpha: bool) -> [u8; 8] {
    let mut has_alpha = false;
    if one_bit_alpha {
        for px in block {
            if px[3] < 128 {
                has_alpha = true;
                break;
            }
        }
    }

    let mut min_rgb = [255u8; 3];
    let mut max_rgb = [0u8; 3];
    let mut any_opaque = false;
    for px in block {
        if one_bit_alpha && px[3] < 128 {
            continue;
        }
        any_opaque = true;
        for c in 0..3 {
            min_rgb[c] = min_rgb[c].min(px[c]);
            max_rgb[c] = max_rgb[c].max(px[c]);
        }
    }
    if !any_opaque {
        min_rgb = [0; 3];
        max_rgb = [0; 3];
    }

    // Slight inset to minimize quantization error
    let mut c0 = rgb888_to_rgb565(max_rgb[0], max_rgb[1], max_rgb[2]);
    let mut c1 = rgb888_to_rgb565(min_rgb[0], min_rgb[1], min_rgb[2]);

    if has_alpha {
        if c0 > c1 {
            std::mem::swap(&mut c0, &mut c1);
        }
    } else if c0 < c1 {
        std::mem::swap(&mut c0, &mut c1);
    } else if c0 == c1 && c0 > 0 {
        // Keep c0 > c1 when possible for 4-color mode
        c1 -= 1;
    }

    let rgb0 = rgb565_to_rgb888(c0);
    let rgb1 = rgb565_to_rgb888(c1);
    let pal: [[u8; 3]; 4] = if c0 > c1 {
        [
            rgb0,
            rgb1,
            [
                ((2 * rgb0[0] as u16 + rgb1[0] as u16) / 3) as u8,
                ((2 * rgb0[1] as u16 + rgb1[1] as u16) / 3) as u8,
                ((2 * rgb0[2] as u16 + rgb1[2] as u16) / 3) as u8,
            ],
            [
                ((rgb0[0] as u16 + 2 * rgb1[0] as u16) / 3) as u8,
                ((rgb0[1] as u16 + 2 * rgb1[1] as u16) / 3) as u8,
                ((rgb0[2] as u16 + 2 * rgb1[2] as u16) / 3) as u8,
            ],
        ]
    } else {
        [
            rgb0,
            rgb1,
            [
                ((rgb0[0] as u16 + rgb1[0] as u16) / 2) as u8,
                ((rgb0[1] as u16 + rgb1[1] as u16) / 2) as u8,
                ((rgb0[2] as u16 + rgb1[2] as u16) / 2) as u8,
            ],
            [0, 0, 0],
        ]
    };

    let limit = if c0 > c1 || !has_alpha { 4 } else { 3 };
    let mut code = 0u32;
    for (i, px) in block.iter().enumerate() {
        let best_idx = if has_alpha && px[3] < 128 {
            3u32
        } else {
            let mut best = 0u32;
            let mut best_dist = i32::MAX;
            for (pi, p) in pal.iter().take(limit).enumerate() {
                let dr = px[0] as i32 - p[0] as i32;
                let dg = px[1] as i32 - p[1] as i32;
                let db = px[2] as i32 - p[2] as i32;
                let dist = dr * dr + dg * dg + db * db;
                if dist < best_dist {
                    best_dist = dist;
                    best = pi as u32;
                }
            }
            best
        };
        code |= best_idx << (2 * i);
    }

    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&code.to_le_bytes());
    out
}

fn encode_bc4_block(alphas: &[u8; 16]) -> [u8; 8] {
    let mut a0 = *alphas.iter().max().unwrap();
    let a1 = *alphas.iter().min().unwrap();
    if a0 == a1 {
        let mut out = [0u8; 8];
        out[0] = a0;
        out[1] = a1;
        return out;
    }
    if a0 < a1 {
        a0 = a1;
    }
    let mut lut = [0u8; 8];
    lut[0] = a0;
    lut[1] = a1;
    for i in 1..=6 {
        lut[1 + i] = (((7 - i) as u16 * a0 as u16 + i as u16 * a1 as u16) / 7) as u8;
    }
    let mut bits = 0u64;
    for (i, &a) in alphas.iter().enumerate() {
        let mut best = 0u64;
        let mut best_d = i32::MAX;
        for (li, &lv) in lut.iter().enumerate() {
            let d = (a as i32 - lv as i32).abs();
            if d < best_d {
                best_d = d;
                best = li as u64;
            }
        }
        bits |= best << (3 * i);
    }
    let mut out = [0u8; 8];
    out[0] = a0;
    out[1] = a1;
    out[2..8].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

fn encode_dxt1(w: usize, h: usize, src: &[u8], one_bit_alpha: bool) -> Vec<u8> {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    let mut out = Vec::with_capacity(bw * bh * 8);
    for by in 0..bh {
        for bx in 0..bw {
            let block = extract_block(w, h, src, bx, by);
            out.extend_from_slice(&encode_dxt_color_block(&block, one_bit_alpha));
        }
    }
    out
}

fn encode_dxt3(w: usize, h: usize, src: &[u8]) -> Vec<u8> {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    let mut out = Vec::with_capacity(bw * bh * 16);
    for by in 0..bh {
        for bx in 0..bw {
            let block = extract_block(w, h, src, bx, by);
            let mut alpha_bits = 0u64;
            for (i, px) in block.iter().enumerate() {
                let a4 = (px[3] >> 4) as u64;
                alpha_bits |= a4 << (4 * i);
            }
            out.extend_from_slice(&alpha_bits.to_le_bytes());
            out.extend_from_slice(&encode_dxt_color_block(&block, false));
        }
    }
    out
}

fn encode_dxt5(w: usize, h: usize, src: &[u8]) -> Vec<u8> {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    let mut out = Vec::with_capacity(bw * bh * 16);
    for by in 0..bh {
        for bx in 0..bw {
            let block = extract_block(w, h, src, bx, by);
            let mut alphas = [0u8; 16];
            for (i, px) in block.iter().enumerate() {
                alphas[i] = px[3];
            }
            out.extend_from_slice(&encode_bc4_block(&alphas));
            out.extend_from_slice(&encode_dxt_color_block(&block, false));
        }
    }
    out
}

pub fn decode_format_to_rgba8888(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    let mut out = vec![0u8; pixel_count * 4];
    match fmt {
        ImageFormat::Rgba8888 | ImageFormat::Rgbx8888 => {
            out.copy_from_slice(&src[..pixel_count * 4]);
            if fmt == ImageFormat::Rgbx8888 {
                for p in out.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
        }
        ImageFormat::Bgra8888 | ImageFormat::Bgrx8888 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[2];
                dst[1] = s[1];
                dst[2] = s[0];
                dst[3] = if fmt == ImageFormat::Bgrx8888 { 255 } else { s[3] };
            }
        }
        ImageFormat::Abgr8888 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[3];
                dst[1] = s[2];
                dst[2] = s[1];
                dst[3] = s[0];
            }
        }
        ImageFormat::Argb8888 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                dst[0] = s[1];
                dst[1] = s[2];
                dst[2] = s[3];
                dst[3] = s[0];
            }
        }
        ImageFormat::Rgb888 | ImageFormat::Rgb888Bluescreen => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(3)) {
                dst[0] = s[0];
                dst[1] = s[1];
                dst[2] = s[2];
                dst[3] = if fmt == ImageFormat::Rgb888Bluescreen && s[0] == 0 && s[1] == 0 && s[2] == 255 {
                    0
                } else {
                    255
                };
            }
        }
        ImageFormat::Bgr888 | ImageFormat::Bgr888Bluescreen => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(3)) {
                dst[0] = s[2];
                dst[1] = s[1];
                dst[2] = s[0];
                dst[3] = if fmt == ImageFormat::Bgr888Bluescreen && s[2] == 0 && s[1] == 0 && s[0] == 255 {
                    0
                } else {
                    255
                };
            }
        }
        ImageFormat::Rgb565 | ImageFormat::Bgr565 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(2)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                let r = (((v >> 11) & 0x1F) * 255 / 31) as u8;
                let g = (((v >> 5) & 0x3F) * 255 / 63) as u8;
                let b = ((v & 0x1F) * 255 / 31) as u8;
                if fmt == ImageFormat::Rgb565 {
                    dst[0] = r;
                    dst[1] = g;
                    dst[2] = b;
                } else {
                    dst[0] = b;
                    dst[1] = g;
                    dst[2] = r;
                }
                dst[3] = 255;
            }
        }
        ImageFormat::Bgra4444 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(2)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                dst[2] = ((v & 0xF) * 17) as u8;
                dst[1] = (((v >> 4) & 0xF) * 17) as u8;
                dst[0] = (((v >> 8) & 0xF) * 17) as u8;
                dst[3] = (((v >> 12) & 0xF) * 17) as u8;
            }
        }
        ImageFormat::Bgra5551 | ImageFormat::Bgrx5551 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(2)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                dst[2] = ((v & 0x1F) * 255 / 31) as u8;
                dst[1] = (((v >> 5) & 0x1F) * 255 / 31) as u8;
                dst[0] = (((v >> 10) & 0x1F) * 255 / 31) as u8;
                dst[3] = if fmt == ImageFormat::Bgrx5551 || (v & 0x8000) != 0 {
                    255
                } else {
                    0
                };
            }
        }
        ImageFormat::I8 | ImageFormat::R8 => {
            for (dst, &v) in out.chunks_exact_mut(4).zip(src.iter()) {
                dst[0] = v;
                dst[1] = if fmt == ImageFormat::I8 { v } else { 0 };
                dst[2] = if fmt == ImageFormat::I8 { v } else { 0 };
                dst[3] = 255;
            }
        }
        ImageFormat::Ia88 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(2)) {
                dst[0] = s[0];
                dst[1] = s[0];
                dst[2] = s[0];
                dst[3] = s[1];
            }
        }
        ImageFormat::A8 => {
            for (dst, &a) in out.chunks_exact_mut(4).zip(src.iter()) {
                dst[0] = 255;
                dst[1] = 255;
                dst[2] = 255;
                dst[3] = a;
            }
        }
        ImageFormat::Uv88 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(2)) {
                dst[0] = s[0];
                dst[1] = s[1];
                dst[2] = 128;
                dst[3] = 255;
            }
        }
        ImageFormat::Uvwq8888 | ImageFormat::Uvlx8888 => {
            out.copy_from_slice(&src[..pixel_count * 4]);
        }
        ImageFormat::Rgba16161616 => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(8)) {
                dst[0] = s[1];
                dst[1] = s[3];
                dst[2] = s[5];
                dst[3] = s[7];
            }
        }
        ImageFormat::Rgba16161616f => {
            for (dst, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(8)) {
                dst[0] = f16_to_u8(u16::from_le_bytes([s[0], s[1]]));
                dst[1] = f16_to_u8(u16::from_le_bytes([s[2], s[3]]));
                dst[2] = f16_to_u8(u16::from_le_bytes([s[4], s[5]]));
                dst[3] = f16_to_u8(u16::from_le_bytes([s[6], s[7]]));
            }
        }
        ImageFormat::Dxt1 | ImageFormat::Dxt1OneBitAlpha => {
            decode_dxt1(w as usize, h as usize, src, &mut out, fmt == ImageFormat::Dxt1OneBitAlpha);
        }
        ImageFormat::Dxt3 => {
            decode_dxt3(w as usize, h as usize, src, &mut out);
        }
        ImageFormat::Dxt5 => {
            decode_dxt5(w as usize, h as usize, src, &mut out);
        }
        ImageFormat::Ati1n => {
            decode_ati1n(w as usize, h as usize, src, &mut out);
        }
        ImageFormat::Ati2n => {
            decode_ati2n(w as usize, h as usize, src, &mut out);
        }
        _ => {
            return Err(VpkError::Unsupported(format!(
                "Decoding VTF format {} is not implemented",
                fmt.name()
            )));
        }
    }
    Ok(out)
}

fn f16_to_u8(bits: u16) -> u8 {
    let sign = (bits >> 15) & 1;
    let exp = ((bits >> 10) & 0x1F) as i32;
    let frac = (bits & 0x3FF) as f32 / 1024.0;
    let val = if exp == 0 {
        frac * 2.0_f32.powi(-14)
    } else if exp == 31 {
        1.0
    } else {
        (1.0 + frac) * 2.0_f32.powi(exp - 15)
    };
    let signed = if sign == 1 { -val } else { val };
    (signed.clamp(0.0, 1.0) * 255.0) as u8
}

fn rgb565_to_rgb888(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 0x1F) as u8;
    let g = ((c >> 5) & 0x3F) as u8;
    let b = (c & 0x1F) as u8;
    [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)]
}

fn decode_dxt1(w: usize, h: usize, src: &[u8], out: &mut [u8], one_bit_alpha: bool) {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    for by in 0..bh {
        for bx in 0..bw {
            let block_idx = (by * bw + bx) * 8;
            if block_idx + 8 > src.len() {
                continue;
            }
            let b = &src[block_idx..block_idx + 8];
            let c0 = u16::from_le_bytes([b[0], b[1]]);
            let c1 = u16::from_le_bytes([b[2], b[3]]);
            let code = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);

            let rgb0 = rgb565_to_rgb888(c0);
            let rgb1 = rgb565_to_rgb888(c1);
            let mut pal = [[0u8; 4]; 4];
            pal[0] = [rgb0[0], rgb0[1], rgb0[2], 255];
            pal[1] = [rgb1[0], rgb1[1], rgb1[2], 255];
            if c0 > c1 {
                pal[2] = [
                    ((2 * rgb0[0] as u16 + rgb1[0] as u16) / 3) as u8,
                    ((2 * rgb0[1] as u16 + rgb1[1] as u16) / 3) as u8,
                    ((2 * rgb0[2] as u16 + rgb1[2] as u16) / 3) as u8,
                    255,
                ];
                pal[3] = [
                    ((rgb0[0] as u16 + 2 * rgb1[0] as u16) / 3) as u8,
                    ((rgb0[1] as u16 + 2 * rgb1[1] as u16) / 3) as u8,
                    ((rgb0[2] as u16 + 2 * rgb1[2] as u16) / 3) as u8,
                    255,
                ];
            } else {
                pal[2] = [
                    ((rgb0[0] as u16 + rgb1[0] as u16) / 2) as u8,
                    ((rgb0[1] as u16 + rgb1[1] as u16) / 2) as u8,
                    ((rgb0[2] as u16 + rgb1[2] as u16) / 2) as u8,
                    255,
                ];
                pal[3] = [0, 0, 0, if one_bit_alpha { 0 } else { 255 }];
            }

            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= w || y >= h {
                        continue;
                    }
                    let idx = ((code >> (2 * (py * 4 + px))) & 0x3) as usize;
                    let dst = (y * w + x) * 4;
                    out[dst..dst + 4].copy_from_slice(&pal[idx]);
                }
            }
        }
    }
}

fn decode_dxt3(w: usize, h: usize, src: &[u8], out: &mut [u8]) {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    for by in 0..bh {
        for bx in 0..bw {
            let block_idx = (by * bw + bx) * 16;
            if block_idx + 16 > src.len() {
                continue;
            }
            let b = &src[block_idx..block_idx + 16];
            let alpha_bits = u64::from_le_bytes(b[0..8].try_into().unwrap());
            let c0 = u16::from_le_bytes([b[8], b[9]]);
            let c1 = u16::from_le_bytes([b[10], b[11]]);
            let code = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
            let rgb0 = rgb565_to_rgb888(c0);
            let rgb1 = rgb565_to_rgb888(c1);
            let pal = [
                rgb0,
                rgb1,
                [
                    ((2 * rgb0[0] as u16 + rgb1[0] as u16) / 3) as u8,
                    ((2 * rgb0[1] as u16 + rgb1[1] as u16) / 3) as u8,
                    ((2 * rgb0[2] as u16 + rgb1[2] as u16) / 3) as u8,
                ],
                [
                    ((rgb0[0] as u16 + 2 * rgb1[0] as u16) / 3) as u8,
                    ((rgb0[1] as u16 + 2 * rgb1[1] as u16) / 3) as u8,
                    ((rgb0[2] as u16 + 2 * rgb1[2] as u16) / 3) as u8,
                ],
            ];
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= w || y >= h {
                        continue;
                    }
                    let bit_i = py * 4 + px;
                    let idx = ((code >> (2 * bit_i)) & 0x3) as usize;
                    let a4 = ((alpha_bits >> (4 * bit_i)) & 0xF) as u8;
                    let dst = (y * w + x) * 4;
                    out[dst] = pal[idx][0];
                    out[dst + 1] = pal[idx][1];
                    out[dst + 2] = pal[idx][2];
                    out[dst + 3] = (a4 << 4) | a4;
                }
            }
        }
    }
}

fn decode_bc4_block(b: &[u8]) -> [u8; 16] {
    let a0 = b[0];
    let a1 = b[1];
    let mut lut = [0u8; 8];
    lut[0] = a0;
    lut[1] = a1;
    if a0 > a1 {
        for i in 1..=6 {
            lut[1 + i] = (((7 - i) as u16 * a0 as u16 + i as u16 * a1 as u16) / 7) as u8;
        }
    } else {
        for i in 1..=4 {
            lut[1 + i] = (((5 - i) as u16 * a0 as u16 + i as u16 * a1 as u16) / 5) as u8;
        }
        lut[6] = 0;
        lut[7] = 255;
    }
    let mut bits = 0u64;
    for i in 0..6 {
        bits |= (b[2 + i] as u64) << (8 * i);
    }
    let mut res = [0u8; 16];
    for (i, out_px) in res.iter_mut().enumerate() {
        let idx = ((bits >> (3 * i)) & 0x7) as usize;
        *out_px = lut[idx];
    }
    res
}

fn decode_dxt5(w: usize, h: usize, src: &[u8], out: &mut [u8]) {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    for by in 0..bh {
        for bx in 0..bw {
            let block_idx = (by * bw + bx) * 16;
            if block_idx + 16 > src.len() {
                continue;
            }
            let b = &src[block_idx..block_idx + 16];
            let alphas = decode_bc4_block(&b[0..8]);
            let c0 = u16::from_le_bytes([b[8], b[9]]);
            let c1 = u16::from_le_bytes([b[10], b[11]]);
            let code = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
            let rgb0 = rgb565_to_rgb888(c0);
            let rgb1 = rgb565_to_rgb888(c1);
            let pal = [
                rgb0,
                rgb1,
                [
                    ((2 * rgb0[0] as u16 + rgb1[0] as u16) / 3) as u8,
                    ((2 * rgb0[1] as u16 + rgb1[1] as u16) / 3) as u8,
                    ((2 * rgb0[2] as u16 + rgb1[2] as u16) / 3) as u8,
                ],
                [
                    ((rgb0[0] as u16 + 2 * rgb1[0] as u16) / 3) as u8,
                    ((rgb0[1] as u16 + 2 * rgb1[1] as u16) / 3) as u8,
                    ((rgb0[2] as u16 + 2 * rgb1[2] as u16) / 3) as u8,
                ],
            ];
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= w || y >= h {
                        continue;
                    }
                    let bit_i = py * 4 + px;
                    let idx = ((code >> (2 * bit_i)) & 0x3) as usize;
                    let dst = (y * w + x) * 4;
                    out[dst] = pal[idx][0];
                    out[dst + 1] = pal[idx][1];
                    out[dst + 2] = pal[idx][2];
                    out[dst + 3] = alphas[bit_i];
                }
            }
        }
    }
}

fn decode_ati1n(w: usize, h: usize, src: &[u8], out: &mut [u8]) {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    for by in 0..bh {
        for bx in 0..bw {
            let block_idx = (by * bw + bx) * 8;
            if block_idx + 8 > src.len() {
                continue;
            }
            let vals = decode_bc4_block(&src[block_idx..block_idx + 8]);
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= w || y >= h {
                        continue;
                    }
                    let v = vals[py * 4 + px];
                    let dst = (y * w + x) * 4;
                    out[dst] = v;
                    out[dst + 1] = v;
                    out[dst + 2] = v;
                    out[dst + 3] = 255;
                }
            }
        }
    }
}

fn decode_ati2n(w: usize, h: usize, src: &[u8], out: &mut [u8]) {
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    for by in 0..bh {
        for bx in 0..bw {
            let block_idx = (by * bw + bx) * 16;
            if block_idx + 16 > src.len() {
                continue;
            }
            let r = decode_bc4_block(&src[block_idx..block_idx + 8]);
            let g = decode_bc4_block(&src[block_idx + 8..block_idx + 16]);
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= w || y >= h {
                        continue;
                    }
                    let i = py * 4 + px;
                    let dst = (y * w + x) * 4;
                    out[dst] = r[i];
                    out[dst + 1] = g[i];
                    out[dst + 2] = 255;
                    out[dst + 3] = 255;
                }
            }
        }
    }
}

// Prop Lightmap (.ppl)
pub struct Ppl {
    pub version: u32,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Ppl {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 20 {
            return Err(VpkError::InvalidFormat("PPL file too small".into()));
        }
        let mut cur = Cursor::new(bytes);
        let version = cur.read_u32::<LittleEndian>()?;
        let _checksum = cur.read_u32::<LittleEndian>()?;
        let format = ImageFormat::from_i32(cur.read_i32::<LittleEndian>()?);
        let _flags = cur.read_u32::<LittleEndian>()?;
        let num_lods = cur.read_u32::<LittleEndian>()?;
        if num_lods == 0 {
            return Err(VpkError::InvalidFormat("PPL has no LODs".into()));
        }
        let width = cur.read_u32::<LittleEndian>()?;
        let height = cur.read_u32::<LittleEndian>()?;
        let offset = cur.read_u32::<LittleEndian>()? as usize;
        let sz = format.data_size(width, height, 1);
        if offset + sz > bytes.len() {
            return Err(VpkError::InvalidFormat("PPL LOD out of bounds".into()));
        }
        let rgba = decode_format_to_rgba8888(format, width, height, &bytes[offset..offset + sz])?;
        Ok(Self {
            version,
            format,
            width,
            height,
            rgba,
        })
    }
}

// Troika TTH/TTZ (.tth + .ttz) -> VTF
pub fn parse_ttx_vtf(tth_bytes: &[u8], ttz_bytes: &[u8]) -> Result<Vtf> {
    if tth_bytes.len() < 16 || &tth_bytes[0..4] != b"TTH\0" {
        return Err(VpkError::InvalidFormat("Not a Troika TTH file".into()));
    }
    let mut cur = Cursor::new(tth_bytes);
    cur.set_position(4);
    let _major = cur.read_u8()?;
    let _minor = cur.read_u8()?;
    let _num_mips = cur.read_u8()?;
    let _aspect = cur.read_u8()?;
    let vtf_chunk_size = cur.read_u32::<LittleEndian>()? as usize;
    let _flags_size = cur.read_u32::<LittleEndian>()? as usize;
    let pos = cur.position() as usize;
    if pos + vtf_chunk_size > tth_bytes.len() {
        return Err(VpkError::InvalidFormat("TTH VTF header truncated".into()));
    }
    let mut combined = Vec::with_capacity(vtf_chunk_size + ttz_bytes.len());
    combined.extend_from_slice(&tth_bytes[pos..pos + vtf_chunk_size]);
    combined.extend_from_slice(ttz_bytes);
    Vtf::parse(&combined)
}
