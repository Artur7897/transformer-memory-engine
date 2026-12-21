use transformer_memory_engine::{
    adaptive_acquisition::*, external_acquisition::ExternalSourceKind as Kind,
    experience_context::{EpistemicPerspective as P, Participation as Role, SourceKind as Src, ExperienceInput},
    state_container, text_ingestion::{TextDocument,TextSegment}, Memory, StateToken,
};

fn request(id:&str,need:InformationNeed,anchor:Option<&str>)->AdaptiveAcquisitionRequest {
    AdaptiveAcquisitionRequest{id:id.into(),question:"Resolve the missing information".into(),
        need,anchor_id:anchor.map(str::to_owned),query_vector:vec![1.,0.],max_depth:1,batch_size:1,
        max_attempts:12,max_age_ms:Some(100),max_estimated_cost_units:100,
        max_estimated_latency_ms:1000,profile:SelectionProfile::LowerEstimatedCost}
}
fn offer(route:AcquisitionRoute,cost:u64,latency:u64)->SourceOffer {
    SourceOffer{route,available:true,fit:SourceFit::Direct,freshness:FreshnessCapability::CurrentCapable,basis:SourceBasis::Primary,
        estimated_cost_units:cost,estimated_latency_ms:latency}
}
fn graph()->SourceOffer {offer(AcquisitionRoute::InternalGraph,1,10)}
fn global()->SourceOffer {offer(AcquisitionRoute::InternalGlobal,2,20)}
fn external(id:&str)->SourceOffer {
    offer(AcquisitionRoute::External{source_kind:Kind::Api,source_id:id.into()},5,50)
}
fn fixture()->Memory {
    let mut m=Memory::new();
    for (id,v) in [("root",vec![0.,1.]),("near",vec![-1.,0.]),("far",vec![1.,0.]),("detached",vec![0.9,0.1])] {
        m.insert(StateToken{id:id.into(),vector:v}).unwrap();
    }
    m.reinforce("root","near",0.5).unwrap();
    m.reinforce("near","far",0.5).unwrap();
    m
}
fn result(outcome:ExternalOutcome,reference:&str)->ExternalResult {
    ExternalResult{outcome,reference:reference.into(),observed_at_unix_ms:Some(950),
        received_at_unix_ms:1000,new_query_vector:None}
}
fn closure(reason:AcquisitionClosure,at:i64)->ClosureRecord {ClosureRecord{reason,assessed_at_unix_ms:at}}

fn advance(m:&mut Memory,id:&str,offers:&[SourceOffer])->AcquisitionAttempt {
    m.adaptive_acquisition_advance(id,offers).unwrap().committed_attempt.expect("chosen route")
}
fn no_context(m:&Memory,id:&str,offers:&[SourceOffer])->SelectionStatus {
    m.adaptive_acquisition_plan(id,offers).unwrap().status
}

#[test]
fn fresh_information_prefers_current_source_over_cheaper_historical_memory() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::FreshnessRequirement,Some("root"))).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    let p=m.adaptive_acquisition_plan("s",&[graph(),global(),external("indexer")]).unwrap();
    assert_eq!(p.status,SelectionStatus::Ready);
    assert_eq!(p.selection.unwrap().offer.route,external("indexer").route);
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    let a=advance(&mut m,"s",&[graph(),external("indexer")]);
    assert!(matches!(a.outcome,AttemptOutcome::AwaitingExternalResult));
    assert_eq!(a.effective_fit,SourceFit::Direct);
    assert_eq!(m.adaptive_acquisition_get("s").unwrap().attempts.len(),1);
    assert_eq!(no_context(&m,"s",&[graph()]),SelectionStatus::AwaitingExternalResult);
}

#[test]
fn source_selection_can_prefer_internal_external_or_latency_without_fixed_weights() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("cost",InformationNeed::InformationGap,Some("root"))).unwrap();
    let mut api=external("api");api.estimated_cost_units=0;api.estimated_latency_ms=100;
    let choices=[api.clone(),graph()];
    assert_eq!(m.adaptive_acquisition_plan("cost",&choices).unwrap().selection.unwrap().offer.route,api.route);
    let mut r=request("latency",InformationNeed::InformationGap,Some("root"));r.profile=SelectionProfile::LowerEstimatedLatency;
    m.adaptive_acquisition_start(r).unwrap();
    assert_eq!(m.adaptive_acquisition_plan("latency",&choices).unwrap().selection.unwrap().offer.route,AcquisitionRoute::InternalGraph);
    assert_eq!(m.adaptive_acquisition_plan("cost",&[external("api"),graph()]).unwrap().selection.unwrap().offer.route,AcquisitionRoute::InternalGraph);
}

