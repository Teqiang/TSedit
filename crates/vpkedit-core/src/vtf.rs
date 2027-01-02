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
    Bc6hUnsigned = 72,
    Bc5 = 73,
    Bc4 = 74,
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
            34 => Self::Ati2n,
            35 => Self::Ati1n,
            36 => Self::Rgba1010102,
            37 => Self::Bgra1010102,
            38 => Self::R16f,
            64 | 69 => Self::R8,
            70 => Self::Bc7,
            71 => Self::Bc6h,
            72 => Self::Bc6hUnsigned,
            73 => Self::Bc5,
            74 => Self::Bc4,
            _ => Self::Unknown,
        }
    }

    pub fn writable_formats() -> &'static [ImageFormat] {
        &[
            Self::Dxt1,
            Self::Dxt1OneBitAlpha,
            Self::Dxt3,
            Self::Dxt5,
            Self::Bc7,
            Self::Ati1n,
            Self::Ati2n,
            Self::Bc4,
            Self::Bc5,
            Self::Bc6h,
            Self::Bc6hUnsigned,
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
            Self::Uvwq8888,
            Self::Uvlx8888,
            Self::R8,
            Self::R16f,
            Self::Rg1616f,
            Self::Rgba16161616,
            Self::Rgba16161616f,
            Self::R32f,
            Self::Rg3232f,
            Self::Rgb323232f,
            Self::Rgba32323232f,
            Self::Rgba1010102,
            Self::Bgra1010102,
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
            Self::Bc6hUnsigned => "BC6H_UNSIGNED",
            Self::Bc5 => "BC5",
            Self::Bc4 => "BC4",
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
            Self::Dxt1 | Self::Dxt1OneBitAlpha | Self::Ati1n | Self::Bc4 => {
                w.div_ceil(4) * h.div_ceil(4) * 8 * d
            }
            Self::Dxt3
            | Self::Dxt5
            | Self::Ati2n
            | Self::Bc5
            | Self::Bc7
            | Self::Bc6h
            | Self::Bc6hUnsigned => {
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

// Source Engine VTF image flag bitmasks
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
    Sinc,
    Bessel,
    Hanning,
    Hamming,
    Blackman,
    Nice,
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
            Self::Sinc,
            Self::Bessel,
            Self::Hanning,
            Self::Hamming,
            Self::Blackman,
            Self::Nice,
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
            Self::Sinc => "Sinc",
            Self::Bessel => "Bessel",
            Self::Hanning => "Hanning",
            Self::Hamming => "Hamming",
            Self::Blackman => "Blackman",
            Self::Nice => "NICE",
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
    DuDv,
}

impl KernelFilter {
    pub fn all() -> &'static [KernelFilter] {
        &[
            Self::Filter4x,
            Self::Filter3x3,
            Self::Filter5x5,
            Self::Filter7x7,
            Self::Filter9x9,
            Self::DuDv,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Filter4x => "4x",
            Self::Filter3x3 => "3x3",
            Self::Filter5x5 => "5x5",
            Self::Filter7x7 => "7x7",
            Self::Filter9x9 => "9x9",
            Self::DuDv => "DuDv",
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
    Set,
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
            Self::Set,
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
            Self::Set => "Set Explicit",
        }
    }

    pub fn compute_dim(self, v: u32) -> u32 {
        let v = v.max(1);
        match self {
            Self::None | Self::Set => v,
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

pub const AUX_COMPRESSION_METHOD_DEFLATE: i16 = 8;
pub const AUX_COMPRESSION_METHOD_ZSTD: i16 = 93;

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
    pub target_width: u32,
    pub target_height: u32,
    pub resize_clamp: bool,
    pub resize_clamp_width: u32,
    pub resize_clamp_height: u32,
    pub resize_clamp_aspect: bool,
    pub normalize_normal_mips: bool,
    pub distance_field_alpha: bool,
    pub distance_field_radius: f32,
    pub aux_compression_level: i16,
    pub aux_compression_method: i16,
    pub lod_clamp: Option<(u8, u8)>,
    pub kvd_info: Option<String>,
    pub generate_spheremap: bool,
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
            target_width: 0,
            target_height: 0,
            resize_clamp: false,
            resize_clamp_width: 4096,
            resize_clamp_height: 4096,
            resize_clamp_aspect: true,
            normalize_normal_mips: false,
            distance_field_alpha: false,
            distance_field_radius: 16.0,
            aux_compression_level: 0,
            aux_compression_method: AUX_COMPRESSION_METHOD_DEFLATE,
            lod_clamp: None,
            kvd_info: None,
            generate_spheremap: false,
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
    pub aux_compression_method: i16,
    pub aux_chunk_sizes: Vec<u32>,
    pub lod_clamp: Option<(u8, u8)>,
    pub crc: Option<u32>,
    pub kvd_info: Option<String>,
    pub tso_flags: Option<u32>,
    pub sheet_resource: Option<Vec<u8>>,
    pub pcc_resource: Option<Vec<u8>>,
    pub has_spheremap: bool,
    data: Vec<u8>,
    image_data_offset: usize,
    decompressed_image_data: Option<Vec<u8>>,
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
        let mut aux_compression: i32 = 0;
        let mut aux_compression_method: i16 = AUX_COMPRESSION_METHOD_DEFLATE;
        let mut aux_chunk_sizes: Vec<u32> = Vec::new();
        let mut lod_clamp = None;
        let mut crc = None;
        let mut kvd_info = None;
        let mut tso_flags = None;
        let mut sheet_resource = None;
        let mut pcc_resource = None;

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
                } else if tag == [0x10, 0x00, 0x00] && (offset as usize) + 4 <= bytes.len() {
                    let mut scur = Cursor::new(&bytes[offset as usize..]);
                    let sz = scur.read_u32::<LittleEndian>().unwrap_or(0) as usize;
                    let start = offset as usize + 4;
                    if sz > 0 && sz <= 4 * 1024 * 1024 && start + sz <= bytes.len() {
                        sheet_resource = Some(bytes[start..start + sz].to_vec());
                    }
                } else if &tag == b"AXC" && (offset as usize) + 8 <= bytes.len() {
                    let mut acur = Cursor::new(&bytes[offset as usize..]);
                    let sz = acur.read_u32::<LittleEndian>().unwrap_or(0) as usize;
                    if sz >= 4 && offset as usize + 4 + sz <= bytes.len() {
                        let lvl = acur.read_i16::<LittleEndian>().unwrap_or(0);
                        let meth = acur.read_i16::<LittleEndian>().unwrap_or(AUX_COMPRESSION_METHOD_DEFLATE);
                        aux_compression = lvl as i32;
                        aux_compression_method = meth;
                        let n_sizes = (sz - 4) / 4;
                        aux_chunk_sizes.reserve(n_sizes);
                        for _ in 0..n_sizes {
                            if let Ok(csz) = acur.read_u32::<LittleEndian>() {
                                aux_chunk_sizes.push(csz);
                            }
                        }
                    } else {
                        aux_compression = acur.read_i32::<LittleEndian>().unwrap_or(0);
                    }
                } else if &tag == b"LOD" {
                    // Inline 4-byte LOD clamp control resource: [U_clamp, V_clamp, 0, 0]
                    lod_clamp = Some(((offset & 0xFF) as u8, ((offset >> 8) & 0xFF) as u8));
                } else if &tag == b"TSO" {
                    if (rflags & 0x02) != 0 {
                        tso_flags = Some(offset);
                    } else if (offset as usize) + 8 <= bytes.len() {
                        let mut tcur = Cursor::new(&bytes[offset as usize..]);
                        let _sz = tcur.read_u32::<LittleEndian>().unwrap_or(0);
                        tso_flags = tcur.read_u32::<LittleEndian>().ok();
                    }
                } else if &tag == b"CRC" {
                    if (rflags & 0x02) != 0 {
                        crc = Some(offset);
                    } else if (offset as usize) + 8 <= bytes.len() {
                        let mut ccur = Cursor::new(&bytes[offset as usize..]);
                        let _sz = ccur.read_u32::<LittleEndian>().unwrap_or(0);
                        crc = ccur.read_u32::<LittleEndian>().ok();
                    }
                } else if &tag == b"PCC" && (offset as usize) + 4 <= bytes.len() {
                    let mut pcur = Cursor::new(&bytes[offset as usize..]);
                    let sz = pcur.read_u32::<LittleEndian>().unwrap_or(0) as usize;
                    let start = offset as usize + 4;
                    if sz > 0 && sz <= 65536 && start + sz <= bytes.len() {
                        pcc_resource = Some(bytes[start..start + sz].to_vec());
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
        let resolved_img_offset = image_data_offset.unwrap_or(fallback_offset);

        // Determine face count including optional 7th sphere map face on v7.0..v7.4 cubemaps
        let avail_len = bytes.len().saturating_sub(resolved_img_offset);
        let decode_fmt = if format == ImageFormat::Dxt1 && (flags & TEXTUREFLAGS_ONEBITALPHA) != 0 {
            ImageFormat::Dxt1OneBitAlpha
        } else {
            format
        };
        let compute_body_size = |fc: usize| -> usize {
            let mut tot = 0usize;
            for m in (0..mipmap_count).rev() {
                let mw = (width as u32 >> m).max(1);
                let mh = (height as u32 >> m).max(1);
                let md = (depth as u32 >> m).max(1);
                tot += decode_fmt.data_size(mw, mh, 1) * (md as usize) * fc * (frames as usize);
            }
            tot
        };
        let has_spheremap = (flags & TEXTUREFLAGS_ENVMAP) != 0
            && version_minor < 5
            && start_frame != 0xFFFF
            && avail_len >= compute_body_size(7);
        let file_faces: usize = if (flags & TEXTUREFLAGS_ENVMAP) != 0 {
            if has_spheremap { 7 } else { 6 }
        } else {
            1
        };

        let mut decompressed_image_data = None;
        if aux_compression != 0 && !aux_chunk_sizes.is_empty() && resolved_img_offset < bytes.len() {
            let expected_chunks = (mipmap_count as usize) * (frames as usize) * file_faces;
            if aux_chunk_sizes.len() >= expected_chunks {
                let total_uncompressed = compute_body_size(file_faces);
                let mut raw_buf = Vec::with_capacity(total_uncompressed);
                let mut src_pos = resolved_img_offset;
                let mut chunk_idx = 0usize;
                let mut ok = true;
                for m in (0..mipmap_count).rev() {
                    let mw = (width as u32 >> m).max(1);
                    let mh = (height as u32 >> m).max(1);
                    let md = (depth as u32 >> m).max(1);
                    let chunk_uncomp = decode_fmt.data_size(mw, mh, 1) * (md as usize);
                    for _f in 0..frames {
                        for _fc in 0..file_faces {
                            let csz = aux_chunk_sizes[chunk_idx] as usize;
                            chunk_idx += 1;
                            if src_pos + csz > bytes.len() {
                                ok = false;
                                break;
                            }
                            let cslice = &bytes[src_pos..src_pos + csz];
                            src_pos += csz;
                            if chunk_uncomp == 0 {
                                continue;
                            }
                            match aux_compression_method {
                                AUX_COMPRESSION_METHOD_ZSTD => {
                                    if let Ok(dec) = zstd::bulk::decompress(cslice, chunk_uncomp.max(64)) {
                                        if dec.len() == chunk_uncomp {
                                            raw_buf.extend_from_slice(&dec);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                _ => {
                                    let mut dec_vec = Vec::with_capacity(chunk_uncomp);
                                    let mut zr = flate2::read::ZlibDecoder::new(cslice);
                                    if zr.read_to_end(&mut dec_vec).is_ok() && dec_vec.len() == chunk_uncomp {
                                        raw_buf.extend_from_slice(&dec_vec);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if !ok {
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                }
                if ok && raw_buf.len() == total_uncompressed {
                    decompressed_image_data = Some(raw_buf);
                }
            }
        }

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
            aux_compression_method,
            aux_chunk_sizes,
            lod_clamp,
            crc,
            kvd_info,
            tso_flags,
            sheet_resource,
            pcc_resource,
            has_spheremap,
            data: bytes.to_vec(),
            image_data_offset: resolved_img_offset,
            decompressed_image_data,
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
        let (mut target_w, mut target_h) = if opts.resize_method == ResizeMethod::Set
            && opts.target_width > 0
            && opts.target_height > 0
        {
            (opts.target_width.clamp(1, 16384), opts.target_height.clamp(1, 16384))
        } else {
            (
                opts.resize_method.compute_dim(w).clamp(1, 16384),
                opts.resize_method.compute_dim(h).clamp(1, 16384),
            )
        };
        if opts.resize_clamp && opts.resize_clamp_width > 0 && opts.resize_clamp_height > 0 {
            let cw = opts.resize_clamp_width.clamp(1, 16384);
            let ch = opts.resize_clamp_height.clamp(1, 16384);
            if opts.resize_clamp_aspect {
                while (target_w > cw && target_w > 1) || (target_h > ch && target_h > 1) {
                    target_w = (target_w / 2).max(1);
                    target_h = (target_h / 2).max(1);
                }
            } else {
                target_w = target_w.min(cw);
                target_h = target_h.min(ch);
            }
        }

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
            if opts.distance_field_alpha {
                distance_field_alpha_rust(
                    &mut img,
                    target_w,
                    target_h,
                    opts.distance_field_radius,
                );
            }
            base_images.push(img);
        }

        let ver_minor = opts.version_minor.clamp(0, 6);
        let write_spheremap =
            ver_minor < 5 && faces == 6 && opts.generate_spheremap && opts.start_frame != 0xFFFF;
        let out_faces = if write_spheremap { 7 } else { faces };
        if write_spheremap && depth == 1 {
            for f in 0..frames as usize {
                let base_idx = f * 6;
                if base_idx + 5 < base_images.len() {
                    let cube = [
                        base_images[base_idx].as_slice(),
                        base_images[base_idx + 1].as_slice(),
                        base_images[base_idx + 2].as_slice(),
                        base_images[base_idx + 3].as_slice(),
                        base_images[base_idx + 4].as_slice(),
                        base_images[base_idx + 5].as_slice(),
                    ];
                    let sm = synthesize_spheremap_rgba8888(&cube, target_w, target_h);
                    base_images.insert(base_idx + 6 + f, sm);
                }
            }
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
            | ImageFormat::Bc7
            | ImageFormat::Rgba8888
            | ImageFormat::Bgra8888
            | ImageFormat::Argb8888
            | ImageFormat::Abgr8888
            | ImageFormat::Rgba1010102
            | ImageFormat::Bgra1010102
            | ImageFormat::Rgba16161616
            | ImageFormat::Rgba16161616f
            | ImageFormat::Rgba32323232f => {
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

        let do_norm_mips = opts.normalize_normal_mips || (flags & TEXTUREFLAGS_NORMAL) != 0;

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
                let mut next = if opts.srgb_mips && !do_norm_mips {
                    resize_rgba8888_srgb(prev, pw, ph, mw, mh, opts.mipmap_filter)
                } else {
                    resize_rgba8888(prev, pw, ph, mw, mh, opts.mipmap_filter)
                };
                if do_norm_mips {
                    normalize_normal_rgba8888_rust(&mut next);
                }
                mips.push(next);
            }
            per_slice_mips[idx] = mips;
        }

        let use_axc = ver_minor >= 6 && opts.aux_compression_level != 0;
        let mut high_res_bytes = Vec::new();
        let mut uncompressed_crc_buf = Vec::new();
        let mut axc_chunk_sizes = Vec::new();

        for m in (0..mip_count).rev() {
            let mw = (target_w >> m).max(1);
            let mh = (target_h >> m).max(1);
            for f in 0..frames as usize {
                for face in 0..out_faces as usize {
                    let mut chunk_raw = Vec::new();
                    for s in 0..depth as usize {
                        let slot = (f * out_faces as usize + face) * depth as usize + s;
                        let src_rgba = &per_slice_mips[slot.min(per_slice_mips.len() - 1)][m as usize];
                        let enc = encode_rgba8888_to_format(opts.format, mw, mh, src_rgba)?;
                        chunk_raw.extend_from_slice(&enc);
                    }
                    if use_axc {
                        uncompressed_crc_buf.extend_from_slice(&chunk_raw);
                        let compressed = compress_axc_chunk(
                            &chunk_raw,
                            opts.aux_compression_level,
                            opts.aux_compression_method,
                        )?;
                        axc_chunk_sizes.push(compressed.len() as u32);
                        high_res_bytes.extend_from_slice(&compressed);
                    } else {
                        high_res_bytes.extend_from_slice(&chunk_raw);
                    }
                }
            }
        }

        let use_resources = ver_minor >= 3;
        let has_thumb = !low_res_bytes.is_empty();
        let kvd_bytes: Option<Vec<u8>> = opts.kvd_info.as_ref().and_then(|s| {
            let t = s.trim();
            (!t.is_empty()).then(|| t.as_bytes().to_vec())
        });
        let axc_payload: Option<Vec<u8>> = if use_axc {
            let mut p = Vec::with_capacity(4 + axc_chunk_sizes.len() * 4);
            let _ = p.write_i16::<LittleEndian>(opts.aux_compression_level);
            let _ = p.write_i16::<LittleEndian>(opts.aux_compression_method);
            for sz in &axc_chunk_sizes {
                let _ = p.write_u32::<LittleEndian>(*sz);
            }
            Some(p)
        } else {
            None
        };

        let resource_count: u32 = if use_resources {
            1 // Image (0x30)
                + if has_thumb { 1 } else { 0 }
                + 1 // CRC
                + if opts.lod_clamp.is_some() { 1 } else { 0 }
                + if kvd_bytes.is_some() { 1 } else { 0 }
                + if axc_payload.is_some() { 1 } else { 0 }
        } else {
            0
        };

        let header_size: u32 = if ver_minor < 2 {
            64
        } else if ver_minor == 2 {
            80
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
        let post_image_offset = image_offset + high_res_bytes.len() as u32;
        let kvd_offset = post_image_offset;
        let axc_offset = kvd_offset
            + kvd_bytes
                .as_ref()
                .map(|b| 4 + b.len() as u32)
                .unwrap_or(0);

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
            let crc_src = if use_axc { &uncompressed_crc_buf } else { &high_res_bytes };
            let crc = crc32fast::hash(crc_src);
            out.extend_from_slice(b"CRC\x02");
            out.write_u32::<LittleEndian>(crc)?;
            if let Some((lu, lv)) = opts.lod_clamp {
                out.extend_from_slice(b"LOD\x02");
                out.write_u32::<LittleEndian>((lu as u32) | ((lv as u32) << 8))?;
            }
            if kvd_bytes.is_some() {
                out.extend_from_slice(b"KVD\x00");
                out.write_u32::<LittleEndian>(kvd_offset)?;
            }
            if axc_payload.is_some() {
                out.extend_from_slice(b"AXC\x00");
                out.write_u32::<LittleEndian>(axc_offset)?;
            }
        }

        out.extend_from_slice(&low_res_bytes);
        out.extend_from_slice(&high_res_bytes);
        if let Some(ref kb) = kvd_bytes {
            out.write_u32::<LittleEndian>(kb.len() as u32)?;
            out.extend_from_slice(kb);
        }
        if let Some(ref ax) = axc_payload {
            out.write_u32::<LittleEndian>(ax.len() as u32)?;
            out.extend_from_slice(ax);
        }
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
            if self.has_spheremap { 7 } else { 6 }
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

        let (buf, mut offset) = if let Some(ref dec) = self.decompressed_image_data {
            (dec.as_slice(), 0usize)
        } else {
            (self.data.as_slice(), self.image_data_offset)
        };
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

        if offset + slice_sz > buf.len() {
            return Err(VpkError::InvalidFormat("VTF image slice out of bounds".into()));
        }
        decode_format_to_rgba8888(fmt, w, h, &buf[offset..offset + slice_sz])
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
    if kernel == KernelFilter::DuDv {
        return generate_dudv_normal_map_rust(rgba, w.max(1), h.max(1), height_method, scale);
    }
    let kernel_id = match kernel {
        KernelFilter::Filter4x => 0,
        KernelFilter::Filter3x3 => 1,
        KernelFilter::Filter5x5 => 2,
        KernelFilter::Filter7x7 => 3,
        KernelFilter::Filter9x9 => 4,
        KernelFilter::DuDv => 0,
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

fn eval_height_sample(px: &[u8], method: HeightConversionMethod) -> f32 {
    let r = px[0] as f32 / 255.0;
    let g = px[1] as f32 / 255.0;
    let b = px[2] as f32 / 255.0;
    let a = px[3] as f32 / 255.0;
    match method {
        HeightConversionMethod::AverageRgb => (r + g + b) / 3.0,
        HeightConversionMethod::BiasedRgb => 0.299 * r + 0.587 * g + 0.114 * b,
        HeightConversionMethod::Alpha => a,
        HeightConversionMethod::Red => r,
        HeightConversionMethod::Green => g,
        HeightConversionMethod::Blue => b,
        HeightConversionMethod::MaxRgb => r.max(g).max(b),
        HeightConversionMethod::Colorspace => 0.2126 * r + 0.7152 * g + 0.0722 * b,
    }
}

fn generate_dudv_normal_map_rust(
    src_rgba: &[u8],
    w: u32,
    h: u32,
    height_method: HeightConversionMethod,
    scale: f32,
) -> Vec<u8> {
    let wi = w.max(1) as usize;
    let hi = h.max(1) as usize;
    let n = wi * hi;
    if src_rgba.len() < n * 4 {
        return Vec::new();
    }
    let mut heights = Vec::with_capacity(n);
    for px in src_rgba.chunks_exact(4).take(n) {
        heights.push(eval_height_sample(px, height_method));
    }
    let at = |x: isize, y: isize| -> f32 {
        let wx = x.rem_euclid(wi as isize) as usize;
        let wy = y.rem_euclid(hi as isize) as usize;
        heights[wy * wi + wx]
    };
    let mut dst = vec![0u8; n * 4];
    for y in 0..hi {
        for x in 0..wi {
            let xi = x as isize;
            let yi = y as isize;
            let dx = at(xi + 1, yi) - at(xi - 1, yi);
            let dy = at(xi, yi + 1) - at(xi, yi - 1);
            let du = (-dx * scale).clamp(-1.0, 1.0);
            let dv = (-dy * scale).clamp(-1.0, 1.0);
            let idx = (y * wi + x) * 4;
            dst[idx] = (du * 127.0).round() as i8 as u8;
            dst[idx + 1] = (dv * 127.0).round() as i8 as u8;
            dst[idx + 2] = 0;
            dst[idx + 3] = src_rgba[idx + 3];
        }
    }
    dst
}

fn normalize_normal_rgba8888_rust(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let mut x = (p[0] as f32 / 255.0) * 2.0 - 1.0;
        let mut y = (p[1] as f32 / 255.0) * 2.0 - 1.0;
        let mut z = (p[2] as f32 / 255.0) * 2.0 - 1.0;
        let len = (x * x + y * y + z * z).sqrt();
        if len < 1e-5 {
            x = 0.0;
            y = 0.0;
            z = 1.0;
        } else {
            x /= len;
            y /= len;
            z /= len;
        }
        p[0] = ((x * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        p[1] = ((y * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        p[2] = ((z * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
}

fn edt_1d(f: &[f32], d: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k: isize = 0;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let vk = v[k as usize];
            let s = ((f[q] + (q * q) as f32) - (f[vk] + (vk * vk) as f32))
                / (2.0 * (q as f32 - vk as f32));
            if s > z[k as usize] {
                k += 1;
                v[k as usize] = q;
                z[k as usize] = s;
                z[(k + 1) as usize] = f32::INFINITY;
                break;
            }
            if k == 0 {
                v[0] = q;
                z[0] = f32::NEG_INFINITY;
                z[1] = f32::INFINITY;
                break;
            }
            k -= 1;
        }
    }
    let mut kk = 0usize;
    for q in 0..n {
        while z[kk + 1] < q as f32 {
            kk += 1;
        }
        let dx = q as f32 - v[kk] as f32;
        d[q] = dx * dx + f[v[kk]];
    }
}

fn edt_2d(grid: &mut [f32], w: usize, h: usize) {
    let max_dim = w.max(h);
    let mut line = vec![0.0f32; max_dim];
    let mut out = vec![0.0f32; max_dim];
    for x in 0..w {
        for y in 0..h {
            line[y] = grid[y * w + x];
        }
        edt_1d(&line[..h], &mut out[..h]);
        for y in 0..h {
            grid[y * w + x] = out[y];
        }
    }
    for y in 0..h {
        let row = y * w;
        line[..w].copy_from_slice(&grid[row..row + w]);
        edt_1d(&line[..w], &mut out[..w]);
        grid[row..row + w].copy_from_slice(&out[..w]);
    }
}

fn distance_field_alpha_rust(rgba: &mut [u8], w: u32, h: u32, spread_radius: f32) {
    let wi = w as usize;
    let hi = h as usize;
    let n = wi * hi;
    if n == 0 || rgba.len() < n * 4 {
        return;
    }
    const INF: f32 = 1e15;
    let mut dist_in = vec![0.0f32; n];
    let mut dist_out = vec![0.0f32; n];
    for i in 0..n {
        let inside = rgba[i * 4 + 3] >= 128;
        dist_in[i] = if inside { INF } else { 0.0 };
        dist_out[i] = if inside { 0.0 } else { INF };
    }
    edt_2d(&mut dist_in, wi, hi);
    edt_2d(&mut dist_out, wi, hi);
    let denom = (spread_radius.max(1.0) * 2.0).max(1.0);
    for i in 0..n {
        let inside = rgba[i * 4 + 3] >= 128;
        let sd = if inside {
            dist_in[i].sqrt()
        } else {
            -dist_out[i].sqrt()
        };
        let norm = (0.5 + sd / denom).clamp(0.0, 1.0);
        rgba[i * 4 + 3] = (norm * 255.0).round() as u8;
    }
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
        MipmapFilter::Sinc => 9,
        MipmapFilter::Bessel => 10,
        MipmapFilter::Hanning => 11,
        MipmapFilter::Hamming => 12,
        MipmapFilter::Blackman => 13,
        MipmapFilter::Nice => 14,
    }
}

fn compress_axc_chunk(raw: &[u8], level: i16, method: i16) -> Result<Vec<u8>> {
    use std::io::Write;
    let clamped_lvl = if level < 0 { 6 } else { level.clamp(1, 9) as u32 };
    match method {
        AUX_COMPRESSION_METHOD_ZSTD => {
            zstd::bulk::compress(raw, clamped_lvl as i32)
                .map_err(|e| VpkError::InvalidFormat(format!("VTF AXC Zstd compress error: {e}")))
        }
        _ => {
            let mut enc = flate2::write::ZlibEncoder::new(
                Vec::with_capacity(raw.len() / 2 + 16),
                flate2::Compression::new(clamped_lvl),
            );
            enc.write_all(raw)?;
            enc.finish().map_err(VpkError::from)
        }
    }
}

fn f16_bits_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1F) as i32;
    let frac = (bits & 0x3FF) as f32 / 1024.0;
    let val = if exp == 0 {
        frac * (2.0f32).powi(-14)
    } else if exp == 31 {
        1.0
    } else {
        (1.0 + frac) * (2.0f32).powi(exp - 15)
    };
    if sign != 0 { -val } else { val }
}

fn synthesize_spheremap_rgba8888(cube_faces: &[&[u8]; 6], w: u32, h: u32) -> Vec<u8> {
    let w = w.max(1);
    let h = h.max(1);
    let mut avg = [0u32; 3];
    let n_px = (w as usize) * (h as usize);
    for px in cube_faces[4].chunks_exact(4).take(n_px) {
        avg[0] += px[0] as u32;
        avg[1] += px[1] as u32;
        avg[2] += px[2] as u32;
    }
    let avg_rgb = [
        (avg[0] / n_px.max(1) as u32) as u8,
        (avg[1] / n_px.max(1) as u32) as u8,
        (avg[2] / n_px.max(1) as u32) as u8,
    ];
    let sample_face = |face_idx: usize, u: f32, v: f32| -> [u8; 4] {
        let sx = ((u.clamp(0.0, 1.0)) * (w as f32 - 1.0)).round() as usize;
        let sy = ((v.clamp(0.0, 1.0)) * (h as f32 - 1.0)).round() as usize;
        let off = (sy * w as usize + sx) * 4;
        let f = cube_faces[face_idx];
        if off + 4 <= f.len() {
            [f[off], f[off + 1], f[off + 2], f[off + 3]]
        } else {
            [avg_rgb[0], avg_rgb[1], avg_rgb[2], 255]
        }
    };
    let mut out = vec![255u8; n_px * 4];
    for y in 0..h {
        let t = ((y as f32 + 0.5) / h as f32 - 0.5) * 2.0;
        for x in 0..w {
            let s = ((x as f32 + 0.5) / w as f32 - 0.5) * 2.0;
            let r2 = s * s + t * t;
            let dst_off = ((y * w + x) as usize) * 4;
            if r2 >= 1.0 {
                out[dst_off] = avg_rgb[0];
                out[dst_off + 1] = avg_rgb[1];
                out[dst_off + 2] = avg_rgb[2];
                out[dst_off + 3] = 255;
                continue;
            }
            let nz = (1.0 - r2).sqrt();
            let nx = s;
            let ny = -t;
            // Reflection of V=(0,0,1) around N=(nx,ny,nz)
            let rx = 2.0 * nz * nx;
            let ry = 2.0 * nz * ny;
            let rz = 2.0 * nz * nz - 1.0;
            let (ax, ay, az) = (rx.abs(), ry.abs(), rz.abs());
            let px = if ax >= ay && ax >= az {
                if rx > 0.0 {
                    sample_face(0, 0.5 * (1.0 - rz / ax), 0.5 * (1.0 - ry / ax))
                } else {
                    sample_face(1, 0.5 * (1.0 + rz / ax), 0.5 * (1.0 - ry / ax))
                }
            } else if ay >= ax && ay >= az {
                if ry > 0.0 {
                    sample_face(2, 0.5 * (1.0 + rx / ay), 0.5 * (1.0 + rz / ay))
                } else {
                    sample_face(3, 0.5 * (1.0 + rx / ay), 0.5 * (1.0 - rz / ay))
                }
            } else if rz > 0.0 {
                sample_face(4, 0.5 * (1.0 + rx / az.max(1e-5)), 0.5 * (1.0 - ry / az.max(1e-5)))
            } else {
                sample_face(5, 0.5 * (1.0 - rx / az.max(1e-5)), 0.5 * (1.0 - ry / az.max(1e-5)))
            };
            out[dst_off..dst_off + 4].copy_from_slice(&px);
        }
    }
    out
}

fn f32_to_f16_bits(value: f32) -> u16 {
    let x = value.to_bits();
    let sign = ((x >> 16) & 0x8000) as u16;
    let exp_bits = (x >> 23) & 0xFF;
    let mant = x & 0x7F_FFFF;
    if exp_bits == 0xFF {
        return sign | 0x7C00 | if mant != 0 { 0x0200 } else { 0 };
    }
    let exp = (exp_bits as i32) - 127 + 15;
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (mant | 0x80_0000) >> (14 - exp);
        return sign | ((m as u16) & 0x03FF);
    }
    if exp >= 31 {
        return sign | 0x7BFF;
    }
    sign | ((exp as u16) << 10) | (((mant + 0x1000) >> 13) as u16)
}

fn eval_extended_mip_weight(ax: f32, filter: MipmapFilter) -> f32 {
    use std::f32::consts::PI;
    let sinc = |x: f32| -> f32 {
        if x < 1e-5 { 1.0 } else { let px = PI * x; px.sin() / px }
    };
    let jinc = |x: f32| -> f32 {
        if x < 1e-5 {
            return 1.0;
        }
        let u = (PI * x) as f64;
        let mut sum = 0.5 * u;
        let mut term = sum;
        for k in 1..=14 {
            term *= -(u * u) / (4.0 * (k as f64) * ((k + 1) as f64));
            sum += term;
        }
        ((sum * 2.0) / u) as f32
    };
    match filter {
        MipmapFilter::Sinc => if ax < 3.0 { sinc(ax) } else { 0.0 },
        MipmapFilter::Bessel => if ax < 3.2383 { jinc(ax) * (0.5 + 0.5 * (PI * ax / 3.2383).cos()) } else { 0.0 },
        MipmapFilter::Hanning => if ax < 3.0 { sinc(ax) * (0.5 + 0.5 * (PI * ax / 3.0).cos()) } else { 0.0 },
        MipmapFilter::Hamming => if ax < 3.0 { sinc(ax) * (0.54 + 0.46 * (PI * ax / 3.0).cos()) } else { 0.0 },
        MipmapFilter::Blackman => {
            if ax < 3.0 {
                sinc(ax) * (0.42 + 0.5 * (PI * ax / 3.0).cos() + 0.08 * (2.0 * PI * ax / 3.0).cos())
            } else {
                0.0
            }
        }
        MipmapFilter::Nice => if ax < 3.0 { sinc(ax) * sinc(ax / 3.0) } else { 0.0 },
        _ => if ax < 1.0 { 1.0 - ax } else { 0.0 },
    }
}

fn resize_extended_filter_rust(
    src: &[u8],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    filter: MipmapFilter,
    srgb: bool,
) -> Vec<u8> {
    let swi = sw.max(1) as usize;
    let shi = sh.max(1) as usize;
    let dwi = dw.max(1) as usize;
    let dhi = dh.max(1) as usize;
    if src.len() < swi * shi * 4 {
        return vec![0u8; dwi * dhi * 4];
    }
    let support = if filter == MipmapFilter::Bessel { 3.2383f32 } else { 3.0f32 };
    let to_work = |v: u8, is_alpha: bool| -> f32 {
        let f = v as f32 / 255.0;
        if srgb && !is_alpha { f.powf(2.2) } else { f }
    };
    let from_work = |v: f32, is_alpha: bool| -> u8 {
        let c = v.clamp(0.0, 1.0);
        let o = if srgb && !is_alpha { c.powf(1.0 / 2.2) } else { c };
        (o * 255.0 + 0.5).clamp(0.0, 255.0) as u8
    };

    let mut src_f = vec![0.0f32; swi * shi * 4];
    for i in 0..swi * shi {
        for c in 0..4 {
            src_f[i * 4 + c] = to_work(src[i * 4 + c], c == 3);
        }
    }

    let mut tmp = vec![0.0f32; dwi * shi * 4];
    let sx_scale = (swi as f32 / dwi as f32).max(1.0);
    let rx = support * sx_scale;
    for y in 0..shi {
        for dx in 0..dwi {
            let center = (dx as f32 + 0.5) * (swi as f32 / dwi as f32) - 0.5;
            let lo = (center - rx).floor() as isize;
            let hi = (center + rx).ceil() as isize;
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            for sx in lo..=hi {
                let cx = sx.clamp(0, swi as isize - 1) as usize;
                let w = eval_extended_mip_weight(((sx as f32 - center) / sx_scale).abs(), filter);
                let idx = (y * swi + cx) * 4;
                for c in 0..4 {
                    acc[c] += src_f[idx + c] * w;
                }
                wsum += w;
            }
            let out_idx = (y * dwi + dx) * 4;
            let inv = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
            for c in 0..4 {
                tmp[out_idx + c] = acc[c] * inv;
            }
        }
    }

    let mut out = vec![0u8; dwi * dhi * 4];
    let sy_scale = (shi as f32 / dhi as f32).max(1.0);
    let ry = support * sy_scale;
    for dy in 0..dhi {
        let center = (dy as f32 + 0.5) * (shi as f32 / dhi as f32) - 0.5;
        let lo = (center - ry).floor() as isize;
        let hi = (center + ry).ceil() as isize;
        for dx in 0..dwi {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            for sy in lo..=hi {
                let cy = sy.clamp(0, shi as isize - 1) as usize;
                let w = eval_extended_mip_weight(((sy as f32 - center) / sy_scale).abs(), filter);
                let idx = (cy * dwi + dx) * 4;
                for c in 0..4 {
                    acc[c] += tmp[idx + c] * w;
                }
                wsum += w;
            }
            let out_idx = (dy * dwi + dx) * 4;
            let inv = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
            for c in 0..4 {
                out[out_idx + c] = from_work(acc[c] * inv, c == 3);
            }
        }
    }
    out
}

fn encode_bc4_scalar_block_rust(vals: &[u8; 16]) -> [u8; 8] {
    let mut min_v = 255u8;
    let mut max_v = 0u8;
    for &v in vals {
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    let mut out = [0u8; 8];
    if max_v == min_v {
        out[0] = max_v;
        out[1] = min_v;
        return out;
    }
    out[0] = max_v;
    out[1] = min_v;
    let mut palette = [0u8; 8];
    palette[0] = max_v;
    palette[1] = min_v;
    for i in 2..8u32 {
        palette[i as usize] = (((8 - i) * max_v as u32 + (i - 1) * min_v as u32 + 3) / 7) as u8;
    }
    let mut bits: u64 = 0;
    for (idx, &v) in vals.iter().enumerate() {
        let mut best_i = 0usize;
        let mut best_err = i32::MAX;
        for (pi, &pv) in palette.iter().enumerate() {
            let err = (v as i32 - pv as i32).abs();
            if err < best_err {
                best_err = err;
                best_i = pi;
            }
        }
        bits |= (best_i as u64) << (idx * 3);
    }
    for j in 0..6 {
        out[2 + j] = ((bits >> (j * 8)) & 0xFF) as u8;
    }
    out
}

fn encode_ati1n_rust(w: u32, h: u32, src_rgba: &[u8]) -> Vec<u8> {
    let bw = (w.max(1) as usize).div_ceil(4);
    let bh = (h.max(1) as usize).div_ceil(4);
    let mut out = vec![0u8; bw * bh * 8];
    let wi = w.max(1) as usize;
    let hi = h.max(1) as usize;
    for by in 0..bh {
        for bx in 0..bw {
            let mut vals = [0u8; 16];
            for py in 0..4 {
                let sy = (by * 4 + py).min(hi - 1);
                for px in 0..4 {
                    let sx = (bx * 4 + px).min(wi - 1);
                    vals[py * 4 + px] = src_rgba[(sy * wi + sx) * 4];
                }
            }
            let blk = encode_bc4_scalar_block_rust(&vals);
            let dst = (by * bw + bx) * 8;
            out[dst..dst + 8].copy_from_slice(&blk);
        }
    }
    out
}

fn encode_ati2n_rust(w: u32, h: u32, src_rgba: &[u8]) -> Vec<u8> {
    let bw = (w.max(1) as usize).div_ceil(4);
    let bh = (h.max(1) as usize).div_ceil(4);
    let mut out = vec![0u8; bw * bh * 16];
    let wi = w.max(1) as usize;
    let hi = h.max(1) as usize;
    for by in 0..bh {
        for bx in 0..bw {
            let mut rvals = [0u8; 16];
            let mut gvals = [0u8; 16];
            for py in 0..4 {
                let sy = (by * 4 + py).min(hi - 1);
                for px in 0..4 {
                    let sx = (bx * 4 + px).min(wi - 1);
                    let idx = (sy * wi + sx) * 4;
                    rvals[py * 4 + px] = src_rgba[idx];
                    gvals[py * 4 + px] = src_rgba[idx + 1];
                }
            }
            let dst = (by * bw + bx) * 16;
            out[dst..dst + 8].copy_from_slice(&encode_bc4_scalar_block_rust(&rvals));
            out[dst + 8..dst + 16].copy_from_slice(&encode_bc4_scalar_block_rust(&gvals));
        }
    }
    out
}

fn encode_extended_uncompressed_rust(fmt: ImageFormat, n: usize, src: &[u8]) -> Option<Vec<u8>> {
    if src.len() < n * 4 {
        return None;
    }
    match fmt {
        ImageFormat::P8 => Some(src.chunks_exact(4).take(n).map(|s| s[0]).collect()),
        ImageFormat::Uvwq8888 | ImageFormat::Uvlx8888 => Some(src[..n * 4].to_vec()),
        ImageFormat::Rgba16161616f => {
            let mut out = Vec::with_capacity(n * 8);
            for s in src.chunks_exact(4).take(n) {
                for &c in s {
                    out.extend_from_slice(&f32_to_f16_bits(c as f32 / 255.0).to_le_bytes());
                }
            }
            Some(out)
        }
        ImageFormat::Rgba16161616 => {
            let mut out = Vec::with_capacity(n * 8);
            for s in src.chunks_exact(4).take(n) {
                for &c in s {
                    out.push(c);
                    out.push(c);
                }
            }
            Some(out)
        }
        ImageFormat::R32f => {
            let mut out = Vec::with_capacity(n * 4);
            for s in src.chunks_exact(4).take(n) {
                out.extend_from_slice(&(s[0] as f32 / 255.0).to_le_bytes());
            }
            Some(out)
        }
        ImageFormat::Rgb323232f => {
            let mut out = Vec::with_capacity(n * 12);
            for s in src.chunks_exact(4).take(n) {
                for &c in &s[..3] {
                    out.extend_from_slice(&(c as f32 / 255.0).to_le_bytes());
                }
            }
            Some(out)
        }
        ImageFormat::Rgba32323232f => {
            let mut out = Vec::with_capacity(n * 16);
            for s in src.chunks_exact(4).take(n) {
                for &c in s {
                    out.extend_from_slice(&(c as f32 / 255.0).to_le_bytes());
                }
            }
            Some(out)
        }
        ImageFormat::Rg1616f => {
            let mut out = Vec::with_capacity(n * 4);
            for s in src.chunks_exact(4).take(n) {
                out.extend_from_slice(&f32_to_f16_bits(s[0] as f32 / 255.0).to_le_bytes());
                out.extend_from_slice(&f32_to_f16_bits(s[1] as f32 / 255.0).to_le_bytes());
            }
            Some(out)
        }
        ImageFormat::Rg3232f => {
            let mut out = Vec::with_capacity(n * 8);
            for s in src.chunks_exact(4).take(n) {
                out.extend_from_slice(&(s[0] as f32 / 255.0).to_le_bytes());
                out.extend_from_slice(&(s[1] as f32 / 255.0).to_le_bytes());
            }
            Some(out)
        }
        ImageFormat::Rgba1010102 | ImageFormat::Bgra1010102 => {
            let is_bgra = fmt == ImageFormat::Bgra1010102;
            let mut out = Vec::with_capacity(n * 4);
            for s in src.chunks_exact(4).take(n) {
                let c0 = ((if is_bgra { s[2] } else { s[0] }) as u32 * 1023 + 127) / 255;
                let c1 = (s[1] as u32 * 1023 + 127) / 255;
                let c2 = ((if is_bgra { s[0] } else { s[2] }) as u32 * 1023 + 127) / 255;
                let a = (s[3] as u32 + 42) / 85;
                let packed = (c0 & 0x3FF) | ((c1 & 0x3FF) << 10) | ((c2 & 0x3FF) << 20) | ((a & 0x3) << 30);
                out.extend_from_slice(&packed.to_le_bytes());
            }
            Some(out)
        }
        ImageFormat::R16f => {
            let mut out = Vec::with_capacity(n * 2);
            for s in src.chunks_exact(4).take(n) {
                out.extend_from_slice(&f32_to_f16_bits(s[0] as f32 / 255.0).to_le_bytes());
            }
            Some(out)
        }
        _ => None,
    }
}

fn decode_extended_uncompressed_rust(fmt: ImageFormat, n: usize, src: &[u8]) -> Option<Vec<u8>> {
    let f32_u8 = |chunk: &[u8]| -> u8 {
        let f = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let v = if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 };
        (v * 255.0 + 0.5) as u8
    };
    let f16_u8 = |chunk: &[u8]| -> u8 {
        let bits = u16::from_le_bytes([chunk[0], chunk[1]]);
        (f16_bits_to_f32(bits).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    };
    match fmt {
        ImageFormat::P8 => {
            if src.len() < n { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for &b in &src[..n] { out.extend_from_slice(&[b, b, b, 255]); }
            Some(out)
        }
        ImageFormat::R32f => {
            if src.len() < n * 4 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(4).take(n) { let v = f32_u8(c); out.extend_from_slice(&[v, v, v, 255]); }
            Some(out)
        }
        ImageFormat::Rgb323232f => {
            if src.len() < n * 12 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(12).take(n) {
                out.extend_from_slice(&[f32_u8(&c[0..4]), f32_u8(&c[4..8]), f32_u8(&c[8..12]), 255]);
            }
            Some(out)
        }
        ImageFormat::Rgba32323232f => {
            if src.len() < n * 16 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(16).take(n) {
                out.extend_from_slice(&[f32_u8(&c[0..4]), f32_u8(&c[4..8]), f32_u8(&c[8..12]), f32_u8(&c[12..16])]);
            }
            Some(out)
        }
        ImageFormat::Rg1616f => {
            if src.len() < n * 4 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(4).take(n) {
                out.extend_from_slice(&[f16_u8(&c[0..2]), f16_u8(&c[2..4]), 0, 255]);
            }
            Some(out)
        }
        ImageFormat::Rg3232f => {
            if src.len() < n * 8 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(8).take(n) {
                out.extend_from_slice(&[f32_u8(&c[0..4]), f32_u8(&c[4..8]), 0, 255]);
            }
            Some(out)
        }
        ImageFormat::Rgba1010102 | ImageFormat::Bgra1010102 => {
            if src.len() < n * 4 { return None; }
            let is_bgra = fmt == ImageFormat::Bgra1010102;
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(4).take(n) {
                let v = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                let c0 = (((v & 0x3FF) * 255 + 511) / 1023) as u8;
                let c1 = ((((v >> 10) & 0x3FF) * 255 + 511) / 1023) as u8;
                let c2 = ((((v >> 20) & 0x3FF) * 255 + 511) / 1023) as u8;
                let a = (((v >> 30) & 0x3) * 85) as u8;
                out.extend_from_slice(&[if is_bgra { c2 } else { c0 }, c1, if is_bgra { c0 } else { c2 }, a]);
            }
            Some(out)
        }
        ImageFormat::R16f => {
            if src.len() < n * 2 { return None; }
            let mut out = Vec::with_capacity(n * 4);
            for c in src.chunks_exact(2).take(n) { let v = f16_u8(c); out.extend_from_slice(&[v, v, v, 255]); }
            Some(out)
        }
        _ => None,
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
    if matches!(
        filter,
        MipmapFilter::Sinc
            | MipmapFilter::Bessel
            | MipmapFilter::Hanning
            | MipmapFilter::Hamming
            | MipmapFilter::Blackman
            | MipmapFilter::Nice
    ) {
        return resize_extended_filter_rust(src, sw, sh, dw, dh, filter, srgb);
    }
    crate::cpp_bridge::resize_rgba8888(src, sw.max(1), sh.max(1), dw.max(1), dh.max(1), mip_filter_id(filter), srgb)
}

pub fn encode_rgba8888_to_format(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    if let Some(encoded) = encode_extended_uncompressed_rust(fmt, pixel_count, src) {
        return Ok(encoded);
    }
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
        ImageFormat::Ati1n | ImageFormat::Bc4 => Ok(encode_ati1n_rust(w, h, src)),
        ImageFormat::Ati2n | ImageFormat::Bc5 => Ok(encode_ati2n_rust(w, h, src)),
        ImageFormat::Bc7 => {
            let view = texture_compressor::ImageView::rgba8(src, w.max(1), h.max(1), (w.max(1) as usize) * 4)
                .map_err(|e| VpkError::InvalidFormat(format!("BC7 view error: {e}")))?;
            let settings = texture_compressor::Settings::new(
                texture_compressor::Format::Bc7,
                texture_compressor::Effort::Balanced,
            )
            .with_alpha(texture_compressor::AlphaPolicy::Opaque);
            texture_compressor::encode(view, &settings)
                .map_err(|e| VpkError::InvalidFormat(format!("BC7 encode error: {e}")))
        }
        ImageFormat::Bc6h | ImageFormat::Bc6hUnsigned => {
            let mut rgb = Vec::with_capacity(pixel_count * 3);
            for px in src.chunks_exact(4).take(pixel_count) {
                rgb.push((px[0] as f32 / 255.0).powf(2.2));
                rgb.push((px[1] as f32 / 255.0).powf(2.2));
                rgb.push((px[2] as f32 / 255.0).powf(2.2));
            }
            let view = texture_compressor::HdrImageView::rgb_f32(&rgb, w.max(1), h.max(1), (w.max(1) as usize) * 3)
                .map_err(|e| VpkError::InvalidFormat(format!("BC6H HDR view error: {e}")))?;
            let tc_fmt = if fmt == ImageFormat::Bc6hUnsigned {
                texture_compressor::Format::Bc6hUf16
            } else {
                texture_compressor::Format::Bc6hSf16
            };
            let settings = texture_compressor::Settings::new(tc_fmt, texture_compressor::Effort::Balanced);
            texture_compressor::encode_hdr(view, &settings)
                .map_err(|e| VpkError::InvalidFormat(format!("BC6H encode error: {e}")))
        }
        _ => Err(VpkError::Unsupported(format!(
            "Encoding to VTF format {} is not supported",
            fmt.name()
        ))),
    }
}

pub fn decode_format_to_rgba8888(fmt: ImageFormat, w: u32, h: u32, src: &[u8]) -> Result<Vec<u8>> {
    let pixel_count = (w as usize) * (h as usize);
    if let Some(decoded) = decode_extended_uncompressed_rust(fmt, pixel_count, src) {
        return Ok(decoded);
    }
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
        ImageFormat::Ati1n | ImageFormat::Bc4 => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Ati1n)),
        ImageFormat::Ati2n | ImageFormat::Bc5 => Ok(crate::cpp_bridge::dxt_decode_to_rgba8888(w, h, src, crate::cpp_bridge::DxtCodecMode::Ati2n)),
        ImageFormat::Bc7 => {
            texture_compressor::decode(src, texture_compressor::DecodeFormat::Bc7, w.max(1), h.max(1))
                .map_err(|e| VpkError::InvalidFormat(format!("BC7 decode error: {e}")))
        }
        ImageFormat::Bc6h | ImageFormat::Bc6hUnsigned => {
            let df = if fmt == ImageFormat::Bc6hUnsigned {
                texture_compressor::DecodeFormat::Bc6hUf16
            } else {
                texture_compressor::DecodeFormat::Bc6hSf16
            };
            let halves = texture_compressor::decode_hdr(src, df, w.max(1), h.max(1))
                .map_err(|e| VpkError::InvalidFormat(format!("BC6H decode error: {e}")))?;
            let mut out = Vec::with_capacity(pixel_count * 4);
            for rgb16 in halves.chunks_exact(3) {
                for &hb in rgb16 {
                    let lin = f16_bits_to_f32(hb).max(0.0);
                    let tm = (lin / (1.0 + lin)).powf(1.0 / 2.2);
                    out.push((tm.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                }
                out.push(255);
            }
            Ok(out)
        }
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
