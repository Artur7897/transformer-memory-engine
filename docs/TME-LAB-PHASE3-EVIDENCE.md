# TME Laboratory — Phase 3: Longitudinal evidence and context

## Question

Can a historical observation remain intact while later evidence challenges its
validity under changed conditions? Can the engine distinguish outcomes from
raw execution adjacency, identify reused references and documented ancestry,
and respect the time at which evidence became available?

This phase tests existing TME interfaces, not an alternative implementation of
the engine. It does not modify the production memory mechanisms or calibrate
their parameters.

## Design

The initial synthetic history contains four evaluated recovery attempts under
interface v1: two successes in normal mode and two failures in restricted mode.
The historical candidate is created at day five. After five simulated years,
interface v2 supplies four new outcomes. All scenarios use equal time
checkpoints and the original discovery candidate.

| Scenario | New evidence at day 10 | Expected descriptive direction |
| --- | --- | --- |
| Clean reversal | Two failures in normal mode; two successes in restricted mode | Opposite |
| Copied history | Reversal plus six reused historical outcomes mislabeled v2 | Same (misleading raw majority) |
| Model statements | Reversal plus six unverified model statements | Same (misleading raw majority) |
| Raw adjacency | Reversal plus six records marked execution adjacency | Opposite |
| Same direction | New results agree with the historical direction | Same |
| Balanced | One success and one failure per mode | No difference |

Day two has only one mode represented. Day four has fresh results in both
modes. Repeated source references are visible by day ten; explicit copy
ancestry is only known at day twenty. Two delayed results were observed at day
eight and become available at day thirty. In the copied-history scenario,
those two new records balance the raw rates.

The fixture provides source labels, explicit dependencies and version/mode
metadata. It does not test the discovery of those facts by a live agent.

## Measurements

- Validation direction and denominators, including insufficient evidence.
- Review signals grouped by mode and by explicitly supplied version/mode scope.
- Repeated provenance, shared historical ancestors, future dependency links
  excluded by cutoff, and the independence flag.
- Availability versus observation timestamp, unmodified historical candidate
  and evidence analyses, and absence of state mutation during analysis.
- Exact serialized-state and report equivalence across save/reload.
- Rejection of a manipulated discovery candidate.

The historical comparison uses the time-scoped candidate, context analysis and
evidence quality. The composite reflection report also embeds current-state
metrics, which are not claimed to be a historical snapshot. The dependency
audit is retrospective and its excluded-future-link count is diagnostic metadata,
not knowledge the agent possessed at the earlier date.

## Interpretation

Evidence direction is a descriptive comparison, not a significance test,
confidence measure, cause, or action recommendation. The current validator
counts eligible contextual records rather than weighting their trustworthiness;
repeated references, known ancestry and model statements can therefore distort
the raw result. The separate audit and provenance labels expose such conditions
but do not automatically correct them. No-overlap never establishes
independence. Mixed outcomes invite review and do not alone prove a contradiction.
Historical experience must neither be silently overwritten nor automatically
privileged above newer relevant evidence.

These fixtures do not establish that an agent can discover a new procedure,
request missing information, or decide correctly when to acquire it. A later
integrated acquisition trial should include inaccessible, changed, and
conflicting sources, evaluate correct requests and abstentions, and score
verified recovery separately from guessing.

Future comparative research should use equal information access, tasks, time
and resource budgets, with a credible retrieval baseline rather than a
deliberately weak mock. Scale the number of distractors and changing versions
over time and report retrieval quality, false confident answers, reacquisition
success, latency, context size and state growth.

## Calibration research queue

Keep the common baseline and later compare generic profiles, not profiles
hardwired to particular entities. Four provisional candidates are:

- Balanced: compromise across adaptation, retention and acquisition.
- Adaptive: faster revision, with potential sensitivity to noise.
- Persistent: greater stability, with potential resistance to valid revision.
- Selective episodic/associative: stronger retention and cue-based retrieval
  of meaningful episodes, with potential loss of routine detail.

These are proposed experimental targets, not measured strengths or implemented
preset values. Choose parameter combinations only after sensitivity trials and
compare all profiles on the same held-out scenarios.

## Reproduction

```sh
cargo test --locked --all-targets
cargo run --locked --release --example evidence_longitudinal > evidence-report.json
python3 examples/summarize_evidence_longitudinal.py evidence-report.json
```

All inputs are local synthetic records. No production entity state or LLM/API
is required. The fixture uses explicit timestamps rather than waiting five years.
