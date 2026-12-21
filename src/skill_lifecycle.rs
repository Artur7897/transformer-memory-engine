//! Learning B: versioned compositions of existing Skill tokens and scoped,
//! attributable execution evidence. No tools, permissions, weights or truth
//! decisions. A runtime submits observations and explicitly reviews evidence.
use crate::{
    experience::EvidenceSource,
    learning_b_events::{ExecutionEvent, ExecutionOutcome},
    lifecycle::TmePhase,
    maintenance::{MaintenanceFinding,MaintenanceFindingKind},
    token_architecture::TokenKind,
    Memory,StateToken,
};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

const MAX_STEPS:usize=128;
const MAX_CASES:usize=64;
const MAX_REVIEW_TRIALS:usize=128;

#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillScope {
    pub environment:String,
    pub interface:String,
    pub interface_version:String,
    /// Explicit applicability context; the runtime interprets conditions.
    pub conditions:String,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SkillRole { Action, Precondition, Decision, Verification, Evidence, Recovery }

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillStep {
    /// Identity of a step in this composition. Multiple compositions can
    /// reference the same existing token without copying it.
    pub step_id:String,
    pub token_id:String,
    /// Meaningful contextual step, not a bulk copy of the runbook.
    pub intent:String,
    pub role:SkillRole,
    pub capability_ref:Option<String>,
    pub required:bool,
    #[serde(default)] pub depends_on:Vec<String>,
    #[serde(default)] pub input_roles:Vec<String>,
    #[serde(default)] pub output_roles:Vec<String>,
    #[serde(default)] pub guards:Vec<String>,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillValidationCriteria {
    /// Explicit experiment parameters, not automatic promotion thresholds.
    pub min_independent_successes:usize,
    pub min_distinct_cases:usize,
    #[serde(default)] pub required_cases:Vec<String>,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillRevision {
    pub skill_id:String,
    pub revision:u32,
    pub title:String,
    /// Instruction, proposal or runbook reference, not competence evidence.
    pub origin_ref:String,
    pub scope:SkillScope,
    pub recorded_at_unix_ms:i64,
    pub steps:Vec<SkillStep>,
    pub criteria:SkillValidationCriteria,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum PracticeMode { Demonstrated, Guided, Supervised, Independent }

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum TrialPurpose { StepPractice, CompositionTest }

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum StepActor { Entity, Operator, OtherEntity }

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillStepObservation {
    pub step_id:String,
    pub event:ExecutionEvent,
    pub actor:StepActor,
    pub assisted:bool,
    pub observed_at_unix_ms:i64,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillResult {
    pub outcome:ExecutionOutcome,
    pub source:EvidenceSource,
    pub reference:String,
    pub expected:String,
    pub observed:String,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillTrial {
    pub id:String,
    pub skill_id:String,
    pub revision:u32,
    pub scope:SkillScope,
    pub case_id:String,
    pub purpose:TrialPurpose,
    pub mode:PracticeMode,
    pub consulted_instruction:bool,
    pub intervention:bool,
    pub started_at_unix_ms:i64,
    pub available_at_unix_ms:i64,
    pub recorded_at_unix_ms:i64,
    pub steps:Vec<SkillStepObservation>,
    pub result:SkillResult,
    /// Context links only: neither an experience nor a successful lookup
    /// automatically proves the completion or root cause of a skill.
    #[serde(default)] pub experience_ids:Vec<String>,
    #[serde(default)] pub acquisition_session_ids:Vec<String>,
    /// Earlier adverse trials in the same scope/case, not a causal claim.
    #[serde(default)] pub recovery_of:Vec<String>,
    pub diagnostic_reference:Option<String>,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SkillReviewDecision { Approve, Suspend }

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillReview {
    pub id:String,
    pub skill_id:String,
    pub revision:u32,
    pub scope:SkillScope,
    pub case_ids:Vec<String>,
    pub decision:SkillReviewDecision,
    pub evidence_trial_ids:Vec<String>,
    pub reference:String,
    pub reason:String,
    pub reviewed_at_unix_ms:i64,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum SkillEntry {
    Revision{definition:SkillRevision},
    Trial{trial:SkillTrial},
    Review{review:SkillReview},
}
impl SkillEntry {
    fn time(&self)->i64 {match self {
        Self::Revision{definition}=>definition.recorded_at_unix_ms,
        Self::Trial{trial}=>trial.recorded_at_unix_ms,
        Self::Review{review}=>review.reviewed_at_unix_ms,
    }}
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct SkillTrialAnalysis {
    pub trial_id:String,
    pub in_scope:bool,
    pub confirmed_steps:Vec<String>,
    pub entity_success_steps:Vec<String>,
    pub independent_success_steps:Vec<String>,
    pub missing_required_steps:Vec<String>,
    pub dependency_violations:Vec<String>,
    pub repeated_evidence:bool,
    pub independent_composition_success:bool,
    /// New attributable adverse evidence, not universal invalidation.
    pub adverse:bool,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SkillCaseStatus { Candidate, Learning, EvidenceAvailable, ValidatedForCase, ReviewRequired, Suspended, OutOfScope }

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct SkillStepAssessment {
    pub step_id:String,
    pub token_id:String,
    pub observations:usize,
    pub confirmed_demonstrations:usize,
    pub guided_entity_successes:usize,
    pub supervised_entity_successes:usize,
    pub independent_successes:usize,
    pub confirmed_failures:usize,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct SkillAssessment {
    pub skill_id:String,
    pub revision:u32,
    pub scope:SkillScope,
    pub case_id:String,
    pub status:SkillCaseStatus,
    pub trial_count:usize,
    pub independent_composition_successes:usize,
    pub steps:Vec<SkillStepAssessment>,
    pub adverse_trial_ids:Vec<String>,
    /// Adverse observations after the latest review. Even a qualifying
    /// correction needs a new explicit review before validation is restored.
    pub pending_review_trial_ids:Vec<String>,
    pub latest_review_id:Option<String>,
    pub gateway_authorization_required:bool,
    pub execution_enabled:bool,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct SkillStepHistory {
    pub skill_id:String,
    pub revision:u32,
    pub scope:SkillScope,
    pub case_id:String,
    pub trial_id:String,
    pub step_id:String,
    pub token_id:String,
    pub observation:SkillStepObservation,
    pub mode:PracticeMode,
    pub credited_independent_step:bool,
}

fn nonempty(v:&str,max:usize)->bool { !v.trim().is_empty()&&v.len()<=max }
fn unique_strings(items:&[String],max_items:usize,max_len:usize)->bool {
    items.len()<=max_items&&items.iter().all(|v|nonempty(v,max_len))
        &&items.iter().collect::<BTreeSet<_>>().len()==items.len()
}
fn valid_scope(s:&SkillScope)->bool {
    nonempty(&s.environment,256)&&nonempty(&s.interface,256)&&nonempty(&s.interface_version,128)
        &&nonempty(&s.conditions,512)
}
fn observable(source:&EvidenceSource)->bool {
    matches!(source,EvidenceSource::VerifiedToolResult|EvidenceSource::ExternalObservation)
}
fn key(id:&str,rev:u32)->(String,u32) {(id.to_owned(),rev)}

struct IndexedTrial<'a> { trial:&'a SkillTrial, analysis:SkillTrialAnalysis, ordinal:usize }
struct IndexedReview<'a> { review:&'a SkillReview, ordinal:usize }
#[derive(Default)]
struct SkillIndex<'a> {
    definitions:BTreeMap<(String,u32),&'a SkillRevision>,
    latest_revision:BTreeMap<&'a str,u32>,
    trials:BTreeMap<&'a str,IndexedTrial<'a>>,
    by_revision:BTreeMap<(String,u32),Vec<&'a str>>,
    reviews:BTreeMap<(String,u32),Vec<IndexedReview<'a>>>,
    review_ids:BTreeSet<&'a str>,
    event_ids:BTreeSet<&'a str>,
    /// Execution receipts may repeat inside a trial, but are never new
    /// independent evidence in another trial or composition.
    evidence_refs:BTreeSet<&'a str>,
    last_time:Option<i64>,
}

impl<'a> SkillIndex<'a> {
    fn definition(&self,id:&str,rev:u32)->Result<&'a SkillRevision,String> {
        self.definitions.get(&key(id,rev)).copied().ok_or("Unknown skill revision".into())
    }

    fn validate_definition(&self,m:&Memory,d:&SkillRevision)->Result<(),String> {
        if !nonempty(&d.skill_id,128)||d.revision==0||!nonempty(&d.title,256)
            ||!nonempty(&d.origin_ref,512)||!valid_scope(&d.scope)||d.steps.is_empty()
            ||d.steps.len()>MAX_STEPS||!(1..=MAX_REVIEW_TRIALS).contains(&d.criteria.min_independent_successes)
            ||!(1..=MAX_CASES).contains(&d.criteria.min_distinct_cases)
            ||!unique_strings(&d.criteria.required_cases,MAX_CASES,128) {
            return Err("Invalid skill definition or validation criteria".into());
        }
        let expected=self.latest_revision.get(d.skill_id.as_str()).copied().unwrap_or(0)
            .checked_add(1).ok_or("Skill revision overflow")?;
        if expected!=d.revision {return Err("Skill revisions are append-only and sequential".into());}
        let mut prior=BTreeSet::new();
        for step in &d.steps {
            if !nonempty(&step.step_id,128)||!nonempty(&step.token_id,512)
                ||!nonempty(&step.intent,1024)||m.token_kind(&step.token_id)!=Some(TokenKind::Skill)
                ||step.capability_ref.as_ref().is_some_and(|v|!nonempty(v,512))
                ||!unique_strings(&step.depends_on,MAX_STEPS,128)
                ||!unique_strings(&step.input_roles,32,128)||!unique_strings(&step.output_roles,32,128)
                ||!unique_strings(&step.guards,32,512)
                ||step.depends_on.iter().any(|id|!prior.contains(id.as_str()))
                ||!prior.insert(step.step_id.as_str()) {
                return Err("Invalid step, token reference or ordered dependency".into());
            }
        }
        if !d.steps.iter().any(|s|s.required) {return Err("A composition needs required steps".into());}
        Ok(())
    }

    fn analyze_trial(&self,m:&Memory,t:&SkillTrial)->Result<SkillTrialAnalysis,String> {
        let d=self.definition(&t.skill_id,t.revision)?;
        if !nonempty(&t.id,128)||self.trials.contains_key(t.id.as_str())
            ||!nonempty(&t.case_id,128)||!valid_scope(&t.scope)
            ||t.started_at_unix_ms<d.recorded_at_unix_ms
            ||t.available_at_unix_ms<t.started_at_unix_ms||t.recorded_at_unix_ms<t.available_at_unix_ms
            ||t.steps.len()>MAX_STEPS||!nonempty(&t.result.reference,512)
            ||!nonempty(&t.result.expected,2048)||!nonempty(&t.result.observed,2048)
            ||!unique_strings(&t.experience_ids,64,512)||!unique_strings(&t.acquisition_session_ids,64,128)
            ||!unique_strings(&t.recovery_of,MAX_REVIEW_TRIALS,128)
            ||t.diagnostic_reference.as_ref().is_some_and(|v|!nonempty(v,512)) {
            return Err("Invalid skill trial".into());
        }
        for id in &t.experience_ids {
            let e=m.experience_by_id(id).ok_or("Unknown contextual experience")?;
            if e.input.recorded_at_unix_ms>t.recorded_at_unix_ms
                ||e.input.available_at_unix_ms>t.available_at_unix_ms {
                return Err("Future experience is not trial evidence".into());
            }
        }
        for id in &t.acquisition_session_ids {
            let s=m.adaptive_acquisition_get(id).ok_or("Unknown acquisition session")?;
            if s.closure.as_ref().is_none_or(|c|c.assessed_at_unix_ms>t.recorded_at_unix_ms) {
                return Err("Acquisition context must be closed before trial recording".into());
            }
        }
        for id in &t.recovery_of {
            let prior=self.trials.get(id.as_str()).ok_or("Unknown prior adverse trial")?;
            if !prior.analysis.adverse||prior.trial.skill_id!=t.skill_id||prior.trial.revision!=t.revision
                ||prior.trial.scope!=t.scope||prior.trial.case_id!=t.case_id
                ||t.started_at_unix_ms<prior.trial.available_at_unix_ms
                ||t.recorded_at_unix_ms<prior.trial.recorded_at_unix_ms {
                return Err("Recovery must reference prior adverse evidence in the same revision, scope and case".into());
            }
        }
        let in_scope=t.scope==d.scope;
        let independent=t.mode==PracticeMode::Independent&&!t.consulted_instruction&&!t.intervention;
        let definitions:BTreeMap<_,_>=d.steps.iter().map(|s|(s.step_id.as_str(),s)).collect();
        let mut previous=t.started_at_unix_ms;
        let mut seen_steps=BTreeSet::new();
        let mut seen_event_ids=BTreeSet::new();
        let mut successful=BTreeSet::new();
        let mut independent_successful=BTreeSet::new();
        let mut confirmed=Vec::new();
        let mut entity_success=Vec::new();
        let mut independent_success=Vec::new();
        let mut violations=Vec::new();
        let mut repeated=self.evidence_refs.contains(t.result.reference.as_str());
        let mut new_adverse=observable(&t.result.source)&&t.result.outcome!=ExecutionOutcome::Success
            &&!self.evidence_refs.contains(t.result.reference.as_str());
        let mut trace_complete=true;
        for o in &t.steps {
            let step=definitions.get(o.step_id.as_str()).ok_or("Unknown composition step")?;
            let e=&o.event;
            if e.task_id!=t.id||e.state_id!=step.token_id||!nonempty(&e.id,128)||!nonempty(&e.reference,512)
                ||self.event_ids.contains(e.id.as_str())||!seen_event_ids.insert(e.id.as_str())
                ||!seen_steps.insert(o.step_id.as_str())
                ||o.observed_at_unix_ms<previous||o.observed_at_unix_ms>t.available_at_unix_ms {
                return Err("Invalid or repeated skill execution event".into());
            }
            previous=o.observed_at_unix_ms;
            let evidence_repeated=self.evidence_refs.contains(e.reference.as_str());
            repeated|=evidence_repeated;
            let verified=observable(&e.source);
            let dependencies_ok=step.depends_on.iter().all(|dep|successful.contains(dep.as_str()));
            if t.purpose==TrialPurpose::CompositionTest&&!dependencies_ok {
                violations.push(o.step_id.clone());
            }
            if verified&&e.outcome==ExecutionOutcome::Success {
                confirmed.push(o.step_id.clone());
                if dependencies_ok||t.purpose==TrialPurpose::StepPractice {
                    successful.insert(o.step_id.as_str());
                    if o.actor==StepActor::Entity {
                        entity_success.push(o.step_id.clone());
                        if independent&&!o.assisted&&(t.purpose==TrialPurpose::StepPractice
                            ||step.depends_on.iter().all(|dep|independent_successful.contains(dep.as_str()))) {
                            independent_successful.insert(o.step_id.as_str());
                            independent_success.push(o.step_id.clone());
                        }
                    }
                }
            } else {
                trace_complete=false;
                if verified&&!evidence_repeated {new_adverse=true;}
            }
            if o.actor!=StepActor::Entity||o.assisted {trace_complete=false;}
        }
        let missing:Vec<String>=d.steps.iter().filter(|s|s.required&&!successful.contains(s.step_id.as_str()))
            .map(|s|s.step_id.clone()).collect();
        if t.purpose==TrialPurpose::CompositionTest&&observable(&t.result.source)
            &&t.result.outcome==ExecutionOutcome::Success&&!self.evidence_refs.contains(t.result.reference.as_str())
            &&(!missing.is_empty()||!violations.is_empty()) {
            new_adverse=true;
        }
        let full=in_scope&&t.purpose==TrialPurpose::CompositionTest&&independent&&!repeated
            &&trace_complete&&missing.is_empty()&&violations.is_empty()
            &&observable(&t.result.source)&&t.result.outcome==ExecutionOutcome::Success;
        if !in_scope||repeated {independent_success.clear();}
        if !in_scope {entity_success.clear();}
        Ok(SkillTrialAnalysis{trial_id:t.id.clone(),in_scope,confirmed_steps:confirmed,
            entity_success_steps:entity_success,independent_success_steps:independent_success,
            missing_required_steps:missing,dependency_violations:violations,repeated_evidence:repeated,
            independent_composition_success:full,adverse:in_scope&&new_adverse})
    }

    fn validate_review(&self,r:&SkillReview)->Result<(),String> {
        let d=self.definition(&r.skill_id,r.revision)?;
        if !nonempty(&r.id,128)||self.review_ids.contains(r.id.as_str())||r.scope!=d.scope
            ||r.reviewed_at_unix_ms<d.recorded_at_unix_ms||!nonempty(&r.reference,512)
            ||!nonempty(&r.reason,2048)||r.case_ids.is_empty()
            ||!unique_strings(&r.case_ids,MAX_CASES,128)
            ||!unique_strings(&r.evidence_trial_ids,MAX_REVIEW_TRIALS,128) {
            return Err("Invalid skill review".into());
        }
        let mut selected=Vec::new();
        let mut cases=BTreeSet::new();
        for id in &r.evidence_trial_ids {
            let trial=self.trials.get(id.as_str()).ok_or("Unknown review evidence")?;
            let t=trial.trial;
            if t.skill_id!=r.skill_id||t.revision!=r.revision||t.scope!=r.scope
                ||!r.case_ids.contains(&t.case_id)||t.recorded_at_unix_ms>r.reviewed_at_unix_ms {
                return Err("Review evidence outside revision, scope, case or time".into());
            }
            if r.decision==SkillReviewDecision::Approve&&!trial.analysis.independent_composition_success {
                return Err("Review requires independently supported complete composition trials".into());
            }
            selected.push(trial);
            cases.insert(t.case_id.as_str());
        }
        if r.decision==SkillReviewDecision::Suspend {return Ok(());}
        if selected.len()<d.criteria.min_independent_successes||cases.len()<d.criteria.min_distinct_cases
            ||r.case_ids.iter().any(|id|!cases.contains(id.as_str()))
            ||d.criteria.required_cases.iter().any(|id|!cases.contains(id.as_str())) {
            return Err("Explicit validation criteria or case coverage not satisfied".into());
        }
        // Earlier adverse observations remain part of the record. Approval
        // needs a selected verified correction for every affected in-scope
        // case; a success elsewhere does not silently clear the problem.
        if let Some(ids)=self.by_revision.get(&key(&r.skill_id,r.revision)) {
            for id in ids {
                let prior=&self.trials[*id];
                if prior.analysis.adverse&&r.case_ids.contains(&prior.trial.case_id)
                    &&!selected.iter().any(|s|s.trial.case_id==prior.trial.case_id
                        &&s.trial.recovery_of.contains(&prior.trial.id)) {
                    return Err(format!("Adverse trial requires selected verified recovery: {}",prior.trial.id));
                }
            }
        }
        Ok(())
    }

    fn push(&mut self,m:&Memory,entry:&'a SkillEntry,ordinal:usize)->Result<(),String> {
        let time=entry.time();
        if time<0||self.last_time.is_some_and(|prev|time<prev) {return Err("Skill ledger time must be nondecreasing".into());}
        match entry {
            SkillEntry::Revision{definition:d}=>{
                self.validate_definition(m,d)?;
                self.definitions.insert(key(&d.skill_id,d.revision),d);
                self.latest_revision.insert(d.skill_id.as_str(),d.revision);
            }
            SkillEntry::Trial{trial:t}=>{
                let analysis=self.analyze_trial(m,t)?;
                self.by_revision.entry(key(&t.skill_id,t.revision)).or_default().push(t.id.as_str());
                for o in &t.steps {
                    self.event_ids.insert(o.event.id.as_str());
                    self.evidence_refs.insert(o.event.reference.as_str());
                }
                self.evidence_refs.insert(t.result.reference.as_str());
                self.trials.insert(t.id.as_str(),IndexedTrial{trial:t,analysis,ordinal});
            }
            SkillEntry::Review{review:r}=>{
                self.validate_review(r)?;
                self.review_ids.insert(r.id.as_str());
                self.reviews.entry(key(&r.skill_id,r.revision)).or_default().push(IndexedReview{review:r,ordinal});
            }
        }
        self.last_time=Some(time);
        Ok(())
    }

    fn assess(&self,id:&str,revision:u32,scope:&SkillScope,case_id:&str)->Result<SkillAssessment,String> {
        let d=self.definition(id,revision)?;
        if !valid_scope(scope)||!nonempty(case_id,128) {return Err("Invalid skill assessment scope".into());}
        let in_scope=scope==&d.scope;
        let trials:Vec<&IndexedTrial<'_>>=self.by_revision.get(&key(id,revision)).into_iter().flatten()
            .filter_map(|id|self.trials.get(*id)).filter(|t|t.trial.scope==*scope&&t.trial.case_id==case_id).collect();
        let latest=self.reviews.get(&key(id,revision)).and_then(|v|v.iter().rev()
            .find(|r|&r.review.scope==scope&&r.review.case_ids.iter().any(|c|c==case_id)));
        let mut steps=Vec::new();
        for s in &d.steps {
            let mut view=SkillStepAssessment{step_id:s.step_id.clone(),token_id:s.token_id.clone(),observations:0,
                confirmed_demonstrations:0,guided_entity_successes:0,supervised_entity_successes:0,
                independent_successes:0,confirmed_failures:0};
            for t in &trials {
                let Some(o)=t.trial.steps.iter().find(|o|o.step_id==s.step_id) else {continue;};
                view.observations+=1;
                if t.analysis.repeated_evidence {continue;}
                if observable(&o.event.source)&&o.event.outcome==ExecutionOutcome::Failure {view.confirmed_failures+=1;}
                if !in_scope {continue;}
                if t.analysis.confirmed_steps.contains(&s.step_id)&&t.trial.mode==PracticeMode::Demonstrated {
                    view.confirmed_demonstrations+=1;
                } else if t.analysis.entity_success_steps.contains(&s.step_id) {
                    match t.trial.mode {
                        PracticeMode::Guided=>view.guided_entity_successes+=1,
                        PracticeMode::Supervised=>view.supervised_entity_successes+=1,
                        PracticeMode::Independent if t.analysis.independent_success_steps.contains(&s.step_id)=>view.independent_successes+=1,
                        _=>(),
                    }
                }
            }
            steps.push(view);
        }
        let successes=trials.iter().filter(|t|t.analysis.independent_composition_success).count();
        let adverse:Vec<String>=trials.iter().filter(|t|t.analysis.adverse).map(|t|t.trial.id.clone()).collect();
        let pending:Vec<String>=trials.iter().filter(|t|t.analysis.adverse&&latest.is_none_or(|r|t.ordinal>r.ordinal))
            .map(|t|t.trial.id.clone()).collect();
        let status=if !in_scope {SkillCaseStatus::OutOfScope}
            else if !pending.is_empty() {SkillCaseStatus::ReviewRequired}
            else if let Some(r)=latest {match r.review.decision {
                SkillReviewDecision::Approve=>SkillCaseStatus::ValidatedForCase,
                SkillReviewDecision::Suspend=>SkillCaseStatus::Suspended,
            }}
            else if successes>0 {SkillCaseStatus::EvidenceAvailable}
            else if !trials.is_empty() {SkillCaseStatus::Learning}
            else {SkillCaseStatus::Candidate};
        Ok(SkillAssessment{skill_id:id.into(),revision,scope:scope.clone(),case_id:case_id.into(),
            status,trial_count:trials.len(),independent_composition_successes:successes,steps,
            adverse_trial_ids:adverse,pending_review_trial_ids:pending,
            latest_review_id:latest.map(|r|r.review.id.clone()),
            gateway_authorization_required:true,execution_enabled:false})
    }
}

impl Memory {
    pub(crate) fn has_skill_lifecycle(&self)->bool { !self.skill_ledger.is_empty() }

    fn skill_index(&self,cutoff:i64)->Result<SkillIndex<'_>,String> {
        if cutoff<0 {return Err("Invalid skill assessment cutoff".into());}
        let mut index=SkillIndex::default();
        for (i,e) in self.skill_ledger.iter().enumerate() {
            if e.time()>cutoff {break;}
            index.push(self,e,i)?;
        }
        Ok(index)
    }
    fn append_skill_entry(&mut self,entry:SkillEntry)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active {return Err("Skill lifecycle commits require ACTIVE".into());}
        // Validate against the same append-only prefix used by persisted replay.
        {
            let mut index=SkillIndex::default();
            for (i,e) in self.skill_ledger.iter().chain(std::iter::once(&entry)).enumerate() {
                index.push(self,e,i)?;
            }
        }
        self.skill_ledger.push(entry);
        Ok(())
    }
    pub fn register_skill_revision(&mut self,definition:SkillRevision)->Result<(),String> {
        self.append_skill_entry(SkillEntry::Revision{definition})
    }
    /// Explicit candidate admission and definition registration as one atomic
    /// operation. Vectors are supplied by the existing embedder, not fabricated.
    /// No existing token is replaced, and Skill kind alone is not competence.
    pub fn register_skill_revision_with_tokens(&mut self,definition:SkillRevision,
        new_tokens:Vec<StateToken>)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active||new_tokens.len()>MAX_STEPS {
            return Err("Invalid candidate token admission or phase".into());
        }
        let mut staged=self.clone();
        let mut unique=BTreeSet::new();
        for token in new_tokens {
            if !nonempty(&token.id,512)||staged.states.contains_key(&token.id)||!unique.insert(token.id.clone())
                ||!definition.steps.iter().any(|s|s.token_id==token.id)
                ||token.vector.len()>8192||!token.vector.iter().any(|v|*v!=0.0) {
                return Err("Invalid or unreferenced candidate Skill token".into());
            }
            let id=token.id.clone();
            staged.insert(token)?;
            staged.set_token_kind(&id,TokenKind::Skill)?;
        }
        staged.register_skill_revision(definition)?;
        staged.validate_state_metadata()?;
        *self=staged;
        Ok(())
    }
    pub fn record_skill_trial(&mut self,trial:SkillTrial)->Result<(),String> {
        self.append_skill_entry(SkillEntry::Trial{trial})
    }
    pub fn review_skill(&mut self,review:SkillReview)->Result<(),String> {
        self.append_skill_entry(SkillEntry::Review{review})
    }
    /// Read-only, whole immutable composition, including mandatory checks.
    pub fn skill_revision(&self,id:&str,revision:u32,cutoff:i64)->Result<&SkillRevision,String> {
        self.skill_index(cutoff)?.definition(id,revision)
    }
    pub fn skill_trial_analysis(&self,id:&str,cutoff:i64)->Result<SkillTrialAnalysis,String> {
        self.skill_index(cutoff)?.trials.get(id).map(|t|t.analysis.clone()).ok_or("Unknown skill trial".into())
    }
    pub fn skill_assess(&self,id:&str,revision:u32,scope:&SkillScope,case_id:&str,cutoff:i64)->Result<SkillAssessment,String> {
        self.skill_index(cutoff)?.assess(id,revision,scope,case_id)
    }
    /// Existing tokens can be reused across skills; retain each original
    /// composition, context and attributed observation instead of transferring
    /// the approval of one composition to another.
    pub fn skill_step_history(&self,token_id:&str,cutoff:i64,limit:usize)->Result<Vec<SkillStepHistory>,String> {
        if !(1..=1024).contains(&limit)||!nonempty(token_id,512) {return Err("Invalid step history request".into());}
        let index=self.skill_index(cutoff)?;
        let mut out=Vec::new();
        // Preserve append order, not lexicographic trial ID order.
        for e in &self.skill_ledger {
            if e.time()>cutoff {break;}
            if let SkillEntry::Trial{trial:t}=e {
                let a=&index.trials[t.id.as_str()].analysis;
                for o in t.steps.iter().filter(|o|o.event.state_id==token_id) {
                    out.push(SkillStepHistory{skill_id:t.skill_id.clone(),revision:t.revision,scope:t.scope.clone(),
                        case_id:t.case_id.clone(),trial_id:t.id.clone(),step_id:o.step_id.clone(),token_id:token_id.into(),
                        observation:o.clone(),mode:t.mode,credited_independent_step:a.independent_success_steps.contains(&o.step_id)});
                    if out.len()==limit {return Ok(out);}
                }
            }
        }
        Ok(out)
    }
    pub(crate) fn registered_skill_token(&self,id:&str)->bool {
        self.skill_ledger.iter().any(|e|matches!(e,SkillEntry::Revision{definition}
            if definition.steps.iter().any(|s|s.token_id.as_str()==id)))
    }
    pub(crate) fn skill_revision_keys(&self)->impl Iterator<Item=(&str,u32)> {
        self.skill_ledger.iter().filter_map(|e|match e {
            SkillEntry::Revision{definition:d}=>Some((d.skill_id.as_str(),d.revision)),_=>None,
        })
    }

    /// The same review-only finding is used by targeted Reflection and the
    /// continuous SLEEP scheduler. No skill is approved or revoked here.
    pub(crate) fn skill_review_candidate(&self,id:&str,rev:u32)->Result<Option<(MaintenanceFinding,String)>,String> {
        let index=self.skill_index(i64::MAX)?;
        let d=index.definition(id,rev)?;
        let cases:BTreeSet<_>=index.by_revision.get(&key(id,rev)).into_iter().flatten()
            .filter_map(|id|index.trials.get(*id)).filter(|t|t.trial.scope==d.scope)
            .map(|t|t.trial.case_id.as_str()).collect();
        let mut pending=Vec::new();
        for case in cases {
            let a=index.assess(id,rev,&d.scope,case)?;
            if matches!(a.status,SkillCaseStatus::EvidenceAvailable|SkillCaseStatus::ReviewRequired) {
                let qualifying:Vec<_>=index.by_revision.get(&key(id,rev)).into_iter().flatten()
                    .filter_map(|id|index.trials.get(*id))
                    .filter(|t|t.trial.scope==d.scope&&t.trial.case_id==case&&t.analysis.independent_composition_success)
                    .map(|t|t.trial.id.as_str()).collect();
                pending.push((case,a.status,a.latest_review_id,a.pending_review_trial_ids,qualifying));
            }
        }
        if pending.is_empty() {return Ok(None);}
        let fingerprint=format!("{:x}",Sha256::digest(serde_json::to_vec(&pending).map_err(|e|e.to_string())?));
        let ids=d.steps.iter().map(|v|v.token_id.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        Ok(Some((MaintenanceFinding{kind:MaintenanceFindingKind::SkillReviewRequired,token_ids:ids,
            note:format!("Review skill {} revision {}; evidence only, no automatic approval",id,rev),
            requires_semantics:true},fingerprint)))
    }
    pub(crate) fn validate_skill_lifecycle(&self)->Result<(),String> {
        self.skill_index(i64::MAX)?;Ok(())
    }
}
