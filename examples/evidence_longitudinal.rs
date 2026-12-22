//! Phase 3: actual historical evidence analysis and descriptive validation.
//! No LLM, simulated truth detector, autonomous decision or live operation.
use serde::Serialize;
use std::collections::BTreeMap;
use transformer_memory_engine::{
    abstraction::AbstractionCandidate,
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    dependency_audit::DependencyAuditReport,
    evidence_dependencies::DependencyKind,
    experience::EvidenceSource,
    reflect_contextual::ContextualReflectPreview,
    state_container,
    validation::ValidationReport,
    Memory, StateToken,
};

const DAY: i64 = 86_400_000;
const DISCOVERY: i64 = 5 * DAY;
const RETURN: i64 = 5 * 365 * DAY;
const FROM: &str = "method-a";
const TO: &str = "verified-recovery";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scenario {
    CleanReversal,
    CopiedHistory,
    ModelStatements,
    RawAdjacency,
    SameDirection,
    Balanced,
}

const SCENARIOS: &[Scenario] = &[
    Scenario::CleanReversal, Scenario::CopiedHistory, Scenario::ModelStatements,
    Scenario::RawAdjacency, Scenario::SameDirection, Scenario::Balanced,
];

fn record(m: &mut Memory, id: &str, reference: &str, version: &str, mode: &str,
    occurred: bool, observed: i64, available: i64, source: EvidenceSource,
    raw_adjacency: bool) -> Result<(), String> {
    let mut context = BTreeMap::from([
        ("interface_version".into(),version.into()),
        ("mode".into(),mode.into()),
        // Supplied by the fixture; the engine does not infer a composite scope.
        ("scope".into(),format!("{version}/{mode}")),
    ]);
    if raw_adjacency {
        context.insert("observation_kind".into(),"execution_adjacency".into());
    }
    m.record_contextual_evidence(ContextualEvidenceRecord {
        schema_version: CONTEXTUAL_EVIDENCE_SCHEMA_VERSION, id:id.into(),
        from:FROM.into(),to:TO.into(),occurred,
        observed_at_unix_ms:observed,available_at_unix_ms:available,
        source,reference:reference.into(),context,
    })
}

fn initial() -> Result<Memory,String> {
    let mut m = Memory::new();
    m.insert(StateToken{id:FROM.into(),vector:vec![1.,0.]})?;
    m.insert(StateToken{id:TO.into(),vector:vec![0.,1.]})?;
    // Separate association, not a probability or confirmation.
    m.reinforce(FROM,TO,0.8)?;
    for (i,(id,mode,success)) in [
        ("v1-normal-1","normal",true),("v1-normal-2","normal",true),
        ("v1-restricted-1","restricted",false),("v1-restricted-2","restricted",false),
    ].iter().enumerate() {
        let t=(i as i64+1)*DAY;
        record(&mut m,id,&format!("fixture:{id}"),"v1",mode,*success,t,t,
            EvidenceSource::VerifiedToolResult,false)?;
    }
    Ok(m)
}

fn discovery(m:&Memory)->Result<AbstractionCandidate,String> {
    let list=m.abstraction_candidates_as_of(FROM,TO,"mode",DISCOVERY)?;
    if list.len()!=1 {return Err("Expected one discovery candidate".into());}
    Ok(list.into_iter().next().unwrap())
}

