# Stage 17 — Adaptive Information Acquisition (experimental)

## Scope

Build on Stage 13's persisted feedback acquisition and Stage 14's epistemic
provenance without changing the existing ranking formulas, retention, anchors,
skill tokens, weights or Tool Gateway permissions. This is an opt-in coordinator
around the existing graph and global retrieval primitives, not another memory
index. The Stage 13 acquisition API and its bridge remain available unchanged
apart from adding Host as a possible external information source.

The runtime supplies a specific question, its informational need, a query
embedding, optional known anchor, an explicit budget and available source offers.
The coordinator does not infer a gap category from free text. A separate bounded
attempt ledger is necessary for anchorless orientation, source choices and
external failures: the older graph session requires an existing anchor and does
not represent these events. Search computation is shared, not duplicated.

## Needs and source selection

| Need | Meaning |
| --- | --- |
| retrieval_failure | The information may be present but a previous retrieval failed. |
| information_gap | Necessary information is missing or insufficient as reported by the runtime. |
| freshness_requirement | A new observation within an explicitly supplied time window is required. |
| contradictory_evidence | Conflicting evidence requires further context, preferably a primary source. |
| personal_experience | Seek the entity's own recorded experience; another entity's report is only a clue. |
| orientation | An entity can request initial guidance even with an empty state and no anchor. |

Source routes: internal_graph, internal_global, or an external route with kind
and opaque source identifier. External kinds are library, runbook, api,
other_entity, web and host. Tool Gateway or another authorized host mechanism
must check identity, scope, data disclosure, live permission, limits and result
provenance before any actual external action. A route is never authorization.
The Host route is a request to the host interface, not a bypass of its controls.

Every offer carries availability, task fit (direct/clue), freshness capability
(current_capable/historical/unknown), source basis (primary/secondary/unknown)
and estimated cost units and latency in milliseconds. These are runtime-supplied
catalog/estimate fields, not measured performance or authenticated claims.

- A fresh-information request treats cached memory and sources not marked
  current-capable as clues, regardless of offered fit.
- A personal-experience request treats external reports as clues. A sufficient
  context receipt requires an internal candidate with actual Stage 14
  autobiographical metadata available and recorded by the assessment time.
  This does not make an arbitrary semantic match relevant or true.
- For contradictory evidence, non-primary sources are clues. This distinction
  is catalog guidance, not verified source independence or resolution of a
  contradiction.
- Among eligible offers, direct precedes clue. Then compare estimated cost and
  latency in the selected order, source basis and a stable route identifier.
  The two profiles (lower_estimated_cost, lower_estimated_latency) are explicit
  experimental alternatives, not calibrated numeric confidence scores.
- The planner does not perform any graph or global retrieval. Advance executes
  only the currently selected internal route or reserves the external route.
  A higher-ranked external source does not require exhausting memory first.

The graph route reuses acquisition_preview and its depth-relative bounded
delivery. The global route reuses retrieval_priority_preview, including
disconnected tokens. Search scoring remains the existing experimental baseline.
Both avoid returning previously delivered IDs in the current search revision.
A no-candidate result means **no unseen candidates in the inspected scope**.
It does not prove a fact absent from memory or from the world.

## Feedback, budgets and recovery

The persistent ledger records selections, estimated costs, attempt numbers and
outcomes. Requests allow 1–64 attempts, 1–8 graph depth, 1–20 returned tokens,
and explicit cumulative estimated cost/latency budgets. At most 32 distinct
source offers are accepted per decision. An empty internal search consumes an
attempt and its estimate, and excludes that route until a valid new search
revision. Each external route is reserved at most once in a session. A transient
failure can be investigated or retried in a new explicitly scoped session; this
version does not silently retry. An external attempt awaits an attributable
result before another attempt or closure. After a restart, reconcile the pending
attempt with the host's records instead of repeating it.

External outcomes:

- found
- ambiguous
- not_found
- source_outdated
- unauthorized
- tool_error

Every outcome retains its receipt/reference and receipt time; a source
observation time can be unknown. A direct Found response for a freshness request
must carry an observation within the request's specified maximum age at receipt.
The same freshness window is checked at the caller's closure assessment time.
The host supplies truthful timestamps; no wall-clock or authenticity assumption
is made by the engine. A stale response can be retained as SourceOutdated.

Only Found or Ambiguous may supply a valid, changed, same-dimensional embedding
as a clue. The cue creates a search revision; previously delivered tokens may
be rediscovered, but earlier attempts, costs and receipts remain. Reused
references cannot repeatedly initiate a new revision in one session. No external
result is automatically admitted to memory, credited as independent evidence,
or transformed into personal experience. Updated content goes through existing
experience, ingestion and admission mechanisms separately. An empty search
remains exhausted within its current revision even if unrelated memory is later
ingested; start a new session or provide a qualified changed cue to reconsider.

