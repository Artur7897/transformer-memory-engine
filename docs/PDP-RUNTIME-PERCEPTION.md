# Universal PDP Runtime — Temporal Perception Laboratory (0.3.0)

This stage imports validated local lifecycle observations into the selected TME
state. It is not a model adapter, a production activation, an ownership proof,
or a claim about subjective experience.

```sh
pdp-runtime perception-status <identity.webp> <state.tme>
pdp-runtime perception-sync <identity.webp> <state.tme> <runtime-dir>
```

Status is read-only. Sync is an explicit local operator action after the
runtime process has stopped. It requires the existing lifecycle lock and
validated snapshot slots, holds the lock through the TME transaction, and
does not implicitly start a runtime. A killed process leaves an active
checkpoint, not proof of liveness; interruption is identified on the next
start. The exact shutdown timestamp remains unknown.

The structured TME ledger stores first activation, the latest measured
checkpoint, completed session receipts, confirmed duration, uncertain
intervals, and clock regressions. Offline wall intervals are not credited
as runtime. A checkpoint's wall timestamp is not an assertion that all
preceding seconds were confirmed. An interruption report references the last
persisted checkpoint and next observed start, not a fictional shutdown time.

## State compatibility and trust

- A state without a perception ledger retains its former format version.
  Import promotes it to v7; the new reader accepts versions 1–7. Older
  readers cannot open v7. Use a laboratory copy and retain the original.
- TME state UUID, serial, runtime UUID and package hash must agree with the
  imported binding. Existing semantic tokens are preserved.
- Exact replay does not rewrite the state. Stale or conflicting receipts,
  missing contiguous history, corrupt snapshots and counter regressions
  are rejected. The journal stores only 32 recent completed sessions;
  import at least that often. The ledger currently caps completed receipts
  at 100,000, after which explicit archival design is required.
- The lock and checksum are local consistency mechanisms, not blockchain
  authentication or distributed exclusivity. Trusted administrators can
  replace files or select different copies; use one canonical runtime directory
  per state. The sync path rejects conflicts with already imported evidence.
- Runtime time is recorded separately from the semantic experience model:
  no fabricated embeddings, continuous wall intervals, learning credits,
  skills, or TME memory cycles are generated. The existing semantic
  `confirmed_runtime_ms(cutoff)` query is unchanged. Future model-context
  integration must use this structured evidence explicitly.
- This laboratory does not expose a tool gateway, execute models, authorize
  agents, or automatically mutate TME at every heartbeat. The lifecycle
  journal remains the crash-recovery mechanism.

## Regression tests

`cargo test --locked --test pdp_perception` checks persistence, idempotency,
interruption recovery, uncertainty handling, active locking, history bounds,
identity binding, rollback and corruption. Continue with the complete existing
test suite before installing the binary.
