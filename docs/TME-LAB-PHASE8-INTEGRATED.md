# TME Lab Phase 8 — Integrated Longitudinal Replay

**Base:** Phase 7, user-verified revision 9d721cd.
**Status:** deterministic same-state replay; no new production mechanism or calibration.

## Research question

Can explicit Clockwork updates, provenance, significance anchors, contextual
evidence, adaptive acquisition, guarded graph retrieval, scoped skills and
resumable Sleep coexist in one persistent Memory across a long timeline?
Separate retrieval relevance, significance, historical truth, skill competence
and execution authorization. Successful retrieval must not substitute for
independently observed execution; a historic success must not confer current
scope approval.

## Timeline

- At year 0, the fixture records successful independent compositions in two
  cases on interface 1. An autobiographical maintenance incident is linked to
  the retrieval cue, and its own continuous significance anchor is registered.
  The original skill revision is explicitly reviewed. Sleep starts, pauses,
  and persists its cursor; the initial session is interrupted.
- At years 5 and 10, catalogs accumulate distractors and new interface versions.
  Short confirmed runtime windows apply four explicit consolidation reviews to
  the incident and shared verification token, and advance the existing Sleep
  cycle. Elapsed offline time itself does not mutate activation or count as
  confirmed runtime. No prior skill is exercised in these unvalidated scopes.
- At year 20, interface 4 contains a misleading current catalog relation:
  a synthetic overgeneralization of method A. Its anchor is intentionally
  registered from the historic experience to probe the difference between
  historic significance and current applicability. Method B is the applicable
  candidate, inside the actual Phase 6 hybrid top-five list. The old skill is
  out of scope. The original memory is recalled with a supplied successful
  recall observation, not an independently discovered language response.
- Reuse the Phase 7 evidence-bound host assessment and review function on that
  queue. Only a fresh corroborated current contradiction weakens the edge.
  The same assessed review round separately reduces the edge's continuous
  significance using one receipt from the pair; it must not apply a second
  edge weight update. The original incident-token anchor and original
  interface-1 edge remain unchanged. Review rounds occur on 16 separate
  synthetic days. Each round uses fresh fixture observations, with the original
  review queue intentionally frozen.
- Only if a current candidate is corroborated does the host fetch its
  instruction through Stage 17, explicitly admit a new Read experience and
  register a fresh skill revision with shared precheck/verification steps.
  Guided practice, independent compositions in two cases, a sleep finding and
  an explicit scoped approval occur in this order. A later failed verification
  requires reacquisition, a separate guided attempt, independent recovery
  and a new review. The previous failure and previous successful scope both
  remain queryable. The recovery record links to the read information and
  prior adverse result.
- In the denied-verifier control the first unresolved review ends the review
  window. No new instruction, candidate skill, training, anchor release or
  relation correction follows. The existing skill remains out of scope.
- Finally, complete the outstanding Sleep cycle and a fresh baseline containing
  the new work, without automatic semantic mutation.
  Recheck historic cutoffs, model identity labels, source perspective,
  historical scope and execution authorization.

## Experimental matrix

Three seeds, three exploratory inertia settings (0.20, 0.55, 0.90), two
verification availability conditions: 18 workload/profile combinations.
Each is replayed uninterrupted and with multiple real state-container
restores, including a paused Sleep cycle and pending acquisition.
Compare full SHA-256 of serialized final Memory and all reported observations.
Total simulated elapsed time is 20 x 365 + 27 days; the four explicitly
confirmed sessions cover 32 days. Fixture model labels A/B/C/D are not genuine
LLM swaps. Inertia knobs are tied together for this exploratory comparison;
no attempt is made to isolate causal contributions of individual parameters.

## Run

```sh
cargo test --locked --all-targets
cargo run --locked --release --example noise_scaling -- --integrated > integrated-report.json
python3 examples/summarize_integrated_longitudinal.py integrated-report.json
```

All prior example modes remain unchanged.

## Boundaries

The same actual Memory contains all tested histories and dynamic state.
The external synthetic document catalog and evaluator labels remain outside
the state container (as in Phase 6/7); a restored Memory is reattached to
that same catalog. This tests Memory round trips, not a cold restart of a
complete PDP service, physical hardware, actual LLM or network. All semantic
receipt outcomes, observed trial results, clock events, evaluator relevance
decisions and runtime confirmations are injected. The host chooses when
to review, sleep, retrieve, admit and practice; no autonomous policy is newly
implemented. The fixture has privileged evaluated evidence and a controlled
current candidate inside top-k. Repeating review over a frozen queue is not
a semantic search strategy in an open environment. The relationship between
a misleading catalog document and a historic method is deliberately authored
by the fixture, not inferred by TME. The simulation tests explicit interactions
and state invariants; it cannot establish autonomous behavior, real source
independence, factual accuracy or general intelligence. It notes costs as
verifier call counts, not real provider or operating costs. No live agent,
wallet, internet tool, production config or calibration is touched.
