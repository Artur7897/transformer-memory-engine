//! Phase 10: controlled knowledge-loss and false-learning recovery.
//! No production deletion, real execution, network or wallet activity.
use super::*;
use sha2::{Digest, Sha256};
use transformer_memory_engine::{
    adaptive_dynamics::AdaptivePolicy,
    anchor_lifecycle::{AnchorAssessment, AnchorEvidence, AnchorPolicy, AnchorRegistration,
        AnchorReview, AnchorStrategy, AnchorSubject},
    experience_context::{EpistemicPerspective as P, ExperienceInput, ExperienceQuery,
        Participation, SessionEnd, SourceKind},
    memory_event_pipeline::RecallPolicy,
    retention::{RecallOutcome, RetentionEvent},
    retention_dynamics::RetentionPolicy,
    text_ingestion::{TextDocument, TextSegment},
    token_architecture::TokenInertia,
};

const YEAR: i64 = 365 * DAY;
const ROOT: &str = "recovery-task";
const OLD: &str = "original-procedure";
const WRONG: &str = "misleading-procedure";
const NEW: &str = "reacquired-procedure";
const OTHER: &str = "unrelated-task";
const ROUNDS: usize = 16;
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Profile { name: &'static str, relation: f32, memory: f32 }
const PROFILES: &[Profile] = &[
    Profile{name:"responsive",relation:0.2,memory:0.2},
    Profile{name:"reference",relation:0.55,memory:0.55},
    Profile{name:"resistant",relation:0.9,memory:0.9},
    Profile{name:"split",relation:0.2,memory:0.9},
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
enum Fault { DeletedKnowledge, FalseLearning }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
enum Sources { Available, Delayed, Denied }

// An actual deterministic sandbox calculation, not a real machine action.
// The host sends a recalled instruction, not the expected answer.
// The external fixture checks the resulting value (target 10).
fn sandbox(code: &str) -> Option<i32> {
    match code { "ADD 7" => Some(3+7), "ADD 2" => Some(3+2), _=>None }
}
fn success(code:&str)->bool {sandbox(code)==Some(10)}
fn instruction<'a>(m:&'a Memory,id:&str)->Result<&'a str,String> {
    m.text_memories.get(id).map(|t|t.text.as_str()).ok_or("Missing instruction text".into())
}
fn ranked(m:&Memory)->Result<String,String> {
    m.learning_b_semantic_preview(ROOT,&[1.,0.],1,2)?.candidates.into_iter()
        .next().map(|r|r.token_id).ok_or("Missing candidate".into())
}
fn probe(m:&Memory)->Result<bool,String> { Ok(success(instruction(m,&ranked(m)?)?)) }

