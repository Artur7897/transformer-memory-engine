"""Summarize the Phase 3 JSON report without changing the engine's results."""
import json
import sys
from pathlib import Path


def ratio(counts):
    return f"{counts['observed']}/{counts['observed'] + counts['missed']}"


def main():
    report = json.loads(Path(sys.argv[1]).read_text())
    if report["schema"] != "tme.evidence.longitudinal.v1":
        raise ValueError("Unexpected report schema")
    print("Phase 3: five-year evidence replay")
    print("Save/reload matches continuous run:", report["resume_matches_continuous"])
    print("Historical snapshots preserved:", all(r["historical_candidate_preserved"] for r in report["runs"]))
    print("Analyses read-only:", all(r["analyses_read_only"] for r in report["runs"]))
    print("Independence established:", any(p["dependency_audit"]["independence_established"] for r in report["runs"] for p in r["points"]))
    print()
    print(f"{'Scenario':<19} {'Day':>3} {'Normal':>7} {'Restr.':>7} {'Direction':<24} {'Repeat':>6} {'Shared':>6} {'Future':>6} {'Model':>5} {'Adj.':>4} {'Late':>4} {'Review':>6} {'Scope':>5}")
    days = dict(one_group=2, fresh_checks=4, late_reports=10, ancestry_discovered=20, delayed_result=30)
    for run in report["runs"]:
        for p in run["points"]:
            if run["scenario"] not in ("clean_reversal", "copied_history") and p["name"] not in ("fresh_checks", "late_reports"):
                continue
            v, a, mode, scope = (p[k] for k in ("validation", "dependency_audit", "by_mode", "by_scope"))
            print(f"{run['scenario']:<19} {days[p['name']]:>3} "
                  f"{ratio(v['left']):>7} {ratio(v['right']):>7} {v['direction']:<24} "
                  f"{mode['evidence_quality']['repeated_reference_groups']:>6} "
                  f"{len(a['shared_ancestor_ids']):>6} {a['future_links_excluded']:>6} "
                  f"{p['eligible_model_statements']:>5} {p['eligible_adjacency_records']:>4} "
                  f"{p['delayed_records_available']:>4} {str(mode['review_required']):>6} "
                  f"{str(scope['review_required']):>5}")
    print("\nCounts are descriptive, not confidence scores. Repeated or dependent")
    print("evidence can change the raw direction; no automatic truth promotion occurs.")


if __name__ == "__main__":
    main()
