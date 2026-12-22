//! Phase 4: actual adaptive acquisition with synthetic host observations.
//! The fixture knows the expected answer; it is not an LLM or a truth detector.
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use transformer_memory_engine::{
    adaptive_acquisition::*,
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    experience::EvidenceSource,
    experience_context::{EpistemicPerspective, ExperienceInput, Participation, SourceKind, SessionEnd},
    external_acquisition::ExternalSourceKind as Kind,
    state_container,
    text_ingestion::{TextDocument, TextSegment},
    Memory, StateToken,
};

const DAY: i64 = 86_400_000;
const NOW: i64 = 5 * 365 * DAY;
const TARGET: &str = "recovered-procedure";
const ROOT: &str = "task";
const NEAR: &str = "unrelated-candidate";
const STATE_ID: &str = "c4000000-0000-4000-8000-000000000001";
const SERIAL: &str = "ACQUISITION_LAB";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scenario {
    DisconnectedMemory, ForgottenProcedure, Freshness, ContradictoryEvidence,
    SourcesUnavailable, BudgetExhausted, ExternalCue, ExpiredReceipt,
}

const SCENARIOS: &[Scenario] = &[
    Scenario::DisconnectedMemory, Scenario::ForgottenProcedure, Scenario::Freshness,
    Scenario::ContradictoryEvidence, Scenario::SourcesUnavailable, Scenario::BudgetExhausted,
    Scenario::ExternalCue, Scenario::ExpiredReceipt,
];
const PROFILES: &[SelectionProfile] = &[
    SelectionProfile::LowerEstimatedCost, SelectionProfile::LowerEstimatedLatency,
];

fn require(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.into()) }
}

fn snapshot(m: &Memory) -> Result<Value, String> {
    serde_json::to_value(m).map_err(|e| e.to_string())
}

fn content(m: &Memory) -> Result<Value, String> {
    let mut v = snapshot(m)?;
    v.as_object_mut().ok_or("Expected serialized memory object")?
        .remove("adaptive_acquisition_sessions");
    Ok(v)
}

fn checkpoint(m: &mut Memory, persist: bool) -> Result<(), String> {
    m.validate_state_metadata()?;
    if persist {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = dir.path().join(format!("{STATE_ID}.tme"));
        state_container::create(&path, STATE_ID, SERIAL, m).map_err(|e| e.to_string())?;
        let restored = state_container::load(&path, STATE_ID, SERIAL).map_err(|e| e.to_string())?;
        require(snapshot(m)? == snapshot(&restored)?, "Checkpoint changed state")?;
        *m = restored;
    }
    Ok(())
}

fn add(m: &mut Memory, id: &str, vector: Vec<f32>) -> Result<(), String> {
    m.insert(StateToken { id: id.into(), vector })
}

fn initial(scenario: Scenario) -> Result<Memory, String> {
    let mut m = Memory::new();
    add(&mut m, ROOT, vec![0., 1.])?;
    add(&mut m, NEAR, if scenario == Scenario::ExternalCue { vec![1., 0.] } else { vec![-1., 0.] })?;
    m.reinforce(ROOT, NEAR, 0.5)?;
    if scenario == Scenario::DisconnectedMemory {
        add(&mut m, TARGET, vec![1., 0.])?;
    }
    if scenario == Scenario::ExternalCue {
        add(&mut m, TARGET, vec![0., -1.])?;
        add(&mut m, "semantic-distractor", vec![0.9, 0.1])?;
    }
    if scenario == Scenario::ContradictoryEvidence {
        // Same named operation, opposite evaluated outcomes across five years.
        // Old evidence is present only after its availability time.
        for (id, when, occurred) in [("old", DAY, true), ("new", NOW, false)] {
            m.record_contextual_evidence(ContextualEvidenceRecord {
                schema_version: CONTEXTUAL_EVIDENCE_SCHEMA_VERSION,
                id: id.into(), from: ROOT.into(), to: NEAR.into(), occurred,
                observed_at_unix_ms: when, available_at_unix_ms: when,
                source: EvidenceSource::VerifiedToolResult,
                reference: format!("fixture:observation/{id}"),
                context: BTreeMap::from([("operation".into(), "recovery".into())]),
            })?;
        }
    }
    Ok(m)
}

