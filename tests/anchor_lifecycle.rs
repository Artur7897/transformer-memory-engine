use transformer_memory_engine::{
    anchor_lifecycle::{AnchorAssessment as A, AnchorEvidence, AnchorPolicy, AnchorRegistration,
        AnchorReview, AnchorStrategy, AnchorSubject},
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    experience::EvidenceSource,
    maintenance::{MaintenanceFindingKind, MaintenanceMode, MaintenanceSignal},
    state_container,
    text_abstraction::TextAbstractionRequest,
    text_ingestion::{TextDocument, TextSegment},
    token_architecture::{TokenKind, TokenInertia},
    Memory, StateToken,
};
use std::collections::BTreeMap;

fn token() -> AnchorSubject { AnchorSubject::Token { token_id:"event".into() } }
fn edge() -> AnchorSubject { AnchorSubject::Relation { from:"trigger".into(),to:"event".into() } }
fn fixture() -> Memory {
    let mut m=Memory::new();
    for id in ["trigger","event"] {
        m.insert(StateToken{id:id.into(),vector:vec![1.,0.]}).unwrap();
    }
    m.set_token_kind("event",TokenKind::Memory).unwrap();
    m.set_token_dynamics("event",0.0,0.9).unwrap();
    m.set_retention_estimate("event",0.9).unwrap();
    m.set_token_inertia("event",TokenInertia {activation:0.,stability:0.5,retention:0.5}).unwrap();
    m.reinforce("trigger","event",0.9).unwrap();
    m.set_relation_inertia("trigger","event",0.5).unwrap();
    m
}
fn ev(m:&mut Memory,id:&str,source:&str,time:i64) {
    m.record_contextual_evidence(ContextualEvidenceRecord{
        schema_version:CONTEXTUAL_EVIDENCE_SCHEMA_VERSION,id:id.into(),from:"trigger".into(),to:"event".into(),
        occurred:false, observed_at_unix_ms:time, available_at_unix_ms:time,
        source:EvidenceSource::VerifiedToolResult,reference:source.into(),context:BTreeMap::new(),
    }).unwrap();
}
fn evidence(id:&str) -> AnchorEvidence { AnchorEvidence::Contextual{id:id.into()} }
fn policy(strategy:AnchorStrategy) -> AnchorPolicy {
    // Experimental fixture, deliberately not the production calibration.
    AnchorPolicy{strategy,release_threshold:0.3,restore_threshold:0.75,minimum_reviews:2}
}
fn register(m:&mut Memory,subject:AnchorSubject,strategy:AnchorStrategy) {
    m.register_significance_anchor(AnchorRegistration{subject,policy:policy(strategy),
        evidence:evidence("initial"),created_at_unix_ms:1,reason:"Exceptional experience".into()}).unwrap();
}
fn review(subject:AnchorSubject,id:&str,time:i64,assessment:A,target:Option<f32>) -> AnchorReview {
    AnchorReview{id:format!("review-{id}"),subject,evidence:evidence(id),reviewed_at_unix_ms:time,
        assessment,target,reason:"New assessed evidence".into()}
}
fn strength(m:&Memory,s:&AnchorSubject) -> (bool,Option<f32>) {
    let a=m.significance_anchor(s).unwrap(); (a.active,a.strength)
}
fn approximately(a:f32,b:f32) { assert!((a-b).abs()<0.00001,"{a} != {b}"); }

#[test]
fn binary_token_releases_gradually_without_touching_activation_retention_or_structural_flag() {
    let mut m=fixture();
    m.set_anchor("event",true).unwrap();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,token(),AnchorStrategy::Binary);
    ev(&mut m,"a","case-a",2); ev(&mut m,"b","case-b",3);
    let r=m.review_significance_anchor(review(token(),"a",2,A::Relativize,Some(0.))).unwrap();
    approximately(r.score_after,0.45); assert!(r.active_after);
    let r=m.review_significance_anchor(review(token(),"b",3,A::Relativize,Some(0.))).unwrap();
    approximately(r.score_after,0.225); assert!(!r.active_after);
    assert_eq!(strength(&m,&token()),(false,None));
    assert_eq!(m.is_anchor("event"),Some(true));
    assert_eq!(m.dynamics("event").unwrap().activation,0.);
    assert_eq!(m.retention_estimate("event"),Some(0.9));
}

