//! Experimental significance anchors, distinct from structural graph anchors.
//! Explicit evidence-bound reviews compare two strategies without selecting
//! production calibration values. No time-based decay, automatic activation,
//! semantic truth judgment or external I/O.
use crate::{experience::EvidenceSource, experience_context::SourceKind, lifecycle::TmePhase,
    relation_dynamics::RelationEvent, token_architecture::inertia_preview, Memory};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnchorSubject {
    Token { token_id: String },
    Relation { from: String, to: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnchorStrategy {
    Binary,
    Continuous { initial_strength: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorPolicy {
    pub strategy: AnchorStrategy,
    pub release_threshold: f32,
    pub restore_threshold: f32,
    /// Independently sourced, consecutive decisive reviews. Minimum two.
    pub minimum_reviews: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnchorEvidence {
    Experience { id: String },
    Contextual { id: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorRegistration {
    pub subject: AnchorSubject,
    pub policy: AnchorPolicy,
    pub evidence: AnchorEvidence,
    pub created_at_unix_ms: i64,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorAssessment { Reaffirm, Relativize, Inconclusive }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorReview {
    pub id: String,
    pub subject: AnchorSubject,
    pub evidence: AnchorEvidence,
    pub reviewed_at_unix_ms: i64,
    pub assessment: AnchorAssessment,
    /// Explicit target of stability/weight (binary) or significance (continuous).
    /// Must be absent for inconclusive judgments.
    pub target: Option<f32>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnchorReviewEntry {
    pub review: AnchorReview,
    pub source_reference: String,
    pub score_before: f32,
    pub score_after: f32,
    pub applied_inertia: f32,
    pub decisive_review_count: usize,
    pub active_after: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignificanceAnchor {
    pub registration: AnchorRegistration,
    pub initial_source_reference: String,
    pub active: bool,
    /// None for binary anchors. Both variants keep immutable review history.
    pub strength: Option<f32>,
    pub reviews: Vec<AnchorReviewEntry>,
}

fn valid_unit(v: f32) -> bool { v.is_finite() && (0.0..=1.0).contains(&v) }
fn nonempty(v: &str, max: usize) -> bool { !v.trim().is_empty() && v.len() <= max }
fn key(subject: &AnchorSubject) -> Result<String, String> {
    serde_json::to_string(subject).map_err(|e| e.to_string())
}
fn rel_key(from: &str, to: &str) -> Result<String, String> {
    serde_json::to_string(&(from, to)).map_err(|e| e.to_string())
}
fn validate_policy(policy: &AnchorPolicy) -> Result<(), String> {
    if !valid_unit(policy.release_threshold) || !valid_unit(policy.restore_threshold)
        || policy.release_threshold >= policy.restore_threshold
        || !(2..=1024).contains(&policy.minimum_reviews)
        || matches!(policy.strategy, AnchorStrategy::Continuous { initial_strength }
            if !valid_unit(initial_strength) || initial_strength < policy.restore_threshold)
    { return Err("Invalid significance anchor experiment policy".into()); }
    Ok(())
}
fn initial_strength(policy: &AnchorPolicy) -> Option<f32> {
    match policy.strategy { AnchorStrategy::Binary => None,
        AnchorStrategy::Continuous { initial_strength } => Some(initial_strength) }
}

fn eligible_target(r: &AnchorReview, before: f32) -> Result<Option<f32>, String> {
    if !nonempty(&r.id, 128) || !nonempty(&r.reason, 2048) || !valid_unit(before) {
        return Err("Invalid anchor review".into());
    }
    match (r.assessment, r.target) {
        (AnchorAssessment::Inconclusive, None) => Ok(None),
        (AnchorAssessment::Reaffirm, Some(t)) if valid_unit(t) && t >= before => Ok(Some(t)),
        (AnchorAssessment::Relativize, Some(t)) if valid_unit(t) && t <= before => Ok(Some(t)),
        _ => Err("Invalid or contradictory anchor target".into()),
    }
}

fn next_streak(last: Option<(AnchorAssessment, usize)>, current: AnchorAssessment)
    -> (Option<(AnchorAssessment, usize)>, usize)
{
    if current == AnchorAssessment::Inconclusive {
        // An inconclusive result neither confirms nor reverses the prior run,
        // and cannot itself cause a transition.
        return (last, 0);
    }
    let count = match last { Some((a, n)) if a == current => n + 1, _ => 1 };
    (Some((current, count)), count)
}
fn active_after(policy: &AnchorPolicy, active: bool, a: AnchorAssessment, count: usize, score: f32) -> bool {
    if count < policy.minimum_reviews { return active; }
    match a {
        AnchorAssessment::Relativize if score <= policy.release_threshold => false,
        AnchorAssessment::Reaffirm if score >= policy.restore_threshold => true,
        _ => active,
    }
}

impl Memory {
    pub(crate) fn has_significance_anchors(&self) -> bool { !self.significance_anchors.is_empty() }

    pub fn significance_anchors(&self) -> Vec<&SignificanceAnchor> {
        self.significance_anchors.values().collect()
    }

    pub fn significance_anchor(&self, subject: &AnchorSubject) -> Option<&SignificanceAnchor> {
        self.significance_anchors.get(&key(subject).ok()?)
    }

    pub(crate) fn is_significance_protected(&self,id:&str)->bool {
        self.significance_anchors.values().any(|a| a.active && match &a.registration.subject {
            AnchorSubject::Token{token_id}=>token_id==id,
            AnchorSubject::Relation{from,to}=>from==id||to==id,
        })
    }

    pub(crate) fn protected_significance_tokens(&self) -> BTreeSet<&str> {
        let mut tokens = BTreeSet::new();
        for entry in self.significance_anchors.values().filter(|a| a.active) {
            match &entry.registration.subject {
                AnchorSubject::Token { token_id } => { tokens.insert(token_id.as_str()); }
                AnchorSubject::Relation { from, to } => {
                    tokens.insert(from.as_str()); tokens.insert(to.as_str());
                }
            }
        }
        tokens
    }

    /// The underlying score is stability (token) or relation weight (edge).
    /// These remain independent of the significance label.
    fn significance_base(&self, subject: &AnchorSubject) -> Result<(f32, f32), String> {
        match subject {
            AnchorSubject::Token { token_id } => {
                let d = self.dynamics(token_id).ok_or("Unknown anchored token")?;
                let i = self.token_inertia(token_id).ok_or("Unknown token inertia")?;
                Ok((d.stability, self.effective_memory_inertia(token_id, i.stability)?))
            }
            AnchorSubject::Relation { from, to } => {
                let r = self.relations.get(&rel_key(from, to)?).ok_or("Unknown anchored relation")?;
                if r.from.as_str() != from.as_str() || r.to.as_str() != to.as_str() || !self.states.contains_key(from) || !self.states.contains_key(to) {
                    return Err("Invalid directed relation".into());
                }
                Ok((r.weight, self.relation_inertia(from, to).ok_or("Unknown relation inertia")?))
            }
        }
    }

    /// Resolve provenance, not semantic relevance or truth. For contextual
    /// evidence, raw adjacency and model-only claims cannot qualify. For
    /// experience evidence, inferred/reconstructed/model-only records cannot
    /// serve as the single evidence basis. Trusted caller evaluates relevance.
    fn anchor_evidence_source(&self, evidence: &AnchorEvidence, cutoff: i64) -> Result<String, String> {
        let (reference, available) = match evidence {
            AnchorEvidence::Contextual { id } => {
                let e = self.contextual_evidence.get(id).ok_or("Unknown contextual evidence")?;
                if e.source == EvidenceSource::ModelStatement || e.is_execution_adjacency() {
                    return Err("Unqualified contextual evidence".into());
                }
                (e.reference.as_str(), e.available_at_unix_ms)
            }
            AnchorEvidence::Experience { id } => {
                let e = &self.experience_by_id(id).ok_or("Unknown experience evidence")?.input;
                if matches!(e.source_kind, SourceKind::Inference | SourceKind::Reconstruction | SourceKind::ModelReport) {
                    return Err("Unqualified experience evidence".into());
                }
                (e.source_reference.as_str(), e.recorded_at_unix_ms)
            }
        };
        if !nonempty(reference, 2048) || available < 0 || available > cutoff {
            return Err("Evidence not available at review cutoff".into());
        }
        Ok(reference.to_owned())
    }

    /// Conservative source overlap check for declared contextual dependencies.
    /// Undated links already present in the state are included; future-dated
    /// links are not. This does not claim that absence of overlap proves
    /// independence. Later-discovered dependencies never rewrite past commits.
    fn anchor_evidence_sources(&self, evidence: &AnchorEvidence, cutoff: i64) -> Result<BTreeSet<String>, String> {
        let mut sources = BTreeSet::from([self.anchor_evidence_source(evidence, cutoff)?]);
        if let AnchorEvidence::Contextual { id } = evidence {
            let mut pending = vec![id.clone()];
            let mut visited = BTreeSet::new();
            while let Some(id) = pending.pop() {
                if !visited.insert(id.clone()) { continue; }
                let e = self.contextual_evidence.get(&id).ok_or("Unknown evidence ancestor")?;
                if e.available_at_unix_ms > cutoff || !nonempty(&e.reference, 2048) {
                    return Err("Invalid or unavailable evidence ancestor".into());
                }
                sources.insert(e.reference.clone());
                for link in self.evidence_dependencies.get(&id).into_iter().flatten() {
                    if link.known_at_unix_ms.map_or(true, |v| v <= cutoff) {
                        pending.push(link.parent_id.clone());
                    }
                }
            }
        }
        Ok(sources)
    }

    pub fn register_significance_anchor(&mut self, registration: AnchorRegistration) -> Result<(), String> {
        if self.lifecycle.phase != TmePhase::Active { return Err("Anchor registration requires ACTIVE".into()); }
        validate_policy(&registration.policy)?;
        let k = key(&registration.subject)?;
        let (score, inertia) = self.significance_base(&registration.subject)?;
        if self.significance_anchors.contains_key(&k) || !valid_unit(score) || !valid_unit(inertia)
            || registration.created_at_unix_ms < 0 || !nonempty(&registration.reason, 2048)
        { return Err("Invalid or already registered significance anchor".into()); }
        let source = self.anchor_evidence_source(&registration.evidence, registration.created_at_unix_ms)?;
        self.anchor_evidence_sources(&registration.evidence, registration.created_at_unix_ms)?;
        let strength = initial_strength(&registration.policy);
        self.significance_anchors.insert(k, SignificanceAnchor {
            registration, initial_source_reference: source, active: true, strength, reviews: vec![],
        });
        Ok(())
    }

    /// Apply one qualified review as an in-memory transaction. The caller
    /// persists it through the versioned state container. Each source reference
    /// may count once per anchor (conservative, not proof of independence).
    pub fn review_significance_anchor(&mut self, review: AnchorReview) -> Result<AnchorReviewEntry, String> {
        if self.lifecycle.phase != TmePhase::Active { return Err("Anchor review commit requires ACTIVE".into()); }
        let k = key(&review.subject)?;
        let a = self.significance_anchors.get(&k).ok_or("Unknown significance anchor")?;
        let source = self.anchor_evidence_source(&review.evidence, review.reviewed_at_unix_ms)?;
        if review.reviewed_at_unix_ms < a.registration.created_at_unix_ms
            || a.reviews.last().is_some_and(|r| r.review.reviewed_at_unix_ms > review.reviewed_at_unix_ms)
            || source == a.initial_source_reference
            || a.reviews.iter().any(|r| r.review.id == review.id || r.source_reference == source)
        { return Err("Duplicate, reused or out-of-order anchor evidence".into()); }
        let sources = self.anchor_evidence_sources(&review.evidence, review.reviewed_at_unix_ms)?;
        for prior in std::iter::once(&a.registration.evidence).chain(a.reviews.iter().map(|r| &r.review.evidence)) {
            let seen = self.anchor_evidence_sources(prior, review.reviewed_at_unix_ms)?;
            if !sources.is_disjoint(&seen) { return Err("Anchor evidence has a shared documented source".into()); }
        }
        let (base, inertia) = self.significance_base(&review.subject)?;
        let before = a.strength.unwrap_or(base);
        let target = eligible_target(&review, before)?;
        let policy = a.registration.policy.clone();
        let mut previous = None;
        for r in &a.reviews { previous = next_streak(previous, r.review.assessment).0; }
        let (_, count) = next_streak(previous, review.assessment);
        let mut staged = self.clone();
        let after = match (policy.strategy, target) {
            (_, None) => before,
            (AnchorStrategy::Continuous { .. }, Some(t)) => inertia_preview(before, t, inertia)?,
            (AnchorStrategy::Binary, Some(t)) => match &review.subject {
                AnchorSubject::Token { token_id } => staged.apply_stability_target(token_id, t)?.after,
                AnchorSubject::Relation { from, to } if t > before =>
                    staged.apply_relation_event(from, to, RelationEvent::Reinforce { delta: t - before })?.weight_after,
                AnchorSubject::Relation { from, to } if t < before =>
                    staged.apply_relation_event(from, to, RelationEvent::ReviewDecay { rate: (1.0 - t / before).clamp(0.0,1.0) })?.weight_after,
                AnchorSubject::Relation { .. } => before,
            }
        };
        let active = active_after(&policy, a.active, review.assessment, count, after);
        let entry = AnchorReviewEntry { review, source_reference: source, score_before: before,
            score_after: after, applied_inertia: inertia, decisive_review_count: count, active_after: active };
        let updated = staged.significance_anchors.get_mut(&k).ok_or("Missing staged anchor")?;
        updated.active = active;
        if updated.strength.is_some() { updated.strength = Some(after); }
        updated.reviews.push(entry.clone());
        staged.validate_state_metadata()?;
        *self = staged;
        Ok(entry)
    }

    pub(crate) fn validate_significance_anchors(&self) -> Result<(), String> {
        for (k, a) in &self.significance_anchors {
            let reg = &a.registration;
            validate_policy(&reg.policy)?;
            let (base, inertia) = self.significance_base(&reg.subject)?;
            if *k != key(&reg.subject)? || !valid_unit(base) || !valid_unit(inertia)
                || reg.created_at_unix_ms < 0 || !nonempty(&reg.reason, 2048)
                || self.anchor_evidence_source(&reg.evidence, reg.created_at_unix_ms)? != a.initial_source_reference
            { return Err("Invalid persisted anchor registration".into()); }
            let mut active = true;
            let mut strength = initial_strength(&reg.policy);
            let mut last_time = reg.created_at_unix_ms;
            let mut last = None;
            let mut ids = BTreeSet::new();
            let mut sources = BTreeSet::from([a.initial_source_reference.as_str()]);
            for r in &a.reviews {
                let review = &r.review;
                if review.subject != reg.subject || review.reviewed_at_unix_ms < last_time
                    || !ids.insert(review.id.as_str()) || !sources.insert(r.source_reference.as_str())
                    || self.anchor_evidence_source(&review.evidence, review.reviewed_at_unix_ms)? != r.source_reference
                    || !valid_unit(r.score_after) || !valid_unit(r.applied_inertia)
                    || strength.is_some_and(|s| s != r.score_before)
                { return Err("Invalid persisted anchor review lineage".into()); }
                let target = eligible_target(review, r.score_before)?;
                let expected = match target {
                    None => r.score_before,
                    Some(t) => inertia_preview(r.score_before, t, r.applied_inertia)?,
                };
                // The binary relation path has additional f32 rounding.
                if (r.score_after - expected).abs() > 0.000001 {
                    return Err("Persisted anchor review does not match applied inertia".into());
                }
                let (new_last, count) = next_streak(last, review.assessment);
                last = new_last;
                active = active_after(&reg.policy, active, review.assessment, count, r.score_after);
                if r.active_after != active || r.decisive_review_count != count {
                    return Err("Invalid persisted anchor decision".into());
                }
                if strength.is_some() { strength = Some(r.score_after); }
                last_time = review.reviewed_at_unix_ms;
            }
            if a.active != active || a.strength != strength {
                return Err("Invalid current anchor state".into());
            }
        }
        Ok(())
    }
}
