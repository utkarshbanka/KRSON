//! KRSON v2 Decoder
//! Schema-first path: direct offset reads, no parsing loop.
//! Schemaless path: sequential type-byte decode.

use crate::error::{KrsonError, Result};
use crate::format::{tc, flag, MAGIC0, MAGIC1, MAX_NESTING_DEPTH, MAX_ARRAY_ELEMENTS};
use crate::schema::Schema;
use crate::string_table::StringTable;
use crate::value::KrsonValue;
use crate::varint;

// ─── Header ───────────────────────────────────────────────────────────────────

pub struct Header {
    pub flags:       u8,
    pub schema_len:  usize,
    pub data_len:    usize,
    pub header_end:  usize,
}

pub fn parse_header(buf: &[u8]) -> Result<Header> {
    if buf.len() < 8 {
        return Err(KrsonError::BufferTooShort { needed: 8, got: buf.len() });
    }
    if buf[0] != MAGIC0 || buf[1] != MAGIC1 {
        return Err(KrsonError::InvalidMagic(buf[0], buf[1]));
    }
    let flags = buf[3];
    if flags & flag::LARGE_PAYLOAD != 0 {
        if buf.len() < 12 {
            return Err(KrsonError::BufferTooShort { needed: 12, got: buf.len() });
        }
        Ok(Header {
            flags,
            schema_len:  u32::from_le_bytes(buf[4..8].try_into().unwrap()) as usize,
            data_len:    u32::from_le_bytes(buf[8..12].try_into().unwrap()) as usize,
            header_end:  12,
        })
    } else {
        Ok(Header {
            flags,
            schema_len:  u16::from_le_bytes([buf[4], buf[5]]) as usize,
            data_len:    u16::from_le_bytes([buf[6], buf[7]]) as usize,
            header_end:  8,
        })
    }
}

// ─── Read helpers ─────────────────────────────────────────────────────────────

#[inline]
fn check(buf: &[u8], pos: usize, len: usize) -> Result<()> {
    if pos.checked_add(len).map_or(true, |end| end > buf.len()) {
        Err(KrsonError::OutOfBounds { pos, len, buf_len: buf.len() })
    } else {
        Ok(())
    }
}
#[inline] fn read_u16(buf: &[u8], pos: usize) -> u16 { u16::from_le_bytes(buf[pos..pos+2].try_into().unwrap()) }
#[inline] fn read_u32(buf: &[u8], pos: usize) -> u32 { u32::from_le_bytes(buf[pos..pos+4].try_into().unwrap()) }
#[inline] fn read_i32(buf: &[u8], pos: usize) -> i32 { i32::from_le_bytes(buf[pos..pos+4].try_into().unwrap()) }
#[inline] fn read_i64(buf: &[u8], pos: usize) -> i64 { i64::from_le_bytes(buf[pos..pos+8].try_into().unwrap()) }
#[inline] fn read_f32(buf: &[u8], pos: usize) -> f32 { f32::from_le_bytes(buf[pos..pos+4].try_into().unwrap()) }
#[inline] fn read_f64(buf: &[u8], pos: usize) -> f64 { f64::from_le_bytes(buf[pos..pos+8].try_into().unwrap()) }

// ─── Schemaless decode ────────────────────────────────────────────────────────

