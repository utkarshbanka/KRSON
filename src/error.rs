use thiserror::Error;

#[derive(Debug, Error)]
pub enum KrsonError {
    #[error("invalid magic bytes: expected KR (0x4B 0x52), got 0x{0:02X} 0x{1:02X}")]
    InvalidMagic(u8, u8),

    #[error("buffer too short: need {needed} bytes, got {got}")]
    BufferTooShort { needed: usize, got: usize },

    #[error("read out of bounds at pos={pos}, len={len}, buf_len={buf_len}")]
    OutOfBounds { pos: usize, len: usize, buf_len: usize },

    #[error("unknown type code: 0x{0:02X}")]
    UnknownType(u8),

    #[error("invalid UTF-8 in string field")]
    InvalidUtf8,

    #[error("schema table truncated")]
    SchemaTruncated,

    #[error("schema not found: id={0}")]
    SchemaNotFound(u32),

    #[error("field not found: '{0}'")]
    FieldNotFound(String),

    #[error("nesting too deep (max {0} levels)")]
    NestingTooDeep(usize),

    #[error("array too large: {0} elements (max 10M)")]
    ArrayTooLarge(usize),

    #[error("string too large: {0} bytes (max 64MB)")]
    StringTooLarge(usize),

    #[error("varint too long (max 5 bytes)")]
    VarIntTooLong,

    #[error("string table overflow: max 65535 entries")]
    StringTableOverflow,

    #[error("unsupported value: {0}")]
    UnsupportedValue(String),

    #[error("checksum mismatch: expected {expected:#010X}, got {got:#010X}")]
    ChecksumMismatch { expected: u32, got: u32 },
}

pub type Result<T> = std::result::Result<T, KrsonError>;
