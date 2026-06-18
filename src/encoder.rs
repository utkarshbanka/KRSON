//! KRSON v2 Encoder
//! Supports: schemaless, schema-first, string table, varint

use crate::error::{KrsonError, Result};
use crate::format::{tc, flag, MAGIC0, MAGIC1, VERSION, MAX_NESTING_DEPTH};
use crate::schema::{Schema, FieldType};
use crate::string_table::StringTableBuilder;
use crate::value::KrsonValue;
use crate::varint;

// ─── Write helpers ────────────────────────────────────────────────────────────

#[inline]
fn write_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn write_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn write_i64(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn write_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn write_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}

// ─── Schemaless encode ────────────────────────────────────────────────────────

/// Encode any KrsonValue to binary (schemaless — type prefix included).
pub fn encode_value(value: &KrsonValue, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    if depth > MAX_NESTING_DEPTH {
        return Err(KrsonError::NestingTooDeep(MAX_NESTING_DEPTH));
    }
    match value {
        KrsonValue::Null       => out.push(tc::NULL),
        KrsonValue::Bool(b)    => out.push(if *b { tc::BOOL_TRUE } else { tc::BOOL_FALSE }),

        KrsonValue::Int32(v)   => { out.push(tc::INT32);   write_i32(out, *v); }
        KrsonValue::Int64(v)   => { out.push(tc::INT64);   write_i64(out, *v); }
        KrsonValue::VarInt(v)  => { out.push(tc::VARINT);  varint::encode_i64(*v, out); }

        KrsonValue::Float32(v) => { out.push(tc::FLOAT32); write_f32(out, *v); }
        KrsonValue::Float64(v) => { out.push(tc::FLOAT64); write_f64(out, *v); }

        KrsonValue::String(s) => {
            out.push(tc::STRING);
            let b = s.as_bytes();
            write_u32(out, b.len() as u32);
            out.extend_from_slice(b);
        }
        KrsonValue::Bytes(b) => {
            out.push(tc::BYTES);
            write_u32(out, b.len() as u32);
            out.extend_from_slice(b);
        }
        KrsonValue::Timestamp(v) => { out.push(tc::TIMESTAMP); write_i64(out, *v); }
        KrsonValue::Date(v)      => { out.push(tc::DATE);      write_i32(out, *v); }

        KrsonValue::Array(arr) => {
            out.push(tc::ARRAY);
            write_u32(out, arr.len() as u32);
            out.push(tc::MIXED); // schemaless arrays always mixed
            for item in arr {
                encode_value(item, out, depth + 1)?;
            }
        }
        KrsonValue::Map(fields) => {
            out.push(tc::MAP);
            write_u16(out, fields.len() as u16);
            for (k, v) in fields {
                let kb = k.as_bytes();
                out.push(kb.len() as u8);
                out.extend_from_slice(kb);
                encode_value(v, out, depth + 1)?;
            }
        }
    }
    Ok(())
}

/// Top-level schemaless encode — wraps value with KRSON header.
pub fn encode_schemaless(value: &KrsonValue) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(256);
    encode_value(value, &mut data, 0)?;

    let mut out = Vec::with_capacity(12 + data.len());
    out.push(MAGIC0);
    out.push(MAGIC1);
    out.push(VERSION);
    out.push(flag::LARGE_PAYLOAD);
    write_u32(&mut out, 0u32); // no schema table
    write_u32(&mut out, data.len() as u32);
    out.extend_from_slice(&data);
    Ok(out)
}

// ─── Schema-first encode ──────────────────────────────────────────────────────

/// Schema-first encode — values only, no field names, no type bytes for known fields.
/// This is the FASTEST path — produces smallest possible payload.
pub fn encode_with_schema(schema: &Schema, values: &[(String, KrsonValue)]) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(64);

    // Write schema_id (4 bytes) as payload header
    write_u32(&mut data, schema.id);

    // Write each field value in schema order — NO field names, NO type bytes
    for field_def in &schema.fields {
        let value = values.iter()
            .find(|(k, _)| k == &field_def.name)
            .map(|(_, v)| v);

        match value {
            Some(v) => encode_typed_value(v, field_def.field_type, &mut data, 0)?,
            None if field_def.optional => {} // optional missing field — skip
            None => return Err(KrsonError::FieldNotFound(field_def.name.clone())),
        }
    }

    // Minimal header: magic + version + flags (no schema table needed — schema_id is in data)
    let mut out = Vec::with_capacity(12 + data.len());
    out.push(MAGIC0);
    out.push(MAGIC1);
    out.push(VERSION);
    out.push(flag::HAS_SCHEMA_ID | flag::LITTLE_ENDIAN | flag::LARGE_PAYLOAD);
    write_u32(&mut out, 0u32); // schema table length = 0 (schema_id in data instead)
    write_u32(&mut out, data.len() as u32);
    out.extend_from_slice(&data);
    Ok(out)
}