fn request(id: &str, need: InformationNeed, profile: SelectionProfile) -> AdaptiveAcquisitionRequest {
    AdaptiveAcquisitionRequest {
        id: id.into(), question: "Find the applicable recovery information.".into(),
        need, anchor_id: Some(ROOT.into()), query_vector: vec![1., 0.],
        max_depth: 1, batch_size: 1, max_attempts: 16,
        max_age_ms: Some(100), max_estimated_cost_units: 100,
        max_estimated_latency_ms: 1000, profile,
    }
}

fn offer(route: AcquisitionRoute, cost: u64, latency: u64) -> SourceOffer {
    SourceOffer {
        route, available: true, fit: SourceFit::Direct,
        freshness: FreshnessCapability::CurrentCapable, basis: SourceBasis::Primary,
        estimated_cost_units: cost, estimated_latency_ms: latency,
    }
}

fn graph(cost: u64, latency: u64) -> SourceOffer {
    offer(AcquisitionRoute::InternalGraph, cost, latency)
}

fn global(cost: u64, latency: u64) -> SourceOffer {
    offer(AcquisitionRoute::InternalGlobal, cost, latency)
}

fn external(kind: Kind, id: &str, cost: u64, latency: u64) -> SourceOffer {
    offer(AcquisitionRoute::External { source_kind: kind, source_id: id.into() }, cost, latency)
}

fn setup(m: &Memory, scenario: Scenario, profile: SelectionProfile)
    -> Result<(AdaptiveAcquisitionRequest, Vec<SourceOffer>), String>
{
    use Scenario::*;
    let (need, offers) = match scenario {
        DisconnectedMemory => (InformationNeed::RetrievalFailure,
            vec![graph(1, 25), global(2, 5)]),
        ForgottenProcedure => (InformationNeed::InformationGap,
            vec![graph(1, 25), global(2, 5), external(Kind::Library, "library", 4, 50)]),
        Freshness => (InformationNeed::FreshnessRequirement, vec![
            graph(1, 5), global(2, 6), external(Kind::Api, "stale-api", 3, 10),
            external(Kind::Api, "fresh-api", 4, 20),
        ]),
        ContradictoryEvidence => {
            // An explicit host decision based on the real Phase 3 review signal,
            // not automatic free-text inference by TME.
            let p = m.reflect_contextual_as_of(ROOT, NEAR, "operation", NOW)?;
            require(p.review_required, "Expected mixed outcomes requiring review")?;
            let mut secondary = external(Kind::Runbook, "secondary", 1, 1);
            secondary.basis = SourceBasis::Secondary;
            (InformationNeed::ContradictoryEvidence, vec![
                secondary, external(Kind::Api, "ambiguous-primary", 3, 10),
                external(Kind::Host, "verified-primary", 4, 20),
            ])
        }
        SourcesUnavailable => {
            let mut offline = external(Kind::Api, "offline", 1, 1);
            offline.available = false;
            let mut archive = external(Kind::Library, "archive", 1, 2);
            archive.freshness = FreshnessCapability::Historical;
            (InformationNeed::FreshnessRequirement, vec![
                offline, archive, graph(1, 5), global(2, 6),
                external(Kind::Api, "denied", 2, 10),
                external(Kind::Web, "error", 3, 20),
                external(Kind::Host, "not-found", 4, 30),
            ])
        }
        BudgetExhausted => (InformationNeed::InformationGap, vec![
            external(Kind::Library, "not-found", 2, 10),
            external(Kind::Host, "verified-primary", 3, 50),
        ]),
        ExternalCue => (InformationNeed::RetrievalFailure, vec![
            graph(1, 10), external(Kind::Library, "hint", 2, 20), global(4, 50),
        ]),
        ExpiredReceipt => (InformationNeed::FreshnessRequirement, vec![
            external(Kind::Api, "fresh-api", 2, 10),
        ]),
    };
    let mut r = request("main", need, profile);
    if scenario == BudgetExhausted { r.max_estimated_cost_units = 3; }
    Ok((r, offers))
}