#[test]
fn continuous_token_separates_significance_from_stability_and_retention() {
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,token(),AnchorStrategy::Continuous{initial_strength:0.9});
    ev(&mut m,"a","case-a",2); ev(&mut m,"b","case-b",3);
    m.review_significance_anchor(review(token(),"a",2,A::Relativize,Some(0.))).unwrap();
    m.review_significance_anchor(review(token(),"b",3,A::Relativize,Some(0.))).unwrap();
    let (active,s)=strength(&m,&token());
    assert!(!active); approximately(s.unwrap(),0.225);
    approximately(m.dynamics("event").unwrap().stability,0.9);
    assert_eq!(m.retention_estimate("event"),Some(0.9));
    assert_eq!(m.dynamics("event").unwrap().activation,0.);
    assert_eq!(m.is_anchor("event"),Some(false));
}

#[test]
fn relation_anchor_is_directional_and_mode_a_and_b_are_independent() {
    for mode in [AnchorStrategy::Binary,AnchorStrategy::Continuous{initial_strength:0.9}] {
        let mut m=fixture();
        ev(&mut m,"initial","case-zero",1);
        register(&mut m,edge(),mode);
        let reversed=AnchorSubject::Relation{from:"event".into(),to:"trigger".into()};
        assert!(m.significance_anchor(&reversed).is_none());
        assert!(m.significance_anchor(&token()).is_none());
        ev(&mut m,"a","case-a",2); ev(&mut m,"b","case-b",3);
        m.review_significance_anchor(review(edge(),"a",2,A::Relativize,Some(0.))).unwrap();
        m.review_significance_anchor(review(edge(),"b",3,A::Relativize,Some(0.))).unwrap();
        let k=serde_json::to_string(&("trigger","event")).unwrap();
        match mode {
            AnchorStrategy::Binary => approximately(m.relations[&k].weight,0.225),
            AnchorStrategy::Continuous{..} => approximately(m.relations[&k].weight,0.9),
        }
        assert!(!strength(&m,&edge()).0);
        assert!(m.states.contains_key("event"));
        approximately(m.dynamics("event").unwrap().stability,0.9);
    }
}

#[test]
fn wrong_single_review_does_not_remove_anchor_and_reversal_can_restore_it() {
    let mut m=fixture();
    m.set_relation_inertia("trigger","event",0.).unwrap();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,edge(),AnchorStrategy::Continuous{initial_strength:0.9});
    for (i,id) in ["a","b","c","d","e","f"].iter().enumerate() {
        ev(&mut m,id,&format!("independent-{id}"),2+i as i64);
    }
    assert!(m.review_significance_anchor(review(edge(),"a",2,A::Relativize,Some(0.))).unwrap().active_after);
    assert!(m.review_significance_anchor(review(edge(),"b",3,A::Reaffirm,Some(1.))).unwrap().active_after);
    assert!(m.review_significance_anchor(review(edge(),"c",4,A::Relativize,Some(0.))).unwrap().active_after);
    assert!(!m.review_significance_anchor(review(edge(),"d",5,A::Relativize,Some(0.))).unwrap().active_after);
    assert!(!m.review_significance_anchor(review(edge(),"e",6,A::Reaffirm,Some(1.))).unwrap().active_after);
    assert!(m.review_significance_anchor(review(edge(),"f",7,A::Reaffirm,Some(1.))).unwrap().active_after);
}

#[test]
fn inconclusive_review_does_not_change_score_or_trigger_transition() {
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,edge(),AnchorStrategy::Continuous{initial_strength:0.9});
    ev(&mut m,"a","case-a",2);
    let r=m.review_significance_anchor(review(edge(),"a",2,A::Inconclusive,None)).unwrap();
    assert_eq!(r.decisive_review_count,0);
    approximately(r.score_after,0.9);
    assert!(r.active_after);
}

#[test]
fn repeated_future_and_model_only_evidence_fail_without_mutation() {
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,edge(),AnchorStrategy::Binary);
    ev(&mut m,"a","case-a",2); ev(&mut m,"copy","case-a",3);
    ev(&mut m,"future","future-source",100);
    ev(&mut m,"model","model-source",4);
    m.contextual_evidence.get_mut("model").unwrap().source=EvidenceSource::ModelStatement;
    m.review_significance_anchor(review(edge(),"a",2,A::Relativize,Some(0.))).unwrap();
    let snapshot=serde_json::to_value(&m).unwrap();
    assert!(m.review_significance_anchor(review(edge(),"copy",3,A::Relativize,Some(0.))).is_err());
    assert!(m.review_significance_anchor(review(edge(),"future",5,A::Relativize,Some(0.))).is_err());
    assert!(m.review_significance_anchor(review(edge(),"model",4,A::Relativize,Some(0.))).is_err());
    assert_eq!(snapshot,serde_json::to_value(&m).unwrap());
}

