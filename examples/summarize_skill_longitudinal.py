"""Summarize skill ledger and explicit activation/retention observations."""
import json
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
if report["schema"] != "tme.skill.longitudinal.v1":
    raise ValueError("Unexpected report schema")
runs = report["runs"]
print("Phase 5: twenty-year skill lifecycle")
print("Workload/profile combinations:", len(runs))
print("Save/reload matches continuous run:", report["resume_matches_continuous"])
print("Historical evidence preserved:", all(r["historical_status_preserved"] for r in runs))
print("New revisions start as candidates:", all(r["v2_initial"] == "candidate" for r in runs))
print("Both separately reviewed revisions validated:",
      all(r["v1_final"] == r["v2_final"] == "validated_for_case" for r in runs))
print()
print(f"{'Scenario':<19} {'Profile':<11} {'Act.start':>9} {'Act.y20':>9} "
      f"{'Act.back':>9} {'Ret.start':>9} {'Ret.y20':>9} {'Ret.back':>9} "
      f"{'Trials':>6} {'Bytes':>8}")
for r in runs:
    samples = {s["label"]: s for s in r["samples"]}
    a, b, c = (samples[k] for k in ("approved", "before_return", "after_return"))
    print(f"{r['scenario']:<19} {r['profile']['name']:<11} "
          f"{a['activation']:>9.5f} {b['activation']:>9.5f} {c['activation']:>9.5f} "
          f"{a['retention']:>9.5f} {b['retention']:>9.5f} {c['retention']:>9.5f} "
          f"{r['practice_trials']:>6} {r['final_tme_bytes']:>8}")
print()
print("Recovery checkpoints (reference inertia):")
for r in runs:
    if r["scenario"] == "dormant_recovery" and r["profile"]["name"] == "reference":
        for s in r["samples"]:
            print(f"{s['label']:<20} normal={s['normal']['status']:<20} "
                  f"alternate={s['alternate']['status']:<20} "
                  f"retention={s['retention']:.5f}")
print()
recovery = [r for r in runs if r["scenario"] == "dormant_recovery"]
for key in ("failure_local_to_case", "recovery_requires_review", "repeated_receipt_not_new_evidence",
            "sleep_finding_changes_with_new_evidence", "independent_recovery_after_lookup"):
    print(key.replace("_", " ").capitalize() + ":", all(r[key] for r in recovery))
print("\nActivation/retention are experimental state variables, not measured skill accuracy.")
print("Practice/recall outcomes are supplied fixtures, not predictions of these values.")
print("Time alone never revokes historical validation. Skill approval is not tool permission.")
