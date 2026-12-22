//! Phase 8: one persistent memory across the clockwork, experience,
//! significance, evidence, acquisition, graph and skill APIs.
use super::*;
use sha2::{Digest, Sha256};
use transformer_memory_engine::{
    adaptive_dynamics::{AdaptiveEvent, AdaptivePolicy},
    anchor_lifecycle::{AnchorAssessment, AnchorEvidence, AnchorPolicy, AnchorRegistration,
        AnchorReview, AnchorStrategy, AnchorSubject},
    experience_context::{EpistemicPerspective as P, ExperienceInput, ExperienceQuery,
        Participation, SessionEnd, SourceKind},
    learning_b_events::{ExecutionEvent, ExecutionOutcome},
    maintenance::MaintenanceFindingKind,
    memory_event_pipeline::RecallPolicy,
    retention::{RetentionEvent, RecallOutcome},
    retention_dynamics::RetentionPolicy,
    skill_lifecycle::*,
    sleep_cycle::{SleepTarget, SleepCycleStatus},
    text_ingestion::{TextDocument, TextSegment},
    token_architecture::{TokenInertia, TokenKind},
};

const YEAR: i64 = 365 * DAY;
const TASK: usize = 12;
const INCIDENT: &str = "historic-incident";
const SKILL: &str = "integrated-recovery";
const CHECK: &str = "integrated-precheck";
const VERIFY: &str = "integrated-verify";
const REVIEW_ROUNDS: usize = 16;
const RUNTIME: &str = "fixture-pdp-runtime";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scenario { VerifierAvailable, VerifierDenied }

