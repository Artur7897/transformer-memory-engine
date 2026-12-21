use transformer_memory_engine::{
    skill_lifecycle::*, learning_b_events::{ExecutionEvent,ExecutionOutcome as Outcome},
    experience::EvidenceSource as Source,
    maintenance::{MaintenanceMode,MaintenanceSignal,MaintenanceFindingKind},
    sleep_cycle::SleepTarget,token_architecture::TokenKind,
    adaptive_acquisition::{AdaptiveAcquisitionRequest,InformationNeed,SelectionProfile,ClosureRecord,AcquisitionClosure},
    state_container,Memory,StateToken,
};

fn scope(version:&str)->SkillScope {
    SkillScope{environment:"sandbox".into(),interface:"fixture-api".into(),interface_version:version.into(),conditions:"read-only verified operation".into()}
}
fn step(id:&str,token:&str,role:SkillRole,required:bool,deps:&[&str])->SkillStep {
    SkillStep{step_id:id.into(),token_id:token.into(),intent:format!("Perform {id}"),role,capability_ref:Some(format!("fixture:{id}")),
        required,depends_on:deps.iter().map(|s|s.to_string()).collect(),input_roles:vec![],output_roles:vec![],guards:vec![]}
}
fn definition(id:&str,revision:u32,version:&str,at:i64)->SkillRevision {
    SkillRevision{skill_id:id.into(),revision,title:"Read and verify fixture".into(),origin_ref:"runbook:fixture".into(),scope:scope(version),
        recorded_at_unix_ms:at,steps:vec![
            step("check","precheck",SkillRole::Precondition,true,&[]),
            step("read","api-call",SkillRole::Action,true,&["check"]),
            step("verify","verify-result",SkillRole::Verification,true,&["read"]),
            step("log","log-result",SkillRole::Evidence,false,&["verify"]),
        ],criteria:SkillValidationCriteria{min_independent_successes:2,min_distinct_cases:2,required_cases:vec!["normal".into(),"alternate".into()]}}
}
fn tokens()->Vec<StateToken> {
    ["precheck","api-call","verify-result","log-result"].iter().enumerate()
        .map(|(i,id)|StateToken{id:id.to_string(),vector:vec![1.,i as f32]}).collect()
}
fn fixture()->Memory {
    let mut m=Memory::new();
    m.register_skill_revision_with_tokens(definition("fetch",1,"1",0),tokens()).unwrap();
    m
}
fn trial(id:&str,case:&str,at:i64,mode:PracticeMode)->SkillTrial {
    let steps=[("check","precheck"),("read","api-call"),("verify","verify-result")].iter().enumerate()
        .map(|(i,(step,token))|SkillStepObservation{step_id:step.to_string(),event:ExecutionEvent{id:format!("{id}:event:{i}"),
            task_id:id.into(),state_id:token.to_string(),outcome:Outcome::Success,source:Source::VerifiedToolResult,
            reference:format!("{id}:receipt:{i}")},actor:StepActor::Entity,assisted:false,observed_at_unix_ms:at+i as i64+1}).collect();
    SkillTrial{id:id.into(),skill_id:"fetch".into(),revision:1,scope:scope("1"),case_id:case.into(),
        purpose:TrialPurpose::CompositionTest,mode,consulted_instruction:false,intervention:false,
        started_at_unix_ms:at,available_at_unix_ms:at+8,recorded_at_unix_ms:at+9,steps,
        result:SkillResult{outcome:Outcome::Success,source:Source::VerifiedToolResult,reference:format!("{id}:result"),
            expected:"Check passes".into(),observed:"Verified check passed".into()},experience_ids:vec![],acquisition_session_ids:vec![],
        recovery_of:vec![],diagnostic_reference:None}
}
fn failed(id:&str,case:&str,at:i64)->SkillTrial {
    let mut t=trial(id,case,at,PracticeMode::Independent);
    t.steps[2].event.outcome=Outcome::Failure;
    t.result.outcome=Outcome::Failure;t.result.observed="Verification failed".into();t
}
fn review(id:&str,at:i64,evidence:&[&str])->SkillReview {
    SkillReview{id:id.into(),skill_id:"fetch".into(),revision:1,scope:scope("1"),
        case_ids:vec!["normal".into(),"alternate".into()],decision:SkillReviewDecision::Approve,
        evidence_trial_ids:evidence.iter().map(|v|v.to_string()).collect(),reference:format!("review:{id}"),
        reason:"Reviewed scoped trial evidence".into(),reviewed_at_unix_ms:at}
}
fn assess(m:&Memory,case:&str)->SkillAssessment {m.skill_assess("fetch",1,&scope("1"),case,i64::MAX).unwrap()}
fn add(m:&mut Memory,t:SkillTrial)->SkillTrialAnalysis {
    let id=t.id.clone();m.record_skill_trial(t).unwrap();m.skill_trial_analysis(&id,i64::MAX).unwrap()
}
fn approve_fixture(m:&mut Memory) {
    add(m,trial("normal-pass","normal",10,PracticeMode::Independent));
    add(m,trial("alternate-pass","alternate",20,PracticeMode::Independent));
    m.review_skill(review("approval",30,&["normal-pass","alternate-pass"])).unwrap();
}

