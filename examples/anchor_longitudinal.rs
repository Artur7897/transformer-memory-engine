//! Phase 2 laboratory. Actual provenance, anchor review, graph retrieval and
//! persisted TME. The scenario and semantic assessments are synthetic.
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use transformer_memory_engine::{
    anchor_lifecycle::{AnchorAssessment as A, AnchorEvidence, AnchorPolicy, AnchorRegistration,
        AnchorReview, AnchorStrategy, AnchorSubject},
    contextual_evidence::{ContextualEvidenceRecord, CONTEXTUAL_EVIDENCE_SCHEMA_VERSION},
    evidence_dependencies::DependencyKind,
    experience::EvidenceSource,
    experience_context::{EpistemicPerspective as P, ExperienceInput, ExperienceQuery,
        Participation, PerceptionChannel, PerceptionCue, SessionEnd, SourceKind},
    memory_levels::MemoryLevel,
    state_container,
    text_ingestion::{TextDocument, TextSegment},
    token_architecture::TokenInertia,
    Memory, StateToken,
};

const DAY: i64 = 86_400_000;
const RETURN: i64 = 20 * 365 * DAY;
const OLD: &str = "historic-event";
const CUE: &str = "maintenance-cue";
const DOC: &str = "new-instruction";
const ORIGINAL: &str = "On interface v1, I executed method A and verified recovery.";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Profile {
    mode: &'static str,
    subject: &'static str,
    inertia: f32,
    l3_bonus: f32,
}

fn profiles() -> Vec<Profile> {
    let mut out = Vec::new();
    for mode in ["binary", "continuous"] {
        for subject in ["token", "relation"] {
            for inertia in [0.20, 0.50, 0.80] {
                out.push(Profile { mode, subject, inertia, l3_bonus: 0.50 });
                if subject == "token" {
                    out.push(Profile { mode, subject, inertia, l3_bonus: 0.0 });
                }
            }
        }
    }
    out
}

fn subject(p: Profile) -> AnchorSubject {
    if p.subject == "token" {
        AnchorSubject::Token { token_id: OLD.into() }
    } else {
        AnchorSubject::Relation { from: CUE.into(), to: OLD.into() }
    }
}

fn experience(m: &mut Memory, id: &str, token: &str, session: &str, at: i64,
    text: &str, read: bool, related: Vec<String>) -> Result<(), String> {
    let source = format!("fixture:experience/{id}");
    let e = ExperienceInput {
        id: id.into(), token_id: token.into(), episode_id: "maintenance-history".into(),
        session_id: session.into(),
        perspective: if read { P::Read } else { P::Experienced },
        participation: if read { Participation::Recipient } else { Participation::Actor },
        source_kind: if read { SourceKind::Document } else { SourceKind::RuntimeAction },
        source_reference: source.clone(), informant: None,
        event_at_unix_ms: Some(at - 2), observed_at_unix_ms: at - 1,
        available_at_unix_ms: at, recorded_at_unix_ms: at, confidence: None,
        cues: vec![PerceptionCue { channel: PerceptionChannel::Interaction,
            feature: "maintenance-recovery".into(), attention: 0.8 }],
        related_experience_ids: related, creative_process: None,
    };
    m.ingest_experience(e, &TextDocument {
        anchor_id: format!("root-{id}"), title: "Maintenance record".into(), source,
        anchor_vector: vec![1.0, 0.0],
        segments: vec![TextSegment { id: token.into(), text: text.into(), vector: vec![1.0, 0.0] }],
    })
}

fn evidence(m: &mut Memory, id: &str, reference: &str, at: i64, valid: bool,
    version: &str, source: EvidenceSource) -> Result<(), String> {
    m.record_contextual_evidence(ContextualEvidenceRecord {
        schema_version: CONTEXTUAL_EVIDENCE_SCHEMA_VERSION,
        id: id.into(), from: CUE.into(), to: OLD.into(), occurred: valid,
        observed_at_unix_ms: at, available_at_unix_ms: at,
        source, reference: reference.into(),
        context: BTreeMap::from([("interface_version".into(), version.into())]),
    })
}

