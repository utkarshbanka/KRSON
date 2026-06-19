//! krson-core v2.0
//! KRSON binary format — Rust core engine
//!
//! # Quick Start
//!
//! ## Schemaless (easy, like JSON)
//! ```rust
//! use krson_core::{encode_schemaless, decode_schemaless, krson_map, value::KrsonValue};
//!
//! let data = krson_map! {
//!     "name"  => "Alice",
//!     "age"   => KrsonValue::VarInt(30),
//!     "score" => KrsonValue::Float64(98.5)
//! };
//! let buf = encode_schemaless(&data).unwrap();
//! let out = decode_schemaless(&buf).unwrap();
//! ```
//!
//! ## Schema-first (fastest — beats JSON)
//! ```rust
//! use krson_core::{Schema, FieldType, SchemaRegistry, encode_with_schema, get_field_with_schema};
//! use krson_core::value::KrsonValue;
//!
//! let mut reg = SchemaRegistry::new();
//! let schema_def = Schema::builder()
//!     .field("name",  FieldType::String)
//!     .field("age",   FieldType::VarInt)
//!     .field("score", FieldType::Float64)
//!     .build();
//! let id = reg.register(schema_def);
//! let schema = reg.get(id).unwrap();
//!
//! let values = vec![
//!     ("name".to_string(),  KrsonValue::String("Alice".to_string())),
//!     ("age".to_string(),   KrsonValue::VarInt(30)),
//!     ("score".to_string(), KrsonValue::Float64(98.5)),
//! ];
//! let buf = encode_with_schema(schema, &values).unwrap();
//!
//! // Single field — ultra fast
//! let age = get_field_with_schema(schema, &buf, "age").unwrap();
//! assert_eq!(age.as_i64().unwrap(), 30);
//! ```

pub mod error;
pub mod format;
pub mod value;
pub mod varint;
pub mod string_table;
pub mod schema;
pub mod encoder;
pub mod decoder;

// Re-export most used types
pub use error::{KrsonError, Result};
pub use value::KrsonValue;
pub use schema::{Schema, SchemaBuilder, SchemaRegistry, FieldType};

// Re-export top-level functions
pub use encoder::{encode_schemaless, encode_with_schema, encode_with_string_table};
pub use decoder::{decode_schemaless, decode_with_schema, get_field_with_schema, get_many_fields_with_schema, validate, parse_header};

pub mod json;
pub use json::{krson_value_to_json, json_to_krson_value, encode_json, decode_to_json};
