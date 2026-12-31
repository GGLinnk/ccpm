//! Registry write operations: publish and yank.

use base64::Engine;
use ccpm_ccpkg::{IndexRecord, PublishRequest, check_package_name};
use ccpm_checksum::sha256_hex;

use crate::error::Result;
use crate::storage::{AddOutcome, Storage};
use crate::validate::{
    InputError, PublishRejection, check_edges, check_named_once, check_published_version,
};

/// The outcome of a publish attempt.
pub enum PublishOutcome {
    /// The version was published.
    Published,
    /// A version with this number is already published.
    AlreadyExists,
    /// A package is published under this name with another letter case.
    NameTaken {
        /// The name as published.
        existing: String,
    },
    /// The request is refused.
    Rejected(PublishRejection),
}

/// Validate and apply a publish request, appending the version to the index.
///
/// The body is taken whole, to be freed before its archive is decoded.
pub fn publish(storage: &Storage, body: Vec<u8>) -> Result<PublishOutcome> {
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
        AddOutcome::NameTaken { existing } => Ok(PublishOutcome::NameTaken { existing }),
        AddOutcome::Refused(refused) => Ok(PublishOutcome::Rejected(refused.into())),
    }
}

/// The envelope and the archive of a publish body whose every field is acceptable.
fn accept(body: Vec<u8>) -> core::result::Result<(PublishRequest, Vec<u8>), PublishRejection> {
    let request: PublishRequest =
        serde_json::from_slice(&body).map_err(|source| match source.classify() {
            serde_json::error::Category::Data => PublishRejection::NotAnEnvelope(source),
            _ => PublishRejection::NotJson(source),
        })?;
    drop(body);

    check_package_name("package name", &request.name).map_err(InputError::from)?;
    check_published_version(&request.vers)?;
    check_edges(&request.deps, request.links.as_deref())?;
    check_named_once(&request.deps)?;
    if request.archive_base64.is_empty() {
        return Err(InputError::Empty { field: "archive" }.into());
    }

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
            publish(&storage, envelope("switch-glm", "1.0.0")).unwrap(),
            PublishOutcome::Published,
        ));
        assert!(matches!(
            publish(&storage, envelope("switch-glm", "1.0.0")).unwrap(),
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
        match publish(&storage, body.to_vec()).unwrap() {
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
    fn refuses_to_publish_a_version_that_is_not_semantic() {
        assert!(matches!(
            rejection(br#"{"name":"a","vers":"1.0","archive_base64":"eA=="}"#),
            PublishRejection::Field(InputError::NotSemver(_)),
        ));
    }

    #[test]
    fn refuses_a_record_naming_a_dependency_twice() {
        let body = br#"{"name":"a","vers":"1.0.0","deps":[{"name":"b","req":"^1"},{"name":"b","req":"^2"}],"archive_base64":"eA=="}"#;

        assert!(matches!(
            rejection(body),
            PublishRejection::Field(InputError::RepeatedDependency { name }) if name == "b",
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
