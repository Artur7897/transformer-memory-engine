use serde_json::json;
use std::{fs, path::PathBuf, process::{Command, Stdio}, thread, time::{Duration, Instant}};
use transformer_memory_engine::{
    pdp_identity::{parse_package, IdentityPackage},
    pdp_lifecycle::{status, Outcome, RuntimeSession},
    state_container, Memory,
};

const STATE: &str = "a1aae0c4-5da4-4c40-8ed1-ebc419916988";
const RUNTIME: &str = "7a2e4023-85c8-42c3-aadf-b66160cba4e6";
struct Fixture {
    _temp: tempfile::TempDir,
    dir: PathBuf,
    image: PathBuf,
    state: PathBuf,
    package: IdentityPackage,
    identity_bytes: Vec<u8>,
    state_bytes: Vec<u8>,
}
fn image_bytes(name: &str) -> Vec<u8> {
    let v = json!({
        "schema":"ordifi.entity.identity.v1",
        "entity_id":"A_26_99_01", "entity_serial":"A269901",
        "name":name, "collection":"Lifecycle test",
        "continuity":{"runtime_id":RUNTIME,"tme_state_id":STATE,"memory_binding":"entity"}
    });
    let text = serde_json::to_vec(&v).unwrap();
    let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
    for (tag, data) in [(b"VP8 ", &[1u8,2u8][..]), (b"ORDI", text.as_slice())] {
        b.extend_from_slice(tag);
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(data);
        if data.len() % 2 != 0 { b.push(0); }
    }
    let len = (b.len()-8) as u32;
    b[4..8].copy_from_slice(&len.to_le_bytes());
    b
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("runtime");
        fs::create_dir(&dir).unwrap();
        let state = temp.path().join(format!("{STATE}.tme"));
        state_container::create(&state, STATE, "A269901", &Memory::new()).unwrap();
        let state_bytes = fs::read(&state).unwrap();
        let image = temp.path().join("fixture.webp");
        let identity_bytes = image_bytes("Lucy fixture");
        fs::write(&image, &identity_bytes).unwrap();
        let package = parse_package(&identity_bytes).unwrap();
        Self { _temp: temp, dir, image, state, package, identity_bytes, state_bytes }
    }
    fn start(&self, wall: u64) -> RuntimeSession {
        RuntimeSession::start(&self.package, &self.state, &self.dir, wall).unwrap()
    }
    fn status(&self) -> Option<transformer_memory_engine::pdp_lifecycle::Snapshot> {
        status(&self.package, &self.state, &self.dir).unwrap()
    }
    fn unchanged(&self) {
        assert_eq!(fs::read(&self.image).unwrap(), self.identity_bytes);
        assert_eq!(fs::read(&self.state).unwrap(), self.state_bytes);
    }
    fn slot(&self, n: u64) -> PathBuf { self.dir.join(format!("{RUNTIME}.lifecycle.{n}.json")) }
}

#[test]
fn status_is_read_only_and_first_activation_is_explicit() {
    let f = Fixture::new();
    assert!(f.status().is_none());
    assert_eq!(fs::read_dir(&f.dir).unwrap().count(), 0);
    let s = f.start(1000);
    assert_eq!(s.snapshot().first_activation_unix_ms, 1000);
    assert_eq!(s.snapshot().confirmed_runtime_ms, 0);
    s.finish().unwrap();
    f.unchanged();
}

#[test]
fn confirmed_time_survives_clean_restart_without_counting_elapsed_gap() {
    let f = Fixture::new();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    s.checkpoint(1000, 3000).unwrap();
    assert_eq!(s.finish().unwrap().confirmed_runtime_ms, 2000);
    let mut s = f.start(3_600_000);
    assert_eq!(s.snapshot().first_activation_unix_ms, 1000);
    assert_eq!(s.snapshot().started_sessions, 2);
    assert_eq!(s.snapshot().last_inter_session_wall_interval_ms, Some(3_597_000));
    assert_eq!(s.snapshot().interrupted_sessions, 0);
    s.checkpoint(1000, 3_601_000).unwrap();
    assert_eq!(s.finish().unwrap().confirmed_runtime_ms, 3000);
    assert_eq!(f.status().unwrap().recent_completed_sessions.len(), 2);
    f.unchanged();
}

#[test]
fn interrupted_session_preserves_last_confirmed_checkpoint() {
    let f = Fixture::new();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    drop(s);
    let old = f.status().unwrap();
    assert_eq!(old.current.outcome, Outcome::ActiveCheckpoint);
    assert_eq!(old.confirmed_runtime_ms, 1000);
    let resumed = f.start(9000);
    assert_eq!(resumed.snapshot().interrupted_sessions, 1);
    assert_eq!(resumed.snapshot().recent_completed_sessions[0].outcome, Outcome::Interrupted);
    assert_eq!(resumed.snapshot().confirmed_runtime_ms, 1000);
    assert_eq!(resumed.snapshot().last_inter_session_wall_interval_ms, Some(7000));
    resumed.finish().unwrap();
    f.unchanged();
}

