//! Phase 5: real skill ledger, explicit dynamics, acquisition and sleep.
//! Time, practice results, source receipts and reviewed decisions are fixtures.
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use transformer_memory_engine::{
    adaptive_acquisition::*,
    adaptive_dynamics::{AdaptiveEvent, AdaptivePolicy},
    experience::EvidenceSource as Source,
    external_acquisition::ExternalSourceKind,
    learning_b_events::{ExecutionEvent, ExecutionOutcome as Outcome},
    maintenance::MaintenanceFindingKind,
    memory_event_pipeline::RecallPolicy,
    retention::{RetentionEvent, RecallOutcome},
    retention_dynamics::RetentionPolicy,
    skill_lifecycle::*,
    sleep_cycle::SleepTarget,
    state_container,
    token_architecture::{TokenKind, TokenInertia},
    Memory, StateToken,
};

const DAY: i64 = 86_400_000;
const YEAR: i64 = 365 * DAY;
const RETURN: i64 = 20 * YEAR;
const SKILL: &str = "recover-fixture";
const VERIFY: &str = "verify-result";
const STATE_ID: &str = "c5000000-0000-4000-8000-000000000001";
const SERIAL: &str = "SKILL_LAB";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scenario { Maintained, DormantNoReview, DormantSuccess, DormantRecovery }
const SCENARIOS: &[Scenario] = &[
    Scenario::Maintained, Scenario::DormantNoReview,
    Scenario::DormantSuccess, Scenario::DormantRecovery,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Profile { name: &'static str, inertia: f32 }
const PROFILES: &[Profile] = &[
    Profile { name: "responsive", inertia: 0.20 },
    Profile { name: "reference", inertia: 0.55 },
    Profile { name: "resistant", inertia: 0.90 },
];

fn require(ok: bool, msg: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn json(m: &Memory) -> Result<Value, String> {
    serde_json::to_value(m).map_err(|e| e.to_string())
}
fn checkpoint(m: &mut Memory, persist: bool) -> Result<(), String> {
    m.validate_state_metadata()?;
    m.validate_retention_history()?;
    if persist {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = dir.path().join(format!("{STATE_ID}.tme"));
        state_container::create(&path, STATE_ID, SERIAL, m).map_err(|e| e.to_string())?;
        let restored = state_container::load(&path, STATE_ID, SERIAL).map_err(|e| e.to_string())?;
        require(json(m)? == json(&restored)?, "Checkpoint changed state")?;
        *m = restored;
    }
    Ok(())
}

fn scope(version: u32) -> SkillScope {
    SkillScope {
        environment: "simulated-lab".into(), interface: "fixture-interface".into(),
        interface_version: version.to_string(), conditions: "verified recovery in sandbox".into(),
    }
}
fn step(id: &str, token: &str, role: SkillRole, deps: &[&str]) -> SkillStep {
    SkillStep {
        step_id: id.into(), token_id: token.into(), intent: format!("Perform {id}"),
        role, capability_ref: Some(format!("fixture:{id}")), required: true,
        depends_on: deps.iter().map(|s| s.to_string()).collect(),
        input_roles: vec![], output_roles: vec![], guards: vec![],
    }
}
fn action_token(rev: u32) -> &'static str {
    if rev == 1 { "recover-v1" } else { "recover-v2" }
}
fn definition(id: &str, revision: u32, at: i64) -> SkillRevision {
    SkillRevision {
        skill_id: id.into(), revision, title: format!("Fixture recovery revision {revision}"),
        origin_ref: format!("fixture:runbook/{revision}"), scope: scope(revision),
        recorded_at_unix_ms: at,
        steps: vec![
            step("check", "precheck", SkillRole::Precondition, &[]),
            step("recover", action_token(revision), SkillRole::Action, &["check"]),
            step("verify", VERIFY, SkillRole::Verification, &["recover"]),
        ],
        criteria: SkillValidationCriteria {
            min_independent_successes: 2, min_distinct_cases: 2,
            required_cases: vec!["normal".into(), "alternate".into()],
        },
    }
}
fn trial(id: &str, revision: u32, case: &str, at: i64, mode: PracticeMode, fail: bool) -> SkillTrial {
    let steps = [("check","precheck"), ("recover",action_token(revision)), ("verify",VERIFY)]
        .iter().enumerate().map(|(i,(step,token))| SkillStepObservation {
            step_id: (*step).into(),
            event: ExecutionEvent {
                id: format!("{id}:event:{i}"), task_id: id.into(), state_id: (*token).into(),
                outcome: if fail && i == 2 { Outcome::Failure } else { Outcome::Success },
                source: Source::VerifiedToolResult, reference: format!("fixture:{id}:receipt:{i}"),
            },
            actor: if mode == PracticeMode::Demonstrated { StepActor::Operator } else { StepActor::Entity },
            assisted: mode == PracticeMode::Guided, observed_at_unix_ms: at + 1 + i as i64,
        }).collect();
    SkillTrial {
        id: id.into(), skill_id: SKILL.into(), revision, scope: scope(revision), case_id: case.into(),
        purpose: TrialPurpose::CompositionTest, mode,
        consulted_instruction: mode == PracticeMode::Guided, intervention: false,
        started_at_unix_ms: at, available_at_unix_ms: at+8, recorded_at_unix_ms: at+9, steps,
        result: SkillResult {
            outcome: if fail { Outcome::Failure } else { Outcome::Success },
            source: Source::VerifiedToolResult, reference: format!("fixture:{id}:result"),
            expected: "Recovery verified".into(),
            observed: if fail { "Recovery verification failed".into() } else { "Verified recovery".into() },
        },
        experience_ids: vec![], acquisition_session_ids: vec![], recovery_of: vec![], diagnostic_reference: None,
    }
}
fn approve(id: &str, rev: u32, at: i64, evidence: &[&str]) -> SkillReview {
    SkillReview {
        id: id.into(), skill_id: SKILL.into(), revision: rev, scope: scope(rev),
        case_ids: vec!["normal".into(),"alternate".into()], decision: SkillReviewDecision::Approve,
        evidence_trial_ids: evidence.iter().map(|s| s.to_string()).collect(),
        reference: format!("fixture:review/{id}"), reason: "Explicit scoped evidence review".into(),
        reviewed_at_unix_ms: at,
    }
}
fn assess(m: &Memory, rev: u32, case: &str, at: i64) -> Result<SkillAssessment, String> {
    let a = m.skill_assess(SKILL, rev, &scope(rev), case, at)?;
    require(a.gateway_authorization_required && !a.execution_enabled, "Skill review granted execution authority")?;
    Ok(a)
}
fn record(m: &mut Memory, t: SkillTrial) -> Result<SkillTrialAnalysis, String> {
    let id = t.id.clone();
    let before = json(m)?;
    let dynamics = m.token_dynamics.clone();
    m.record_skill_trial(t)?;
    let mut after = json(m)?;
    // Skill evidence must not implicitly mutate content or dynamics.
    after.as_object_mut().unwrap().remove("skill_ledger");
    let mut before = before;
    before.as_object_mut().unwrap().remove("skill_ledger");
    require(before == after && dynamics == m.token_dynamics, "Skill trial changed non-ledger state")?;
    m.skill_trial_analysis(&id, i64::MAX)
}
fn reject_review(m: &mut Memory, r: SkillReview) -> Result<(), String> {
    let before = json(m)?;
    require(m.review_skill(r).is_err(), "Unsupported skill approval accepted")?;
    require(before == json(m)?, "Rejected skill approval changed state")
}
fn adaptive_policy() -> AdaptivePolicy {
    AdaptivePolicy { use_gain: 0.4, review_decay: 0.2 }
}
fn recall(m: &mut Memory, id: &str, at: i64, good: bool) -> Result<(), String> {
    let before = json(m)?["skill_ledger"].clone();
    m.apply_recall(RetentionEvent {
        id: format!("recall:{id}"), token_id: VERIFY.into(), attempted_at_unix_ms: at,
        outcome: if good { RecallOutcome::Success } else { RecallOutcome::Failure },
        reference: format!("fixture:recall/{id}"),
    }, RecallPolicy {
        retention: RetentionPolicy { minimum_gap_ms: DAY, adjustment_rate: 0.35 },
        activation: adaptive_policy(),
    })?;
    require(before == json(m)?["skill_ledger"], "Recall changed skill evidence")
}

fn sleep_target(rev: u32) -> SleepTarget {
    SleepTarget::SkillRevision { skill_id: SKILL.into(), revision: rev }
}
fn sleep_round(m: &mut Memory, persist: bool) -> Result<(), String> {
    let ledger = json(m)?["skill_ledger"].clone();
    m.lifecycle_request_maintenance();
    m.lifecycle_enter_standby(0)?;
    m.lifecycle_begin_sleep(true)?;
    let mut completed = false;
    for batch in 0..128 {
        let r = m.sleep_cycle_step(2)?;
        checkpoint(m, persist)?;
        if r.cycle_completed { completed = true; break; }
        if batch == 0 {
            m.pause_sleep_cycle()?;
            checkpoint(m, persist)?;
            m.lifecycle_begin_sleep(true)?;
        }
    }
    require(completed, "Sleep cycle did not finish in fixture bound")?;
    m.lifecycle_wake();
    require(ledger == json(m)?["skill_ledger"], "Sleep modified skill evidence")
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Sample {
    label: &'static str,
    at_unix_ms: i64,
    activation: f32,
    retention: f32,
    normal: SkillAssessment,
    alternate: SkillAssessment,
}
fn sample(m: &Memory, label: &'static str, at: i64) -> Result<Sample, String> {
    Ok(Sample {
        label, at_unix_ms: at,
        activation: m.dynamics(VERIFY).ok_or("Missing skill dynamics")?.activation,
        retention: m.retention_estimate(VERIFY).ok_or("Missing recall estimate")?,
        normal: assess(m, 1, "normal", at)?, alternate: assess(m, 1, "alternate", at)?,
    })
}

fn acquire_for_relearning(m: &mut Memory, at: i64, persist: bool) -> Result<(), String> {
    let id = "relearning-lookup";
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest {
        id: id.into(), question: "Find the applicable recovery instruction.".into(),
        need: InformationNeed::InformationGap, anchor_id: None, query_vector: vec![1.,0.],
        max_depth: 1, batch_size: 1, max_attempts: 2, max_age_ms: None,
        max_estimated_cost_units: 10, max_estimated_latency_ms: 100,
        profile: SelectionProfile::LowerEstimatedCost,
    })?;
    let offer = SourceOffer {
        route: AcquisitionRoute::External { source_kind: ExternalSourceKind::Runbook, source_id: "fixture-runbook".into() },
        available: true, fit: SourceFit::Direct, freshness: FreshnessCapability::CurrentCapable,
        basis: SourceBasis::Primary, estimated_cost_units: 1, estimated_latency_ms: 1,
    };
    let a = m.adaptive_acquisition_advance(id, &[offer])?.committed_attempt.ok_or("Lookup not reserved")?;
    require(matches!(a.outcome, AttemptOutcome::AwaitingExternalResult), "Lookup not pending")?;
    checkpoint(m, persist)?;
    m.adaptive_acquisition_record_result(id, a.number, ExternalResult {
        outcome: ExternalOutcome::Found, reference: "fixture:relearning-instruction".into(),
        observed_at_unix_ms: Some(at), received_at_unix_ms: at+1, new_query_vector: None,
    })?;
    m.adaptive_acquisition_close(id, ClosureRecord {
        reason: AcquisitionClosure::ContextSufficient, assessed_at_unix_ms: at+1,
    })?;
    checkpoint(m, persist)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Run {
    scenario: Scenario,
    profile: Profile,
    samples: Vec<Sample>,
    activation_reviews: usize,
    practice_trials: usize,
    historical_status_preserved: bool,
    failure_local_to_case: bool,
    recovery_requires_review: bool,
    repeated_receipt_not_new_evidence: bool,
    sleep_finding_changes_with_new_evidence: bool,
    independent_recovery_after_lookup: bool,
    v2_initial: SkillCaseStatus,
    v2_final: SkillCaseStatus,
    v1_final: SkillCaseStatus,
    shared_step_contexts: usize,
    skill_tokens: usize,
    final_tme_bytes: u64,
    final_sha256: String,
}

fn run(scenario: Scenario, profile: Profile, persist: bool) -> Result<Run, String> {
    let mut m = Memory::new();
    m.register_skill_revision_with_tokens(definition(SKILL, 1, 0),
        ["precheck", "recover-v1", VERIFY].iter().enumerate()
            .map(|(i,id)| StateToken { id: (*id).into(), vector: vec![1., i as f32] }).collect())?;
    m.set_token_dynamics(VERIFY, 0.7, 0.45)?;
    m.set_retention_estimate(VERIFY, 0.65)?;
    m.set_token_inertia(VERIFY, TokenInertia { activation: profile.inertia, stability: profile.inertia, retention: profile.inertia })?;
    m.set_memory_l3_inertia_bonus(0.5)?;
    require(m.token_kind(VERIFY) == Some(TokenKind::Skill) && m.memory_level(VERIFY).is_none(),
        "Skill token incorrectly assigned a memory level")?;
    m.enable_sleep_cycle()?;
    let mut samples = vec![sample(&m,"candidate",0)?];
    let mut practice_trials = 0;
    for (i,mode) in [PracticeMode::Demonstrated, PracticeMode::Guided, PracticeMode::Guided,
        PracticeMode::Supervised].into_iter().enumerate() {
        let a = record(&mut m, trial(&format!("training-{i}"),1,"normal",(i as i64+1)*DAY,mode,false))?;
        require(!a.independent_composition_success, "Guidance credited as independent ability")?;
        practice_trials += 1;
    }
    samples.push(sample(&m,"guided",5*DAY)?);
    reject_review(&mut m, approve("training-only",1,5*DAY,&["training-1","training-2"]))?;
    record(&mut m,trial("initial-normal",1,"normal",6*DAY,PracticeMode::Independent,false))?;
    record(&mut m,trial("initial-alternate",1,"alternate",7*DAY,PracticeMode::Independent,false))?;
    practice_trials += 2;
    samples.push(sample(&m,"evidence",8*DAY)?);
    let target = sleep_target(1);
    let (finding, fp) = m.preview_sleep_target(&target)?.ok_or("Review finding missing")?;
    require(finding.kind == MaintenanceFindingKind::SkillReviewRequired,"Unexpected finding kind")?;
    sleep_round(&mut m,persist)?;
    require(m.sleep_cycle_findings().iter().any(|f| f.target == target && f.fingerprint == fp),
        "Sleep did not persist pending skill finding")?;
    m.note_sleep_finding_reviewed(&target,&fp)?;
    require(assess(&m,1,"normal",8*DAY)?.status == SkillCaseStatus::EvidenceAvailable,
        "Acknowledgement promoted skill without review")?;
    m.review_skill(approve("initial-approval",1,9*DAY,&["initial-normal","initial-alternate"]))?;
    recall(&mut m,"baseline",10*DAY,true)?;
    let initial = sample(&m,"approved",10*DAY)?;
    samples.push(initial.clone());
    checkpoint(&mut m,persist)?;

    let mut activation_reviews = 0;
    // Explicit quarterly reviews, never implicit elapsed-time decay.
    // The no-review control experiences the same elapsed time without updates.
    for year in 1..=20 {
        for _ in 0..4 {
            if scenario != Scenario::DormantNoReview {
                let ledger = json(&m)?["skill_ledger"].clone();
                m.apply_adaptive_event(VERIFY,AdaptiveEvent::ConsolidationReview,adaptive_policy())?;
                require(ledger == json(&m)?["skill_ledger"],"Activation review modified the ledger")?;
                activation_reviews += 1;
            }
        }
        let at = year*YEAR;
        if scenario == Scenario::Maintained && year < 20 {
            let id = format!("annual-{year}");
            record(&mut m,trial(&id,1,"normal",at,PracticeMode::Independent,false))?;
            practice_trials += 1;
            recall(&mut m,&id,at+10,true)?;
        }
        if year == 5 || year == 10 || year == 19 {
            samples.push(sample(&m, match year {5=>"year_5",10=>"year_10",_=>"year_19"}, at+100)?);
        }
        checkpoint(&mut m,persist)?;
    }
    let dormant = sample(&m,"before_return",RETURN-1)?;
    require(dormant.normal.status == SkillCaseStatus::ValidatedForCase,
        "Skill approval unexpectedly expired without adverse evidence")?;
    samples.push(dormant.clone());
    let fail = scenario == Scenario::DormantRecovery;
    let a = record(&mut m,trial("return-attempt",1,"normal",RETURN,PracticeMode::Independent,fail))?;
    practice_trials += 1;
    recall(&mut m,"return",RETURN+10,!fail)?;
    samples.push(sample(&m,"return_test",RETURN+100)?);
    let mut failure_local = false;
    let mut recovery_review = false;
    let mut replay_safe = false;
    let mut sleep_changed = false;
    let mut independent_recovery = false;
    if fail {
        require(a.adverse && a.independent_success_steps == vec!["check".to_owned(),"recover".to_owned()],
            "Partial successful trace not preserved")?;
        failure_local = assess(&m,1,"normal",RETURN+100)?.status == SkillCaseStatus::ReviewRequired
            && assess(&m,1,"alternate",RETURN+100)?.status == SkillCaseStatus::ValidatedForCase;
        require(failure_local,"Failure was not case-local")?;
        sleep_round(&mut m,persist)?;
        let (_,old_fp) = m.preview_sleep_target(&target)?.ok_or("Failure finding missing")?;
        m.note_sleep_finding_reviewed(&target,&old_fp)?;

        // Replay the same failure receipts under fresh event/trial IDs.
        let mut replay = trial("replayed-return",1,"normal",RETURN+DAY,PracticeMode::Independent,true);
        for (i,o) in replay.steps.iter_mut().enumerate() {o.event.reference=format!("fixture:return-attempt:receipt:{i}");}
        replay.result.reference="fixture:return-attempt:result".into();
        let dup = record(&mut m,replay)?;
        practice_trials += 1;
        replay_safe = dup.repeated_evidence && !dup.adverse
            && m.preview_sleep_target(&target)?.ok_or("Failure finding disappeared")?.1 == old_fp;
        require(replay_safe,"Repeated receipt became new adverse evidence")?;
        sleep_round(&mut m,persist)?;
        require(m.sleep_cycle_findings().iter().any(|f| f.target == target && f.fingerprint == old_fp && f.reviewed_without_change),
            "Repeated receipt reopened reviewed finding")?;

        acquire_for_relearning(&mut m,RETURN+2*DAY,persist)?;
        let mut guided=trial("relearning",1,"normal",RETURN+3*DAY,PracticeMode::Guided,false);
        guided.acquisition_session_ids=vec!["relearning-lookup".into()];
        let guided=record(&mut m,guided)?;
        practice_trials += 1;
        require(!guided.independent_composition_success,"Lookup or guided execution promoted skill")?;
        reject_review(&mut m,approve("guided-only",1,RETURN+4*DAY,&["relearning","initial-alternate"]))?;
        samples.push(sample(&m,"guided_recovery",RETURN+4*DAY)?);

        let mut independent=trial("verified-recovery",1,"normal",RETURN+5*DAY,PracticeMode::Independent,false);
        independent.recovery_of=vec!["return-attempt".into()];
        independent.acquisition_session_ids=vec!["relearning-lookup".into()];
        independent.diagnostic_reference=Some("fixture:recovery-diagnostic".into());
        independent_recovery=record(&mut m,independent)?.independent_composition_success;
        practice_trials += 1;
        recall(&mut m,"recovered",RETURN+5*DAY+10,true)?;
        recovery_review=assess(&m,1,"normal",RETURN+6*DAY)?.status==SkillCaseStatus::ReviewRequired;
        require(independent_recovery && recovery_review,"Recovery was not independently evidenced and review-gated")?;
        samples.push(sample(&m,"recovery_evidence",RETURN+6*DAY)?);
        let (_,new_fp)=m.preview_sleep_target(&target)?.ok_or("Recovery finding missing")?;
        sleep_changed=new_fp!=old_fp;
        require(sleep_changed,"New independent evidence did not update finding")?;
        let before=json(&m)?;
        require(m.note_sleep_finding_reviewed(&target,&old_fp).is_err() && before==json(&m)?,
            "Stale finding acknowledgement accepted")?;
        sleep_round(&mut m,persist)?;
        m.review_skill(approve("reapproval",1,RETURN+7*DAY,&["verified-recovery","initial-alternate"]))?;
        require(assess(&m,1,"normal",RETURN+8*DAY)?.adverse_trial_ids==vec!["return-attempt".to_owned()],
            "Recovery erased historical adverse evidence")?;
        require(m.preview_sleep_target(&target)?.is_none(),"Reviewed recovery left a pending skill finding")?;
    } else {
        require(a.independent_composition_success,"Returning successful practice not credited")?;
    }
    samples.push(sample(&m,"after_return",RETURN+8*DAY)?);
    // Changed environment: the old revision remains historical; the new
    // version reuses two step tokens but must establish fresh scoped evidence.
    let mut changed=trial("out-of-scope",1,"normal",RETURN+9*DAY,PracticeMode::Independent,true);
    changed.scope=scope(2);
    require(!record(&mut m,changed)?.in_scope,"Old revision accepted different scope")?;
    practice_trials += 1;
    require(m.skill_assess(SKILL,1,&scope(2),"normal",i64::MAX)?.status==SkillCaseStatus::OutOfScope,
        "Out-of-scope procedure appeared valid")?;
    m.register_skill_revision_with_tokens(definition(SKILL,2,RETURN+10*DAY),
        vec![StateToken{id:"recover-v2".into(),vector:vec![0.,1.]}])?;
    let v2_initial=assess(&m,2,"normal",RETURN+10*DAY)?.status;
    require(v2_initial==SkillCaseStatus::Candidate,"New revision inherited approval")?;
    reject_review(&mut m,approve("cross-version",2,RETURN+11*DAY,&["initial-normal","initial-alternate"]))?;
    record(&mut m,trial("v2-normal",2,"normal",RETURN+12*DAY,PracticeMode::Independent,false))?;
    record(&mut m,trial("v2-alternate",2,"alternate",RETURN+13*DAY,PracticeMode::Independent,false))?;
    practice_trials += 2;
    require(assess(&m,2,"normal",RETURN+14*DAY)?.status==SkillCaseStatus::EvidenceAvailable,
        "New version silently approved itself")?;
    m.review_skill(approve("v2-approval",2,RETURN+15*DAY,&["v2-normal","v2-alternate"]))?;
    let v2_final=assess(&m,2,"normal",i64::MAX)?.status;
    let v1_final=assess(&m,1,"normal",i64::MAX)?.status;
    let history=m.skill_step_history(VERIFY,i64::MAX,1024)?;
    let contexts=history.iter().map(|h|(h.skill_id.clone(),h.revision,h.scope.clone()))
        .collect::<std::collections::BTreeSet<_>>().len();
    let historical=initial.normal==assess(&m,1,"normal",10*DAY)?
        && initial.alternate==assess(&m,1,"alternate",10*DAY)?
        && dormant.normal==assess(&m,1,"normal",RETURN-1)?;
    require(historical && v1_final==SkillCaseStatus::ValidatedForCase && v2_final==SkillCaseStatus::ValidatedForCase,
        "Historical skill evidence or reviewed scope changed")?;
    checkpoint(&mut m,persist)?;
    let dir=tempfile::tempdir().map_err(|e|e.to_string())?;
    let path=dir.path().join(format!("{STATE_ID}.tme"));
    state_container::create(&path,STATE_ID,SERIAL,&m).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;
    require(bytes.get(8..12)==Some(6u32.to_le_bytes().as_slice()),"Expected skill state container version 6")?;
    Ok(Run {
        scenario,profile,samples,activation_reviews,practice_trials,
        historical_status_preserved:historical,failure_local_to_case:failure_local,
        recovery_requires_review:recovery_review,repeated_receipt_not_new_evidence:replay_safe,
        sleep_finding_changes_with_new_evidence:sleep_changed,independent_recovery_after_lookup:independent_recovery,
        v2_initial,v2_final,v1_final,shared_step_contexts:contexts,
        skill_tokens:m.states.len(),final_tme_bytes:bytes.len() as u64,
        final_sha256:format!("{:x}",Sha256::digest(&bytes)),
    })
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut runs=Vec::new();
    for &s in SCENARIOS {
        for &p in PROFILES {
            let a=run(s,p,false)?;
            let b=run(s,p,true)?;
            require(a==b,"Skill checkpoint replay diverged")?;
            runs.push(b);
        }
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.skill.longitudinal.v1","years":20,
        "scope":"synthetic practice/recall outcomes; actual TME APIs",
        "resume_matches_continuous":true,"runs":runs,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at<'a>(r:&'a Run,label:&str)->&'a Sample { r.samples.iter().find(|s|s.label==label).unwrap() }
    const P:Profile=Profile{name:"reference",inertia:0.55};

    #[test]
    fn guided_evidence_and_sleep_acknowledgement_are_not_approval() {
        let r=run(Scenario::DormantSuccess,P,false).unwrap();
        assert_eq!(at(&r,"candidate").normal.status,SkillCaseStatus::Candidate);
        assert_eq!(at(&r,"guided").normal.status,SkillCaseStatus::Learning);
        assert_eq!(at(&r,"evidence").normal.status,SkillCaseStatus::EvidenceAvailable);
        assert_eq!(at(&r,"approved").normal.status,SkillCaseStatus::ValidatedForCase);
    }
    #[test]
    fn idle_time_alone_does_not_decay_or_expire_skill() {
        let r=run(Scenario::DormantNoReview,P,false).unwrap();
        assert_eq!(at(&r,"approved").activation,at(&r,"before_return").activation);
        assert_eq!(at(&r,"approved").retention,at(&r,"before_return").retention);
        assert_eq!(at(&r,"before_return").normal.status,SkillCaseStatus::ValidatedForCase);
    }
    #[test]
    fn explicit_reviews_reduce_activation_but_do_not_remove_approval() {
        let r=run(Scenario::DormantSuccess,P,false).unwrap();
        assert_eq!(r.activation_reviews,80);
        assert!(at(&r,"before_return").activation<at(&r,"approved").activation);
        assert!(at(&r,"return_test").activation>at(&r,"before_return").activation);
        assert_eq!(at(&r,"before_return").normal.status,SkillCaseStatus::ValidatedForCase);
        assert_eq!(at(&r,"before_return").retention,at(&r,"approved").retention);
    }
    #[test]
    fn return_failure_reduces_recall_estimate_and_recovery_requires_review() {
        let r=run(Scenario::DormantRecovery,P,true).unwrap();
        assert!(r.failure_local_to_case && r.recovery_requires_review && r.independent_recovery_after_lookup);
        assert!(at(&r,"return_test").retention<at(&r,"before_return").retention);
        assert!(at(&r,"recovery_evidence").retention>at(&r,"return_test").retention);
        assert_eq!(at(&r,"guided_recovery").normal.status,SkillCaseStatus::ReviewRequired);
        assert_eq!(at(&r,"recovery_evidence").normal.status,SkillCaseStatus::ReviewRequired);
        assert_eq!(at(&r,"after_return").normal.status,SkillCaseStatus::ValidatedForCase);
    }
    #[test]
    fn replay_does_not_reopen_sleep_finding_but_new_evidence_does() {
        let r=run(Scenario::DormantRecovery,P,true).unwrap();
        assert!(r.repeated_receipt_not_new_evidence && r.sleep_finding_changes_with_new_evidence);
        assert!(r.historical_status_preserved);
    }
    #[test]
    fn version_change_reuses_steps_not_approval() {
        let r=run(Scenario::DormantRecovery,P,false).unwrap();
        assert_eq!(r.skill_tokens,4);
        assert_eq!(r.shared_step_contexts,3);
        assert_eq!(r.v2_initial,SkillCaseStatus::Candidate);
        assert_eq!(r.v2_final,SkillCaseStatus::ValidatedForCase);
        assert_eq!(r.v1_final,SkillCaseStatus::ValidatedForCase);
    }
    #[test]
    fn explicit_inertia_and_practice_have_measurable_distinct_dynamics() {
        let a=run(Scenario::DormantSuccess,PROFILES[0],false).unwrap();
        let b=run(Scenario::DormantSuccess,PROFILES[2],false).unwrap();
        let c=run(Scenario::Maintained,P,false).unwrap();
        let d=run(Scenario::DormantSuccess,P,false).unwrap();
        assert!(at(&a,"before_return").activation<at(&b,"before_return").activation);
        assert!(at(&c,"before_return").activation>at(&d,"before_return").activation);
        assert!(at(&c,"before_return").retention>at(&d,"before_return").retention);
        assert_eq!(at(&a,"before_return").normal,at(&b,"before_return").normal);
    }
    #[test]
    fn checkpoint_replay_is_exact_for_all_workloads_and_profiles() {
        for &s in SCENARIOS {
            for &p in PROFILES {
                let a=run(s,p,false).unwrap();
                let b=run(s,p,true).unwrap();
                assert_eq!(a,b);
            }
        }
    }
}
