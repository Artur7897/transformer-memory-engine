use transformer_memory_engine::{
    experience_context::{CreativeAction, CreativeProcess, EpistemicPerspective as P, ExperienceInput,
        ExperienceQuery, Participation as Role, PerceptionChannel as Channel, PerceptionCue,
        PreferenceReview, SessionEnd, SourceKind as Src},
    maintenance::{MaintenanceMode, MaintenanceSignal, MaintenanceFindingKind},
    state_container,
    text_abstraction::TextAbstractionRequest,
    text_ingestion::{TextDocument, TextSegment},
    Memory, StateToken,
};

fn fixture() -> Memory {
    let mut m = Memory::new();
    m.begin_runtime_session("session-a", "runtime-a", Some("model-a"), 100).unwrap();
    m.confirm_runtime_session("session-a", 200).unwrap();
    m
}

fn input(id: &str, at: i64) -> ExperienceInput {
    ExperienceInput {
        id: id.into(), token_id: format!("token-{id}"), episode_id: "episode-a".into(),
        session_id: "session-a".into(),
        perspective: P::Experienced, participation: Role::Actor, source_kind: Src::RuntimeAction,
        source_reference: "fixture:maintenance-incident".into(), informant: None,
        event_at_unix_ms: Some(at - 2), observed_at_unix_ms: at - 1,
        available_at_unix_ms: at, recorded_at_unix_ms: at, confidence: None,
        cues: vec![PerceptionCue { channel: Channel::Interaction, feature: "backup_integrity".into(), attention: 0.8 }],
        related_experience_ids: vec![], creative_process: None,
    }
}

fn document(e: &ExperienceInput) -> TextDocument {
    TextDocument {
        anchor_id: format!("anchor-{}", e.id),
        source: e.source_reference.clone(),
        title: "Incident".into(),
        anchor_vector: vec![1.0, 0.0],
        segments: vec![TextSegment { id: e.token_id.clone(), text: "Backup verification failed.".into(), vector: vec![1.0,0.0] }],
    }
}

fn add(m: &mut Memory, e: ExperienceInput) -> Result<(), String> {
    let d = document(&e);
    m.ingest_experience(e, &d)
}

fn query(cutoff: i64) -> ExperienceQuery {
    ExperienceQuery { token_id: None, episode_id: None, perspective: None,
        channel: None, feature: None, cutoff_unix_ms: cutoff, limit: 100 }
}

#[test]
fn same_content_keeps_distinct_self_and_external_perspectives() {
    let mut m = fixture();
    add(&mut m, input("self", 120)).unwrap();
    let mut read = input("read", 150);
    read.perspective = P::Read;
    read.participation = Role::Recipient;
    read.source_kind = Src::Document;
    read.event_at_unix_ms = Some(50); // learned about a pre-runtime event
    add(&mut m, read).unwrap();
    let view = m.experience_query(&query(200)).unwrap();
    assert_eq!(view.total, 2);
    assert_eq!(view.results[0].text, view.results[1].text);
    assert!(view.results[0].experience.input.is_autobiographical());
    assert!(!view.results[1].experience.input.is_autobiographical());
    let mut own = query(200);
    own.perspective = Some(P::Experienced);
    assert_eq!(m.experience_query(&own).unwrap().total, 1);
    // Retrieval uses the ordinary token graph; provenance is a separate field.
    m.insert(StateToken { id: "trigger".into(), vector: vec![1.,0.] }).unwrap();
    m.connect_experience("trigger", "self", 0.7).unwrap();
    assert!(m.connect_experience("trigger", "self", 0.7).is_err());
    let batch = m.learning_b_semantic_preview("trigger", &[1.,0.], 2, 5).unwrap();
    assert_eq!(batch.candidates[0].token_id, "token-self");
    assert_eq!(m.experiences_for_token("token-self")[0].input.perspective, P::Experienced);
}

#[test]
fn offline_event_does_not_become_own_experience_on_recovery() {
    let mut m = fixture();
    add(&mut m,input("first",150)).unwrap();
    m.end_runtime_session("session-a",SessionEnd::Interrupted).unwrap();
    m.begin_runtime_session("session-b","runtime-a",Some("model-b"),1_000).unwrap();
    m.confirm_runtime_session("session-b",1_100).unwrap();
    assert_eq!(m.confirmed_runtime_ms(1_100),200);
    let mut recovered = input("offline",1_050);
    recovered.session_id = "session-b".into();
    recovered.event_at_unix_ms = Some(500);
    let before = serde_json::to_value(&m).unwrap();
    assert!(add(&mut m,recovered.clone()).is_err());
    assert_eq!(serde_json::to_value(&m).unwrap(),before);
    recovered.perspective = P::Communicated;
    recovered.participation = Role::Recipient;
    recovered.source_kind = Src::HumanReport;
    recovered.informant = Some("operator".into());
    add(&mut m,recovered).unwrap();
    let v = m.experience_query(&query(1_100)).unwrap();
    assert_eq!(v.results[0].model_id,Some("model-a"));
    assert_eq!(v.results[1].model_id,Some("model-b"));
    assert_eq!(v.results[1].runtime_elapsed_at_observation_ms,149);
    assert_eq!(m.experience_query(&query(999)).unwrap().total,1);
}

