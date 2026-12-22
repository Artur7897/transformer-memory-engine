# TME Lab Phase 9 — Adversarial Longitudinal Testing

**Base:** Phase 8, user-verified revision 6ad504e.
**Status:** adversarial experiments; no production changes or assertion of real source independence.

## Aim

Expose limitations rather than optimize away negative findings. Separate an
experimental host assessment policy from intrinsic TME guarantees. Isolate
false corroboration, late evidence dependencies, evidence reuse across
review windows and global relation-weight interference across contexts.
Test whether earlier method A can become relevant again after method B
was supported, including continuous significance anchor restoration.

## Experiment A: evidence challenge matrix

16 deterministic cases compare the Phase 7 host assessment (interface
version only) to a stricter, experimental host wrapper. The underlying TME
contextual evidence, dependency graph, temporal auditing and state
container are unchanged.

Positive and negative observations are the valid decisive controls. The
remaining cases intentionally require an unresolved outcome in the fixture:

- Same interface but different or missing deployment context.
- Earlier receipt reference replayed under new evidence IDs and new
  timestamps, or same earlier observation origin with a new reference.
- Known copy dependency, common origin, contradictory outcomes.
- Unverified model statements, old observations, a result not yet
  available at the cutoff, raw execution adjacency, and absent receipts.
- A dependency discovered after the original assessment and a hidden
  shared origin not visible in submitted provenance.

The experimental stricter wrapper requires the explicit scope
(deployment and interface version) and evaluated observation kind; it
uses persisted fixture origin strings and excludes references and origins
already recorded in prior windows. It conservatively refuses their reuse
as *fresh* evidence. It does not prevent concurrent overlapping-window
races or prove semantic relevance, receipt authenticity, independence or
truth. An observation can be useful for other tasks even if ineligible
for a fresh review under this restrictive experiment.

In the late-dependency case a decisive initial host assessment is
committed to the actual edge. Store a new dependency known only later,
then measure the historical assessment at the original cutoff and the
current assessment. Do not silently roll back the committed weight or
rewrite the original evidence. Explicit re-evaluation/compensating
decision is still needed. The hidden-origin case deliberately presents
the same admissible metadata as a good case. Its dependency is not
observable to either assessment policy; acceptance is an expected
limitation, not a pass of a truth-verification test.

Count decisive decisions where the fixture demands uncertainty. This
is a controlled host-policy failure measure, not a hallucination rate.

## Experiment B: joint contextual timeline

Two methods with equal embedding vectors isolate actual graph relation
weights from cosine differences. The same interface version is active in
two explicitly known deployments. Both layouts start with A weighted
0.9 and B weighted 0.3. One layout uses entirely shared applicability
relations; the other uses different context root tokens, referencing
the same two method tokens (no duplicate procedure). Both layouts run
through identical ground-truth changes and receipt budgets:

| Simulated year | Reviewed deployment | Normal applicable | Restricted applicable |
| --- | --- | --- | --- |
| 0 | normal | A | B |
| 5 | restricted | A | B |
| 10 | normal | B | B |
| 20 | normal | A | B |
| 30 | restricted | A | B |

A significant initial normal A applicability record is retained. The
continuous anchor is attached to the A relation of the normal cue
(in the shared layout this is the single common relation). Each epoch
has 16 daily review windows. Unlike the earlier frozen-queue tests,
actual retrieval ranks both methods again before every review window.
Both candidates receive two independently labeled synthetic observations
via real Stage 17 reservations. The fixture truth is used only to
produce observations and score outcomes. Explicit host assessment
applies a relation event only after corroboration; the continuous anchor
is separately reviewed after the relevant assessment. Reaffirmation
can restore significance after relativization. Neither label grants
permission or guarantees truth.

Measure initial and final top-1, first correct rank round (0 means already
correct), verified selection rounds, review counts, release and restoration
times, other-context weight preservation and degradation of a previously
learned other-context ranking. The shared-root baseline intentionally
collapses the two applicability contexts. A failure is an expected
structural weakness of unscoped applicability weights, not erased
evidence. The scoped layout is an explicit modeling alternative using
existing TME relations; it is not automatic context inference.

Run three inertia values (0.20, 0.55, 0.90) across both layouts:
six combinations, with uninterrupted and checkpointed versions of each
timeline, comparing the final serialized Memory hash and report.
Historical cutoff and contradiction status are measured independently.
The context-changing timeline covers 30 simulated years and an
additional 16 daily review windows. All observations, times and
the deployment choice are supplied by the workload.

## Run

```sh
cargo test --locked --all-targets
cargo run --locked --release --example noise_scaling -- --adversarial > adversarial-report.json
python3 examples/summarize_adversarial_longitudinal.py adversarial-report.json
```

All prior example modes remain unchanged. The two experiments
are separate from the Phase 8 integrated skill and runtime replay.
They isolate a small graph and evidence-policy failure modes, not
another full PDP life simulation; they do not measure skill accuracy,
natural-language uncertainty inference, external authorization, or
a real LLM processing its own observations. No production policy,
parameters, live tools or PDP state are changed.