#[test]
fn wall_clock_jumps_and_long_intervals_are_not_credited() {
    let f = Fixture::new();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    s.checkpoint(10_000, 12_000).unwrap();
    s.checkpoint(1000, 11_000).unwrap();
    s.checkpoint(1000, 50_000).unwrap();
    s.checkpoint(1000, 51_000).unwrap();
    let last = s.finish().unwrap();
    assert_eq!(last.confirmed_runtime_ms, 2000);
    assert_eq!(last.uncertain_intervals, 3);
    assert_eq!(last.clock_regressions, 1);
}

#[test]
fn concurrent_session_in_same_directory_is_rejected() {
    let f = Fixture::new();
    let s = f.start(1000);
    assert!(RuntimeSession::start(&f.package, &f.state, &f.dir, 2000).is_err());
    s.finish().unwrap();
    assert_eq!(f.status().unwrap().started_sessions, 1);
}

#[test]
fn changed_package_cannot_reuse_lifecycle_even_with_same_ids() {
    let f = Fixture::new();
    f.start(1000).finish().unwrap();
    let changed = parse_package(&image_bytes("changed identity")).unwrap();
    assert!(status(&changed, &f.state, &f.dir).is_err());
    assert!(RuntimeSession::start(&changed, &f.state, &f.dir, 2000).is_err());
    assert_eq!(f.status().unwrap().started_sessions, 1);
}

#[test]
fn missing_or_corrupt_snapshot_fails_closed() {
    let f = Fixture::new();
    f.start(1000).finish().unwrap(); // seq 1 and seq 2
    let original = fs::read(f.slot(0)).unwrap();
    fs::remove_file(f.slot(1)).unwrap();
    assert!(status(&f.package, &f.state, &f.dir).is_err());
    assert!(RuntimeSession::start(&f.package, &f.state, &f.dir, 2000).is_err());
    assert_eq!(fs::read(f.slot(0)).unwrap(), original);
    let f = Fixture::new();
    f.start(1000).finish().unwrap();
    fs::write(f.slot(0), b"corrupt").unwrap();
    assert!(status(&f.package, &f.state, &f.dir).is_err());
    assert!(RuntimeSession::start(&f.package, &f.state, &f.dir, 2000).is_err());
    assert_eq!(fs::read(f.slot(0)).unwrap(), b"corrupt");
}

#[test]
fn recent_history_is_bounded_and_lifetime_totals_retained() {
    let f = Fixture::new();
    for i in 0..40u64 {
        let mut s = f.start(3000 * i);
        s.checkpoint(1000, 3000 * i + 1000).unwrap();
        s.finish().unwrap();
    }
    let result = f.status().unwrap();
    assert_eq!(result.started_sessions, 40);
    assert_eq!(result.first_activation_unix_ms, 0);
    assert_eq!(result.confirmed_runtime_ms, 40000);
    assert_eq!(result.recent_completed_sessions.len(), 32);
    assert_eq!(result.recent_completed_sessions[0].session, 9);
    assert_eq!(fs::read_dir(&f.dir).unwrap().count(), 3); // lock and two slots
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_slot_without_writing_target() {
    let f = Fixture::new();
    let target = f._temp.path().join("unrelated");
    fs::write(&target, b"unchanged").unwrap();
    std::os::unix::fs::symlink(&target, f.slot(1)).unwrap();
    assert!(RuntimeSession::start(&f.package, &f.state, &f.dir, 1000).is_err());
    assert_eq!(fs::read(target).unwrap(), b"unchanged");
}

#[test]
fn actual_process_kill_is_detected_on_restart() {
    let f = Fixture::new();
    let executable = env!("CARGO_BIN_EXE_pdp-runtime");
    let mut child = Command::new(executable).arg("lifecycle-run")
        .arg(&f.image).arg(&f.state).arg(&f.dir).arg("30")
        .stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let start = Instant::now();
    while !f.slot(1).exists() && start.elapsed() < Duration::from_secs(8) {
        thread::sleep(Duration::from_millis(20));
    }
    let received = f.slot(1).exists();
    // Always reap the test process before asserting.
    let killed = child.kill();
    let _ = child.wait().unwrap();
    assert!(received, "child did not publish its first snapshot");
    killed.unwrap();
    let first = f.status().unwrap().first_activation_unix_ms;
    let resumed = f.start(first + 10_000);
    assert_eq!(resumed.snapshot().first_activation_unix_ms, first);
    assert_eq!(resumed.snapshot().interrupted_sessions, 1);
    assert_eq!(resumed.snapshot().recent_completed_sessions[0].outcome, Outcome::Interrupted);
    resumed.finish().unwrap();
    f.unchanged();
}
