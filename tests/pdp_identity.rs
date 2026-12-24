use serde_json::json;
use transformer_memory_engine::{pdp_identity::{parse_package, verify_state}, state_container, Memory};

const STATE: &str = "a1aae0c4-5da4-4c40-8ed1-ebc419916988";
const RUNTIME: &str = "7a2e4023-85c8-42c3-aadf-b66160cba4e6";

fn identity() -> serde_json::Value {
    json!({
        "schema": "ordifi.entity.identity.v1",
        "entity_id": "A_26_99_01", "entity_serial": "A269901",
        "name": "Lucy", "collection": "OrdiFi Team",
        "character": {"trait": "curious"},
        "continuity": {
            "runtime_id": RUNTIME, "tme_state_id": STATE, "memory_binding": "entity"
        }
    })
}

// A synthetic RIFF envelope, not a decodable portrait.
fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
    for (tag, data) in chunks {
        b.extend_from_slice(*tag);
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(data);
        if data.len() % 2 != 0 { b.push(0); }
    }
    let n = (b.len() - 8) as u32;
    b[4..8].copy_from_slice(&n.to_le_bytes());
    b
}

fn fixture(v: &serde_json::Value) -> Vec<u8> {
    let raw = serde_json::to_vec(v).unwrap();
    riff(&[(b"VP8X", &[0; 10]), (b"VP8 ", &[1, 2, 3]), (b"ORDI", &raw)])
}

#[test]
fn reads_identity_and_preserves_profile() {
    let v = identity();
    let b = fixture(&v);
    let p = parse_package(&b).unwrap();
    assert_eq!(p.binding.entity_serial, "A269901");
    assert_eq!(p.binding.continuity.runtime_id, RUNTIME);
    assert_eq!(p.binding.continuity.tme_state_id, STATE);
    assert_eq!(p.identity, v);
    assert_eq!(p.package_sha256.len(), 64);
}

#[test]
fn rejects_missing_and_duplicate_identity() {
    let raw = serde_json::to_vec(&identity()).unwrap();
    assert!(parse_package(&riff(&[(b"VP8 ", &[1])])).is_err());
    assert!(parse_package(&riff(&[(b"VP8 ", &[1]), (b"ORDI", &raw), (b"ORDI", &raw)])).is_err());
    assert!(parse_package(&riff(&[(b"ORDI", &raw), (b"VP8 ", &[1])])).is_err());
}

#[test]
fn rejects_malformed_container() {
    let mut b = fixture(&identity());
    b.pop();
    assert!(parse_package(&b).is_err());
    let mut b = fixture(&identity());
    b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(parse_package(&b).is_err());
    let raw = serde_json::to_vec(&identity()).unwrap();
    let mut b = riff(&[(b"VP8 ", &[1]), (b"ORDI", &raw)]);
    b[21] = 1; // non-zero padding on the odd picture chunk
    assert!(parse_package(&b).is_err());
    assert!(parse_package(&riff(&[(b"ANIM", &[0]), (b"VP8 ", &[1]), (b"ORDI", &raw)])).is_err());
}

#[test]
fn rejects_invalid_binding_and_duplicate_binding_fields() {
    let mut v = identity();
    v["entity_serial"] = json!("A269902");
    assert!(parse_package(&fixture(&v)).is_err());
    v = identity();
    v["continuity"]["runtime_id"] = json!(STATE);
    assert!(parse_package(&fixture(&v)).is_err());
    v = identity();
    v["continuity"]["tme_state_id"] = json!("../state");
    assert!(parse_package(&fixture(&v)).is_err());
    let raw = serde_json::to_string(&identity()).unwrap();
    let duplicate = raw.replacen("\"entity_serial\":", "\"entity_serial\":\"A269902\",\"entity_serial\":", 1);
    assert!(parse_package(&riff(&[(b"VP8 ", &[1]), (b"ORDI", duplicate.as_bytes())])).is_err());
}

#[test]
fn verifies_existing_state_read_only_and_grants_no_authority() {
    let p = parse_package(&fixture(&identity())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{STATE}.tme"));
    state_container::create(&path, STATE, "A269901", &Memory::new()).unwrap();
    let before = std::fs::read(&path).unwrap();
    let report = verify_state(&p, &path).unwrap();
    assert!(report.local_state_verified);
    assert!(!report.ownership_verified);
    assert!(!report.execution_enabled);
    assert_eq!(before, std::fs::read(&path).unwrap());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn rejects_wrong_or_missing_states_without_creating_anything() {
    let p = parse_package(&fixture(&identity())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{STATE}.tme"));
    assert!(verify_state(&p, &path).is_err());
    assert!(!path.exists());
    state_container::create(&path, STATE, "A269902", &Memory::new()).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(verify_state(&p, &path).is_err());
    assert_eq!(before, std::fs::read(&path).unwrap());
    let renamed = dir.path().join("wrong.tme");
    std::fs::rename(&path, &renamed).unwrap();
    assert!(verify_state(&p, &renamed).is_err());
    assert!(!path.exists());
}

#[test]
fn rejects_corrupt_state() {
    let p = parse_package(&fixture(&identity())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{STATE}.tme"));
    state_container::create(&path, STATE, "A269901", &Memory::new()).unwrap();
    let mut b = std::fs::read(&path).unwrap();
    let last = b.len() - 1;
    b[last] ^= 1;
    std::fs::write(&path, b).unwrap();
    assert!(verify_state(&p, &path).is_err());
}
