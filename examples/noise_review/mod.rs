//! Phase 7: explicit host review of misleading graph relations.
//! The verifier is a controlled fixture, not an automatic truth detector.
use super::*;
mod integrated;
mod adversarial;
mod recovery;
pub(super) fn recovery_cli() -> Result<(), Box<dyn std::error::Error>> { recovery::run_cli() }
pub(super) fn adversarial_cli() -> Result<(), Box<dyn std::error::Error>> { adversarial::run_cli() }
pub(super) fn integrated_cli() -> Result<(), Box<dyn std::error::Error>> { integrated::run_cli() }
use serde_json::Value;
use transformer_memory_engine::{
    adaptive_acquisition::*,
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    evidence_dependencies::DependencyKind,
    experience::EvidenceSource,
    external_acquisition::ExternalSourceKind,
    relation_dynamics::RelationEvent,
};

const DAY: i64 = 86_400_000;
const NOW: i64 = 20 * 365 * DAY;
const ROUNDS: usize = 8;
const INERTIAS: &[f32] = &[0.2, 0.55, 0.9];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Corroborated,
    Unavailable,
    Replayed,
    Copied,
    Conflicting,
    ModelOnly,
    Outdated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Assessment { Applicable, Inapplicable, Unresolved }

#[derive(Clone)]
struct Observation {
    record: ContextualEvidenceRecord,
    // This origin is supplied by the controlled external observation fixture,
    // not inferred from different references or model-generated text.
    origin: String,
}

fn relation_weight(m: &Memory, from: &str, to: &str) -> Option<f32> {
    let key = serde_json::to_string(&(from, to)).ok()?;
    m.relations.get(&key).map(|r| r.weight)
}

fn snapshot(m: &Memory) -> Result<Value, String> {
    serde_json::to_value(m).map_err(|e| e.to_string())
}

fn checkpoint(m: &mut Memory) -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join(format!("{STATE_ID}.tme"));
    let before = snapshot(m)?;
    state_container::create(&path, STATE_ID, SERIAL, m).map_err(|e| e.to_string())?;
    let restored = state_container::load(&path, STATE_ID, SERIAL).map_err(|e| e.to_string())?;
    require(before == snapshot(&restored)?, "Review checkpoint changed memory")?;
    *m = restored;
    Ok(())
}

fn record(id: &str, from: &str, to: &str, version: u32, at: i64,
    applicable: bool, reference: String, source: EvidenceSource) -> ContextualEvidenceRecord
{
    ContextualEvidenceRecord {
        schema_version: CONTEXTUAL_EVIDENCE_SCHEMA_VERSION,
        id: id.into(), from: from.into(), to: to.into(), occurred: applicable,
        observed_at_unix_ms: at - 1, available_at_unix_ms: at,
        source, reference,
        context: BTreeMap::from([
            ("interface_version".into(), version.to_string()),
            ("observation_kind".into(), "evaluated_applicability".into()),
        ]),
    }
}

// Only this synthetic receipt producer may use the expected-answer label.
// The review policy sees evaluated outcomes and provenance, not that label.
fn fixture_observation(
    expected: Option<usize>, candidate: usize, mode: Mode, source: usize,
    session: &str, from: &str, to: &str, version: u32, at: i64,
) -> Option<Observation> {
    if mode == Mode::Unavailable { return None; }
    let mut applies = expected == Some(candidate);
    if mode == Mode::Conflicting && source == 1 { applies = !applies; }
    let reference = format!("fixture:review/{session}/{}", if mode == Mode::Replayed { 0 } else { source });
    let r = record(&format!("{session}-{source}"), from, to, version, at, applies, reference,
        if mode == Mode::ModelOnly { EvidenceSource::ModelStatement }
        else { EvidenceSource::VerifiedToolResult });
    let mut r = r;
    if mode == Mode::Outdated { r.observed_at_unix_ms = at - DAY; }
    Some(Observation {
        record: r,
        origin: format!("{session}/{}", if matches!(mode, Mode::Copied | Mode::Replayed) { 0 } else { source }),
    })
}

