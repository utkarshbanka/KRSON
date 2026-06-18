use krson_core::{
    encode_schemaless, decode_schemaless,
    encode_with_schema, decode_with_schema, get_field_with_schema,
    encode_with_string_table,
    Schema, FieldType, SchemaRegistry, KrsonValue, validate,
    krson_map,
};
use krson_core::varint;

// ─── VarInt tests ─────────────────────────────────────────────

#[test]
fn varint_age_is_one_byte() {
    let mut buf = Vec::new();
    let n = varint::encode_i64(30, &mut buf);
    // zigzag(30) = 60 < 128 → 1 byte
    assert_eq!(n, 1, "age=30 should encode to 1 byte");
}

#[test]
fn varint_negative_small() {
    let mut buf = Vec::new();
    varint::encode_i64(-1, &mut buf);
    let (v, _) = varint::decode_i64(&buf, 0).unwrap();
    assert_eq!(v, -1);
}

// ─── Schemaless roundtrip ─────────────────────────────────────

#[test]
fn schemaless_primitive_types() {
    let val = krson_map! {
        "null_field"   => KrsonValue::Null,
        "bool_true"    => KrsonValue::Bool(true),
        "bool_false"   => KrsonValue::Bool(false),
        "int32"        => KrsonValue::Int32(42),
        "int64"        => KrsonValue::Int64(i64::MAX),
        "varint"       => KrsonValue::VarInt(127),
        "float64"      => KrsonValue::Float64(3.14159),
        "string"       => "hello world"
    };

    let buf = encode_schemaless(&val).unwrap();
    let out = decode_schemaless(&buf).unwrap();

    assert!(out.get("null_field").unwrap().is_null());
    assert_eq!(out.get("bool_true").unwrap().as_bool().unwrap(), true);
    assert_eq!(out.get("bool_false").unwrap().as_bool().unwrap(), false);
    assert_eq!(out.get("int32").unwrap().as_i64().unwrap(), 42);
    assert_eq!(out.get("int64").unwrap().as_i64().unwrap(), i64::MAX);
    assert_eq!(out.get("varint").unwrap().as_i64().unwrap(), 127);
    assert!((out.get("float64").unwrap().as_f64().unwrap() - 3.14159).abs() < 1e-10);
    assert_eq!(out.get("string").unwrap().as_str().unwrap(), "hello world");
}

#[test]
fn schemaless_nested_array() {
    let val = krson_map! {
        "tags" => KrsonValue::Array(vec![
            KrsonValue::String("admin".to_string()),
            KrsonValue::String("user".to_string()),
        ])
    };
    let buf = encode_schemaless(&val).unwrap();
    let out = decode_schemaless(&buf).unwrap();
    let tags = out.get("tags").unwrap().as_array().unwrap();
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0].as_str().unwrap(), "admin");
    assert_eq!(tags[1].as_str().unwrap(), "user");
}

#[test]
fn schemaless_nested_map() {
    let val = krson_map! {
        "metadata" => krson_map! {
            "ip"      => "192.168.1.1",
            "country" => "India"
        }
    };
    let buf = encode_schemaless(&val).unwrap();
    let out = decode_schemaless(&buf).unwrap();
    let meta = out.get("metadata").unwrap();
    assert_eq!(meta.get("ip").unwrap().as_str().unwrap(), "192.168.1.1");
    assert_eq!(meta.get("country").unwrap().as_str().unwrap(), "India");
}

// ─── Schema-first tests ───────────────────────────────────────

#[test]
fn schema_first_full_roundtrip() {
    let mut reg = SchemaRegistry::new();
    let schema_def = Schema::builder()
        .field("name",   FieldType::String)
        .field("age",    FieldType::VarInt)
        .field("score",  FieldType::Float64)
        .field("active", FieldType::Bool)
        .build();
    let id = reg.register(schema_def);
    let schema = reg.get(id).unwrap();

    let values = vec![
        ("name".to_string(),   KrsonValue::String("Alice".to_string())),
        ("age".to_string(),    KrsonValue::VarInt(30)),
        ("score".to_string(),  KrsonValue::Float64(98.5)),
        ("active".to_string(), KrsonValue::Bool(true)),
    ];

    let buf = encode_with_schema(schema, &values).unwrap();
    let decoded = decode_with_schema(schema, &buf).unwrap();

    assert_eq!(decoded[0].0, "name");
    assert_eq!(decoded[0].1.as_str().unwrap(), "Alice");
    assert_eq!(decoded[1].1.as_i64().unwrap(), 30);
    assert_eq!(decoded[2].1.as_f64().unwrap(), 98.5);
    assert_eq!(decoded[3].1.as_bool().unwrap(), true);
}

