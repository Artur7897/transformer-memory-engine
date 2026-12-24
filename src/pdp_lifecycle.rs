//! Durable local lifecycle receipts. Not an LLM scheduler or TME mutation path.
use crate::pdp_identity::{IdentityPackage, verify_state};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const SCHEMA: &str = "ordifi.pdp.runtime.lifecycle.v1";
const MAX_SNAPSHOT: usize = 128 * 1024;
const HISTORY_LIMIT: usize = 32;
// Delayed heartbeats and clock discontinuities are not credited as experience time.
const MAX_INTERVAL_MS: u64 = 2_500;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn increment(value: u64, by: u64) -> io::Result<u64> {
    value.checked_add(by).ok_or_else(|| invalid("Lifecycle counter overflow"))
}
pub fn unix_millis() -> io::Result<u64> {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|_| invalid("Wall clock is before UNIX epoch"))?.as_millis();
    u64::try_from(ms).map_err(|_| invalid("Wall clock overflow"))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SessionReceipt {
    pub session: u64,
    pub started_unix_ms: u64,
    pub last_checkpoint_unix_ms: u64,
    pub confirmed_ms: u64,
    pub uncertain_intervals: u64,
    pub outcome: Outcome,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome { ActiveCheckpoint, CleanStop, Interrupted }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub schema: String,
    pub identity_sha256: String,
    pub serial: String,
    pub runtime_id: String,
    pub state_id: String,
    pub sequence: u64,
    pub first_activation_unix_ms: u64,
    pub started_sessions: u64,
    pub interrupted_sessions: u64,
    pub confirmed_runtime_ms: u64,
    pub uncertain_intervals: u64,
    pub clock_regressions: u64,
    // Observed wall interval since previous checkpoint; NOT proof of downtime.
    pub last_inter_session_wall_interval_ms: Option<u64>,
    pub current: SessionReceipt,
    pub recent_completed_sessions: Vec<SessionReceipt>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: Snapshot,
    sha256: String,
}

fn checksum(snapshot: &Snapshot) -> io::Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(snapshot)?)))
}
fn validate(snapshot: &Snapshot, package: &IdentityPackage) -> io::Result<()> {
    let b = &package.binding;
    if snapshot.schema != SCHEMA || snapshot.identity_sha256 != package.package_sha256 ||
        snapshot.serial != b.entity_serial || snapshot.runtime_id != b.continuity.runtime_id ||
        snapshot.state_id != b.continuity.tme_state_id {
        return Err(invalid("Lifecycle binding mismatch"));
    }
    validate_snapshot_shape(snapshot)
}

/// Structural validation for a checkpoint embedded in TME.
/// Not proof of its origin; live import still validates against the package.
pub(crate) fn validate_snapshot_shape(snapshot: &Snapshot) -> io::Result<()> {
    if snapshot.schema != SCHEMA || snapshot.identity_sha256.len() != 64 ||
        !snapshot.identity_sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(invalid("Invalid lifecycle schema or identity digest"));
    }
    if snapshot.sequence == 0 || snapshot.started_sessions == 0 ||
        snapshot.current.session != snapshot.started_sessions ||
        snapshot.current.outcome == Outcome::Interrupted ||
        snapshot.interrupted_sessions >= snapshot.started_sessions ||
        snapshot.current.confirmed_ms > snapshot.confirmed_runtime_ms ||
        snapshot.current.uncertain_intervals > snapshot.uncertain_intervals ||
        snapshot.recent_completed_sessions.len() > HISTORY_LIMIT {
        return Err(invalid("Invalid lifecycle counters"));
    }
    let completed = snapshot.started_sessions -
        (if snapshot.current.outcome == Outcome::ActiveCheckpoint { 1 } else { 0 });
    let expected_len = completed.min(HISTORY_LIMIT as u64) as usize;
    if snapshot.recent_completed_sessions.len() != expected_len {
        return Err(invalid("Invalid lifecycle history length"));
    }
    let mut previous = completed - expected_len as u64;
    let mut confirmed = 0u64;
    let mut interrupted = 0u64;
    for receipt in &snapshot.recent_completed_sessions {
        previous = increment(previous, 1)?;
        if receipt.outcome == Outcome::ActiveCheckpoint || receipt.session != previous {
            return Err(invalid("Invalid lifecycle session history"));
        }
        confirmed = increment(confirmed, receipt.confirmed_ms)?;
        if receipt.outcome == Outcome::Interrupted { interrupted += 1; }
    }
    if snapshot.current.outcome == Outcome::CleanStop {
        if snapshot.recent_completed_sessions.last() != Some(&snapshot.current) {
            return Err(invalid("Clean stop missing final receipt"));
        }
    } else {
        confirmed = increment(confirmed, snapshot.current.confirmed_ms)?;
    }
    if confirmed > snapshot.confirmed_runtime_ms || interrupted > snapshot.interrupted_sessions {
        return Err(invalid("Invalid lifecycle aggregate history"));
    }
    Ok(())
}

