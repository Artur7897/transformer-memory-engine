#!/usr/bin/env python3
"""Summarize Phase 10 without treating simulated outcomes as field accuracy."""
import json
import sys
from pathlib import Path


def main():
    report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    if report["schema"] != "tme.lab.recovery.v1":
        raise ValueError("Unexpected report schema")
    rows = report["rows"]
    if len(rows) != 24:
        raise ValueError("Incomplete profile/fault/source matrix")
    print("Phase 10: thirty-year error recovery and calibration")
    print("Workload/profile combinations:", len(rows))
    print("Save/reload matches continuous run:", report["resume_matches_continuous"])
    for label, key in [
        ("Original history preserved", "original_history_preserved"),
        ("Failure history preserved", "failure_preserved"),
        ("False evidence preserved", "false_evidence_preserved"),
        ("Historical cutoff preserved", "earlier_failure_cutoff_preserved"),
        ("Unrelated relation preserved", "unrelated_preserved"),
        ("Unverified content unchanged", "unverified_content_unchanged"),
    ]:
        print(f"{label}: {all(r[key] for r in rows)}")
    deleted = [r for r in rows if r["fault"] == "deleted_knowledge"]
    print("Complete fixture knowledge loss confirmed:", all(r["loss_confirmed"] for r in deleted))
    admitted = [r for r in rows if r["read_admitted"]]
    print("Read records not classed as personal experience:",
          bool(admitted) and all(r["read_not_experience"] for r in admitted))
    denied = [r for r in rows if r["sources"] == "denied"]
    print("Denied: no automatic restored instruction:", all(not r["read_admitted"] for r in denied))
    print("Denied: no ungated final execution:", all(not r["final_practice_attempted"] for r in denied))
    print()
    print(f"{'Fault':20} {'Profile':11} {'Sources':10} {'Year':>4} {'Rank':>4} {'Anchor':>8} "
          f"{'Calls':>5} {'Ret.last':>9} {'Recall30':>8} {'Practice30':>10}")
    for r in rows:
        last = r["trace"][-1] if r["trace"] else None
        release = r["wrong_anchor_released"]
        print(f"{r['fault']:20} {r['profile']['name']:11} {r['sources']:10} "
              f"{str(r['first_verified_year'] if r['first_verified_year'] is not None else '-'):>4} "
              f"{str(r['first_correct_round'] if r['first_correct_round'] is not None else '-'):>4} "
              f"{('released' if release else 'active') if release is not None else '-':>8} "
              f"{r['acquisition_requests']:5} "
              f"{format(last['correct_retention'], '.5f') if last else '-':>9} "
              f"{'yes' if r['recall_without_external_at_year_30'] else 'no':>8} "
              f"{('pass' if r['final_practice_success'] else 'fail') if r['final_practice_attempted'] else 'blocked':>10}")
    print()
    print("Available / delayed: successful independent sandbox practice at year 30")
    for profile in ("responsive", "reference", "resistant", "split"):
        cohort = [r for r in rows if r["profile"]["name"] == profile and r["sources"] != "denied"]
        count = sum(r["final_practice_success"] for r in cohort)
        rounds = [r["first_correct_round"] for r in cohort if r["first_correct_round"] is not None]
        print(f"  {profile:11} {count}/{len(cohort)}; first-correct rounds: {rounds}")
    print()
    print("One deliberate synthetic failed operation per workload; no real side effects.")
    print("Deletion is a fixture-only fault injection, not a production forget policy.")
    print("Source availability, source content, independence labels, review timing and retrieval task are supplied.")
    print("Ranked text drives a deterministic arithmetic sandbox; no actual LLM or network.")
    print("Relation/rank recovery is not a guarantee of truth; retention is not measured recall probability.")
    print("All execution gates are experimental host policy. No actual tool authorization is exercised.")
    print("The 30-year clock is simulated; the last test is unguided but not continuous active runtime.")


if __name__ == "__main__":
    main()
