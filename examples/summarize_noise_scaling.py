"""Aggregate deterministic retrieval counts and measured per-seed timings."""
import json
import statistics
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
if report["schema"] != "tme.noise.scaling.v1":
    raise ValueError("Unexpected report schema")
runs = report["runs"]
years = [p["year"] for p in runs[0]["checkpoints"]]
methods = [m["quality"]["method"] for m in runs[0]["checkpoints"][0]["methods"]]


def points(year):
    return [next(p for p in r["checkpoints"] if p["year"] == year) for r in runs]


def combine(rows):
    return {k: sum(row[k] for row in rows) for k in rows[0]}


def aggregates(year, method):
    return [next(m for m in p["methods"] if m["quality"]["method"] == method)
            for p in points(year)]


def rate(n, d):
    return 100 * n / d if d else 0


print("Phase 6: longitudinal retrieval noise and scaling")
print("Seeds:", [r["seed"] for r in runs], "| Synthetic dimensions:", report["dimensions"])
print("Exact save/reload candidate order:",
      all(p["reload_equivalent"] for r in runs for p in r["checkpoints"]))
print("Timed retrieval calls:",
      sum(x["measured_queries"] for r in runs for p in r["checkpoints"] for x in p["methods"]))
print("\nCorpus growth and measured persistence times (median across seeds)")
print(f"{'Year':>4} {'Documents':>10} {'Relations':>10} {'Copies':>8} "
      f"{'TME MiB':>9} {'Catalog MiB':>11} {'Build ms':>10} {'Save ms':>10} {'Load ms':>10}")
for year in years:
    ps = points(year)
    med = lambda key: statistics.median(p[key] for p in ps)
    print(f"{year:>4} {med('documents'):>10.0f} {med('relations'):>10.0f} "
          f"{med('repeated_reference_records'):>8.0f} {med('tme_bytes')/2**20:>9.3f} "
          f"{med('flat_catalog_json_bytes')/2**20:>11.3f} {med('ingestion_ms'):>10.2f} "
          f"{med('save_ms'):>10.2f} {med('load_ms'):>10.2f}")
print("\nRetrieval quality over the growing corpus")
print(f"{'Year':>4} {'Method':<21} {'Top1 %':>7} {'Hit5 %':>7} {'MRR5':>7} "
      f"{'Abstain %':>9} {'Stale':>6} {'BadCtx':>6} {'Model':>6} {'EligibleWrong':>13} {'p50 ms':>9} {'p95 ms':>9}")
for year in years:
    for method in methods:
        rows = aggregates(year, method)
        c = combine([r["quality"]["total"] for r in rows])
        p50 = statistics.median(r["query_p50_ms"] for r in rows)
        p95 = statistics.median(r["query_p95_ms"] for r in rows)
        print(f"{year:>4} {method:<21} {rate(c['top1'],c['answerable']):>7.1f} "
              f"{rate(c['hit5'],c['answerable']):>7.1f} "
              f"{c['reciprocal_rank_units']/(60*c['answerable']):>7.3f} "
              f"{rate(c['abstained_unanswerable'],c['unanswerable']):>9.1f} "
              f"{c['stale_top1']:>6} {c['wrong_declared_context_top1']:>6} "
              f"{c['model_statement_top1']:>6} {c['incorrect_but_eligible_top1']:>13} "
              f"{p50:>9.3f} {p95:>9.3f}")
print(f"\nFinal checkpoint by cohort (correct top1 / answerable; abstentions / unanswerable):")
last = years[-1]
groups = [g[0] for g in aggregates(last, methods[0])[0]["quality"]["by_cohort"]]
print(f"{'Method':<21} " + " ".join(f"{g:>13}" for g in groups))
for method in methods:
    rows = aggregates(last, method)
    fields = []
    for group in groups:
        c = combine([dict(r["quality"]["by_cohort"])[group] for r in rows])
        fields.append(f"{c['top1']}/{c['answerable']}" if c["answerable"]
                      else f"{c['abstained_unanswerable']}/{c['unanswerable']}")
    print(f"{method:<21} " + " ".join(f"{f:>13}" for f in fields))
print("\nTiming columns are medians of the per-seed p50/p95, not pooled quantiles.")
print("Abstain = empty result on an unanswerable task, not LLM abstention.")
print("EligibleWrong = wrong top1 passing supplied metadata guards; labels are not truth.")
print("TME MiB excludes external catalog metadata. Catalog MiB is serialized JSON,")
print("not RAM or total deployment storage. No LLM inference or ANN benchmark.")