#[test]
fn episode_lineage_and_creative_choices_survive_reassessment() {
    let mut m = fixture();
    let mut created = input("created",130);
    created.creative_process = Some(CreativeProcess { action:CreativeAction::Created,
        artifact_reference:"fixture:design-v1".into(),choices:vec!["blue".into()],
        rejected_alternatives:vec!["green".into()] });
    add(&mut m,created).unwrap();
    let mut inferred = input("interpretation",130);
    inferred.perspective=P::Inferred;
    inferred.participation=Role::None;
    inferred.source_kind=Src::Inference;
    inferred.related_experience_ids=vec!["created".into()];
    add(&mut m,inferred).unwrap();
    let mut q=query(200);
    q.episode_id=Some("episode-a".into());
    q.channel=Some(Channel::Interaction);
    q.feature=Some("backup_integrity".into());
    let v=m.experience_query(&q).unwrap();
    assert_eq!(v.results[0].experience.input.id,"created");
    assert_eq!(v.results[1].experience.input.related_experience_ids,vec!["created"]);
    assert_eq!(v.results[0].experience.input.creative_process.as_ref().unwrap().choices,vec!["blue"]);
    assert!(!v.results[1].experience.input.is_autobiographical());
}

#[test]
fn profile_update_requires_matching_new_evidence_and_does_not_rewrite_attention() {
    let mut m=fixture();
    add(&mut m,input("a",120)).unwrap();
    let a=PreferenceReview { id:"review-a".into(),evidence_experience_id:"a".into(),
        session_id:"session-a".into(),channel:Channel::Interaction,feature:"backup_integrity".into(),
        weight:0.4,reviewed_at_unix_ms:130,rationale:"Verified relevance".into() };
    m.review_perception_preference(a.clone()).unwrap();
    let mut duplicate=a.clone();
    duplicate.id="different-id".into();
    assert!(m.review_perception_preference(duplicate).is_err());
    add(&mut m,input("b",150)).unwrap();
    let mut b=a.clone(); b.id="review-b".into(); b.evidence_experience_id="b".into();
    b.reviewed_at_unix_ms=160; b.weight=0.9;
    let mut wrong=b.clone(); wrong.feature="not_observed".into();
    assert!(m.review_perception_preference(wrong).is_err());
    m.review_perception_preference(b).unwrap();
    assert_eq!(m.perception_profile_as_of(140)[0].weight,0.4);
    assert_eq!(m.perception_profile_as_of(200)[0].weight,0.9);
    assert_eq!(m.experiences_for_token("token-a")[0].input.cues[0].attention,0.8);
}

#[test]
fn invalid_interpretation_cannot_become_direct_experience_and_no_partial_write() {
    let mut m=fixture();
    let mut e=input("invalid",120);
    e.source_kind=Src::ModelReport;
    let before=serde_json::to_value(&m).unwrap();
    assert!(add(&mut m,e).is_err());
    assert_eq!(serde_json::to_value(&m).unwrap(),before);
    let mut e=input("future",210);
    assert!(add(&mut m,e.clone()).is_err());
    e.recorded_at_unix_ms=200;
    assert!(add(&mut m,e).is_err());
    assert_eq!(serde_json::to_value(&m).unwrap(),before);
    add(&mut m,input("valid",130)).unwrap();
    let after=serde_json::to_value(&m).unwrap();
    assert!(add(&mut m,input("valid",130)).is_err());
    assert_eq!(serde_json::to_value(&m).unwrap(),after);
}

#[test]
fn protected_originals_do_not_enter_legacy_abstraction() {
    let mut m=fixture();
    add(&mut m,input("a",120)).unwrap();
    add(&mut m,input("b",130)).unwrap();
    let report=m.maintenance_assess(MaintenanceMode::Reflection,MaintenanceSignal::Routine,100).unwrap();
    assert!(!report.findings.iter().any(|f| f.kind==MaintenanceFindingKind::ExactTextDuplicate));
    let req=TextAbstractionRequest { source_token_ids:vec!["token-a".into(),"token-b".into()],
        proposed_text:"Merged".into(),proposed_source:"fixture:summary".into() };
    assert!(m.text_abstraction_preview(&req).is_err());
    let mut extra=document(&input("a",120));
    extra.segments[0].id="untagged".into();
    assert!(m.ingest_text(&extra).is_err());
    m.text_memories.get_mut("token-a").unwrap().text="rewritten".into();
    assert!(m.validate_state_metadata().is_err());
}

