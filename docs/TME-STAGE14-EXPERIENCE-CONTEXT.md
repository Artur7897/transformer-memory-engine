# Stage 14 — Experience context foundation (experimental)

**Status:** source proposal on top of Stage 13. Rust compilation and the full
baseline/calibration suite are required on the Workspace Mini before acceptance.
No production Entity state is modified by this patch.

## Purpose and responsibility boundary

A Persistent Digital Personality needs to distinguish its own participation
and direct observations from information received, read, inferred or
reconstructed later. This does not claim subjective consciousness or prove an
observation to be true. The authorized runtime supplies structured descriptions
and trustworthy provenance, sensor/tool result references, time and session IDs.
The TME checks their structural and temporal consistency; it cannot authenticate
an arbitrary caller, validate a sensor's claims or make external I/O requests.

Identity, policy and execution remain outside the TME. The state container binds
the entity serial and state UUID; only authorized code should access that state.
Do not expose these interfaces to untrusted model output, the public web or
other tenants. A trusted host must distinguish an actual execution record from
a proposed/hallucinated model action. Reports about offline events must be
attributed as acquired knowledge, not retroactively called firsthand experience.

## Perspective, participation and provenance

| Perspective | Participation | Source kind |
| --- | --- | --- |
| experienced | actor / co_actor | runtime_action |
| observed | witness | direct_perception |
| read | recipient | document |
| communicated | recipient | human_report / model_report (informant required) |
| inferred | none | inference |
| reconstructed | none | reconstruction |

Perspective is independent of factual confidence, stability, retention,
inertia, memory level and relation weight. A directly observed failure may have
an incorrect explanation. Later interpretation is a separate record linked by
`related_experience_ids`, not a mutation of the original.

Each admitted record is a new existing-format Memory token with original text
and source bound by SHA-256, associated with a unique record ID, episode ID and
append sequence. Equal text from different events does not make the records
interchangeable. Existing legacy tokens are not reclassified or assigned
invented provenance. Event text is normalized by existing text ingestion; raw
video/audio etc. are not stored in the state. Store durable references to them
when appropriate. Sensitive references must not contain credentials.

## Time

The runtime opens a uniquely identified session and advances its continuously
confirmed operating interval using explicit confirmations. A model change can
end one session and begin another with the same stable runtime ID and new
model ID. Clean termination requires a final confirmation if exact elapsed time
is wanted. After a crash, mark the old session interrupted at its last confirmed
timestamp, then start a new one. Do not extend the old interval to recovery
time; the shutdown time is unknown. Unconfirmed time is not counted as known
runtime time. Sessions cannot overlap or be silently reopened.

Four timestamps distinguish event time (possibly unknown), observation time,
availability time and record time. Direct experiences must occur within their
recording session; late imported logs should be stored as read, communicated
or reconstructed information unless a future trusted delayed-ingestion
protocol can establish their firsthand origin. This conservative first version
does not support backfilling direct observations after a session closes.

Query results include the original runtime/model IDs and cumulative confirmed
runtime time at observation, not the current model identity. Queries respect
the record-time cutoff. Episode IDs and record sequences preserve order across
sessions, including same-millisecond events. The clock timeline is a
retrospective record of host-attested intervals, not a sensor for subjective
duration. No clock-only decay or new retention rate is introduced.

## Perception and creative process

Perception cues carry channel (text, vision, audio, interaction, sensor,
temporal), feature name and supplied attention value in [0,1]. These are
descriptions of the runtime's input; they are not emotional or factual truth.
A description of a smell is a report/text unless a real sensor produced the
input. Captured speech, sound, generated output, vision and robotic interaction
can be represented by their respective trusted source and channel.

The per-entity perception profile is a history of explicit, evidence-linked
preference reviews. A review names a feature actually present in a recorded
experience, gives a reviewed weight and reason, and cannot reuse the same
experience/feature to apply another update. Prior attention values stay intact.
The profile as of a cutoff returns the latest reviewed weight for each feature.
It is available to the runtime to guide future perception. Repeated distinct
records may still derive from one underlying source; review orchestration must
check independence. Automatic adaptation, feature extraction, initialization,
combination with Memory weights and calibrated adjustment rates are not
implemented or assumed here.