// Experimental host assessment. Conservative on missing, stale, copied,
// unverified or conflicting observations. Distinct reference strings alone
// are NOT sufficient; independent origins are explicitly supplied in the lab.
fn assess(m: &Memory, observations: &[Observation], from: &str, to: &str,
    version: u32, at: i64) -> Result<Assessment, String>
{
    let mut origins = BTreeSet::new();
    let mut references = BTreeSet::new();
    let mut outcomes = BTreeSet::new();
    let scope = version.to_string();
    for o in observations {
        let r = &o.record;
        if r.from != from || r.to != to || r.context.get("interface_version") != Some(&scope)
            || r.source != EvidenceSource::VerifiedToolResult || r.is_execution_adjacency()
            || r.available_at_unix_ms > at || r.observed_at_unix_ms > at
            || at - r.observed_at_unix_ms > 100
            || m.contextual_evidence.get(&r.id) != Some(r)
        { continue; }
        let dependencies = m.temporal_dependency_report_as_of(&r.id, at)?;
        if !dependencies.known_links.is_empty() || !dependencies.unknown_time_links.is_empty() {
            continue;
        }
        origins.insert(o.origin.as_str());
        references.insert(r.reference.as_str());
        outcomes.insert(r.occurred);
    }
    Ok(if origins.len() < 2 || references.len() < 2 || outcomes.len() != 1 {
        Assessment::Unresolved
    } else if outcomes.contains(&true) { Assessment::Applicable }
    else { Assessment::Inapplicable })
}

fn offer(source: usize) -> SourceOffer {
    SourceOffer {
        route: AcquisitionRoute::External {
            source_kind: ExternalSourceKind::Api, source_id: format!("fixture-verifier-{source}"),
        },
        available: true, fit: SourceFit::Direct,
        freshness: FreshnessCapability::CurrentCapable, basis: SourceBasis::Primary,
        estimated_cost_units: 1 + source as u64, estimated_latency_ms: 10,
    }
}

#[derive(Serialize, Debug, PartialEq)]
struct CandidateReview {
    candidate: String,
    assessment: Assessment,
    attempts: usize,
    estimated_cost: u64,
    repeated_reference_groups: usize,
    current_scope_mixed: bool,
    relation_before: Option<f32>,
    relation_after: Option<f32>,
    closure: AcquisitionClosure,
}