fn scope(revision: u32) -> SkillScope {
    SkillScope {
        environment: "synthetic-interface-lab".into(),
        interface: "maintenance".into(),
        interface_version: (if revision == 1 { "1" } else { "4" }).into(),
        conditions: "recovery verified within the sandbox".into(),
    }
}
fn action(revision: u32) -> &'static str {
    if revision == 1 { "integrated-method-a" } else { "integrated-method-b" }
}
fn step(id: &str, token_id: &str, role: SkillRole, dependencies: &[&str]) -> SkillStep {
    SkillStep {
        step_id: id.into(), token_id: token_id.into(), intent: format!("Fixture step: {id}"),
        role, capability_ref: Some(format!("fixture:{id}")), required: true,
        depends_on: dependencies.iter().map(|s| (*s).into()).collect(),
        input_roles: vec![], output_roles: vec![], guards: vec![],
    }
}
fn register(m: &mut Memory, rev: u32, at: i64, origin: &str) -> Result<(), String> {
    let ids = if rev == 1 { vec![CHECK, action(rev), VERIFY] } else { vec![action(rev)] };
    let definition = SkillRevision {
        skill_id: SKILL.into(), revision: rev,
        title: format!("Recovery composition {rev}"), origin_ref: origin.into(),
        scope: scope(rev), recorded_at_unix_ms: at,
        steps: vec![step("check", CHECK, SkillRole::Precondition, &[]),
            step("recover", action(rev), SkillRole::Action, &["check"]),
            step("verify", VERIFY, SkillRole::Verification, &["recover"])],
        criteria: SkillValidationCriteria {
            min_independent_successes: 2, min_distinct_cases: 2,
            required_cases: vec!["normal".into(), "alternate".into()],
        },
    };
    m.register_skill_revision_with_tokens(definition, ids.iter().enumerate()
        .map(|(i,id)| StateToken { id: (*id).into(), vector: near(TASK,0.2+i as f32/10.,i) }).collect())
}
fn trial(id: &str, rev: u32, case: &str, at: i64, guided: bool, fail: bool,
    experience_ids: &[&str], acquisition_ids: &[&str], recovery_of: &[&str]) -> SkillTrial
{
    let steps = [("check", CHECK), ("recover", action(rev)), ("verify", VERIFY)]
        .iter().enumerate().map(|(i,(step,token))| SkillStepObservation {
            step_id: (*step).into(),
            event: ExecutionEvent {
                id: format!("{id}:event:{i}"), task_id: id.into(), state_id: (*token).into(),
                outcome: if fail && i == 2 { ExecutionOutcome::Failure } else { ExecutionOutcome::Success },
                source: EvidenceSource::VerifiedToolResult,
                reference: format!("fixture:{id}:receipt:{i}"),
            },
            actor: StepActor::Entity, assisted: guided, observed_at_unix_ms: at+1+i as i64,
        }).collect();
    SkillTrial {
        id: id.into(), skill_id: SKILL.into(), revision: rev, scope: scope(rev), case_id: case.into(),
        purpose: TrialPurpose::CompositionTest,
        mode: if guided { PracticeMode::Guided } else { PracticeMode::Independent },
        consulted_instruction: guided, intervention: false,
        started_at_unix_ms: at, available_at_unix_ms: at+8, recorded_at_unix_ms: at+9, steps,
        result: SkillResult {
            outcome: if fail { ExecutionOutcome::Failure } else { ExecutionOutcome::Success },
            source: EvidenceSource::VerifiedToolResult, reference: format!("fixture:{id}:result"),
            expected: "Recovery verified".into(),
            observed: if fail { "Recovery verification failed".into() } else { "Recovery verified".into() },
        },
        experience_ids: experience_ids.iter().map(|s| (*s).into()).collect(),
        acquisition_session_ids: acquisition_ids.iter().map(|s| (*s).into()).collect(),
        recovery_of: recovery_of.iter().map(|s| (*s).into()).collect(),
        diagnostic_reference: (!recovery_of.is_empty()).then(|| format!("fixture:{id}:diagnostic")),
    }
}
fn approval(id: &str, rev: u32, at: i64, evidence: &[&str]) -> SkillReview {
    SkillReview {
        id: id.into(), skill_id: SKILL.into(), revision: rev, scope: scope(rev),
        case_ids: vec!["normal".into(), "alternate".into()],
        decision: SkillReviewDecision::Approve,
        evidence_trial_ids: evidence.iter().map(|s| (*s).into()).collect(),
        reference: format!("fixture:approval/{id}"), reason: "Explicit scoped fixture review".into(),
        reviewed_at_unix_ms: at,
    }
}
fn skill(m: &Memory, rev: u32, case: &str, at: i64) -> Result<SkillAssessment, String> {
    let a = m.skill_assess(SKILL, rev, &scope(rev), case, at)?;
    require(a.gateway_authorization_required && !a.execution_enabled,
        "Skill state granted tool permission")?;
    Ok(a)
}
fn experience(m: &mut Memory, id: &str, session: &str, at: i64, text: &str,
    read: bool, source: &str, related: &[&str]) -> Result<(), String>
{
    m.ingest_experience(ExperienceInput {
        id: id.into(), token_id: id.into(), episode_id: "maintenance-timeline".into(), session_id: session.into(),
        perspective: if read { P::Read } else { P::Experienced },
        participation: if read { Participation::Recipient } else { Participation::Actor },
        source_kind: if read { SourceKind::Document } else { SourceKind::RuntimeAction },
        source_reference: source.into(), informant: None,
        event_at_unix_ms: if read { None } else { Some(at-2) },
        observed_at_unix_ms: at-1, available_at_unix_ms: at, recorded_at_unix_ms: at,
        confidence: None, cues: vec![],
        related_experience_ids: related.iter().map(|s| (*s).into()).collect(), creative_process: None,
    }, &TextDocument {
        anchor_id: format!("experience-root-{id}"), title: "Synthetic maintenance record".into(),
        source: source.into(), anchor_vector: query(TASK),
        segments: vec![TextSegment { id: id.into(), text: text.into(), vector: query(TASK) }],
    })
}
fn original(m: &Memory, at: i64) -> Result<Value, String> {
    let r = m.experience_query(&ExperienceQuery {
        token_id: Some(INCIDENT.into()), episode_id: None, perspective: Some(P::Experienced),
        channel: None, feature: None, cutoff_unix_ms: at, limit: 10,
    })?;
    require(r.total == 1, "Historic record missing or duplicated")?;
    let item = &r.results[0];
    Ok(serde_json::json!({"entry":item.experience,"text":item.text,"runtime":item.runtime_id,"model":item.model_id}))
}
fn anchor_policy() -> AnchorPolicy {
    AnchorPolicy {
        strategy: AnchorStrategy::Continuous { initial_strength: 0.90 },
        release_threshold: 0.30, restore_threshold: 0.75, minimum_reviews: 2,
    }
}
fn register_anchor(m: &mut Memory, subject: AnchorSubject, at: i64, reason: &str) -> Result<(), String> {
    m.register_significance_anchor(AnchorRegistration {
        subject, policy: anchor_policy(), evidence: AnchorEvidence::Experience { id: INCIDENT.into() },
        created_at_unix_ms: at, reason: reason.into(),
    })
}
fn adapt_policy() -> AdaptivePolicy { AdaptivePolicy { use_gain: 0.4, review_decay: 0.2 } }
fn recall(m: &mut Memory, token: &str, id: &str, at: i64, good: bool) -> Result<(), String> {
    m.apply_recall(RetentionEvent {
        id: format!("integrated-recall-{id}"), token_id: token.into(),
        attempted_at_unix_ms: at, outcome: if good { RecallOutcome::Success } else { RecallOutcome::Failure },
        reference: format!("fixture:recall/{id}"),
    }, RecallPolicy {
        retention: RetentionPolicy { minimum_gap_ms: DAY, adjustment_rate: 0.35 },
        activation: adapt_policy(),
    })?;
    Ok(())
}
fn begin(m: &mut Memory, session: &str, model: &str, at: i64, through: i64) -> Result<(), String> {
    m.begin_runtime_session(session, RUNTIME, Some(model), at)?;
    m.confirm_runtime_session(session, through)
}
fn maybe_reload(m: &mut Memory, persist: bool) -> Result<(), String> {
    m.validate_state_metadata()?;
    m.validate_retention_history()?;
    if persist { checkpoint(m)?; }
    Ok(())
}

