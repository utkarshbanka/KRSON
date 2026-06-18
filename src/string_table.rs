//! String Table — shared pool of strings for deduplication.
//! Strings stored once; fields reference by u16 index.
//! Huge win for repeated strings (country, status, role, etc.)

use crate::error::{KrsonError, Result};
use crate::format::MAX_STRING_TABLE;
use std::collections::HashMap;

/// Builder for encoding — tracks strings seen so far.
#[derive(Default)]
pub struct StringTableBuilder {
    strings: Vec<String>,
    index:   HashMap<String, u16>,
}

impl StringTableBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert string — returns existing index if already present.
    pub fn insert(&mut self, s: &str) -> Result<u16> {
        if let Some(&idx) = self.index.get(s) {
            return Ok(idx);
        }
        if self.strings.len() >= MAX_STRING_TABLE {
            return Err(KrsonError::StringTableOverflow);
        }
        let idx = self.strings.len() as u16;
        self.strings.push(s.to_string());
        self.index.insert(s.to_string(), idx);
        Ok(idx)
    }

    /// Should we use a string ref for this string?
    /// Only beneficial if the string appears more than once OR is long.
    pub fn should_ref(&self, s: &str) -> bool {
        self.index.contains_key(s)
    }

    /// Serialize string table into binary.
    /// Layout: [count: u16][entry0: u32_len + bytes][entry1]...
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.strings.len() * 16);
        let count = self.strings.len() as u16;
        out.extend_from_slice(&count.to_le_bytes());
        for s in &self.strings {
            let b = s.as_bytes();
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            out.extend_from_slice(b);
        }
        out
    }

    pub fn len(&self) -> usize { self.strings.len() }
    pub fn is_empty(&self) -> bool { self.strings.is_empty() }
}

/// Reader for decoding — holds references into the buffer.
pub struct StringTable<'a> {
    strings: Vec<&'a str>,
}

impl<'a> StringTable<'a> {
    /// Parse string table from buffer at `pos`. Returns (table, bytes_consumed).
    pub fn parse(buf: &'a [u8], pos: usize) -> Result<(Self, usize)> {
        if pos + 2 > buf.len() {
            return Err(KrsonError::BufferTooShort { needed: pos + 2, got: buf.len() });
        }
        let count = u16::from_le_bytes([buf[pos], buf[pos + 1]]) as usize;
        let mut cursor = pos + 2;
        let mut strings = Vec::with_capacity(count);

        for _ in 0..count {
            if cursor + 4 > buf.len() {
                return Err(KrsonError::SchemaTruncated);
            }
            let len = u32::from_le_bytes(buf[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            if cursor + len > buf.len() {
                return Err(KrsonError::OutOfBounds { pos: cursor, len, buf_len: buf.len() });
            }
            let s = std::str::from_utf8(&buf[cursor..cursor + len])
                .map_err(|_| KrsonError::InvalidUtf8)?;
            strings.push(s);
            cursor += len;
        }

        Ok((Self { strings }, cursor - pos))
    }

    /// Get string by index — O(1).
    #[inline]
    pub fn get(&self, idx: u16) -> Result<&'a str> {
        self.strings.get(idx as usize)
            .copied()
            .ok_or_else(|| KrsonError::FieldNotFound(format!("string_ref[{idx}]")))
    }

    pub fn len(&self) -> usize { self.strings.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dedup() {
        let mut tb = StringTableBuilder::new();
        let i0 = tb.insert("India").unwrap();
        let i1 = tb.insert("Admin").unwrap();
        let i2 = tb.insert("India").unwrap(); // duplicate
        assert_eq!(i0, 0);
        assert_eq!(i1, 1);
        assert_eq!(i2, 0); // same index returned
        assert_eq!(tb.len(), 2);
    }

    #[test]
    fn test_serialize_parse_roundtrip() {
        let mut tb = StringTableBuilder::new();
        tb.insert("India").unwrap();
        tb.insert("Admin").unwrap();
        tb.insert("User").unwrap();

        let bytes = tb.serialize();
        let (reader, _) = StringTable::parse(&bytes, 0).unwrap();
        assert_eq!(reader.get(0).unwrap(), "India");
        assert_eq!(reader.get(1).unwrap(), "Admin");
        assert_eq!(reader.get(2).unwrap(), "User");
    }
}