/// Read one value from buf at *pos. Advances *pos past the value.
pub fn read_value<'a>(
    buf: &'a [u8],
    pos: &mut usize,
    str_table: Option<&StringTable<'a>>,
    depth: usize,
) -> Result<KrsonValue> {
    if depth > MAX_NESTING_DEPTH {
        return Err(KrsonError::NestingTooDeep(MAX_NESTING_DEPTH));
    }
    check(buf, *pos, 1)?;
    let type_code = buf[*pos];
    *pos += 1;

    Ok(match type_code {
        tc::NULL        => KrsonValue::Null,
        tc::BOOL_FALSE  => KrsonValue::Bool(false),
        tc::BOOL_TRUE   => KrsonValue::Bool(true),

        tc::INT8  => { check(buf, *pos, 1)?; let v = buf[*pos] as i8; *pos += 1; KrsonValue::Int32(v as i32) }
        tc::INT16 => { check(buf, *pos, 2)?; let v = read_u16(buf, *pos) as i16; *pos += 2; KrsonValue::Int32(v as i32) }
        tc::INT32 => { check(buf, *pos, 4)?; let v = read_i32(buf, *pos); *pos += 4; KrsonValue::Int32(v) }
        tc::INT64 => { check(buf, *pos, 8)?; let v = read_i64(buf, *pos); *pos += 8; KrsonValue::Int64(v) }

        tc::UINT8  => { check(buf, *pos, 1)?; let v = buf[*pos]; *pos += 1; KrsonValue::Int32(v as i32) }
        tc::UINT16 => { check(buf, *pos, 2)?; let v = read_u16(buf, *pos); *pos += 2; KrsonValue::Int32(v as i32) }
        tc::UINT32 => { check(buf, *pos, 4)?; let v = read_u32(buf, *pos); *pos += 4; KrsonValue::Int64(v as i64) }
        tc::UINT64 => { check(buf, *pos, 8)?; let v = read_i64(buf, *pos); *pos += 8; KrsonValue::Int64(v) }

        tc::VARINT => {
            let (v, n) = varint::decode_i64(buf, *pos)?;
            *pos += n;
            KrsonValue::VarInt(v)
        }

        tc::FLOAT32 => { check(buf, *pos, 4)?; let v = read_f32(buf, *pos); *pos += 4; KrsonValue::Float32(v) }
        tc::FLOAT64 => { check(buf, *pos, 8)?; let v = read_f64(buf, *pos); *pos += 8; KrsonValue::Float64(v) }

        tc::STRING => {
            check(buf, *pos, 4)?;
            let len = read_u32(buf, *pos) as usize;
            *pos += 4;
            check(buf, *pos, len)?;
            let s = std::str::from_utf8(&buf[*pos..*pos + len]).map_err(|_| KrsonError::InvalidUtf8)?;
            *pos += len;
            KrsonValue::String(s.to_string())
        }

        tc::STRING_REF => {
            // NEW v2: 2-byte reference into string table
            check(buf, *pos, 2)?;
            let idx = read_u16(buf, *pos);
            *pos += 2;
            match str_table {
                Some(t) => KrsonValue::String(t.get(idx)?.to_string()),
                None => return Err(KrsonError::UnsupportedValue("STRING_REF without string table".into())),
            }
        }

        tc::BYTES => {
            check(buf, *pos, 4)?;
            let len = read_u32(buf, *pos) as usize;
            *pos += 4;
            check(buf, *pos, len)?;
            let b = buf[*pos..*pos + len].to_vec();
            *pos += len;
            KrsonValue::Bytes(b)
        }

        tc::TIMESTAMP => { check(buf, *pos, 8)?; let v = read_i64(buf, *pos); *pos += 8; KrsonValue::Timestamp(v) }
        tc::DATE      => { check(buf, *pos, 4)?; let v = read_i32(buf, *pos); *pos += 4; KrsonValue::Date(v) }

        tc::ARRAY => {
            check(buf, *pos, 5)?;
            let len = read_u32(buf, *pos) as usize;
            *pos += 4;
            if len > MAX_ARRAY_ELEMENTS {
                return Err(KrsonError::ArrayTooLarge(len));
            }
            let _elem_type = buf[*pos]; *pos += 1; // MIXED in schemaless
            let mut arr = Vec::with_capacity(len.min(1024));
            for _ in 0..len {
                arr.push(read_value(buf, pos, str_table, depth + 1)?);
            }
            KrsonValue::Array(arr)
        }

        tc::MAP => {
            check(buf, *pos, 2)?;
            let field_count = read_u16(buf, *pos) as usize;
            *pos += 2;
            let mut fields = Vec::with_capacity(field_count);
            for _ in 0..field_count {
                check(buf, *pos, 1)?;
                let name_len = buf[*pos] as usize; *pos += 1;
                check(buf, *pos, name_len)?;
                let name = std::str::from_utf8(&buf[*pos..*pos + name_len])
                    .map_err(|_| KrsonError::InvalidUtf8)?.to_string();
                *pos += name_len;
                let value = read_value(buf, pos, str_table, depth + 1)?;
                fields.push((name, value));
            }
            KrsonValue::Map(fields)
        }

        other => return Err(KrsonError::UnknownType(other)),
    })
}

/// Full schemaless decode — buffer → KrsonValue.
pub fn decode_schemaless(buf: &[u8]) -> Result<KrsonValue> {
    let header = parse_header(buf)?;
    let data_start = header.header_end + header.schema_len;

    // Parse string table if present
    let str_table = if header.flags & flag::HAS_STRING_TABLE != 0 {
        let (t, _) = StringTable::parse(buf, header.header_end)?;
        Some(t)
    } else {
        None
    };

    let mut pos = data_start;
    read_value(buf, &mut pos, str_table.as_ref(), 0)
}

// ─── Schema-first decode ──────────────────────────────────────────────────────

