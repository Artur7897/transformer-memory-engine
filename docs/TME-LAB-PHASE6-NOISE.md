# TME Laboratory — Phase 6: Longitudinal retrieval noise and scaling

## Question

How does retrieval quality change as old versions, repeated source material,
unrelated observations and semantically similar distractors accumulate? What
benefit comes from associative scope versus ordinary metadata filtering or
cosine ranking? Which conditions remain dangerous even with both safeguards?

This is a controlled retrieval benchmark, not an end-to-end comparison with
commercial RAG or proof of autonomous reasoning.

## Design

Three deterministic seeds, four growing checkpoints (years 0, 1, 5 and 20),
and the same 24 task contexts. Each checkpoint introduces a new interface
version without deleting old records. Background distractors increase from 64
to 512, 4,096 and 32,768; target/adversarial records add a further 32 per
checkpoint. There are 20 answerable tasks and four unanswerable tasks per
checkpoint. The corpus contains 32-dimensional synthetic embeddings, using
shared task-family features, weaker context-specific features, and explicit
perturbations. No real text encoder or LLM is executed.

The independently specified expected document IDs are used **only for scoring**,
never for ranking, filtering or fallback. Declared context, current interface
version, source labels and links are supplied fixture inputs. Copies arriving
later retain their old version and original reference; no future content is
admitted ahead of its checkpoint.

| Cohort | Condition |
| --- | --- |
| Direct | Useful direct association and declared context |
| Indirect | The target has no declared context, but has a two-hop relation |
| Missing link | The target has current metadata but no direct association |
| Noisy link | A plausible wrong document has a strong misleading link and current metadata |
| Ambiguous | A plausible wrong document has matching metadata but lacks the target association |
| Unanswerable | No applicable verified target; misleading model statements and other distractors may exist |

A verified-receipt source label is not a truth certificate. In the two
adversarial cohorts some wrong records have plausible current metadata and
such a label. The fixtures intentionally include situations where retrieval
will fail.

## Seven methods

All use the same accumulated document vectors, queries, source metadata, and
task-context hints. The graph methods also use the supplied associations; the
reachable-cosine ablation uses those exact same associations to control for
that advantage. Information intentionally absent from metadata is not filled
with evaluation labels.

| Method | Retrieval rule |
| --- | --- |
| Global cosine | Optimized exact vector scan with cached normalized vectors and bounded top-5 |
| Metadata strict | Exact cosine after current-version, source-label and exact-context filter |
| Metadata permissive | Same filter, but permits unknown declared context |
| Reachable cosine | Real TME weighted graph traversal to depth 2, same guarded candidate set as Graph Guarded, cosine-only ranking |
| Graph raw | Real TME semantic/path-weight ranking, depth 2, without metadata guards |
| Graph guarded | Same actual TME ranking with current-version and source filter, rejecting explicit wrong context and allowing unknown context via links |
| Hybrid | Graph guarded first; strict metadata cosine fallback if the graph has no eligible candidate |

The guard and hybrid are explicit proposed wrapper policies implemented only in
the example. They are not existing autonomous TME behavior or production
changes. A wrong candidate that passes a guard does not trigger an oracle
fallback. All methods report at most five document candidates. This includes
a capable context-aware baseline and a scope-controlled scoring ablation;
the graph advantage is not attributed exclusively to TME if a simpler method
with the same associations also works. Modern RAG can also use graph/metadata
retrieval, rerankers and verification.

## Measurements

- Top-1 relevance, hit@5 and mean reciprocal rank at 5, on answerable tasks.
- Empty retrieval on unanswerable tasks; a missing answerable result is not
  counted as a correct abstention.
- Wrong top-1 despite meeting supplied eligibility conditions, stale version,
  wrong declared context and model-statement counts. These categories may
  overlap; no score is treated as epistemic confidence.
- Results per cohort to make failures and tradeoffs visible.
- Actual single-process, single-query retrieval wall time on the host. One
  warm-up per query/method, three measured passes; method order rotated.
  Report per-seed p50/p95; the summary gives the median of those quantiles.
- Corpus size, records with reused source references, relation count,
  incremental construction time (including validation), container creation
  and load time, and serialized file sizes.
- Exact candidate order and serialized TME state equivalence across reloads;
  repeated retrieval does not mutate the engine state.

TME state size excludes the separately supplied fixture catalog. The catalog
JSON size is an additional bookkeeping measure and excludes cached
normalized vectors. These numbers are not a comparison of complete deployed
storage or RAM. Model token costs, embedding computation, approximate nearest
neighbor indexes, network latency and answer synthesis are not measured.
Current TME graph traversal rebuilds adjacency on each query; increasing
relation count may affect latency even when the reachable scope is small.

No decay, consolidation, deduplication or pruning is automatically applied in
this benchmark. It is an accumulating-corpus baseline, not the whole TME
lifecycle. A later calibration experiment should replay the same corpus and
measure the quality/storage tradeoff of explicit memory policies, with held-out
scenarios and clear knowledge-recovery criteria. Real retrieval experiments
should also use independently embedded documents and a capable RAG baseline
with comparable data access and resource budgets.

## Reproduction

```sh
cargo test --locked --all-targets
cargo run --locked --release --example noise_scaling > noise-report.json
python3 examples/summarize_noise_scaling.py noise-report.json
```

Optional `-- --quick` uses one seed, 4,096 final distractors and one timed pass.
The full run contains 6,048 timed queries plus warm-up and reload verification.
Do not compare quick timings to the full run as though their corpora were equal.
No production state, credentials or external services are used.