#[test]
fn candidate_instruction_and_repetition_do_not_prove_skill() {
    let mut m=fixture();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::Candidate);
    for (n,case) in ["normal","alternate","normal"].iter().enumerate() {
        let a=add(&mut m,trial(&format!("guided{n}"),case,10+10*n as i64,PracticeMode::Guided));
        assert!(!a.independent_composition_success);
    }
    let a=assess(&m,"normal");
    assert_eq!(a.steps[0].guided_entity_successes,2);
    assert_eq!(a.independent_composition_successes,0);
    assert!(m.review_skill(review("bad",50,&["guided0","guided1"])).is_err());
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::Learning);
}

#[test]
fn supervision_operator_assistance_and_runbook_use_are_distinguished() {
    let mut m=fixture();
    let mut demo=trial("demo","normal",10,PracticeMode::Demonstrated);
    for s in &mut demo.steps{s.actor=StepActor::Operator;}
    let a=add(&mut m,demo);assert!(a.entity_success_steps.is_empty());
    assert_eq!(assess(&m,"normal").steps[0].confirmed_demonstrations,1);
    add(&mut m,trial("supervised","normal",20,PracticeMode::Supervised));
    assert_eq!(assess(&m,"normal").steps[0].supervised_entity_successes,1);
    let mut guided=trial("helped","normal",30,PracticeMode::Independent);guided.steps[1].assisted=true;
    guided.steps[1].actor=StepActor::Operator;
    let a=add(&mut m,guided);
    assert!(!a.independent_composition_success);
    assert_eq!(a.independent_success_steps,vec!["check".to_owned()]);
    let mut consulted=trial("runbook","normal",40,PracticeMode::Independent);consulted.consulted_instruction=true;
    let a=add(&mut m,consulted);assert!(a.independent_success_steps.is_empty());assert!(!a.independent_composition_success);
    let mut intervened=trial("intervention","normal",50,PracticeMode::Independent);intervened.intervention=true;
    assert!(!add(&mut m,intervened).independent_composition_success);
    assert_eq!(assess(&m,"normal").independent_composition_successes,0);
}

#[test]
fn partial_verified_prefix_survives_failure_and_never_credits_whole_skill() {
    let mut m=fixture();
    let a=add(&mut m,failed("fail","normal",10));
    assert!(a.adverse);
    assert!(!a.independent_composition_success);
    assert_eq!(a.independent_success_steps,vec!["check".to_owned(),"read".to_owned()]);
    assert_eq!(a.missing_required_steps,vec!["verify".to_owned()]);
    let v=assess(&m,"normal");
    assert_eq!(v.steps[0].independent_successes,1);
    assert_eq!(v.steps[1].independent_successes,1);
    assert_eq!(v.steps[2].confirmed_failures,1);
    assert_eq!(v.status,SkillCaseStatus::ReviewRequired);
}