fn sleep_slice(m: &mut Memory, target: Option<SleepTarget>, budget: usize, persist: bool)
    -> Result<SleepCycleStatus, String>
{
    if let Some(t) = target.clone() { m.prioritize_sleep_target(t)?; }
    let before = snapshot(m)?;
    let previous = m.sleep_cycle_status();
    m.lifecycle_request_maintenance();
    m.lifecycle_enter_standby(0)?;
    m.lifecycle_begin_sleep(true)?;
    let mut inspected = false;
    for _ in 0..3 {
        let r = m.sleep_cycle_step(budget)?;
        if target.as_ref().is_some_and(|t| r.inspected.contains(t)) { inspected = true; }
        if target.is_none() || inspected { break; }
    }
    require(target.is_none() || inspected, "Priority not serviced across bounded sleep batches")?;
    m.pause_sleep_cycle()?;
    let paused = m.sleep_cycle_status();
    require(paused.batches > previous.batches, "Sleep scheduler did not progress")?;
    maybe_reload(m, persist)?;
    require(m.sleep_cycle_status() == paused, "Sleep checkpoint did not preserve cursor")?;
    m.lifecycle_wake();
    let after = snapshot(m)?;
    for field in ["states", "relations", "text_memories", "experience_context",
        "significance_anchors", "contextual_evidence", "skill_ledger", "retention_estimates"] {
        require(before[field] == after[field], "Sleep silently altered semantic or recall state")?;
    }
    Ok(m.sleep_cycle_status())
}

