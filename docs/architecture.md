# Architecture

## Purpose and boundary

The crate captures operational events for a crop and its field, then preserves their order in a verifiable ledger. It is an in-memory domain library with a JSON snapshot boundary; persistence, identity management, authorization, trusted time, and regulatory interpretation belong to the integrating application.

## Domain model

`RecordDraft` identifies one event with a unique record ID, field ID, crop, operator, Unix timestamp, and a typed `Operation`. Operation variants model planting, irrigation, fertilization, crop protection, harvest, soil testing, and field inspection. Dedicated variants make the measurements and required metadata explicit rather than hiding them in an untyped property map.

Validation runs before append and again when importing entries. It rejects blank, padded, oversized, or control-character text; negative timestamps; non-finite or out-of-range measurements; missing inspection findings; and duplicate event IDs. Quantities use explicit units in their field names.

## Append-only ledger

`Registry` owns a private ordered `Vec<Entry>` and set of used record IDs. Callers can inspect an immutable slice and add records only through `append`. For each append:

1. Validate the draft and check that its ID has not been used.
2. Allocate the next one-based sequence and use the prior entry's digest (or 64 zeroes for genesis).
3. Serialize the sequence, prior digest, and typed record in a fixed struct-field order.
4. Compute SHA-256 over the versioned domain tag `eco-agriculture-audit-registry:v1\0` and those bytes.
5. Store the immutable entry with its sequence, prior digest, record, and lowercase hex digest.

This makes edits to retained entries, reordering, internal deletion, and insertion detectable when the full chain is verified. It cannot detect removal of a valid tail or replacement of the entire exported ledger and all its hashes; external anchoring or signed snapshots are required for that stronger threat model.

## Import, verification, and export

`verify` checks sequence continuity, predecessor links, record validity, ID uniqueness, and every digest from genesis through the final entry. `from_entries` and `from_export` enforce the same checks before constructing a registry. JSON snapshots use schema version `1`; unknown versions are rejected.

`export_json` uses stable struct ordering and pretty JSON with a trailing newline. Given the same registry and crate serialization version, repeated exports are byte-for-byte identical. The schema version and hash-domain version are explicit compatibility boundaries; changing serialized hash material requires a new domain/schema version.

## CLI and operations

The binary appends sample planting and irrigation records, verifies the completed chain, and writes the portable snapshot as JSON to standard output. Redirect the output to a controlled, versioned storage system when integrating the library; this example intentionally does not write operational data to disk on its own.

## Validation strategy

Unit tests cover ordering and links, agricultural range validation, unique IDs, deterministic export and round trips, schema-version rejection, and detection of altered records and broken predecessor links. CI additionally runs rustfmt, Clippy with warnings denied, all tests, and a build.
