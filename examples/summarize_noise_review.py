#!/usr/bin/env python3
"""Summarize Phase 7's synthetic relation correction and verification report."""
import json
import sys
from collections import defaultdict

def main(path):
    with open(path, encoding="utf-8") as f:
        report = json.load(f)
    if report["schema"] != "tme.lab.relation-review.v1":
        raise ValueError("Unexpected report schema")
    runs = report["runs"]
    print("Phase 7: relation review and correction")
    print("Workload/profile combinations:", len(runs))
    for k in ("history_preserved", "tokens_preserved", "unreviewed_relations_preserved",
              "save_reload_matches"):
        print(k.replace("_", " ").capitalize() + ":", all(r[k] for r in runs))

    groups = defaultdict(list)
    for r in runs:
        if r["mode"] == "corroborated" and 12 <= r["task"] < 16:
            groups[r["inertia"]].append(r)
    print("\nNoisy-link cohort (3 seeds x 4 tasks per inertia)")
    print("Inertia   Baseline  Hit@5  Verified.r1  Top1.r1  Top1.r3  Top1.r8  First-correct median  Calls")
    for inertia, g in sorted(groups.items()):
        n = len(g)
        first = sorted(next((x["round"] for x in r["rounds"] if x["after_top1_correct"]), 9)
                       for r in g)
        mid = first[(n - 1) // 2], first[n // 2]
        median = str(mid[0]) if mid[0] == mid[1] else f"{mid[0]}-{mid[1]}"
        if mid[0] == 9:
            median = ">8"
        elif mid[1] == 9:
            median = f"{mid[0]}->8"
        count = lambda k, i: sum(r["rounds"][i][k] for r in g)
        calls = sum(v["attempts"] for r in g for x in r["rounds"] for v in x["reviews"])
        print(f"{inertia:7.2f} {sum(r['baseline_top1_correct'] for r in g):4}/{n:<3}"
              f" {sum(r['baseline_hit5'] for r in g):3}/{n:<3}"
              f" {count('selected_correct',0):7}/{n:<3}"
              f" {count('after_top1_correct',0):4}/{n:<3}"
              f" {count('after_top1_correct',2):4}/{n:<3}"
              f" {count('after_top1_correct',7):4}/{n:<3}"
              f" {median:>20} {calls:6}")

    print("\nNegative controls")
    print("Mode            Selection  Changed  Repeated  Mixed  Closure")
    for r in runs:
        if r["mode"] == "corroborated":
            continue
        x = r["rounds"][0]
        a = x["reviews"][0]
        print(f"{r['mode']:15} {str(x['verified_selection']):9} "
              f"{str(a['relation_before'] != a['relation_after']):7} "
              f"{a['repeated_reference_groups']:8} {str(a['current_scope_mixed']):6} {a['closure']}")

    print("\nAdditional cohorts")
    labels = {0:"direct",4:"indirect",8:"missing_link",16:"ambiguous",20:"unanswerable"}
    print("Cohort          Baseline  Verified  Correct  Top1.after  New relations")
    for r in runs:
        if r["mode"] != "corroborated" or r["task"] not in labels:
            continue
        x = r["rounds"][0]
        print(f"{labels[r['task']]:15} {str(r['baseline_top1_correct']):8} "
              f"{str(x['verified_selection']):9} {str(x['selected_correct']):8} "
              f"{str(x['after_top1_correct']):11} 0")
    print("\nVerified = two concordant fresh synthetic observations with explicitly distinct")
    print("fixture origins. The engine does not establish semantic truth or independence.")
    print("Top1.after is measured without querying a verifier. Review queues are frozen.")
    print("Costs, source outcomes and observation times are synthetic. No real LLM or network.")
    print("No production policy, anchor strength, or global context-conditioned relation change.")

if __name__ == "__main__":
    main(sys.argv[1])
