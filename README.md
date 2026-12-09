# ECO Agriculture Audit Registry

A small, dependency-light Rust library and CLI for recording crop and field operations in a verifiable, append-only audit ledger.

Each event is validated against agricultural rules, assigned a sequential position, and SHA-256 hashed together with the preceding event hash. Records cover planting, irrigation, fertilization, crop protection, harvest, soil tests, and field inspections. A JSON export can be re-imported only after its complete chain has passed verification.

## Run the sample ledger

```powershell
cargo run
```

The CLI validates two example field events, verifies the chain, and writes deterministic JSON to standard output.

## Use the library

```rust
use eco_agriculture_audit_registry::{Operation, RecordDraft, Registry};

let mut registry = Registry::new();
registry.append(RecordDraft {
    record_id: "field-12-planting-001".into(),
    field_id: "field-12".into(),
    crop: "spring-wheat".into(),
    operator: "A. Farmer".into(),
    occurred_at: 1_773_561_600,
    operation: Operation::Planting {
        seed_lot: "lot-2026-04".into(),
        area_hectares: 12.5,
    },
}).expect("valid planting record");

registry.verify().expect("valid ledger");
let portable_json = registry.export_json().expect("JSON export");
let restored = Registry::from_export(&portable_json).expect("valid exported ledger");
assert_eq!(registry.entries(), restored.entries());
```

## Record validation

- IDs, crop, operator, and operation-specific text must be non-empty, printable, unpadded, and at most 128 bytes.
- Event timestamps are Unix seconds and cannot be negative.
- Applied quantities and planted area must be finite and positive; fertilizer nutrient mass cannot exceed product mass.
- Soil pH and organic matter are bounded to 0–14 and 0–100 percent, respectively.
- Inspections must include at least one finding.
- Record IDs are unique within a registry.

These are input-quality checks, not a substitute for local agronomic, regulatory, or safety review.

## Integrity and export

Entries are only exposed through an immutable slice; additions happen through `append`. The hash binds the sequence, preceding hash, and full typed record using a versioned domain tag and SHA-256. The initial preceding hash is 64 zeroes. `verify`, `from_entries`, and `from_export` check sequence continuity, unique IDs, record validity, every link, and every digest. JSON export has a schema version and stable field ordering for reproducible output. As with other unanchored hash chains, tail truncation or replacement of the entire ledger cannot be detected without an externally retained checkpoint or signature.

This crate provides an in-memory ledger and portable JSON snapshots; it does not claim that a local file or a single operator is a trusted timestamp authority. Store exported snapshots in access-controlled, versioned storage for operational use.

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --all-targets
```

See [architecture](docs/architecture.md) and the [project page](https://simoouahbighalinoa.github.io/eco-agriculture-audit-registry/).
