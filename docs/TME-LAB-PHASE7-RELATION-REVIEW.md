# TME Lab Phase 7: Relation Review and Correction

## Research question

Phase 6 found that graph scope and metadata can eliminate many retrieval distractors, yet a plausible current record connected by a misleading strong relation can still outrank the applicable record. This replay separates immediate verified selection from a later change in the raw retrieval ranking.

## Protocol

- Reuse the Phase 6 corpus builder and its actual hybrid retrieval method. The ordinary Phase 6 command and parameters are unchanged.
- Create two chronological checkpoints (years 0 and 20) with 512 cumulative noise records, three deterministic seeds and four noisy-link tasks per seed.
- Freeze each task's original top-five as an explicit review queue. This deliberately isolates relation correction from dynamic queue selection. A correct answer outside this queue cannot be rescued here.
- For each candidate, reserve up to two primary external requests using Stage 17 adaptive acquisition. The source responses are synthetic evaluated applicability observations. A `Found` receipt is transport success, not evidence that the candidate applies.
- Store observations using contextual evidence. The experimental host assessment requires concordant fresh verified observations for the same candidate and interface scope, with two distinct externally supplied fixture origins and references, excluding known copied/unknown-time dependent evidence. The fixture supplies the origins; different labels alone do not prove independence.
- The host stops on unresolved evidence, or continues past an inapplicable candidate. An applicable candidate ends that review round. No candidate action is executed.
- After sufficient context has been explicitly assessed, weaken an existing inapplicable edge with `ReviewDecay { rate: 0.5 }` or strengthen an applicable edge with `Reinforce { delta: 0.25 }`. These are explicit existing relation events, not automatic effects of receipt admission.
- Repeat over eight simulated daily review windows with new observations, comparing relation inertia 0.20, 0.55 and 0.90. Parameters are experimental, not calibrated defaults or measured aspects of personality.
- Record original top-1 and hit@5, first-round verified selection, later unverified retrieval rank, relation weights, verified/request closure, and estimated checking cost. Historical evidence remains available; no original token or unreviewed edge may change.
- Use the actual state container for restoration. Selected cases also reload a pending external reservation and test that it cannot be dispatched twice. A regression test compares identical with/without-pending-reload review results.

## Negative controls

Unavailable verifiers, repeated receipts, known copied observations, contradictory current observations, unverified model statements, and outdated observations must leave the reviewed weight unchanged and the request unresolved. A positive historic report is retained under the older interface scope. Current disagreement is distinguished from mixed evidence across interface versions. Additional direct, indirect, missing-link, ambiguous and unanswerable cases expose limitations: the host may verify a candidate even when its direct relation is missing, but it does not fabricate that relation.

## Limits

This is a deterministic engine and host-policy replay, not an LLM, real API, live Tool Gateway, truth detector or independence detector. The synthetic expected-answer label is used inside the fixture to generate evaluations and separately for scoring, never in the assessment or update policy. Fresh verified fixture receipts are privileged information supplied by the workload, so comparing immediate verified selection to unassisted retrieval is not an equal-information benchmark. Later retrieval is measured without additional verification, but it uses the resulting weights and the same corpus and task. An old applicability report is synthetic, not a retroactive autobiographical experience. The relation update affects a task-specific document edge; context-dependent weight management for shared edges remains open. This test neither automatically creates anchors nor modifies the anchor lifecycle, production engine, calibrated defaults, or actual PDP state. More demanding external verification, changing review queues, changing environments and model-driven uncertainty are future work.

## Run

```sh
cargo test --locked --all-targets
cargo run --locked --release --example noise_scaling -- --review > review-report.json
python3 examples/summarize_noise_review.py review-report.json
```
