use transformer_memory_engine::{
    Memory, StateToken, lifecycle::TmePhase,
    experience::EvidenceSource,
    maintenance::MaintenanceFindingKind,
    sleep_cycle::{SleepTarget, SleepStepReport}, state_container,
    anchor_lifecycle::{AnchorRegistration, AnchorEvidence, AnchorPolicy, AnchorStrategy, AnchorSubject},
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    text_ingestion::{TextDocument, TextSegment},
};
use std::collections::BTreeMap;

fn token(id:&str)->SleepTarget { SleepTarget::Token{id:id.into()} }
fn fixture(ids:&[&str])->Memory {
    let mut m=Memory::new();
    for &id in ids { m.insert(StateToken{id:id.into(),vector:vec![1.,0.]}).unwrap(); }
    m.enable_sleep_cycle().unwrap();
    m
}
fn begin(m:&mut Memory) {
    if m.lifecycle.phase==TmePhase::Active {m.lifecycle_enter_standby(0).unwrap();}
    m.lifecycle_begin_sleep(true).unwrap();
}
fn complete(m:&mut Memory)->SleepStepReport {
    let r=m.sleep_cycle_step(1024).unwrap();
    assert!(r.cycle_completed);
    r
}

#[test]
fn enabled_cycle_needs_idle_phase_and_positive_bounded_budget() {
    let mut m=fixture(&["a","b"]);
    assert!(m.sleep_cycle_step(1).is_err());
    assert!(m.lifecycle_enter_standby(1).is_err());
    m.lifecycle_enter_standby(0).unwrap();
    assert!(m.lifecycle_begin_sleep(false).is_err());
    begin(&mut m);
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.sleep_cycle_step(0).is_err());
    assert!(m.sleep_cycle_step(1025).is_err());
    assert!(m.lifecycle_finish_sleep().is_err());
    assert!(m.lifecycle_sleep_assess(1).is_err());
    assert!(m.disable_sleep_cycle().is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    assert_eq!(m.sleep_cycle_step(1).unwrap().inspected,vec![token("a")]);
    m.pause_sleep_cycle().unwrap();
    assert_eq!(m.lifecycle.phase,TmePhase::Standby);
    assert!(m.sleep_cycle_step(1).is_err());
    begin(&mut m);
    assert_eq!(complete(&mut m).inspected,vec![token("b")]);
    assert!(m.lifecycle.pending_maintenance);
}

#[test]
fn cycle_snapshot_has_fair_progress_when_active_ingestion_adds_new_items() {
    let mut m=fixture(&["b","d","f"]);
    begin(&mut m);
    assert_eq!(m.sleep_cycle_step(1).unwrap().inspected,vec![token("b")]);
    m.lifecycle_wake();
    for id in ["a","z"] {m.insert(StateToken{id:id.into(),vector:vec![1.,0.]}).unwrap();}
    begin(&mut m);
    let r=complete(&mut m);
    assert_eq!(r.inspected,vec![token("d"),token("f")]);
    assert_eq!(r.status.last_completed_size,3);
    let r=complete(&mut m);
    assert_eq!(r.inspected,vec![token("a"),token("b"),token("d"),token("f"),token("z")]);
    assert_eq!(r.status.completed_cycles,2);
}

#[test]
fn priority_queue_deduplicates_and_cannot_starve_baseline_at_budget_one() {
    let mut m=fixture(&["a","b","c","d","e"]);
    m.prioritize_sleep_target(token("d")).unwrap();
    m.prioritize_sleep_target(token("d")).unwrap();
    m.prioritize_sleep_target(token("e")).unwrap();
    assert_eq!(m.sleep_cycle_status().priority_queued,2);
    assert!(m.prioritize_sleep_target(token("unknown")).is_err());
    begin(&mut m);
    let r=m.sleep_cycle_step(1).unwrap();
    assert_eq!(r.inspected,vec![token("d")]);
    assert_eq!(r.status.cursor,0);
    assert_eq!(m.sleep_cycle_step(1).unwrap().inspected,vec![token("a")]);
    assert_eq!(m.sleep_cycle_step(1).unwrap().inspected,vec![token("e")]);
    assert_eq!(m.sleep_cycle_step(1).unwrap().inspected,vec![token("b")]);
    assert_eq!(complete(&mut m).status.completed_cycles,1);
}