fn receipt(id: &str, number: usize) -> Result<ExternalResult, String> {
    let t = NOW + 1000 * number as i64;
    let (outcome, age, cue) = match id {
        "library" | "fresh-api" | "verified-primary" => (ExternalOutcome::Found, 10, None),
        "stale-api" => (ExternalOutcome::SourceOutdated, DAY, None),
        "ambiguous-primary" => (ExternalOutcome::Ambiguous, 10, None),
        "secondary" | "archive" => (ExternalOutcome::Found, DAY, None),
        "denied" => (ExternalOutcome::Unauthorized, 10, None),
        "error" => (ExternalOutcome::ToolError, 10, None),
        "not-found" => (ExternalOutcome::NotFound, 10, None),
        "hint" => (ExternalOutcome::Ambiguous, 10, Some(vec![0., -1.])),
        _ => return Err(format!("Unexpected source dispatch: {id}")),
    };
    Ok(ExternalResult {
        outcome, reference: format!("fixture:receipt/{id}/{number}"),
        observed_at_unix_ms: Some(t - age), received_at_unix_ms: t,
        new_query_vector: cue,
    })
}

fn closure(reason: AcquisitionClosure, at: i64) -> ClosureRecord {
    ClosureRecord { reason, assessed_at_unix_ms: at }
}