#[test]
fn schema_get_field_skips_correctly() {
    let mut reg = SchemaRegistry::new();
    let schema_def = Schema::builder()
        .field("name",   FieldType::String)
        .field("age",    FieldType::VarInt)
        .field("score",  FieldType::Float64)
        .field("active", FieldType::Bool)
        .build();
    let id = reg.register(schema_def);
    let schema = reg.get(id).unwrap();

    let values = vec![
        ("name".to_string(),   KrsonValue::String("Bob".to_string())),
        ("age".to_string(),    KrsonValue::VarInt(25)),
        ("score".to_string(),  KrsonValue::Float64(77.0)),
        ("active".to_string(), KrsonValue::Bool(false)),
    ];

    let buf = encode_with_schema(schema, &values).unwrap();

    let name  = get_field_with_schema(schema, &buf, "name").unwrap();
    let age   = get_field_with_schema(schema, &buf, "age").unwrap();
    let score = get_field_with_schema(schema, &buf, "score").unwrap();

    assert_eq!(name.as_str().unwrap(), "Bob");
    assert_eq!(age.as_i64().unwrap(), 25);
    assert_eq!(score.as_f64().unwrap(), 77.0);
}

// ─── String table tests ───────────────────────────────────────

#[test]
fn string_table_dedup() {
    let val = KrsonValue::Array(vec![
        krson_map! { "country" => "India", "role" => "admin" },
        krson_map! { "country" => "India", "role" => "user" },
        krson_map! { "country" => "India", "role" => "admin" },
    ]);

    let with_table = encode_with_string_table(&val).unwrap();
    let without    = encode_schemaless(&val).unwrap();

    // String table version should be smaller
    println!("with table: {} bytes", with_table.len());
    println!("without:    {} bytes", without.len());
    assert!(with_table.len() < without.len(),
        "string table should reduce size: {} vs {}", with_table.len(), without.len());
}

// ─── Validate tests ───────────────────────────────────────────

#[test]
fn validate_valid_buffer() {
    let val = krson_map! { "x" => KrsonValue::Int32(1) };
    let buf = encode_schemaless(&val).unwrap();
    assert!(validate(&buf));
}

#[test]
fn validate_rejects_garbage() {
    assert!(!validate(&[1, 2, 3, 4, 5]));
    assert!(!validate(&[]));
    assert!(!validate(b"{ \"json\": true }"));
}

// ─── Payload size test ────────────────────────────────────────

#[test]
fn schema_first_smaller_than_json() {
    let mut reg = SchemaRegistry::new();
    let schema_def = Schema::builder()
        .field("name",   FieldType::String)
        .field("age",    FieldType::VarInt)
        .field("score",  FieldType::Float64)
        .field("active", FieldType::Bool)
        .build();
    let id = reg.register(schema_def);
    let schema = reg.get(id).unwrap();

    let values = vec![
        ("name".to_string(),   KrsonValue::String("Alice".to_string())),
        ("age".to_string(),    KrsonValue::VarInt(30)),
        ("score".to_string(),  KrsonValue::Float64(98.5)),
        ("active".to_string(), KrsonValue::Bool(true)),
    ];

    let krson_buf = encode_with_schema(schema, &values).unwrap();
    let json_str  = r#"{"name":"Alice","age":30,"score":98.5,"active":true}"#;

    println!("KRSON schema-first: {} bytes", krson_buf.len());
    println!("JSON:               {} bytes", json_str.len());

    assert!(krson_buf.len() < json_str.len(),
        "KRSON schema-first ({} bytes) should be smaller than JSON ({} bytes)",
        krson_buf.len(), json_str.len());
}
