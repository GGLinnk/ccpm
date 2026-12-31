//! The HTTP request loop and routing.

use std::io::{self, Cursor, Read};

use ccpm_ccpkg::check_package_name;
use ccpm_http::ByteLimit;
use tiny_http::{Method, Request, Response, Server};

use crate::auth::Tokens;
use crate::constants::{
    SECONDS_PER_MINUTE, STATUS_ACCEPTED, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_CREATED,
    STATUS_INTERNAL_SERVER_ERROR, STATUS_NOT_FOUND, STATUS_OK, STATUS_PAYLOAD_TOO_LARGE,
    STATUS_SERVICE_UNAVAILABLE, STATUS_TOO_MANY_REQUESTS, STATUS_UNAUTHORIZED,
};
use crate::error::{Error, Result};
use crate::ops::{self, PublishOutcome};
use crate::schedule::{ManualOutcome, MirrorService};
use crate::storage::{Storage, YankOutcome};
use crate::validate::{InputError, check_stored_version};

/// The body type every response carries.
type Body = Cursor<Vec<u8>>;

/// Serve the registry over HTTP until the process is stopped.
///
/// A publish request larger than `publish_limit` is refused.
pub fn serve(
    addr: &str,
    storage: Storage,
    tokens: Tokens,
    mirror: MirrorService,
    publish_limit: ByteLimit,
) -> Result<()> {
    let server = Server::http(addr).map_err(|source| Error::Bind {
        addr: addr.to_owned(),
        source,
    })?;
    tracing::info!(
        %addr,
        version = env!("CARGO_PKG_VERSION"),
        %publish_limit,
        "serving the ccpkg registry",
    );
    for mut request in server.incoming_requests() {
        let started = std::time::Instant::now();
        let method = request.method().to_string();
        let url = request.url().to_owned();
        let span = tracing::info_span!("request", %method, %url);
        let _enter = span.enter();
        let response = handle(&mut request, &storage, &tokens, &mirror, publish_limit);
        let status = response.status_code().0;
        let latency_ms = started.elapsed().as_millis();
        tracing::info!(status, latency_ms, "handled request");
        if let Err(error) = request.respond(response) {
            tracing::warn!(error = %error, "failed to send a response");
        }
    }
    Ok(())
}

/// Route and answer one request.
fn handle(
    request: &mut Request,
    storage: &Storage,
    tokens: &Tokens,
    mirror: &MirrorService,
    publish_limit: ByteLimit,
) -> Response<Body> {
    let method = request.method().clone();
    let url = request.url().to_owned();
    let path = url.split('?').next().unwrap_or("");
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();

    let result = match (&method, segments.as_slice()) {
        (Method::Get, ["index", rest @ ..]) => serve_index(storage, rest),
        (Method::Get, ["archives", name, file]) => serve_archive(storage, name, file),
        (Method::Get, ["api", "v1", "packages"]) => list_packages(storage),
        (Method::Get, ["api", "v1", "packages", name]) => package_records(storage, name),
        (Method::Get, ["health"]) => Ok(status(STATUS_OK, "ok")),
        (Method::Put, ["api", "v1", "publish"]) => {
            if authorized(request, tokens) {
                handle_publish(request, storage, publish_limit)
            } else {
                Ok(status(
                    STATUS_UNAUTHORIZED,
                    "a valid API token is required to publish",
                ))
            }
        }
        (Method::Post, ["api", "v1", "yank", name, version]) => {
            if authorized(request, tokens) {
                handle_yank(storage, name, version, true)
            } else {
                Ok(status(
                    STATUS_UNAUTHORIZED,
                    "a valid API token is required to yank",
                ))
            }
        }
        (Method::Post, ["api", "v1", "unyank", name, version]) => {
            if authorized(request, tokens) {
                handle_yank(storage, name, version, false)
            } else {
                Ok(status(
                    STATUS_UNAUTHORIZED,
                    "a valid API token is required to unyank",
                ))
            }
        }
        (Method::Post, ["api", "v1", "mirror"]) if mirror.manual_enabled() => {
            if authorized(request, tokens) {
                Ok(handle_manual_refresh(mirror))
            } else {
                Ok(status(
                    STATUS_UNAUTHORIZED,
                    "a valid API token is required to refresh the mirror",
                ))
            }
        }
        _ => Ok(status(STATUS_NOT_FOUND, "not found")),
    };
    into_response(result)
}