#[test]
fn bounded_graph_failure_means_scope_failure_and_global_can_find_disconnected_information() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::RetrievalFailure,Some("root"))).unwrap();
    let choices=[graph(),global(),external("library")];
    let a=advance(&mut m,"s",&choices);
    assert_eq!(a.outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["near".into()]});
    let a=advance(&mut m,"s",&choices);
    assert_eq!(a.outcome,AttemptOutcome::NoInternalCandidatesInScope);
    let a=advance(&mut m,"s",&choices);
    assert_eq!(a.offer.route,AcquisitionRoute::InternalGlobal);
    assert_eq!(a.outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["far".into()]});
    assert_eq!(advance(&mut m,"s",&choices).outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["detached".into()]});
    assert_eq!(advance(&mut m,"s",&choices).outcome,AttemptOutcome::NoInternalCandidatesInScope);
    let p=m.adaptive_acquisition_plan("s",&choices).unwrap();
    assert_eq!(p.selection.unwrap().offer.route,external("library").route);
    assert_eq!(p.excluded.len(),2);
    assert_eq!(p.estimated_cost_remaining,92); // two graph attempts, three global attempts
    m.validate_state_metadata().unwrap();
}

#[test]
fn empty_state_orientation_without_fabricated_anchor_can_request_host() {
    let mut m=Memory::new();
    m.adaptive_acquisition_start(request("orientation",InformationNeed::Orientation,None)).unwrap();
    let host=offer(AcquisitionRoute::External{source_kind:Kind::Host,source_id:"orientation".into()},3,30);
    let p=m.adaptive_acquisition_plan("orientation",&[graph(),global(),host.clone()]).unwrap();
    assert!(p.excluded.iter().any(|e|e.reason==ExclusionReason::MissingAnchor));
    assert_eq!(p.selection.unwrap().offer.route,AcquisitionRoute::InternalGlobal);
    assert_eq!(advance(&mut m,"orientation",&[global(),host.clone()]).outcome,AttemptOutcome::NoInternalCandidatesInScope);
    let a=advance(&mut m,"orientation",&[global(),host]);
    assert!(matches!(a.outcome,AttemptOutcome::AwaitingExternalResult));
    assert!(m.states.is_empty());
    assert!(m.relations.is_empty());
}

#[test]
fn fresh_source_found_must_have_observation_time_and_remain_current_at_assessment() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::FreshnessRequirement,Some("root"))).unwrap();
    let a=advance(&mut m,"s",&[external("live")]);
    let before=serde_json::to_value(&m).unwrap();
    let mut stale=result(ExternalOutcome::Found,"old");stale.observed_at_unix_ms=Some(899);
    let mut missing=result(ExternalOutcome::Found,"unknown");missing.observed_at_unix_ms=None;
    let mut future=result(ExternalOutcome::Found,"future");future.observed_at_unix_ms=Some(1001);
    for invalid in [stale,missing,future] {
        assert!(m.adaptive_acquisition_record_result("s",a.number,invalid).is_err());
        assert_eq!(before,serde_json::to_value(&m).unwrap());
    }
    m.adaptive_acquisition_record_result("s",a.number,result(ExternalOutcome::Found,"fresh-result")).unwrap();
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1051)).is_err());
    m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1050)).unwrap();
    assert_eq!(no_context(&m,"s",&[external("other")]),SelectionStatus::Closed);
    m.validate_state_metadata().unwrap();
}

#[test]
fn stale_and_unavailable_sources_remain_distinct_from_absent_information() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::FreshnessRequirement,Some("root"))).unwrap();
    let mut old=external("archive");old.freshness=FreshnessCapability::Historical;
    let mut unavailable=external("offline");unavailable.available=false;
    let p=m.adaptive_acquisition_plan("s",&[old.clone(),unavailable.clone()]).unwrap();
    assert_eq!(p.selection.unwrap().effective_fit,SourceFit::Clue);
    let a=advance(&mut m,"s",&[old.clone(),unavailable.clone()]);
    m.adaptive_acquisition_record_result("s",a.number,result(ExternalOutcome::SourceOutdated,"archive:old")).unwrap();
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1000)).is_err());
    let p=m.adaptive_acquisition_plan("s",&[old,unavailable]).unwrap();
    assert_eq!(p.status,SelectionStatus::NoEligibleSource);
    assert!(p.excluded.iter().any(|x|x.reason==ExclusionReason::Unavailable));
    assert!(p.excluded.iter().any(|x|x.reason==ExclusionReason::AlreadyAttempted));
    m.adaptive_acquisition_close("s",closure(AcquisitionClosure::Unresolved,1000)).unwrap();
}

