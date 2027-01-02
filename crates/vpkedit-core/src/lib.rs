#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit supports Windows (7/10/11) and Linux.");

pub mod addoninfo;
pub mod bsp;
pub mod cpp_bridge;
pub mod dmx;
pub mod error;
pub mod kv1;
pub mod mdl;
pub mod mdl_decompile;
pub mod pack;
pub mod steam;
pub mod vcrypt;
pub mod vtf;

pub use error::{Result, VpkError};
pub use pack::{
    archive_ops, openable_extensions, Attribute, BakeOptions, CompressionType, Entry,
    EntryOptions, PackFile, PackFileKind, VPK_DEFAULT_CHUNK_SIZE, VPK_DIR_INDEX,
    VPK_MAX_PRELOAD_BYTES,
};

pub fn crc32_hash(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}