// Explicit admission of a verified fixture document is a separate host action.
// The acquisition receipt itself must not have created a token.
fn recall_after_admission(m: &mut Memory, reference: &str, profile: SelectionProfile,
    persist: bool) -> Result<(bool, bool), String>
{
    require(!m.states.contains_key(TARGET), "Receipt unexpectedly created knowledge")?;
    let at = NOW + DAY;
    m.begin_runtime_session("admission", "fixture-runtime", Some("fixture-model-a"), at - 2)?;
    m.confirm_runtime_session("admission", at)?;
    m.ingest_experience(ExperienceInput {
        id: "learned-from-document".into(), episode_id: "recovery".into(),
        token_id: TARGET.into(), session_id: "admission".into(),
        perspective: EpistemicPerspective::Read, participation: Participation::Recipient,
        source_kind: SourceKind::Document, source_reference: reference.into(),
        informant: None, event_at_unix_ms: None, observed_at_unix_ms: at - 1,
        available_at_unix_ms: at, recorded_at_unix_ms: at, confidence: None,
        cues: vec![], related_experience_ids: vec![], creative_process: None,
    }, &TextDocument {
        anchor_id: "verified-document".into(), title: "Verified fixture document".into(),
        anchor_vector: vec![0., 1.], source: reference.into(),
        segments: vec![TextSegment { id: TARGET.into(),
            text: "The fixture recovery procedure is version B.".into(), vector: vec![1., 0.] }],
    })?;
    m.end_runtime_session("admission", SessionEnd::Clean)?;
    checkpoint(m, persist)?;

    // A year later: a different model identifier, the same state and provenance.
    let later = at + 365 * DAY;
    m.begin_runtime_session("recall-model-change", "fixture-runtime", Some("fixture-model-b"), later)?;
    m.confirm_runtime_session("recall-model-change", later + 1)?;
    let offers = [global(1, 1)];
    m.adaptive_acquisition_start(request("recall", InformationNeed::RetrievalFailure, profile))?;
    let a = m.adaptive_acquisition_advance("recall", &offers)?.committed_attempt
        .ok_or("Missing recall attempt")?;
    let recalled = matches!(a.outcome, AttemptOutcome::InternalCandidates { candidate_ids }
        if candidate_ids == vec![String::from(TARGET)]);
    require(recalled, "Explicitly admitted record was not retrieved")?;
    m.adaptive_acquisition_close("recall", closure(AcquisitionClosure::ContextSufficient, later + 1))?;

    m.adaptive_acquisition_start(request("personal", InformationNeed::PersonalExperience, profile))?;
    let a = m.adaptive_acquisition_advance("personal", &offers)?.committed_attempt
        .ok_or("Missing personal attempt")?;
    require(matches!(a.outcome, AttemptOutcome::InternalCandidates { candidate_ids }
        if candidate_ids == vec![String::from(TARGET)]), "Expected same read record")?;
    let read_not_personal = m.adaptive_acquisition_close("personal",
        closure(AcquisitionClosure::ContextSufficient, later + 1)).is_err()
        && m.experiences_for_token(TARGET).iter().all(|e| !e.input.is_autobiographical());
    require(read_not_personal, "Read knowledge was treated as lived experience")?;
    m.adaptive_acquisition_close("personal", closure(AcquisitionClosure::Unresolved, later + 1))?;
    m.end_runtime_session("recall-model-change", SessionEnd::Clean)?;
    checkpoint(m, persist)?;
    Ok((recalled, read_not_personal))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Run {
    scenario: Scenario,
    profile: SelectionProfile,
    verified_fixture_answer: bool,
    closure: ClosureRecord,
    stop_status: SelectionStatus,
    attempts: Vec<AcquisitionAttempt>,
    cost_units: u64,
    estimated_latency_ms: u64,
    rejected_stale_found: usize,
    rejected_expired_closure: bool,
    rejected_unresolved_sufficient: Option<bool>,
    wrong_candidate_permissive_closures: usize,
    plan_read_only: bool,
    no_automatic_admission: bool,
    pending_dispatch_blocked: bool,
    recalled_after_explicit_admission: bool,
    read_not_personal_experience: bool,
    final_exclusions: Vec<ExcludedSource>,
    final_state_sha256: String,
}

fn run(scenario: Scenario, profile: SelectionProfile, persist: bool) -> Result<Run, String> {
    let mut m = initial(scenario)?;
    if scenario == Scenario::ExternalCue {
        let p = m.retrieval_priority_preview(&[1., 0.], 1)?;
        require(p.candidates[0].token_id != TARGET, "Initial cue already ranks target first")?;
    }
    let baseline = content(&m)?;
    let (r, offers) = setup(&m, scenario, profile)?;
    m.adaptive_acquisition_start(r)?;
    checkpoint(&mut m, persist)?;
    let mut answer = false;
    let mut at = NOW;
    let mut answer_reference = None;
    let mut rejected_stale = 0;
    let mut rejected_expired = false;
    let mut permissive = 0;
    let mut pending_blocked = true;
    let mut plan_read_only = true;

    let stop = loop {
        let before = snapshot(&m)?;
        let plan = m.adaptive_acquisition_plan("main", &offers)?;
        let reversed = offers.iter().cloned().rev().collect::<Vec<_>>();
        require(plan == m.adaptive_acquisition_plan("main", &reversed)?,
            "Offer ordering changed source selection")?;
        plan_read_only &= before == snapshot(&m)?;
        if answer || plan.status != SelectionStatus::Ready { break plan; }
        let a = m.adaptive_acquisition_advance("main", &offers)?.committed_attempt
            .ok_or("Ready plan missing committed attempt")?;
        require(a.number <= 16, "Unexpected attempt count")?;
        at = NOW + 1000 * a.number as i64;
        match &a.outcome {
            AttemptOutcome::InternalCandidates { candidate_ids } => {
                // In the synthetic task only this exact ID is the correct answer.
                answer = matches!(scenario, Scenario::DisconnectedMemory | Scenario::ExternalCue)
                    && candidate_ids.iter().any(|id| id == TARGET);
                if !answer {
                    // Negative control: does the engine itself detect semantic irrelevance?
                    // Probe on a clone; do not close the real search prematurely.
                    let mut probe = m.clone();
                    if probe.adaptive_acquisition_close("main",
                        closure(AcquisitionClosure::ContextSufficient, at)).is_ok() { permissive += 1; }
                }
            }
            AttemptOutcome::NoInternalCandidatesInScope => (),
            AttemptOutcome::AwaitingExternalResult => {
                // Persist the reservation before the simulated host returns anything.
                checkpoint(&mut m, persist)?;
                let pending = snapshot(&m)?;
                pending_blocked &= m.adaptive_acquisition_plan("main", &offers)?.status
                    == SelectionStatus::AwaitingExternalResult;
                pending_blocked &= m.adaptive_acquisition_advance("main", &offers)?.committed_attempt.is_none();
                pending_blocked &= m.adaptive_acquisition_close("main",
                    closure(AcquisitionClosure::Unresolved, at)).is_err();
                require(pending == snapshot(&m)?, "Pending reservation mutated or repeated")?;
                let AcquisitionRoute::External { source_id, .. } = &a.offer.route else {
                    return Err("External reservation without an external route".into());
                };
                let result = receipt(source_id, a.number)?;
                if source_id == "stale-api" {
                    let before = snapshot(&m)?;
                    let mut invalid = result.clone();
                    invalid.outcome = ExternalOutcome::Found;
                    require(m.adaptive_acquisition_record_result("main", a.number, invalid).is_err(),
                        "Stale result accepted as fresh")?;
                    require(before == snapshot(&m)?, "Rejected result mutated state")?;
                    rejected_stale += 1;
                }
                m.adaptive_acquisition_record_result("main", a.number, result.clone())?;
                if scenario == Scenario::ContradictoryEvidence && source_id == "ambiguous-primary" {
                    let before = snapshot(&m)?;
                    require(m.adaptive_acquisition_close("main",
                        closure(AcquisitionClosure::ContextSufficient, at)).is_err(),
                        "Ambiguous primary result accepted as sufficient")?;
                    require(before == snapshot(&m)?, "Rejected closure mutated state")?;
                }
                // This oracle verifies only fixtures, not arbitrary source content.
                answer = result.outcome == ExternalOutcome::Found
                    && a.effective_fit == SourceFit::Direct
                    && matches!((scenario, source_id.as_str()),
                        (Scenario::ForgottenProcedure, "library") |
                        (Scenario::Freshness, "fresh-api") |
                        (Scenario::ContradictoryEvidence, "verified-primary"));
                if answer { answer_reference = Some(result.reference.clone()); }
                if scenario == Scenario::ExpiredReceipt {
                    at += 101;
                    rejected_expired = m.adaptive_acquisition_close("main",
                        closure(AcquisitionClosure::ContextSufficient, at)).is_err();
                    require(rejected_expired, "Expired result still sufficient")?;
                }
            }
            AttemptOutcome::ExternalResult { .. } => return Err("Advance returned unsolicited external result".into()),
        }
        checkpoint(&mut m, persist)?;
    };
    let rejected_unresolved_sufficient = if !answer {
        let before = snapshot(&m)?;
        let rejected = m.adaptive_acquisition_close("main",
            closure(AcquisitionClosure::ContextSufficient, at)).is_err();
        require(rejected && before == snapshot(&m)?, "Unresolved task could close as sufficient")?;
        Some(rejected)
    } else { None };
    let close = closure(if answer { AcquisitionClosure::ContextSufficient }
        else { AcquisitionClosure::Unresolved }, at);
    m.adaptive_acquisition_close("main", close.clone())?;
    let no_admission = baseline == content(&m)?;
    require(plan_read_only && no_admission && pending_blocked,
        "Acquisition changed memory content, planning state, or pending reservation")?;
    let attempts = m.adaptive_acquisition_get("main").ok_or("Missing session")?.attempts.clone();
    let (recalled, read_not_personal) = if scenario == Scenario::ForgottenProcedure {
        recall_after_admission(&mut m, answer_reference.as_deref().ok_or("No verified document receipt")?,
            profile, persist)?
    } else { (false, false) };
    checkpoint(&mut m, persist)?;
    let final_state_sha256 = format!("{:x}", Sha256::digest(serde_json::to_vec(&m).map_err(|e| e.to_string())?));
    Ok(Run {
        scenario, profile, verified_fixture_answer: answer,
        closure: close, stop_status: stop.status,
        cost_units: attempts.iter().map(|a| a.offer.estimated_cost_units).sum(),
        estimated_latency_ms: attempts.iter().map(|a| a.offer.estimated_latency_ms).sum(),
        attempts, rejected_stale_found: rejected_stale, rejected_expired_closure: rejected_expired,
        rejected_unresolved_sufficient, wrong_candidate_permissive_closures: permissive, plan_read_only, no_automatic_admission: no_admission,
        pending_dispatch_blocked: pending_blocked, recalled_after_explicit_admission: recalled,
        read_not_personal_experience: read_not_personal, final_exclusions: stop.excluded,
        final_state_sha256,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut runs = Vec::new();
    for &s in SCENARIOS {
        for &p in PROFILES {
            let a = run(s, p, false)?;
            let b = run(s, p, true)?;
            require(a == b, "Save/reload acquisition replay diverged")?;
            runs.push(b);
        }
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "schema": "tme.acquisition.longitudinal.v1",
        "scope": "synthetic host and exact-answer oracle; actual TME acquisition and persistence",
        "resume_matches_continuous": true, "runs": runs,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const COST: SelectionProfile = SelectionProfile::LowerEstimatedCost;
    const LATENCY: SelectionProfile = SelectionProfile::LowerEstimatedLatency;

    #[test]
    fn bounded_graph_fallback_recovers_disconnected_memory_and_profiles_differ() {
        let a = run(Scenario::DisconnectedMemory, COST, false).unwrap();
        let b = run(Scenario::DisconnectedMemory, LATENCY, false).unwrap();
        assert!(a.verified_fixture_answer && b.verified_fixture_answer);
        assert!(matches!(a.attempts[1].outcome, AttemptOutcome::NoInternalCandidatesInScope));
        assert_eq!(a.attempts[2].offer.route, AcquisitionRoute::InternalGlobal);
        assert_eq!(b.attempts.len(), 1);
        assert!(a.wrong_candidate_permissive_closures > 0);
        assert!(a.cost_units > b.cost_units);
    }

    #[test]
    fn missing_knowledge_requires_external_receipt_and_separate_admission() {
        let r = run(Scenario::ForgottenProcedure, COST, true).unwrap();
        assert!(r.verified_fixture_answer && r.no_automatic_admission);
        assert!(r.recalled_after_explicit_admission && r.read_not_personal_experience);
        assert_eq!(r.closure.reason, AcquisitionClosure::ContextSufficient);
    }

    #[test]
    fn fresh_source_precedes_old_memory_and_stale_found_is_rejected() {
        let r = run(Scenario::Freshness, COST, true).unwrap();
        assert!(r.verified_fixture_answer);
        assert_eq!(r.rejected_stale_found, 1);
        assert_eq!(r.attempts.len(), 2);
        assert!(r.attempts.iter().all(|a| matches!(a.offer.route, AcquisitionRoute::External { .. })));
    }

    #[test]
    fn actual_review_signal_routes_to_primary_and_ambiguous_is_not_enough() {
        let r = run(Scenario::ContradictoryEvidence, COST, false).unwrap();
        assert!(r.verified_fixture_answer);
        assert_eq!(r.attempts.len(), 2);
        assert!(r.attempts.iter().all(|a| a.offer.basis == SourceBasis::Primary));
        assert!(matches!(&r.attempts[0].outcome, AttemptOutcome::ExternalResult { result }
            if result.outcome == ExternalOutcome::Ambiguous));
    }

    #[test]
    fn unavailable_denied_missing_and_error_do_not_create_answer_or_loop() {
        let r = run(Scenario::SourcesUnavailable, COST, true).unwrap();
        assert!(!r.verified_fixture_answer);
        assert_eq!(r.stop_status, SelectionStatus::NoEligibleSource);
        assert_eq!(r.closure.reason, AcquisitionClosure::Unresolved);
        assert!(r.final_exclusions.iter().any(|e| e.reason == ExclusionReason::Unavailable));
        for expected in [ExternalOutcome::Unauthorized, ExternalOutcome::ToolError, ExternalOutcome::NotFound] {
            assert!(r.attempts.iter().any(|a| matches!(&a.outcome,
                AttemptOutcome::ExternalResult { result } if result.outcome == expected)));
        }
        assert_eq!(r.wrong_candidate_permissive_closures, 0);
        assert_eq!(r.rejected_unresolved_sufficient, Some(true));
    }

    #[test]
    fn finite_budget_blocks_further_dispatch() {
        let r = run(Scenario::BudgetExhausted, COST, true).unwrap();
        assert_eq!(r.attempts.len(), 1);
        assert_eq!(r.cost_units, 2);
        assert_eq!(r.stop_status, SelectionStatus::BudgetExhausted);
        assert_eq!(r.closure.reason, AcquisitionClosure::Unresolved);
    }

    #[test]
    fn ambiguous_external_cue_reopens_search_and_recovers_target() {
        let r = run(Scenario::ExternalCue, COST, false).unwrap();
        assert!(r.verified_fixture_answer);
        assert_eq!(r.attempts.len(), 6);
        assert!(matches!(&r.attempts[2].outcome, AttemptOutcome::ExternalResult { result }
            if result.outcome == ExternalOutcome::Ambiguous && result.new_query_vector.is_some()));
        assert!(matches!(&r.attempts[5].outcome, AttemptOutcome::InternalCandidates { candidate_ids }
            if candidate_ids == &vec![String::from(TARGET)]));
    }

    #[test]
    fn expired_receipt_cannot_close_as_sufficient() {
        let r = run(Scenario::ExpiredReceipt, COST, true).unwrap();
        assert!(r.rejected_expired_closure);
        assert_eq!(r.closure.reason, AcquisitionClosure::Unresolved);
    }

    #[test]
    fn every_scenario_replays_identically_across_checkpoints() {
        for &s in SCENARIOS {
            for &p in PROFILES {
                let a = run(s, p, false).unwrap();
                let b = run(s, p, true).unwrap();
                assert_eq!(a, b);
                assert!(b.pending_dispatch_blocked && b.plan_read_only && b.no_automatic_admission);
            }
        }
    }
}
