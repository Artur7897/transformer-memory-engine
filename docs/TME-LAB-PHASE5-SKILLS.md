# TME Laboratory — Phase 5: Longitudinal skill lifecycle

## Question

Does TME preserve evidence of an acquired capability across long inactive
intervals while distinguishing low activation, unsuccessful performance,
guided relearning, independent recovery, revised procedures and authorization?
Can the continuous sleep cycle flag changed evidence without silently changing
what the entity is considered able to do?

## Design

The fixture registers a three-step scoped recovery composition, including a
required verification step. Demonstration, guided and supervised practice do
not validate the procedure. Two independent composition trials cover two
cases; only an explicit review establishes scoped approval. The test parameters
(two successes and two cases) are not general competence thresholds.

Four workloads share that starting history and a twenty-year simulated
timeline. Each is evaluated under three experimental inertia settings
(0.20, 0.55 and 0.90), with identical reported outcomes within a workload.

| Workload | Explicit maintenance and return behavior |
| --- | --- |
| Maintained | Quarterly activation reviews, annual independent practice and separate successful recall observations; successful return test. |
| Dormant, no review | No activation reviews or practice until return; successful return test. |
| Dormant, success | Quarterly explicit activation reviews; no practice; successful return test. |
| Dormant, recovery | Quarterly explicit activation reviews; no practice; failed verification on return, reacquisition and guided practice, then independent recovery and review. |

The quarterly events are explicit caller-driven operations. Neither SLEEP nor
elapsed wall time is assumed to perform decay. The simulated recall outcomes
and execution traces are supplied independently; they are not generated from
activation or the retention estimate. A failed skill verification is not by
itself proof of lost recall, so the failure workload includes an explicitly
supplied, separate failed recall probe.

All workloads finish with an interface version change, reuse of two existing
Skill tokens and a new action token, fresh independent trials in the new
revision and explicit new approval. The old revision stays identifiable.

## Integrated invariants

- Skill tokens have no persistent L1/L2/L3 memory level. Separate activation
  and recall estimates can change without rewriting competence evidence.
- Time and lowered activation alone do not revoke prior scoped validation.
  This is present behavior, not a claim that a twenty-year-old skill remains
  operationally safe. A runtime may require fresh performance evidence.
- Skill trial recording neither implicitly reinforces nor decays token
  dynamics or memory content.
- A failed required verification preserves independently successful prefix
  steps, but only the affected case becomes review-required.
- Replayed receipts with fresh IDs are not new independent evidence; a
  duplicate adverse receipt does not reopen a reviewed sleep finding.
- Actual Stage 17 acquisition reservations/receipts are used for synthetic
  relearning instructions. A closed lookup or assisted trial does not prove
  competence. An independent recovery trial is explicitly linked to the
  adverse trial; recovered evidence requires another explicit review.
- Actual continuous sleep discovery, pause/resume and finding fingerprints
  are exercised. New qualifying evidence changes the fingerprint; stale
  acknowledgements are rejected. Sleep never approves a skill.
- Old procedure evidence cannot approve a different interface revision.
  Reused step tokens retain their contextual history.
- Read-only retrospective assessments preserve the historical status. The
  stored full-state hash, report and container bytes are compared across runs
  with and without serialization checkpoints, including interrupted sleep
  batches and a pending acquisition reservation.
- Skill assessments require independent gateway authorization; the engine
  never enables execution.

## Metrics and limitations

Report activation and retention at approval, before the twenty-year return,
during recovery and after return; status, trial counts and evidence remain
separate. Report serialized container byte size for each workload. This is
not process memory usage or an asymptotic scaling benchmark. The three
inertia settings are sensitivity probes, not the four future cognitive
profiles and not empirically calibrated.

Actual competence loss, retrieval quality, adaptation to unseen tasks and
the ability to diagnose a missing skill cannot be established from synthetic
outcomes. Future runtime tests should use independent verifiers, new tasks,
actual model changes and controlled access to instructions, with and without
retraining. Repeated natural-language claims of success must not substitute
for externally verified completion.

## Reproduction

```sh
cargo test --locked --all-targets
cargo run --locked --release --example skill_longitudinal > skill-report.json
python3 examples/summarize_skill_longitudinal.py skill-report.json
```

All inputs are synthetic; no production state, credentials or tools are used.