#[test]
fn external_cue_reopens_search_revision_without_fabricating_memory() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::RetrievalFailure,Some("root"))).unwrap();
    assert_eq!(advance(&mut m,"s",&[graph()]).outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["near".into()]});
    assert_eq!(advance(&mut m,"s",&[graph()]).outcome,AttemptOutcome::NoInternalCandidatesInScope);
    let a=advance(&mut m,"s",&[external("clue")]);
    let states=m.states.clone();let relations=m.relations.clone();
    let mut bad=result(ExternalOutcome::ToolError,"error");bad.new_query_vector=Some(vec![-1.,0.]);
    assert!(m.adaptive_acquisition_record_result("s",a.number,bad).is_err());
    let mut cue=result(ExternalOutcome::Ambiguous,"clue:1");cue.new_query_vector=Some(vec![-1.,0.]);
    m.adaptive_acquisition_record_result("s",a.number,cue.clone()).unwrap();
    assert_eq!(advance(&mut m,"s",&[graph()]).outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["near".into()]});
    let a2=advance(&mut m,"s",&[external("clue2")]);
    let mut duplicate=cue;duplicate.new_query_vector=Some(vec![0.,1.]);
    assert!(m.adaptive_acquisition_record_result("s",a2.number,duplicate).is_err());
    m.adaptive_acquisition_record_result("s",a2.number,result(ExternalOutcome::NotFound,"clue2:none")).unwrap();
    assert_eq!(m.states,states);assert_eq!(m.relations,relations);
    m.validate_state_metadata().unwrap();
}

#[test]
fn denial_failure_and_not_found_are_preserved_without_automatic_retry() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::InformationGap,Some("root"))).unwrap();
    for (name,outcome) in [("denied",ExternalOutcome::Unauthorized),("failed",ExternalOutcome::ToolError),("missing",ExternalOutcome::NotFound)] {
        let o=external(name);let a=advance(&mut m,"s",&[o.clone()]);
        m.adaptive_acquisition_record_result("s",a.number,result(outcome,name)).unwrap();
        assert_eq!(no_context(&m,"s",&[o]),SelectionStatus::NoEligibleSource);
    }
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1000)).is_err());
    let s=m.adaptive_acquisition_get("s").unwrap();
    assert_eq!(s.attempts.len(),3);
    for (i,outcome) in [ExternalOutcome::Unauthorized,ExternalOutcome::ToolError,ExternalOutcome::NotFound].iter().enumerate() {
        assert!(matches!(&s.attempts[i].outcome,AttemptOutcome::ExternalResult{result} if result.outcome==*outcome));
    }
}

#[test]
fn attempts_and_estimated_budgets_are_accounted_across_routes_and_cannot_wrap() {
    let mut m=fixture();
    let mut r=request("cost",InformationNeed::InformationGap,Some("root"));
    r.max_estimated_cost_units=5;r.max_estimated_latency_ms=50;
    m.adaptive_acquisition_start(r).unwrap();
    let a=advance(&mut m,"cost",&[external("a")]);
    m.adaptive_acquisition_record_result("cost",a.number,result(ExternalOutcome::NotFound,"a")).unwrap();
    let p=m.adaptive_acquisition_plan("cost",&[external("b"),graph()]).unwrap();
    assert_eq!(p.status,SelectionStatus::BudgetExhausted);
    assert_eq!((p.estimated_cost_remaining,p.estimated_latency_remaining_ms),(0,0));
    let huge=offer(AcquisitionRoute::InternalGraph,u64::MAX,u64::MAX);
    assert_eq!(no_context(&m,"cost",&[huge]),SelectionStatus::BudgetExhausted);
    let mut r=request("rounds",InformationNeed::InformationGap,Some("root"));r.max_attempts=1;
    m.adaptive_acquisition_start(r).unwrap();
    advance(&mut m,"rounds",&[graph()]);
    assert_eq!(no_context(&m,"rounds",&[global()]),SelectionStatus::BudgetExhausted);
}

