//! KrsonValue — the in-memory representation of any KRSON value.
//! Used for schemaless encode/decode path.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum KrsonValue {
    Null,
    Bool(bool),
    Int32(i32),
    Int64(i64),
    VarInt(i64),   // stored as i64, encoded as varint on wire
    Float32(f32),
    Float64(f64),
    String(String),
    Bytes(Vec<u8>),
    Timestamp(i64), // microseconds since epoch
    Date(i32),      // days since epoch
    Array(Vec<KrsonValue>),
    Map(Vec<(String, KrsonValue)>), // ordered for determinism
}

impl KrsonValue {
    pub fn is_null(&self) -> bool { matches!(self, KrsonValue::Null) }

    pub fn as_bool(&self) -> Option<bool> {
        if let KrsonValue::Bool(b) = self { Some(*b) } else { None }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            KrsonValue::Int32(v) => Some(*v as i64),
            KrsonValue::Int64(v) => Some(*v),
            KrsonValue::VarInt(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            KrsonValue::Float32(v) => Some(*v as f64),
            KrsonValue::Float64(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let KrsonValue::String(s) = self { Some(s) } else { None }
    }

    pub fn as_array(&self) -> Option<&[KrsonValue]> {
        if let KrsonValue::Array(a) = self { Some(a) } else { None }
    }

    pub fn as_map(&self) -> Option<&[(String, KrsonValue)]> {
        if let KrsonValue::Map(m) = self { Some(m) } else { None }
    }

    /// Get field from a Map by name — O(n) but maps are usually small.
    pub fn get(&self, key: &str) -> Option<&KrsonValue> {
        if let KrsonValue::Map(m) = self {
            m.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }
}

impl From<bool>    for KrsonValue { fn from(v: bool)   -> Self { KrsonValue::Bool(v) } }
impl From<i32>     for KrsonValue { fn from(v: i32)    -> Self { KrsonValue::Int32(v) } }
impl From<i64>     for KrsonValue { fn from(v: i64)    -> Self { KrsonValue::Int64(v) } }
impl From<f32>     for KrsonValue { fn from(v: f32)    -> Self { KrsonValue::Float32(v) } }
impl From<f64>     for KrsonValue { fn from(v: f64)    -> Self { KrsonValue::Float64(v) } }
impl From<String>  for KrsonValue { fn from(v: String) -> Self { KrsonValue::String(v) } }
impl From<&str>    for KrsonValue { fn from(v: &str)   -> Self { KrsonValue::String(v.to_string()) } }
impl From<Vec<u8>> for KrsonValue { fn from(v: Vec<u8>)-> Self { KrsonValue::Bytes(v) } }

impl From<Vec<KrsonValue>> for KrsonValue {
    fn from(v: Vec<KrsonValue>) -> Self { KrsonValue::Array(v) }
}

impl From<Vec<(String, KrsonValue)>> for KrsonValue {
    fn from(v: Vec<(String, KrsonValue)>) -> Self { KrsonValue::Map(v) }
}

/// Convenience macro: krson_map!{ "key" => value, ... }
#[macro_export]
macro_rules! krson_map {
    ($($key:expr => $val:expr),* $(,)?) => {{
        let mut v: Vec<(String, $crate::value::KrsonValue)> = Vec::new();
        $( v.push(($key.to_string(), $crate::value::KrsonValue::from($val))); )*
        $crate::value::KrsonValue::Map(v)
    }};
}
