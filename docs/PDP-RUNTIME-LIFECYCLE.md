# Universal PDP Runtime — lifecycle laboratory 0.2.0

This milestone adds local lifecycle receipts to the verified read-only identity
and TME binding foundation. It makes no model calls and executes no external
tools. The TME container is validated but never modified.

## Operator-controlled laboratory

Use a **test copy** of a compatible identity package and .tme state, with a
separate, existing runtime directory. Do not start a production PDP until the
operator has explicitly approved the remaining integration milestones.

    pdp-runtime lifecycle-status <identity.webp> <state.tme> <runtime-dir>
    pdp-runtime lifecycle-run <identity.webp> <state.tme> <runtime-dir> 5

The bounded run (1–3600 ticks) records its first start and attempts one
checkpoint per second, then records a clean stop. This is a lifecycle-only
process, not the activation of an operational agent. No secrets or model
context are recorded.

## Continuity semantics

- First activation is the first **durable local lifecycle start** in this
  directory. It is not inferred from package creation or an inscription time.
- A stable binding records exact package SHA-256, serial, TME State ID and
  declared runtime instance ID. A changed package is refused.
- Two alternating checksum-protected snapshots retain the latest and previous
  checkpoint. Replacement is atomic on the tested Linux filesystem design;
  the staged file and directory entry are synced. A per-instance advisory
  lock is held for the complete run. The same directory must be reused.
- Confirmed time comes from monotonic elapsed observations corroborated by
  wall-clock samples. A tick longer than 2500 ms, zero elapsed, backward wall
  time, or a wall/monotonic discrepancy over 500 ms receives no time credit.
  The threshold is an initial lab parameter, not a cognitively calibrated
  measure. Real intervals can be conservatively undercounted.
- A restart after a last active checkpoint records the previous session as
  interrupted, without assuming when it ended. Gap duration is an observed
  wall interval and is not confirmed runtime or proven downtime.
- A normal bounded completion writes a clean-stop receipt. SIGINT / SIGTERM
  are not yet handled as a cooperative stop; abnormal termination remains
  an interrupted checkpoint.
- Aggregates and the first start are retained alongside the latest 32
  completed receipts; older detailed receipts are not retained in this
  milestone. TME event ingestion and long-term audit export are later steps.
- An invalid or inconsistent redundant slot fails closed. A missing slot
  fails closed except for the valid sole sequence-1 checkpoint (the initial
  state); loss of sequence 2 leaving only sequence 1 cannot be distinguished
  from that initial state. No
  automatic recreation from a damaged journal is attempted. Both snapshots
  deleted together cannot be distinguished from a new directory without a
  trusted external registry or backup.
- An active checkpoint is not a liveness assertion. Status inspection
  does not take a write lock, so a concurrent checkpoint can lead to a
  transient inconsistent read. Retry after the session is stopped.

## Security and research limits

The lock protects cooperative processes within one trusted directory on one
host. It is not a distributed lease or a TME write lock. It does not prevent
an operator from copying the directory or altering a checksum-protected
record. A checksum is not a signature. These paths are trusted local operator
paths, not an upload API or an untrusted code sandbox.

The new tests are designed to cover restart, interrupted sessions, real child-process termination,
bounded storage, clock discontinuities, cross-binding, locking, corruption
and unchanged TME and identity files. Actual hardware power loss, other
filesystems, live model switching, and TME ingestion remain to be tested.
The state contains observed runtime evidence; it does not establish
subjective experience or consciousness.
