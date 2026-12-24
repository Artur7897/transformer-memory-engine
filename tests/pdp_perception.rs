use serde_json::json;
use std::{fs, path::PathBuf, path::Path};
use transformer_memory_engine::{
    pdp_identity::{parse_package, IdentityPackage},
    pdp_lifecycle::{Outcome, RuntimeSession},
    pdp_perception::{perception_status, sync_perception},
    state_container, Memory, StateToken,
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
    fn sync(&self) -> transformer_memory_engine::pdp_perception::PerceptionReport {
        sync_perception(&self.package, &self.state, &self.dir).unwrap()
    }
    fn memory(&self) -> Memory {
        state_container::load(&self.state, STATE, "A269901").unwrap()
    }
    fn bytes(&self) -> Vec<u8> { fs::read(&self.state).unwrap() }
    fn slot(&self, n: u64) -> PathBuf { self.dir.join(format!("{RUNTIME}.lifecycle.{n}.json")) }
    fn copy_journal(&self, path: &Path) {
        fs::create_dir(path).unwrap();
        for entry in fs::read_dir(&self.dir).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), path.join(entry.file_name())).unwrap();
        }
    }
}
#[test]
fn no_implicit_activation_or_state_write() {
    let f = Fixture::new();
    let r = perception_status(&f.package, &f.state).unwrap();
    assert!(r.ledger.is_none());
    assert!(!r.state_changed);
    assert!(sync_perception(&f.package, &f.state, &f.dir).is_err());
    assert_eq!(f.bytes(), f.state_bytes);
    assert_eq!(fs::read_dir(&f.dir).unwrap().count(), 0);
}

#[test]
fn clean_import_persists_typed_evidence_and_replay_is_read_only() {
    let f = Fixture::new();
    state_container::update(&f.state, STATE, "A269901", |m| {
        m.insert(StateToken { id: "learned".into(), vector: vec![0.2, 0.7] })
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }).unwrap();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    s.finish().unwrap();
    let r = f.sync();
    assert!(r.state_changed);
    assert_eq!(r.new_completed_receipts, 1);
    assert!(!r.execution_enabled && !r.ownership_verified && !r.process_liveness_verified);
    assert_eq!(r.ledger.unwrap().latest.confirmed_runtime_ms, 1000);
    let bytes = f.bytes();
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 7);
    let m = f.memory();
    assert_eq!(m.runtime_perception().unwrap().completed.len(), 1);
    assert!(m.states.contains_key("learned"));
    assert_eq!(m.states.len(), 1);
    assert!(m.relations.is_empty());
    assert_eq!(m.cycles, 0);
    assert_eq!(m.confirmed_runtime_ms(i64::MAX), 0);
    let replay = f.sync();
    assert!(!replay.state_changed);
    assert_eq!(replay.new_completed_receipts, 0);
    assert_eq!(bytes, f.bytes());
    assert_eq!(fs::read(&f.image).unwrap(), f.identity_bytes);
    let status = perception_status(&f.package, &f.state).unwrap();
    assert_eq!(status.ledger, replay.ledger);
    assert_eq!(bytes, f.bytes());
}

#[test]
fn interrupted_session_is_identified_only_after_recovery() {
    let f = Fixture::new();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    drop(s);
    let first = f.sync();
    assert_eq!(first.new_completed_receipts, 0);
    assert!(first.interruptions.is_empty());
    assert_eq!(first.ledger.unwrap().latest.current.outcome, Outcome::ActiveCheckpoint);
    let mut s = f.start(5000);
    s.checkpoint(1000, 6000).unwrap();
    s.finish().unwrap();
    let r = f.sync();
    assert_eq!(r.new_completed_receipts, 2);
    let l = r.ledger.unwrap();
    assert_eq!(l.latest.confirmed_runtime_ms, 2000);
    assert_eq!(l.latest.first_activation_unix_ms, 1000);
    assert_eq!(l.latest.last_inter_session_wall_interval_ms, Some(3000));
    assert_eq!(r.interruptions.len(), 1);
    let e = &r.interruptions[0];
    assert_eq!(e.last_persisted_checkpoint_unix_ms, 2000);
    assert_eq!(e.recovery_observed_unix_ms, 5000);
    assert_eq!(e.confirmed_runtime_ms, 1000);
    assert_eq!(e.exact_shutdown_unix_ms, None);
}

