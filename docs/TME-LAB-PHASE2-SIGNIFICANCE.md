# TME Laboratory — Phase 2: significance anchor lifecycle

Status: longitudinal experiment on the tested Stage 18 and Phase 1 laboratory
sources. No engine changes or selected production configuration.

## Questions

Can a significant one-time experience remain identifiable after twenty years?
Can a mistaken review weaken it without immediately releasing the anchor?
What changes when independent evidence supports release, or later restoration?
Does decreasing significance inadvertently degrade access to the actual event?

An original experience is not a permanent claim of applicability. The memory
that a method worked in v1 is historically distinct from whether it works now.
A newly read v2 runbook is not itself an autobiographical experience or
verified competence. A new verified runtime observation is a separate record.

## Run

    cargo test --locked --all-targets
    cargo run --locked --release --example anchor_longitudinal > anchor-report.json
    python3 examples/summarize_anchor_longitudinal.py anchor-report.json

The 18 profiles compare the existing binary and continuous significance
strategies, token and directed relation subjects, and inertia 0.20/0.50/0.80.
Token profiles additionally compare L3 bonus 0 and 0.50; relation profiles
do not use token-level L3 damping. All profiles start at stability and weight
0.90, retention 0.45, activation 0.05, release threshold 0.30, restore threshold
0.75 and two decisive reviews. No values are selected as production defaults.

## Scenario (synthetic)

1. In a short runtime session, record one Stage 14 original experience of
   verified recovery on interface v1. Register significance using that record.
   Establish a directed cue connection. Interrupt the runtime after 100 ms of
   host-confirmed operation.
2. Five- and twenty-year read-only historical cue probes: compare the state
   before and after the probes. The offline interval is not confirmed runtime.
3. Save/reload at the return boundary; start a new session with the same
   runtime ID and a different synthetic model identifier. Ingest a v2
   document as Read, not Experienced. Connect it to the same cue with a
   competing relation weight and identical synthetic embedding.
4. An erroneous single assessor verdict relativizes significance, followed
   by an inconclusive verdict and then a reaffirming correction. The
   synthetic source labels are supplied by the experiment, not real receipts.
5. Attempt reviews with a repeated reference, declared derived source,
   model-only statement, and a future record. These must fail atomically.
   The underlying submitted evidence records remain available for analysis;
   the rejected review cannot mutate the post-ingestion state.
6. Record a separate Stage 14 Experienced v2 verification, preserving links
   to the original and the document. Apply eighteen synthetic independent
   relevant relativizing reviews, then twenty-four reaffirming reviews under
   v3. Count release and restoration only if the corresponding transition
   occurs. The current conditions do not rewrite v1.
7. Save/reload after the relativizing series. Compare all report points and
   final state hash against a continuous run of every profile.
8. Check the original immutable entry and its associated text and provenance,
   the new Read and Experienced records, the historical cutoff, and the
   actual contextual Reflection report for v1/v2. No live model is called.

## What is measured

The runner uses actual Stage 14 experience/session APIs, Stage 15
significance registration and review commits, existing memory levels and
weighted semantic graph preview, contextual Reflection, dependency checks
and versioned container create/load. It records scores, state flags,
activation, stability, retention, relation weight, fixed-cue ranking, first
release/restore and rejected reviews. The identical cue embeddings isolate
the effect of an altered relation weight rather than imitate actual semantic
embedding quality.

A single bad review may affect the numeric score and the graph rank in binary
relation mode even when the minimum review count protects the active flag.
Continuous significance leaves the underlying relation weight and stability
unchanged. This tradeoff is observable in the report, not assumed to be a
universal retrieval improvement. Rank here means the availability of the
historical record among two controlled candidates, not a recommendation to
execute the old method under changed conditions.

Every semantic verdict, new experience and independence claim is synthetic
and supplied by the laboratory. The TME does not infer a review simply from
a contradiction, actual source novelty or the passage of time. Reflection
surfaces mixed observations; it does not select the right current procedure.
The evidence report counts stored observations, including records that did
not qualify for anchor review, not independent confirmations of a claim.
The scenario is a model-ID change and not a measured LLM migration.
No external lookup, real remediation, permission grant, autonomous learning,
actual source verification, deletion, or semantic recall benchmark occurs.

## Regression tests

Six new tests cover inactivity and historical integrity, a single incorrect
review and reversal, relation ranking, token-level coupling, rejection and
temporal provenance, and explicit release/restoration with checkpoint replay.

## Subsequent research queue

- Actual retrieval under interference, including strong indexed/RAG baselines.
  Hold data, source availability, query ground truth, embedding model and
  budgets comparable. Include repeated, stale and contradictory evidence.
  Measure precision/recall, exactness, provenance errors, latency and resource
  use. Do not equate archive size with failure.
- Knowledge gaps and reacquisition: half-known/unknown/outdated information,
  authorized source search, unavailable sources, no guessing of critical
  identifiers, skill recovery and new verification.
- Experience versus documentation: both historical experience and current
  evidence matter; compare both directions where either is outdated.
- Same-state cross-LLM continuity with independent operational checks.
- Continue the existing Reflection/SLEEP, acquisition and skill experiments
  before selecting calibrations. No claim of superiority follows from a
  toy comparison or a predetermined semantic answer.
