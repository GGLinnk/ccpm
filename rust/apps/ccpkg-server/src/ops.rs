//! Registry write operations: publish and yank.

use std::fmt::Write;

use base64::Engine;
use ccpm_ccpkg::{IndexRecord, PublishRequest};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::storage::{AddOutcome, Storage};

/// The outcome of a publish attempt.
pub enum PublishOutcome {
    /// The version was published.
    Published,
    /// A version with this number is already published.
    AlreadyExists,
    /// The request body was not a valid publish envelope.
    Malformed(String),
}

/// Validate and apply a publish request, appending the version to the index.
pub fn publish(storage: &Storage, body: &[u8]) -> Result<PublishOutcome> {
    let request: PublishRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(error) => {
            return Ok(PublishOutcome::Malformed(format!(
                "invalid publish envelope: {error}"
            )));
        }
    };
    let archive =
        match base64::engine::general_purpose::STANDARD.decode(request.archive_base64.as_bytes()) {
            Ok(archive) => archive,
            Err(error) => {
                return Ok(PublishOutcome::Malformed(format!(
                    "invalid base64 archive: {error}"
                )));
            }
        };

    let record = IndexRecord {
        name: request.name,
        vers: request.vers,
        deps: request.deps,
        cksum: hex_sha256(&archive),
        links: request.links,
        yanked: false,
    };
    match storage.add_version(record, &archive)? {
        AddOutcome::Added => Ok(PublishOutcome::Published),
        AddOutcome::AlreadyPresent => Ok(PublishOutcome::AlreadyExists),
    }
}

/// The lowercase hex SHA-256 digest of a byte slice.
pub(crate) fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(name: &str, vers: &str) -> Vec<u8> {
        let archive = base64::engine::general_purpose::STANDARD.encode(b"package-bytes");
        format!("{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"archive_base64\":\"{archive}\"}}")
            .into_bytes()
    }

    #[test]
    fn publishes_then_rejects_a_duplicate_version() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();

        assert!(matches!(
            publish(&storage, &envelope("switch-glm", "1.0.0")).unwrap(),
            PublishOutcome::Published,
        ));
        assert!(matches!(
            publish(&storage, &envelope("switch-glm", "1.0.0")).unwrap(),
            PublishOutcome::AlreadyExists,
        ));

        let records = storage.read_index("switch-glm").unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].vers, "1.0.0");
        assert!(!records[0].cksum.is_empty());
    }

    #[test]
    fn rejects_a_malformed_envelope() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        assert!(matches!(
            publish(&storage, b"not json").unwrap(),
            PublishOutcome::Malformed(_),
        ));
    }
}
