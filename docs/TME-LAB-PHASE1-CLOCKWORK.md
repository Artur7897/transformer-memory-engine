# TME Laboratory — Phase 1: longitudinal Clockwork dynamics

**Base:** Stage 18, user-verified revision c37fdfe.
**Status:** reproducible experimental replay; no production calibration.

The earlier dynamics replay and Clockwork tests established explicit event
semantics. This experiment extends those observations to a shared 20-year
timeline without introducing a second implementation of TME dynamics.

## Run

    cargo test --locked --all-targets
    cargo run --locked --release --example clockwork_longitudinal > clockwork-report.json
    python3 examples/summarize_clockwork_longitudinal.py clockwork-report.json

The example uses a fresh in-memory Memory for each profile. The only state files
are versioned containers created in temporary directories, using a fixed
synthetic UUID and serial. It does not open Lucy's state or any other existing
TME. It uses no LLM, service, network, external clock or wallet. Engine source,
schema, existing tests and production defaults are unchanged.

The report includes the exact timeline, seed values, all profile parameters,
checkpoint observations, event counters, serialized state size, and SHA-256
of the final serialized Memory. The reference replay compares uninterrupted
execution with a real save/load after one simulated year. A checkpoint is
sampled after all events assigned to its day. The experiment continues for 14
days after its 7,300-day twentieth-year checkpoint. A year is exactly 365
synthetic days; this is not a civil calendar.

## Workloads

| Token | Sequence |
| --- | --- |
| spaced | Successful recall every 30 days for 20 years; no stability target. |
| burst | Five successful recalls per day, 14 days; then no events. |
| idle | One success, then no events for the remaining timeline. |
| reviewed_idle | Same initial state and first success as idle; monthly explicit activation reviews only. |
| rare_event | One early event with a structural anchor flag; a supplied successful recall 20 years later. |
| changed_context | Monthly success, six failed recalls after year 2, then successful recalls again; explicit reviewed stability targets 0.20 at day 730 and 0.90 at day 910. |
| deep_reactivation | Sparse early recall; six daily successes and explicit stability targets at year 5; a failure at year 20, and later successes. |

The rare-event fixture is not a Stage-14 autobiographical provenance experiment,
and its structural anchor flag is **not** a Stage-15 significance anchor. A
later experiment will compare binary and continuous significance anchors on
both tokens and relations. Here the control deliberately has no autonomous
decay, and its final successful recall is supplied rather than discovered.

## Parameters

The reference is an experimental starting point, not a production default.
Retention adjustment rate 0.20, elapsed gap 12 hours, activation/stability/
retention inertia 0.20/0.30/0.70, L3 bonus 0.50, activation gain 0.30 and review
decay 0.20. The 10 variations each change only one of these values, leaving the
same events, token seeds, and stability review targets. They test rates 0.05 and
0.50, retention inertia 0.20 and 0.95, stability inertia 0.10 and 0.90, L3 bonuses
0.0 and 0.85, fixed activation (inertia 1.0), and a 48-hour qualifying gap.

Rates and inertia can be mathematically confounded, so a similar effect in two
profiles is not evidence that both dimensions are necessary. Look at outcomes
and transition timing, not only end values.

## Measured versus supplied

Actual TME calls: apply_recall, apply_adaptive_event, apply_stability_target,
memory_level, metadata and retention integrity validation, state-container
create/load. Every profile replays the same externally supplied recall outcomes.
The current engine does not generate passive forgetting from elapsed time.
Activation reviews do not implicitly reduce retention or stability.
No automatic stability target, LLM observation, semantic retrieval, anchor
strength change, information reacquisition, deletion or skill learning is
invented by this runner. The final retention estimate is not a measured
probability of recall or factual accuracy. L1/L2/L3 are existing derived
memory levels, not physical storage tiers.

A reported stable idle memory is a control observation, not proof it will be
recalled in real use. The 48-hour gap profile illustrates the implementation
detail that a qualifying interval is measured from the preceding attempt,
including unqualified attempts. Short repeated attempts can therefore prevent
qualification entirely during a dense burst.

The compact JSON and exact versioned container sizes measure only this small
fixture's serialized state, not peak RAM, I/O write amplification, or
scalability. Actual elapsed runtime can be measured externally with shell time;
the replay report itself excludes performance clocks for reproducibility.

## Regression checks

Seven added tests check burst qualification, the 20-year inactivity control,
activation-only review, L3 response, save/load equivalence and deterministic
replay, chronological input rejection, and failure/recovery reporting.

Do not tune parameters to make these assertions pass: they protect the current
mechanisms. The parameter sweep provides measurements for discussion, not
acceptance criteria for personal continuity. Subsequent phases cover
significance anchors, actual retrieval under interference, conflicting
observations, Sleep scheduling, adaptive acquisition, skill lifecycle, and
experience provenance before larger cross-mechanism workloads.
