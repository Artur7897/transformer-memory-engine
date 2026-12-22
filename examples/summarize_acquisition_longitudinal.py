"""Summarize actual TME acquisition results and explicitly simulated host judgments."""
import json
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
if report["schema"] != "tme.acquisition.longitudinal.v1":
    raise ValueError("Unexpected report schema")
runs = report["runs"]
print("Phase 4: adaptive acquisition")
print("Scenario/profile combinations:", len(runs))
print("Save/reload matches continuous run:", report["resume_matches_continuous"])
for key in ("plan_read_only", "no_automatic_admission", "pending_dispatch_blocked"):
    print(key.replace("_", " ").capitalize() + ":", all(r[key] for r in runs))
print(f"{'Scenario':<24} {'Profile':<9} {'Answer':<9} {'Tries':>5} {'Cost':>5} {'Est.ms':>7} {'WrongOK':>8}  Stop before closure")
for r in runs:
    profile = r["profile"].removeprefix("lower_estimated_")
    answer = "verified" if r["verified_fixture_answer"] else "unresolved"
    print(f"{r['scenario']:<24} {profile:<9} {answer:<9} {len(r['attempts']):>5} "
          f"{r['cost_units']:>5} {r['estimated_latency_ms']:>7} "
          f"{r['wrong_candidate_permissive_closures']:>8}  {r['stop_status']}")
print()
print("Rejected stale Found receipts:", sum(r["rejected_stale_found"] for r in runs))
print("Expired sufficient closures rejected:", sum(r["rejected_expired_closure"] for r in runs))
print("Unresolved sufficient closures rejected:", sum(r["rejected_unresolved_sufficient"] is True for r in runs))
print("Recall after explicit admission and model-label change:",
      sum(r["recalled_after_explicit_admission"] for r in runs))
print("Read provenance rejected as personal experience:",
      sum(r["read_not_personal_experience"] for r in runs))
print("\nWrongOK = probes in a cloned state where the engine would accept")
print("irrelevant direct candidates as potentially sufficient. The fixture")
print("continues instead. This is a runtime-assessment boundary, not a")
print("measured hallucination rate. Costs and latency are supplied estimates.")
print("External responses and semantic correctness are synthetic fixtures.")