fn document(id:&str, text:&str, source:&str, vector:Vec<f32>)->TextDocument {
    TextDocument {anchor_id:format!("doc-{id}"),title:"Sandbox observation".into(),
        anchor_vector:vec![0.,1.],source:source.into(),
        segments:vec![TextSegment{id:id.into(),text:text.into(),vector}]}
}
fn event(m:&mut Memory,id:&str,at:i64,text:&str,read:bool,source:&str,related:&[&str])->Result<(),String> {
    let session=format!("session-{id}");
    let model=if at<10*YEAR {"fixture-model-a"} else {"fixture-model-b"};
    m.begin_runtime_session(&session,"fixture-recovery-runtime",Some(model),at-2)?;
    m.confirm_runtime_session(&session,at)?;
    m.ingest_experience(ExperienceInput {
        id:id.into(),token_id:id.into(),episode_id:"recovery-lab".into(),session_id:session.clone(),
        perspective:if read {P::Read} else {P::Experienced},
        participation:if read {Participation::Recipient} else {Participation::Actor},
        source_kind:if read {SourceKind::Document} else {SourceKind::RuntimeAction},
        source_reference:source.into(),informant:None,event_at_unix_ms:if read {None} else {Some(at-2)},
        observed_at_unix_ms:at-1,available_at_unix_ms:at,recorded_at_unix_ms:at,
        confidence:None,cues:vec![],related_experience_ids:related.iter().map(|s|(*s).into()).collect(),
        creative_process:None,
    },&document(id,text,source,if read {vec![1.,0.]} else {vec![0.,1.]}))?;
    m.end_runtime_session(&session,SessionEnd::Clean)?;
    Ok(())
}
fn tune(m:&mut Memory,id:&str,p:Profile)->Result<(),String> {
    m.set_token_dynamics(id,0.65,0.65)?;
    m.set_retention_estimate(id,0.65)?;
    m.set_token_inertia(id,TokenInertia{activation:p.memory,stability:p.memory,retention:p.memory})?;
    m.set_relation_inertia(ROOT,id,p.relation)
}
fn fixture(p:Profile)->Result<Memory,String> {
    let mut m=Memory::new();
    for id in [ROOT,OTHER,"unrelated-answer"] {
        m.insert(StateToken{id:id.into(),vector:vec![0.,1.]})?;
    }
    for (id,text,w) in [(OLD,"ADD 7",0.9),(WRONG,"ADD 2",0.3)] {
        m.ingest_text(&document(id,text,&format!("fixture:initial/{id}"),vec![1.,0.]))?;
        m.reinforce(ROOT,id,w)?;
        tune(&mut m,id,p)?;
    }
    m.reinforce(OTHER,"unrelated-answer",0.72)?;
    require(probe(&m)?,"Initial sandbox execution failed")?;
    // Generic outcome is preserved, without retaining a duplicate of the
    // actionable procedure. The ordinary knowledge document is not an
    // autobiographical record and is not referenced by any evidence ledger.
    event(&mut m,"original-success",100,"Initial task succeeded; procedure details not logged.",
        false,"fixture:initial-success",&[])?;
    Ok(m)
}

// LAB ONLY: inject complete loss of the ordinary document and its incident
// links. There is no general production forget/delete commit in this revision.
// Refuse to use this on experience, evidence, retention or skill records;
// this tightly scoped fixture is created above, never loaded from a user file.
fn inject_loss(m:&mut Memory)->Result<(),String> {
    let ids=[OLD.to_string(),format!("doc-{OLD}")];
    for id in &ids {
        require(m.experiences_for_token(id).is_empty() && m.retention_events_for(id).is_none()
            && !m.contextual_evidence.values().any(|e|e.from==*id||e.to==*id),
            "Fixture knowledge unexpectedly has history references")?;
    }
    let edges:Vec<String>=m.relations.iter().filter(|(_,r)|ids.contains(&r.from)||ids.contains(&r.to))
        .map(|(k,_)|k.clone()).collect();
    for key in edges {m.relations.remove(&key);m.relation_inertia.remove(&key);}
    for id in &ids {
        m.states.remove(id);m.text_memories.remove(id);m.token_kinds.remove(id);
        m.token_inertia.remove(id);m.token_dynamics.remove(id);m.retention_estimates.remove(id);
        m.anchor_tokens.remove(id);
    }
    m.validate_state_metadata()?;
    m.validate_retention_history()?;
    require(!m.states.contains_key(OLD) && !m.text_memories.values().any(|t|t.text=="ADD 7"),
        "Correct executable instruction remains in memory after loss")?;
    require(m.attention(&[1.,0.],m.states.len()).iter().all(|(id,_)|id!=OLD),
        "Deleted token still participates in global retrieval")?;
    Ok(())
}