#[test]
fn independent_test_evidence_requires_explicit_review_and_distinct_cases() {
    let mut m=fixture();
    add(&mut m,trial("n1","normal",10,PracticeMode::Independent));
    add(&mut m,trial("n2","normal",20,PracticeMode::Independent));
    let before=serde_json::to_value(&m).unwrap();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::EvidenceAvailable);
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    assert!(m.review_skill(review("one-case",30,&["n1","n2"])).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    add(&mut m,trial("a1","alternate",30,PracticeMode::Independent));
    // All required cases now have qualifying evidence; review remains explicit.
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::EvidenceAvailable);
    m.review_skill(review("approval",40,&["n1","a1"])).unwrap();
    for case in ["normal","alternate"] {
        let a=assess(&m,case);
        assert_eq!(a.status,SkillCaseStatus::ValidatedForCase);
        assert!(a.gateway_authorization_required);assert!(!a.execution_enabled);
    }
    assert_eq!(assess(&m,"untested").status,SkillCaseStatus::Candidate);
    m.validate_state_metadata().unwrap();
}

#[test]
fn repeated_receipts_and_model_statements_cannot_validate_composition() {
    let mut m=fixture();
    let t=trial("first","normal",10,PracticeMode::Independent);
    let result_ref=t.result.reference.clone();
    add(&mut m,t);
    let mut replay=trial("replay","alternate",20,PracticeMode::Independent);replay.result.reference=result_ref;
    let a=add(&mut m,replay);
    assert!(a.repeated_evidence);assert!(!a.independent_composition_success);
    let mut model=trial("model","alternate",30,PracticeMode::Independent);
    model.result.source=Source::ModelStatement;
    assert!(!add(&mut m,model).independent_composition_success);
    let mut modelstep=trial("modelstep","alternate",40,PracticeMode::Independent);
    modelstep.steps[2].event.source=Source::ModelStatement;
    assert!(!add(&mut m,modelstep).independent_composition_success);
    assert!(m.review_skill(review("invalid",50,&["first","replay"])).is_err());
    assert_eq!(assess(&m,"alternate").independent_composition_successes,0);
}

#[test]
fn mandatory_verification_cannot_be_omitted_and_dependency_violations_are_retained() {
    let mut m=fixture();
    let mut incomplete=trial("omit","normal",10,PracticeMode::Independent);incomplete.steps.pop();
    let a=add(&mut m,incomplete);
    assert!(a.adverse);assert!(!a.independent_composition_success);
    assert_eq!(a.missing_required_steps,vec!["verify".to_owned()]);
    let mut wrong=trial("wrong-order","alternate",20,PracticeMode::Independent);
    wrong.steps.swap(0,1);
    for (i,s) in wrong.steps.iter_mut().enumerate(){s.observed_at_unix_ms=21+i as i64;}
    let a=add(&mut m,wrong);
    assert!(a.adverse);assert!(!a.independent_composition_success);
    assert!(a.dependency_violations.contains(&"read".to_owned()));
    // Optional log step does not have to execute; the required verification does.
    let a=add(&mut m,trial("complete","alternate",30,PracticeMode::Independent));
    assert!(a.independent_composition_success);
    assert!(a.missing_required_steps.is_empty());
}

#[test]
fn isolated_step_practice_is_valid_evidence_without_required_composition_coverage() {
    let mut m=fixture();
    let mut t=trial("isolated","normal",10,PracticeMode::Independent);
    t.purpose=TrialPurpose::StepPractice;t.steps=vec![t.steps[2].clone()];
    let a=add(&mut m,t);
    assert_eq!(a.independent_success_steps,vec!["verify".to_owned()]);
    assert!(!a.adverse);assert!(!a.independent_composition_success);
    assert_eq!(assess(&m,"normal").steps[2].independent_successes,1);
}

#[test]
fn a_new_failure_is_case_local_and_explicit_recovery_review_restores_only_supported_scope() {
    let mut m=fixture();approve_fixture(&mut m);
    add(&mut m,failed("new-failure","normal",40));
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ReviewRequired);
    assert_eq!(assess(&m,"alternate").status,SkillCaseStatus::ValidatedForCase);
    assert_eq!(m.skill_assess("fetch",1,&scope("1"),"normal",30).unwrap().status,SkillCaseStatus::ValidatedForCase);
    add(&mut m,trial("unrelated-success","normal",50,PracticeMode::Independent));
    assert!(m.review_skill(review("insufficient",60,&["unrelated-success","alternate-pass"])).is_err());
    let mut recovered=trial("recovery","normal",60,PracticeMode::Independent);
    recovered.recovery_of=vec!["new-failure".into()];recovered.diagnostic_reference=Some("diagnostic:fixture".into());
    add(&mut m,recovered);
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ReviewRequired);
    m.review_skill(review("reapproval",70,&["recovery","alternate-pass"])).unwrap();
    let a=assess(&m,"normal");
    assert_eq!(a.status,SkillCaseStatus::ValidatedForCase);
    assert_eq!(a.adverse_trial_ids,vec!["new-failure".to_owned()]);
    assert!(a.pending_review_trial_ids.is_empty());
    m.validate_state_metadata().unwrap();
}

