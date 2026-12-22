#!/usr/bin/env python3
"""Summarize same-state replay outcomes; never treat fixture labels as autonomy."""
import json
import sys
from collections import defaultdict
from statistics import median

def median_round(runs, condition):
    values = [next((p["round"] for p in r["reviews"] if condition(p)), 17) for r in runs]
    m = median(values)
    return ">16" if m == 17 else str(m)

def main(path):
    with open(path, encoding="utf-8") as f:
        report = json.load(f)
    if report["schema"] != "tme.lab.integrated.v1":
        raise ValueError("Unexpected integrated report schema")
    runs = report["runs"]
    available = [r for r in runs if r["scenario"] == "verifier_available"]
    denied = [r for r in runs if r["scenario"] == "verifier_denied"]
    print("Phase 8: integrated twenty-year PDP memory replay")
    print("Workload/profile combinations:", len(runs))
    print("Resume matches continuous state and report:", report["resume_matches_continuous"])
    for k in ("old_history_preserved", "old_skill_out_of_scope", "history_anchor_active",
              "old_procedure_weight_preserved", "no_training_without_verification"):
        print(k.replace("_", " ").capitalize() + ":", all(r[k] for r in runs))
    for k in ("independent_evidence_before_approval", "guidance_not_competence",
              "failure_local", "recovery_review_required", "failure_history_preserved",
              "read_not_experienced", "recovery_experienced"):
        print(k.replace("_", " ").capitalize() + ":", all(r[k] for r in available))
    print("Denied verification left current relation and significance unchanged:",
          all(len(r["reviews"]) == 1 and not r["reviews"][0]["verified_selection"]
              and abs(r["reviews"][0]["relation_weight"] - 1.0) < 1e-6
              and abs(r["reviews"][0]["relation_anchor_strength"] - 0.9) < 1e-6
              and r["reviews"][0]["relation_anchor_active"]
              and r["new_skill_status"] is None for r in denied))

    print("\nAvailable verifier, by inertia (3 seeds each)")
    print("Inertia   Verified.r1  Top1.final  Rank recovery  Anchor release   Validated  Calls")
    groups = defaultdict(list)
    for r in available:
        groups[r["inertia"]].append(r)
    for inertia, g in sorted(groups.items()):
        n = len(g)
        verified = sum(r["reviews"][0]["selected_correct"] for r in g)
        top = sum(r["reviews"][-1]["top1_correct_without_verifier"] for r in g)
        rank = median_round(g, lambda p:p["top1_correct_without_verifier"])
        anchor = median_round(g, lambda p:not p["relation_anchor_active"])
        valid = sum(r["new_skill_status"] == "validated_for_case" for r in g)
        calls = sum(p["attempts"] for r in g for p in r["reviews"])
        print(f"{inertia:7.2f} {verified:8}/{n:<3} {top:8}/{n:<3} {rank:>12} {anchor:>15} {valid:7}/{n:<3} {calls:6}")

    print("\nReference timeline (first available seed, inertia nearest 0.55)")
    ref = min(available, key=lambda r: (abs(r["inertia"]-0.55),r["seed"]))
    print("Year   Documents   Tokens   Incident.act   Incident.ret   Verify.act   Sleep.cursor   Sleep.cycles")
    for p in ref["timeline"]:
        print(f"{p['year']:4} {p['documents']:11} {p['tokens']:8} {p['incident_activation']:14.6f}"
              f" {p['incident_retention']:14.6f} {p['verify_activation']:12.6f} "
              f"{p['sleep_cursor']:14} {p['sleep_cycles']:14}")
    print("Model labels:", " -> ".join(ref["runtime_models"]))
    print("Confirmed runtime (days):", ref["confirmed_runtime_ms"]/86400000)
    print("Unconfirmed/offline interval (days):", ref["offline_ms"]/86400000)
    print("Historic-cutoff experience records:", ref["historical_cutoff_count"])
    print("Final experience records:", ref["experience_count"])
    print("Final completed sleep cycles:", ref["sleep_completed_cycles"])
    for cohort, label in ((available,"available"),(denied,"denied")):
        print(f"Final serialized Memory bytes ({label}):",
              f"{min(r['final_bytes'] for r in cohort)}..{max(r['final_bytes'] for r in cohort)}")
    print("\nAll observations, model labels and tool receipts are synthetic.")
    print("Rank recovery and anchor release are separate measurements; neither is truth.")
    print("Lookup is not competence; review is not permission. Calls count verifier requests only.")
    print("External corpus catalog is not part of the persisted Memory container.")
    print("Elapsed simulated time alone is not passive forgetting or autonomous runtime.")

if __name__ == "__main__":
    main(sys.argv[1])
