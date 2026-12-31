# Optional local patch service

Signalweft runs entirely offline by default. The separate Rust Axum 0.8.9 and official ConnectRPC 0.10.0 service is opt-in, loopback-only, and never part of an audio callback. It does not transmit or record audio, provision resources, or require a service to use the rack.

The service accepts the browser's version-one patch document, with a 512 KiB payload limit, checked metadata, typed graph topology and controls, four macro banks, and bounded automation. It does not compile or play a submitted graph. A 64-hex-character caller-provided bearer credential is required for every patch method; there is no anonymous read, CORS policy, public bind option, or browser credential persistence. HTTP request sizes and document counts are bounded. The current service is intended only for a trusted local machine, not Internet deployment.

The official [ConnectRPC Rust build integration](https://github.com/connectrpc/connect-rust) generates Rust from the checked-in protobuf descriptor; routine builds don't need protoc installed. To regenerate from the authoritative schema with an existing compiler:

```sh
cd crates/patch-service
protoc -I proto --include_imports --include_source_info --descriptor_set_out=proto/patch.pb proto/patch.proto
```

Initially the service uses an in-memory store and compares the caller's expected revision atomically before writing. Creation uses revision 0; stale writes return an aborted/409 result without overwriting the newer patch. Listing returns metadata only. All tests use synthetic patch data and ephemeral credentials.

```sh
cargo test --locked -p signalweft-patch-service
cargo build --locked -p signalweft-patch-service
python3 scripts/check-patch-service.py
```

The last command runs a private local listener and closes only its own process. Starting the service manually requires setting `SIGNALWEFT_PATCH_TOKEN` to a private 64-hex-character value and supplying `--serve-local` to the executable. No external service or production deployment is configured.

## Explicit persistent storage

Use `--serve-local --database PATH` to select a new or existing Signalweft SQLite database. No default database path is created. The database uses an application ID and schema version; unrelated databases are rejected. Each ID retains its latest eight versions transactionally, with 128 patch IDs and a database page cap. `GetPatch` accepts a revision (zero means latest), and `ListVersions` lists retained metadata in descending revision order. Purged revisions report not found. SQL uses bound parameters, immediate transactions, and short busy timeouts. A bounded pool of four blocking operations keeps SQLite and validation off async scheduler threads. The loopback rehearsal verifies independent process restart and persistence in a temporary private database; unit tests also race independent database connections.

## Local-first reconciliation and permissions

An optional distinct 64-hex-character `SIGNALWEFT_PATCH_READ_TOKEN` permits reads and sync proposals but never writes. The owner credential retains write permission. Both must be chosen privately from cryptographically random bytes, not hardcoded; no token is printed or placed in a URL. Restarting with a different credential removes its old access.

`PlanSync` accepts a local patch and the last agreed base revision, then returns one of `in_sync`, `push`, `pull`, or `conflict` plus the observed remote revision. The comparison is exact document bytes, not a guessed merge. If both copies changed or the base is unknown/pruned, it returns conflict; if the local copy is unchanged, it proposes pull. It does not write either copy. A later explicitly chosen PUT still uses the returned expected revision; if another writer advances the record, the write fails. The client should similarly recheck the revision before applying a pull. No browser-to-localhost connection or background sync is enabled; this is the transport contract for a future explicitly configured client.

## Portable transfer and offline review

`ExportPatch` reads an exact retained source revision and returns a bounded version-one `signalweft.patch-transfer` envelope containing a source ID, canonical decimal revision, and the exact patch JSON string. It contains no credentials, recording, media bytes, file paths, or service URL. `ImportPatch` requires an owner credential and an explicitly chosen destination ID and expected destination revision; source provenance never authorizes overwriting that destination. Invalid, oversized, stale, or unknown-field transfers are rejected. The loopback rehearsal tests a full 512 KiB input and SQLite restart.

The browser can review an exported transfer file entirely offline and apply it only after an explicit action. It revalidates the patch and checks the current authored document, attachment generation, and both local draft slots before and after stopping audio. Another tab's observed draft change pauses autosave and invalidates a pending review; export unsaved local work before reloading. The service's compare-and-swap is transactional, whereas localStorage's optimistic check is not a distributed lock or a guarantee against simultaneous writes. No browser background sync, network credentials, or service connection is introduced.