fn ensure_dir(dir: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(invalid("Runtime directory must be an existing real directory"));
    }
    Ok(())
}
fn ensure_regular(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => {
            #[cfg(unix)] {
                use std::os::unix::fs::MetadataExt;
                if meta.nlink() != 1 { return Err(invalid("Linked lifecycle file")); }
            }
            Ok(true)
        }
        Ok(_) => Err(invalid("Lifecycle file must be a regular, nonlinked file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn slot(dir: &Path, id: &str, n: u64) -> PathBuf {
    dir.join(format!("{id}.lifecycle.{}.json", n % 2))
}
fn read_slot(path: &Path, package: &IdentityPackage, n: u64) -> io::Result<Option<Snapshot>> {
    if !ensure_regular(path)? { return Ok(None); }
    let mut bytes = Vec::new();
    File::open(path)?.take((MAX_SNAPSHOT + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_SNAPSHOT { return Err(invalid("Lifecycle snapshot too large")); }
    let env: Envelope = serde_json::from_slice(&bytes)?;
    if checksum(&env.payload)? != env.sha256 || env.payload.sequence % 2 != n {
        return Err(invalid("Lifecycle checksum or slot mismatch"));
    }
    validate(&env.payload, package)?;
    Ok(Some(env.payload))
}
fn load_slots(dir: &Path, package: &IdentityPackage) -> io::Result<Option<Snapshot>> {
    let id = &package.binding.continuity.runtime_id;
    let a = read_slot(&slot(dir, id, 0), package, 0)?;
    let b = read_slot(&slot(dir, id, 1), package, 1)?;
    match (a, b) {
        (None, None) => Ok(None),
        (None, Some(s)) if s.sequence == 1 => Ok(Some(s)),
        (Some(a), Some(b)) => {
            let (older, newer) = if a.sequence < b.sequence { (a,b) } else { (b,a) };
            if increment(older.sequence, 1)? != newer.sequence ||
                older.first_activation_unix_ms != newer.first_activation_unix_ms ||
                older.confirmed_runtime_ms > newer.confirmed_runtime_ms ||
                older.started_sessions > newer.started_sessions ||
                older.interrupted_sessions > newer.interrupted_sessions ||
                older.uncertain_intervals > newer.uncertain_intervals ||
                older.clock_regressions > newer.clock_regressions {
                return Err(invalid("Inconsistent lifecycle snapshot sequence"));
            }
            Ok(Some(newer))
        }
        _ => Err(invalid("Missing lifecycle snapshot; manual recovery required")),
    }
}
fn save(dir: &Path, snapshot: &Snapshot) -> io::Result<()> {
    let destination = slot(dir, &snapshot.runtime_id, snapshot.sequence);
    ensure_regular(&destination)?;
    let envelope = Envelope { payload: snapshot.clone(), sha256: checksum(snapshot)? };
    let bytes = serde_json::to_vec(&envelope)?;
    if bytes.len() > MAX_SNAPSHOT { return Err(invalid("Lifecycle snapshot too large")); }
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(destination).map_err(|e| e.error)?;
    #[cfg(unix)] File::open(dir)?.sync_all()?;
    Ok(())
}
fn close_history(snapshot: &mut Snapshot, receipt: SessionReceipt) {
    snapshot.recent_completed_sessions.push(receipt);
    if snapshot.recent_completed_sessions.len() > HISTORY_LIMIT {
        snapshot.recent_completed_sessions.remove(0);
    }
}
fn receipt(session: u64, wall_ms: u64) -> SessionReceipt {
    SessionReceipt {
        session, started_unix_ms: wall_ms, last_checkpoint_unix_ms: wall_ms,
        confirmed_ms: 0, uncertain_intervals: 0, outcome: Outcome::ActiveCheckpoint,
    }
}

/// Read-only checkpoint inspection. An active checkpoint is NOT proof a process is running.
/// During a concurrent write a mixed slot read can fail; retry after the session stops.
pub fn status(package: &IdentityPackage, state: &Path, dir: &Path) -> io::Result<Option<Snapshot>> {
    verify_state(package, state)?;
    ensure_dir(dir)?;
    load_slots(dir, package)
}

/// Hold the existing lifecycle lock across loading and a trusted consumer.
pub(crate) fn with_locked_snapshot<T>(
    package: &IdentityPackage, state: &Path, dir: &Path,
    consume: impl FnOnce(&Snapshot) -> io::Result<T>,
) -> io::Result<T> {
    verify_state(package, state)?;
    ensure_dir(dir)?;
    let path = dir.join(format!("{}.lifecycle.lock", package.binding.continuity.runtime_id));
    if !ensure_regular(&path)? {
        return Err(invalid("No existing lifecycle lock; activation is not implicit"));
    }
    let lock = OpenOptions::new().read(true).write(true).open(path)?;
    lock.try_lock_exclusive()?;
    let snapshot = load_slots(dir, package)?.ok_or_else(|| invalid("No lifecycle checkpoint"))?;
    consume(&snapshot)
}

/// Local runtime-directory lock held for the lifetime of this process/session.
/// It does not claim global exclusivity across hosts or independently selected directories.
pub struct RuntimeSession {
    dir: PathBuf,
    snapshot: Snapshot,
    _lock: File,
}
impl RuntimeSession {
    pub fn start(package: &IdentityPackage, state: &Path, dir: &Path, wall_ms: u64) -> io::Result<Self> {
        verify_state(package, state)?;
        ensure_dir(dir)?;
        let b = &package.binding;
        let lock_path = dir.join(format!("{}.lifecycle.lock", b.continuity.runtime_id));
        ensure_regular(&lock_path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        #[cfg(unix)] {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock = options.open(&lock_path)?;
        lock.try_lock_exclusive()?;
        let snapshot = match load_slots(dir, package)? {
            None => Snapshot {
                schema: SCHEMA.into(), identity_sha256: package.package_sha256.clone(),
                serial: b.entity_serial.clone(), runtime_id: b.continuity.runtime_id.clone(),
                state_id: b.continuity.tme_state_id.clone(), sequence: 1,
                first_activation_unix_ms: wall_ms, started_sessions: 1,
                interrupted_sessions: 0, confirmed_runtime_ms: 0,
                uncertain_intervals: 0, clock_regressions: 0,
                last_inter_session_wall_interval_ms: None,
                current: receipt(1, wall_ms), recent_completed_sessions: vec![],
            },
            Some(mut saved) => {
                if saved.current.outcome == Outcome::ActiveCheckpoint {
                    let mut interrupted = saved.current.clone();
                    interrupted.outcome = Outcome::Interrupted;
                    saved.interrupted_sessions = increment(saved.interrupted_sessions, 1)?;
                    close_history(&mut saved, interrupted);
                }
                saved.last_inter_session_wall_interval_ms =
                    wall_ms.checked_sub(saved.current.last_checkpoint_unix_ms);
                if saved.last_inter_session_wall_interval_ms.is_none() {
                    saved.clock_regressions = increment(saved.clock_regressions, 1)?;
                }
                saved.started_sessions = increment(saved.started_sessions, 1)?;
                saved.current = receipt(saved.started_sessions, wall_ms);
                saved.sequence = increment(saved.sequence, 1)?;
                saved
            }
        };
        validate(&snapshot, package)?;
        save(dir, &snapshot)?;
        Ok(Self { dir: dir.into(), snapshot, _lock: lock })
    }
    pub fn snapshot(&self) -> &Snapshot { &self.snapshot }
    /// The caller measures monotonic elapsed time (Instant), never offline wall time.
    /// No time is credited for delayed ticks or divergent wall observations.
    pub fn checkpoint(&mut self, monotonic_ms: u64, wall_ms: u64) -> io::Result<()> {
        if self.snapshot.current.outcome != Outcome::ActiveCheckpoint {
            return Err(invalid("Session is not active"));
        }
        let mut next = self.snapshot.clone();
        let delta = wall_ms.checked_sub(next.current.last_checkpoint_unix_ms);
        if delta.is_none() { next.clock_regressions = increment(next.clock_regressions, 1)?; }
        let confirmed = monotonic_ms > 0 && monotonic_ms <= MAX_INTERVAL_MS &&
            delta.map_or(false, |wall| wall <= MAX_INTERVAL_MS &&
                wall.abs_diff(monotonic_ms) <= 500);
        if confirmed {
            next.confirmed_runtime_ms = increment(next.confirmed_runtime_ms, monotonic_ms)?;
            next.current.confirmed_ms = increment(next.current.confirmed_ms, monotonic_ms)?;
        } else {
            next.uncertain_intervals = increment(next.uncertain_intervals, 1)?;
            next.current.uncertain_intervals = increment(next.current.uncertain_intervals, 1)?;
        }
        next.current.last_checkpoint_unix_ms = wall_ms;
        next.sequence = increment(next.sequence, 1)?;
        save(&self.dir, &next)?;
        self.snapshot = next;
        Ok(())
    }
    /// Only a completed, durable stop is declared clean.
    /// Drop is deliberately NOT a clean stop: abrupt termination remains observable.
    pub fn finish(mut self) -> io::Result<Snapshot> {
        self.snapshot.current.outcome = Outcome::CleanStop;
        let closed = self.snapshot.current.clone();
        close_history(&mut self.snapshot, closed);
        self.snapshot.sequence = increment(self.snapshot.sequence, 1)?;
        save(&self.dir, &self.snapshot)?;
        Ok(self.snapshot.clone())
    }
}
