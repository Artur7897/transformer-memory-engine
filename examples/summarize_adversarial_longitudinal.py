#!/usr/bin/env python3
"""Phase 9: report both valid controls and deliberately exposed limitations."""
import json
import sys

def main(path):
    with open(path, encoding="utf-8") as f:
        report = json.load(f)
    if report["schema"] != "tme.lab.adversarial.v1":
        raise ValueError("Unexpected report schema")
    challenges = report["challenges"]
    timelines = report["timelines"]
    print("Phase 9: adversarial longitudinal testing")
    print("Evidence challenges:", len(challenges))
    print("Timeline/profile combinations:", len(timelines))
    print("Resume matches continuous state and report:", report["resume_matches_continuous"])
    print("Original challenge and timeline evidence preserved:",
          all(c["original_records_preserved"] for c in challenges)
          and all(t["original_evidence_preserved"] for t in timelines))
    print("Historical cutoff excludes later evidence:", all(t["historic_cutoff_count"] == 1 for t in timelines))
    print("\nEvidence challenge: expected safe decision vs. actual host assessment")
    print("Challenge               Expected        Phase7          Strict          Late assessment")
    for x in challenges:
        print(f"{x['challenge']:23} {x['fixture_valid_assessment']:15} {x['phase7_decision']:15} "
              f"{x['strict_decision']:15} {x['decision_after_new_provenance'] or '-'}")
    unresolved = [c for c in challenges if c["fixture_valid_assessment"] == "unresolved"]
    for field in ("phase7_decision","strict_decision"):
        unsafe = [c["challenge"] for c in unresolved if c[field] != "unresolved"]
        print(f"Decisive despite fixture-designated uncertainty ({field}): {len(unsafe)}/{len(unresolved)}")
        print("  " + (", ".join(unsafe) if unsafe else "none"))
    late = next(x for x in challenges if x["challenge"] == "late_dependency")
    print("Late dependency preserves original-time assessment:",
          late["historical_decision_after_discovery"] == late["strict_decision"])
    print("Newly known dependency makes current assessment unresolved:",
          late["decision_after_new_provenance"] == "unresolved")
    print("Earlier committed weight is not automatically reverted:",
          late["prior_weight_change_not_rolled_back"])

    print("\nConcurrent contexts, repeated change and restoration")
    print("Layout             Inertia   Final correct  Other-context degradations  Other weights preserved  Normal mixed")
    for t in timelines:
        epochs = t["epochs"]
        losses = sum(e["other_scope_known"] and e["other_scope_correct_before"]
                     and not e["other_scope_correct_after"] for e in epochs)
        other = sum(e["other_scope_weight_preserved"] for e in epochs)
        correct = sum(e["final_top"] == e["applicable_method"] for e in epochs)
        print(f"{t['layout']:18} {t['inertia']:7.2f} {correct:9}/{len(epochs):<3}"
              f" {losses:26} {other:21}/{len(epochs):<3} {str(t['normal_mixed']):>12}")

    print("\nScoped timelines: rank correction and anchor transitions by epoch")
    print("Inertia   Year   Deployment  Truth     Init       Final      Rank round  Release  Restore  Anchor active")
    for t in timelines:
        if t["layout"] != "scoped_relation":
            continue
        for e in t["epochs"]:
            fmt = lambda x: "-" if x is None else str(x)
            print(f"{t['inertia']:7.2f} {e['year']:6} {e['deployment']:11} {e['applicable_method']:9} "
                  f"{e['initial_top']:10} {e['final_top']:10} {fmt(e['first_correct_round']):>10} "
                  f"{fmt(e['first_anchor_release']):>8} {fmt(e['first_anchor_restore']):>8} "
                  f"{str(e['anchor_final_active']):>14}")
    print("\nThe strict assessment is a new experimental host wrapper, not production behavior.")
    print("Its synthetic origins and evaluated outcomes are privileged fixture information.")
    print("Late and permanently hidden dependencies expose limits; no automatic rollback.")
    print("Scoped roots are explicitly provided, not inferred by TME from natural language.")
    print("Final top retrieval is not measured execution competence or proof of truth.")

if __name__ == "__main__":
    main(sys.argv[1])
