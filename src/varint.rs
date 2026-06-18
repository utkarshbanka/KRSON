//! VarInt encoding — 1 byte for values 0-127, 2 bytes for 128-16383, etc.
//! Same algorithm as Protobuf / LEB128.
//! Security: max 5 bytes enforced — rejects "varint bombs".

use crate::error::{KrsonError, Result};
use crate::format::MAX_VARINT_BYTES;

/// Encode a u64 as VarInt into `out`. Returns bytes written (1-5).
#[inline]
pub fn encode_u64(mut value: u64, out: &mut Vec<u8>) -> usize {
    let mut written = 0;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80; // more bytes follow
        }
        out.push(byte);
        written += 1;
        if value == 0 {
            break;
        }
    }
    written
}

/// Encode a signed i64 using zigzag then VarInt.
/// Zigzag: 0→0, -1→1, 1→2, -2→3, 2→4 ...
/// This keeps small negative numbers small too.
#[inline]
pub fn encode_i64(value: i64, out: &mut Vec<u8>) -> usize {
    let zigzag = ((value << 1) ^ (value >> 63)) as u64;
    encode_u64(zigzag, out)
}

/// Decode VarInt from buf at pos. Returns (value, bytes_consumed).
#[inline]
pub fn decode_u64(buf: &[u8], pos: usize) -> Result<(u64, usize)> {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    let mut i = 0;

    loop {
        if pos + i >= buf.len() {
            return Err(KrsonError::BufferTooShort { needed: pos + i + 1, got: buf.len() });
        }
        if i >= MAX_VARINT_BYTES {
            return Err(KrsonError::VarIntTooLong);
        }

        let byte = buf[pos + i];
        value |= ((byte & 0x7F) as u64) << shift;
        i += 1;

        if byte & 0x80 == 0 {
            // Last byte
            break;
        }
        shift += 7;
    }

    Ok((value, i))
}

/// Decode signed VarInt (zigzag) from buf at pos.
#[inline]
pub fn decode_i64(buf: &[u8], pos: usize) -> Result<(i64, usize)> {
    let (zigzag, n) = decode_u64(buf, pos)?;
    let value = ((zigzag >> 1) as i64) ^ (-((zigzag & 1) as i64));
    Ok((value, n))
}

/// How many bytes will this u64 need as VarInt?
#[inline]
pub fn varint_len(value: u64) -> usize {
    if value < 128 { 1 }
    else if value < 16384 { 2 }
    else if value < 2097152 { 3 }
    else if value < 268435456 { 4 }
    else { 5 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_small() {
        for v in [0u64, 1, 63, 127, 128, 255, 1000, 16383, 16384, u32::MAX as u64] {
            let mut buf = Vec::new();
            let written = encode_u64(v, &mut buf);
            let (decoded, read) = decode_u64(&buf, 0).unwrap();
            assert_eq!(v, decoded, "value={v}");
            assert_eq!(written, read);
        }
    }

    #[test]
    fn test_roundtrip_signed() {
        for v in [0i64, 1, -1, 127, -128, 1000, -1000, i32::MAX as i64, i32::MIN as i64] {
            let mut buf = Vec::new();
            encode_i64(v, &mut buf);
            let (decoded, _) = decode_i64(&buf, 0).unwrap();
            assert_eq!(v, decoded, "value={v}");
        }
    }

    #[test]
    fn test_size_27() {
        let mut buf = Vec::new();
        let n = encode_u64(27, &mut buf);
        assert_eq!(n, 1); // age=27 fits in 1 byte!
        assert_eq!(buf, vec![27]);
    }

    #[test]
    fn test_varint_bomb_rejected() {
        // 6 bytes all with continuation bit — should fail
        let bomb = vec![0x80u8; 6];
        let result = decode_u64(&bomb, 0);
        assert!(result.is_err());
    }
}
