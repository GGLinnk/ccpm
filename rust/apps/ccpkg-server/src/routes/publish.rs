//! The publish route.

use std::io::Read;

use ccpm_http::ByteLimit;
use hyper::StatusCode;

use crate::connection::{BodyError, RequestBody};
use crate::error::{Error, Result};
use crate::ops::{self, PublishOutcome};
use crate::routes::blocking::blocking;
use crate::routes::registry::Registry;
use crate::routes::reply::{self, Reply};
use crate::routes::spool::Spool;

/// Read a request body within the publish limit and apply it.
pub(super) async fn publish(registry: &Registry, mut body: RequestBody) -> Result<Reply> {
    let limit = registry.publish_limit;
    // A declared length is judged before anything is read.
    if body
        .declared_length()
        .is_some_and(|length| length > limit.bytes())
    {
        return Ok(too_large(limit));
    }
    let storage = registry.storage.clone();
    let mut spool = Spool::new(blocking(move || storage.upload_file()).await?);
    loop {
        let piece = match body.chunk().await {
            Ok(Some(piece)) => piece,
            Ok(None) => break,
            Err(error) => return Ok(unread(&error)),
        };
        if spool.length() + piece.len() as u64 > limit.bytes() {
            return Ok(too_large(limit));
        }
        spool.append(&piece).await.map_err(Error::Upload)?;
    }

    // Taken once the body is here, so that a slow client holds no other publish up.
    let turn = match &registry.decoding {
        // The semaphore is never closed, so the wait ends only with a turn.
        Some(decoding) => std::sync::Arc::clone(decoding).acquire_owned().await.ok(),
        None => None,
    };
    let length = spool.length();
    let mut file = spool.into_file().await.map_err(Error::Upload)?;
    let storage = registry.storage.clone();
    let outcome = blocking(move || {
        // Held by the work itself, which goes on even when its client is gone.
        let _turn = turn;
        let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or_default());
        file.read_to_end(&mut bytes).map_err(Error::Upload)?;
        ops::publish(&storage, bytes)
    })
    .await?;
    Ok(answer(outcome))
}

/// The answer to what became of a publish.
fn answer(outcome: PublishOutcome) -> Reply {
    match outcome {
        PublishOutcome::Published => reply::text(StatusCode::CREATED, "published"),
        PublishOutcome::AlreadyExists => {
            reply::text(StatusCode::CONFLICT, "that version is already published")
        }
        PublishOutcome::NameTaken { existing } => {
            tracing::info!(%existing, "publish refused: the name differs only by letter case");
            reply::text(
                StatusCode::CONFLICT,
                format!("the package is published as {existing}; names differ by more than case"),
            )
        }
        PublishOutcome::Rejected(rejection) => {
            tracing::info!(error = ?rejection, "publish refused");
            reply::text(StatusCode::BAD_REQUEST, rejection.to_string())
        }
    }
}

/// The answer to a body that did not arrive whole.
fn unread(error: &BodyError) -> Reply {
    tracing::warn!(error = ?error, "could not read a publish body");
    let status = match error {
        BodyError::Stalled | BodyError::TooSlow => StatusCode::REQUEST_TIMEOUT,
        BodyError::Broken(_) => StatusCode::BAD_REQUEST,
    };
    reply::closing(reply::text(status, error.to_string()))
}

/// The answer to a publish request larger than `limit`.
fn too_large(limit: ByteLimit) -> Reply {
    tracing::warn!(%limit, "publish refused: the body exceeds the limit");
    reply::text(
        StatusCode::PAYLOAD_TOO_LARGE,
        format!("the publish body exceeds {limit}"),
    )
}