// Actual evidence records and host assessment, with false positive/negative
// outcomes during the corruption interval and evaluated sandbox results during
// recovery. Origins are fixture labels; no claim of authenticated independence.
fn observe_pair(m:&mut Memory,id:&str,candidate:&str,at:i64,applies:bool)->Result<Assessment,String> {
    let mut obs=Vec::new();
    for i in 0..2 {
        let o=Observation{record:record(&format!("{id}-{i}"),ROOT,candidate,VERSION,at+i,
            applies,format!("fixture:{id}:receipt:{i}"),EvidenceSource::VerifiedToolResult),
            origin:format!("{id}:origin:{i}")};
        m.record_contextual_evidence(o.record.clone())?;
        obs.push(o);
    }
    assess(m,&obs,ROOT,candidate,VERSION,at+3)
}
fn apply(m:&mut Memory,id:&str,assessment:Assessment)->Result<(),String> {
    if let Some(e)=match assessment {
        Assessment::Applicable=>Some(RelationEvent::Reinforce{delta:0.25}),
        Assessment::Inapplicable=>Some(RelationEvent::ReviewDecay{rate:0.5}),
        Assessment::Unresolved=>None,
    } {m.apply_relation_event(ROOT,id,e)?;}
    Ok(())
}
fn wrong_anchor()->AnchorSubject {AnchorSubject::Relation{from:ROOT.into(),to:WRONG.into()}}
fn corrupt(m:&mut Memory)->Result<(),String> {
    for round in 0..24 {
        let at=YEAR+(round as i64)*30*DAY;
        for (i,(id,applies)) in [(WRONG,true),(OLD,false)].into_iter().enumerate() {
            let a=observe_pair(m,&format!("false-{round}-{i}"),id,at+i as i64*100,applies)?;
            apply(m,id,a)?;
        }
        if round==0 {
            m.register_significance_anchor(AnchorRegistration {
                subject:wrong_anchor(),policy:AnchorPolicy{
                    strategy:AnchorStrategy::Continuous{initial_strength:0.9},
                    release_threshold:0.3,restore_threshold:0.75,minimum_reviews:2},
                evidence:AnchorEvidence::Contextual{id:"false-0-0-0".into()},
                created_at_unix_ms:at+10,reason:"Initially trusted but false fixture evidence".into(),
            })?;
        }
    }
    require(!probe(m)?,"False-learning fixture did not produce wrong top rank")
}

fn content(m:&Memory)->Value {
    serde_json::json!({"states":m.states,"text":m.text_memories,"relations":m.relations})
}
fn reacquire(m:&mut Memory,session:&str,at:i64,available:bool,persist:bool)->Result<Option<(String,String)>,String> {
    let before=content(m);
    let offers=[offer(0),offer(1)];
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest{
        id:session.into(),question:"Recover the current sandbox operation".into(),
        need:InformationNeed::ContradictoryEvidence,anchor_id:Some(ROOT.into()),
        query_vector:vec![1.,0.],max_depth:1,batch_size:1,max_attempts:2,max_age_ms:Some(100),
        max_estimated_cost_units:3,max_estimated_latency_ms:20,profile:SelectionProfile::LowerEstimatedCost,
    })?;
    let mut verified=Vec::new();
    for i in 0..2 {
        let a=m.adaptive_acquisition_advance(session,&offers)?.committed_attempt
            .ok_or("Missing acquisition reservation")?;
        require(matches!(a.outcome,AttemptOutcome::AwaitingExternalResult),"Expected external reservation")?;
        if persist&&i==0 {checkpoint(m)?;}
        require(m.adaptive_acquisition_advance(session,&offers)?.committed_attempt.is_none(),
            "Duplicated pending request")?;
        let reference=format!("fixture:{session}:source:{i}");
        // Fixture document content comes from the external catalog, not old
        // memory or a snapshot of the deleted document. Both source IDs are
        // distinct and the sandbox evaluates the returned instruction.
        let returned=available.then_some("ADD 7");
        m.adaptive_acquisition_record_result(session,a.number,ExternalResult {
            outcome:if returned.is_some(){ExternalOutcome::Found}else{ExternalOutcome::Unauthorized},
            reference:reference.clone(),observed_at_unix_ms:returned.map(|_|at+i as i64),
            received_at_unix_ms:at+i as i64+1,new_query_vector:None,
        })?;
        if let Some(code)=returned { if success(code) {verified.push((code.to_string(),reference));} }
    }
    let accepted=verified.len()==2&&verified[0].0==verified[1].0&&verified[0].1!=verified[1].1;
    if !accepted {
        require(m.adaptive_acquisition_close(session,ClosureRecord{
            reason:AcquisitionClosure::ContextSufficient,assessed_at_unix_ms:at+5}).is_err(),
            "Unavailable sources unexpectedly sufficient")?;
    }
    m.adaptive_acquisition_close(session,ClosureRecord{
        reason:if accepted{AcquisitionClosure::ContextSufficient}else{AcquisitionClosure::Unresolved},
        assessed_at_unix_ms:at+5})?;
    require(before==content(m),"Acquisition mutated content without explicit admission")?;
    Ok(if accepted {verified.into_iter().next()} else {None})
}