/// Write a value knowing its type from schema — no type prefix needed.
fn encode_typed_value(value: &KrsonValue, ft: FieldType, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    if depth > MAX_NESTING_DEPTH {
        return Err(KrsonError::NestingTooDeep(MAX_NESTING_DEPTH));
    }
    match ft {
        FieldType::Bool => {
            let b = value.as_bool().ok_or_else(|| KrsonError::UnsupportedValue("expected bool".into()))?;
            out.push(if b { tc::BOOL_TRUE } else { tc::BOOL_FALSE });
        }
        FieldType::Int32 => {
            let v = value.as_i64().ok_or_else(|| KrsonError::UnsupportedValue("expected int".into()))? as i32;
            write_i32(out, v);
        }
        FieldType::Int64 => {
            let v = value.as_i64().ok_or_else(|| KrsonError::UnsupportedValue("expected int".into()))?;
            write_i64(out, v);
        }
        FieldType::VarInt => {
            // THE KEY OPTIMIZATION: age=27 → 1 byte instead of 4!
            let v = value.as_i64().ok_or_else(|| KrsonError::UnsupportedValue("expected int".into()))?;
            varint::encode_i64(v, out);
        }
        FieldType::Float32 => {
            let v = value.as_f64().ok_or_else(|| KrsonError::UnsupportedValue("expected float".into()))? as f32;
            write_f32(out, v);
        }
        FieldType::Float64 => {
            let v = value.as_f64().ok_or_else(|| KrsonError::UnsupportedValue("expected float".into()))?;
            write_f64(out, v);
        }
        FieldType::String => {
            let s = value.as_str().ok_or_else(|| KrsonError::UnsupportedValue("expected string".into()))?;
            let b = s.as_bytes();
            write_u32(out, b.len() as u32);
            out.extend_from_slice(b);
        }
        _ => {
            // For array/object/any — fall back to schemaless with type prefix
            encode_value(value, out, depth)?;
        }
    }
    Ok(())
}

// ─── With String Table ────────────────────────────────────────────────────────

/// Encode with string table — best for repeated strings.
pub fn encode_with_string_table(value: &KrsonValue) -> Result<Vec<u8>> {
    let mut str_table = StringTableBuilder::new();

    // First pass: collect all strings
    collect_strings(value, &mut str_table)?;

    // Second pass: encode with string refs
    let mut data = Vec::with_capacity(256);
    encode_value_with_refs(value, &mut data, &mut str_table, 0)?;

    let table_bytes = str_table.serialize();

    let mut out = Vec::with_capacity(12 + table_bytes.len() + data.len());
    out.push(MAGIC0);
    out.push(MAGIC1);
    out.push(VERSION);
    out.push(flag::HAS_STRING_TABLE | flag::LARGE_PAYLOAD | flag::LITTLE_ENDIAN);
    write_u32(&mut out, table_bytes.len() as u32);
    write_u32(&mut out, data.len() as u32);
    out.extend_from_slice(&table_bytes);
    out.extend_from_slice(&data);
    Ok(out)
}

fn collect_strings(value: &KrsonValue, tb: &mut StringTableBuilder) -> Result<()> {
    match value {
        KrsonValue::String(s) => { tb.insert(s)?; }
        KrsonValue::Array(arr) => { for v in arr { collect_strings(v, tb)?; } }
        KrsonValue::Map(fields) => {
            for (_, v) in fields { collect_strings(v, tb)?; }
        }
        _ => {}
    }
    Ok(())
}

fn encode_value_with_refs(
    value: &KrsonValue,
    out: &mut Vec<u8>,
    tb: &mut StringTableBuilder,
    depth: usize,
) -> Result<()> {
    if depth > MAX_NESTING_DEPTH {
        return Err(KrsonError::NestingTooDeep(MAX_NESTING_DEPTH));
    }
    match value {
        KrsonValue::String(s) => {
            if tb.should_ref(s) {
                // Use STRING_REF — 2 bytes instead of 4+n
                let idx = tb.insert(s)?;
                out.push(tc::STRING_REF);
                write_u16(out, idx);
            } else {
                out.push(tc::STRING);
                let b = s.as_bytes();
                write_u32(out, b.len() as u32);
                out.extend_from_slice(b);
            }
        }
        KrsonValue::Array(arr) => {
            out.push(tc::ARRAY);
            write_u32(out, arr.len() as u32);
            out.push(tc::MIXED);
            for item in arr {
                encode_value_with_refs(item, out, tb, depth + 1)?;
            }
        }
        KrsonValue::Map(fields) => {
            out.push(tc::MAP);
            write_u16(out, fields.len() as u16);
            for (k, v) in fields {
                let kb = k.as_bytes();
                out.push(kb.len() as u8);
                out.extend_from_slice(kb);
                encode_value_with_refs(v, out, tb, depth + 1)?;
            }
        }
        // All other types — same as schemaless
        other => encode_value(other, out, depth)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::krson_map;

    #[test]
    fn test_varint_small_number() {
        // age=27 should encode to 1 byte (not 4)
        let val = KrsonValue::VarInt(27);
        let mut out = Vec::new();
        out.push(tc::VARINT);
        varint::encode_i64(27, &mut out);
        // varint(27) = zigzag(27) = 54 → 1 byte (54 < 128)
        assert_eq!(out.len(), 2); // 1 type byte + 1 varint byte
    }

    #[test]
    fn test_encode_map() {
        let val = krson_map! {
            "name"  => "Alice",
            "age"   => KrsonValue::VarInt(30),
            "score" => KrsonValue::Float64(98.5)
        };
        let buf = encode_schemaless(&val).unwrap();
        assert!(buf.len() > 12); // header + data
        assert_eq!(buf[0], MAGIC0);
        assert_eq!(buf[1], MAGIC1);
        assert_eq!(buf[2], VERSION);
    }
}