Creative process metadata distinguishes created/copied/edited/co-created and
retains artifact reference, selected choices and rejected alternatives. A
creative record denotes the entity's action on an artifact, not ownership or
proof of originality.

## Existing Memory integration

- Uses existing text ingestion, Memory tokens, structural anchors and the same
  graph/activation mechanisms; one new document per experience in this first
  version. Experience records are not automatically high-retention or
  permanent anchors; the document root is an ordinary structural anchor from existing ingestion. Explicit new trigger connections use existing relation
  weights provided by the caller; repeat connects cannot reinforce them.
- JSON search/acquisition/session/workflow results in text-ingestion-bridge
  now include experience_context. Legacy tokens return an empty array, meaning
  unknown/unrecorded perspective, not inferred self-experience. The plain
  recall command refuses experience documents to avoid dropping provenance.
  Other legacy consumers must opt into the new context-aware API before using
  the new state in production.
- Legacy exact-text abstraction excludes tagged tokens and its direct preview
  rejects them. This is intentionally conservative until a review protocol
  preserves individual perspective/lineage at the abstract level. No original
  is deleted. Ordinary Stage-13 abstraction remains available for untagged
  memory; later provenance-aware abstraction and reacquisition/forgetting
  require separate work.
- Learning-B rankings, existing inference/transition evidence and all
  Activation/Stability/Retention/Inertia mechanisms remain unchanged.
  Relation Anchors, Anchor Dissolution, Continuous SLEEP Cycle, flexible
  source selection and skill integration remain separately tracked work.

## Storage

The existing CHIMERA header magic stays CHIMTME1. States without experience
context remain version 1. The first successful context write uses version 2,
which current code can read but old Stage-13 container readers reject. This
prevents an old binary from loading and silently discarding the new metadata.
There is no automatic conversion of Lucy or any other existing state. Use
only the new build on a version-2 state. The unversioned legacy JSON save/load
API refuses nonempty experience context. Keep an independent backup before
upgrading any real state; do not downgrade a version-2 file by changing its
header. File checksums detect corruption, not malicious tampering by a host
with write access. Storage remains full-file atomic replacement, not an
incremental journal; queries and validation scan records and sessions, and writes stage a full clone. Scalability has not been measured.

## Example CLI flow (isolated synthetic state only)

`experience-context-bridge <command> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>`

Commands:
- create: `-` (fresh dedicated test state, refuses overwrite)
- session-begin: `{"id":"s1","runtime_id":"fixture","model_id":"model-a","at_unix_ms":100}`
- session-confirm: `{"id":"s1","at_unix_ms":200}`
- session-end: `{"id":"s1","end":"interrupted"}` or clean
- ingest: object containing experience (ExperienceInput) and document
  (anchor_id, title, anchor_vector, segment_id, text, vector); document source
  is taken from source_reference. Token IDs and document IDs must be new.
- connect: `{"from_token_id":"existing-trigger","experience_id":"event-1","initial_weight":0.5}`
- query: `{"episode_id":"episode-1","cutoff_unix_ms":200,"limit":20}`
  (optional token_id, perspective, channel and feature filters)
- timeline: `-` (read-only host-confirmed sessions)
- profile-review: PreferenceReview (explicit evidence-bound change)
- profile: `{"cutoff_unix_ms":200}`

No command defaults to an entity path, runtime, or serial. Synthetic numeric
values here and in the test fixtures are not recommended calibration values.

## Acceptance

1. Run `cargo test --locked --all-targets` on an isolated *unchanged* Stage-13
   archive first and keep its output.
2. Apply this patch to the separate test source tree; run the same command,
   including the new experience_context integration suite.
3. Exercise the bridge with a new isolated state. Compare direct experience and
   acquired information containing identical words, offline recovery, epoch
   ordering, model change, profile update, creative choice, legacy container
   upgrade, failed writes and graph-triggered retrieval.
4. Only after the baseline and new tests pass, build the longer simulations.
   No LLM is required for these structural tests; live adapter/model validation
   and long-horizon behavior remain later stages.
