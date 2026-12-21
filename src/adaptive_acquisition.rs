//! An opt-in source-selection and attempt ledger around existing retrieval.
//! No tools, network I/O, automatic admission, truth decisions or weight changes.
use crate::{acquisition::AcquisitionFeedback, external_acquisition::ExternalSourceKind,
    lifecycle::TmePhase, Memory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_ATTEMPTS: usize = 64;
const MAX_OFFERS: usize = 32;
const MAX_VECTOR: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum InformationNeed {
    RetrievalFailure,
    InformationGap,
    FreshnessRequirement,
    ContradictoryEvidence,
    PersonalExperience,
    Orientation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum AcquisitionRoute {
    InternalGraph,
    InternalGlobal,
    External { source_kind: ExternalSourceKind, source_id: String },
}

impl AcquisitionRoute {
    fn key(&self)->Result<String,String> {serde_json::to_string(self).map_err(|e|e.to_string())}
    fn external(&self)->bool {matches!(self,Self::External{..})}
    fn validate(&self)->Result<(),String> {
        if let Self::External{source_id,..}=self {
            if !nonempty(source_id,512) {return Err("Invalid external source identifier".into());}
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SourceFit { Direct, Clue }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum FreshnessCapability { CurrentCapable, Historical, Unknown }

/// Catalog classification, not a verification of any particular result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SourceBasis { Primary, Secondary, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SelectionProfile { LowerEstimatedCost, LowerEstimatedLatency }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceOffer {
    pub route: AcquisitionRoute,
    /// Host-discovered availability, not permission to execute.
    pub available: bool,
    /// Task-specific suitability supplied by the host, not factual correctness.
    pub fit: SourceFit,
    pub freshness: FreshnessCapability,
    pub basis: SourceBasis,
    pub estimated_cost_units: u64,
    pub estimated_latency_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdaptiveAcquisitionRequest {
    pub id: String,
    pub question: String,
    pub need: InformationNeed,
    /// None enables orientation/global search in a new or disconnected memory.
    pub anchor_id: Option<String>,
    pub query_vector: Vec<f32>,
    pub max_depth: usize,
    pub batch_size: usize,
    pub max_attempts: usize,
    /// A runtime-supplied freshness window, required for current information.
    pub max_age_ms: Option<u64>,
    pub max_estimated_cost_units: u64,
    pub max_estimated_latency_ms: u64,
    pub profile: SelectionProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ExternalOutcome { Found, Ambiguous, NotFound, SourceOutdated, Unauthorized, ToolError }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalResult {
    pub outcome: ExternalOutcome,
    /// An attributable result or failure receipt, not proof of its accuracy.
    pub reference: String,
    /// Source observation time, if known; the runtime supplies these times.
    pub observed_at_unix_ms: Option<i64>,
    pub received_at_unix_ms: i64,
    /// An optional new search embedding based on an actual returned clue.
    /// No text or source result is admitted into memory by this operation.
    pub new_query_vector: Option<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum AttemptOutcome {
    InternalCandidates { candidate_ids: Vec<String> },
    NoInternalCandidatesInScope,
    AwaitingExternalResult,
    ExternalResult { result: ExternalResult },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcquisitionAttempt {
    pub number: usize,
    pub offer: SourceOffer,
    pub effective_fit: SourceFit,
    pub outcome: AttemptOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum AcquisitionClosure { ContextSufficient, Unresolved, Cancelled }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureRecord {
    pub reason: AcquisitionClosure,
    pub assessed_at_unix_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdaptiveAcquisitionSession {
    pub request: AdaptiveAcquisitionRequest,
    pub attempts: Vec<AcquisitionAttempt>,
    pub closure: Option<ClosureRecord>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SelectionStatus { Ready, AwaitingExternalResult, BudgetExhausted, NoEligibleSource, Closed }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ExclusionReason { Unavailable, AlreadyAttempted, MissingAnchor, NoUnseenCandidatesInScope, EstimateExceedsBudget }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcludedSource { pub route: AcquisitionRoute, pub reason: ExclusionReason }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSelection {
    pub offer: SourceOffer,
    pub effective_fit: SourceFit,
    /// An external selection is only a request to the authorized host.
    pub requires_gateway_authorization: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcquisitionPlan {
    pub status: SelectionStatus,
    pub need: InformationNeed,
    pub selection: Option<SourceSelection>,
    pub excluded: Vec<ExcludedSource>,
    pub attempts_remaining: usize,
    pub estimated_cost_remaining: u64,
    pub estimated_latency_remaining_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcquisitionAdvance {
    pub plan: AcquisitionPlan,
    pub committed_attempt: Option<AcquisitionAttempt>,
}

fn nonempty(v:&str,max:usize)->bool { !v.trim().is_empty() && v.len()<=max }
fn valid_vector(v:&[f32])->bool {
    !v.is_empty() && v.len()<=MAX_VECTOR && v.iter().all(|x|x.is_finite())
        && v.iter().any(|x|*x!=0.0)
}

fn fresh_at(result:&ExternalResult,as_of:i64,max_age:Option<u64>)->bool {
    result.observed_at_unix_ms.zip(max_age).is_some_and(|(observed,age)|
        observed>=0 && observed<=result.received_at_unix_ms && result.received_at_unix_ms<=as_of
        && (as_of-observed) as u64<=age)
}

fn effective_fit(need:InformationNeed,offer:&SourceOffer)->SourceFit {
    // A cached recollection is not a live observation. A third party's
    // account is not this entity's first-person memory.
    if (need==InformationNeed::FreshnessRequirement &&
        (!offer.route.external() || offer.freshness!=FreshnessCapability::CurrentCapable))
        || (need==InformationNeed::PersonalExperience && offer.route.external())
        || (need==InformationNeed::ContradictoryEvidence && offer.basis!=SourceBasis::Primary) {
        SourceFit::Clue
    } else {offer.fit}
}

impl AdaptiveAcquisitionSession {
    fn current_query(&self)->&[f32] {
        self.attempts.iter().rev().find_map(|a|match &a.outcome {
            AttemptOutcome::ExternalResult{result}=>result.new_query_vector.as_deref(),
            _=>None,
        }).unwrap_or(&self.request.query_vector)
    }
    fn seen(&self)->BTreeSet<String> {
        let mut seen=BTreeSet::new();
        // A new qualified cue starts a search revision; old attempts and
        // their costs remain recorded. A recalled token may be relevant now.
        for a in &self.attempts {
            match &a.outcome {
                AttemptOutcome::InternalCandidates{candidate_ids}=>seen.extend(candidate_ids.iter().cloned()),
                AttemptOutcome::ExternalResult{result} if result.new_query_vector.is_some()=>seen.clear(),
                _=>(),
            }
        }
        seen
    }
    fn scope_exhausted(&self,route:&AcquisitionRoute)->bool {
        self.attempts.iter().rev().take_while(|a|!matches!(&a.outcome,
            AttemptOutcome::ExternalResult{result} if result.new_query_vector.is_some()))
            .any(|a|&a.offer.route==route&&matches!(&a.outcome,AttemptOutcome::NoInternalCandidatesInScope))
    }
    fn pending(&self)->bool {
        self.attempts.last().is_some_and(|a|matches!(&a.outcome,AttemptOutcome::AwaitingExternalResult))
    }
    fn spent(&self)->Result<(u64,u64),String> {
        self.attempts.iter().try_fold((0u64,0u64),|(cost,time),a|Ok((
            cost.checked_add(a.offer.estimated_cost_units).ok_or("Estimated cost overflow")?,
            time.checked_add(a.offer.estimated_latency_ms).ok_or("Estimated latency overflow")?,
        )))
    }
    fn latest_receipt_time(&self)->i64 {
        self.attempts.iter().filter_map(|a|match &a.outcome {
            AttemptOutcome::ExternalResult{result}=>Some(result.received_at_unix_ms),
            _=>None,
        }).max().unwrap_or(0)
    }

}

impl Memory {
    pub(crate) fn has_adaptive_acquisition(&self)->bool { !self.adaptive_acquisition_sessions.is_empty() }

    fn require_active_adaptive(&self)->Result<(),String> {
        if self.lifecycle.phase!=TmePhase::Active {return Err("Adaptive acquisition requires ACTIVE".into());}
        Ok(())
    }
    fn validate_adaptive_request(&self,r:&AdaptiveAcquisitionRequest)->Result<(),String> {
        if !nonempty(&r.id,128)||!nonempty(&r.question,2048)||!valid_vector(&r.query_vector)
            ||!(1..=8).contains(&r.max_depth)||!(1..=20).contains(&r.batch_size)
            ||!(1..=MAX_ATTEMPTS).contains(&r.max_attempts)
            ||(r.need==InformationNeed::FreshnessRequirement && r.max_age_ms.is_none())
            ||r.anchor_id.as_ref().is_some_and(|id|!nonempty(id,512)) {
            return Err("Invalid adaptive acquisition request".into());
        }
        Ok(())
    }
    pub fn adaptive_acquisition_start(&mut self,request:AdaptiveAcquisitionRequest)->Result<(),String> {
        self.require_active_adaptive()?;
        self.validate_adaptive_request(&request)?;
        if request.anchor_id.as_ref().is_some_and(|id|!self.states.contains_key(id)) {return Err("Unknown initial anchor".into());}
        if self.adaptive_acquisition_sessions.contains_key(&request.id) {return Err("Duplicate adaptive session".into());}
        self.adaptive_acquisition_sessions.insert(request.id.clone(),AdaptiveAcquisitionSession{
            request,attempts:vec![],closure:None,
        });
        Ok(())
    }
    pub fn adaptive_acquisition_get(&self,id:&str)->Option<&AdaptiveAcquisitionSession> {
        self.adaptive_acquisition_sessions.get(id)
    }

    /// Reuse existing graph acquisition and global semantic retrieval; no new
    /// scoring equation, index, state mutation or inference of correctness.
    fn adaptive_internal_candidates(&self,s:&AdaptiveAcquisitionSession,route:&AcquisitionRoute,
        seen:&BTreeSet<String>)->Result<Option<Vec<String>>,String> {
        let r=&s.request;
        Ok(match route {
            AcquisitionRoute::InternalGraph=>{
                let Some(anchor)=r.anchor_id.as_ref().filter(|id|self.states.contains_key(*id)) else {return Ok(None);};
                // Historical receipts may outlive their tokens. The legacy graph
                // preview requires its seen IDs to be live.
                let live_seen=seen.iter().filter(|id|self.states.contains_key(*id)).cloned().collect();
                // Ask for the shallowest *unseen* eligible batch in this scope.
                let batch=self.acquisition_preview(anchor,s.current_query(),AcquisitionFeedback::Insufficient,
                    &live_seen,r.max_depth,r.batch_size)?;
                Some(batch.results.into_iter().map(|v|v.token_id).collect())
            }
            AcquisitionRoute::InternalGlobal=>{
                // Global fallback is an existing read-only ranking; no positive
                // relation is required. No claim that semantic matches are true.
                let preview=self.retrieval_priority_preview(s.current_query(),self.states.len().max(1))?;
                Some(preview.candidates.into_iter()
                    .filter(|v|!seen.contains(&v.token_id)&&r.anchor_id.as_ref()!=Some(&v.token_id))
                    .take(r.batch_size).map(|v|v.token_id).collect())
            }
            AcquisitionRoute::External{..}=>return Err("External route is not an internal search".into()),
        })
    }

    pub fn adaptive_acquisition_plan(&self,id:&str,offers:&[SourceOffer])->Result<AcquisitionPlan,String> {
        let s=self.adaptive_acquisition_get(id).ok_or("Unknown adaptive session")?;
        self.validate_adaptive_request(&s.request)?;
        if offers.len()>MAX_OFFERS {return Err("Too many source offers".into());}
        let mut unique=BTreeSet::new();
        for offer in offers {
            offer.route.validate()?;
            if !unique.insert(offer.route.key()?) {return Err("Duplicate source offer".into());}
        }
        let (cost,time)=s.spent()?;
        let mut plan=AcquisitionPlan{
            status:SelectionStatus::NoEligibleSource,need:s.request.need,selection:None,excluded:vec![],
            attempts_remaining:s.request.max_attempts.checked_sub(s.attempts.len()).ok_or("Attempt budget corrupted")?,
            estimated_cost_remaining:s.request.max_estimated_cost_units.checked_sub(cost).ok_or("Cost budget corrupted")?,
            estimated_latency_remaining_ms:s.request.max_estimated_latency_ms.checked_sub(time).ok_or("Latency budget corrupted")?,
        };
        if s.closure.is_some() {plan.status=SelectionStatus::Closed;return Ok(plan);}
        if s.pending() {plan.status=SelectionStatus::AwaitingExternalResult;return Ok(plan);}
        if plan.attempts_remaining==0 {plan.status=SelectionStatus::BudgetExhausted;return Ok(plan);}
        let mut ranked=Vec::new();
        let mut over_budget=false;
        for offer in offers {
            let reason=if !offer.available {Some(ExclusionReason::Unavailable)}
                else if offer.route.external()&&s.attempts.iter().any(|a|a.offer.route==offer.route) {
                    Some(ExclusionReason::AlreadyAttempted)
                } else if matches!(&offer.route,AcquisitionRoute::InternalGraph)&&!s.request.anchor_id.as_ref().is_some_and(|id|self.states.contains_key(id)) {
                    Some(ExclusionReason::MissingAnchor)
                } else if !offer.route.external()&&s.scope_exhausted(&offer.route) {
                    Some(ExclusionReason::NoUnseenCandidatesInScope)
                } else if offer.estimated_cost_units>plan.estimated_cost_remaining
                    ||offer.estimated_latency_ms>plan.estimated_latency_remaining_ms {
                    over_budget=true;Some(ExclusionReason::EstimateExceedsBudget)
                } else {None};
            if let Some(reason)=reason {plan.excluded.push(ExcludedSource{route:offer.route.clone(),reason});continue;}
            let (primary,secondary)=match s.request.profile {
                SelectionProfile::LowerEstimatedCost=>(offer.estimated_cost_units,offer.estimated_latency_ms),
                SelectionProfile::LowerEstimatedLatency=>(offer.estimated_latency_ms,offer.estimated_cost_units),
            };
            let fit=effective_fit(s.request.need,offer);
            ranked.push(((fit,primary,secondary,offer.basis,offer.route.key()?),SourceSelection{
                offer:offer.clone(),effective_fit:fit,
                requires_gateway_authorization:offer.route.external(),
            }));
        }
        ranked.sort_by(|a,b|a.0.cmp(&b.0));
        plan.excluded.sort_by_key(|e|e.route.key().unwrap_or_default());
        if let Some((_,choice))=ranked.into_iter().next() {
            plan.status=SelectionStatus::Ready;plan.selection=Some(choice);
        } else if over_budget {plan.status=SelectionStatus::BudgetExhausted;}
        Ok(plan)
    }

    /// The caller executes only the returned external request, after live
    /// gateway authorization. Reserve the attempt before handing it off.
    /// A pending request survives a crash and blocks further attempts.
    pub fn adaptive_acquisition_advance(&mut self,id:&str,offers:&[SourceOffer])->Result<AcquisitionAdvance,String> {
        self.require_active_adaptive()?;
        let plan=self.adaptive_acquisition_plan(id,offers)?;
        let Some(choice)=&plan.selection else {return Ok(AcquisitionAdvance{plan,committed_attempt:None});};
        let s=self.adaptive_acquisition_get(id).ok_or("Unknown adaptive session")?;
        let outcome=if choice.requires_gateway_authorization {
            AttemptOutcome::AwaitingExternalResult
        } else {
            let ids=self.adaptive_internal_candidates(s,&choice.offer.route,&s.seen())?
                .ok_or("Selected internal route has no anchor")?;
            if ids.is_empty() {AttemptOutcome::NoInternalCandidatesInScope}
            else {AttemptOutcome::InternalCandidates{candidate_ids:ids}}
        };
        let attempt=AcquisitionAttempt{number:s.attempts.len()+1,offer:choice.offer.clone(),
            effective_fit:choice.effective_fit,outcome};
        self.adaptive_acquisition_sessions.get_mut(id).unwrap().attempts.push(attempt.clone());
        Ok(AcquisitionAdvance{plan,committed_attempt:Some(attempt)})
    }

    pub fn adaptive_acquisition_record_result(&mut self,id:&str,attempt_number:usize,
        result:ExternalResult)->Result<(),String> {
        self.require_active_adaptive()?;
        let s=self.adaptive_acquisition_get(id).ok_or("Unknown adaptive session")?;
        let last=s.attempts.last().ok_or("No pending external attempt")?;
        if s.closure.is_some()||last.number!=attempt_number||!s.pending() {
            return Err("Result does not match pending external attempt".into());
        }
        Self::validate_adaptive_result(&result,s.current_query(),&s.request,last.effective_fit)?;
        if result.received_at_unix_ms<s.latest_receipt_time() {return Err("External receipts must be chronological".into());}
        if result.new_query_vector.is_some()&&s.attempts.iter().any(|a|matches!(&a.outcome,
            AttemptOutcome::ExternalResult{result:old} if old.reference==result.reference)) {
            return Err("A repeated result reference cannot initiate a new search revision".into());
        }
        self.adaptive_acquisition_sessions.get_mut(id).unwrap().attempts.last_mut().unwrap().outcome=
            AttemptOutcome::ExternalResult{result};
        Ok(())
    }
    fn validate_adaptive_result(result:&ExternalResult,previous_query:&[f32],request:&AdaptiveAcquisitionRequest,fit:SourceFit)->Result<(),String> {
        if !nonempty(&result.reference,512)||result.received_at_unix_ms<0
            ||result.observed_at_unix_ms.is_some_and(|v|v<0||v>result.received_at_unix_ms) {
            return Err("External result requires valid provenance and timestamps".into());
        }
        if request.need==InformationNeed::FreshnessRequirement&&fit==SourceFit::Direct
            &&result.outcome==ExternalOutcome::Found&&!fresh_at(result,result.received_at_unix_ms,request.max_age_ms) {
            return Err("Current result needs an observation within the freshness window; report source_outdated or ambiguity instead".into());
        }
        if let Some(q)=&result.new_query_vector {
            if !matches!(result.outcome,ExternalOutcome::Found|ExternalOutcome::Ambiguous)
                ||!valid_vector(q)||q.len()!=previous_query.len()||q.as_slice()==previous_query {
                return Err("Invalid external cue or search revision".into());
            }
        }
        Ok(())
    }
    fn has_direct_context(&self,s:&AdaptiveAcquisitionSession,as_of:i64)->bool {
        s.attempts.iter().any(|a|a.effective_fit==SourceFit::Direct && match &a.outcome {
            AttemptOutcome::InternalCandidates{candidate_ids}=>{
                if s.request.need==InformationNeed::PersonalExperience {
                    // A read or reported record isn't first-person evidence.
                    candidate_ids.iter().any(|id|self.experiences_for_token(id).iter()
                        .any(|e|e.input.is_autobiographical()&&e.input.available_at_unix_ms<=as_of
                            &&e.input.recorded_at_unix_ms<=as_of))
                } else {!candidate_ids.is_empty()}
            }
            AttemptOutcome::ExternalResult{result}=>result.outcome==ExternalOutcome::Found
                &&result.received_at_unix_ms<=as_of
                &&(s.request.need!=InformationNeed::FreshnessRequirement
                    || fresh_at(result,as_of,s.request.max_age_ms)),
            _=>false,
        })
    }

    /// Completion is a caller assessment, not a proof of truth or competence.
    pub fn adaptive_acquisition_close(&mut self,id:&str,closure:ClosureRecord)->Result<(),String> {
        self.require_active_adaptive()?;
        let s=self.adaptive_acquisition_get(id).ok_or("Unknown adaptive session")?;
        if s.closure.is_some()||s.pending()||closure.assessed_at_unix_ms<s.latest_receipt_time() {
            return Err("Closed session, unresolved external attempt or invalid assessment time".into());
        }
        if closure.reason==AcquisitionClosure::ContextSufficient&&!self.has_direct_context(s,closure.assessed_at_unix_ms) {
            return Err("No suitable direct context delivered; close as unresolved/cancelled or continue".into());
        }
        self.adaptive_acquisition_sessions.get_mut(id).unwrap().closure=Some(closure);
        Ok(())
    }

    pub(crate) fn validate_adaptive_acquisition(&self)->Result<(),String> {
        for (id,s) in &self.adaptive_acquisition_sessions {
            self.validate_adaptive_request(&s.request)?;
            let (cost,time)=s.spent()?;
            if id!=&s.request.id||s.attempts.len()>s.request.max_attempts
                ||cost>s.request.max_estimated_cost_units||time>s.request.max_estimated_latency_ms
                ||(s.closure.is_some()&&s.pending())
                ||s.closure.as_ref().is_some_and(|c|c.assessed_at_unix_ms<s.latest_receipt_time()
                    ||(c.reason==AcquisitionClosure::ContextSufficient&&!self.has_direct_context(s,c.assessed_at_unix_ms))) {
                return Err("Invalid adaptive acquisition session".into());
            }
            let mut seen=BTreeSet::new();
            let mut external_sources=BTreeSet::new();
            let mut exhausted=BTreeSet::new();
            let mut references=BTreeSet::new();
            let mut query=s.request.query_vector.as_slice();
            let mut last_time=0;
            for (i,a) in s.attempts.iter().enumerate() {
                a.offer.route.validate()?;
                if a.number!=i+1||!a.offer.available||a.effective_fit!=effective_fit(s.request.need,&a.offer) {
                    return Err("Invalid adaptive attempt".into());
                }
                let external=a.offer.route.external();
                let route_key=a.offer.route.key()?;
                if external&&!external_sources.insert(route_key.clone()) {return Err("Repeated external route".into());}
                if !external&&exhausted.contains(&route_key) {return Err("Repeated exhausted internal route".into());}
                if matches!(&a.offer.route,AcquisitionRoute::InternalGraph)&&s.request.anchor_id.is_none() {
                    return Err("Graph acquisition without anchor".into());
                }
                match &a.outcome {
                    AttemptOutcome::InternalCandidates{candidate_ids}=>{
                        if external||candidate_ids.is_empty()||candidate_ids.len()>s.request.batch_size
                            ||(matches!(&a.offer.route,AcquisitionRoute::InternalGraph)&&s.request.anchor_id.is_none())
                            ||candidate_ids.iter().any(|v|v.is_empty()||s.request.anchor_id.as_ref()==Some(v)||!seen.insert(v.clone())) {
                            return Err("Invalid internal acquisition attempt".into());
                        }
                    }
                    AttemptOutcome::NoInternalCandidatesInScope=>{
                        if external {return Err("Internal exhaustion on external route".into());}
                        exhausted.insert(route_key);
                    }
                    AttemptOutcome::AwaitingExternalResult=>{
                        if !external||i+1!=s.attempts.len()||s.closure.is_some() {return Err("Invalid pending external attempt".into());}
                    }
                    AttemptOutcome::ExternalResult{result}=>{
                        if !external {return Err("External result on internal route".into());}
                        Self::validate_adaptive_result(result,query,&s.request,a.effective_fit)?;
                        if result.received_at_unix_ms<last_time {return Err("Out-of-order external receipt".into());}
                        last_time=result.received_at_unix_ms;
                        if let Some(v)=&result.new_query_vector {
                            if references.contains(&result.reference) {return Err("Repeated external cue".into());}
                            query=v;seen.clear();exhausted.clear();
                        }
                        references.insert(result.reference.clone());
                    }
                }
            }
        }
        Ok(())
    }
}