#[derive(Debug,PartialEq,Serialize)]
struct ReviewRound { round:usize, top:String, sandbox_correct:bool,
    correct_weight:f32, wrong_weight:f32, correct_retention:f32, wrong_anchor_active:Option<bool> }
#[derive(Debug,PartialEq,Serialize)]
struct ResultRow {
    fault:Fault,sources:Sources,profile:Profile,loss_confirmed:bool,
    failure_result:i32,first_verified_year:Option<u32>,first_correct_round:Option<usize>,
    acquisition_requests:usize,denied_years:usize,unverified_content_unchanged:bool,
    read_admitted:bool,read_not_experience:bool,recall_without_external_at_year_30:bool,
    final_practice_attempted:bool,final_practice_success:bool,unrelated_preserved:bool,
    original_history_preserved:bool,false_evidence_preserved:bool,failure_preserved:bool,
    earlier_failure_cutoff_preserved:bool,wrong_anchor_released:Option<bool>,
    trace:Vec<ReviewRound>,serialized_bytes:usize,final_sha256:String,
}
fn experience_snapshot(m:&Memory,id:&str,at:i64)->Result<Value,String> {
    let r=m.experience_query(&ExperienceQuery{token_id:Some(id.into()),episode_id:None,perspective:None,
        channel:None,feature:None,cutoff_unix_ms:at,limit:10})?;
    require(r.total==1,"Expected exactly one historical experience")?;
    let e=&r.results[0];
    Ok(serde_json::json!({"entry":e.experience,"text":e.text,"runtime":e.runtime_id,"model":e.model_id}))
}
fn recall(m:&mut Memory,id:&str,round:usize,at:i64,passed:bool)->Result<(),String> {
    m.apply_recall(RetentionEvent{id:format!("recovery-recall-{round}"),token_id:id.into(),
        attempted_at_unix_ms:at,outcome:if passed{RecallOutcome::Success}else{RecallOutcome::Failure},
        reference:format!("fixture:unguided-probe:{round}")},RecallPolicy {
        retention:RetentionPolicy{minimum_gap_ms:DAY,adjustment_rate:0.35},
        activation:AdaptivePolicy{use_gain:0.4,review_decay:0.2},
    })?;
    Ok(())
}
fn run(fault:Fault,sources:Sources,p:Profile,persist:bool)->Result<ResultRow,String> {
    let mut m=fixture(p)?;
    let history=experience_snapshot(&m,"original-success",100)?;
    let other=relation_weight(&m,OTHER,"unrelated-answer");
    if fault==Fault::FalseLearning {corrupt(&mut m)?;} else {inject_loss(&mut m)?;}
    let loss_confirmed=!m.states.contains_key(OLD);
    let false_history=m.contextual_evidence.clone();
    if persist {checkpoint(&mut m)?;}
    let failed_code=instruction(&m,&ranked(&m)?)?.to_owned();
    let failure_result=sandbox(&failed_code).ok_or("Unknown fixture instruction")?;
    require(failure_result!=10,"Fault scenario should fail initial task")?;
    let fault_at=5*YEAR;
    event(&mut m,"failed-operation",fault_at,&format!("Expected 10; obtained {failure_result}. Operation failed."),
        false,"fixture:failed-operation",&["original-success"])?;
    let failure=experience_snapshot(&m,"failed-operation",fault_at)?;
    let initial_weights=[relation_weight(&m,ROOT,OLD),relation_weight(&m,ROOT,WRONG)];
    let mut unverified_content_unchanged=true;
    let mut first_verified_year=None;
    let mut acquisition_requests=0;
    let mut denied_years=0;
    let mut read_admitted=false;
    let mut read_not_experience=false;
    let mut correct_id=OLD;
    let mut trace=Vec::new();
    let mut first_correct_round=None;
    for year in [5,6,8] {
        let at=year as i64*YEAR+1000;
        let available=sources==Sources::Available||(sources==Sources::Delayed&&year>=8);
        let id=format!("acquire-{year}");
        let verified=reacquire(&mut m,&id,at,available,persist)?;
        acquisition_requests+=2;
        if let Some((code,reference))=verified {
            first_verified_year=Some(year);
            event(&mut m,NEW,at+10,&code,true,&reference,&["failed-operation"])?;
            read_admitted=true;
            let entries=m.experiences_for_token(NEW);
            read_not_experience=entries.len()==1&&!entries[0].input.is_autobiographical();
            if loss_confirmed {
                m.begin_runtime_session("admission-link","fixture-recovery-runtime",Some("fixture-model-a"),at+20)?;
                m.confirm_runtime_session("admission-link",at+20)?;
                m.connect_experience(ROOT,NEW,0.25)?;
                m.end_runtime_session("admission-link",SessionEnd::Clean)?;
                tune(&mut m,NEW,p)?;
                correct_id=NEW;
            }
            // Fresh evaluated sandbox probes, not a forced target weight.
            // Every correction uses actual relation dynamics and fresh records.
            for round in 1..=ROUNDS {
                let t=at+round as i64*DAY;
                for (i,candidate) in [correct_id,WRONG].into_iter().enumerate() {
                    let evaluated=success(instruction(&m,candidate)?);
                    let refid=format!("review-{round}-{i}");
                    let assessed=observe_pair(&mut m,&refid,candidate,t+i as i64*100,evaluated)?;
                    apply(&mut m,candidate,assessed)?;
                    if candidate==WRONG && fault==Fault::FalseLearning && assessed==Assessment::Inapplicable {
                        m.review_significance_anchor(AnchorReview{
                            id:format!("relativize-{round}"),subject:wrong_anchor(),
                            evidence:AnchorEvidence::Contextual{id:format!("{refid}-0")},
                            reviewed_at_unix_ms:t+200,assessment:AnchorAssessment::Relativize,
                            target:Some(0.),reason:"Fresh sandbox evidence disproves prior claim".into(),
                        })?;
                    }
                }
                let top=ranked(&m)?;
                let passed=success(instruction(&m,&top)?);
                if passed&&first_correct_round.is_none(){first_correct_round=Some(round);}
                // A failed answer is a recall test of the requested correct
                // procedure, not a claim that the wrong text itself was forgotten.
                recall(&mut m,correct_id,round,t+300,passed)?;
                trace.push(ReviewRound{round,top,sandbox_correct:passed,
                    correct_weight:relation_weight(&m,ROOT,correct_id).ok_or("Missing correct link")?,
                    wrong_weight:relation_weight(&m,ROOT,WRONG).ok_or("Missing wrong link")?,
                    correct_retention:m.retention_estimate(correct_id).ok_or("Missing retention")?,
                    wrong_anchor_active:m.significance_anchor(&wrong_anchor()).map(|a|a.active)});
                if persist&&round==8 {checkpoint(&mut m)?;}
            }
            break;
        } else {
            denied_years+=1;
            unverified_content_unchanged &= initial_weights==[relation_weight(&m,ROOT,OLD),relation_weight(&m,ROOT,WRONG)]
                && !m.states.contains_key(NEW);
            if persist {checkpoint(&mut m)?;}
        }
    }
    let recalled=probe(&m)?;
    // No action retry without verification. The final unguided sandbox
    // practice reads the retrieved token only, not the external catalog.
    let final_practice_attempted=first_verified_year.is_some();
    let final_practice_success=final_practice_attempted&&recalled;
    if final_practice_attempted {
        event(&mut m,"final-practice",30*YEAR,
            if recalled {"Unguided sandbox practice succeeded."} else {"Unguided sandbox practice failed."},
            false,"fixture:final-practice",&["failed-operation",NEW])?;
        recall(&mut m,correct_id,ROUNDS+1,30*YEAR+1,recalled)?;
    }
    m.validate_state_metadata()?;
    m.validate_retention_history()?;
    m.validate_evidence_graph()?;
    if persist {checkpoint(&mut m)?;}
    let false_evidence_preserved=false_history.iter().all(|(id,r)|m.contextual_evidence.get(id)==Some(r));
    let failure_preserved=experience_snapshot(&m,"failed-operation",30*YEAR)?==failure;
    let earlier_failure_cutoff_preserved=experience_snapshot(&m,"failed-operation",fault_at)?==failure;
    let original_history_preserved=experience_snapshot(&m,"original-success",30*YEAR)?==history;
    let unrelated_preserved=relation_weight(&m,OTHER,"unrelated-answer")==other;
    require(unrelated_preserved&&original_history_preserved&&false_evidence_preserved&&failure_preserved
        &&earlier_failure_cutoff_preserved&&unverified_content_unchanged,"Recovery damaged preserved state")?;
    let bytes=serde_json::to_vec(&m).map_err(|e|e.to_string())?;
    Ok(ResultRow{fault,sources,profile:p,loss_confirmed,failure_result,first_verified_year,
        first_correct_round,acquisition_requests,denied_years,unverified_content_unchanged,
        read_admitted,read_not_experience,recall_without_external_at_year_30:recalled,
        final_practice_attempted,final_practice_success,unrelated_preserved,original_history_preserved,
        false_evidence_preserved,failure_preserved,earlier_failure_cutoff_preserved,
        wrong_anchor_released:m.significance_anchor(&wrong_anchor()).map(|a|!a.active),
        trace,serialized_bytes:bytes.len(),final_sha256:format!("{:x}",Sha256::digest(&bytes))})
}
pub(super) fn run_cli()->Result<(),Box<dyn std::error::Error>> {
    let mut rows=Vec::new();
    for &p in PROFILES {
        for fault in [Fault::DeletedKnowledge,Fault::FalseLearning] {
            for sources in [Sources::Available,Sources::Delayed,Sources::Denied] {
                eprintln!("Recovery: {} {fault:?} {sources:?}",p.name);
                let a=run(fault,sources,p,false)?;
                let b=run(fault,sources,p,true)?;
                require(a==b,"Recovery replay changed after save/reload")?;
                rows.push(b);
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.lab.recovery.v1","resume_matches_continuous":true,"rows":rows
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleted_instruction_is_absent_and_recovery_creates_new_read_record() {
        let r=run(Fault::DeletedKnowledge,Sources::Available,PROFILES[1],true).unwrap();
        assert!(r.loss_confirmed&&r.read_admitted&&r.read_not_experience);
        assert!(r.final_practice_success&&r.original_history_preserved&&r.failure_preserved);
    }
    #[test]
    fn denied_sources_cannot_magically_reconstruct_deleted_knowledge() {
        let r=run(Fault::DeletedKnowledge,Sources::Denied,PROFILES[0],true).unwrap();
        assert!(r.loss_confirmed&&r.unverified_content_unchanged&&!r.read_admitted);
        assert!(!r.final_practice_attempted&&!r.recall_without_external_at_year_30);
        assert_eq!(r.first_verified_year,None);
    }
    #[test]
    fn false_learning_recovers_after_delayed_evidence_without_rewriting_history() {
        let r=run(Fault::FalseLearning,Sources::Delayed,PROFILES[1],true).unwrap();
        assert_eq!(r.first_verified_year,Some(8));
        assert!(r.final_practice_success&&r.false_evidence_preserved&&r.failure_preserved);
        assert_eq!(r.wrong_anchor_released,Some(true));
    }
}
