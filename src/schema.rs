//! Schema registry — define schemas, assign IDs, cache for reuse.
//! Schema ID mode: client+server share schema — only 4-byte ID on wire.

use crate::error::{KrsonError, Result};
use crate::format::tc;
use std::collections::HashMap;

/// Type of a schema field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldType {
    Null,
    Bool,
    Int32,
    Int64,
    VarInt,   // NEW v2: variable-length integer
    Float32,
    Float64,
    String,
    Bytes,
    Timestamp,
    Date,
    Array,
    Object,
    Any,      // schemaless nested value
}

impl FieldType {
    /// Convert to wire type code.
    pub fn type_code(&self) -> u8 {
        match self {
            FieldType::Null      => tc::NULL,
            FieldType::Bool      => tc::BOOL_TRUE,
            FieldType::Int32     => tc::INT32,
            FieldType::Int64     => tc::INT64,
            FieldType::VarInt    => tc::VARINT,
            FieldType::Float32   => tc::FLOAT32,
            FieldType::Float64   => tc::FLOAT64,
            FieldType::String    => tc::STRING,
            FieldType::Bytes     => tc::BYTES,
            FieldType::Timestamp => tc::TIMESTAMP,
            FieldType::Date      => tc::DATE,
            FieldType::Array     => tc::ARRAY,
            FieldType::Object    => tc::MAP,
            FieldType::Any       => tc::MIXED,
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "bool"                    => FieldType::Bool,
            "int32" | "int"           => FieldType::Int32,
            "int64"                   => FieldType::Int64,
            "varint"                  => FieldType::VarInt,
            "float32"                 => FieldType::Float32,
            "float64" | "float"       => FieldType::Float64,
            "string"                  => FieldType::String,
            "bytes"                   => FieldType::Bytes,
            "timestamp"               => FieldType::Timestamp,
            "date"                    => FieldType::Date,
            "array"                   => FieldType::Array,
            "object" | "map"          => FieldType::Object,
            _                         => FieldType::Any,
        }
    }
}

/// A single field definition.
#[derive(Debug, Clone)]
pub struct FieldDef {
    pub name:      String,
    pub field_type: FieldType,
    pub optional:  bool,
}

/// A complete schema — ordered list of fields with name→index map.
#[derive(Debug, Clone)]
pub struct Schema {
    pub id:     u32,
    pub fields: Vec<FieldDef>,
    pub index:  HashMap<String, usize>, // name → field index
}

impl Schema {
    pub fn builder() -> SchemaBuilder {
        SchemaBuilder::new()
    }

    /// Get field index by name — O(1).
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }

    /// Get field def by name.
    pub fn field(&self, name: &str) -> Option<&FieldDef> {
        self.field_index(name).map(|i| &self.fields[i])
    }

    /// Serialize schema definition to bytes (for registration).
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(self.fields.len() as u16).to_le_bytes());
        for f in &self.fields {
            let name_bytes = f.name.as_bytes();
            out.push(name_bytes.len() as u8);
            out.extend_from_slice(name_bytes);
            out.push(f.field_type.type_code());
            out.push(f.optional as u8);
        }
        out
    }
}

/// Builder for Schema.
pub struct SchemaBuilder {
    fields: Vec<FieldDef>,
}

impl SchemaBuilder {
    pub fn new() -> Self {
        Self { fields: Vec::new() }
    }

    pub fn field(mut self, name: &str, field_type: FieldType) -> Self {
        self.fields.push(FieldDef { name: name.to_string(), field_type, optional: false });
        self
    }

    pub fn optional_field(mut self, name: &str, field_type: FieldType) -> Self {
        self.fields.push(FieldDef { name: name.to_string(), field_type, optional: true });
        self
    }

    pub fn build(self) -> Schema {
        let index = self.fields.iter().enumerate()
            .map(|(i, f)| (f.name.clone(), i))
            .collect();
        Schema { id: 0, fields: self.fields, index }
    }
}

impl Default for SchemaBuilder {
    fn default() -> Self { Self::new() }
}

/// Global schema registry — thread-safe.
/// Schemas are registered once at startup and reused forever.
pub struct SchemaRegistry {
    schemas: Vec<Schema>,
    by_hash: HashMap<u64, u32>, // hash → schema_id
}

impl SchemaRegistry {
    pub fn new() -> Self {
        Self { schemas: Vec::new(), by_hash: HashMap::new() }
    }

    /// Register a schema — returns its ID.
    /// Same schema (same fields in same order) always gets same ID.
    pub fn register(&mut self, mut schema: Schema) -> u32 {
        let hash = self.hash_schema(&schema);
        if let Some(&existing_id) = self.by_hash.get(&hash) {
            return existing_id;
        }
        let id = self.schemas.len() as u32;
        schema.id = id;
        self.schemas.push(schema);
        self.by_hash.insert(hash, id);
        id
    }

    /// Get schema by ID — O(1).
    pub fn get(&self, id: u32) -> Result<&Schema> {
        self.schemas.get(id as usize)
            .ok_or(KrsonError::SchemaNotFound(id))
    }

    /// Simple hash for deduplication.
    fn hash_schema(&self, schema: &Schema) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325; // FNV offset
        for f in &schema.fields {
            for b in f.name.as_bytes() {
                h ^= *b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            h ^= f.field_type.type_code() as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    pub fn schema_count(&self) -> usize { self.schemas.len() }
}

impl Default for SchemaRegistry {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schema_build() {
        let schema = Schema::builder()
            .field("name",   FieldType::String)
            .field("age",    FieldType::VarInt)
            .field("score",  FieldType::Float64)
            .field("active", FieldType::Bool)
            .build();

        assert_eq!(schema.fields.len(), 4);
        assert_eq!(schema.field_index("age"), Some(1));
        assert_eq!(schema.field_index("missing"), None);
    }

    #[test]
    fn test_registry_dedup() {
        let mut reg = SchemaRegistry::new();
        let s1 = Schema::builder().field("x", FieldType::Int32).build();
        let s2 = Schema::builder().field("x", FieldType::Int32).build();
        let id1 = reg.register(s1);
        let id2 = reg.register(s2);
        assert_eq!(id1, id2); // same schema = same ID
        assert_eq!(reg.schema_count(), 1);
    }
}