#[test]
fn exact_operation_acknowledgement_is_once_per_current_input_and_has_no_weight_effect() {
    let mut m=fixture(&["a","b"]);
    m.record_token_operation("a").unwrap();
    m.record_token_operation("a").unwrap();
    m.reinforce("a","b",0.5).unwrap();
    m.set_token_dynamics("a",0.2,0.8).unwrap();
    let preview=m.preview_sleep_target(&token("a")).unwrap().unwrap();
    assert_eq!(preview.0.kind,MaintenanceFindingKind::PendingOperations);
    assert_eq!(m.dynamics("a").unwrap().pending_operations(),2);
    let relations=m.relations.clone();
    let states=m.states.clone();
    begin(&mut m);
    assert_eq!(complete(&mut m).acknowledged_operations,vec!["a".to_owned()]);
    assert!(complete(&mut m).acknowledged_operations.is_empty());
    let d=m.dynamics("a").unwrap();
    assert_eq!(d.pending_operations(),0);
    assert_eq!((d.activation,d.stability),(0.2,0.8));
    assert_eq!(m.relations,relations);
    assert_eq!(m.states,states);
    m.lifecycle_wake();
    m.record_token_operation("a").unwrap();
    begin(&mut m);
    assert_eq!(complete(&mut m).acknowledged_operations,vec!["a".to_owned()]);
    assert_eq!(m.dynamics("a").unwrap().last_reflected_operations,3);
}

#[test]
fn reviewed_findings_persist_without_repeat_until_input_changes_or_explicit_reopen() {
    let mut m=fixture(&["a","b"]);
    m.observe_transition("a","b",true).unwrap();
    m.observe_transition("a","b",false).unwrap();
    begin(&mut m);
    let r=complete(&mut m);
    assert_eq!(r.newly_pending.len(),1);
    let f=r.newly_pending[0].clone();
    assert_eq!(f.finding.kind,MaintenanceFindingKind::MixedTransition);
    m.lifecycle_wake();
    m.note_sleep_finding_reviewed(&f.target,&f.fingerprint).unwrap();
    begin(&mut m);
    assert!(complete(&mut m).newly_pending.is_empty());
    assert_eq!(m.sleep_cycle_status().unreviewed_findings,0);
    m.lifecycle_wake();
    m.reopen_sleep_finding(&f.target,&f.fingerprint).unwrap();
    assert_eq!(m.sleep_cycle_status().unreviewed_findings,1);
    m.note_sleep_finding_reviewed(&f.target,&f.fingerprint).unwrap();
    m.observe_transition("a","b",false).unwrap();
    assert!(m.note_sleep_finding_reviewed(&f.target,&f.fingerprint).is_err());
    begin(&mut m);
    let r=complete(&mut m);
    assert_eq!(r.newly_pending.len(),1);
    assert_ne!(r.newly_pending[0].fingerprint,f.fingerprint);
    assert_eq!(r.status.unreviewed_findings,1);
    assert!(complete(&mut m).newly_pending.is_empty());
}

#[test]
fn resolved_outcome_clears_review_finding_but_not_experience() {
    let mut m=fixture(&["a"]);
    m.begin_experience("event","a","Expected result").unwrap();
    begin(&mut m);
    assert_eq!(complete(&mut m).newly_pending[0].finding.kind,MaintenanceFindingKind::UnresolvedExperience);
    m.lifecycle_wake();
    m.complete_experience("event","Different result",EvidenceSource::VerifiedToolResult,Some("result")).unwrap();
    begin(&mut m);
    assert_eq!(complete(&mut m).status.findings,0);
    assert!(m.experiences["event"].observed.is_some());
}

