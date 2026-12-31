//! Why a publish request is refused.
//!
//! A message answers the client; the underlying cause stays in the server's log.

use crate::validate::error::InputError;

/// A refused publish request.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PublishRejection {
    /// The body is not JSON.
    #[error("the body is not valid JSON")]
    NotJson(#[source] serde_json::Error),

    /// The body is JSON of another shape.
    #[error("the body is not a publish envelope")]
    NotAnEnvelope(#[source] serde_json::Error),

    /// The archive is not base64.
    #[error("the archive is not valid base64")]
    ArchiveEncoding(#[source] base64::DecodeError),

    /// A field of the envelope is refused.
    #[error(transparent)]
    Field(#[from] InputError),
}