#[test]
fn personal_experience_cannot_be_substituted_by_an_external_report_or_read_memory() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::PersonalExperience,Some("root"))).unwrap();
    let api=offer(AcquisitionRoute::External{source_kind:Kind::OtherEntity,source_id:"coworker".into()},0,0);
    assert_eq!(m.adaptive_acquisition_plan("s",&[api.clone(),graph()]).unwrap().selection.unwrap().offer.route,AcquisitionRoute::InternalGraph);
    let a=advance(&mut m,"s",&[api]);
    assert_eq!(a.effective_fit,SourceFit::Clue);
    m.adaptive_acquisition_record_result("s",a.number,result(ExternalOutcome::Found,"reported")).unwrap();
    advance(&mut m,"s",&[graph()]);
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1000)).is_err());
    // An actual Stage 14 autobiographical record can support the caller's assessment.
    m.begin_runtime_session("run","runtime",Some("model"),100).unwrap();
    m.confirm_runtime_session("run",200).unwrap();
    let e=ExperienceInput{id:"own".into(),episode_id:"episode".into(),token_id:"own-token".into(),
        session_id:"run".into(),perspective:P::Experienced,participation:Role::Actor,source_kind:Src::RuntimeAction,
        source_reference:"record:own".into(),informant:None,event_at_unix_ms:Some(118),
        observed_at_unix_ms:119,available_at_unix_ms:120,recorded_at_unix_ms:120,
        confidence:None,cues:vec![],related_experience_ids:vec![],creative_process:None};
    let d=TextDocument{anchor_id:"own-anchor".into(),title:"Own work".into(),anchor_vector:vec![1.,0.],
        source:e.source_reference.clone(),segments:vec![TextSegment{id:e.token_id.clone(),text:"I completed the local check.".into(),vector:vec![1.,0.]}]};
    m.ingest_experience(e,&d).unwrap();
    m.connect_experience("root","own",0.8).unwrap();
    // The existing round has not exhausted graph; revisit the new candidate.
    assert_eq!(advance(&mut m,"s",&[graph()]).outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["own-token".into()]});
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,119)).is_err());
    m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1000)).unwrap();
    m.validate_state_metadata().unwrap();
}

#[test]
fn pending_external_attempt_and_source_budget_survive_versioned_restart() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000017";
    let p=dir.path().join(format!("{id}.tme"));
    let mut m=fixture();m.enable_sleep_cycle().unwrap();
    state_container::create(&p,id,"ACQUIRE_TEST",&m).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),4);
    state_container::update(&p,id,"ACQUIRE_TEST",|m|{
        m.adaptive_acquisition_start(request("s",InformationNeed::InformationGap,Some("root"))).map_err(std::io::Error::other)?;
        advance(m,"s",&[external("a")]);
        Ok(())
    }).unwrap();
    let before=std::fs::read(&p).unwrap();
    assert_eq!(u32::from_le_bytes(before[8..12].try_into().unwrap()),5);
    let m=state_container::load(&p,id,"ACQUIRE_TEST").unwrap();
    assert_eq!(no_context(&m,"s",&[external("b")]),SelectionStatus::AwaitingExternalResult);
    assert!(m.save(&dir.path().join("legacy.json")).is_err());
    let mut damaged=serde_json::to_value(&m).unwrap();
    damaged["adaptive_acquisition_sessions"]["s"]["attempts"][0]["number"]=serde_json::json!(4);
    let corrupted:Memory=serde_json::from_value(damaged).unwrap();
    assert!(corrupted.validate_state_metadata().is_err());
    assert!(state_container::update(&p,id,"ACQUIRE_TEST",|m|{
        m.adaptive_acquisition_record_result("s",2,result(ExternalOutcome::Found,"wrong")).map_err(std::io::Error::other)
    }).is_err());
    assert_eq!(before,std::fs::read(&p).unwrap());
    state_container::update(&p,id,"ACQUIRE_TEST",|m|{
        m.adaptive_acquisition_record_result("s",1,result(ExternalOutcome::NotFound,"none")).map_err(std::io::Error::other)
    }).unwrap();
    let m=state_container::load(&p,id,"ACQUIRE_TEST").unwrap();
    assert_eq!(no_context(&m,"s",&[external("a")]),SelectionStatus::NoEligibleSource);
    assert!(m.sleep_cycle_status().enabled);
}

#[test]
fn invalid_requests_and_nonactive_mutations_leave_state_unchanged() {
    let mut m=fixture();
    let mut r=request("bad",InformationNeed::FreshnessRequirement,Some("root"));r.max_age_ms=None;
    assert!(m.adaptive_acquisition_start(r).is_err());
    m.adaptive_acquisition_start(request("s",InformationNeed::InformationGap,Some("root"))).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.adaptive_acquisition_advance("s",&[graph(),graph()]).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    m.lifecycle_request_maintenance();m.lifecycle_enter_standby(0).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.adaptive_acquisition_advance("s",&[graph()]).is_err());
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::Cancelled,0)).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
    m.lifecycle_begin_sleep(true).unwrap();
    assert!(m.adaptive_acquisition_start(request("new",InformationNeed::Orientation,None)).is_err());
}