#[test]
fn changed_interface_scope_and_revision_do_not_inherit_or_invalidate_old_competence() {
    let mut m=fixture();approve_fixture(&mut m);
    let mut changed=failed("new-interface-failure","normal",40);changed.scope=scope("2");
    let a=add(&mut m,changed);
    assert!(!a.in_scope);assert!(!a.independent_composition_success);
    assert_eq!(m.skill_assess("fetch",1,&scope("2"),"normal",i64::MAX).unwrap().status,SkillCaseStatus::OutOfScope);
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ValidatedForCase);
    m.register_skill_revision(definition("fetch",2,"2",50)).unwrap();
    let a=m.skill_assess("fetch",2,&scope("2"),"normal",i64::MAX).unwrap();
    assert_eq!(a.status,SkillCaseStatus::Candidate);
    assert_eq!(m.skill_revision("fetch",1,i64::MAX).unwrap().scope,scope("1"));
    assert!(m.skill_revision("fetch",2,49).is_err());
    assert_eq!(m.states.len(),4);
}

#[test]
fn reusable_step_tokens_have_contextual_history_without_composition_approval_transfer() {
    let mut m=fixture();approve_fixture(&mut m);
    m.register_skill_revision(definition("other-composition",1,"1",40)).unwrap();
    let mut t=trial("other-run","normal",50,PracticeMode::Independent);t.skill_id="other-composition".into();
    add(&mut m,t);
    let history=m.skill_step_history("api-call",i64::MAX,10).unwrap();
    assert_eq!(history.len(),3);
    assert_eq!(history[0].skill_id,"fetch");
    assert_eq!(history[2].skill_id,"other-composition");
    let a=m.skill_assess("other-composition",1,&scope("1"),"normal",i64::MAX).unwrap();
    assert_eq!(a.status,SkillCaseStatus::EvidenceAvailable);
    assert_eq!(m.states.len(),4);
    assert!(m.relations.is_empty());
}

#[test]
fn candidate_admission_and_append_only_integrity_are_atomic() {
    let mut m=Memory::new();
    let d=definition("fetch",1,"1",0);
    let mut proposals=tokens();proposals.pop();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.register_skill_revision_with_tokens(d.clone(),proposals).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    let mut cycle=d.clone();cycle.steps[0].depends_on=vec!["verify".into()];
    assert!(m.register_skill_revision_with_tokens(cycle,tokens()).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    m.register_skill_revision_with_tokens(d.clone(),tokens()).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.register_skill_revision(d).is_err());
    assert!(m.set_token_kind("api-call",TokenKind::Memory).is_err());
    assert!(m.register_skill_revision(definition("fetch",3,"2",1)).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    let mut bad=trial("bad","normal",10,PracticeMode::Independent);bad.steps[0].event.state_id="api-call".into();
    assert!(m.record_skill_trial(bad).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    let mut damaged=before;damaged["token_kinds"]["api-call"]=serde_json::json!("memory");
    let corrupt:Memory=serde_json::from_value(damaged).unwrap();
    assert!(corrupt.validate_state_metadata().is_err());
}

#[test]
fn explicit_suspension_and_temporal_scoped_reapproval_do_not_rewrite_trials() {
    let mut m=fixture();approve_fixture(&mut m);
    let mut hold=review("hold",40,&[]);hold.decision=SkillReviewDecision::Suspend;hold.case_ids=vec!["normal".into()];
    m.review_skill(hold).unwrap();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::Suspended);
    assert_eq!(assess(&m,"alternate").status,SkillCaseStatus::ValidatedForCase);
    assert_eq!(m.skill_assess("fetch",1,&scope("1"),"normal",39).unwrap().status,SkillCaseStatus::ValidatedForCase);
    m.review_skill(review("release",50,&["normal-pass","alternate-pass"])).unwrap();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ValidatedForCase);
    assert_eq!(assess(&m,"normal").trial_count,1);
}