#[test]
fn register_anchor_review_as_candidate_without_automatic_strength_change() {
    let mut m=fixture(&["a","b"]);
    m.reinforce("a","b",0.8).unwrap();
    m.record_contextual_evidence(ContextualEvidenceRecord{
        schema_version:CONTEXTUAL_EVIDENCE_SCHEMA_VERSION,id:"event".into(),from:"a".into(),to:"b".into(),
        occurred:false, observed_at_unix_ms:1,available_at_unix_ms:1,
        source:EvidenceSource::VerifiedToolResult,reference:"source".into(),context:BTreeMap::new(),
    }).unwrap();
    let subject=AnchorSubject::Relation{from:"a".into(),to:"b".into()};
    m.register_significance_anchor(AnchorRegistration{subject:subject.clone(),policy:AnchorPolicy{
        strategy:AnchorStrategy::Continuous{initial_strength:0.9},release_threshold:0.3,
        restore_threshold:0.75,minimum_reviews:2},evidence:AnchorEvidence::Contextual{id:"event".into()},
        created_at_unix_ms:1,reason:"Exceptional event".into()}).unwrap();
    let before=serde_json::to_value(m.significance_anchor(&subject).unwrap()).unwrap();
    begin(&mut m);
    let r=complete(&mut m);
    assert!(r.inspected.contains(&SleepTarget::ContextualEvidence{id:"event".into()}));
    assert!(r.inspected.contains(&SleepTarget::Anchor{subject:subject.clone()}));
    assert!(r.newly_pending.iter().any(|f| f.finding.kind==MaintenanceFindingKind::AnchorReassessment));
    assert!(complete(&mut m).newly_pending.is_empty());
    assert_eq!(before,serde_json::to_value(m.significance_anchor(&subject).unwrap()).unwrap());
}

#[test]
fn exact_duplicates_are_bounded_and_protected_entries_are_not_proposed() {
    let mut m=fixture(&[]);
    for (doc,n) in [("doc-a",128),("doc-b",2)] {
        m.ingest_text(&TextDocument{anchor_id:doc.into(),title:doc.into(),anchor_vector:vec![1.,0.],
            source:"source".into(),segments:(0..n).map(|i|TextSegment{id:format!("{doc}-{i:03}"),
                text:"identical segment".into(),vector:vec![1.,0.]}).collect()}).unwrap();
    }
    m.set_anchor("doc-a-001",true).unwrap();
    begin(&mut m);
    let found=complete(&mut m).newly_pending.into_iter().filter(|f|f.finding.kind==MaintenanceFindingKind::ExactTextDuplicate).collect::<Vec<_>>();
    assert_eq!(found.len(),2);
    assert!(found.iter().all(|f|f.finding.token_ids.len()<=128 && !f.finding.token_ids.contains(&"doc-a-001".to_owned())));
    assert_eq!(found.iter().flat_map(|f|f.finding.token_ids.iter()).collect::<std::collections::BTreeSet<_>>().len(),129);
    assert!(m.states.contains_key("doc-a-001"));
}

