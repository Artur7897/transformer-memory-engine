# Stage 18 — Skill Lifecycle (experimental Learning B)

## Purpose

Represent acquired practical competence separately from information, instructions,
and execution authorization. A runbook is a source of instructions; a Skill token
is a reusable candidate for a meaningful step; a skill revision is a contextual
composition of those steps. Neither registration nor repetition proves competence.

Stage 18 adds a persistent evidence ledger, not a model trainer, planner, shell,
tool dispatcher, permission system, or replacement for the existing learning and
memory dynamics. All external execution stays with the runtime and Tool Gateway.

## Definitions and reusable steps

Register an immutable, sequential revision (starting at 1) with an origin
reference, exact environment/interface/interface version/conditions, meaningful
step intents, and explicit validation criteria. Each step references a Skill
token and has its own identity within the composition. Steps may be actions,
preconditions, decisions, verifications, evidence or recovery. Dependencies refer
to earlier steps in the same revision; required steps cannot be silently omitted.
Inputs, outputs, guards and capability references are descriptive metadata for
a trusted runtime, not executable or internally interpreted policy expressions.

Existing Skill tokens may be reused across multiple compositions. New candidate
tokens may be supplied atomically with a definition, with finite, nonzero
vectors from an external embedder. No existing token is replaced, and candidate
admission does not add competence. A registered Skill token cannot be
reclassified through the normal token-kind setter. A change to a procedure or
its applicability is a new revision, without automatic transfer of approval.

The minimum independent successes, distinct cases and required cases are
explicit experiment parameters. They are not calibrated constants. The fixture
uses two successes in two named cases solely to make coverage tests reproducible.

## Attributable practice and complete tests

Record a trial with its revision, exact scope, case, purpose, practice mode,
instruction consultation/intervention flags, start/availability/record times,
step observations with actor and assistance flags, and a final result with
expected and observed outcome and evidence reference.

- Demonstrated: observations of an example, not independent ability.
- Guided: performance with guidance.
- Supervised: performance under supervision.
- Independent: no instruction consultation or intervention; independent
  composition evidence additionally requires an attributable successful complete
  trace with no assisted or operator-executed steps, and a successful final result.
- Step practice can establish attributable success for an isolated step, but
  cannot establish competence in the whole procedure. In composition tests an
  independently credited step must have independently confirmed dependencies.

Verified tool results and external observations are eligible evidence sources.
Model statements are not verification. Evidence labels and references are
submitted by the trusted caller: this engine does not authenticate receipts,
verify the semantics of expected/observed text, or prove that a new reference
names a genuinely new real-world event. A real integration must establish that
trust boundary. Event IDs are unique in the skill ledger; repeated references
across trials never count as new independent evidence. A repetition of an
already known receipt does not open a new maintenance finding by itself.

An attributable successful prefix is retained even when a later step or final
result fails. A verified failure, unknown outcome, or final success inconsistent
with the mandatory trace is adverse evidence for that specific revision, scope
and case. An outcome describes task execution, not the positive/negative value
of a domain result. Different scopes are logged but do not validate or invalidate
the registered scope. Step observations are limited to one per step per trial;
retries belong to separate trials.

## Review and recovery

Case status is derived from the ledger: candidate, learning, evidence available,
validated for case, review required, suspended, or out of scope. An explicit
review must cite sufficient qualifying independent composition trials and
satisfy the revision's coverage criteria. A trial alone never promotes a skill.

A new adverse observation after a review marks the affected case for review.
Other approved cases are unchanged. A subsequent success is not enough on its
own to erase failure; approval must select qualifying recovery evidence linked
to prior adverse trials in the reviewed cases. Recovery must refer to the same
revision, scope and case and occur after the prior evidence was available.
A diagnostic reference may explain the process, but is not a causal proof.
Historical observations and reviews remain intact. Explicit suspension and
re-approval are recorded as new reviews rather than editing earlier entries.

Case assessments and trial analyses can be reconstructed at a recording-time
cutoff. Shared step history retains the original composition, scope, actor and
evidence; approval never automatically crosses composition or revision boundaries.

## Integration with prior stages

- Stage 14: optional experience IDs must exist and be available by trial
  availability and recorded by trial recording. Experience perspective and
  provenance are not changed by a skill trial.
- Stage 15: no new automatic token or relation anchor changes.
- Stage 16: Reflection and continuous SLEEP can identify a skill review finding
  for a revision. The finding fingerprint tracks pending adverse evidence and
  qualifying independent trials, not replayed receipts. Acknowledging a
  maintenance finding is not skill approval or revocation.
- Stage 17: optional linked acquisition sessions must already be closed when
  the trial is recorded. An unresolved acquisition can be part of the context.
  A lookup result, runbook, or recovery link does not itself establish ability.

No activation, stability, retention, relation weights or inertia are changed by
recording or reviewing a skill trial. Existing mechanisms remain in place.
Calibration, automatic practice scheduling and semantic generation of candidate
steps are intentionally outside this change. A skill assessment always reports
that gateway authorization is separately required and execution is disabled in
this adapter.

## Persistence and adapter

State containers with a nonempty skill ledger use container version 6. Versions
1–5 remain readable and unchanged when no skill entries are added. Older
executables do not read version 6. Legacy JSON saving/loading rejects extended
metadata, as in previous stages. The state container validates the ledger and
atomically persists mutations. All skill commits require ACTIVE. The existing
continuous sleep cursor and findings remain persistent.

The CLI is:

    skill-lifecycle-bridge <command> <state-dir> <state-uuid> <entity-serial> <json-file>

Commands and input shapes:

| Command | JSON input |
| --- | --- |
| register | definition: SkillRevision, new_tokens: optional StateToken array |
| trial | SkillTrial |
| review | SkillReview |
| revision | skill_id, revision, cutoff_unix_ms |
| analysis | trial_id, cutoff_unix_ms |
| assess | skill_id, revision, scope, case_id, cutoff_unix_ms |
| history | token_id, cutoff_unix_ms, limit (1–1024) |

Read commands are nonmutating. All mutations require the matching state UUID and
entity serial. As with the existing local bridges, these identifiers are not
authentication credentials. File access, caller authentication and tool
authorization remain deployment responsibilities.

## Tests and limitations

Run cargo test --locked --all-targets on an isolated Stage 17 source snapshot
after applying this patch. The 17 new integration tests cover demonstration,
guided and supervised learning, mandatory traces and dependencies, partial
success, replay, explicit case validation, correction after failure, scope and
revision changes, reusable step history, atomic admission, suspension, adaptive
acquisition context, Reflection/SLEEP, versioned storage, lifecycle gates and CLI
binding. These deterministic fixtures assess structural invariants, not actual
long-term skill quality.

The ledger is replayed in memory and state updates write the versioned whole
state. Per-definition, trial and review sizes are bounded, but total history
size, replay latency and long-horizon resource usage are not yet benchmarked.
No inference about real competence, model independence or personality
continuity follows from unit/integration tests alone. Those require longitudinal
simulations and later runtime experiments.