#[test]
fn container_version_upgrade_and_persistence_remain_entity_bound() {
    let dir=tempfile::tempdir().unwrap();
    let uuid="b0050000-0000-4000-8000-000000000001";
    let p=dir.path().join(format!("{uuid}.tme"));
    state_container::create(&p,uuid,"TME_TEST",&Memory::new()).unwrap();
    let legacy=std::fs::read(&p).unwrap();
    assert_eq!(u32::from_le_bytes(legacy[8..12].try_into().unwrap()),1);
    state_container::update(&p,uuid,"TME_TEST",|m| {
        *m=fixture();
        add(m,input("a",120)).map_err(std::io::Error::other)
    }).unwrap();
    let modern=std::fs::read(&p).unwrap();
    assert_eq!(u32::from_le_bytes(modern[8..12].try_into().unwrap()),2);
    let m=state_container::load(&p,uuid,"TME_TEST").unwrap();
    assert_eq!(m.experience_query(&query(200)).unwrap().total,1);
    assert!(m.save(&dir.path().join("legacy.json")).is_err());
    assert!(state_container::load(&p,uuid,"OTHER").is_err());
    // An attempted invalid update leaves the original bytes intact.
    assert!(state_container::update(&p,uuid,"TME_TEST",|m| {
        m.text_memories.get_mut("token-a").unwrap().text="bad".into();
        Ok(())
    }).is_err());
    assert_eq!(std::fs::read(&p).unwrap(),modern);
}

#[test]
fn legacy_json_without_context_remains_readable() {
    let mut old=serde_json::to_value(Memory::new()).unwrap();
    old.as_object_mut().unwrap().remove("experience_context");
    let m:Memory=serde_json::from_value(old).unwrap();
    m.validate_state_metadata().unwrap();
    assert!(m.runtime_sessions().is_empty());
    assert_eq!(m.experience_query(&query(200)).unwrap().total,0);
}

#[test]
fn bridge_round_trip_exposes_perspective_in_json_query() {
    use serde_json::json;
    use std::process::Command;
    let dir=tempfile::tempdir().unwrap();
    let uuid="b0050000-0000-4000-8000-000000000002";
    let run=|command: &str, data: Option<serde_json::Value>| {
        let path=dir.path().join("input.json");
        if let Some(data)=data {
            std::fs::write(&path,serde_json::to_vec(&data).unwrap()).unwrap();
        }
        let arg=if path.exists() && !matches!(command,"create"|"timeline") { path.as_os_str() } else { std::ffi::OsStr::new("-") };
        let res=Command::new(env!("CARGO_BIN_EXE_experience-context-bridge"))
            .arg(command).arg(dir.path()).arg(uuid).arg("CLI_TEST").arg(arg).output().unwrap();
        assert!(res.status.success(),"{}: {}",command,String::from_utf8_lossy(&res.stderr));
        serde_json::from_slice::<serde_json::Value>(&res.stdout).unwrap()
    };
    run("create",None);
    run("session-begin",Some(json!({"id":"session-a","runtime_id":"fixture","model_id":"model-a","at_unix_ms":100})));
    run("session-confirm",Some(json!({"id":"session-a","at_unix_ms":200})));
    run("ingest",Some(json!({"experience": input("a",120), "document": {
        "anchor_id":"anchor-a","title":"Incident","anchor_vector":[1.0,0.0],
        "segment_id":"token-a","text":"Backup verification failed.","vector":[1.0,0.0]
    }})));
    let out=run("query",Some(json!({"cutoff_unix_ms":200,"limit":5})));
    assert_eq!(out["total"],1);
    assert_eq!(out["results"][0]["experience"]["input"]["perspective"],"experienced");
    assert_eq!(out["results"][0]["model_id"],"model-a");
    let mut search=Command::new(env!("CARGO_BIN_EXE_text-ingestion-bridge"));
    search.arg("search").arg(dir.path()).arg(uuid).arg("CLI_TEST");
    let search_path=dir.path().join("search.json");
    std::fs::write(&search_path,serde_json::to_vec(&json!({"anchor_id":"anchor-a","query_vector":[1.0,0.0],"max_depth":2,"limit":5})).unwrap()).unwrap();
    let result=search.arg(search_path).output().unwrap();
    assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
    let out:serde_json::Value=serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(out["results"][0]["experience_context"][0]["input"]["perspective"],"experienced");
}