fn add_later(m:&mut Memory,scenario:Scenario)->Result<(),String> {
    let outcomes=match scenario {
        Scenario::SameDirection=>[true,true,false,false],
        Scenario::Balanced=>[true,false,true,false],
        _=>[false,false,true,true],
    };
    for (i,(mode,success)) in ["normal","normal","restricted","restricted"].into_iter().zip(outcomes).enumerate() {
        let t=RETURN+(i as i64+1)*DAY;
        let id=format!("v2-new-{i}");
        record(m,&id,&format!("fixture:{id}"),"v2",mode,success,t,t,
            EvidenceSource::VerifiedToolResult,false)?;
    }
    // A delayed result, observed already on day 8 of year five, is not
    // available until day 30. Both groups receive a new opposite outcome.
    for (mode,success) in [("normal",false),("restricted",true)] {
        let id=format!("delayed-{mode}");
        record(m,&id,&format!("fixture:{id}"),"v2",mode,success,
            RETURN+8*DAY,RETURN+30*DAY,EvidenceSource::VerifiedToolResult,false)?;
    }
    if matches!(scenario,Scenario::CopiedHistory|Scenario::ModelStatements|Scenario::RawAdjacency) {
        for i in 0..3 {
            for (mode,success,parent) in [
                ("normal",true,"v1-normal-1"),("restricted",false,"v1-restricted-1")
            ] {
                let t=RETURN+(5+i as i64)*DAY;
                let id=format!("noise-{mode}-{i}");
                let reference=if scenario==Scenario::CopiedHistory {format!("fixture:{parent}")}
                    else {format!("fixture:{id}")};
                let source=if scenario==Scenario::ModelStatements {EvidenceSource::ModelStatement}
                    else {EvidenceSource::VerifiedToolResult};
                record(m,&id,&reference,"v2",mode,success,t,t,source,scenario==Scenario::RawAdjacency)?;
                if scenario==Scenario::CopiedHistory {
                    // The common source exists at ingestion; its explicit ancestry
                    // is discovered later. Preserve that time boundary.
                    m.record_timed_evidence_dependency(&id,parent,DependencyKind::CopiedFrom,RETURN+20*DAY)?;
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone,Debug,PartialEq,Serialize)]
struct Point {
    name:&'static str,
    cutoff_unix_ms:i64,
    validation:ValidationReport,
    dependency_audit:DependencyAuditReport,
    by_mode:ContextualReflectPreview,
    by_scope:ContextualReflectPreview,
    eligible_model_statements:usize,
    eligible_adjacency_records:usize,
    delayed_records_available:usize,
}

fn point(m:&Memory,c:&AbstractionCandidate,name:&'static str,at:i64)->Result<Point,String> {
    let raw=m.contextual_evidence_as_of(at);
    let eligible_model_statements=raw.iter().filter(|e|e.from==FROM&&e.to==TO
        &&e.source==EvidenceSource::ModelStatement&&!e.is_execution_adjacency()).count();
    let eligible_adjacency_records=raw.iter().filter(|e|e.from==FROM&&e.to==TO&&e.is_execution_adjacency()).count();
    let delayed_records_available=raw.iter().filter(|e|e.id.starts_with("delayed-")).count();
    Ok(Point{
        name,cutoff_unix_ms:at,validation:m.validate_abstraction_as_of(c,at)?,
        dependency_audit:m.audit_abstraction_dependencies_as_of(c,at)?,
        by_mode:m.reflect_contextual_as_of(FROM,TO,"mode",at)?,
        by_scope:m.reflect_contextual_as_of(FROM,TO,"scope",at)?,
        eligible_model_statements,eligible_adjacency_records,delayed_records_available,
    })
}

fn reload(m:&Memory)->Result<Memory,String> {
    const ID:&str="c3000000-0000-4000-8000-000000000001";
    let dir=tempfile::tempdir().map_err(|e|e.to_string())?;
    let path=dir.path().join(format!("{ID}.tme"));
    state_container::create(&path,ID,"EVIDENCE_LAB",m).map_err(|e|e.to_string())?;
    let restored=state_container::load(&path,ID,"EVIDENCE_LAB").map_err(|e|e.to_string())?;
    if serde_json::to_value(m).map_err(|e|e.to_string())?
        !=serde_json::to_value(&restored).map_err(|e|e.to_string())? {
        return Err("Persistence round-trip changed evidence".into());
    }
    Ok(restored)
}

#[derive(Clone,Debug,PartialEq,Serialize)]
struct Run {
    scenario:Scenario,
    discovery:AbstractionCandidate,
    historical_candidate_preserved:bool,
    analyses_read_only:bool,
    points:Vec<Point>,
    final_sha256:String,
}

fn run(scenario:Scenario,resume:bool)->Result<Run,String> {
    let mut m=initial()?;
    let c=discovery(&m)?;
    let old_quality=m.analyze_evidence_quality_as_of(FROM,TO,DISCOVERY)?;
    let old_scope=m.analyze_context_as_of(FROM,TO,"scope",DISCOVERY)?;
    if resume {m=reload(&m)?;}
    add_later(&mut m,scenario)?;
    if resume {m=reload(&m)?;}
    let before=serde_json::to_value(&m).map_err(|e|e.to_string())?;
    // Reconstruct the earlier evidence view after all future records are present.
    // The full reflection.metrics inside the composite is a current-state view,
    // so only time-scoped fields are used for historical comparison.
    let historical_candidate_preserved=c==discovery(&m)?
        &&old_quality==m.analyze_evidence_quality_as_of(FROM,TO,DISCOVERY)?
        &&old_scope==m.analyze_context_as_of(FROM,TO,"scope",DISCOVERY)?;
    let mut points=Vec::new();
    for (name,day) in [("one_group",2),("fresh_checks",4),("late_reports",10),
        ("ancestry_discovered",20),("delayed_result",30)] {
        points.push(point(&m,&c,name,RETURN+day*DAY)?);
    }
    let analyses_read_only=before==serde_json::to_value(&m).map_err(|e|e.to_string())?;
    if !historical_candidate_preserved||!analyses_read_only {
        return Err("Historical view or read-only analysis changed".into());
    }
    // No truth or authority promotion is performed; no candidate is committed.
    m.validate_evidence_graph()?;
    m.validate_state_metadata()?;
    use sha2::{Digest,Sha256};
    let final_sha256=format!("{:x}",Sha256::digest(serde_json::to_vec(&m).map_err(|e|e.to_string())?));
    Ok(Run{scenario,discovery:c,historical_candidate_preserved,analyses_read_only,points,final_sha256})
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut runs=Vec::new();
    for &s in SCENARIOS {
        let a=run(s,false)?;let b=run(s,true)?;
        if a!=b {return Err("Save/reload evidence replay diverged".into());}
        runs.push(b);
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.evidence.longitudinal.v1",
        "scope":"synthetic observation data; actual TME descriptive analyses",
        "elapsed_years":5,"resume_matches_continuous":true,"runs":runs,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use transformer_memory_engine::validation::ValidationDirection;
    use super::*;
    fn at<'a>(r:&'a Run,name:&str)->&'a Point {r.points.iter().find(|p|p.name==name).unwrap()}

    #[test]
    fn new_conditions_reverse_old_candidate_without_rewriting_history() {
        let r=run(Scenario::CleanReversal,false).unwrap();
        assert_eq!(r.discovery.status,"unverified_candidate");
        assert_eq!(at(&r,"one_group").validation.direction,ValidationDirection::InsufficientNewEvidence);
        let fresh=at(&r,"fresh_checks");
        assert_eq!(fresh.validation.direction,ValidationDirection::OppositeDirection);
        assert!(fresh.by_mode.review_required);
        assert!(!fresh.by_scope.review_required);
        assert!(r.historical_candidate_preserved&&r.analyses_read_only);
    }

    #[test]
    fn copied_history_can_flip_raw_direction_but_provenance_flags_it() {
        let r=run(Scenario::CopiedHistory,true).unwrap();
        let raw=at(&r,"late_reports");let known=at(&r,"ancestry_discovered");
        assert_eq!(raw.validation.direction,ValidationDirection::SameDirection);
        assert_eq!(raw.by_mode.evidence_quality.repeated_reference_groups,2);
        assert!(!raw.dependency_audit.overlap_detected);
        assert_eq!(raw.dependency_audit.future_links_excluded,6);
        assert!(known.dependency_audit.overlap_detected);
        assert_eq!(known.dependency_audit.shared_ancestor_ids.len(),2);
        assert!(!known.dependency_audit.independence_established);
        // Current descriptive rates count stored records, even with known ancestry.
        assert_eq!(known.validation.direction,ValidationDirection::SameDirection);
    }

    #[test]
    fn model_statements_and_raw_execution_adjacency_are_distinct() {
        let model=run(Scenario::ModelStatements,false).unwrap();
        let raw=run(Scenario::RawAdjacency,false).unwrap();
        assert_eq!(at(&model,"late_reports").eligible_model_statements,6);
        assert_eq!(at(&model,"late_reports").validation.direction,ValidationDirection::SameDirection);
        assert_eq!(at(&raw,"late_reports").eligible_adjacency_records,6);
        assert_eq!(at(&raw,"late_reports").validation.direction,ValidationDirection::OppositeDirection);
    }

    #[test]
    fn delayed_availability_is_not_observation_time() {
        let r=run(Scenario::CopiedHistory,false).unwrap();
        assert_eq!(at(&r,"late_reports").delayed_records_available,0);
        assert_eq!(at(&r,"ancestry_discovered").delayed_records_available,0);
        assert_eq!(at(&r,"delayed_result").delayed_records_available,2);
        assert_eq!(at(&r,"delayed_result").validation.direction,ValidationDirection::NoDifference);
    }

    #[test]
    fn same_direction_and_no_difference_controls_are_distinguished() {
        let a=run(Scenario::SameDirection,false).unwrap();
        let b=run(Scenario::Balanced,false).unwrap();
        assert_eq!(at(&a,"fresh_checks").validation.direction,ValidationDirection::SameDirection);
        assert_eq!(at(&b,"fresh_checks").validation.direction,ValidationDirection::NoDifference);
        assert!(!at(&a,"fresh_checks").dependency_audit.independence_established);
    }

    #[test]
    fn altered_discovery_rejected_and_checkpoint_replay_identical() {
        let m=initial().unwrap();let mut c=discovery(&m).unwrap();
        c.left_observed+=1;
        assert!(m.validate_abstraction_as_of(&c,RETURN).is_err());
        for &s in SCENARIOS {
            assert_eq!(run(s,false).unwrap(),run(s,true).unwrap());
        }
    }
}
