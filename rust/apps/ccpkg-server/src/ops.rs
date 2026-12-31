//! Registry write operations: publish and yank.

use base64::Engine;
use ccpm_ccpkg::{IndexRecord, MAX_REGISTRY_NAME_BYTES, PublishRequest, check_package_name};
use ccpm_checksum::sha256_hex;

use crate::defaults::MAX_REQUIREMENT_BYTES;
use crate::error::Result;
use crate::storage::{AddOutcome, Storage};
use crate::validate::{InputError, PublishRejection, check_length, check_published_version};

/// The outcome of a publish attempt.
pub enum PublishOutcome {
    /// The version was published.
    Published,
    /// A version with this number is already published.
    AlreadyExists,
    /// The request is refused.
    Rejected(PublishRejection),
}

/// Validate and apply a publish request, appending the version to the index.
pub fn publish(storage: &Storage, body: &[u8]) -> Result<PublishOutcome> {
    let (request, archive) = match accept(body) {
        Ok(accepted) => accepted,
        Err(rejection) => return Ok(PublishOutcome::Rejected(rejection)),
    };

    let record = IndexRecord {
        name: request.name,
        vers: request.vers,
        deps: request.deps,
        cksum: sha256_hex(&archive),
        links: request.links,
        yanked: false,
    };
    match storage.add_version(record, &archive)? {
        AddOutcome::Added => Ok(PublishOutcome::Published),
        AddOutcome::AlreadyPresent => Ok(PublishOutcome::AlreadyExists),
    }
}

/// The envelope and the archive of a publish body whose every field is acceptable.
fn accept(body: &[u8]) -> core::result::Result<(PublishRequest, Vec<u8>), PublishRejection> {
    let request: PublishRequest =
        serde_json::from_slice(body).map_err(|source| match source.classify() {
            serde_json::error::Category::Data => PublishRejection::NotAnEnvelope(source),
            _ => PublishRejection::NotJson(source),
        })?;

    check_package_name("package name", &request.name).map_err(InputError::from)?;
    check_published_version(&request.vers)?;
    for dependency in &request.deps {
        check_package_name("dependency name", &dependency.name).map_err(InputError::from)?;
        check_length(
            "dependency requirement",
            &dependency.req,
            MAX_REQUIREMENT_BYTES,
        )?;
    }
    if let Some(links) = &request.links {
        check_length("linker name", links, MAX_REGISTRY_NAME_BYTES)?;
    }
    check_length("archive", &request.archive_base64, body.len())?;

    let archive = base64::engine::general_purpose::STANDARD
        .decode(request.archive_base64.as_bytes())
        .map_err(PublishRejection::ArchiveEncoding)?;
    Ok((request, archive))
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

    /// The rejection a publish of `body` meets.
    fn rejection(body: &[u8]) -> PublishRejection {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        match publish(&storage, body).unwrap() {
            PublishOutcome::Rejected(rejection) => rejection,
            _ => panic!("the publish was not refused"),
        }
    }

    #[test]
    fn rejects_each_unreadable_body_for_its_own_cause() {
        assert!(matches!(
            rejection(b"not json"),
            PublishRejection::NotJson(_),
        ));
        assert!(matches!(
            rejection(b"{}"),
            PublishRejection::NotAnEnvelope(_),
        ));
        assert!(matches!(
            rejection(br#"{"name":"a","vers":"1.0.0","archive_base64":"***"}"#),
            PublishRejection::ArchiveEncoding(_),
        ));
    }

    #[test]
    fn rejects_every_field_out_of_bounds() {
        let long = "x".repeat(200);
        for body in [
            r#"{"name":"","vers":"1.0.0","archive_base64":"eA=="}"#.to_owned(),
            r#"{"name":"a","vers":"","archive_base64":"eA=="}"#.to_owned(),
            r#"{"name":"a","vers":"1.0.0","archive_base64":""}"#.to_owned(),
            r#"{"name":"a","vers":"1.0.0","links":"","archive_base64":"eA=="}"#.to_owned(),
            format!(r#"{{"name":"a","vers":"1.0.0","links":"{long}","archive_base64":"eA=="}}"#),
            r#"{"name":"a","vers":"1.0.0","deps":[{"name":"../b","req":"*"}],"archive_base64":"eA=="}"#
                .to_owned(),
            r#"{"name":"a","vers":"1.0.0","deps":[{"name":"b","req":""}],"archive_base64":"eA=="}"#
                .to_owned(),
            format!(
                r#"{{"name":"a","vers":"1.0.0","deps":[{{"name":"b","req":"{long}"}}],"archive_base64":"eA=="}}"#,
            ),
        ] {
            assert!(
                matches!(rejection(body.as_bytes()), PublishRejection::Field(_)),
                "{body}",
            );
        }
    }
}