// All mutations of the graph are explicit and occur AFTER assessment and
// closure. Merely receiving data or recording evidence cannot change weights.
fn review_candidate(c: &mut Corpus, task: usize, candidate: usize, mode: Mode,
    round: usize, ordinal: usize, persist_pending: bool) -> Result<CandidateReview, String>
{
    let from = root(task);
    let to = c.docs[candidate].id.clone();
    let session = format!("review-{task}-{round}-{ordinal}");
    let base = NOW + (round as i64) * DAY + (ordinal as i64) * 1000;
    let offers = [offer(0), offer(1)];
    let weight_before = relation_weight(&c.memory, &from, &to);
    let relations_before = c.memory.relations.clone();
    c.memory.adaptive_acquisition_start(AdaptiveAcquisitionRequest {
        id: session.clone(),
        question: format!("Is {to} applicable to {from} for interface {}?", c.version),
        need: InformationNeed::ContradictoryEvidence, anchor_id: Some(from.clone()),
        query_vector: c.queries[task].clone(), max_depth: 1, batch_size: 1,
        max_attempts: 2, max_age_ms: Some(100),
        max_estimated_cost_units: 3, max_estimated_latency_ms: 20,
        profile: SelectionProfile::LowerEstimatedCost,
    })?;
    let mut observations = Vec::<Observation>::new();
    let mut cost = 0;
    for source in 0..2 {
        let pending = c.memory.adaptive_acquisition_advance(&session, &offers)?
            .committed_attempt.ok_or("Missing verifier dispatch")?;
        require(matches!(pending.outcome, AttemptOutcome::AwaitingExternalResult),
            "Expected external reservation")?;
        let AcquisitionRoute::External { source_id, .. } = &pending.offer.route else {
            return Err("Unexpected verifier route".into());
        };
        require(source_id == &format!("fixture-verifier-{source}"), "Unexpected verifier dispatch order")?;
        if persist_pending && source == 0 { checkpoint(&mut c.memory)?; }
        require(c.memory.adaptive_acquisition_plan(&session, &offers)?.status
            == SelectionStatus::AwaitingExternalResult, "Missing pending reservation")?;
        require(c.memory.adaptive_acquisition_advance(&session, &offers)?.committed_attempt.is_none(),
            "Duplicate verifier dispatch")?;
        let at = base + 10 * (source as i64 + 1);
        let observation = fixture_observation(c.expected[task], candidate, mode, source,
            &session, &from, &to, c.version, at);
        c.memory.adaptive_acquisition_record_result(&session, pending.number, ExternalResult {
            outcome: if observation.is_some() { ExternalOutcome::Found } else { ExternalOutcome::Unauthorized },
            reference: observation.as_ref().map(|o| o.record.reference.clone())
                .unwrap_or_else(|| format!("fixture:denied/{session}/{source}")),
            observed_at_unix_ms: observation.as_ref().map(|o| o.record.observed_at_unix_ms),
            received_at_unix_ms: at, new_query_vector: None,
        })?;
        cost += pending.offer.estimated_cost_units;
        if let Some(o) = observation {
            c.memory.record_contextual_evidence(o.record.clone())?;
            if mode == Mode::Copied && source == 1 {
                c.memory.record_timed_evidence_dependency(&o.record.id, &observations[0].record.id,
                    DependencyKind::CopiedFrom, at)?;
            }
            observations.push(o);
        }
    }
    require(c.memory.adaptive_acquisition_plan(&session, &offers)?.status == SelectionStatus::BudgetExhausted,
        "Review did not stop at configured attempt budget")?;
    let at = base + 21;
    let before = snapshot(&c.memory)?;
    let assessed = assess(&c.memory, &observations, &from, &to, c.version, at)?;
    let reflection = c.memory.reflect_contextual_as_of(&from, &to, "interface_version", at)?;
    require(before == snapshot(&c.memory)?, "Assessment or reflection changed memory")?;
    require(relations_before == c.memory.relations, "Evidence silently changed relation weights")?;
    require(!reflection.evidence_quality.independence_established, "Engine falsely certified independence")?;
    let closure = if assessed == Assessment::Unresolved { AcquisitionClosure::Unresolved }
        else { AcquisitionClosure::ContextSufficient };
    // "Sufficient" means the applicability question was answered, including
    // a verified negative answer; it does not mean the candidate is correct.
    c.memory.adaptive_acquisition_close(&session, ClosureRecord {
        reason: closure, assessed_at_unix_ms: at,
    })?;
    if weight_before.is_some() {
        let event = match assessed {
            Assessment::Applicable => Some(RelationEvent::Reinforce { delta: 0.25 }),
            Assessment::Inapplicable => Some(RelationEvent::ReviewDecay { rate: 0.5 }),
            Assessment::Unresolved => None,
        };
        if let Some(event) = event { c.memory.apply_relation_event(&from, &to, event)?; }
    }
    let after = relation_weight(&c.memory, &from, &to);
    require(assessed != Assessment::Unresolved || after == weight_before,
        "Unresolved review changed relation")?;
    Ok(CandidateReview {
        candidate: to, assessment: assessed, attempts: 2, estimated_cost: cost,
        repeated_reference_groups: reflection.evidence_quality.repeated_reference_groups,
        current_scope_mixed: reflection.mixed_context_values.contains(&c.version.to_string()),
        relation_before: weight_before,
        relation_after: after,
        closure,
    })
}

