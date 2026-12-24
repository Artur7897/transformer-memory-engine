//! Read-only identity package and local TME binding validation.
//! An identity package is data, never proof of authority.
use crate::state_container;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::{self, Read}, path::Path};

const MAX_PACKAGE_BYTES: usize = 16 * 1024 * 1024;
const MAX_IDENTITY_BYTES: usize = 256 * 1024;

#[derive(Debug, Deserialize, Serialize)]
pub struct IdentityBinding {
    pub schema: String,
    pub entity_id: String,
    pub entity_serial: String,
    pub name: String,
    pub collection: String,
    pub continuity: ContinuityBinding,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ContinuityBinding {
    pub runtime_id: String,
    pub tme_state_id: String,
    pub memory_binding: String,
}

#[derive(Debug, Serialize)]
pub struct IdentityPackage {
    pub package_sha256: String,
    pub binding: IdentityBinding,
    // Preserve the supplied origin profile; do not interpret it as instructions.
    pub identity: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct StateVerification {
    pub state_id: String,
    pub entity_serial: String,
    pub runtime_id_declared_by_identity: String,
    pub tokens: usize,
    pub relations: usize,
    pub memory_cycles: u64,
    pub local_state_verified: bool,
    pub ownership_verified: bool,
    pub execution_enabled: bool,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn valid_uuid(id: &str) -> bool {
    id.len() == 36 && id != "00000000-0000-0000-0000-000000000000" &&
        id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) { b == b'-' }
            else { b.is_ascii_digit() || (b'a'..=b'f').contains(&b) }
        })
}

fn validate_binding(b: &IdentityBinding) -> io::Result<()> {
    if b.schema != "ordifi.entity.identity.v1" {
        return Err(invalid("Unsupported PDP identity schema"));
    }
    let parts: Vec<_> = b.entity_id.split('_').collect();
    if parts.len() != 4 || parts[0] != "A" ||
        parts[1].len() != 2 || parts[2].len() != 2 ||
        !(2..=3).contains(&parts[3].len()) ||
        parts[1..].iter().any(|p| !p.bytes().all(|c| c.is_ascii_digit())) ||
        parts.concat() != b.entity_serial {
        return Err(invalid("Invalid or inconsistent PDP serial"));
    }
    if b.name.trim().is_empty() || b.name.len() > 256 ||
        b.name.chars().any(char::is_control) ||
        b.collection.trim().is_empty() || b.collection.len() > 256 ||
        b.collection.chars().any(char::is_control) {
        return Err(invalid("Invalid PDP name or collection"));
    }
    if !valid_uuid(&b.continuity.runtime_id) ||
        !valid_uuid(&b.continuity.tme_state_id) ||
        b.continuity.runtime_id == b.continuity.tme_state_id ||
        b.continuity.memory_binding != "entity" {
        return Err(invalid("Invalid PDP continuity binding"));
    }
    Ok(())
}

pub fn read_package(path: &Path) -> io::Result<IdentityPackage> {
    if !fs::metadata(path)?.is_file() {
        return Err(invalid("Identity must be a regular file"));
    }
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("Identity must be a regular file"));
    }
    let mut bytes = Vec::new();
    file.take((MAX_PACKAGE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    parse_package(&bytes)
}

/// Validates the RIFF envelope and its single ORDI identity chunk.
/// This does not decode or cryptographically authenticate the picture.
pub fn parse_package(bytes: &[u8]) -> io::Result<IdentityPackage> {
    if bytes.len() < 12 || bytes.len() > MAX_PACKAGE_BYTES ||
        &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(invalid("Invalid or oversized PDP WebP package"));
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if declared != bytes.len() - 8 {
        return Err(invalid("RIFF size mismatch"));
    }
    let mut pos = 12;
    let mut extended = false;
    let mut picture = false;
    let mut json = None;
    while pos < bytes.len() {
        if bytes.len() - pos < 8 {
            return Err(invalid("Truncated chunk header"));
        }
        let tag = &bytes[pos..pos + 4];
        let length = u32::from_le_bytes(bytes[pos+4..pos+8].try_into().unwrap()) as usize;
        let start = pos + 8;
        if length > bytes.len() - start {
            return Err(invalid("Chunk exceeds RIFF boundary"));
        }
        let end = start + length;
        let padded = end.checked_add(length % 2).ok_or_else(|| invalid("Chunk overflow"))?;
        if padded > bytes.len() || (length % 2 != 0 && bytes[end] != 0) {
            return Err(invalid("Invalid RIFF chunk padding"));
        }
        let data = &bytes[start..end];
        match tag {
            b"VP8X" => {
                if pos != 12 || extended || length != 10 ||
                    data[0] & 0x02 != 0 {
                    return Err(invalid("Unsupported extended WebP header"));
                }
                extended = true;
            }
            b"VP8 " | b"VP8L" => {
                if picture || length == 0 || json.is_some() {
                    return Err(invalid("Expected one static picture before identity"));
                }
                picture = true;
            }
            b"ANIM" | b"ANMF" => return Err(invalid("Animated PDP packages are unsupported")),
            b"ORDI" => {
                if !picture || json.is_some() || length == 0 || length > MAX_IDENTITY_BYTES {
                    return Err(invalid("Invalid or duplicate ORDI chunk"));
                }
                json = Some(data);
            }
            _ => {}
        }
        pos = padded;
    }
    let json = json.ok_or_else(|| invalid("Missing ORDI identity chunk"))?;
    // Deserialize the binding directly, so duplicate binding fields are rejected
    // rather than being silently collapsed by a generic JSON object parser.
    let binding: IdentityBinding = serde_json::from_slice(json)?;
    validate_binding(&binding)?;
    let identity = serde_json::from_slice(json)?;
    Ok(IdentityPackage {
        package_sha256: format!("{:x}", Sha256::digest(bytes)),
        binding,
        identity,
    })
}

/// Loads an explicitly selected, trusted local state without changing the file.
/// Legacy states bind serial and state UUID; a perception ledger also pins
/// the runtime UUID and package digest.
/// This is not an ownership, entitlement, or authorization check.
pub fn verify_state(package: &IdentityPackage, path: &Path) -> io::Result<StateVerification> {
    validate_binding(&package.binding)?;
    if !fs::metadata(path)?.is_file() {
        return Err(invalid("TME state must be a regular file"));
    }
    let b = &package.binding;
    let memory = state_container::load(path, &b.continuity.tme_state_id, &b.entity_serial)?;
    crate::pdp_perception::check_package(&memory, package)?;
    Ok(StateVerification {
        state_id: b.continuity.tme_state_id.clone(),
        entity_serial: b.entity_serial.clone(),
        runtime_id_declared_by_identity: b.continuity.runtime_id.clone(),
        tokens: memory.states.len(),
        relations: memory.relations.len(),
        memory_cycles: memory.cycles,
        local_state_verified: true,
        ownership_verified: false,
        execution_enabled: false,
    })
}
