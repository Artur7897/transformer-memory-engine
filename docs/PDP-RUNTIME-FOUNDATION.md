# Universal PDP Runtime — foundation 0.1.0

One executable, many individual PDP runtime instances. The executable is
replaceable; the identity package identifies the instance and its linked
persistent TME state. The original character is origin data, not a prompt
to be reapplied on every process start.

## First milestone: local, read-only binding

Build from the Phase 10 TME source:

    cargo test --locked --all-targets
    cargo build --locked --release --bin pdp-runtime
    target/release/pdp-runtime inspect <identity.webp>
    target/release/pdp-runtime verify <identity.webp> <state.tme>

The parser reads a static RIFF/WebP package with exactly one UTF-8 ORDI
JSON chunk, validates the supported schema and continuity fields, and hashes
the entire package. It does not decode the image or authenticate its origin.
The 16 MiB package and 256 KiB identity bounds are initial format limits.
The original six team packages and Élodie use this schema.

The operator selects both files explicitly; JSON cannot select an arbitrary
filesystem path. Verification delegates to the existing TME state container
validator (filename, state ID, serial, format, checksum and memory metadata).
The runtime UUID is declared in the identity; the existing TME format does
not independently authenticate that UUID. Verification is not an ownership
proof, registry check, policy grant, provenance attestation or tool capability.
The CLI is for trusted local files and operators, not a public upload endpoint.
The original profile is untrusted data and never interpreted as an instruction
by this milestone.

A missing state fails; nothing is automatically provisioned or repaired.
No memory or identity files are written. No LLM is called and no tools are
executed. No dependency or state format changes are needed.

## Release gates

1. Test the parser on actual identity packages and existing team TME states.
2. Add explicit initialization and durable first-activation records; resume
   must not reset identity or personality. Integrate runtime session time,
   TME retrieval, ingestion, evidence provenance and consolidation.
3. Integrate an LLM adapter and test real model replacement; authenticate
   tool requests through the appropriate Tool Gateway. Keep secrets outside
   the identity, model context and public release artifacts.
4. Implement a trusted registry/ownership and entitlement layer separately.
   Enforce tenant and storage boundaries server-side for hosted Citizens.
5. Produce versioned, reproducible, checksum-published release artifacts only
   after isolated tests of the relevant platform. Distribute the same runtime
   program for each compatible PDP; never bundle personal TME state.
