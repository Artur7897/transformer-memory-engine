//! Persistent, LLM-independent epistemic perspective and temporal context.
//! The authorized runtime supplies observations, timestamps and model/source
//! identities. This module validates consistency, not authenticity or truth.
//! No external I/O, sensory decoding, automatic learning rates or weight changes.
use crate::{lifecycle::TmePhase, text_ingestion::{TextDocument, TextMemoryEntry}, token_architecture::TokenKind, Memory};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicPerspective { Experienced, Observed, Read, Communicated, Inferred, Reconstructed }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Participation { Actor, CoActor, Witness, Recipient, None }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind { RuntimeAction, DirectPerception, Document, HumanReport, ModelReport, Inference, Reconstruction }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerceptionChannel { Text, Vision, Audio, Interaction, Sensor, Temporal }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerceptionCue {
    pub channel: PerceptionChannel,
    pub feature: String,
    /// Input-observed attention, not truth or persistent memory strength.
    pub attention: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreativeAction { Created, Copied, Edited, CoCreated }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreativeProcess {
    pub action: CreativeAction,
    pub artifact_reference: String,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub rejected_alternatives: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperienceInput {
    pub id: String,
    pub episode_id: String,
    pub token_id: String,
    pub session_id: String,
    pub perspective: EpistemicPerspective,
    pub participation: Participation,
    pub source_kind: SourceKind,
    pub source_reference: String,
    /// Optional attributable informant (never implicitly the self).
    pub informant: Option<String>,
    /// Time of the subject event; unknown is represented as null.
    pub event_at_unix_ms: Option<i64>,
    /// Time the runtime observed or received it, not necessarily event time.
    pub observed_at_unix_ms: i64,
    pub available_at_unix_ms: i64,
    pub recorded_at_unix_ms: i64,
    pub confidence: Option<f32>,
    #[serde(default)]
    pub cues: Vec<PerceptionCue>,
    /// Previously recorded experiences used for subsequent interpretation.
    #[serde(default)]
    pub related_experience_ids: Vec<String>,
    pub creative_process: Option<CreativeProcess>,
}

impl ExperienceInput {
    pub fn is_autobiographical(&self) -> bool {
        matches!(self.perspective, EpistemicPerspective::Experienced | EpistemicPerspective::Observed)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExperienceEntry {
    /// Append order disambiguates events recorded in the same millisecond.
    pub sequence: u64,
    pub input: ExperienceInput,
    /// Digest binds the record to the exact original text/source metadata.
    pub content_sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionEnd { Clean, Interrupted }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSession {
    pub id: String,
    pub runtime_id: String,
    pub model_id: Option<String>,
    pub started_at_unix_ms: i64,
    /// Last time through which the host attests continuous runtime operation.
    pub confirmed_through_unix_ms: i64,
    /// Interrupted means the exact shutdown time is unknown.
    pub end: Option<SessionEnd>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreferenceReview {
    pub id: String,
    pub evidence_experience_id: String,
    pub session_id: String,
    pub channel: PerceptionChannel,
    pub feature: String,
    /// Explicit reviewed target; no automatic calibration in this version.
    pub weight: f32,
    pub reviewed_at_unix_ms: i64,
    pub rationale: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExperienceContext {
    #[serde(default)]
    sessions: Vec<RuntimeSession>,
    #[serde(default)]
    records: BTreeMap<String, ExperienceEntry>,
    #[serde(default)]
    preferences: Vec<PreferenceReview>,
}

impl ExperienceContext {
    pub(crate) fn is_empty(&self) -> bool {
        self.sessions.is_empty() && self.records.is_empty() && self.preferences.is_empty()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperienceQuery {
    pub token_id: Option<String>,
    pub episode_id: Option<String>,
    pub perspective: Option<EpistemicPerspective>,
    pub channel: Option<PerceptionChannel>,
    pub feature: Option<String>,
    pub cutoff_unix_ms: i64,
    pub limit: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExperienceQueryResult<'a> {
    pub results: Vec<ExperienceView<'a>>,
    pub total: usize,
    pub truncated: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExperienceView<'a> {
    pub experience: &'a ExperienceEntry,
    pub text: &'a str,
    pub runtime_id: &'a str,
    pub model_id: Option<&'a str>,
    pub session_started_at_unix_ms: i64,
    /// Cumulative host-confirmed operating time at observation.
    pub runtime_elapsed_at_observation_ms: i64,
}

fn nonempty(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max
}
fn valid_unit(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}
fn digest(entry: &TextMemoryEntry) -> Result<String, String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(entry).map_err(|e| e.to_string())?)))
}
fn valid_session(s: &RuntimeSession) -> bool {
    nonempty(&s.id, 128) && nonempty(&s.runtime_id, 256)
        && s.model_id.as_deref().map_or(true, |v| nonempty(v, 256))
        && s.started_at_unix_ms >= 0
        && s.confirmed_through_unix_ms >= s.started_at_unix_ms
}

fn valid_input(input: &ExperienceInput, session: &RuntimeSession) -> Result<(), String> {
    use EpistemicPerspective::*;
    use Participation::{Actor, CoActor, Witness, Recipient};
    use SourceKind as S;
    if ![&input.id, &input.episode_id, &input.session_id, &input.token_id]
        .iter().all(|v| nonempty(v, 256))
        || !nonempty(&input.source_reference, 2048)
        || input.informant.as_deref().is_some_and(|v| !nonempty(v, 256))
        || input.confidence.is_some_and(|v| !valid_unit(v))
        || input.session_id != session.id
        || input.observed_at_unix_ms < session.started_at_unix_ms
        || input.available_at_unix_ms < input.observed_at_unix_ms
        || input.recorded_at_unix_ms < input.available_at_unix_ms
        || input.recorded_at_unix_ms > session.confirmed_through_unix_ms
        || input.event_at_unix_ms.is_some_and(|v| v < 0 || v > input.observed_at_unix_ms)
    { return Err("Invalid experience identity, provenance or chronology".into()); }
    let consistent = match input.perspective {
        Experienced => matches!(input.participation, Actor | CoActor)
            && input.source_kind == S::RuntimeAction,
        Observed => input.participation == Witness && input.source_kind == S::DirectPerception,
        Read => input.participation == Recipient && input.source_kind == S::Document,
        Communicated => input.participation == Recipient
            && matches!(input.source_kind, S::HumanReport | S::ModelReport)
            && input.informant.is_some(),
        Inferred => input.participation == Participation::None && input.source_kind == S::Inference,
        Reconstructed => input.participation == Participation::None && input.source_kind == S::Reconstruction,
    };
    if !consistent { return Err("Perspective, participation and source kind disagree".into()); }
    if input.is_autobiographical()
        && !input.event_at_unix_ms.is_some_and(|v| v >= session.started_at_unix_ms)
    { return Err("Direct experience requires an event inside its runtime session".into()); }
    let mut cues = BTreeSet::new();
    if input.cues.len() > 64 || input.cues.iter().any(|c| {
        !nonempty(&c.feature, 128) || !valid_unit(c.attention) || !cues.insert((c.channel, c.feature.as_str()))
    }) { return Err("Invalid or duplicate perception cue".into()); }
    let mut related = BTreeSet::new();
    if input.related_experience_ids.len() > 64 || input.related_experience_ids.iter().any(|id|
        id == &input.id || !nonempty(id, 256) || !related.insert(id)
    ) { return Err("Invalid related experience IDs".into()); }
    if let Some(c) = &input.creative_process {
        if input.perspective != Experienced
            || (c.action == CreativeAction::CoCreated && input.participation != CoActor)
            || !nonempty(&c.artifact_reference, 2048)
            || c.choices.len() > 64 || c.rejected_alternatives.len() > 64
            || c.choices.iter().chain(&c.rejected_alternatives).any(|v| !nonempty(v, 2048))
        { return Err("Invalid creative process provenance".into()); }
    }
    Ok(())
}

impl Memory {
    pub(crate) fn has_experience_context(&self) -> bool {
        !self.experience_context.is_empty()
    }

    pub fn runtime_sessions(&self) -> &[RuntimeSession] { &self.experience_context.sessions }

    pub fn begin_runtime_session(&mut self, id: &str, runtime_id: &str, model_id: Option<&str>, at: i64) -> Result<(), String> {
        let session = RuntimeSession {
            id: id.into(), runtime_id: runtime_id.into(), model_id: model_id.map(str::to_owned),
            started_at_unix_ms: at, confirmed_through_unix_ms: at, end: None,
        };
        let sessions = &mut self.experience_context.sessions;
        if !valid_session(&session) || sessions.iter().any(|s| s.id == id)
            || sessions.last().is_some_and(|s| s.end.is_none() || at < s.confirmed_through_unix_ms)
        { return Err("Invalid, overlapping or duplicate runtime session".into()); }
        sessions.push(session);
        Ok(())
    }

    pub fn confirm_runtime_session(&mut self, id: &str, at: i64) -> Result<(), String> {
        let session = self.experience_context.sessions.last_mut().ok_or("No runtime session")?;
        if session.id != id || session.end.is_some() || at < session.confirmed_through_unix_ms {
            return Err("Invalid continuous runtime confirmation".into());
        }
        session.confirmed_through_unix_ms = at;
        Ok(())
    }

    pub fn end_runtime_session(&mut self, id: &str, end: SessionEnd) -> Result<(), String> {
        let session = self.experience_context.sessions.last_mut().ok_or("No runtime session")?;
        if session.id != id || session.end.is_some() { return Err("No matching open runtime session".into()); }
        // Never extend a crashed session to the recovery timestamp.
        session.end = Some(end);
        Ok(())
    }

    /// Retrospective confirmed runtime duration. Unconfirmed/offline gaps are
    /// excluded; it is not a measurement of subjective experienced time.
    pub fn confirmed_runtime_ms(&self, cutoff: i64) -> i64 {
        self.runtime_sessions().iter().map(|s| {
            cutoff.min(s.confirmed_through_unix_ms).saturating_sub(s.started_at_unix_ms).max(0)
        }).sum()
    }

    /// A distinct new memory document for each recorded experience, even if
    /// text matches prior information. Related experience IDs preserve lineage.
    /// No implicit rewriting of a legacy token into autobiographical memory.
    pub fn ingest_experience(&mut self, input: ExperienceInput, document: &TextDocument) -> Result<(), String> {
        if self.lifecycle.phase != TmePhase::Active { return Err("Experience ingest requires ACTIVE".into()); }
        let session = self.runtime_sessions().last().ok_or("No runtime session")?;
        if session.end.is_some() { return Err("Runtime session is closed".into()); }
        valid_input(&input, session)?;
        if self.experience_context.records.contains_key(&input.id)
            || document.source != input.source_reference
            || self.states.contains_key(&document.anchor_id)
            || self.states.contains_key(&input.token_id)
            || document.segments.len() != 1
            || document.segments[0].id != input.token_id
            || self.experience_context.records.values().any(|e| e.input.recorded_at_unix_ms > input.recorded_at_unix_ms)
            || self.experience_context.preferences.last().is_some_and(|p| p.reviewed_at_unix_ms > input.recorded_at_unix_ms)
        { return Err("Experience requires a new token/document and chronological record".into()); }
        for id in &input.related_experience_ids {
            let related = self.experience_context.records.get(id).ok_or("Unknown related experience")?;
            if related.input.recorded_at_unix_ms > input.recorded_at_unix_ms {
                return Err("Related experience must precede the new record".into());
            }
        }
        let mut staged = self.clone();
        staged.ingest_text(document)?;
        let entry = staged.text_memories.get(&input.token_id).ok_or("Missing experience text")?;
        let content_sha256 = digest(entry)?;
        let sequence = u64::try_from(staged.experience_context.records.len()).map_err(|_| "Experience sequence overflow")?
            .checked_add(1).ok_or("Experience sequence overflow")?;
        staged.experience_context.records.insert(input.id.clone(), ExperienceEntry { sequence, input, content_sha256 });
        staged.validate_state_metadata()?;
        *self = staged;
        Ok(())
    }

    /// Explicit new trigger path using the existing relation model. Its initial
    /// weight is supplied by the caller; repeated calls cannot reinforce it.
    pub fn connect_experience(&mut self, from_token_id: &str, experience_id: &str, initial_weight: f32) -> Result<(), String> {
        if self.lifecycle.phase != TmePhase::Active || !valid_unit(initial_weight) || initial_weight == 0.0 {
            return Err("Invalid experience connection or phase".into());
        }
        let target = self.experience_context.records.get(experience_id)
            .ok_or("Unknown experience")?.input.token_id.clone();
        let key = serde_json::to_string(&(from_token_id, target.as_str())).map_err(|e| e.to_string())?;
        if from_token_id == target.as_str() || self.relations.contains_key(&key) {
            return Err("Experience connection already exists or is self-referential".into());
        }
        self.reinforce(from_token_id, &target, initial_weight)
    }

    /// Read-only metadata returned with an existing retrieval result.
    pub(crate) fn experience_ids(&self) -> impl Iterator<Item=&str> {
        self.experience_context.records.keys().map(String::as_str)
    }

    pub(crate) fn experience_by_id(&self, id: &str) -> Option<&ExperienceEntry> {
        self.experience_context.records.get(id)
    }

    pub(crate) fn experience_token_ids(&self) -> BTreeSet<&str> {
        self.experience_context.records.values().map(|e| e.input.token_id.as_str()).collect()
    }

    pub fn experiences_for_token(&self, token_id: &str) -> Vec<&ExperienceEntry> {
        if !self.states.contains_key(token_id) { return Vec::new(); }
        self.experience_context.records.values().filter(|e|
            e.input.token_id == token_id || self.text_memories.get(&e.input.token_id)
                .is_some_and(|text| text.anchor_id == token_id)).collect()
    }

    pub fn experience_query(&self, query: &ExperienceQuery) -> Result<ExperienceQueryResult<'_>, String> {
        if query.limit == 0 || query.limit > 1000 || query.cutoff_unix_ms < 0 {
            return Err("Invalid experience query limit or cutoff".into());
        }
        let mut results = Vec::new();
        for entry in self.experience_context.records.values() {
            let e = &entry.input;
            if e.recorded_at_unix_ms > query.cutoff_unix_ms
                || query.token_id.as_deref().is_some_and(|v| v != e.token_id.as_str()
                    && !self.text_memories.get(&e.token_id).is_some_and(|t| t.anchor_id == v))
                || query.episode_id.as_deref().is_some_and(|v| v != e.episode_id.as_str())
                || query.perspective.is_some_and(|v| v != e.perspective)
                || ((query.channel.is_some() || query.feature.is_some()) && !e.cues.iter().any(|c|
                    query.channel.map_or(true, |v| v == c.channel)
                    && query.feature.as_deref().map_or(true, |v| v == c.feature.as_str())))
            { continue; }
            let session = self.runtime_sessions().iter().find(|s| s.id == e.session_id).ok_or("Missing runtime session")?;
            let text = &self.text_memories.get(&e.token_id).ok_or("Missing experience text")?.text;
            results.push(ExperienceView { experience: entry, text, runtime_id: &session.runtime_id,
                model_id: session.model_id.as_deref(), session_started_at_unix_ms: session.started_at_unix_ms,
                runtime_elapsed_at_observation_ms: self.confirmed_runtime_ms(e.observed_at_unix_ms) });
        }
        results.sort_by(|a, b| {
            a.experience.input.recorded_at_unix_ms.cmp(&b.experience.input.recorded_at_unix_ms)
                .then_with(|| a.experience.sequence.cmp(&b.experience.sequence))
        });
        let total = results.len();
        results.truncate(query.limit);
        Ok(ExperienceQueryResult { results, total, truncated: total > query.limit })
    }

    /// Evidence-bound explicit profile update. The runtime can use the profile
    /// to guide future perception; no formula or learning rate is selected here.
    pub fn review_perception_preference(&mut self, review: PreferenceReview) -> Result<(), String> {
        if self.lifecycle.phase != TmePhase::Active { return Err("Profile review requires ACTIVE".into()); }
        let session = self.runtime_sessions().last().ok_or("No runtime session")?;
        if session.end.is_some() || session.id != review.session_id { return Err("Profile review requires open session".into()); }
        self.validate_preference(&review)?;
        if self.experience_context.records.values().any(|e| e.input.recorded_at_unix_ms > review.reviewed_at_unix_ms) {
            return Err("Review must not precede the latest recorded experience".into());
        }
        let rows = &mut self.experience_context.preferences;
        if rows.iter().any(|p| p.id == review.id || (p.evidence_experience_id == review.evidence_experience_id
            && p.channel == review.channel && p.feature == review.feature))
            || rows.last().is_some_and(|p| p.reviewed_at_unix_ms > review.reviewed_at_unix_ms)
        { return Err("Duplicate evidence review or out-of-order profile update".into()); }
        rows.push(review);
        Ok(())
    }

    fn validate_preference(&self, review: &PreferenceReview) -> Result<(), String> {
        let e = &self.experience_context.records.get(&review.evidence_experience_id)
            .ok_or("Unknown preference evidence")?.input;
        let s = self.runtime_sessions().iter().find(|s| s.id == review.session_id).ok_or("Unknown review session")?;
        if !nonempty(&review.id, 128) || !nonempty(&review.feature, 128)
            || !nonempty(&review.rationale, 2048) || !valid_unit(review.weight)
            || review.reviewed_at_unix_ms < e.recorded_at_unix_ms
            || review.reviewed_at_unix_ms < s.started_at_unix_ms
            || review.reviewed_at_unix_ms > s.confirmed_through_unix_ms
            || !e.cues.iter().any(|c| c.channel == review.channel && c.feature == review.feature)
        { return Err("Invalid perception preference review".into()); }
        Ok(())
    }

    pub fn perception_profile_as_of(&self, cutoff: i64) -> Vec<&PreferenceReview> {
        let mut profile = BTreeMap::new();
        for p in &self.experience_context.preferences {
            if p.reviewed_at_unix_ms <= cutoff { profile.insert((p.channel, p.feature.as_str()), p); }
        }
        profile.into_values().collect()
    }

    pub(crate) fn validate_experience_context(&self) -> Result<(), String> {
        let mut session_ids = BTreeSet::new();
        for (i, s) in self.runtime_sessions().iter().enumerate() {
            if !valid_session(s) || !session_ids.insert(&s.id)
                || (i + 1 < self.runtime_sessions().len() && (s.end.is_none()
                    || self.runtime_sessions()[i+1].started_at_unix_ms < s.confirmed_through_unix_ms))
            { return Err("Invalid persisted runtime timeline".into()); }
        }
        let mut token_ids = BTreeSet::new();
        let mut sequences = BTreeMap::new();
        for (id, entry) in &self.experience_context.records {
            let e = &entry.input;
            let session = self.runtime_sessions().iter().find(|s| s.id == e.session_id).ok_or("Unknown experience session")?;
            valid_input(e, session)?;
            let text = self.text_memories.get(&e.token_id).ok_or("Missing original experience text")?;
            if entry.sequence == 0 || sequences.insert(entry.sequence, e.recorded_at_unix_ms).is_some()
                || id != &e.id || !token_ids.insert(&e.token_id) || self.token_kind(&e.token_id) != Some(TokenKind::Memory)
                || text.position != 1 || self.token_kind(&text.anchor_id) != Some(TokenKind::Memory)
                || !self.text_memories.get(&text.anchor_id).is_some_and(|a|
                    a.anchor_id == text.anchor_id && a.position == 0 && a.source == text.source)
                || text.source != e.source_reference || digest(text)? != entry.content_sha256
            { return Err("Invalid or modified persisted experience".into()); }
            for parent in &e.related_experience_ids {
                if !self.experience_context.records.get(parent).is_some_and(|p| p.sequence < entry.sequence && p.input.recorded_at_unix_ms <= e.recorded_at_unix_ms) {
                    return Err("Invalid experience lineage".into());
                }
            }
        }
        let mut last_recorded = 0;
        for (i, (sequence, recorded)) in sequences.into_iter().enumerate() {
            if sequence != i as u64 + 1 || recorded < last_recorded { return Err("Invalid experience record order".into()); }
            last_recorded = recorded;
        }
        let mut ids = BTreeSet::new();
        let mut evidence = BTreeSet::new();
        let mut last_time = 0;
        for p in &self.experience_context.preferences {
            self.validate_preference(p)?;
            if p.reviewed_at_unix_ms < last_time || !ids.insert(&p.id)
                || !evidence.insert((&p.evidence_experience_id, p.channel, &p.feature))
            { return Err("Duplicate or unordered persisted profile review".into()); }
            last_time = p.reviewed_at_unix_ms;
        }
        Ok(())
    }
}
