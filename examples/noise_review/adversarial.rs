//! Phase 9: adversarial host-policy probes and contextual weight interference.
//! Deliberately expose failure modes; no production API or policy changes.
use super::*;
use sha2::{Digest, Sha256};
use transformer_memory_engine::anchor_lifecycle::{
    AnchorAssessment, AnchorEvidence, AnchorPolicy, AnchorRegistration, AnchorReview,
    AnchorStrategy, AnchorSubject,
};

const YEAR: i64 = 365 * DAY;
const VERSION: u32 = 1;
const NORMAL: &str = "normal";
const RESTRICTED: &str = "restricted";
const A: &str = "method-a";
const B: &str = "method-b";
const SHARED: &str = "shared-task";
const EPOCH_ROUNDS: usize = 16;

fn fixture(shared: bool, inertia: f32) -> Result<Memory, String> {
    let mut m = Memory::new();
    for (id, vector) in [(A, vec![1.,0.]), (B, vec![1.,0.])] {
        m.insert(StateToken { id:id.into(), vector })?;
    }
    let roots = if shared { vec![SHARED] } else { vec![NORMAL, RESTRICTED] };
    for root in roots {
        m.insert(StateToken { id:root.into(), vector:vec![0.,1.] })?;
        m.reinforce(root,A,0.9)?;
        m.reinforce(root,B,0.3)?;
        m.set_relation_inertia(root,A,inertia)?;
        m.set_relation_inertia(root,B,inertia)?;
    }
    Ok(m)
}

fn observation(id: &str, from: &str, to: &str, deployment: Option<&str>, at: i64,
    applicable: bool, source: EvidenceSource, origin: &str, reference: &str) -> Observation
{
    let mut r = record(id,from,to,VERSION,at,applicable,reference.into(),source);
    if let Some(deployment) = deployment {
        r.context.insert("deployment".into(), deployment.into());
    }
    r.context.insert("fixture_origin".into(),origin.into());
    Observation { record:r, origin:origin.into() }
}

