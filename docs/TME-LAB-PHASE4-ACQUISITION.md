# TME Laboratory — Phase 4: Adaptive acquisition and unresolved context

## Question

A persistent entity need not keep every fact immediately available. Can its
memory subsystem support finding disconnected information, requesting an
external source, handling failure without guessing, and later recalling an
explicitly admitted record? Does a change of information source or model label
preserve provenance and the persisted attempt history?

## Method and boundaries

This laboratory uses the real Stage 17 adaptive acquisition implementation,
Stage 14 experience ingestion, the context-review signal from Phase 3, and the
versioned state container. Production mechanisms and defaults are unchanged.

The harness supplies the need classification, source offers, timestamps,
embeddings, synthetic host receipts and an exact expected answer. It is not a
model, a live Tool Gateway, an actual source verification service, or a semantic
gap detector. A request involving missing knowledge starts with the required
token absent; the lab does not claim that a real item was automatically forgotten
or deleted. Five years of elapsed time are fixture timestamps, not CPU runtime
or five years of autonomous activity. No future observations are queried before
their availability.

Each scenario uses both existing Stage 17 source-selection profiles (estimated
cost first and estimated latency first). These are not the proposed future
Balanced, Adaptive, Persistent, and Episodic memory-calibration profiles.
All combinations are run continuously and with save/load checkpoints after
attempts, including pending external reservations. We compare complete
serialized state and actual reports, not merely success counters.

| Scenario | Expected behavior |
| --- | --- |
| Disconnected memory | Graph scope runs out; global search finds the correct token. Latency-first can select global immediately. |
| Forgotten procedure | Missing target requires an external library receipt, separately admitted as read knowledge. |
| Freshness | Historical retrieval is a clue; stale Found receipt is refused; another source supplies a fresh observation. |
| Contradictory evidence | Actual mixed-outcome review signal prompts the fixture runtime to seek a primary source; an ambiguous result does not suffice. |
| Sources unavailable | Offline, denied, error, not-found and historical-source results remain distinct; no sufficient answer. |
| Budget exhausted | A cheaper failed attempt consumes a budget; an unaffordable remaining source is never reserved. |
| External cue | An ambiguous receipt changes the query and reopens internal search without creating a token. |
| Expired receipt | A result initially fresh becomes too old before assessment; the session remains unresolved. |

## Negative controls and checkpoints

- Plans are read-only and selection does not depend on catalog order.
- A persisted pending request blocks further dispatch and premature closure.
- Acquisition only changes its attempt ledger, not memory content.
- Stale Found receipts, insufficient ambiguous primary results and expired
  closures are rejected without state mutation.
- Denial, error and not-found receipts remain in the ledger.
- An irrelevant internal candidate can nevertheless satisfy the engine's
  structural condition for potential direct context; this is demonstrated on
  a cloned state rather than closing the actual search. The fixture's external
  correctness criterion continues the search. No hallucination probability
  or autonomous abstention ability can be inferred from this result.
- A caller explicitly admits the verified fixture document after acquisition,
  as an experience of reading it. After a further simulated year and model-label
  change, a separately scoped session retrieves it from the same state without a
  source call. A personal-experience request cannot treat that reading as direct
  lived experience. The actual reasoning models are not executed or switched.
- The unresolved end states in these controlled scenarios cannot be closed
  as sufficient; the fixture closes them explicitly as unresolved.

## Metrics

The JSON contains each selected source, attempt, outcome, closure, budgets,
exclusion reasons, state digest, checkpoint equivalence, and negative controls.
The summary uses estimated rather than measured resource values. A successful
fixture answer is not proof of factual accuracy in a real environment.

Later integration should exercise Lucy with real questions, a safe authorized
source sandbox, missing and stale information and multiple language models,
using independent answer/outcome evaluators. Compare correct acquisition,
appropriate abstention, unsupported guessing, context size, latency and
cost against a capable non-TME baseline with equal information access.
Neither lexical labels nor simulated host feedback are authenticated by TME.

## Reproduction

```sh
cargo test --locked --all-targets
cargo run --locked --release --example acquisition_longitudinal > acquisition-report.json
python3 examples/summarize_acquisition_longitudinal.py acquisition-report.json
```

All inputs are local synthetic fixture data. No production state, live gateway,
credentials or LLM API calls are needed.
