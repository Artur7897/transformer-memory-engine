# Stage 16 — Continuous SLEEP Cycle (experimental)

## Purpose

SLEEP is not an all-or-nothing shutdown or a deadline-driven task. A complete
memory inspection may span many idle periods. Resume at the persisted cursor
rather than restarting at the first token. Remain interruptible between steps
and, after a completed inspection, start a new round when the runtime permits.

This is an opt-in scheduler and deterministic inspection foundation. It is not
an implementation of complete semantic consolidation, automatic decay,
reclassification, acquisition, or lifelong memory calibration.

## Scheduling contract

- Enable in ACTIVE. Existing states keep the previous workflow until enabled.
- The host/runtime determines whether it has zero active tasks and an inactive
  LLM, using the existing lifecycle contract. TME does not discover host activity,
  start or stop the LLM, create a background process, or prevent external callers
  from submitting work. The host must coordinate steps with foreground work.
- Create a stable, ordered manifest of work identities at the start of each
  round. Each item reads the current state, not a frozen copy of its content.
- A step consumes 1–1,024 work items and commits the cursor, review receipts and
  exact operation-counter acknowledgement atomically. Every step stops after at
  most one round completion. An empty scope reports idle, not an invented round.
- When interrupted, pause to STANDBY or wake to ACTIVE. The last committed cursor
  and review queue remain after a process restart. A step already executing must
  finish its transaction or fail; it is not preemptible mid-transaction.
- Newly ingested work is included at the next round boundary. If a changed or
  newly inserted target needs earlier inspection, the runtime can explicitly
  queue it in ACTIVE. Priorities are deduplicated and limited to 1,024 items;
  alternate priority and normal work when both exist, including at budget one.
  Priorities may be visited again in the normal sequence.
- Continuous mode remains pending after a completed round. Disable in ACTIVE
  to restore the previous workflow; preserve checkpoints and findings.
  completed_cycles measures this scheduler, not legacy completed_sleep_passes.

The manifest enumerates tokens, relations, transitions, legacy experience
records, contextual evidence, Stage 14 experience entries, Stage 15 significance
anchors and abstraction records. It also enumerates exact-text duplicate groups.
An identity may refer to a removed entry, which is revisited safely.

## Reflection and SLEEP

Targeted Reflection (preview_sleep_target) and the scheduled SLEEP step use
the same local inspection kernel. Reflection is read-only. The previous
whole-memory Reflection API remains available for compatibility. Neither mode
makes a truth decision from contradictory transition evidence.

| Inspection | Result |
| --- | --- |
| Pending operations | Acknowledge only the exact current counter; never change activation, weights or retention. |
| Mixed transition | Retain both observed and missed evidence; review candidate only. |
| Unresolved legacy experience | Retain the finding until an outcome is recorded through the existing API. |
| Exact text/source duplicate | Candidate only, with protected experience and anchor tokens excluded; never merge or delete automatically. |
| Significance anchor | Candidate for evidence-based reassessment through Stage 15; no automatic change to strength, stability or weight. |
| Other enumerated records | Identity traversal and existing structural validation only; semantic review remains a future integration. |

Large duplicate groups share a representative across chunks of at most 128
members. The current content, source, and protections are checked again at
inspection. The legacy assessment still reports whole exact-match groups.

Each outstanding finding carries a target identity, input fingerprint and
first/last inspection round. Identical findings do not generate repeated
newly-pending entries. The runtime may acknowledge a specific fingerprint as
reviewed without change in ACTIVE. This is a receipt, not a resolution, evidence
or approval to change memory. The receipt is invalid when the local inputs
change, and the next inspection reopens the finding. Explicit reopening handles
new context not represented in those local inputs. An anchor fingerprint avoids
unrelated operation-count or activation changes. A duplicate receipt refers to
the inspected chunk, and membership changes are rechecked on subsequent rounds.

The scheduler does not automatically invoke a language model, a specialist,
Stage 15 review, semantic abstraction, forgetting, external acquisition or any
tool. These remain separate validated mechanisms. The host must choose which
unreviewed findings to address, and attach real evidence where required.

## Storage and resource limits

State containers use version 4 once scheduler metadata exists. Version 1–3
states remain readable; older readers cannot read version 4. Legacy JSON saving
and loading reject version-4 metadata. Scope and findings remain on disable.
Use an explicitly scoped test state, not an entity's real memory, during
experimentation.

The current implementation uses the existing atomic whole-container update and
file lock. Manifest creation, grouping/index lookup, validation, cloning and
serialization may scan or copy substantial parts of state. Work-item and
duplicate-group bounds are not hard CPU time, memory, or I/O quotas. A full
manifest consumes storage proportional to the number of items; no large-state
performance or storage-efficiency claim is made. Benchmark and calibrate before
considering production use. Corruption checks are structural and checksums are
not authentication.

## Bridge

Run against an explicitly authorized test-state UUID and Entity serial. Existing
state-container checks apply. The adapter does not authenticate a remote caller.

    sleep-cycle-bridge <command> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>

| Command | Input |
| --- | --- |
| enable, disable, pause, wake, status, findings | - |
| begin | {"active_tasks":0,"llm_inactive":true} |
| step | {"budget":16} |
| priority, inspect | A target, e.g. {"kind":"token","id":"example"} |
| reviewed, reopen | {"target":<exact target from finding>,"fingerprint":"<exact fingerprint>"} |

inspect is read-only and ACTIVE-only. Duplicate groups are derived by the
scheduler, not supplied as priorities or Reflection targets. findings returns
the current retained candidates and their receipts. A successful mutating
command emits a receipt only after the atomic state update. The runtime must
honor the idle contract; the CLI's begin arguments are assertions, not measured
host telemetry.

## Verification

Run the Stage 13–15 regression suite and tests/sleep_cycle.rs against isolated
fixtures. Verify cursor persistence and failed-transaction rollback, stable
round boundaries under ingestion, priority fairness, exact acknowledgement,
unchanged/reopened findings, protected duplicate groups and old/new state
versions. Next, run accelerated long-horizon simulations with mixed workloads,
many interruptions, new evidence, changing anchor significance and growing
states. Compare resource use and eventual coverage. No semantic quality or
months/years of successful operation follows merely from passing unit tests.
