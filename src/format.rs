/// KRSON v2 wire format constants

pub const MAGIC0: u8 = 0x4B; // 'K'
pub const MAGIC1: u8 = 0x52; // 'R'
pub const VERSION: u8 = 0x02;

/// Type codes
pub mod tc {
    pub const NULL:        u8 = 0x00;
    pub const BOOL_FALSE:  u8 = 0x01;
    pub const BOOL_TRUE:   u8 = 0x02;
    pub const INT8:        u8 = 0x10;
    pub const INT16:       u8 = 0x11;
    pub const INT32:       u8 = 0x12;
    pub const INT64:       u8 = 0x13;
    pub const UINT8:       u8 = 0x14;
    pub const UINT16:      u8 = 0x15;
    pub const UINT32:      u8 = 0x16;
    pub const UINT64:      u8 = 0x17;
    pub const VARINT:      u8 = 0x18; // NEW v2: 1-5 byte variable int
    pub const VARINT_NEG:  u8 = 0x19; // NEW v2: negative varint
    pub const FLOAT32:     u8 = 0x20;
    pub const FLOAT64:     u8 = 0x21;
    pub const STRING:      u8 = 0x30;
    pub const BYTES:       u8 = 0x31;
    pub const STRING_REF:  u8 = 0x32; // NEW v2: index into string table
    pub const TIMESTAMP:   u8 = 0x40;
    pub const DATE:        u8 = 0x41;
    pub const ARRAY:       u8 = 0x50;
    pub const MAP:         u8 = 0x51;
    pub const UNION:       u8 = 0x52;
    pub const COLUMNAR:    u8 = 0x53; // NEW v2: analytics columnar mode
    pub const MIXED:       u8 = 0xFF;
}

/// Header flags
pub mod flag {
    pub const HAS_SCHEMA:      u8 = 1 << 0;
    pub const HAS_CHECKSUM:    u8 = 1 << 1;
    pub const LITTLE_ENDIAN:   u8 = 1 << 2;
    pub const HAS_STRING_TABLE:u8 = 1 << 3; // NEW v2
    pub const HAS_SCHEMA_ID:   u8 = 1 << 4; // NEW v2
    pub const LARGE_PAYLOAD:   u8 = 1 << 5;
}

/// Limits — security
pub const MAX_NESTING_DEPTH:  usize = 32;
pub const MAX_ARRAY_ELEMENTS: usize = 10_000_000;
pub const MAX_STRING_LEN:     usize = 64 * 1024 * 1024; // 64MB
pub const MAX_STRING_TABLE:   usize = 65535;
pub const MAX_VARINT_BYTES:   usize = 5;
pub const MAX_FIELDS:         usize = 65535;
