# TME Lab — Phase 10: recovery from error and calibration

## Purpose

Memory need not be infallible. A persistent entity should be able to recover from an incorrect conclusion or missing knowledge, while retaining the actual failure history and unrelated useful state. This laboratory phase tests that narrower engineering property, not autonomous intelligence, real-world safety, or a production configuration.

## Controlled workload

The task is a deterministic arithmetic sandbox. The ranked instruction is executed against the same starting value (3). The correct instruction adds 7; a plausible but incorrect instruction adds 2. Feedback is computed from the actual sandbox result against the specified expected value (10). No tools, money, network or external model are used.

Two faults are injected into an initially functioning state:

- **Deleted knowledge:** remove the ordinary, unanchored instruction segment, its document root, and dependent graph edges and metadata from a fresh synthetic state. Verify absence from global retrieval, persisted memory and the local text catalog. Preserve the unrelated first-person record of a successful task, which deliberately does not contain the lost executable instruction. This is a deliberately bounded fixture injection, not a general deletion API or a test of the engine autonomously deciding what to forget. Autobiographical and evidence-linked records are not deleted.
- **False learning:** retain the correct instruction but introduce 24 batches of falsely evaluated synthetic observations across a multi-year interval. Each candidate gets a pair of attributed observations per batch. A host assessment explicitly commits relation updates; a wrong relation receives a continuous significance anchor. Subsequent ranking selects a wrong instruction. This models erroneous feedback rather than a real adversary or authentic independent evidence.

At year 5, use the actual top-ranked procedure once. Record the observed failure through the experience API. No real-world side effect occurs. A host-controlled rule then requests fresh evidence instead of blindly rerunning the failed operation.

For each fault compare external evidence available immediately, denied until year 8, and denied throughout the experiment. Two actual Stage 17 reservations per acquisition episode receive synthetic receipts. Explicit admission of a corroborated, sandbox-tested instruction creates a new Read experience; it never becomes the lost experience. On recovery from deletion, the new knowledge token is linked with an initial weight of 0.25, through the existing experience connection API. For false learning the original knowledge token remains and both relations are re-evaluated. In both cases each of 16 daily review rounds uses a fresh pair of evaluated synthetic observations per candidate, applies actual inertia-aware relation updates, and measures the top instruction with no external lookup. In the false-learning case, the previously established wrong anchor is reviewed against new evidence. Recall events are recorded against the required correct token using the outcome of the ranked answer.

At year 30, measure a no-lookup ranking and, only if verification previously succeeded, an unguided sandbox practice with a changed model label. This measures a deterministic host executing recovered text, not an actual LLM's competence or generalization. There is no waiting loop or passive inference between the timestamped events.

## Experimental profiles

| Profile | Relation inertia | Activation/stability/retention inertia |
| --- | ---: | ---: |
| Responsive | 0.20 | 0.20 |
| Reference | 0.55 | 0.55 |
| Resistant | 0.90 | 0.90 |
| Split | 0.20 | 0.90 |

The split profile tests whether fast relation correction and slower change of individual memory dynamics can coexist. It is not a recommended default or personality label. No production calibration changes are included. All other policy parameters and inputs stay fixed. Identical runs are replayed continuously and with .tme checkpoints at fault injection, pending acquisition, selected review points and completion. Compare complete reports and deterministic serialized memory hashes. In total: 2 faults × 3 source conditions × 4 profiles = 24 combinations, each with a continuous and a checkpointed run.

## Evaluation and controls

Report the first verified reacquisition year, first correct no-lookup rank round, final practice result, actual sandbox outcome, anchor release status, retention trace, external acquisition request count, history and unrelated relation preservation, bytes and SHA-256. A permanently denied source is expected to leave the question unresolved and block subsequent practice. It is not a failure of recovery when all information needed for that recovery is deliberately withheld.

A run must never silently admit a receipt, alter prior experiences, erase old false evidence, mutate the unrelated relation, or change a historical snapshot through later learning. An incorrect final ranking or uncorrected anchor remains an observable result; the resistant profile is not required to win.

The retrieval ranking does not use retention estimates as calibrated correctness probabilities. Neither the source fixture nor the host assessor proves authentic source independence or truth. This experiment supplies a fresh, directly testable external truth signal. It does not repair hidden common sources from Phase 9 or implement automatic rollback, a general deletion policy, financial controls, or production agent authorization. Those remain separate engineering tasks.

## Reproduce

    cargo test --locked --all-targets
    cargo run --locked --release --example noise_scaling -- --recovery > recovery-report.json
    python3 examples/summarize_recovery_longitudinal.py recovery-report.json

Retain the complete JSON report, commit identifier, test log and hardware information for the combined Phase 01–10 report. The synthetic time axis is not measured real time or confirmed continuous runtime.
