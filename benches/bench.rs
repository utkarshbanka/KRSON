use criterion::{black_box, criterion_group, criterion_main, Criterion};
use krson_core::{
    encode_schemaless, decode_schemaless, encode_with_schema,
    decode_with_schema, get_field_with_schema, get_many_fields_with_schema,
    encode_json, decode_to_json,
    Schema, FieldType, SchemaRegistry, KrsonValue, krson_map,
};

fn make_data() -> Vec<(String, KrsonValue)> {
    vec![
        ("name".to_string(),   KrsonValue::String("Alice".to_string())),
        ("age".to_string(),    KrsonValue::VarInt(30)),
        ("score".to_string(),  KrsonValue::Float64(98.5)),
        ("active".to_string(), KrsonValue::Bool(true)),
        ("country".to_string(),KrsonValue::String("India".to_string())),
    ]
}

fn make_schema(reg: &mut SchemaRegistry) -> u32 {
    let s = Schema::builder()
        .field("name",    FieldType::String)
        .field("age",     FieldType::VarInt)
        .field("score",   FieldType::Float64)
        .field("active",  FieldType::Bool)
        .field("country", FieldType::String)
        .build();
    reg.register(s)
}

pub fn bench_encode(c: &mut Criterion) {
    let data = krson_map! {
        "name"    => "Alice",
        "age"     => KrsonValue::VarInt(30),
        "score"   => KrsonValue::Float64(98.5),
        "active"  => KrsonValue::Bool(true),
        "country" => "India"
    };
    c.bench_function("encode_schemaless", |b| {
        b.iter(|| encode_schemaless(black_box(&data)).unwrap())
    });

    let mut reg = SchemaRegistry::new();
    let id = make_schema(&mut reg);
    let schema = reg.get(id).unwrap();
    let values = make_data();

    c.bench_function("encode_schema_first", |b| {
        b.iter(|| encode_with_schema(black_box(schema), black_box(&values)).unwrap())
    });
}

pub fn bench_decode(c: &mut Criterion) {
    let data = krson_map! {
        "name"    => "Alice",
        "age"     => KrsonValue::VarInt(30),
        "score"   => KrsonValue::Float64(98.5),
        "active"  => KrsonValue::Bool(true),
        "country" => "India"
    };

    let schemaless_buf = encode_schemaless(&data).unwrap();
    c.bench_function("decode_schemaless", |b| {
        b.iter(|| decode_schemaless(black_box(&schemaless_buf)).unwrap())
    });

    let mut reg = SchemaRegistry::new();
    let id = make_schema(&mut reg);
    let schema = reg.get(id).unwrap();
    let values = make_data();
    let schema_buf = encode_with_schema(schema, &values).unwrap();

    c.bench_function("decode_schema_first", |b| {
        b.iter(|| decode_with_schema(black_box(schema), black_box(&schema_buf)).unwrap())
    });

    c.bench_function("get_field_age", |b| {
        b.iter(|| get_field_with_schema(black_box(schema), black_box(&schema_buf), "age").unwrap())
    });

    c.bench_function("get_many_name_age_score", |b| {
        b.iter(|| {
            get_many_fields_with_schema(
                black_box(schema),
                black_box(&schema_buf),
                black_box(&["name", "age", "score"]),
            )
            .unwrap()
        })
    });
}

pub fn bench_json(c: &mut Criterion) {
    let json_str = r#"{"name":"Alice","age":30,"score":98.5,"active":true,"tags":["admin","user"],"meta":{"country":"IN","ip":"192.168.1.1"}}"#;

    c.bench_function("encode_json", |b| {
        b.iter(|| encode_json(black_box(json_str)).unwrap())
    });

    let buf = encode_json(json_str).unwrap();
    c.bench_function("decode_to_json", |b| {
        b.iter(|| decode_to_json(black_box(&buf)).unwrap())
    });
}

criterion_group!(benches, bench_encode, bench_decode, bench_json);
criterion_main!(benches);