#[test]
fn contradiction_prefers_primary_evidence_without_treating_catalog_labels_as_proof() {
    let mut m=fixture();
    m.adaptive_acquisition_start(request("s",InformationNeed::ContradictoryEvidence,Some("root"))).unwrap();
    let mut secondary=external("secondary");secondary.basis=SourceBasis::Secondary;
    secondary.estimated_cost_units=0;secondary.estimated_latency_ms=0;
    let primary=external("primary");
    let p=m.adaptive_acquisition_plan("s",&[secondary.clone(),primary.clone()]).unwrap();
    assert_eq!(p.selection.unwrap().offer.route,primary.route);
    // An ambiguous result from the primary source still does not establish truth.
    let a=advance(&mut m,"s",&[secondary,primary]);
    m.adaptive_acquisition_record_result("s",a.number,result(ExternalOutcome::Ambiguous,"conflict")).unwrap();
    assert!(m.adaptive_acquisition_close("s",closure(AcquisitionClosure::ContextSufficient,1000)).is_err());
    m.validate_state_metadata().unwrap();
}

#[test]
fn bridge_returns_external_reservation_only_after_persisting_and_never_admits_result() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000018";
    let p=dir.path().join(format!("{id}.tme"));
    let serial="ACQUIRE_CLI_TEST";
    let m=Memory::new();
    state_container::create(&p,id,serial,&m).unwrap();
    let path=dir.path().join("input.json");
    let call=|command:&str,entity:&str,value:serde_json::Value| {
        std::fs::write(&path,serde_json::to_vec(&value).unwrap()).unwrap();
        std::process::Command::new(env!("CARGO_BIN_EXE_adaptive-acquisition-bridge"))
            .arg(command).arg(dir.path()).arg(id).arg(entity).arg(&path).output().unwrap()
    };
    let get=|command:&str,value:serde_json::Value|{
        let o=call(command,serial,value);
        assert!(o.status.success(),"{}",String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()
    };
    let r=serde_json::to_value(request("s",InformationNeed::Orientation,None)).unwrap();
    assert!(!call("start","WRONG",r.clone()).status.success());
    get("start",r);
    let offers=serde_json::json!({"session_id":"s","offers":[external("library")]});
    let plan=get("plan",offers.clone());
    assert_eq!(plan["status"],"ready");
    assert_eq!(get("status",serde_json::json!({"session_id":"s"}))["attempts"].as_array().unwrap().len(),0);
    let a=get("advance",offers.clone());
    assert_eq!(a["plan"]["selection"]["requires_gateway_authorization"],true);
    assert_eq!(a["committed_attempt"]["outcome"]["kind"],"awaiting_external_result");
    assert_eq!(get("plan",offers)["status"],"awaiting_external_result");
    assert_eq!(get("result",serde_json::json!({"session_id":"s","attempt_number":1,
        "result":result(ExternalOutcome::Found,"test:result")}))["knowledge_admitted"],false);
    get("close",serde_json::json!({"session_id":"s","closure":closure(AcquisitionClosure::ContextSufficient,1000)}));
    let restored=state_container::load(&p,id,serial).unwrap();
    assert!(restored.states.is_empty());
    assert!(restored.relations.is_empty());
}

#[test]
fn historical_receipts_do_not_make_retrieved_tokens_or_anchor_undeletable() {
    // Synthetic state alteration models absence after a future archival
    // mechanism. Stage 17 itself has no forgetting/deletion operation.
    let mut m=Memory::new();
    for id in ["root","old","new"] {m.insert(StateToken{id:id.into(),vector:vec![1.,0.]}).unwrap();}
    m.adaptive_acquisition_start(request("s",InformationNeed::RetrievalFailure,Some("root"))).unwrap();
    let a=advance(&mut m,"s",&[global()]);
    assert_eq!(a.outcome,AttemptOutcome::InternalCandidates{candidate_ids:vec!["new".into()]});
    m.states.remove("new");m.token_dynamics.remove("new");
    m.states.remove("root");m.token_dynamics.remove("root");
    let p=m.adaptive_acquisition_plan("s",&[graph(),global()]).unwrap();
    assert!(p.excluded.iter().any(|e|e.reason==ExclusionReason::MissingAnchor));
    assert_eq!(advance(&mut m,"s",&[graph(),global()]).outcome,
        AttemptOutcome::InternalCandidates{candidate_ids:vec!["old".into()]});
    m.validate_state_metadata().unwrap();
}
