//! Structured TME temporal evidence. No synthetic embeddings, observations,
//! conclusions, skill credits or continuous wall-time claims are generated.
use crate::{
    pdp_identity::{IdentityPackage, verify_state},
    pdp_lifecycle::{Outcome, SessionReceipt, Snapshot, validate_snapshot_shape, with_locked_snapshot},
    state_container, Memory,
};
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

const SCHEMA: &str = "ordifi.tme.runtime.perception.v1";
const MAX_COMPLETED: usize = 100_000;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn completed_count(s: &Snapshot) -> u64 {
    s.started_sessions - (if s.current.outcome == Outcome::ActiveCheckpoint { 1 } else { 0 })
}
fn add(a: u64, b: u64) -> Result<u64, String> {
    a.checked_add(b).ok_or_else(|| "Runtime perception counter overflow".into())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RuntimePerceptionLedger {
    pub schema: String,
    /// Exact validated local checkpoint, not a live process assertion.
    pub latest: Snapshot,
    /// Completed receipts, copied in sequence. Never silently fill missing history.
    pub completed: Vec<SessionReceipt>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct InterruptionObservation {
    pub session: u64,
    pub last_persisted_checkpoint_unix_ms: u64,
    pub confirmed_runtime_ms: u64,
    /// Raw wall observation of recovery. The exact shutdown time is unknown.
    pub recovery_observed_unix_ms: u64,
    pub exact_shutdown_unix_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct PerceptionReport {
    pub schema: &'static str,
    pub source: &'static str,
    pub ledger: Option<RuntimePerceptionLedger>,
    pub interruptions: Vec<InterruptionObservation>,
    pub new_completed_receipts: usize,
    pub state_changed: bool,
    pub process_liveness_verified: bool,
    pub ownership_verified: bool,
    pub execution_enabled: bool,
}

impl RuntimePerceptionLedger {
    fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA || self.completed.len() > MAX_COMPLETED {
            return Err("Invalid runtime perception schema or size".into());
        }
        let s = &self.latest;
        validate_snapshot_shape(s).map_err(|e| e.to_string())?;
        if self.completed.len() as u64 != completed_count(s) ||
            s.runtime_id.is_empty() || s.state_id.is_empty() || s.serial.is_empty() {
            return Err("Incomplete runtime perception history or binding".into());
        }
        let mut total = 0u64;
        let mut uncertain = 0u64;
        let mut interrupted = 0u64;
        for (i, r) in self.completed.iter().enumerate() {
            if r.session != i as u64 + 1 || r.outcome == Outcome::ActiveCheckpoint {
                return Err("Noncontiguous or open completed receipt".into());
            }
            total = add(total, r.confirmed_ms)?;
            uncertain = add(uncertain, r.uncertain_intervals)?;
            if r.outcome == Outcome::Interrupted {
                interrupted = add(interrupted, 1)?;
                if r.session >= s.started_sessions {
                    return Err("Interruption lacks a subsequent local start".into());
                }
            }
        }
        if s.current.outcome == Outcome::ActiveCheckpoint {
            total = add(total, s.current.confirmed_ms)?;
            uncertain = add(uncertain, s.current.uncertain_intervals)?;
        } else if self.completed.last() != Some(&s.current) {
            return Err("Final clean receipt does not match checkpoint".into());
        }
        if total != s.confirmed_runtime_ms || uncertain != s.uncertain_intervals ||
            interrupted != s.interrupted_sessions {
            return Err("Runtime perception totals do not reconcile".into());
        }
        let first = self.completed.first().unwrap_or(&s.current);
        if first.started_unix_ms != s.first_activation_unix_ms {
            return Err("First local activation mismatch".into());
        }
        for r in &s.recent_completed_sessions {
            let i = usize::try_from(r.session - 1).map_err(|_| "Session index overflow")?;
            if self.completed.get(i) != Some(r) {
                return Err("Recent lifecycle history conflicts with TME".into());
            }
        }
        let gap = if s.started_sessions == 1 { None } else {
            let i = usize::try_from(s.started_sessions - 2).map_err(|_| "Session index overflow")?;
            let previous = self.completed.get(i).ok_or("Missing previous completed session")?;
            s.current.started_unix_ms.checked_sub(previous.last_checkpoint_unix_ms)
        };
        if gap != s.last_inter_session_wall_interval_ms {
            return Err("Inter-session wall evidence does not reconcile".into());
        }
        Ok(())
    }

    fn interruption_observations(&self) -> Vec<InterruptionObservation> {
        self.completed.iter().enumerate().filter_map(|(i, r)| {
            if r.outcome != Outcome::Interrupted { return None; }
            let recovery = self.completed.get(i + 1).unwrap_or(&self.latest.current);
            Some(InterruptionObservation {
                session: r.session,
                last_persisted_checkpoint_unix_ms: r.last_checkpoint_unix_ms,
                confirmed_runtime_ms: r.confirmed_ms,
                recovery_observed_unix_ms: recovery.started_unix_ms,
                exact_shutdown_unix_ms: None,
            })
        }).collect()
    }
}

fn report(ledger: Option<&RuntimePerceptionLedger>, new: usize, changed: bool) -> PerceptionReport {
    PerceptionReport {
        schema: SCHEMA, source: "local_validated_runtime_checkpoint",
        ledger: ledger.cloned(),
        interruptions: ledger.map_or_else(Vec::new, RuntimePerceptionLedger::interruption_observations),
        new_completed_receipts: new, state_changed: changed,
        process_liveness_verified: false, ownership_verified: false, execution_enabled: false,
    }
}

impl Memory {
    pub(crate) fn has_runtime_perception(&self) -> bool { self.runtime_perception.is_some() }

    pub(crate) fn validate_runtime_perception(&self) -> Result<(), String> {
        if let Some(ledger) = &self.runtime_perception { ledger.validate()?; }
        Ok(())
    }

    pub(crate) fn validate_runtime_perception_binding(&self, state_id: &str, serial: &str) -> Result<(), String> {
        if let Some(ledger) = &self.runtime_perception {
            if ledger.latest.state_id != state_id || ledger.latest.serial != serial {
                return Err("Runtime perception does not belong to this TME state".into());
            }
        }
        Ok(())
    }

    /// Structured temporal evidence only; not a semantic embedding or a model claim.
    pub fn runtime_perception(&self) -> Option<&RuntimePerceptionLedger> {
        self.runtime_perception.as_ref()
    }

    fn apply_runtime_snapshot(&mut self, snapshot: &Snapshot) -> Result<(usize, bool), String> {
        validate_snapshot_shape(snapshot).map_err(|e| e.to_string())?;
        let mut history = Vec::new();
        if let Some(old) = &self.runtime_perception {
            old.validate()?;
            let p = &old.latest;
            if p.identity_sha256 != snapshot.identity_sha256 || p.serial != snapshot.serial ||
                p.runtime_id != snapshot.runtime_id || p.state_id != snapshot.state_id ||
                p.first_activation_unix_ms != snapshot.first_activation_unix_ms {
                return Err("Runtime perception identity or first start conflict".into());
            }
            if snapshot.sequence < p.sequence { return Err("Stale lifecycle checkpoint".into()); }
            if snapshot.sequence == p.sequence {
                return if snapshot == p { Ok((0, false)) }
                    else { Err("Conflicting lifecycle checkpoint at same sequence".into()) };
            }
            if snapshot.started_sessions < p.started_sessions ||
                snapshot.confirmed_runtime_ms < p.confirmed_runtime_ms ||
                snapshot.interrupted_sessions < p.interrupted_sessions ||
                snapshot.uncertain_intervals < p.uncertain_intervals ||
                snapshot.clock_regressions < p.clock_regressions {
                return Err("Runtime perception counters regressed".into());
            }
            if snapshot.started_sessions == p.started_sessions && p.current.outcome == Outcome::CleanStop {
                return Err("Cannot extend a completed session".into());
            }
            history = old.completed.clone();
        }
        let before = history.len();
        for r in &snapshot.recent_completed_sessions {
            let i = usize::try_from(r.session - 1).map_err(|_| "Session index overflow")?;
            if i < history.len() {
                if &history[i] != r { return Err("Previously imported session was changed".into()); }
            } else if i == history.len() && history.len() < MAX_COMPLETED {
                history.push(r.clone());
            } else {
                return Err("Lifecycle receipts missing or archive limit reached; explicit recovery required".into());
            }
        }
        if let Some(old) = &self.runtime_perception {
            if old.latest.current.outcome == Outcome::ActiveCheckpoint {
                let p = &old.latest.current;
                let next = if snapshot.current.session == p.session { &snapshot.current } else {
                    history.get(usize::try_from(p.session - 1).map_err(|_| "Session index overflow")?)
                        .ok_or("Missing completion of previous active checkpoint")?
                };
                if next.started_unix_ms != p.started_unix_ms ||
                    next.confirmed_ms < p.confirmed_ms ||
                    next.uncertain_intervals < p.uncertain_intervals {
                    return Err("Previously observed active checkpoint regressed".into());
                }
            }
        }
        let next = RuntimePerceptionLedger { schema: SCHEMA.into(), latest: snapshot.clone(), completed: history };
        next.validate()?;
        let added = next.completed.len() - before;
        self.runtime_perception = Some(next);
        Ok((added, true))
    }
}

/// Refuse a different package even if its serial and state filename match.
pub(crate) fn check_package(memory: &Memory, package: &IdentityPackage) -> io::Result<()> {
    if let Some(ledger) = memory.runtime_perception() {
        let s = &ledger.latest;
        if s.identity_sha256 != package.package_sha256 ||
            s.runtime_id != package.binding.continuity.runtime_id {
            return Err(invalid("Identity or runtime does not match TME temporal evidence"));
        }
    }
    Ok(())
}

pub fn perception_status(package: &IdentityPackage, state: &Path) -> io::Result<PerceptionReport> {
    verify_state(package, state)?;
    let b = &package.binding;
    let memory = state_container::load(state, &b.continuity.tme_state_id, &b.entity_serial)?;
    check_package(&memory, package)?;
    Ok(report(memory.runtime_perception(), 0, false))
}

/// Explicit operator-authorized local import. The live runtime lock is held
/// across the read and TME transaction; no arbitrary JSON import is exposed.
pub fn sync_perception(package: &IdentityPackage, state: &Path, dir: &Path) -> io::Result<PerceptionReport> {
    with_locked_snapshot(package, state, dir, |snapshot| {
        let b = &package.binding;
        let memory = state_container::load(state, &b.continuity.tme_state_id, &b.entity_serial)?;
        check_package(&memory, package)?;
        // Exact replay is read-only. Recheck under the TME lock on any mutation.
        if memory.runtime_perception().is_some_and(|p| &p.latest == snapshot) {
            return Ok(report(memory.runtime_perception(), 0, false));
        }
        let mut result = None;
        state_container::update(state, &b.continuity.tme_state_id, &b.entity_serial, |memory| {
            check_package(memory, package)?;
            let (new, changed) = memory.apply_runtime_snapshot(snapshot).map_err(invalid)?;
            result = Some(report(memory.runtime_perception(), new, changed));
            Ok(())
        })?;
        result.ok_or_else(|| invalid("Runtime perception transaction did not return a result"))
    })
}