#[test]
fn ten_years_without_reviews_do_not_create_mutation_or_unprompted_activation() {
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,edge(),AnchorStrategy::Continuous{initial_strength:0.9});
    let snapshot=serde_json::to_value(&m).unwrap();
    let after_ten_years=10_i64*365*24*60*60*1000;
    let _=m.perception_profile_as_of(after_ten_years);
    let _=m.maintenance_assess(MaintenanceMode::Reflection,MaintenanceSignal::Routine,100).unwrap();
    assert_eq!(snapshot,serde_json::to_value(&m).unwrap());
    assert_eq!(m.dynamics("event").unwrap().activation,0.);
}

#[test]
fn active_anchor_prevents_legacy_abstraction_and_dissolution_does_not_delete_sources() {
    let mut m=Memory::new();
    for (root,segment) in [("root-a","event"),("root-b","other")] {
        m.ingest_text(&TextDocument{anchor_id:root.into(),title:"test".into(),source:"same".into(),
            anchor_vector:vec![1.,0.],segments:vec![TextSegment{id:segment.into(),text:"same text".into(),vector:vec![1.,0.]}]}).unwrap();
    }
    m.insert(StateToken{id:"trigger".into(),vector:vec![1.,0.]}).unwrap();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,token(),AnchorStrategy::Continuous{initial_strength:0.9});
    let req=TextAbstractionRequest{source_token_ids:vec!["event".into(),"other".into()],
        proposed_text:"summary".into(),proposed_source:"new".into()};
    assert!(m.text_abstraction_preview(&req).is_err());
    let report=m.maintenance_assess(MaintenanceMode::Reflection,MaintenanceSignal::Routine,100).unwrap();
    assert!(!report.findings.iter().any(|f| f.kind==MaintenanceFindingKind::ExactTextDuplicate));
    ev(&mut m,"a","case-a",2); ev(&mut m,"b","case-b",3);
    m.review_significance_anchor(review(token(),"a",2,A::Relativize,Some(0.))).unwrap();
    m.review_significance_anchor(review(token(),"b",3,A::Relativize,Some(0.))).unwrap();
    assert!(!strength(&m,&token()).0);
    assert!(m.text_abstraction_preview(&req).is_ok());
    assert_eq!(m.text_memories["event"].text,"same text");
}

#[test]
fn versioned_persistence_retains_anchor_history_and_rejects_rewritten_decision() {
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000003";
    let p=dir.path().join(format!("{id}.tme"));
    let mut m=fixture();
    state_container::create(&p,id,"ANCHOR_TEST",&m).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),1);
    ev(&mut m,"initial","case-zero",1); register(&mut m,edge(),AnchorStrategy::Continuous{initial_strength:0.9});
    ev(&mut m,"a","case-a",2);
    m.review_significance_anchor(review(edge(),"a",2,A::Relativize,Some(0.))).unwrap();
    state_container::update(&p,id,"ANCHOR_TEST",|v| { *v=m; Ok(()) }).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),3);
    let restored=state_container::load(&p,id,"ANCHOR_TEST").unwrap();
    assert_eq!(restored.significance_anchor(&edge()).unwrap().reviews.len(),1);
    assert!(restored.save(&dir.path().join("legacy.json")).is_err());
    let mut json=serde_json::to_value(&restored).unwrap();
    let map=json["significance_anchors"].as_object_mut().unwrap();
    map.values_mut().next().unwrap()["active"]=serde_json::json!(false);
    let damaged:Memory=serde_json::from_value(json).unwrap();
    assert!(damaged.validate_state_metadata().is_err());
}

#[test]
fn different_references_with_declared_shared_ancestor_cannot_count_twice() {
    use transformer_memory_engine::evidence_dependencies::DependencyKind;
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1);
    register(&mut m,edge(),AnchorStrategy::Continuous{initial_strength:0.9});
    ev(&mut m,"root","shared-root",2);
    ev(&mut m,"a","different-a",3);
    ev(&mut m,"b","different-b",3);
    m.record_evidence_dependency("a","root",DependencyKind::DerivedFrom).unwrap();
    m.record_evidence_dependency("b","root",DependencyKind::CopiedFrom).unwrap();
    m.review_significance_anchor(review(edge(),"a",3,A::Relativize,Some(0.))).unwrap();
    let before=serde_json::to_value(&m).unwrap();
    assert!(m.review_significance_anchor(review(edge(),"b",4,A::Relativize,Some(0.))).is_err());
    assert_eq!(before,serde_json::to_value(&m).unwrap());
}

