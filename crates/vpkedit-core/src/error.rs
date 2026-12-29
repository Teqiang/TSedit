use thiserror::Error;

#[derive(Debug, Error)]
pub enum VpkError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("Invalid or corrupt file format: {0}")]
    InvalidFormat(String),

    #[error("Unsupported format or feature: {0}")]
    Unsupported(String),

    #[error("Entry not found: {0}")]
    NotFound(String),

    #[error("Pack file is read-only")]
    ReadOnly,

    #[error("Decryption required or failed: {0}")]
    Decryption(String),

    #[error("Cryptographic error: {0}")]
    Crypto(String),
}

pub type Result<T> = std::result::Result<T, VpkError>;