Status distinguishes ready, awaiting_external_result, budget_exhausted,
no_eligible_source and closed. Inspect exclusion reasons and the attempt ledger
to distinguish unavailable, already attempted, missing anchor, no unseen
candidates in scope and exceeded estimate. No Eligible Source is not universal
source exhaustion. Results are delivered only through advance, not a plan.

A caller may explicitly close as context_sufficient, unresolved or cancelled,
with an assessment timestamp. Sufficient requires at least one potential
direct result; the engine does not establish semantic truth, correct answers,
competence, or independent corroboration. Pending external attempts must first
receive an outcome (including a host-confirmed failure). Candidate IDs are
references to existing tokens, not text or a new evidentiary assertion. Use the
existing retrieval and experience interfaces to inspect content and provenance.

## Compatibility and operational limits

Stage 17 sessions are opt-in. The existing state container uses version 5 only
when adaptive acquisition metadata exists; versions 1–4 remain readable.
An older reader must reject version 5. Legacy JSON saves/loads are disallowed
for extended metadata. Each mutation requires ACTIVE and existing atomic
state-container update. Read-only inspection is also available outside ACTIVE.
The host is responsible for serializing actual work, reconciling pending
dispatches and protecting state/receipts. No remote authentication is provided by
this local CLI. Offers and receipt timestamps are assertions from the trusted
runtime interface, not security decisions.

Estimates are not monetary units, enforced execution deadlines or measured
resource limits. Internal ranking may scan the graph or entire state; current
storage still clones/validates/rewrites whole containers. Historical search receipts preserve token IDs even if later missing; a missing
anchor makes the graph route unavailable. Stage 17 does not remove any tokens.
The per-session attempt limit does not bound the lifetime number of sessions; archival and
large-state benchmarks remain research tasks. No automatic external calls,
forgetting/deletion, sleep execution, skill promotion or knowledge rewrites.
The current state represents information already admitted by the host; historical
simulations must advance the admission timeline rather than preload future
information into the memory being searched.

## Local bridge

Use a dedicated experimental state UUID and serial. Never point the bridge at
a production entity during calibration.

    adaptive-acquisition-bridge <start|plan|advance|result|status|close> <state-dir> <uuid> <entity-serial> <json-file>

Start accepts an AdaptiveAcquisitionRequest:

    {
      "id": "current-block",
      "question": "What is the current indexed block?",
      "need": "freshness_requirement",
      "anchor_id": null,
      "query_vector": [1.0, 0.0],
      "max_depth": 3,
      "batch_size": 5,
      "max_attempts": 8,
      "max_age_ms": 60000,
      "max_estimated_cost_units": 100,
      "max_estimated_latency_ms": 10000,
      "profile": "lower_estimated_latency"
    }

The numbers and vector above are synthetic examples only. The runtime
provides an actual compatible embedding and task-appropriate budgets.

Plan/advance accept:

    {
      "session_id": "current-block",
      "offers": [
        {
          "route": {"kind":"internal_global"},
          "available":true,
          "fit":"direct",
          "freshness":"historical",
          "basis":"secondary",
          "estimated_cost_units":1,
          "estimated_latency_ms":5
        },
        {
          "route":{"kind":"external","source_kind":"api","source_id":"registered-indexer"},
          "available":true,
          "fit":"direct",
          "freshness":"current_capable",
          "basis":"primary",
          "estimated_cost_units":2,
          "estimated_latency_ms":200
        }
      ]
    }

A committed external reservation returns an attempt number. After separate
authorization and execution, result accepts a host-provided receipt:

    {
      "session_id":"current-block",
      "attempt_number":1,
      "result":{
        "outcome":"found",
        "reference":"fixture:receipt-1",
        "observed_at_unix_ms":950,
        "received_at_unix_ms":1000,
        "new_query_vector":null
      }
    }

The receipt example uses synthetic time and implies no actual API call.

Status accepts {"session_id":"current-block"}. Close accepts:

    {"session_id":"current-block","closure":{"reason":"context_sufficient","assessed_at_unix_ms":1000}}

## Verification and subsequent work

Run the unchanged regression suite and the Stage 17 fixtures on a separate
source copy. Check source ordering, empty-memory orientation, depth-limited
versus global retrieval, missing and stale information, primary-source
preference, reactivation without admission, denial/error outcomes, cumulative
budgets, autobiographical boundaries, phase gates, state integrity and pending
recovery. Compare selection profiles and actual retrieval resources in
long-horizon simulations. Real Tool Gateway/Studio Server dispatch and verified
source responses belong to the subsequent authorized runtime integration.
Learning B Skill Lifecycle remains separate Stage 18 work.
