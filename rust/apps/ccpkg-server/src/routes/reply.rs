//! The answers of the server.

use std::convert::Infallible;
use std::io;

use bytes::Bytes;
use futures_util::TryStreamExt;
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Full, StreamBody};
use hyper::body::Frame;
use hyper::header::{CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue};
use hyper::{Response, StatusCode};
use serde::Serialize;
use tokio_util::io::ReaderStream;

use crate::error::{Error, Result};
use crate::routes::constants::{ARCHIVE_CHUNK_BYTES, JSON_CONTENT_TYPE, TEXT_CONTENT_TYPE};
use crate::validate::InputError;

/// The body every answer carries.
pub(super) type ReplyBody = UnsyncBoxBody<Bytes, io::Error>;

/// An answer of the server.
pub(super) type Reply = Response<ReplyBody>;

/// An answer of `status` holding `body`, of no stated type.
pub(super) fn data(status: StatusCode, body: impl Into<Bytes>) -> Reply {
    let body = Full::new(body.into()).map_err(|never: Infallible| match never {});
    let mut reply = Response::new(body.boxed_unsync());
    *reply.status_mut() = status;
    reply
}

/// A plain-text answer.
pub(super) fn text(status: StatusCode, message: impl Into<Bytes>) -> Reply {
    typed(data(status, message), TEXT_CONTENT_TYPE)
}

/// A JSON answer carrying a serialized value.
pub(super) fn json<T: Serialize>(value: &T) -> Result<Reply> {
    let body = serde_json::to_vec(value).map_err(Error::Serialize)?;
    Ok(typed(data(StatusCode::OK, body), JSON_CONTENT_TYPE))
}

/// The `length` bytes of `file`, sent in pieces.
pub(super) fn file(file: tokio::fs::File, length: u64) -> Reply {
    let pieces = ReaderStream::with_capacity(file, ARCHIVE_CHUNK_BYTES).map_ok(Frame::data);
    let mut reply = Response::new(StreamBody::new(pieces).boxed_unsync());
    reply
        .headers_mut()
        .insert(CONTENT_LENGTH, HeaderValue::from(length));
    reply
}

/// The answer to a request naming nothing the server has.
pub(super) fn not_found() -> Reply {
    text(StatusCode::NOT_FOUND, "not found")
}

/// The answer to a write without an accepted token.
pub(super) fn unauthorized(action: &str) -> Reply {
    text(
        StatusCode::UNAUTHORIZED,
        format!("a valid API token is required to {action}"),
    )
}

/// The answer to a request naming something the registry cannot hold.
pub(super) fn bad_request(refused: &InputError) -> Reply {
    tracing::info!(error = ?refused, "request refused");
    text(StatusCode::BAD_REQUEST, refused.to_string())
}

/// `reply`, saying that the connection closes after it.
pub(super) fn closing(mut reply: Reply) -> Reply {
    reply
        .headers_mut()
        .insert(CONNECTION, HeaderValue::from_static("close"));
    reply
}

/// The answer of a handler, its failure logged and sanitized.
///
/// The full error chain is logged server-side.
/// The client receives a generic message, so internal paths and parser detail never reach the wire.
pub(super) fn of(result: Result<Reply>) -> Reply {
    result.unwrap_or_else(|error| {
        tracing::error!(error = ?error, "request handler failed");
        text(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
    })
}

/// `reply` declaring `content_type`.
fn typed(mut reply: Reply, content_type: &'static str) -> Reply {
    reply
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    reply
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_value_that_cannot_be_serialized_is_a_server_error() {
        // JSON has no map key made of two numbers.
        let value = BTreeMap::from([((1, 2), 3)]);
        let reply = of(json(&value));

        assert_eq!(reply.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