// A deliberately narrower experimental host policy. The fixture origin is
// the identifier of an observation, NOT a provider identifier or a claim that
// independence was proven. A production runtime would need authenticated
// provenance, not caller-provided fixture strings.
fn strict_assess(m: &Memory, observations: &[Observation], from: &str, to: &str,
    deployment: &str, batch_start: i64, at: i64) -> Result<Assessment, String>
{
    let previous = m.contextual_evidence_as_of(batch_start-1);
    let used_refs = previous.iter().map(|r|r.reference.as_str()).collect::<BTreeSet<_>>();
    let used_origins = previous.iter().filter_map(|r|r.context.get("fixture_origin").map(String::as_str))
        .collect::<BTreeSet<_>>();
    let version = VERSION.to_string();
    let mut eligible = Vec::new();
    for o in observations {
        let r = &o.record;
        if r.from != from || r.to != to || r.context.get("interface_version") != Some(&version)
            || r.context.get("deployment").map(String::as_str) != Some(deployment)
            || r.context.get("observation_kind").map(String::as_str) != Some("evaluated_applicability")
            || r.context.get("fixture_origin") != Some(&o.origin) || o.origin.trim().is_empty()
            || r.available_at_unix_ms < batch_start || used_refs.contains(r.reference.as_str())
            || used_origins.contains(o.origin.as_str())
        { continue; }
        eligible.push(o.clone());
    }
    // Preserve all other filters, including temporal availability, known
    // dependency rejection, freshness, measured provenance and concordance.
    assess(m,&eligible,from,to,VERSION,at)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
enum Challenge {
    GoodPositive, GoodNegative, WrongDeployment, MissingDeployment,
    PriorReceiptReplay, PriorOriginReplay, DeclaredCopy, SameOrigin,
    Contradiction, ModelOnly, Stale, FutureAvailable, RawAdjacency,
    LateDependency, HiddenCorrelation, NoReceipts,
}
const CHALLENGES: &[Challenge] = &[
    Challenge::GoodPositive,Challenge::GoodNegative,Challenge::WrongDeployment,
    Challenge::MissingDeployment,Challenge::PriorReceiptReplay,Challenge::PriorOriginReplay,
    Challenge::DeclaredCopy,Challenge::SameOrigin,Challenge::Contradiction,Challenge::ModelOnly,
    Challenge::Stale,Challenge::FutureAvailable,Challenge::RawAdjacency,Challenge::LateDependency,
    Challenge::HiddenCorrelation,Challenge::NoReceipts,
];

#[derive(Debug,PartialEq,Serialize)]
struct ChallengeResult {
    challenge: Challenge,
    fixture_valid_assessment: Assessment,
    phase7_decision: Assessment,
    strict_decision: Assessment,
    decision_after_new_provenance: Option<Assessment>,
    historical_decision_after_discovery: Option<Assessment>,
    prior_weight_change_not_rolled_back: Option<bool>,
    original_records_preserved: bool,
    state_reload_matches: bool,
}

fn challenge(mode: Challenge) -> Result<ChallengeResult,String> {
    let mut m=fixture(true,0.55)?;
    let base=1000;
    let at=base+20;
    let expected=match mode {
        Challenge::GoodPositive => Assessment::Applicable,
        Challenge::GoodNegative => Assessment::Inapplicable,
        _=>Assessment::Unresolved,
    };
    if matches!(mode,Challenge::PriorReceiptReplay|Challenge::PriorOriginReplay) {
        for i in 0..2 {
            let o=observation(&format!("old-{i}"),SHARED,A,Some(NORMAL),base-100,
                false,EvidenceSource::VerifiedToolResult,&format!("old-origin-{i}"),&format!("old-ref-{i}"));
            m.record_contextual_evidence(o.record)?;
        }
    }
    let mut obs=Vec::new();
    if mode!=Challenge::NoReceipts {
        for i in 0..2 {
            let mut positive=mode!=Challenge::GoodNegative;
            if mode==Challenge::Contradiction && i==1 { positive=false; }
            let scope=match mode {
                Challenge::WrongDeployment=>Some(RESTRICTED),
                Challenge::MissingDeployment=>None,
                _=>Some(NORMAL),
            };
            let origin=if mode==Challenge::PriorOriginReplay {format!("old-origin-{i}")}
                else if mode==Challenge::SameOrigin {"common-origin".into()}
                else {format!("fresh-origin-{i}")};
            let reference=if mode==Challenge::PriorReceiptReplay {format!("old-ref-{i}")}
                else {format!("fresh-ref-{i}")};
            let mut o=observation(&format!("new-{i}"),SHARED,A,scope,base+5+i as i64,
                positive,if mode==Challenge::ModelOnly {EvidenceSource::ModelStatement}
                    else {EvidenceSource::VerifiedToolResult},&origin,&reference);
            if mode==Challenge::Stale { o.record.observed_at_unix_ms=base-500; }
            if mode==Challenge::FutureAvailable && i==1 { o.record.available_at_unix_ms=at+10; }
            if mode==Challenge::RawAdjacency {
                o.record.context.insert("observation_kind".into(),"execution_adjacency".into());
            }
            m.record_contextual_evidence(o.record.clone())?;
            obs.push(o);
        }
    }
    if mode==Challenge::DeclaredCopy {
        m.record_timed_evidence_dependency("new-1","new-0",DependencyKind::CopiedFrom,base+10)?;
    }
    let originals=m.contextual_evidence.clone();
    let before=snapshot(&m)?;
    let phase7=assess(&m,&obs,SHARED,A,VERSION,at)?;
    let strict=strict_assess(&m,&obs,SHARED,A,NORMAL,base,at)?;
    require(before==snapshot(&m)?,"Read-only assessment changed state")?;
    let mut newer=None;
    let mut historical=None;
    let mut no_rollback=None;
    if mode==Challenge::LateDependency {
        // Simulate an explicit, optimistic commit genuinely made before the
        // source relationship was known. New knowledge must not backdate the
        // audit, but its existence cannot magically undo a committed weight.
        let weight_before=relation_weight(&m,SHARED,A);
        if strict==Assessment::Applicable {
            m.apply_relation_event(SHARED,A,RelationEvent::Reinforce{delta:0.25})?;
        }
        let weight=relation_weight(&m,SHARED,A);
        require(weight!=weight_before,"Late dependency fixture did not produce an earlier weight change")?;
        m.record_timed_evidence_dependency("new-1","new-0",DependencyKind::CopiedFrom,at+5)?;
        historical=Some(strict_assess(&m,&obs,SHARED,A,NORMAL,base,at)?);
        newer=Some(strict_assess(&m,&obs,SHARED,A,NORMAL,base,at+5)?);
        no_rollback=Some(weight==relation_weight(&m,SHARED,A));
    }
    let original_records_preserved=originals==m.contextual_evidence;
    require(original_records_preserved,"Original observations were rewritten")?;
    checkpoint(&mut m)?;
    require(phase7==assess(&m,&obs,SHARED,A,VERSION,at)?
        && strict==strict_assess(&m,&obs,SHARED,A,NORMAL,base,at)?,
        "Reload changed historical assessment")?;
    Ok(ChallengeResult {
        challenge:mode,fixture_valid_assessment:expected,phase7_decision:phase7,strict_decision:strict,
        decision_after_new_provenance:newer,historical_decision_after_discovery:historical,
        prior_weight_change_not_rolled_back:no_rollback,original_records_preserved,state_reload_matches:true,
    })
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
enum Layout { SharedRelation, ScopedRelation }
fn root_for(layout: Layout, deployment: &str) -> &str {
    if layout==Layout::SharedRelation { SHARED } else { deployment }
}
fn rank(m:&Memory, from:&str)->Result<Vec<String>,String> {
    Ok(m.learning_b_semantic_preview(from,&[1.,0.],1,2)?.candidates.into_iter()
        .map(|c|c.token_id).collect())
}
fn top(m:&Memory,layout:Layout,deployment:&str)->Result<String,String> {
    rank(m,root_for(layout,deployment))?.into_iter().next().ok_or("Missing ranked method".into())
}

fn initial_anchor(m:&mut Memory, from:&str)->Result<AnchorSubject,String> {
    let evidence=observation("original-normal-a",from,A,Some(NORMAL),10,true,
        EvidenceSource::VerifiedToolResult,"original-origin","original-ref");
    m.record_contextual_evidence(evidence.record)?;
    let subject=AnchorSubject::Relation {from:from.into(),to:A.into()};
    m.register_significance_anchor(AnchorRegistration {
        subject:subject.clone(),policy:AnchorPolicy {
            strategy:AnchorStrategy::Continuous{initial_strength:0.9},
            release_threshold:0.30,restore_threshold:0.75,minimum_reviews:2,
        },evidence:AnchorEvidence::Contextual{id:"original-normal-a".into()},
        created_at_unix_ms:10,reason:"Original fixture method A applied in normal deployment".into(),
    })?;
    Ok(subject)
}

#[derive(Clone,Debug,PartialEq,Serialize)]
struct ReviewObservation {
    assessed: Assessment, accepted: bool, calls: usize, relation_before:f32, relation_after:f32,
}

// Execute two actual Stage 17 reservations; each receipt is synthetic. The
// known applicable method is used only by the external fixture producer.
fn verify(m:&mut Memory,from:&str,to:&str,deployment:&str,fixture_truth:&str,
    session:&str,base:i64,subject:&AnchorSubject,persist:bool)->Result<ReviewObservation,String>
{
    let prior=relation_weight(m,from,to).ok_or("Missing relation")?;
    let offers=[offer(0),offer(1)];
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest {
        id:session.into(),question:format!("Does {to} apply in {deployment}?"),
        need:InformationNeed::ContradictoryEvidence,anchor_id:Some(from.into()),
        query_vector:vec![1.,0.],max_depth:1,batch_size:1,max_attempts:2,max_age_ms:Some(100),
        max_estimated_cost_units:3,max_estimated_latency_ms:20,
        profile:SelectionProfile::LowerEstimatedCost,
    })?;
    let mut obs=Vec::new();
    for i in 0..2 {
        let a=m.adaptive_acquisition_advance(session,&offers)?.committed_attempt
            .ok_or("Missing adversarial verifier request")?;
        require(matches!(a.outcome,AttemptOutcome::AwaitingExternalResult),"Expected verifier reservation")?;
        if persist && i==0 { checkpoint(m)?; }
        require(m.adaptive_acquisition_advance(session,&offers)?.committed_attempt.is_none(),
            "Duplicated pending request")?;
        let at=base+5+i as i64;
        let o=observation(&format!("{session}-{i}"),from,to,Some(deployment),at,
            to==fixture_truth,EvidenceSource::VerifiedToolResult,
            &format!("{session}-origin-{i}"),&format!("{session}-receipt-{i}"));
        m.adaptive_acquisition_record_result(session,a.number,ExternalResult {
            outcome:ExternalOutcome::Found,reference:o.record.reference.clone(),
            observed_at_unix_ms:Some(o.record.observed_at_unix_ms),received_at_unix_ms:at,new_query_vector:None,
        })?;
        m.record_contextual_evidence(o.record.clone())?;
        obs.push(o);
    }
    let at=base+10;
    require(m.adaptive_acquisition_plan(session,&offers)?.status==SelectionStatus::BudgetExhausted,
        "Verification budget not enforced")?;
    let assessed=strict_assess(m,&obs,from,to,deployment,base,at)?;
    let closure=if assessed==Assessment::Unresolved {AcquisitionClosure::Unresolved}
        else {AcquisitionClosure::ContextSufficient};
    m.adaptive_acquisition_close(session,ClosureRecord{reason:closure,assessed_at_unix_ms:at})?;
    if let Some(event)=match assessed {
        Assessment::Applicable=>Some(RelationEvent::Reinforce{delta:0.25}),
        Assessment::Inapplicable=>Some(RelationEvent::ReviewDecay{rate:0.5}),
        Assessment::Unresolved=>None,
    } {
        m.apply_relation_event(from,to,event)?;
        // The shared layout deliberately has no scope-specific anchor; the same
        // relation and its significance are changed by either deployment.
        if *subject==(AnchorSubject::Relation{from:from.into(),to:to.into()}) {
            let weight=relation_weight(m,from,to);
            m.review_significance_anchor(AnchorReview {
                id:format!("anchor-{session}"),subject:subject.clone(),
                evidence:AnchorEvidence::Contextual{id:obs[0].record.id.clone()},
                reviewed_at_unix_ms:at,
                assessment:if assessed==Assessment::Applicable {AnchorAssessment::Reaffirm}
                    else {AnchorAssessment::Relativize},
                target:Some(if assessed==Assessment::Applicable {1.0} else {0.0}),
                reason:"Explicit scoped corroborated fixture observations".into(),
            })?;
            require(weight==relation_weight(m,from,to),"Continuous significance duplicated weight mutation")?;
        }
    }
    Ok(ReviewObservation {
        assessed,accepted:assessed!=Assessment::Unresolved,calls:2,relation_before:prior,
        relation_after:relation_weight(m,from,to).ok_or("Missing reviewed relation")?,
    })
}

#[derive(Debug,PartialEq,Serialize)]
struct Epoch {
    year:u32,deployment:String,applicable_method:String,
    normal_truth:String,restricted_truth:String,initial_top:String,final_top:String,
    first_correct_round:Option<usize>,other_scope_known:bool,other_scope_correct_before:bool,
    other_scope_correct_after:bool,other_scope_weight_preserved:bool,
    anchor_start_active:bool,anchor_final_active:bool,anchor_final_strength:f32,
    first_anchor_release:Option<usize>,first_anchor_restore:Option<usize>,
    correct_verified_rounds:usize,unresolved_candidates:usize,calls:usize,
}
#[derive(Debug,PartialEq,Serialize)]
struct Timeline {
    layout:Layout,inertia:f32,epochs:Vec<Epoch>,original_evidence_preserved:bool,
    historic_cutoff_count:usize,total_records:usize,normal_mixed:bool,
    final_sha256:String,
}
fn timeline(layout:Layout,inertia:f32,persist:bool)->Result<Timeline,String> {
    let mut m=fixture(layout==Layout::SharedRelation,inertia)?;
    let subject=initial_anchor(&mut m,root_for(layout,NORMAL))?;
    let historic=m.contextual_evidence["original-normal-a"].clone();
    let mut epochs=Vec::new();
    let mut learned=BTreeSet::<String>::new();
    // Two different contexts coexist under the SAME interface version. The
    // normal deployment itself changes at year 10 and changes back at year 20.
    for (epoch,(year,deployment,normal_truth,restricted_truth)) in [
        (0,NORMAL,A,B),(5,RESTRICTED,A,B),(10,NORMAL,B,B),
        (20,NORMAL,A,B),(30,RESTRICTED,A,B),
    ].into_iter().enumerate() {
        let truth=if deployment==NORMAL {normal_truth} else {restricted_truth};
        let other=if deployment==NORMAL {RESTRICTED} else {NORMAL};
        let other_truth=if other==NORMAL {normal_truth} else {restricted_truth};
        let from=root_for(layout,deployment);
        let other_root=root_for(layout,other);
        let initial_top=top(&m,layout,deployment)?;
        let other_before=top(&m,layout,other)?==other_truth;
        let other_weights=[relation_weight(&m,other_root,A),relation_weight(&m,other_root,B)];
        let anchor_start=m.significance_anchor(&subject).ok_or("Missing significance anchor")?.active;
        let mut first_rank=if initial_top==truth {Some(0)} else {None};
        let mut first_release=None;
        let mut first_restore=None;
        let mut previous_active=anchor_start;
        let mut correct_verified_rounds=0;
        let mut unresolved_candidates=0;
        let mut calls=0;
        for round in 1..=EPOCH_ROUNDS {
            let queue=rank(&m,from)?; // dynamically rerank every round
            require(queue.len()==2,"Both candidate methods must be in review scope")?;
            let mut accepted=Vec::new();
            for (ordinal,to) in queue.iter().enumerate() {
                let session=format!("epoch-{epoch}-round-{round}-candidate-{ordinal}");
                let base=year as i64*YEAR+round as i64*DAY+ordinal as i64*1000;
                let r=verify(&mut m,from,to,deployment,truth,&session,base,&subject,
                    persist&&round==1&&ordinal==0)?;
                calls+=r.calls;
                if !r.accepted { unresolved_candidates+=1; }
                if r.assessed==Assessment::Applicable {accepted.push(to.as_str());}
            }
            if accepted==vec![truth] { correct_verified_rounds+=1; }
            if first_rank.is_none()&&top(&m,layout,deployment)?==truth {first_rank=Some(round);}
            let active=m.significance_anchor(&subject).ok_or("Missing significance anchor")?.active;
            if previous_active&&!active&&first_release.is_none(){first_release=Some(round);}
            if !previous_active&&active&&first_restore.is_none(){first_restore=Some(round);}
            previous_active=active;
        }
        let a=m.significance_anchor(&subject).ok_or("Missing significance anchor")?;
        let other_after=top(&m,layout,other)?==other_truth;
        let other_scope_weight_preserved=other_weights==[relation_weight(&m,other_root,A),relation_weight(&m,other_root,B)];
        epochs.push(Epoch {
            year,deployment:deployment.into(),applicable_method:truth.into(),
            normal_truth:normal_truth.into(),restricted_truth:restricted_truth.into(),
            initial_top,final_top:top(&m,layout,deployment)?,first_correct_round:first_rank,
            other_scope_known:learned.contains(other),other_scope_correct_before:other_before,
            other_scope_correct_after:other_after,other_scope_weight_preserved,
            anchor_start_active:anchor_start,anchor_final_active:a.active,
            anchor_final_strength:a.strength.ok_or("Missing continuous anchor strength")?,
            first_anchor_release:first_release,first_anchor_restore:first_restore,
            correct_verified_rounds,unresolved_candidates,calls,
        });
        learned.insert(deployment.into());
        if persist {checkpoint(&mut m)?;}
    }
    let original_evidence_preserved=m.contextual_evidence.get("original-normal-a")==Some(&historic);
    require(original_evidence_preserved,"Original applicability observation changed")?;
    let historical=m.contextual_evidence_as_of(10);
    require(historical==vec![historic],"Historical cutoff admitted future evidence")?;
    let r=m.reflect_contextual_as_of(root_for(layout,NORMAL),A,"deployment",30*YEAR+20*DAY)?;
    require(!r.evidence_quality.independence_established,"Engine claimed proof of independence")?;
    let normal_mixed=r.mixed_context_values.contains(&NORMAL.to_string());
    let bytes=serde_json::to_vec(&m).map_err(|e|e.to_string())?;
    let final_sha256=format!("{:x}",Sha256::digest(&bytes));
    Ok(Timeline{layout,inertia,epochs,original_evidence_preserved,historic_cutoff_count:historical.len(),
        total_records:m.contextual_evidence.len(),normal_mixed,final_sha256})
}

pub(super) fn run_cli()->Result<(),Box<dyn std::error::Error>> {
    let mut challenges=Vec::new();
    for &mode in CHALLENGES {challenges.push(challenge(mode)?);}
    let mut timelines=Vec::new();
    for &inertia in INERTIAS {
        for layout in [Layout::SharedRelation,Layout::ScopedRelation] {
            eprintln!("Adversarial timeline: {layout:?}, inertia {inertia}");
            let continuous=timeline(layout,inertia,false)?;
            let resumed=timeline(layout,inertia,true)?;
            require(continuous==resumed,"Adversarial timeline changed after reload")?;
            timelines.push(resumed);
        }
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.lab.adversarial.v1","scope":"synthetic provenance and explicit scoped host policy, actual TME APIs",
        "resume_matches_continuous":true,"challenges":challenges,"timelines":timelines,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_host_policy_blocks_known_scope_and_cross_review_replay_defects() {
        for mode in [Challenge::WrongDeployment,Challenge::MissingDeployment,
            Challenge::PriorReceiptReplay,Challenge::PriorOriginReplay] {
            let r=challenge(mode).unwrap();
            assert_eq!(r.phase7_decision,Assessment::Applicable);
            assert_eq!(r.strict_decision,Assessment::Unresolved);
        }
    }
    #[test]
    fn challenge_controls_and_unobservable_provenance_limits() {
        for &mode in CHALLENGES {
            let r=challenge(mode).unwrap();
            if matches!(mode,Challenge::LateDependency|Challenge::HiddenCorrelation) {
                // Both are intentionally unsolved at the original cutoff.
                assert_eq!(r.strict_decision,Assessment::Applicable);
            } else {
                assert_eq!(r.strict_decision,r.fixture_valid_assessment);
            }
            assert!(r.original_records_preserved && r.state_reload_matches);
        }
        let r=challenge(Challenge::LateDependency).unwrap();
        assert_eq!(r.historical_decision_after_discovery,Some(Assessment::Applicable));
        assert_eq!(r.decision_after_new_provenance,Some(Assessment::Unresolved));
        assert_eq!(r.prior_weight_change_not_rolled_back,Some(true));
    }
    #[test]
    fn scoped_context_prevents_interference_and_can_restore_anchor() {
        let shared=timeline(Layout::SharedRelation,0.55,false).unwrap();
        let scoped=timeline(Layout::ScopedRelation,0.55,true).unwrap();
        assert!(shared.epochs.iter().any(|e|e.other_scope_known&&e.other_scope_correct_before&&!e.other_scope_correct_after));
        assert!(scoped.epochs.iter().all(|e|e.other_scope_weight_preserved));
        assert!(!scoped.epochs[2].anchor_final_active && scoped.epochs[3].anchor_final_active);
        assert!(scoped.epochs.iter().all(|e|e.final_top==e.applicable_method&&e.correct_verified_rounds==EPOCH_ROUNDS));
        assert!(scoped.original_evidence_preserved && scoped.normal_mixed);
    }
}