/// Resolve a handler result into a response, logging and sanitizing failures.
///
/// The full error chain is logged server-side; the client receives a generic
/// message so internal paths and parser detail never reach the wire.
fn into_response(result: Result<Response<Body>>) -> Response<Body> {
    match result {
        Ok(response) => response,
        Err(error) => {
            tracing::error!(error = ?error, "request handler failed");
            status(STATUS_INTERNAL_SERVER_ERROR, "internal server error")
        }
    }
}

/// Whether the request carries an accepted bearer token.
fn authorized(request: &Request, tokens: &Tokens) -> bool {
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv("Authorization"))
        .and_then(|header| header.value.as_str().strip_prefix("Bearer "))
        .is_some_and(|token| tokens.allows(token.trim()))
}

/// Serve a package's sparse-index file; the package name is the last segment.
fn serve_index(storage: &Storage, segments: &[&str]) -> Result<Response<Body>> {
    let Some(name) = segments.last() else {
        return Ok(status(STATUS_NOT_FOUND, "not found"));
    };
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(bad_request(&refused.into()));
    }
    match storage.read_index_raw(name)? {
        Some(text) => Ok(Response::from_data(text.into_bytes())),
        None => Ok(status(STATUS_NOT_FOUND, "not found")),
    }
}

/// Serve a package version's archive.
fn serve_archive(storage: &Storage, name: &str, file: &str) -> Result<Response<Body>> {
    let version = file
        .strip_prefix(&format!("{name}-"))
        .and_then(|rest| rest.strip_suffix(".tar.zst"));
    let Some(version) = version else {
        return Ok(status(STATUS_NOT_FOUND, "not found"));
    };
    if let Err(refused) = check_release(name, version) {
        return Ok(bad_request(&refused));
    }
    match storage.read_archive(name, version)? {
        Some(bytes) => Ok(Response::from_data(bytes)),
        None => Ok(status(STATUS_NOT_FOUND, "not found")),
    }
}

/// Read a request body of at most `limit` and apply a publish.
fn handle_publish(
    request: &mut Request,
    storage: &Storage,
    limit: ByteLimit,
) -> Result<Response<Body>> {
    // A declared length is judged before anything is read.
    if request
        .body_length()
        .is_some_and(|length| exceeds(length, limit))
    {
        return Ok(too_large(limit));
    }
    let mut body = Vec::new();
    // One byte past the limit tells that a body of undeclared length exceeds it.
    let mut bounded = request.as_reader().take(limit.bytes().saturating_add(1));
    if let Err(error) = bounded.read_to_end(&mut body) {
        tracing::warn!(error = %error, "could not read a publish body");
        return Ok(status(
            STATUS_BAD_REQUEST,
            "could not read the request body",
        ));
    }
    if exceeds(body.len(), limit) {
        discard_rest(request);
        return Ok(too_large(limit));
    }
    Ok(match ops::publish(storage, body)? {
        PublishOutcome::Published => status(STATUS_CREATED, "published"),
        PublishOutcome::AlreadyExists => {
            status(STATUS_CONFLICT, "that version is already published")
        }
        PublishOutcome::NameTaken { existing } => {
            tracing::info!(%existing, "publish refused: the name differs only by letter case");
            status(
                STATUS_CONFLICT,
                &format!("the package is published as {existing}; names differ by more than case"),
            )
        }
        PublishOutcome::Rejected(rejection) => {
            tracing::info!(error = ?rejection, "publish refused");
            status(STATUS_BAD_REQUEST, &rejection.to_string())
        }
    })
}

