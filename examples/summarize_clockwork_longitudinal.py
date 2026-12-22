#!/usr/bin/env python3
"""Read the actual Rust simulation report. No calculation of TME updates."""
import json
import sys
from pathlib import Path


def main():
    if len(sys.argv) != 2:
        raise SystemExit("Usage: summarize_clockwork_longitudinal.py <report.json>")
    report = json.loads(Path(sys.argv[1]).read_text())
    if report["schema"] != "tme.clockwork.longitudinal.v1":
        raise SystemExit("Unexpected report schema")
    runs = {run["profile"]["name"]: run for run in report["runs"]}
    ref = runs["reference"]
    assert report["event_count"] == len(report["timeline"])
    assert report["reference_resume_matches_continuous"]
    assert all(r["events_processed"] == report["event_count"] and
               r["checkpoint_reload_verified"] for r in runs.values())

    def at(run, day, token):
        cp = next(c for c in run["checkpoints"] if c["day"] == day)
        return next(s for s in cp["samples"] if s["token"] == token)

    def brief(s):
        return f'{s["level"]} A={s["activation"]:.4f} S={s["stability"]:.4f} R={s["retention"]:.4f}'

    def scores(run, day, token):
        s = at(run, day, token)
        return f'{s["level"]}/{s["retention"]:.4f}'

    print("TME CLOCKWORK LONGITUDINAL — PHASE 1")
    print("Synthetic outcomes; real TME commits. No measured semantic recall accuracy.")
    print(f'{len(runs)} profiles, {report["event_count"]} events/profile, '
          f'{report["last_day"]} simulated days, reference resume identical')
    print("\nREFERENCE — memory checkpoints (A=activation, S=stability, R=retention)")
    tracks = {
        "spaced": [0, 365, 1825, 3650, 7300],
        "burst": [0, 13, 365, 7300],
        "idle": [0, 180, 7300],
        "reviewed_idle": [0, 180, 7300],
        "rare_event": [0, 7299, 7300],
        "changed_context": [729, 880, 910, 1095, 7300],
        "deep_reactivation": [1824, 1825, 1830, 7299, 7300, 7301, 7314],
    }
    for token, days in tracks.items():
        print(f"\n{token}:")
        for day in days:
            s = at(ref, day, token)
            c = s["counts"]
            print(f'  d{day:5} {brief(s)}  attempts={c["attempts"]} '
                  f'qualified={c["qualified_successes"]}/{c["qualified_failures"]}')

    print("\nPROFILE COMPARISON — level/retention")
    print(f'{"profile":25} {"burst d13":13} {"spaced d365":13} '
          f'{"error d880":13} {"recovery d1095":16} {"deep d1825":13} {"deep S":>8} {"TME bytes":>12}')
    for name, run in runs.items():
        print(f'{name:25} {scores(run,13,"burst"):13} '
              f'{scores(run,365,"spaced"):13} {scores(run,880,"changed_context"):13} '
              f'{scores(run,1095,"changed_context"):16} {scores(run,1825,"deep_reactivation"):13} '
              f'{at(run,1825,"deep_reactivation")["stability"]:8.4f} {run["final_tme_bytes"]:12}')
    print("\nBurst gap qualification:")
    for name in ("reference", "gap_48h"):
        c = at(runs[name], 13, "burst")["counts"]
        print(f'  {name}: {c["qualified_successes"]}/{c["attempts"]}')
    print("Activation ablation (same monthly evidence):")
    for name in ("reference", "activation_fixed"):
        print(f'  {name}: {brief(at(runs[name],365,"spaced"))}')
    print("\nNo profile is approved as a production default by this experiment.")


if __name__ == "__main__":
    main()
