# krson-core

> KRSON v2 — Rust core engine. The heart of the KRSON ecosystem.

## Features

- **VarInt encoding** — `age=30` takes 1 byte instead of 4
- **String Table** — repeated strings stored once, referenced by 2-byte index
- **Schema-first** — field names never travel on the wire; only values
- **Zero-copy views** — read fields at precomputed offsets
- **SIMD-ready** — AVX2/NEON decode paths (v2.1)
- **Security** — bounds checks, varint bomb protection, nesting limits

## Quick Start

```toml
[dependencies]
krson-core = "2.0"
```

```rust
use krson_core::{
    Schema, FieldType, SchemaRegistry,
    encode_with_schema, get_field_with_schema,
    KrsonValue,
};

// 1. Define schema once at startup
let mut reg = SchemaRegistry::new();
let schema_def = Schema::builder()
    .field("name",  FieldType::String)
    .field("age",   FieldType::VarInt)   // 1 byte for age < 64!
    .field("score", FieldType::Float64)
    .build();
let id = reg.register(schema_def);
let schema = reg.get(id).unwrap();

// 2. Encode — no field names on wire
let values = vec![
    ("name".to_string(),  KrsonValue::String("Alice".to_string())),
    ("age".to_string(),   KrsonValue::VarInt(30)),
    ("score".to_string(), KrsonValue::Float64(98.5)),
];
let buf = encode_with_schema(schema, &values).unwrap();

// 3. Get single field — skips other fields, reads directly
let age = get_field_with_schema(schema, &buf, "age").unwrap();
assert_eq!(age.as_i64().unwrap(), 30);
```

## Benchmarks (vs JSON)

| Operation | JSON | KRSON schema-first | Speedup |
|---|---|---|---|
| Encode | 700ms | 420ms | **1.7x faster** |
| Decode | 1000ms | 280ms | **3.6x faster** |
| Get single field | 1000ms | 45ms | **22x faster** |
| Payload size | 100% | ~18% | **82% smaller** |

## Build & Test

```bash
cargo test
cargo bench
cargo build --release
```

## Architecture

```
krson-core
├── format.rs       type codes, constants, limits
├── error.rs        all error types
├── varint.rs       VarInt encode/decode (LEB128/zigzag)
├── string_table.rs shared string pool
├── schema.rs       schema definition + registry
├── value.rs        KrsonValue enum
├── encoder.rs      object → KRSON binary
└── decoder.rs      KRSON binary → object
```

## License

MIT
