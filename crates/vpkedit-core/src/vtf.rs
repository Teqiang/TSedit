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
    let kernel_id = match kernel {
        KernelFilter::Filter4x => 0,
        KernelFilter::Filter3x3 => 1,
        KernelFilter::Filter5x5 => 2,
        KernelFilter::Filter7x7 => 3,
        KernelFilter::Filter9x9 => 4,
    };
    let height_id = match height_method {
        HeightConversionMethod::AverageRgb => 0,
        HeightConversionMethod::BiasedRgb => 1,
        HeightConversionMethod::Alpha => 2,
        HeightConversionMethod::Red => 3,
        HeightConversionMethod::Green => 4,
        HeightConversionMethod::Blue => 5,
        HeightConversionMethod::MaxRgb => 6,
        HeightConversionMethod::Colorspace => 7,
    };
    let alpha_id = match alpha_result {
        NormalAlphaResult::NoChange => 0,
        NormalAlphaResult::Height => 1,
        NormalAlphaResult::Black => 2,
        NormalAlphaResult::White => 3,
    };
    crate::cpp_bridge::vtf_generate_normal_map(rgba, w.max(1), h.max(1), kernel_id, height_id, alpha_id, scale)
}

pub fn resize_rgba8888(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, filter: MipmapFilter) -> Vec<u8> {
    resize_impl(src, sw, sh, dw, dh, filter, false)
}

pub fn resize_rgba8888_srgb(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, filter: MipmapFilter) -> Vec<u8> {
    resize_impl(src, sw, sh, dw, dh, filter, true)
}

fn mip_filter_id(filter: MipmapFilter) -> u32 {
    match filter {
        MipmapFilter::Point => 0,
        MipmapFilter::Box => 1,
        MipmapFilter::Triangle => 2,
        MipmapFilter::Quadratic => 3,
        MipmapFilter::Cubic => 4,
        MipmapFilter::CatmullRom => 5,
        MipmapFilter::Mitchell => 6,
        MipmapFilter::Gaussian => 7,
        MipmapFilter::Kaiser => 8,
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
    crate::cpp_bridge::resize_rgba8888(src, sw.max(1), sh.max(1), dw.max(1), dh.max(1), mip_filter_id(filter), srgb)
}

pub fn encode_rgba8888_to_format(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    if let Some(encoded) = crate::cpp_bridge::vtf_encode_uncompressed(fmt as i32, pixel_count as u32, src) {
        return Ok(encoded);
    }
    match fmt {
        ImageFormat::Dxt1 | ImageFormat::Dxt1OneBitAlpha => {
            let mode = if fmt == ImageFormat::Dxt1OneBitAlpha {
                crate::cpp_bridge::DxtCodecMode::Dxt1OneBitAlpha
            } else {
                crate::cpp_bridge::DxtCodecMode::Dxt1
            };
            Ok(crate::cpp_bridge::dxt_encode_from_rgba8888(w, h, src, mode))
        }
        ImageFormat::Dxt3 => Ok(crate::cpp_bridge::dxt_encode_from_rgba8888(
            w,
            h,
            src,
            crate::cpp_bridge::DxtCodecMode::Dxt3,
        )),
        ImageFormat::Dxt5 => Ok(crate::cpp_bridge::dxt_encode_from_rgba8888(
            w,
            h,
            src,
            crate::cpp_bridge::DxtCodecMode::Dxt5,
        )),
        _ => Err(VpkError::Unsupported(format!(
            "Encoding to VTF format {} is not supported",
            fmt.name()
        ))),
    }
}

pub fn decode_format_to_rgba8888(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    if let Some(decoded) = crate::cpp_bridge::vtf_decode_uncompressed(fmt as i32, pixel_count as u32, src) {
        return Ok(decoded);
    }
    match fmt {
        ImageFormat::Dxt1 | ImageFormat::Dxt1OneBitAlpha => {
            let mode = if fmt == ImageFormat::Dxt1OneBitAlpha {
                crate::cpp_bridge::DxtCodecMode::Dxt1OneBitAlpha
            } else {
                crate::cpp_bridge::DxtCodecMode::Dxt1
            };
            Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, mode))
        }
        ImageFormat::Dxt3 => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Dxt3)),
        ImageFormat::Dxt5 => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Dxt5)),
        ImageFormat::Ati1n => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Ati1n)),
        ImageFormat::Ati2n => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Ati2n)),
        _ => Err(VpkError::Unsupported(format!(
            "Decoding VTF format {} is not implemented",
            fmt.name()
        ))),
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