#[test]
fn acquisition_context_and_recovery_links_do_not_create_causal_or_weight_claims() {
    let mut m=fixture();
    add(&mut m,failed("failure","normal",10));
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest{id:"gap".into(),question:"Diagnose fixture".into(),
        need:InformationNeed::InformationGap,anchor_id:None,query_vector:vec![1.,0.],max_depth:1,batch_size:1,
        max_attempts:2,max_age_ms:None,max_estimated_cost_units:100,max_estimated_latency_ms:1000,
        profile:SelectionProfile::LowerEstimatedCost}).unwrap();
    let mut t=trial("recover","normal",30,PracticeMode::Independent);
    t.recovery_of=vec!["failure".into()];t.acquisition_session_ids=vec!["gap".into()];
    assert!(m.record_skill_trial(t.clone()).is_err()); // unresolved acquisition has no receipt
    m.adaptive_acquisition_close("gap",ClosureRecord{reason:AcquisitionClosure::Unresolved,assessed_at_unix_ms:25}).unwrap();
    let states=m.states.clone();let dynamics=m.token_dynamics.clone();
    let a=add(&mut m,t);
    assert!(a.independent_composition_success);
    assert_eq!(m.states,states);assert_eq!(m.token_dynamics,dynamics);assert!(m.relations.is_empty());
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ReviewRequired);
    let mut wrong=trial("wrong","alternate",50,PracticeMode::Independent);wrong.recovery_of=vec!["failure".into()];
    assert!(m.record_skill_trial(wrong).is_err());
}

#[test]
fn reflection_and_continuous_sleep_queue_skill_reviews_without_promoting_anything() {
    let mut m=fixture();
    add(&mut m,trial("n","normal",10,PracticeMode::Independent));
    add(&mut m,trial("a","alternate",20,PracticeMode::Independent));
    let target=SleepTarget::SkillRevision{skill_id:"fetch".into(),revision:1};
    let (f,fp)=m.preview_sleep_target(&target).unwrap().unwrap();
    assert_eq!(f.kind,MaintenanceFindingKind::SkillReviewRequired);
    assert!(m.maintenance_assess(MaintenanceMode::Reflection,MaintenanceSignal::Routine,10).unwrap()
        .findings.iter().any(|v|v==&f));
    m.enable_sleep_cycle().unwrap();
    m.lifecycle_enter_standby(0).unwrap();m.lifecycle_begin_sleep(true).unwrap();
    let first=m.sleep_cycle_step(1024).unwrap();assert!(first.cycle_completed);
    let finding=first.newly_pending.iter().find(|f|f.target==target).unwrap();
    assert_eq!(finding.fingerprint,fp);
    m.lifecycle_wake();
    m.note_sleep_finding_reviewed(&target,&fp).unwrap();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::EvidenceAvailable);
    let mut replay=trial("replay","normal",30,PracticeMode::Independent);
    replay.result.reference="n:result".into();
    assert!(add(&mut m,replay).repeated_evidence);
    assert_eq!(m.preview_sleep_target(&target).unwrap().unwrap().1,fp);
    m.lifecycle_enter_standby(0).unwrap();m.lifecycle_begin_sleep(true).unwrap();
    assert!(m.sleep_cycle_step(1024).unwrap().newly_pending.is_empty());
    m.lifecycle_wake();m.review_skill(review("approve",40,&["n","a"])).unwrap();
    assert!(m.preview_sleep_target(&target).unwrap().is_none());
    m.lifecycle_enter_standby(0).unwrap();m.lifecycle_begin_sleep(true).unwrap();
    assert_eq!(m.sleep_cycle_step(1024).unwrap().status.findings,0);
}