/// Schema-first decode — buffer → Vec<(name, KrsonValue)>.
/// Values read at known types — no type bytes in buffer.
pub fn decode_with_schema(schema: &Schema, buf: &[u8]) -> Result<Vec<(String, KrsonValue)>> {
    let header = parse_header(buf)?;
    let data_start = header.header_end + header.schema_len;

    // Skip the 4-byte schema_id at start of data
    let mut pos = data_start + 4;
    let data = buf;

    let mut result = Vec::with_capacity(schema.fields.len());
    for field_def in &schema.fields {
        let value = read_typed_value(data, &mut pos, field_def.field_type, 0)?;
        result.push((field_def.name.clone(), value));
    }
    Ok(result)
}

/// Get a single field from a schema-encoded buffer — O(fields_before_target).
/// This is the FASTEST path for selective field reads.
pub fn get_field_with_schema(schema: &Schema, buf: &[u8], field_name: &str) -> Result<KrsonValue> {
    let target_idx = schema.field_index(field_name)
        .ok_or_else(|| KrsonError::FieldNotFound(field_name.to_string()))?;

    let header = parse_header(buf)?;
    let data_start = header.header_end + header.schema_len;
    let mut pos = data_start + 4; // skip schema_id

    // Skip all fields before target
    for i in 0..target_idx {
        skip_typed_value(buf, &mut pos, schema.fields[i].field_type, 0)?;
    }

    // Read target field
    read_typed_value(buf, &mut pos, schema.fields[target_idx].field_type, 0)
}

/// Get multiple fields from a schema-encoded buffer in one pass — O(max field index).
/// Sorts requested fields by their position in the schema so the buffer is
/// scanned once, sequentially, instead of re-scanning from the start per field.
pub fn get_many_fields_with_schema(
    schema: &Schema,
    buf: &[u8],
    field_names: &[&str],
) -> Result<Vec<(String, KrsonValue)>> {
    // Resolve names -> indices, dedup, keep first-seen name for output order later.
    let mut requested: Vec<(usize, String)> = Vec::with_capacity(field_names.len());
    for &name in field_names {
        let idx = schema.field_index(name)
            .ok_or_else(|| KrsonError::FieldNotFound(name.to_string()))?;
        if !requested.iter().any(|(i, _)| *i == idx) {
            requested.push((idx, name.to_string()));
        }
    }

    // Scan order: ascending index, so we only ever move forward through buf.
    let mut scan_order = requested.clone();
    scan_order.sort_by_key(|(idx, _)| *idx);

    let header = parse_header(buf)?;
    let data_start = header.header_end + header.schema_len;
    let mut pos = data_start + 4; // skip schema_id

    let mut found: std::collections::HashMap<usize, KrsonValue> =
        std::collections::HashMap::with_capacity(scan_order.len());
    let mut current = 0usize;

    for (idx, _name) in &scan_order {
        while current < *idx {
            skip_typed_value(buf, &mut pos, schema.fields[current].field_type, 0)?;
            current += 1;
        }
        let value = read_typed_value(buf, &mut pos, schema.fields[*idx].field_type, 0)?;
        found.insert(*idx, value);
        current += 1;
    }

    // Output in the order the caller asked for the fields.
    let mut out = Vec::with_capacity(requested.len());
    for (idx, name) in requested {
        let value = found.remove(&idx).expect("field decoded above");
        out.push((name, value));
    }
    Ok(out)
}

/// Read a value knowing its type — NO type byte in buffer (schema provides type).
fn read_typed_value(buf: &[u8], pos: &mut usize, ft: crate::schema::FieldType, depth: usize) -> Result<KrsonValue> {
    use crate::schema::FieldType;
    if depth > MAX_NESTING_DEPTH {
        return Err(KrsonError::NestingTooDeep(MAX_NESTING_DEPTH));
    }
    Ok(match ft {
        FieldType::Bool => {
            check(buf, *pos, 1)?;
            let b = buf[*pos] == tc::BOOL_TRUE; *pos += 1;
            KrsonValue::Bool(b)
        }
        FieldType::Int32 => {
            check(buf, *pos, 4)?;
            let v = read_i32(buf, *pos); *pos += 4;
            KrsonValue::Int32(v)
        }
        FieldType::Int64 => {
            check(buf, *pos, 8)?;
            let v = read_i64(buf, *pos); *pos += 8;
            KrsonValue::Int64(v)
        }
        FieldType::VarInt => {
            // Fastest for small ints — 1 byte for values 0-63
            let (v, n) = varint::decode_i64(buf, *pos)?;
            *pos += n;
            KrsonValue::VarInt(v)
        }
        FieldType::Float32 => {
            check(buf, *pos, 4)?;
            let v = read_f32(buf, *pos); *pos += 4;
            KrsonValue::Float32(v)
        }
        FieldType::Float64 => {
            check(buf, *pos, 8)?;
            let v = read_f64(buf, *pos); *pos += 8;
            KrsonValue::Float64(v)
        }
        FieldType::String => {
            check(buf, *pos, 4)?;
            let len = read_u32(buf, *pos) as usize; *pos += 4;
            check(buf, *pos, len)?;
            let s = std::str::from_utf8(&buf[*pos..*pos + len])
                .map_err(|_| KrsonError::InvalidUtf8)?.to_string();
            *pos += len;
            KrsonValue::String(s)
        }
        // For array/object/any — fall back to schemaless read (has type byte)
        _ => read_value(buf, pos, None, depth)?,
    })
}