#[test]
fn persistent_checkpoint_resumes_and_invalid_updates_are_atomic() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000016";
    let p=dir.path().join(format!("{id}.tme"));
    let mut m=Memory::new();
    for i in ["a","b","c"] {m.insert(StateToken{id:i.into(),vector:vec![1.,0.]}).unwrap();}
    state_container::create(&p,id,"SLEEP_TEST",&m).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),1);
    state_container::update(&p,id,"SLEEP_TEST",|m|{
        m.enable_sleep_cycle().map_err(std::io::Error::other)?;
        begin(m);
        m.sleep_cycle_step(1).map_err(std::io::Error::other)?;
        Ok(())
    }).unwrap();
    let before=std::fs::read(&p).unwrap();
    assert_eq!(u32::from_le_bytes(before[8..12].try_into().unwrap()),4);
    let restored=state_container::load(&p,id,"SLEEP_TEST").unwrap();
    assert_eq!(restored.sleep_cycle_status().cursor,1);
    assert!(restored.save(&dir.path().join("legacy.json")).is_err());
    let mut damaged=serde_json::to_value(&restored).unwrap();
    damaged["sleep_cycle"]["scope"]["cursor"]=serde_json::json!(999);
    let bad:Memory=serde_json::from_value(damaged).unwrap();
    assert!(bad.validate_state_metadata().is_err());
    assert!(state_container::update(&p,id,"SLEEP_TEST",|m|{
        m.sleep_cycle_step(1).map_err(std::io::Error::other)?;
        Err(std::io::Error::other("simulated interruption before commit"))
    }).is_err());
    assert_eq!(before,std::fs::read(&p).unwrap());
    state_container::update(&p,id,"SLEEP_TEST",|m|{
        m.pause_sleep_cycle().map_err(std::io::Error::other)?;
        m.lifecycle_wake();
        begin(m);
        assert_eq!(complete(m).inspected,vec![token("b"),token("c")]);
        Ok(())
    }).unwrap();
    assert_eq!(state_container::load(&p,id,"SLEEP_TEST").unwrap().sleep_cycle_status().completed_cycles,1);
}

#[test]
fn empty_state_is_idle_and_disable_preserves_checkpoint_for_reenable() {
    let mut m=fixture(&[]);
    begin(&mut m);
    assert!(m.sleep_cycle_step(1).unwrap().idle);
    assert_eq!(m.sleep_cycle_status().completed_cycles,0);
    m.lifecycle_wake();
    for id in ["a","b"] {m.insert(StateToken{id:id.into(),vector:vec![1.,0.]}).unwrap();}
    begin(&mut m);
    m.sleep_cycle_step(1).unwrap();
    m.lifecycle_wake();
    m.disable_sleep_cycle().unwrap();
    assert_eq!(m.sleep_cycle_status().cursor,1);
    m.enable_sleep_cycle().unwrap();
    begin(&mut m);
    assert_eq!(complete(&mut m).inspected,vec![token("b")]);
}

#[test]
fn bridge_requires_explicit_state_binding_and_resumes_after_process_exit() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000017";
    let serial="SLEEP_CLI_TEST";
    let p=dir.path().join(format!("{id}.tme"));
    let mut m=Memory::new();
    for i in ["a","b"] {m.insert(StateToken{id:i.into(),vector:vec![1.,0.]}).unwrap();}
    state_container::create(&p,id,serial,&m).unwrap();
    let run=|cmd:&str,serial:&str,input:&str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_sleep-cycle-bridge"))
            .arg(cmd).arg(dir.path()).arg(id).arg(serial).arg(input).output().unwrap()
    };
    let get=|cmd:&str,input:&str| -> serde_json::Value {
        let r=run(cmd,serial,input);
        assert!(r.status.success(),"{}",String::from_utf8_lossy(&r.stderr));
        serde_json::from_slice(&r.stdout).unwrap()
    };
    assert!(!run("enable","WRONG","-").status.success());
    assert_eq!(get("enable","-")["enabled"],true);
    let beginfile=dir.path().join("idle.json");
    std::fs::write(&beginfile,r#"{"active_tasks":1,"llm_inactive":true}"#).unwrap();
    assert!(!run("begin",serial,beginfile.to_str().unwrap()).status.success());
    std::fs::write(&beginfile,r#"{"active_tasks":0,"llm_inactive":true}"#).unwrap();
    get("begin",beginfile.to_str().unwrap());
    let stepfile=dir.path().join("step.json");
    std::fs::write(&stepfile,r#"{"budget":1}"#).unwrap();
    assert_eq!(get("step",stepfile.to_str().unwrap())["status"]["cursor"],1);
    get("pause","-");
    get("wake","-");
    get("begin",beginfile.to_str().unwrap());
    assert_eq!(get("step",stepfile.to_str().unwrap())["cycle_completed"],true);
    assert_eq!(get("status","-")["completed_cycles"],1);
}