fn lookup(m: &mut Memory, id: &str, at: i64, candidate: &str, persist: bool) -> Result<String, String> {
    let reference = format!("fixture:instruction/{candidate}/{id}");
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest {
        id: id.into(), question: format!("Fetch approved-scope instruction for {candidate}."),
        need: InformationNeed::InformationGap, anchor_id: Some(root(TASK)), query_vector: query(TASK),
        max_depth: 1, batch_size: 1, max_attempts: 1, max_age_ms: None,
        max_estimated_cost_units: 2, max_estimated_latency_ms: 10,
        profile: SelectionProfile::LowerEstimatedCost,
    })?;
    let o = SourceOffer {
        route: AcquisitionRoute::External { source_kind: ExternalSourceKind::Runbook,
            source_id: "fixture:current-instruction".into() }, available: true, fit: SourceFit::Direct,
        freshness: FreshnessCapability::CurrentCapable, basis: SourceBasis::Primary,
        estimated_cost_units: 1, estimated_latency_ms: 10,
    };
    let a = m.adaptive_acquisition_advance(id, &[o.clone()])?.committed_attempt
        .ok_or("Missing runbook reservation")?;
    require(matches!(a.outcome, AttemptOutcome::AwaitingExternalResult), "Lookup did not reserve")?;
    maybe_reload(m, persist)?;
    require(m.adaptive_acquisition_advance(id, &[o])?.committed_attempt.is_none(),
        "Pending lookup re-dispatched")?;
    let states = m.states.clone();
    m.adaptive_acquisition_record_result(id, a.number, ExternalResult {
        outcome: ExternalOutcome::Found, reference: reference.clone(),
        observed_at_unix_ms: Some(at), received_at_unix_ms: at+1, new_query_vector: None,
    })?;
    m.adaptive_acquisition_close(id, ClosureRecord {
        reason: AcquisitionClosure::ContextSufficient, assessed_at_unix_ms: at+1,
    })?;
    require(states == m.states, "Lookup implicitly admitted a token")?;
    Ok(reference)
}
fn require_skill_finding(m: &mut Memory, rev: u32, persist: bool) -> Result<(), String> {
    let target = SleepTarget::SkillRevision { skill_id: SKILL.into(), revision: rev };
    let (finding, fp) = m.preview_sleep_target(&target)?.ok_or("Expected reflection finding")?;
    require(finding.kind == MaintenanceFindingKind::SkillReviewRequired, "Wrong skill finding")?;
    sleep_slice(m, Some(target.clone()), 8, persist)?;
    require(m.sleep_cycle_findings().iter().any(|f| f.target == target && f.fingerprint == fp),
        "Sleep did not persist reflection finding")?;
    m.note_sleep_finding_reviewed(&target, &fp)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct TimePoint {
    year: u32, documents: usize, tokens: usize, incident_activation: f32, incident_retention: f32,
    verify_activation: f32, confirmed_runtime_ms: i64, sleep_cursor: usize, sleep_cycles: u64,
    old_skill_status: SkillCaseStatus,
}
fn point(c: &Corpus, at: i64) -> Result<TimePoint, String> {
    let sleep = c.memory.sleep_cycle_status();
    Ok(TimePoint {
        year: c.year, documents: c.docs.len(), tokens: c.memory.states.len(),
        incident_activation: c.memory.dynamics(INCIDENT).ok_or("Missing incident dynamics")?.activation,
        incident_retention: c.memory.retention_estimate(INCIDENT).ok_or("Missing incident retention")?,
        verify_activation: c.memory.dynamics(VERIFY).ok_or("Missing verification dynamics")?.activation,
        confirmed_runtime_ms: c.memory.confirmed_runtime_ms(at),
        sleep_cursor: sleep.cursor, sleep_cycles: sleep.completed_cycles,
        old_skill_status: skill(&c.memory, 1, "normal", at)?.status,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct ReviewPoint {
    round: usize, selected_correct: bool, verified_selection: bool, top1_correct_without_verifier: bool,
    relation_weight: f32, relation_anchor_strength: f32, relation_anchor_active: bool,
    attempts: usize,
}

#[derive(Debug, PartialEq, Serialize)]
struct Run {
    seed: u64, inertia: f32, scenario: Scenario, timeline: Vec<TimePoint>, reviews: Vec<ReviewPoint>,
    old_history_preserved: bool, old_skill_out_of_scope: bool, history_anchor_active: bool,
    old_procedure_weight_preserved: bool, new_skill_status: Option<SkillCaseStatus>,
    independent_evidence_before_approval: bool, guidance_not_competence: bool,
    failure_local: bool, recovery_review_required: bool, failure_history_preserved: bool,
    no_training_without_verification: bool, read_not_experienced: bool, recovery_experienced: bool,
    historical_cutoff_count: usize, experience_count: usize, runtime_models: Vec<String>,
    confirmed_runtime_ms: i64, offline_ms: i64, sleep_completed_cycles: u64,
    sleep_batches: u64, final_bytes: usize, final_sha256: String,
}

fn run(seed: u64, inertia: f32, scenario: Scenario, persist: bool) -> Result<Run, String> {
    let mut c = Corpus::new(seed)?;
    c.advance(0,64)?;
    let old_doc = c.docs[c.expected[TASK].ok_or("No original method")?].id.clone();
    let from = root(TASK);
    begin(&mut c.memory, "origin", "model-a", 0, 3*DAY)?;
    register(&mut c.memory, 1, 0, "fixture:original-instruction")?;
    experience(&mut c.memory, INCIDENT, "origin", DAY+4,
        "I applied method A on interface 1; the fixture reported successful recovery.",
        false, "fixture:initial-normal:result", &[])?;
    c.memory.connect_experience(&from, INCIDENT, 0.90)?;
    c.memory.set_token_dynamics(INCIDENT, 0.65, 0.8)?;
    c.memory.set_retention_estimate(INCIDENT, 0.65)?;
    c.memory.set_token_dynamics(VERIFY, 0.7, 0.45)?;
    c.memory.set_retention_estimate(VERIFY, 0.65)?;
    for id in [INCIDENT, VERIFY] {
        c.memory.set_token_inertia(id, TokenInertia { activation: inertia, stability: inertia, retention: inertia })?;
    }
    require(c.memory.token_kind(INCIDENT) == Some(TokenKind::Memory)
        && c.memory.token_kind(VERIFY) == Some(TokenKind::Skill), "Wrong token kinds")?;
    c.memory.set_memory_l3_inertia_bonus(0.5)?;
    let historic_subject = AnchorSubject::Token { token_id: INCIDENT.into() };
    register_anchor(&mut c.memory, historic_subject.clone(), DAY+5, "Rare verified historical incident")?;
    c.memory.record_contextual_evidence(record("initial-method-a", &from, &old_doc, 1, DAY+8,
        true, "fixture:initial-normal:result".into(), EvidenceSource::VerifiedToolResult))?;
    c.memory.record_skill_trial(trial("initial-normal",1,"normal",DAY,false,false,&[INCIDENT],&[],&[]))?;
    c.memory.record_skill_trial(trial("initial-alternate",1,"alternate",2*DAY,false,false,&[],&[],&[]))?;
    c.memory.review_skill(approval("initial-approval",1,2*DAY+20,&["initial-normal","initial-alternate"]))?;
    recall(&mut c.memory, INCIDENT,"origin",2*DAY+30,true)?;
    recall(&mut c.memory, VERIFY,"origin-verify",2*DAY+30,true)?;
    let historic = original(&c.memory, 3*DAY)?;
    let initial_assessment = skill(&c.memory,1,"normal",3*DAY)?;
    let original_evidence = c.memory.contextual_evidence["initial-method-a"].clone();
    let old_weight = relation_weight(&c.memory,&from,&old_doc);
    c.memory.enable_sleep_cycle()?;
    sleep_slice(&mut c.memory, Some(SleepTarget::Anchor { subject: historic_subject.clone() }), 4,persist)?;
    c.memory.end_runtime_session("origin",SessionEnd::Interrupted)?;
    maybe_reload(&mut c.memory,persist)?;
    let mut timeline = vec![point(&c,3*DAY)?];

    // Two short, expressly confirmed runtime windows between long offline gaps.
    // The catalog grows and interface versions advance. No old skill is used
    // under these unvalidated intermediate versions.
    for (year, noise, session, model) in [(5,128,"year-five","model-b"), (10,256,"year-ten","model-c")] {
        let at = year as i64*YEAR;
        let sleep_before_growth = c.memory.sleep_cycle_status();
        c.advance(year,noise)?;
        require(c.memory.sleep_cycle_status() == sleep_before_growth, "Catalog growth reset an unfinished sleep scope")?;
        begin(&mut c.memory,session,model,at,at+DAY)?;
        for _ in 0..4 {
            c.memory.apply_adaptive_event(INCIDENT,AdaptiveEvent::ConsolidationReview,adapt_policy())?;
            c.memory.apply_adaptive_event(VERIFY,AdaptiveEvent::ConsolidationReview,adapt_policy())?;
        }
        sleep_slice(&mut c.memory,None,16,persist)?;
        c.memory.end_runtime_session(session,SessionEnd::Clean)?;
        maybe_reload(&mut c.memory,persist)?;
        timeline.push(point(&c,at+DAY)?);
    }
    // A read-only observation across the final offline interval must not
    // fabricate additional runtime or automatically apply decay.
    let before_idle = snapshot(&c.memory)?;
    let _ = point(&c,NOW-1)?;
    require(before_idle == snapshot(&c.memory)?, "Offline time or query unexpectedly mutated state")?;

    let sleep_before_growth = c.memory.sleep_cycle_status();
    c.advance(20,512)?;
    require(c.memory.sleep_cycle_status() == sleep_before_growth, "Return reset an unfinished sleep scope")?;
    begin(&mut c.memory,"return","model-d",NOW,NOW+27*DAY)?;
    let out_of_scope = c.memory.skill_assess(SKILL,1,&scope(2),"normal",NOW)?.status == SkillCaseStatus::OutOfScope;
    require(out_of_scope,"Old skill silently applied to interface 4")?;
    // The fixture creates the correct current catalog candidate followed by
    // a misleading one. That latter record represents an overgeneralization
    // of method A. This label is for scenario setup and outcome scoring only.
    let expected = c.expected[TASK].ok_or("No current applicable candidate")?;
    let false_candidate = expected+1;
    let wrong = c.docs.get(false_candidate).ok_or("Missing misleading fixture")?.id.clone();
    let queue = c.rank(Method::Hybrid,TASK)?;
    require(queue.first().copied() == Some(false_candidate) && queue.contains(&expected),
        "Expected noisy-link starting condition did not hold")?;
    for &i in &queue {
        let id = &c.docs[i].id;
        if relation_weight(&c.memory,&from,id).is_some() { c.memory.set_relation_inertia(&from,id,inertia)?; }
    }
    // Conservatively separate an enduring autobiographical token anchor from
    // a possibly obsolete association of that experience with a current case.
    let relation_subject = AnchorSubject::Relation { from: from.clone(), to: wrong.clone() };
    register_anchor(&mut c.memory,relation_subject.clone(),NOW,
        "Fixture intentionally overgeneralizes an old success to current applicability")?;
    recall(&mut c.memory,INCIDENT,"historic-return",NOW+100,true)?;
    timeline.push(point(&c,NOW+100)?);

    let mode = if scenario == Scenario::VerifierAvailable { Mode::Corroborated } else { Mode::Unavailable };
    let mut reviews = Vec::new();
    let mut verified_candidate = None::<String>;
    let mut verified_session = None::<String>;
    for round in 1..=REVIEW_ROUNDS {
        let mut selected = None;
        let mut attempts = 0;
        for (ordinal,&i) in queue.iter().enumerate() {
            let r = review_candidate(&mut c,TASK,i,mode,round,ordinal,persist && round==1 && ordinal==0)?;
            attempts += r.attempts;
            if r.assessment == Assessment::Inapplicable && r.candidate == wrong {
                let session = format!("review-{TASK}-{round}-{ordinal}");
                let evidence = format!("{session}-0");
                let at = NOW+round as i64*DAY+ordinal as i64*1000+21;
                // One significance review for the corroborated pair. Continuous
                // significance is independent of the weight already changed
                // by Phase 7; it does not decay the same edge a second time.
                let weight = relation_weight(&c.memory,&from,&wrong);
                c.memory.review_significance_anchor(AnchorReview {
                    id: format!("integrated-anchor-{round}"), subject: relation_subject.clone(),
                    evidence: AnchorEvidence::Contextual { id: evidence },
                    reviewed_at_unix_ms: at, assessment: AnchorAssessment::Relativize, target: Some(0.0),
                    reason: "Host assessed two concordant fresh applicability observations".into(),
                })?;
                require(weight == relation_weight(&c.memory,&from,&wrong), "Continuous anchor changed edge weight")?;
            }
            match r.assessment {
                Assessment::Applicable => {
                    selected = Some(i);
                    if verified_candidate.is_none() {
                        verified_candidate = Some(r.candidate);
                        verified_session = Some(format!("review-{TASK}-{round}-{ordinal}"));
                    }
                    break;
                }
                Assessment::Unresolved => break,
                Assessment::Inapplicable => (),
            }
        }
        let a = c.memory.significance_anchor(&relation_subject).ok_or("Missing relation anchor")?;
        reviews.push(ReviewPoint {
            round, selected_correct: selected == Some(expected), verified_selection: selected.is_some(),
            top1_correct_without_verifier: c.rank(Method::Hybrid,TASK)?.first().copied() == Some(expected),
            relation_weight: relation_weight(&c.memory,&from,&wrong).ok_or("Missing reviewed edge")?,
            relation_anchor_strength: a.strength.ok_or("Missing continuous anchor strength")?,
            relation_anchor_active: a.active, attempts,
        });
        if round==1 || round==8 || round==16 {
            sleep_slice(&mut c.memory,Some(SleepTarget::Anchor { subject: relation_subject.clone() }),8,persist)?;
        }
        // One denied verification is an explicit stop condition, not a
        // repeated sixteen-day attempt to bypass inaccessible sources.
        if selected.is_none() { break; }
    }

    let mut new_skill_status = None;
    let mut independent_evidence_before_approval = false;
    let mut guidance_not_competence = false;
    let mut failure_local = false;
    let mut recovery_review_required = false;
    let mut failure_history_preserved = false;
    if let (Some(candidate),Some(verification)) = (verified_candidate.as_deref(),verified_session.as_deref()) {
        // This pathway is gated by assessed fresh receipts, not by the test's
        // expected-answer index. The evaluator scores it separately.
        let reference = lookup(&mut c.memory,"current-runbook",NOW+17*DAY,candidate,persist)?;
        experience(&mut c.memory,"read-current","return",NOW+17*DAY+2,
            "I read the current fixture instruction; reading does not establish competence.",
            true,&reference,&[INCIDENT])?;
        register(&mut c.memory,2,NOW+17*DAY+3,&reference)?;
        require(skill(&c.memory,2,"normal",NOW+17*DAY+3)?.status == SkillCaseStatus::Candidate,
            "New revision inherited approval")?;
        c.memory.record_skill_trial(trial("guided-current",2,"normal",NOW+18*DAY,true,false,
            &["read-current"],&["current-runbook",verification],&[]))?;
        guidance_not_competence = !c.memory.skill_trial_analysis("guided-current",i64::MAX)?.independent_composition_success;
        let before = snapshot(&c.memory)?;
        require(c.memory.review_skill(approval("invalid-guided",2,NOW+18*DAY+20,&["guided-current","initial-alternate"])).is_err()
            && before == snapshot(&c.memory)?, "Guided or cross-version approval accepted")?;

        experience(&mut c.memory,"verified-current","return",NOW+19*DAY+4,
            "I executed the newly acquired fixture procedure independently and verified its outcome.",
            false,"fixture:current-normal:result",&[INCIDENT,"read-current"])?;
        c.memory.record_skill_trial(trial("current-normal",2,"normal",NOW+19*DAY,false,false,
            &["verified-current"],&[],&[]))?;
        c.memory.record_skill_trial(trial("current-alternate",2,"alternate",NOW+20*DAY,false,false,&[],&[],&[]))?;
        require_skill_finding(&mut c.memory,2,persist)?;
        independent_evidence_before_approval = skill(&c.memory,2,"normal",NOW+20*DAY+20)?.status == SkillCaseStatus::EvidenceAvailable;
        require(independent_evidence_before_approval && guidance_not_competence,"Skill was prematurely validated")?;
        c.memory.review_skill(approval("current-approval",2,NOW+20*DAY+30,&["current-normal","current-alternate"]))?;
        recall(&mut c.memory,VERIFY,"current-success",NOW+20*DAY+40,true)?;

        // Later adverse observation, despite the right procedure ranking.
        // Retrieval relevance and execution competence are separate.
        experience(&mut c.memory,"current-failure","return",NOW+21*DAY+4,
            "During a new fixture trial I failed the verification step.",
            false,"fixture:current-failure-trial:result",&["verified-current"])?;
        c.memory.record_skill_trial(trial("current-failure-trial",2,"normal",NOW+21*DAY,false,true,
            &["current-failure"],&[],&[]))?;
        recall(&mut c.memory,VERIFY,"current-failure",NOW+21*DAY+10,false)?;
        failure_local = skill(&c.memory,2,"normal",NOW+21*DAY+20)?.status == SkillCaseStatus::ReviewRequired
            && skill(&c.memory,2,"alternate",NOW+21*DAY+20)?.status == SkillCaseStatus::ValidatedForCase;
        require(failure_local,"Skill failure not case-local")?;
        require_skill_finding(&mut c.memory,2,persist)?;
        let second_reference = lookup(&mut c.memory,"recovery-runbook",NOW+22*DAY,candidate,persist)?;
        experience(&mut c.memory,"read-recovery","return",NOW+22*DAY+2,
            "I read the fixture recovery instruction after the adverse result.",
            true,&second_reference,&["current-failure"])?;
        c.memory.record_skill_trial(trial("guided-recovery",2,"normal",NOW+23*DAY,true,false,
            &["read-recovery"],&["recovery-runbook"],&[]))?;
        experience(&mut c.memory,"verified-recovery","return",NOW+24*DAY+4,
            "I recovered independently in the subsequent fixture composition test.",
            false,"fixture:recovered-normal:result",&["current-failure","read-recovery"])?;
        c.memory.record_skill_trial(trial("recovered-normal",2,"normal",NOW+24*DAY,false,false,
            &["verified-recovery"],&["recovery-runbook"],&["current-failure-trial"]))?;
        recall(&mut c.memory,VERIFY,"recovered",NOW+24*DAY+10,true)?;
        recovery_review_required = skill(&c.memory,2,"normal",NOW+24*DAY+20)?.status == SkillCaseStatus::ReviewRequired;
        require(recovery_review_required,"Recovery auto-approved itself")?;
        require_skill_finding(&mut c.memory,2,persist)?;
        c.memory.review_skill(approval("recovery-approval",2,NOW+25*DAY,&["recovered-normal","current-alternate"]))?;
        let a = skill(&c.memory,2,"normal",NOW+25*DAY+10)?;
        failure_history_preserved = a.adverse_trial_ids == vec!["current-failure-trial".to_owned()];
        require(a.status == SkillCaseStatus::ValidatedForCase && failure_history_preserved,
            "Recovery incomplete or adverse history changed")?;
        new_skill_status = Some(a.status);
    }
    let no_training_without_verification = scenario != Scenario::VerifierDenied
        || (new_skill_status.is_none() && c.memory.skill_revision(SKILL,2,i64::MAX).is_err());
    require(no_training_without_verification,"Denied verifier still triggered skill training")?;

    // Finish the existing baseline and a fresh baseline containing new work.
    // A prior scope can span sessions and does not reset at model switches.
    let start_cycle = c.memory.sleep_cycle_status().completed_cycles;
    for _ in 0..64 {
        if c.memory.sleep_cycle_status().completed_cycles >= start_cycle + 2 { break; }
        sleep_slice(&mut c.memory,None,128,false)?;
    }
    require(c.memory.sleep_cycle_status().completed_cycles >= start_cycle + 2,"Old and fresh sleep scopes did not finish in bound")?;
    c.memory.end_runtime_session("return",SessionEnd::Clean)?;
    maybe_reload(&mut c.memory,persist)?;
    let at = NOW+27*DAY;
    let history = c.memory.experience_query(&ExperienceQuery {
        token_id: None, episode_id: Some("maintenance-timeline".into()), perspective: None,
        channel: None, feature: None, cutoff_unix_ms: at, limit: 20,
    })?;
    let cut = c.memory.experience_query(&ExperienceQuery {
        token_id: None, episode_id: Some("maintenance-timeline".into()), perspective: None,
        channel: None, feature: None, cutoff_unix_ms: NOW-1, limit: 20,
    })?;
    let read_not_experienced = history.results.iter().any(|e| e.experience.input.id == "read-current"
        && e.experience.input.perspective == P::Read && !e.experience.input.is_autobiographical());
    let recovery_experienced = history.results.iter().any(|e| e.experience.input.id == "verified-recovery"
        && e.experience.input.perspective == P::Experienced && e.experience.input.is_autobiographical());
    let expected_history = if scenario == Scenario::VerifierAvailable { 6 } else { 1 };
    require(cut.total == 1 && history.total == expected_history,"Unexpected experience lineage")?;
    if scenario == Scenario::VerifierAvailable {
        require(read_not_experienced && recovery_experienced,"New experience perspective lost")?;
    }
    let old_history_preserved = original(&c.memory,at)? == historic
        && skill(&c.memory,1,"normal",3*DAY)? == initial_assessment
        && c.memory.contextual_evidence.get("initial-method-a") == Some(&original_evidence);
    let history_anchor_active = c.memory.significance_anchor(&historic_subject).ok_or("Missing historic anchor")?.active;
    let old_procedure_weight_preserved = old_weight == relation_weight(&c.memory,&from,&old_doc);
    require(old_history_preserved && history_anchor_active && old_procedure_weight_preserved,
        "Current revision modified historical knowledge")?;
    let duration = c.memory.confirmed_runtime_ms(at);
    require(duration == 32*DAY,"Offline interval incorrectly counted as confirmed runtime")?;
    let runtime_models = c.memory.runtime_sessions().iter().map(|s| s.model_id.clone().unwrap_or_default()).collect();
    require(c.memory.runtime_sessions().iter().all(|s|s.runtime_id==RUNTIME),"Runtime identifier changed")?;
    let final_bytes = serde_json::to_vec(&c.memory).map_err(|e| e.to_string())?;
    let sleep = c.memory.sleep_cycle_status();
    Ok(Run {
        seed,inertia,scenario,timeline,reviews,old_history_preserved,old_skill_out_of_scope:out_of_scope,
        history_anchor_active,old_procedure_weight_preserved,new_skill_status,independent_evidence_before_approval,
        guidance_not_competence,failure_local,recovery_review_required,failure_history_preserved,no_training_without_verification,
        read_not_experienced,recovery_experienced,historical_cutoff_count:cut.total,experience_count:history.total,
        runtime_models,confirmed_runtime_ms:duration,offline_ms:at-duration,
        sleep_completed_cycles:sleep.completed_cycles,sleep_batches:sleep.batches,
        final_bytes:final_bytes.len(),final_sha256:format!("{:x}",Sha256::digest(&final_bytes)),
    })
}

pub(super) fn run_cli() -> Result<(), Box<dyn std::error::Error>> {
    let mut runs = Vec::new();
    for &seed in SEEDS {
        for &inertia in INERTIAS {
            for scenario in [Scenario::VerifierAvailable,Scenario::VerifierDenied] {
                eprintln!("Integrated replay: seed {seed}, inertia {inertia}, {scenario:?}");
                let continuous = run(seed,inertia,scenario,false)?;
                let resumed = run(seed,inertia,scenario,true)?;
                require(continuous == resumed,"Integrated resume diverged from continuous timeline")?;
                runs.push(resumed);
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.lab.integrated.v1",
        "scope":"synthetic sandbox observations and explicit host decisions; actual TME APIs, one state per timeline",
        "resume_matches_continuous":true,"runs":runs,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrated_positive_with_real_checkpoints_matches_continuous() {
        let r = run(17,0.55,Scenario::VerifierAvailable,true).unwrap();
        assert_eq!(r,run(17,0.55,Scenario::VerifierAvailable,false).unwrap());
        assert_eq!(r.new_skill_status,Some(SkillCaseStatus::ValidatedForCase));
        assert!(r.reviews.iter().all(|v|v.selected_correct));
        assert!(r.reviews.last().unwrap().top1_correct_without_verifier);
        assert!(!r.reviews.last().unwrap().relation_anchor_active);
        assert!(r.history_anchor_active && r.old_history_preserved);
    }
    #[test]
    fn integrated_denial_preserves_old_state_without_training() {
        let r = run(17,0.55,Scenario::VerifierDenied,true).unwrap();
        assert!(r.new_skill_status.is_none() && r.no_training_without_verification);
        assert_eq!(r.reviews.len(),1);
        assert!(!r.reviews[0].verified_selection);
        assert_eq!(r.reviews[0].relation_weight,1.0);
        assert_eq!(r.reviews[0].relation_anchor_strength,0.9);
        assert!(r.reviews[0].relation_anchor_active && r.history_anchor_active);
        assert!(r.old_history_preserved && r.old_skill_out_of_scope);
        assert_eq!(r.experience_count,1);
    }
}