/// Skip a typed value without reading it — for fast field access.
fn skip_typed_value(buf: &[u8], pos: &mut usize, ft: crate::schema::FieldType, depth: usize) -> Result<()> {
    use crate::schema::FieldType;
    match ft {
        FieldType::Bool     => { check(buf, *pos, 1)?; *pos += 1; }
        FieldType::Int32 | FieldType::Float32   => { check(buf, *pos, 4)?; *pos += 4; }
        FieldType::Int64 | FieldType::Float64   => { check(buf, *pos, 8)?; *pos += 8; }
        FieldType::VarInt   => { let (_, n) = varint::decode_i64(buf, *pos)?; *pos += n; }
        FieldType::String   => {
            check(buf, *pos, 4)?;
            let len = read_u32(buf, *pos) as usize; *pos += 4 + len;
        }
        // For complex types — read and discard
        _ => { read_value(buf, pos, None, depth)?; }
    }
    Ok(())
}

// ─── Validate ─────────────────────────────────────────────────────────────────

pub fn validate(buf: &[u8]) -> bool {
    match parse_header(buf) {
        Ok(h) => {
            let expected_len = h.header_end + h.schema_len + h.data_len;
            buf.len() >= expected_len
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder;
    use crate::krson_map;
    use crate::schema::{Schema, FieldType, SchemaRegistry};

    #[test]
    fn test_schemaless_roundtrip() {
        let val = krson_map! {
            "name"   => "Alice",
            "age"    => KrsonValue::VarInt(30),
            "score"  => KrsonValue::Float64(98.5),
            "active" => KrsonValue::Bool(true)
        };
        let buf = encoder::encode_schemaless(&val).unwrap();
        let decoded = decode_schemaless(&buf).unwrap();

        let name = decoded.get("name").unwrap().as_str().unwrap();
        assert_eq!(name, "Alice");

        let age = decoded.get("age").unwrap().as_i64().unwrap();
        assert_eq!(age, 30);
    }

    #[test]
    fn test_schema_first_roundtrip() {
        let mut reg = SchemaRegistry::new();
        let schema = Schema::builder()
            .field("name",   FieldType::String)
            .field("age",    FieldType::VarInt)
            .field("score",  FieldType::Float64)
            .field("active", FieldType::Bool)
            .build();
        let id = reg.register(schema);
        let schema = reg.get(id).unwrap();

        let values = vec![
            ("name".to_string(),   KrsonValue::String("Alice".to_string())),
            ("age".to_string(),    KrsonValue::VarInt(30)),
            ("score".to_string(),  KrsonValue::Float64(98.5)),
            ("active".to_string(), KrsonValue::Bool(true)),
        ];

        let buf = encoder::encode_with_schema(schema, &values).unwrap();
        let decoded = decode_with_schema(schema, &buf).unwrap();

        assert_eq!(decoded[0].1.as_str().unwrap(), "Alice");
        assert_eq!(decoded[1].1.as_i64().unwrap(), 30);
        assert_eq!(decoded[2].1.as_f64().unwrap(), 98.5);
        assert_eq!(decoded[3].1.as_bool().unwrap(), true);
    }

    #[test]
    fn test_get_field_schema() {
        let mut reg = SchemaRegistry::new();
        let schema = Schema::builder()
            .field("name",  FieldType::String)
            .field("age",   FieldType::VarInt)
            .field("score", FieldType::Float64)
            .build();
        let id = reg.register(schema);
        let schema = reg.get(id).unwrap();

        let values = vec![
            ("name".to_string(),  KrsonValue::String("Bob".to_string())),
            ("age".to_string(),   KrsonValue::VarInt(25)),
            ("score".to_string(), KrsonValue::Float64(77.0)),
        ];

        let buf = encoder::encode_with_schema(schema, &values).unwrap();

        // Get just 'age' — skips 'name', reads 'age', stops
        let age = get_field_with_schema(schema, &buf, "age").unwrap();
        assert_eq!(age.as_i64().unwrap(), 25);
    }
}