/// Whether `length` bytes are more than `limit`.
fn exceeds(length: usize, limit: ByteLimit) -> bool {
    u64::try_from(length).map_or(true, |length| length > limit.bytes())
}

/// Read the rest of a body away, so that none of it is taken for the next request.
fn discard_rest(request: &mut Request) {
    if let Err(error) = io::copy(request.as_reader(), &mut io::sink()) {
        tracing::debug!(error = %error, "could not discard a refused body");
    }
}

/// The answer to a publish request larger than `limit`.
fn too_large(limit: ByteLimit) -> Response<Body> {
    tracing::warn!(%limit, "publish refused: the body exceeds the limit");
    status(
        STATUS_PAYLOAD_TOO_LARGE,
        &format!("the publish body exceeds {limit}"),
    )
}

/// Apply a yank or unyank.
fn handle_yank(
    storage: &Storage,
    name: &str,
    version: &str,
    yanked: bool,
) -> Result<Response<Body>> {
    if let Err(refused) = check_release(name, version) {
        return Ok(bad_request(&refused));
    }
    Ok(match storage.set_yank(name, version, yanked)? {
        YankOutcome::Done => status(STATUS_OK, if yanked { "yanked" } else { "unyanked" }),
        YankOutcome::NotFound => status(STATUS_NOT_FOUND, "no such published version"),
    })
}

/// Schedule a manual mirror refresh, honoring the once-an-hour cooldown.
fn handle_manual_refresh(mirror: &MirrorService) -> Response<Body> {
    match mirror.request_manual() {
        ManualOutcome::Scheduled => status(STATUS_ACCEPTED, "mirror refresh scheduled"),
        ManualOutcome::AlreadyRunning => {
            status(STATUS_CONFLICT, "a mirror refresh is already in progress")
        }
        ManualOutcome::WorkerStopped => {
            tracing::error!("the mirror worker has stopped");
            status(
                STATUS_SERVICE_UNAVAILABLE,
                "the mirror refresh is unavailable",
            )
        }
        ManualOutcome::TooSoon { retry_after } => {
            let minutes = retry_after.as_secs().div_ceil(SECONDS_PER_MINUTE);
            status(
                STATUS_TOO_MANY_REQUESTS,
                &format!(
                    "manual refresh is limited to once an hour; try again in {minutes} minute(s)"
                ),
            )
        }
    }
}

/// Serve the sorted list of every package name in the index.
fn list_packages(storage: &Storage) -> Result<Response<Body>> {
    json_response(&storage.list_packages()?)
}

/// Serve a package's published version records as a JSON array.
fn package_records(storage: &Storage, name: &str) -> Result<Response<Body>> {
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(bad_request(&refused.into()));
    }
    json_response(&storage.read_index(name)?)
}

/// A JSON response carrying a serialized value.
fn json_response<T: serde::Serialize>(value: &T) -> Result<Response<Body>> {
    let body = serde_json::to_string(value).map_err(Error::Serialize)?;
    let content_type =
        tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
            .expect("a valid header");
    Ok(Response::from_string(body).with_header(content_type))
}

/// Refuse a name and version that cannot designate a stored release.
fn check_release(name: &str, version: &str) -> core::result::Result<(), InputError> {
    check_package_name("package name", name)?;
    check_stored_version(version)
}

/// The answer to a request naming something the registry cannot hold.
fn bad_request(refused: &InputError) -> Response<Body> {
    tracing::info!(error = ?refused, "request refused");
    status(STATUS_BAD_REQUEST, &refused.to_string())
}

/// A plain-text response with an HTTP status code.
fn status(code: u16, message: &str) -> Response<Body> {
    Response::from_string(message).with_status_code(code)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_value_that_cannot_be_serialized_is_a_server_error() {
        // JSON has no map key made of two numbers.
        let value = BTreeMap::from([((1, 2), 3)]);
        let response = into_response(json_response(&value));

        assert_eq!(response.status_code().0, 500);
    }
}
