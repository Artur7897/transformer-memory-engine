# Stage 15 — Significance anchor lifecycle (experimental)

**Status:** source proposal on top of tested Stage 14 (commit 163736c).
Compilation, full regression tests and longitudinal simulations remain required.
No production state is modified by this patch.

## Rationale

An extraordinary event or an important relationship may matter after years of
inactivity. Protect the significance, not continuous activation. Meaning can
change through new experiences and through reevaluation of old ones. An anchor
is not truth, confidence, a safety permission or an instruction to act.
Relations remain directed associations, not automatically causal assertions.

The pre-existing `anchor_tokens` set is also used for structural document and
skill roots, so changing it to describe personal significance would risk
breaking retrieval. This stage leaves that existing set and its semantics
unchanged. A distinct optional significance record can reference any existing
token or existing directed relation. No old flag is guessed to indicate personal
importance. A caller may explicitly register a significant legacy token with
recorded evidence. The significance record remains as history even when inactive.

## Two strategies to compare

Both strategies have the same externally supplied release threshold, higher
restore threshold and minimum number of consecutive decisive reviews
(minimum two to prevent a lone assessment from toggling the label). No default
or production parameter combination is selected. Hysteresis prevents an equal
threshold from instantly flipping the state in both directions.

### A — Binary

Significance is Boolean, and the reviewed numeric target is applied to an
existing dynamic dimension:
- token: Stability through apply_stability_target;
- relation: Weight through apply_relation_event.

When the updated score crosses the relevant threshold and the required
consecutive reviews have accumulated, the significance flag can be released or
restored. An inactive flag does not delete the token or relation. The tradeoff
is deliberate: weakening existing stability or weight may affect retrieval.
The long-term tests must show whether this coupling is beneficial or distorts
the memory's actual availability. Retention and activation are not changed by
this review operation.

### B — Continuous

An additional significance strength in [0,1] changes through the existing
inertia formula. For a token use the same effective Stability inertia as
strategy A (including the existing optional L3 bonus); for a relation use its
existing Relation Inertia. This shared choice is an experimental coupling
for comparing the alternatives, not a calibrated decision or new inertia axis.
Stability, weight, retention and activation do not change in this variant.
The active label uses the same release/restore thresholds and review count as A.

Neither strategy auto-boosts activation, attaches truth to a relation, changes
inertia, nor triggers review merely because clock time passes. Registration
itself does not change numeric memory weights. The significance label alone is
not a guarantee of graph retrieval or proof that the underlying inference is
correct. A released anchor can be restored using further evidence.

## Review protocol

The trusted runtime or evaluator explicitly supplies a registration and later
reviews with the subject, evidence record reference, time, rationale, verdict,
and target when decisive. Reflection/SLEEP may identify a review candidate but
their existing analysis does not automatically commit it. The review commit
requires ACTIVE, as the LLM-dependent semantics and authorization remain
outside the TME. A pending review can be handed back after SLEEP.

- Reaffirm: target must be equal to or above the current score.
- Relativize: target must be equal to or below the current score.
- Inconclusive: no target, no change or label transition; the previous decisive
  review streak remains, and future evidence may change it.

Every review requires existing, available contextual evidence or experience
context. Evidence should be relevant to the specific subject; the runtime must
verify that semantic relationship. The TME prevents use of missing, future,
model-only and raw adjacency evidence as the sole qualifying basis. It refuses
reuse of the same review ID or source reference for this anchor, including
the registration source. Different textual references do not establish true
independence. At admission known shared contextual source ancestry is also
rejected, including undated links already present; future-dated links are
excluded. If dependencies are discovered later, past review receipts remain
intact. Further reasoning about earlier dependent judgments requires an
explicit follow-up review; there is no silent rollback. Experience lineage
links are not assumed to be evidence copying, as a new independent experience
may refer to an older one. The evaluator is responsible for actual independence.

Review receipts record source, time, before/after score, applied inertia,
streak and decision. Validation checks the receipt chain, source availability
and numerical consistency. Binary mode intentionally reads the real current
stability/weight before each review, since other existing mechanisms may have
changed it in the meantime. It never silently toggles a significance label
when those external dynamics change. No subjective experience or correctness
is inferred by the engine.

## Integration and compatibility

- No changes to the existing Learning-B ranking, evidence truth assessment,
  Activation/Retention paths, skill execution or SLEEP scheduler.
- Active significant token anchors and relation endpoints are excluded from
  legacy text-duplicate/abstraction candidates until reviewed preservation is
  implemented. Dissolution removes this extra protection, not the originals;
  independently protected Stage-14 experience records stay protected.
- Existing CHIMERA versions 1 and 2 remain supported. A state containing any
  significance anchor history uses container version 3, with or without
  Stage-14 experiences. Older binaries reject this version rather than
  discard records. The unversioned JSON save/load remains disabled for extended
  metadata. State changes use the existing validated atomic container update.
- The profile, thresholds and review sources are not authenticated by this
  library. Use only a trusted runtime/evaluator with access to the named
  entity's private state. No live Lucy state is needed for the test suite.

## CLI (isolated test state only)

`anchor-lifecycle-bridge <register|review|list> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>`

Register (example values are solely test inputs; evidence must already exist):

```json
{
  "subject": {"kind":"relation","from":"trigger","to":"event"},
  "policy":{
    "strategy":{"mode":"continuous","initial_strength":0.9},
    "release_threshold":0.3,"restore_threshold":0.75,"minimum_reviews":2
  },
  "evidence":{"kind":"contextual","id":"initial-event"},
  "created_at_unix_ms":1,
  "reason":"Exceptional reviewed connection"
}
```

Binary strategy uses `{"mode":"binary"}`. Token subject uses
`{"kind":"token","token_id":"event"}`.

Review (separate recorded evidence, not reusing registration reference):

```json
{
  "id":"review-1",
  "subject":{"kind":"relation","from":"trigger","to":"event"},
  "evidence":{"kind":"contextual","id":"new-event"},
  "reviewed_at_unix_ms":2,
  "assessment":"relativize",
  "target":0,
  "reason":"New relevant evidence for changed conditions"
}
```

List is read-only and accepts `-` for the final argument.

## Simulation acceptance

Test A and B on identical events, same inertia and review budget. Measure
not only the significance trajectory but also recall/graph retrieval, stability,
retention and unprompted activation. Include ten years of inactivity, a single
incorrect review, repeated-source and dependent-evidence attempts, new evidence
that reverses a conclusion, multiple LLMs, and subsequent restoration. No
anchor-specific calibration or semantic scoring is accepted based on unit tests
alone. The new tests are small structural fixtures, not a completed decade-long
simulation. Continuous SLEEP checkpoints, source selection and skill integration
remain separate work.
