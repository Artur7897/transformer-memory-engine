//! Resumable, state-driven review scheduling. A cycle snapshots work identities,
//! not immutable semantic content; each bounded step re-reads current data.
//! No autonomous tools, model calls, weight updates, deletion or truth decisions.
use crate::{anchor_lifecycle::AnchorSubject, lifecycle::TmePhase,
    maintenance::{MaintenanceFinding, MaintenanceFindingKind, OperationAcknowledgement},
    token_architecture::TokenKind, Memory};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_BATCH: usize = 1024;
const MAX_PRIORITY: usize = 1024;
const DUPLICATE_CHUNK: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum SleepTarget {
    Token { id: String },
    Relation { key: String },
    Transition { key: String },
    LegacyExperience { id: String },
    ContextualEvidence { id: String },
    Experience { id: String },
    Anchor { subject: AnchorSubject },
    Abstraction { id: String },
    SkillRevision { skill_id:String, revision:u32 },
    DuplicateGroup { digest: String, chunk: usize, members: Vec<String> },
}

impl SleepTarget {
    fn key(&self) -> Result<String,String> {
        match self {
            Self::DuplicateGroup { digest,chunk,.. } => Ok(format!("duplicates:{digest}:{chunk}")),
            _=> serde_json::to_string(self).map_err(|e|e.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepReviewFinding {
    pub target: SleepTarget,
    pub finding: MaintenanceFinding,
    pub fingerprint: String,
    /// An assessment receipt, not a resolution or an authorization to mutate.
    pub reviewed_without_change: bool,
    pub first_seen_cycle: u64,
    pub last_seen_cycle: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ReviewScope {
    items: Vec<SleepTarget>,
    digest: String,
    cursor: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SleepCycle {
    enabled: bool,
    completed_cycles: u64,
    last_completed_size: usize,
    scope: Option<ReviewScope>,
    priority: VecDeque<SleepTarget>,
    prefer_priority: bool,
    findings: BTreeMap<String,SleepReviewFinding>,
    batches: u64,
}

impl Default for SleepCycle {
    fn default() -> Self {
        Self {enabled:true,completed_cycles:0,last_completed_size:0,scope:None,
            priority:VecDeque::new(),prefer_priority:true,findings:BTreeMap::new(),batches:0}
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepCycleStatus {
    pub enabled: bool,
    pub completed_cycles: u64,
    pub current_cycle: Option<u64>,
    pub scope_size: usize,
    pub cursor: usize,
    pub last_completed_size: usize,
    pub priority_queued: usize,
    pub findings: usize,
    pub unreviewed_findings: usize,
    pub batches: u64,
    pub phase: TmePhase,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepStepReport {
    pub cycle: Option<u64>,
    pub inspected: Vec<SleepTarget>,
    pub acknowledged_operations: Vec<String>,
    pub newly_pending: Vec<SleepReviewFinding>,
    pub cycle_completed: bool,
    pub idle: bool,
    pub status: SleepCycleStatus,
}

fn sha<T:Serialize>(v:&T)->Result<String,String> {
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))
}
fn good_digest(v:&str)->bool { v.len()==64 && v.bytes().all(|b|b.is_ascii_hexdigit()) }
fn valid_target(t:&SleepTarget)->bool {
    match t {
        SleepTarget::Token{id}|SleepTarget::LegacyExperience{id}|SleepTarget::ContextualEvidence{id}
        |SleepTarget::Experience{id}|SleepTarget::Abstraction{id}=>!id.is_empty(),
        SleepTarget::Relation{key}|SleepTarget::Transition{key}=>serde_json::from_str::<(String,String)>(key)
            .is_ok_and(|(a,b)|!a.is_empty()&&!b.is_empty()),
        SleepTarget::Anchor{subject}=>match subject {
            AnchorSubject::Token{token_id}=>!token_id.is_empty(),
            AnchorSubject::Relation{from,to}=>!from.is_empty()&&!to.is_empty(),
        },
        SleepTarget::SkillRevision{skill_id,revision}=>!skill_id.is_empty()&&*revision>0,
        SleepTarget::DuplicateGroup{digest,members,..}=>good_digest(digest)&&members.len()<=DUPLICATE_CHUNK
            &&members.iter().all(|id|!id.is_empty())&&members.iter().collect::<BTreeSet<_>>().len()==members.len(),
    }
}

impl Memory {
    pub(crate) fn continuous_sleep_enabled(&self)->bool {
        self.sleep_cycle.as_ref().is_some_and(|s|s.enabled)
    }
    pub(crate) fn has_sleep_cycle(&self)->bool { self.sleep_cycle.is_some() }

    pub fn enable_sleep_cycle(&mut self)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active {return Err("Enable cycle in ACTIVE".into());}
        self.sleep_cycle.get_or_insert_with(SleepCycle::default).enabled=true;
        self.lifecycle_request_maintenance();
        Ok(())
    }
    pub fn disable_sleep_cycle(&mut self)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active {return Err("Disable cycle in ACTIVE".into());}
        self.sleep_cycle.as_mut().ok_or("Cycle not configured")?.enabled=false;
        // Never clear pending maintenance/finding history here.
        Ok(())
    }
    pub fn pause_sleep_cycle(&mut self)->Result<(),String> {
        if !self.continuous_sleep_enabled() || self.lifecycle.phase!=TmePhase::Sleep {
            return Err("Pause requires an enabled cycle in SLEEP".into());
        }
        self.lifecycle.phase=TmePhase::Standby;
        self.lifecycle.pending_maintenance=true;
        Ok(())
    }

    pub fn sleep_cycle_status(&self)->SleepCycleStatus {
        let s=self.sleep_cycle.as_ref();
        SleepCycleStatus {
            enabled:self.continuous_sleep_enabled(), completed_cycles:s.map_or(0,|s|s.completed_cycles),
            current_cycle:s.and_then(|s|s.scope.as_ref().map(|_|s.completed_cycles.saturating_add(1))),
            scope_size:s.and_then(|s|s.scope.as_ref()).map_or(0,|v|v.items.len()),
            cursor:s.and_then(|s|s.scope.as_ref()).map_or(0,|v|v.cursor),
            last_completed_size:s.map_or(0,|s|s.last_completed_size),
            priority_queued:s.map_or(0,|s|s.priority.len()), findings:s.map_or(0,|s|s.findings.len()),
            unreviewed_findings:s.map_or(0,|s|s.findings.values().filter(|f|!f.reviewed_without_change).count()),
            batches:s.map_or(0,|s|s.batches),phase:self.lifecycle.phase,
        }
    }
    pub fn sleep_cycle_findings(&self)->Vec<&SleepReviewFinding> {
        self.sleep_cycle.as_ref().map_or_else(Vec::new,|s|s.findings.values().collect())
    }

    fn sleep_target_exists(&self,t:&SleepTarget)->bool {
        match t {
            SleepTarget::Token{id}=>self.states.contains_key(id),
            SleepTarget::Relation{key}=>self.relations.contains_key(key),
            SleepTarget::Transition{key}=>self.transitions.contains_key(key),
            SleepTarget::LegacyExperience{id}=>self.experiences.contains_key(id),
            SleepTarget::ContextualEvidence{id}=>self.contextual_evidence.contains_key(id),
            SleepTarget::Experience{id}=>self.experience_by_id(id).is_some(),
            SleepTarget::Anchor{subject}=>self.significance_anchor(subject).is_some(),
            SleepTarget::Abstraction{id}=>self.abstraction_records.contains_key(id),
            SleepTarget::SkillRevision{skill_id,revision}=>self.skill_revision_keys().any(|(id,rev)|id==skill_id.as_str()&&rev==*revision),
            SleepTarget::DuplicateGroup{..}=>true,
        }
    }

    /// Priorities are explicit runtime requests. Duplicate groups are derived
    /// solely from the scope builder; callers cannot fabricate their members.
    pub fn prioritize_sleep_target(&mut self,t:SleepTarget)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active || !self.continuous_sleep_enabled()
            || matches!(&t,SleepTarget::DuplicateGroup{..}) || !valid_target(&t) || !self.sleep_target_exists(&t) {
            return Err("Invalid sleep priority or phase".into());
        }
        let s=self.sleep_cycle.as_mut().ok_or("Missing cycle")?;
        if s.priority.contains(&t) {return Ok(());}
        if s.priority.len()>=MAX_PRIORITY {return Err("Priority queue full".into());}
        s.priority.push_back(t);
        Ok(())
    }

    fn build_sleep_scope(&self)->Result<Vec<SleepTarget>,String> {
        let mut v=Vec::new();
        v.extend(self.states.keys().map(|id|SleepTarget::Token{id:id.clone()}));
        v.extend(self.relations.keys().map(|key|SleepTarget::Relation{key:key.clone()}));
        v.extend(self.transitions.keys().map(|key|SleepTarget::Transition{key:key.clone()}));
        v.extend(self.experiences.keys().map(|id|SleepTarget::LegacyExperience{id:id.clone()}));
        v.extend(self.contextual_evidence.keys().map(|id|SleepTarget::ContextualEvidence{id:id.clone()}));
        v.extend(self.experience_ids().map(|id|SleepTarget::Experience{id:id.to_owned()}));
        v.extend(self.significance_anchors().into_iter().map(|a|SleepTarget::Anchor{subject:a.registration.subject.clone()}));
        v.extend(self.abstraction_records.keys().map(|id|SleepTarget::Abstraction{id:id.clone()}));
        v.extend(self.skill_revision_keys().map(|(id,revision)|SleepTarget::SkillRevision{skill_id:id.into(),revision}));
        for group in self.maintenance_duplicate_groups() {
            let first=self.text_memories.get(&group[0]).ok_or("Missing duplicate text")?;
            let digest=sha(&(first.text.as_str(),first.source.as_str()))?;
            // Large exact-match groups share their first member across chunks,
            // so every original has a comparison within a bounded group.
            for (chunk,rest) in group[1..].chunks(DUPLICATE_CHUNK-1).enumerate() {
                let mut members=vec![group[0].clone()]; members.extend_from_slice(rest);
                v.push(SleepTarget::DuplicateGroup{digest:digest.clone(),chunk,members});
            }
        }
        // Revisit stale work identities. A changed duplicate membership is
        // replaced by the corresponding new chunk or verified as absent.
        let mut keys=BTreeSet::new();
        for item in &v {keys.insert(item.key()?);}
        if let Some(s)=&self.sleep_cycle {
            for (k,f) in &s.findings {
                if !keys.contains(k) {
                    let t=match &f.target {
                        SleepTarget::DuplicateGroup{digest,chunk,..}=>SleepTarget::DuplicateGroup{
                            digest:digest.clone(),chunk:*chunk,members:vec![]},
                        other=>other.clone(),
                    };
                    v.push(t);
                }
            }
        }
        if v.is_empty() {
            if let Some(s)=&self.sleep_cycle {v.extend(s.priority.iter().cloned());}
        }
        Ok(v)
    }

    /// Return a local finding and its current input fingerprint. Clean items
    /// are still visited. Only exact operation counters are auto-acknowledged.
    fn sleep_inspect(&self,t:&SleepTarget)->Result<Option<(MaintenanceFinding,String)>,String> {
        if !self.sleep_target_exists(t) {return Ok(None);}
        let result=match t {
            SleepTarget::Token{id}=>self.inspect_pending_operations(id)?
                .map(|f| Ok::<_,String>((f,sha(&self.dynamics(id))?))).transpose()?,
            SleepTarget::Transition{key}=>self.inspect_mixed_transition(key)?
                .map(|f| Ok::<_,String>((f,sha(&self.transitions[key])?))).transpose()?,
            SleepTarget::LegacyExperience{id}=>self.inspect_unresolved_experience(id)
                .map(|f| Ok::<_,String>((f,sha(&self.experiences[id])?))).transpose()?,
            SleepTarget::Anchor{subject}=>{
                let a=self.significance_anchor(subject).ok_or("Missing anchor")?;
                let (ids, fingerprint)=match subject {
                    AnchorSubject::Token{token_id}=>(vec![token_id.clone()],sha(&(a,self.dynamics(token_id).map(|d|d.stability),self.retention_estimate(token_id),self.token_inertia(token_id)))?),
                    AnchorSubject::Relation{from,to}=>{
                        let key=serde_json::to_string(&(from,to)).map_err(|e|e.to_string())?;
                        (vec![from.clone(),to.clone()],sha(&(a,self.relations.get(&key),self.relation_inertia(from,to)))?)
                    }
                };
                Some((MaintenanceFinding{kind:MaintenanceFindingKind::AnchorReassessment,token_ids:ids,
                    note:"Review significance only if justified; no automatic adjustment".into(),requires_semantics:true},fingerprint))
            }
            SleepTarget::SkillRevision{skill_id,revision}=>self.skill_review_candidate(skill_id,*revision)?,
            SleepTarget::DuplicateGroup{digest,members,..}=>{
                let mut ids=Vec::new();
                let mut entries=Vec::new();
                for id in members {
                    if self.token_kind(id)!=Some(TokenKind::Memory)||self.is_anchor(id)==Some(true)
                        ||!self.experiences_for_token(id).is_empty()||self.is_significance_protected(id) {continue;}
                    if let Some(e)=self.text_memories.get(id) {
                        if sha(&(e.text.as_str(),e.source.as_str()))?.as_str()==digest.as_str() {
                            ids.push(id.clone()); entries.push((id,e));
                        }
                    }
                }
                (ids.len()>=2).then(|| Ok::<_,String>((Self::duplicate_finding(ids),sha(&entries)?))).transpose()?
            }
            // Their structural validation is performed by the shared state
            // validator. No autonomous causal or semantic judgment is claimed.
            SleepTarget::Relation{..}|SleepTarget::ContextualEvidence{..}|SleepTarget::Experience{..}|SleepTarget::Abstraction{..}=>None,
        };
        Ok(result)
    }

    /// Read-only, targeted Reflection using the same inspection as SLEEP.
    /// No counter acknowledgement, mutation or semantic judgment.
    pub fn preview_sleep_target(&self,target:&SleepTarget)->Result<Option<(MaintenanceFinding,String)>,String> {
        if self.lifecycle.phase!=TmePhase::Active || !valid_target(target)
            || matches!(target,SleepTarget::DuplicateGroup{..}) || !self.sleep_target_exists(target) {
            return Err("Invalid Reflection target or phase".into());
        }
        self.sleep_inspect(target)
    }

    /// Explicit semantic review acknowledgement. This does not resolve the
    /// underlying issue or commit any semantic change; stale data is rejected.
    pub fn note_sleep_finding_reviewed(&mut self,target:&SleepTarget,fingerprint:&str)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active {return Err("Finding review requires ACTIVE".into());}
        let k=target.key()?;
        let stored=self.sleep_cycle.as_ref().and_then(|s|s.findings.get(&k)).ok_or("Unknown sleep finding")?;
        if &stored.target!=target || stored.fingerprint!=fingerprint {return Err("Stale sleep finding identity".into());}
        let (_,current)=self.sleep_inspect(target)?.ok_or("Finding no longer applies")?;
        if current!=fingerprint {return Err("Stale sleep finding inputs".into());}
        self.sleep_cycle.as_mut().unwrap().findings.get_mut(&k).unwrap().reviewed_without_change=true;
        Ok(())
    }

    /// Explicitly reopen a reviewed finding when new context warrants another
    /// semantic evaluation, even if its own local input fingerprint is unchanged.
    pub fn reopen_sleep_finding(&mut self,target:&SleepTarget,fingerprint:&str)->Result<(),String> {
        // Reuse identity/freshness checks. No change until the check succeeds.
        self.note_sleep_finding_reviewed(target,fingerprint)?;
        self.sleep_cycle.as_mut().unwrap().findings.get_mut(&target.key()?).unwrap().reviewed_without_change=false;
        Ok(())
    }

    pub fn sleep_cycle_step(&mut self,budget:usize)->Result<SleepStepReport,String> {
        if !self.continuous_sleep_enabled()||self.lifecycle.phase!=TmePhase::Sleep
            || !(1..=MAX_BATCH).contains(&budget) {return Err("Invalid continuous SLEEP phase or budget".into());}
        let mut staged=self.clone();
        if staged.sleep_cycle.as_ref().unwrap().scope.is_none() {
            let items=staged.build_sleep_scope()?;
            if items.is_empty()&&staged.sleep_cycle.as_ref().unwrap().priority.is_empty() {
                return Ok(SleepStepReport{cycle:None,inspected:vec![],acknowledged_operations:vec![],
                    newly_pending:vec![],cycle_completed:false,idle:true,status:self.sleep_cycle_status()});
            }
            let digest=sha(&items)?;
            staged.sleep_cycle.as_mut().unwrap().scope=Some(ReviewScope{items,digest,cursor:0});
        }
        let cycle=staged.sleep_cycle.as_ref().unwrap().completed_cycles.checked_add(1).ok_or("Cycle counter overflow")?;
        let mut inspected=Vec::new();
        let mut acknowledged_operations=Vec::new();
        let mut newly_pending=Vec::new();
        let mut cycle_completed=false;
        for _ in 0..budget {
            let item={
                let s=staged.sleep_cycle.as_mut().unwrap();
                let scope=s.scope.as_mut().unwrap();
                if scope.cursor>=scope.items.len() {break;}
                if s.prefer_priority&&!s.priority.is_empty() {
                    s.prefer_priority=false;
                    s.priority.pop_front().unwrap()
                } else {
                    let t=scope.items[scope.cursor].clone(); scope.cursor+=1;
                    s.prefer_priority=true;
                    t
                }
            };
            let key=item.key()?;
            let finding=staged.sleep_inspect(&item)?;
            match finding {
                Some((f,_)) if f.kind==MaintenanceFindingKind::PendingOperations=>{
                    let id=f.token_ids.first().ok_or("Missing operation target")?;
                    let d=staged.dynamics(id).ok_or("Missing dynamics")?;
                    staged.acknowledge_exact_operations(&[OperationAcknowledgement{token_id:id.clone(),expected_operations:d.operations}])?;
                    acknowledged_operations.push(id.clone());
                    staged.sleep_cycle.as_mut().unwrap().findings.remove(&key);
                }
                Some((f,fingerprint))=>{
                    let s=staged.sleep_cycle.as_mut().unwrap();
                    if let Some(existing)=s.findings.get_mut(&key).filter(|old|old.fingerprint==fingerprint&&old.target==item) {
                        existing.last_seen_cycle=cycle;
                    } else {
                        let entry=SleepReviewFinding{target:item.clone(),finding:f,fingerprint,
                            reviewed_without_change:false,first_seen_cycle:cycle,last_seen_cycle:cycle};
                        s.findings.insert(key,entry.clone()); newly_pending.push(entry);
                    }
                }
                None=>{staged.sleep_cycle.as_mut().unwrap().findings.remove(&key);}
            }
            inspected.push(item);
            let s=staged.sleep_cycle.as_mut().unwrap();
            let scope=s.scope.as_ref().unwrap();
            if scope.cursor==scope.items.len() {
                s.last_completed_size=scope.items.len();
                s.completed_cycles=cycle;
                s.scope=None;
                cycle_completed=true;
                break; // never start a second baseline in the same step
            }
        }
        // Scope may contain only retired priority work. Avoid reporting a
        // fictitious completed cycle if no item was visited.
        if inspected.is_empty() {return Err("Empty sleep scope; retry after new work".into());}
        let s=staged.sleep_cycle.as_mut().unwrap();
        s.batches=s.batches.checked_add(1).ok_or("Batch counter overflow")?;
        staged.validate_state_metadata()?;
        let status=staged.sleep_cycle_status();
        *self=staged;
        Ok(SleepStepReport{cycle:Some(cycle),inspected,acknowledged_operations,newly_pending,
            cycle_completed,idle:false,status})
    }

    pub(crate) fn validate_sleep_cycle(&self)->Result<(),String> {
        let Some(s)=&self.sleep_cycle else {return Ok(());};
        if s.enabled&&!self.lifecycle.pending_maintenance || s.priority.len()>MAX_PRIORITY
            || s.completed_cycles>s.batches || (s.completed_cycles==0&&s.last_completed_size!=0) {
            return Err("Invalid continuous SLEEP state".into());
        }
        let mut keys=BTreeSet::new();
        for t in &s.priority {
            if matches!(t,SleepTarget::DuplicateGroup{..})||!valid_target(t)||!keys.insert(t.key()?) {
                return Err("Invalid sleep priority queue".into());
            }
        }
        if let Some(scope)=&s.scope {
            let mut keys=BTreeSet::new();
            if scope.items.is_empty()||scope.cursor>=scope.items.len()||sha(&scope.items)?!=scope.digest {
                return Err("Invalid sleep scope checkpoint".into());
            }
            for t in &scope.items {
                if !valid_target(t)||!keys.insert(t.key()?) {return Err("Invalid scoped sleep target".into());}
            }
        }
        let max_cycle=s.completed_cycles.checked_add(if s.scope.is_some() {1} else {0}).ok_or("Cycle count overflow")?;
        for (key,f) in &s.findings {
            if *key!=f.target.key()?||!valid_target(&f.target)||!good_digest(&f.fingerprint)
                ||f.first_seen_cycle==0||f.first_seen_cycle>f.last_seen_cycle||f.last_seen_cycle>max_cycle
                ||f.finding.kind==MaintenanceFindingKind::PendingOperations {
                return Err("Invalid persisted sleep finding".into());
            }
        }
        Ok(())
    }
}