#[test]
fn bridge_register_and_review_are_versioned_and_readable() {
    use serde_json::json;
    use std::process::Command;
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000004";
    let p=dir.path().join(format!("{id}.tme"));
    let mut m=fixture();
    ev(&mut m,"initial","case-zero",1); ev(&mut m,"a","case-a",2);
    state_container::create(&p,id,"CLI_TEST",&m).unwrap();
    let run=|cmd:&str,payload:Option<serde_json::Value>| {
        let input=dir.path().join("input.json");
        if let Some(data)=payload { std::fs::write(&input,serde_json::to_vec(&data).unwrap()).unwrap(); }
        let arg=if cmd=="list" {std::ffi::OsStr::new("-")} else {input.as_os_str()};
        let result=Command::new(env!("CARGO_BIN_EXE_anchor-lifecycle-bridge"))
            .arg(cmd).arg(dir.path()).arg(id).arg("CLI_TEST").arg(arg).output().unwrap();
        assert!(result.status.success(),"{}: {}",cmd,String::from_utf8_lossy(&result.stderr));
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    run("register",Some(serde_json::to_value(AnchorRegistration{subject:edge(),
        policy:policy(AnchorStrategy::Continuous{initial_strength:0.9}),evidence:evidence("initial"),
        created_at_unix_ms:1,reason:"Exceptional".into()}).unwrap()));
    let receipt=run("review",Some(serde_json::to_value(review(edge(),"a",2,A::Relativize,Some(0.))).unwrap()));
    assert_eq!(receipt["active_after"],json!(true));
    let out=run("list",None);
    assert_eq!(out[0]["registration"]["subject"]["kind"],"relation");
    assert_eq!(out[0]["reviews"].as_array().unwrap().len(),1);
}

#[test]
fn firsthand_experience_can_anchor_an_existing_trigger_and_survive_v2_upgrade() {
    use transformer_memory_engine::experience_context::{ExperienceInput, EpistemicPerspective,
        Participation, SourceKind, PerceptionCue, PerceptionChannel};
    let mut m=Memory::new();
    m.begin_runtime_session("session-a","runtime-a",Some("model-a"),100).unwrap();
    m.confirm_runtime_session("session-a",200).unwrap();
    m.ingest_experience(ExperienceInput{
        id:"own-event".into(),episode_id:"episode".into(),token_id:"event".into(),
        session_id:"session-a".into(),perspective:EpistemicPerspective::Experienced,
        participation:Participation::Actor,source_kind:SourceKind::RuntimeAction,
        source_reference:"fixture:own-action".into(),informant:None,event_at_unix_ms:Some(110),
        observed_at_unix_ms:110,available_at_unix_ms:111,recorded_at_unix_ms:112,confidence:None,
        cues:vec![PerceptionCue{channel:PerceptionChannel::Interaction,feature:"backup_integrity".into(),attention:0.9}],
        related_experience_ids:vec![],creative_process:None
    },&TextDocument{anchor_id:"episode-root".into(),title:"Unexpected incident".into(),
        source:"fixture:own-action".into(),anchor_vector:vec![1.,0.],
        segments:vec![TextSegment{id:"event".into(),text:"Unexpected incident".into(),vector:vec![1.,0.]}]}).unwrap();
    m.insert(StateToken{id:"trigger".into(),vector:vec![1.,0.]}).unwrap();
    m.connect_experience("trigger","own-event",0.9).unwrap();
    let dir=tempfile::tempdir().unwrap();
    let id="b0050000-0000-4000-8000-000000000005";
    let p=dir.path().join(format!("{id}.tme"));
    state_container::create(&p,id,"EXPERIENCE_ANCHOR_TEST",&m).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),2);
    state_container::update(&p,id,"EXPERIENCE_ANCHOR_TEST",|m| {
        m.register_significance_anchor(AnchorRegistration{subject:edge(),
            policy:policy(AnchorStrategy::Continuous{initial_strength:0.9}),
            evidence:AnchorEvidence::Experience{id:"own-event".into()},
            created_at_unix_ms:113,reason:"Important learned connection".into()})
            .map_err(std::io::Error::other)
    }).unwrap();
    assert_eq!(u32::from_le_bytes(std::fs::read(&p).unwrap()[8..12].try_into().unwrap()),3);
    let restored=state_container::load(&p,id,"EXPERIENCE_ANCHOR_TEST").unwrap();
    assert!(restored.significance_anchor(&edge()).unwrap().active);
    assert_eq!(restored.experiences_for_token("event")[0].input.perspective,EpistemicPerspective::Experienced);
    assert_eq!(restored.is_anchor("episode-root"),Some(true));
}
