//! JSON <-> KRSON conversion (schemaless path).
//!
//! - `json_to_krson_value` / `krson_value_to_json` convert between
//!   `serde_json::Value` and `KrsonValue` in memory.
//! - `encode_json` / `decode_to_json` go straight from a JSON string to a
//!   KRSON buffer and back, for the common "I just have JSON" use case.

use crate::decoder::decode_schemaless;
use crate::encoder::encode_schemaless;
use crate::error::{KrsonError, Result};
use crate::value::KrsonValue;
use serde_json::{Map, Number, Value};

/// Convert a serde_json::Value into a KrsonValue.
pub fn json_to_krson_value(v: &Value) -> KrsonValue {
    match v {
        Value::Null => KrsonValue::Null,
        Value::Bool(b) => KrsonValue::Bool(*b),
        Value::Number(n) => json_number_to_krson(n),
        Value::String(s) => KrsonValue::String(s.clone()),
        Value::Array(arr) => {
            KrsonValue::Array(arr.iter().map(json_to_krson_value).collect())
        }
        Value::Object(map) => {
            let fields = map
                .iter()
                .map(|(k, v)| (k.clone(), json_to_krson_value(v)))
                .collect();
            KrsonValue::Map(fields)
        }
    }
}

fn json_number_to_krson(n: &Number) -> KrsonValue {
    if let Some(i) = n.as_i64() {
        KrsonValue::VarInt(i)
    } else if let Some(f) = n.as_f64() {
        KrsonValue::Float64(f)
    } else {
        // u64 too large for i64 — fall back to f64 (lossy, but JSON has no
        // unsigned-64 native type either, so this matches JSON semantics).
        KrsonValue::Float64(n.as_f64().unwrap_or(0.0))
    }
}

/// Convert a KrsonValue back into a serde_json::Value.
pub fn krson_value_to_json(v: &KrsonValue) -> Value {
    match v {
        KrsonValue::Null => Value::Null,
        KrsonValue::Bool(b) => Value::Bool(*b),
        KrsonValue::Int32(i) => Value::Number((*i).into()),
        KrsonValue::Int64(i) => Value::Number((*i).into()),
        KrsonValue::VarInt(i) => Value::Number((*i).into()),
        KrsonValue::Float32(f) => Number::from_f64(*f as f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        KrsonValue::Float64(f) => Number::from_f64(*f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        KrsonValue::String(s) => Value::String(s.clone()),
        KrsonValue::Bytes(b) => {
            // JSON has no byte-string type — base64 it so round-tripping
            // through JSON doesn't lose data.
            Value::String(base64_encode(b))
        }
        KrsonValue::Timestamp(t) => Value::Number((*t).into()),
        KrsonValue::Date(d) => Value::Number((*d).into()),
        KrsonValue::Array(arr) => {
            Value::Array(arr.iter().map(krson_value_to_json).collect())
        }
        KrsonValue::Map(fields) => {
            let mut map = Map::with_capacity(fields.len());
            for (k, v) in fields {
                map.insert(k.clone(), krson_value_to_json(v));
            }
            Value::Object(map)
        }
    }
}

/// JSON string -> KRSON bytes, in one call.
pub fn encode_json(json_str: &str) -> Result<Vec<u8>> {
    let parsed: Value = serde_json::from_str(json_str)
        .map_err(|e| KrsonError::UnsupportedValue(format!("invalid JSON: {e}")))?;
    let krson_val = json_to_krson_value(&parsed);
    encode_schemaless(&krson_val)
}

/// KRSON bytes -> JSON string, in one call.
pub fn decode_to_json(buf: &[u8]) -> Result<String> {
    let krson_val = decode_schemaless(buf)?;
    let json_val = krson_value_to_json(&krson_val);
    serde_json::to_string(&json_val)
        .map_err(|e| KrsonError::UnsupportedValue(format!("JSON serialize failed: {e}")))
}

// Minimal base64 encoder (standard alphabet, with padding) so this module
// doesn't need an extra crate dependency just for Bytes <-> JSON.
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut chunks = data.chunks_exact(3);
    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(ALPHABET[(n >> 18 & 0x3F) as usize] as char);
        out.push(ALPHABET[(n >> 12 & 0x3F) as usize] as char);
        out.push(ALPHABET[(n >> 6 & 0x3F) as usize] as char);
        out.push(ALPHABET[(n & 0x3F) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(ALPHABET[(n >> 18 & 0x3F) as usize] as char);
            out.push(ALPHABET[(n >> 12 & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(ALPHABET[(n >> 18 & 0x3F) as usize] as char);
            out.push(ALPHABET[(n >> 12 & 0x3F) as usize] as char);
            out.push(ALPHABET[(n >> 6 & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_roundtrip() {
        let json_str = r#"{"name":"Alice","age":30,"score":98.5,"active":true,"tags":["admin","user"],"meta":{"country":"IN"}}"#;
        let buf = encode_json(json_str).unwrap();
        let out = decode_to_json(&buf).unwrap();
        let original: Value = serde_json::from_str(json_str).unwrap();
        let roundtripped: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(original, roundtripped);
    }

    #[test]
    fn test_json_to_krson_value_types() {
        let v = json_to_krson_value(&serde_json::json!({"a": 1, "b": 1.5, "c": null, "d": [1,2,3]}));
        match v {
            KrsonValue::Map(fields) => {
                assert_eq!(fields.len(), 4);
            }
            _ => panic!("expected map"),
        }
    }
}