#[test]
fn versioned_state_retains_evidence_and_reviews_and_rejects_bad_mutations() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000018";let path=dir.path().join(format!("{id}.tme"));
    let mut m=Memory::new();
    m.adaptive_acquisition_start(AdaptiveAcquisitionRequest{id:"orientation".into(),question:"Where am I?".into(),
        need:InformationNeed::Orientation,anchor_id:None,query_vector:vec![1.,0.],max_depth:1,batch_size:1,
        max_attempts:1,max_age_ms:None,max_estimated_cost_units:0,max_estimated_latency_ms:0,
        profile:SelectionProfile::LowerEstimatedCost}).unwrap();
    state_container::create(&path,id,"SKILL_TEST",&m).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&path).unwrap()[8..12].try_into().unwrap()),5);
    state_container::update(&path,id,"SKILL_TEST",|m|{
        m.register_skill_revision_with_tokens(definition("fetch",1,"1",0),tokens()).map_err(std::io::Error::other)?;
        approve_fixture(m);
        Ok(())
    }).unwrap();
    let bytes=std::fs::read(&path).unwrap();
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()),6);
    let m=state_container::load(&path,id,"SKILL_TEST").unwrap();
    assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ValidatedForCase);
    assert!(m.save(&dir.path().join("legacy.json")).is_err());
    assert!(state_container::update(&path,id,"SKILL_TEST",|m|{
        m.record_skill_trial(trial("old","normal",1,PracticeMode::Independent)).map_err(std::io::Error::other)
    }).is_err());
    assert_eq!(bytes,std::fs::read(&path).unwrap());
    let mut damaged=serde_json::to_value(&m).unwrap();
    damaged["skill_ledger"][3]["review"]["evidence_trial_ids"]=serde_json::json!(["normal-pass"]);
    let bad:Memory=serde_json::from_value(damaged).unwrap();
    assert!(bad.validate_state_metadata().is_err());
}

#[test]
fn skill_commits_are_gated_by_active_phase() {
    let mut m=fixture();
    m.lifecycle_request_maintenance();m.lifecycle_enter_standby(0).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.record_skill_trial(trial("x","normal",10,PracticeMode::Independent)).is_err());
    assert!(m.register_skill_revision(definition("fetch",2,"2",10)).is_err());
    assert!(m.review_skill(review("x",10,&[])).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    m.lifecycle_begin_sleep(true).unwrap();
    assert!(m.register_skill_revision_with_tokens(definition("other",1,"2",10),vec![]).is_err());
    m.lifecycle_wake();
    assert!(m.record_skill_trial(trial("x","normal",10,PracticeMode::Independent)).is_ok());
}

#[test]
fn skill_bridge_is_entity_bound_and_returns_no_execution_authority() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000019";let path=dir.path().join(format!("{id}.tme"));
    let serial="SKILL_CLI_TEST";
    state_container::create(&path,id,serial,&Memory::new()).unwrap();
    let input=dir.path().join("input.json");
    let call=|cmd:&str,serial:&str,value:serde_json::Value| {
        std::fs::write(&input,serde_json::to_vec(&value).unwrap()).unwrap();
        std::process::Command::new(env!("CARGO_BIN_EXE_skill-lifecycle-bridge"))
            .arg(cmd).arg(dir.path()).arg(id).arg(serial).arg(&input).output().unwrap()
    };
    let get=|cmd:&str,value:serde_json::Value| {
        let o=call(cmd,serial,value);
        assert!(o.status.success(),"{}",String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()
    };
    let reg=serde_json::json!({"definition":definition("fetch",1,"1",0),"new_tokens":tokens()});
    assert!(!call("register","WRONG",reg.clone()).status.success());
    assert_eq!(get("register",reg)["status"],"candidate");
    get("trial",serde_json::to_value(trial("n","normal",10,PracticeMode::Independent)).unwrap());
    get("trial",serde_json::to_value(trial("a","alternate",20,PracticeMode::Independent)).unwrap());
    let a=get("review",serde_json::to_value(review("approval",30,&["n","a"])).unwrap());
    assert_eq!(a[0]["status"],"validated_for_case");assert_eq!(a[0]["execution_enabled"],false);
    assert_eq!(a[0]["gateway_authorization_required"],true);
    let m=state_container::load(&path,id,serial).unwrap();
    assert_eq!(m.states.len(),4);assert_eq!(assess(&m,"normal").status,SkillCaseStatus::ValidatedForCase);
}