fn review(m: &mut Memory, p: Profile, id: &str, ev: &str, at: i64, assessment: A)
    -> Result<(), String> {
    let target = match assessment {
        A::Relativize => Some(0.0), A::Reaffirm => Some(1.0), A::Inconclusive => None,
    };
    m.review_significance_anchor(AnchorReview {
        id: id.into(), subject: subject(p), evidence: AnchorEvidence::Contextual { id: ev.into() },
        reviewed_at_unix_ms: at, assessment, target,
        reason: "Explicit synthetic evaluator judgment; not inferred by TME".into(),
    })?;
    Ok(())
}

fn original_snapshot(m: &Memory, cutoff: i64) -> Result<Value, String> {
    let report = m.experience_query(&ExperienceQuery {
        token_id: Some(OLD.into()), episode_id: None, perspective: Some(P::Experienced),
        channel: None, feature: None, cutoff_unix_ms: cutoff, limit: 10,
    })?;
    if report.total != 1 { return Err("Missing or duplicated original experience".into()); }
    let item = &report.results[0];
    Ok(json!({"entry":item.experience,"text":item.text,"runtime":item.runtime_id,"model":item.model_id}))
}

fn initial(p: Profile) -> Result<Memory, String> {
    let mut m = Memory::new();
    m.begin_runtime_session("origin-session", "synthetic-runtime", Some("model-a"), 0)?;
    m.confirm_runtime_session("origin-session", 100)?;
    experience(&mut m, "incident", OLD, "origin-session", 20, ORIGINAL, false, vec![])?;
    m.insert(StateToken { id: CUE.into(), vector: vec![1.0, 0.0] })?;
    m.connect_experience(CUE, "incident", 0.90)?;
    m.set_token_dynamics(OLD, 0.05, 0.90)?;
    m.set_retention_estimate(OLD, 0.45)?;
    m.set_token_inertia(OLD, TokenInertia { activation: 0.2, stability: p.inertia, retention: 0.7 })?;
    m.set_relation_inertia(CUE, OLD, p.inertia)?;
    m.set_memory_l3_inertia_bonus(p.l3_bonus)?;
    evidence(&mut m, "old-applies", "fixture:interface-v1", 20, true, "v1", EvidenceSource::VerifiedToolResult)?;
    m.register_significance_anchor(AnchorRegistration {
        subject: subject(p),
        policy: AnchorPolicy {
            strategy: if p.mode == "binary" { AnchorStrategy::Binary }
                else { AnchorStrategy::Continuous { initial_strength: 0.90 } },
            release_threshold: 0.30, restore_threshold: 0.75, minimum_reviews: 2,
        },
        evidence: AnchorEvidence::Experience { id: "incident".into() },
        created_at_unix_ms: 20, reason: "Significant verified synthetic recovery".into(),
    })?;
    m.end_runtime_session("origin-session", SessionEnd::Interrupted)?;
    Ok(m)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Point {
    phase: String,
    day: i64,
    active: bool,
    score: f32,
    stability: f32,
    retention: f32,
    activation: f32,
    level: &'static str,
    relation_weight: f32,
    old_rank: Option<usize>,
    top_one: Option<String>,
    review_count: usize,
    applied_inertia: Option<f32>,
}

fn point(m: &Memory, p: Profile, phase: &str, at: i64) -> Result<Point, String> {
    let a = m.significance_anchor(&subject(p)).ok_or("Missing anchor")?;
    let d = m.dynamics(OLD).ok_or("Missing historic dynamics")?;
    let key = serde_json::to_string(&(CUE, OLD)).map_err(|e| e.to_string())?;
    let weight = m.relations.get(&key).ok_or("Missing historical cue")?.weight;
    let graph = m.learning_b_semantic_preview(CUE, &[1.0,0.0], 1, 2)?;
    Ok(Point {
        phase: phase.into(), day: at / DAY, active: a.active,
        score: a.strength.unwrap_or(if p.subject == "token" { d.stability } else { weight }),
        stability: d.stability, retention: m.retention_estimate(OLD).ok_or("Missing estimate")?,
        activation: d.activation, relation_weight: weight,
        level: match m.memory_level(OLD).ok_or("Missing level")? {
            MemoryLevel::L1=>"L1", MemoryLevel::L2=>"L2", MemoryLevel::L3=>"L3",
        },
        old_rank: graph.candidates.iter().position(|v| v.token_id == OLD).map(|i| i + 1),
        top_one: graph.candidates.first().map(|v| v.token_id.clone()),
        review_count: a.reviews.len(), applied_inertia: a.reviews.last().map(|r| r.applied_inertia),
    })
}

fn reload(m: &Memory) -> Result<Memory, String> {
    const ID: &str = "c2000000-0000-4000-8000-000000000001";
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let p = dir.path().join(format!("{ID}.tme"));
    state_container::create(&p, ID, "ANCHOR_LAB", m).map_err(|e| e.to_string())?;
    let out = state_container::load(&p, ID, "ANCHOR_LAB").map_err(|e| e.to_string())?;
    if serde_json::to_value(m).map_err(|e| e.to_string())?
        != serde_json::to_value(&out).map_err(|e| e.to_string())? {
        return Err("Reload changed state".into());
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Run {
    profile: Profile,
    points: Vec<Point>,
    first_release: Option<usize>,
    first_restore: Option<usize>,
    rejected: Vec<String>,
    original_preserved: bool,
    new_document_is_read: bool,
    new_verification_is_experienced: bool,
    records_before_return: usize,
    old_model: String,
    new_model: String,
    v1_observed: u64,
    v2_observed: u64,
    v2_missed: u64,
    v2_review_required: bool,
    offline_ms: i64,
    confirmed_runtime_before_return_ms: i64,
    final_sha256: String,
}

fn run(p: Profile, resume: bool) -> Result<Run, String> {
    let mut m = initial(p)?;
    let original = original_snapshot(&m, 100)?;
    let mut out = vec![point(&m,p,"initial",20)?];
    let before_idle = serde_json::to_value(&m).map_err(|e| e.to_string())?;
    for (name, at) in [("year_5",5*365*DAY),("year_20_before_return",RETURN-1)] {
        out.push(point(&m,p,name,at)?);
    }
    if before_idle != serde_json::to_value(&m).map_err(|e| e.to_string())? {
        return Err("Read-only cue or elapsed time changed memory".into());
    }
    let confirmed = m.confirmed_runtime_ms(RETURN);
    if resume { m = reload(&m)?; }
    m.begin_runtime_session("return-session", "synthetic-runtime", Some("model-b"), RETURN)?;
    m.confirm_runtime_session("return-session", RETURN + 50 * DAY)?;
    experience(&mut m, "read-v2", DOC, "return-session", RETURN+20,
        "Documentation v2 recommends method B; actual applicability requires verification.", true,
        vec!["incident".into()])?;
    m.connect_experience(CUE,"read-v2",0.55)?;
    out.push(point(&m,p,"new_document",RETURN+20)?);
    // One erroneous evaluator assessment. New evidence is real only within
    // this fixture; the engine does not certify the semantic judgment.
    evidence(&mut m,"premature","fixture:premature",RETURN+DAY,false,"v2",EvidenceSource::VerifiedToolResult)?;
    review(&mut m,p,"premature-review","premature",RETURN+DAY,A::Relativize)?;
    out.push(point(&m,p,"single_wrong_review",RETURN+DAY)?);

    // Inconclusive evidence, then a different verified observation reverses
    // the premature assessment. A reversal is not historical erasure.
    evidence(&mut m,"unclear","fixture:unclear",RETURN+2*DAY,false,"v2",EvidenceSource::ExternalObservation)?;
    review(&mut m,p,"unclear-review","unclear",RETURN+2*DAY,A::Inconclusive)?;
    out.push(point(&m,p,"inconclusive",RETURN+2*DAY)?);
    evidence(&mut m,"correction","fixture:correction",RETURN+3*DAY,true,"v2",EvidenceSource::VerifiedToolResult)?;
    review(&mut m,p,"correction-review","correction",RETURN+3*DAY,A::Reaffirm)?;
    out.push(point(&m,p,"correction",RETURN+3*DAY)?);

    // Admit the supplied records but attempt to misuse them as review proof.
    // Rejection is checked against the exact post-ingestion state.
    evidence(&mut m,"duplicate","fixture:premature",RETURN+4*DAY,false,"v2",EvidenceSource::VerifiedToolResult)?;
    evidence(&mut m,"derived","fixture:derived",RETURN+4*DAY,false,"v2",EvidenceSource::ExternalObservation)?;
    m.record_evidence_dependency("derived","premature",DependencyKind::DerivedFrom)?;
    evidence(&mut m,"model","fixture:model",RETURN+4*DAY,false,"v2",EvidenceSource::ModelStatement)?;
    evidence(&mut m,"future","fixture:future",RETURN+49*DAY,false,"v3",EvidenceSource::VerifiedToolResult)?;
    let mut rejected = Vec::new();
    for id in ["duplicate","derived","model","future"] {
        let before = serde_json::to_value(&m).map_err(|e| e.to_string())?;
        if review(&mut m,p,&format!("invalid-{id}"),id,RETURN+4*DAY,A::Relativize).is_ok()
            || before != serde_json::to_value(&m).map_err(|e| e.to_string())? {
            return Err(format!("Invalid review not atomically rejected: {id}"));
        }
        rejected.push(id.to_string());
    }

    experience(&mut m,"verified-v2","verified-event","return-session",RETURN+5*DAY,
        "In the fixture v2 case, I tested method A and verified it was no longer applicable.",
        false,vec!["incident".into(),"read-v2".into()])?;
    // Eighteen independent fixture reviews of the changed conditions.
    let mut first_release = None;
    for n in 1..=18 {
        let at = RETURN+(5+n as i64)*DAY;
        let id = format!("changed-{n}");
        evidence(&mut m,&id,&format!("fixture:{id}"),at,false,"v2",EvidenceSource::VerifiedToolResult)?;
        review(&mut m,p,&format!("review-{id}"),&id,at,A::Relativize)?;
        let pt = point(&m,p,&format!("relativize_{n}"),at)?;
        if !pt.active && first_release.is_none() { first_release = Some(n); }
        out.push(pt);
    }
    if resume { m = reload(&m)?; }
    // Twenty-four fresh synthetic observations under a new interface v3.
    // They now make the old method relevant again, not retroactively true in v2.
    let mut first_restore = None;
    for n in 1..=24 {
        let at = RETURN+(24+n as i64)*DAY;
        let id = format!("restored-{n}");
        evidence(&mut m,&id,&format!("fixture:{id}"),at,true,"v3",EvidenceSource::VerifiedToolResult)?;
        review(&mut m,p,&format!("review-{id}"),&id,at,A::Reaffirm)?;
        let pt = point(&m,p,&format!("reaffirm_{n}"),at)?;
        if first_release.is_some() && pt.active && first_restore.is_none() { first_restore = Some(n); }
        out.push(pt);
    }
    // Actual historical query and context evidence, independently of anchor score.
    let original_preserved = original == original_snapshot(&m,RETURN+48*DAY)?;
    if !original_preserved { return Err("Original experience was changed".into()); }
    let query = |cutoff| ExperienceQuery {
        token_id: None, episode_id: Some("maintenance-history".into()), perspective: None,
        channel: None, feature: None, cutoff_unix_ms: cutoff, limit: 10,
    };
    let records_before_return = m.experience_query(&query(RETURN-1))?.total;
    let current = m.experience_query(&query(RETURN+48*DAY))?;
    let new_document_is_read = current.results.iter().any(|v| {
        v.experience.input.id == "read-v2" && v.experience.input.perspective == P::Read
            && !v.experience.input.is_autobiographical()
    });
    let new_verification_is_experienced = current.results.iter().any(|v| {
        v.experience.input.id == "verified-v2" && v.experience.input.perspective == P::Experienced
            && v.experience.input.is_autobiographical()
    });
    if records_before_return != 1 || current.total != 3 || !new_document_is_read || !new_verification_is_experienced {
        return Err("Experience perspective or historical cutoff was lost".into());
    }
    let reflection = m.reflect_contextual_as_of(CUE,OLD,"interface_version",RETURN+48*DAY)?;
    let v1 = reflection.context_analysis.groups.iter().find(|v|v.value=="v1").ok_or("Missing original context")?;
    let v2 = reflection.context_analysis.groups.iter().find(|v|v.value=="v2").ok_or("Missing newer context")?;
    let v1_observed = v1.observed;
    let v2_observed = v2.observed;
    let v2_missed = v2.missed;
    let v2_review_required = reflection.mixed_context_values.iter().any(|v|v=="v2");
    let source_models = m.runtime_sessions();
    let old_model = source_models[0].model_id.clone().ok_or("Missing model A")?;
    let new_model = source_models[1].model_id.clone().ok_or("Missing model B")?;
    m.end_runtime_session("return-session",SessionEnd::Clean)?;
    m.validate_state_metadata()?;
    use sha2::{Digest,Sha256};
    let final_sha256 = format!("{:x}",Sha256::digest(serde_json::to_vec(&m).map_err(|e|e.to_string())?));
    Ok(Run {profile:p,points:out,first_release,first_restore,rejected,original_preserved,
        new_document_is_read,new_verification_is_experienced,records_before_return,
        old_model,new_model,v1_observed,v2_observed,v2_missed,v2_review_required,
        offline_ms:RETURN-100,confirmed_runtime_before_return_ms:confirmed,final_sha256})
}

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut runs = Vec::new();
    for p in profiles() {
        let continuous = run(p,false)?;
        let resumed = run(p,true)?;
        if continuous != resumed { return Err("Checkpoint replay diverged".into()); }
        runs.push(resumed);
    }
    println!("{}",serde_json::to_string_pretty(&json!({
        "schema":"tme.anchor.longitudinal.v1",
        "scope":"synthetic provenance and reviewed significance dynamics; no actual LLM or source search",
        "resume_matches_continuous":true,"runs":runs
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(mode: &'static str, subject: &'static str) -> Profile {
        Profile{mode,subject,inertia:0.5,l3_bonus:0.5}
    }
    fn at<'a>(r:&'a Run,name:&str) -> &'a Point { r.points.iter().find(|x|x.phase==name).unwrap() }

    #[test]
    fn idle_and_read_only_cues_preserve_original_for_twenty_years() {
        let r=run(p("continuous","token"),true).unwrap();
        let a=at(&r,"initial");let b=at(&r,"year_20_before_return");
        assert_eq!((a.score,a.activation,a.stability,a.retention,a.old_rank),
            (b.score,b.activation,b.stability,b.retention,b.old_rank));
        assert!(r.original_preserved);
        assert_eq!(r.confirmed_runtime_before_return_ms,100);
        assert_eq!(r.offline_ms,RETURN-100);
    }

    #[test]
    fn one_wrong_review_cannot_release_but_can_change_numeric_score() {
        for mode in ["binary","continuous"] {
            let r=run(Profile{inertia:0.2,..p(mode,"relation")},false).unwrap();
            let a=at(&r,"new_document");let b=at(&r,"single_wrong_review");
            assert!(b.active);assert!(b.score<a.score);
            assert_eq!(b.score,at(&r,"inconclusive").score);
            assert!(at(&r,"correction").score>b.score);
        }
    }

    #[test]
    fn relation_coupling_can_cost_historical_top_one_rank() {
        let a=run(p("binary","relation"),false).unwrap();
        let b=run(p("continuous","relation"),false).unwrap();
        let x=at(&a,"relativize_18");let y=at(&b,"relativize_18");
        assert_eq!(x.old_rank,Some(2));assert_eq!(y.old_rank,Some(1));
        assert!(x.relation_weight<y.relation_weight);
        assert!(!x.active&&!y.active);
    }

    #[test]
    fn continuous_token_significance_does_not_change_storage_level_or_activation() {
        let a=run(p("binary","token"),false).unwrap();
        let b=run(p("continuous","token"),false).unwrap();
        let x=at(&a,"relativize_18");let y=at(&b,"relativize_18");
        assert_eq!(x.level,"L3");assert_eq!(y.level,"L2");
        assert_eq!(x.activation,y.activation);assert_eq!(x.retention,y.retention);
        assert_eq!(y.stability,0.9);
    }

    #[test]
    fn rejected_evidence_and_scoped_contradictions_survive_checkpoint() {
        let r=run(p("binary","token"),true).unwrap();
        assert_eq!(r.rejected,vec!["duplicate","derived","model","future"]);
        assert!(r.original_preserved&&r.v2_review_required);
        assert!(r.new_document_is_read&&r.new_verification_is_experienced);
        assert_eq!(r.records_before_return,1);
        assert_eq!(r.v1_observed,1);assert!(r.v2_observed>0&&r.v2_missed>0);
        assert_eq!(r.old_model,"model-a");assert_eq!(r.new_model,"model-b");
    }

    #[test]
    fn both_strategies_can_restore_and_checkpoint_resume_is_deterministic() {
        for mode in ["binary","continuous"] {
            let profile=p(mode,"token");
            let a=run(profile,false).unwrap();let b=run(profile,true).unwrap();
            assert!(a.first_release.is_some()&&a.first_restore.is_some());
            assert!(at(&a,"reaffirm_24").active);
            assert_eq!(a,b);
        }
    }
}