#[test]
fn active_runtime_lock_blocks_import() {
    let f = Fixture::new();
    let s = f.start(1000);
    assert!(sync_perception(&f.package, &f.state, &f.dir).is_err());
    assert_eq!(f.bytes(), f.state_bytes);
    s.finish().unwrap();
    assert!(f.sync().state_changed);
}

#[test]
fn uncertain_ticks_and_clock_regressions_remain_uncertain() {
    let f = Fixture::new();
    let mut s = f.start(1000);
    s.checkpoint(1000, 2000).unwrap();
    s.checkpoint(10_000, 12_000).unwrap();
    s.checkpoint(1000, 11_000).unwrap();
    s.finish().unwrap();
    f.start(9000).finish().unwrap();
    let s = f.sync().ledger.unwrap().latest;
    assert_eq!(s.confirmed_runtime_ms, 1000);
    assert_eq!(s.uncertain_intervals, 2);
    assert_eq!(s.clock_regressions, 2);
    assert_eq!(s.last_inter_session_wall_interval_ms, None);
}

#[test]
fn stale_and_conflicting_journals_are_rejected() {
    let f = Fixture::new();
    f.start(1000).finish().unwrap();
    let old = f._temp.path().join("old");
    f.copy_journal(&old);
    f.start(2000).finish().unwrap();
    f.sync();
    let bytes = f.bytes();
    assert!(sync_perception(&f.package, &f.state, &old).is_err());
    // Same sequence but different second start.
    RuntimeSession::start(&f.package, &f.state, &old, 3000).unwrap().finish().unwrap();
    assert!(sync_perception(&f.package, &f.state, &old).is_err());
    assert_eq!(bytes, f.bytes());
}

#[test]
fn missing_history_is_not_invented() {
    let f = Fixture::new();
    for i in 0..34 { f.start(i * 3000).finish().unwrap(); }
    assert!(sync_perception(&f.package, &f.state, &f.dir).is_err());
    assert_eq!(f.bytes(), f.state_bytes);
}

#[test]
fn regular_import_preserves_receipts_beyond_runtime_ring() {
    let f = Fixture::new();
    for i in 0..36 {
        let mut s = f.start(i * 3000);
        s.checkpoint(1000, i * 3000 + 1000).unwrap();
        s.finish().unwrap();
        assert_eq!(f.sync().new_completed_receipts, 1);
    }
    let m = f.memory();
    let l = m.runtime_perception().unwrap();
    assert_eq!(l.completed.len(), 36);
    assert_eq!(l.completed[0].session, 1);
    assert_eq!(l.latest.recent_completed_sessions.len(), 32);
    assert_eq!(l.latest.confirmed_runtime_ms, 36_000);
}

#[test]
fn imported_binding_cannot_be_reused_for_another_package_or_state() {
    let f = Fixture::new();
    f.start(1000).finish().unwrap();
    f.sync();
    let bytes = f.bytes();
    let changed = parse_package(&image_bytes("changed identity")).unwrap();
    assert!(perception_status(&changed, &f.state).is_err());
    assert!(transformer_memory_engine::pdp_identity::verify_state(&changed, &f.state).is_err());
    assert!(sync_perception(&changed, &f.state, &f.dir).is_err());
    let other = "11111111-2222-3333-4444-555555555555";
    let p = f._temp.path().join(format!("{other}.tme"));
    assert!(state_container::create(&p, other, "A269901", &f.memory()).is_err());
    assert!(!p.exists());
    assert_eq!(bytes, f.bytes());
}

#[test]
fn corrupt_checkpoint_does_not_change_tme() {
    let f = Fixture::new();
    f.start(1000).finish().unwrap();
    fs::write(f.slot(0), b"corrupt").unwrap();
    assert!(sync_perception(&f.package, &f.state, &f.dir).is_err());
    assert_eq!(f.bytes(), f.state_bytes);
}