#[derive(Serialize, Debug, PartialEq)]
struct Round {
    round: usize, before_top1_correct: bool, after_top1_correct: bool,
    verified_selection: bool, selected_correct: bool, reviews: Vec<CandidateReview>,
}

#[derive(Serialize, Debug, PartialEq)]
struct Run {
    seed: u64, task: usize, mode: Mode, inertia: f32, documents: usize,
    baseline_top1_correct: bool, baseline_hit5: bool, initially_empty: bool,
    rounds: Vec<Round>, history_preserved: bool, tokens_preserved: bool,
    unreviewed_relations_preserved: bool, save_reload_matches: bool,
}

fn run(seed: u64, task: usize, mode: Mode, inertia: f32, rounds: usize,
    persist: bool) -> Result<Run, String>
{
    let mut c = Corpus::new(seed)?;
    c.advance(0, 64)?;
    c.advance(20, 512)?;
    let initial = c.rank(Method::Hybrid, task)?;
    let expected = c.expected[task]; // scoring only, outside the receipt producer
    let from = root(task);
    let initial_top = initial.first().copied();
    for &i in &initial {
        let to = &c.docs[i].id;
        if relation_weight(&c.memory, &from, to).is_some() {
            c.memory.set_relation_inertia(&from, to, inertia)?;
        }
    }
    // Historical positive report about the initial candidate under the old
    // interface. It becomes available now, independently of the current review.
    // It is retained even when new observations disagree about applicability.
    if let Some(i) = initial_top {
        let mut old = record("historical", &from, &c.docs[i].id, c.version - 1, NOW - 1,
            true, "fixture:historical-report".into(), EvidenceSource::VerifiedToolResult);
        old.observed_at_unix_ms = DAY;
        c.memory.record_contextual_evidence(old)?;
    }
    let historical = c.memory.contextual_evidence.clone();
    let states = c.memory.states.clone();
    let original_relations = c.memory.relations.clone();
    let mut reviewed_keys = BTreeSet::new();
    let mut results = Vec::new();
    for round in 1..=rounds {
        let before = c.rank(Method::Hybrid, task)?;
        let mut reviews = Vec::new();
        let mut selected = None;
        // Freeze the initial top-k as the explicit review queue. Each round is
        // a fresh simulated observation window, not a replay of old receipts.
        for (ordinal, &i) in initial.iter().enumerate() {
            let r = review_candidate(&mut c, task, i, mode, round, ordinal,
                persist && round == 1 && ordinal == 0)?;
            let assessment = r.assessment;
            if assessment != Assessment::Unresolved && r.relation_before.is_some() {
                reviewed_keys.insert(serde_json::to_string(&(&from, &r.candidate)).map_err(|e| e.to_string())?);
            }
            reviews.push(r);
            match assessment {
                Assessment::Applicable => { selected = Some(i); break; }
                Assessment::Unresolved => break,
                Assessment::Inapplicable => (),
            }
        }
        let after = c.rank(Method::Hybrid, task)?;
        results.push(Round {
            round, before_top1_correct: expected.is_some() && before.first().copied() == expected,
            after_top1_correct: expected.is_some() && after.first().copied() == expected,
            verified_selection: selected.is_some(),
            selected_correct: selected.is_some() && selected == expected,
            reviews,
        });
    }
    let history_preserved = historical.iter().all(|(id,r)| c.memory.contextual_evidence.get(id) == Some(r));
    let tokens_preserved = states == c.memory.states;
    let unreviewed_relations_preserved = original_relations.iter().all(|(key,r)|
        reviewed_keys.contains(key) || c.memory.relations.get(key) == Some(r))
        && c.memory.relations.len() == original_relations.len();
    require(history_preserved && tokens_preserved && unreviewed_relations_preserved,
        "Review changed history, tokens or unrelated graph edges")?;
    c.memory.validate_state_metadata()?;
    let before = snapshot(&c.memory)?;
    // All runs are tested with the actual container. Selected runs also reload
    // in the middle of an outstanding external reservation.
    checkpoint(&mut c.memory)?;
    let save_reload_matches = snapshot(&c.memory)? == before;
    require(save_reload_matches, "Final review state changed after reload")?;
    Ok(Run {
        seed, task, mode, inertia, documents: c.docs.len(),
        baseline_top1_correct: expected.is_some() && initial_top == expected,
        baseline_hit5: expected.is_some_and(|i| initial.contains(&i)),
        initially_empty: initial.is_empty(), rounds: results,
        history_preserved, tokens_preserved, unreviewed_relations_preserved, save_reload_matches,
    })
}

