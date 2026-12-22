#!/usr/bin/env python3
"""Display measured values from the actual Phase 2 Rust run."""
import json
import sys
from pathlib import Path

def main():
    if len(sys.argv) != 2:
        raise SystemExit("Usage: summarize_anchor_longitudinal.py <report.json>")
    report = json.loads(Path(sys.argv[1]).read_text())
    if report["schema"] != "tme.anchor.longitudinal.v1":
        raise SystemExit("Unexpected report schema")
    runs = report["runs"]
    assert report["resume_matches_continuous"]
    assert all(r["original_preserved"] and r["records_before_return"] == 1
               and r["new_document_is_read"] and r["new_verification_is_experienced"]
               and len(r["rejected"]) == 4 for r in runs)

    def at(r, key):
        return next(v for v in r["points"] if v["phase"] == key)

    print("TME SIGNIFICANCE ANCHORS — PHASE 2")
    print(f"{len(runs)} profiles; twenty-year idle control; all resume comparisons identical")
    print("Actual TME commits, synthetic observations and assessor verdicts.")
    print("Original experience preserved; document and own verification kept distinct.")
    print("Four invalid review attempts rejected per profile (duplicate, derived, model, future).")
    print("\nREFERENCE PROFILES — inertia 0.50, L3 bonus 0.50")
    for r in runs:
        p = r["profile"]
        if p["inertia"] != 0.5 or p["l3_bonus"] != 0.5:
            continue
        print(f'\n{p["mode"]}/{p["subject"]}')
        for label in ["initial", "year_20_before_return", "new_document",
                      "single_wrong_review", "inconclusive", "correction",
                      "relativize_1", "relativize_2", "relativize_18",
                      "reaffirm_1", "reaffirm_2", "reaffirm_24"]:
            x = at(r,label)
            print(f'  {label:22} active={int(x["active"])} score={x["score"]:.4f} '
                  f'S={x["stability"]:.4f} W={x["relation_weight"]:.4f} '
                  f'R={x["retention"]:.4f} A={x["activation"]:.4f} '
                  f'{x["level"]} old-rank={x["old_rank"]}')
    print("\nPROFILE COMPARISON — release/restore counts within each evidence series")
    print(f'{"subject/mode":21} {"I":>4} {"L3":>4} {"release":>8} {"restore":>8} '
          f'{"low score":>10} {"low level":>9} {"old rank":>8} {"end score":>10}')
    for r in runs:
        p = r["profile"]
        low = at(r,"relativize_18")
        final = at(r,"reaffirm_24")
        name = f'{p["subject"]}/{p["mode"]}'
        print(f'{name:21} {p["inertia"]:4.2f} {p["l3_bonus"]:4.2f} '
              f'{str(r["first_release"]):>8} {str(r["first_restore"]):>8} '
              f'{low["score"]:10.4f} {low["level"]:>9} {str(low["old_rank"]):>8} {final["score"]:10.4f}')
    r = runs[0]
    print(f'\nScope evidence (stored observations, not independent review counts): '
          f'v1 success={r["v1_observed"]}; v2 observed={r["v2_observed"]}, '
          f'missed={r["v2_missed"]}; mixed v2 requires review={r["v2_review_required"]}')
    print(f'Confirmed runtime before return: {r["confirmed_runtime_before_return_ms"]} ms; '
          f'unconfirmed elapsed gap: {r["offline_ms"]} ms')
    print("Rank is a diagnostic of a fixed historical cue, not a current-method recommendation.")
    print("No selected calibration, real LLM switch, autonomous source search or full recall claim.")

if __name__ == "__main__":
    main()
