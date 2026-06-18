# KRSON v2 — Binary Format for High-Throughput Systems

> **Not a JSON replacement. A surgical tool for schema-first, field-access-heavy workloads.**

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-2021-orange.svg)](https://www.rust-lang.org)

---

## Real Benchmark Numbers

Tested on Node.js v22.18.0 — 1,000,000 iterations:

| Operation | JSON | KRSON | Result |
|---|---|---|---|
| Encode | 656ms | 4967ms | JSON faster (JS SDK overhead) |
| Decode | 1051ms | 6725ms | JSON faster (JS SDK overhead) |
| **schema.get() single field** | **992ms** | **340ms** | **2.9x FASTER ✅** |
| Payload size | 123 bytes | 97 bytes | **21% smaller ✅** |

Rust core standalone (1 message):

| Operation | Time |
|---|---|
| encode_schema_first | 128 ns |
| decode_schema_first | 460 ns |
| **get_field (single field)** | **50 ns** |

> **Honest note:** JS SDK encode/decode is slower than JSON because V8's `JSON.stringify/parse` is 15 years of C++ optimization. The JS SDK will be replaced with a WASM bridge (in progress) to close this gap. The **schema.get() advantage is real today** — it bypasses full parse entirely.

---

## When to Use KRSON

✅ **Use KRSON when:**
- You receive large API responses but only need 1-3 fields
- You have high-frequency microservice calls (>100k/sec)
- You need smaller payloads (bandwidth cost matters)
- You work with binary data (images, buffers) embedded in messages

❌ **Don't use KRSON when:**
- You need human-readable wire format
- You're doing full object deserialization every time
- You're just starting a new project (JSON is fine)

---

## How It Works

### The Problem with JSON

```javascript
// You want ONE field from a 50-field response
const response = await fetch('/api/user/123');
const data = await response.json();  // parses ALL 50 fields
const userId = data.userId;           // uses 1
```

### KRSON schema.get() — Skip the rest

```javascript
const buf = await fetch('/api/user/123').then(r => r.arrayBuffer());
const userId = schema.get(buf, 'userId');  // reads ONLY userId offset
// other 49 fields never parsed
```

---

## Architecture

```
KRSON v2 Wire Format
─────────────────────────────────────────────
[MAGIC: KR][VERSION: 1B][FLAGS: 1B][SCHEMA_ID: 4B]
[STRING TABLE — shared string pool]
[value0][value1][value2]...  ← no field names on wire!
─────────────────────────────────────────────

Key innovations vs v1:
  VarInt    — age=30 → 1 byte (was 4 bytes INT32)
  StringRef — "India" × 1000 → 1 table entry + 2B refs (was 5B × 1000)
  Schema ID — 4 bytes replaces all field names on wire
  Offsets   — precomputed → schema.get() is a direct memory read
```

---

## Repos

| Repo | Description | Status |
|---|---|---|
| [KRSON/krson-core](https://github.com/utkarshbanka/KRSON) | Rust core engine | ✅ v2.0.0 |
| krson-js-sdk | JavaScript / Node.js SDK | ✅ v2.0.0 |
| krson-wasm | WASM bridge (Rust → Browser/Node) | 🔄 In progress |
| krson-py | Python SDK | 📋 Planned |

---

## Quick Start — JavaScript

```bash
npm install krson
```

```javascript
import { Schema, FieldType, SchemaRegistry } from 'krson';

// Define schema once
const registry = new SchemaRegistry();
const schema = registry.register([
  { name: 'name',   type: FieldType.String  },
  { name: 'age',    type: FieldType.VarInt  },
  { name: 'score',  type: FieldType.Float64 },
  { name: 'active', type: FieldType.Bool    },
]);

// Encode
const buf = schema.encode({ name: 'Alice', age: 30, score: 98.5, active: true });

// Full decode
const obj = schema.decode(buf);

// Single field — 2.9x faster than JSON.parse + field access
const age = schema.get(buf, 'age');  // → 30
```

---

## Quick Start — Rust

```toml
[dependencies]
krson-core = "2.0"
```

```rust
use krson_core::{Schema, FieldType, SchemaRegistry, encode_with_schema, get_field_with_schema, KrsonValue};

let mut reg = SchemaRegistry::new();
let schema_def = Schema::builder()
    .field("name",  FieldType::String)
    .field("age",   FieldType::VarInt)
    .field("score", FieldType::Float64)
    .build();
let id = reg.register(schema_def);
let schema = reg.get(id).unwrap();

let buf = encode_with_schema(schema, &[
    ("name".into(),  KrsonValue::String("Alice".into())),
    ("age".into(),   KrsonValue::VarInt(30)),
    ("score".into(), KrsonValue::Float64(98.5)),
]).unwrap();

// Single field read — 50ns
let age = get_field_with_schema(schema, &buf, "age").unwrap();
assert_eq!(age.as_i64().unwrap(), 30);
```

---

## Build & Test

```bash
# Rust core
cargo test    # 13 tests, all pass
cargo bench   # benchmark vs JSON

# JS SDK
npm test      # correctness + benchmark
```

---

## Roadmap

- [x] v2.0 — VarInt, String Table, Schema ID, schema.get()
- [x] Rust core — encode/decode/get_field
- [x] JS SDK — full API
- [ ] WASM bridge — close encode/decode gap vs JSON
- [ ] Python SDK
- [ ] Go SDK
- [ ] AVX2/NEON SIMD (decode acceleration)

---

## License

MIT — [Utkarsh Keshari](https://github.com/utkarshbanka)