pub(super) fn run_cli() -> Result<(), Box<dyn std::error::Error>> {
    let mut runs = Vec::new();
    for &seed in SEEDS {
        for &inertia in INERTIAS {
            for task in 12..16 {
                runs.push(run(seed, task, Mode::Corroborated, inertia, ROUNDS, seed == SEEDS[0] && task == 12)?);
            }
        }
    }
    for mode in [Mode::Unavailable, Mode::Replayed, Mode::Copied, Mode::Conflicting,
        Mode::ModelOnly, Mode::Outdated] {
        runs.push(run(SEEDS[0], 12, mode, 0.55, 1, true)?);
    }
    for task in [0, 4, 8, 16, 20] {
        runs.push(run(SEEDS[0], task, Mode::Corroborated, 0.55, 1, true)?);
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "schema": "tme.lab.relation-review.v1",
        "scope": "synthetic receipts, actual acquisition/evidence/relation APIs, explicit experimental host assessment",
        "runs": runs,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corroborated_correction_preserves_history_and_persists() {
        let r = run(17, 12, Mode::Corroborated, 0.55, 8, true).unwrap();
        assert!(!r.baseline_top1_correct && r.baseline_hit5);
        assert!(r.rounds.iter().all(|r| r.selected_correct));
        assert!(!r.rounds[0].reviews[0].current_scope_mixed);
        assert!(r.rounds.last().unwrap().after_top1_correct);
        assert!(r.history_preserved && r.tokens_preserved && r.unreviewed_relations_preserved && r.save_reload_matches);
    }
    #[test]
    fn missing_corroboration_leaves_weights_unchanged() {
        for mode in [Mode::Unavailable, Mode::Replayed, Mode::Copied, Mode::Conflicting,
            Mode::ModelOnly, Mode::Outdated] {
            let r = run(17, 12, mode, 0.55, 1, true).unwrap();
            let q = &r.rounds[0];
            assert!(!q.verified_selection);
            assert_eq!(q.reviews.len(), 1);
            let a = &q.reviews[0];
            assert_eq!(a.closure, AcquisitionClosure::Unresolved);
            assert_eq!(a.relation_before, a.relation_after);
            if mode == Mode::Replayed { assert!(a.repeated_reference_groups > 0); }
            if mode == Mode::Conflicting { assert!(a.current_scope_mixed); }
        }
    }
    #[test]
    fn genuine_current_support_is_not_weakened_by_history() {
        let r = run(17, 0, Mode::Corroborated, 0.55, 1, false).unwrap();
        assert!(r.baseline_top1_correct && r.rounds[0].selected_correct);
        let a = &r.rounds[0].reviews[0];
        assert!(!a.current_scope_mixed);
        assert!(a.relation_after.unwrap() >= a.relation_before.unwrap());
    }
    #[test]
    fn pending_reload_matches_continuous_review() {
        assert_eq!(run(17, 12, Mode::Corroborated, 0.9, 3, true).unwrap(),
            run(17, 12, Mode::Corroborated, 0.9, 3, false).unwrap());
    }
    #[test]
    fn no_candidate_means_no_invented_answer_or_relation() {
        let r = run(17, 20, Mode::Corroborated, 0.55, 1, false).unwrap();
        assert!(r.initially_empty && r.rounds[0].reviews.is_empty());
        assert!(!r.rounds[0].verified_selection);
        assert!(r.unreviewed_relations_preserved);
    }
}
