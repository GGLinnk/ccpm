//! The HTTP request loop and routing.

use std::io::Cursor;

use tiny_http::{Method, Request, Response, Server};

use crate::auth::Tokens;
use crate::error::{Error, Result};
use crate::ops::{self, PublishOutcome};
use crate::schedule::{ManualOutcome, MirrorService};
use crate::storage::{Storage, YankOutcome};
use crate::validate::{InputError, check_package_name, check_stored_version};

/// The body type every response carries.
type Body = Cursor<Vec<u8>>;

/// Serve the registry over HTTP until the process is stopped.
pub fn serve(addr: &str, storage: Storage, tokens: Tokens, mirror: MirrorService) -> Result<()> {
    let server = Server::http(addr).map_err(|source| Error::Bind {
        addr: addr.to_owned(),
        source,
    })?;
    tracing::info!(%addr, "serving the ccpkg registry");
    for mut request in server.incoming_requests() {
        let started = std::time::Instant::now();
        let method = request.method().to_string();
        let url = request.url().to_owned();
        let span = tracing::info_span!("request", %method, %url);
        let _enter = span.enter();
        let response = handle(&mut request, &storage, &tokens, &mirror);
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
        (Method::Get, ["health"]) => Ok(status(200, "ok")),
        (Method::Put, ["api", "v1", "publish"]) => {
            if authorized(request, tokens) {
                handle_publish(request, storage)
            } else {
                Ok(status(401, "a valid API token is required to publish"))
            }
        }
        (Method::Post, ["api", "v1", "yank", name, version]) => {
            if authorized(request, tokens) {
                handle_yank(storage, name, version, true)
            } else {
                Ok(status(401, "a valid API token is required to yank"))
            }
        }
        (Method::Post, ["api", "v1", "unyank", name, version]) => {
            if authorized(request, tokens) {
                handle_yank(storage, name, version, false)
            } else {
                Ok(status(401, "a valid API token is required to unyank"))
            }
        }
        (Method::Post, ["api", "v1", "mirror"]) if mirror.manual_enabled() => {
            if authorized(request, tokens) {
                Ok(handle_manual_refresh(mirror))
            } else {
                Ok(status(
                    401,
                    "a valid API token is required to refresh the mirror",
                ))
            }
        }
        _ => Ok(status(404, "not found")),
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
            status(500, "internal server error")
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
        return Ok(status(404, "not found"));
    };
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(bad_request(&refused));
    }
    match storage.read_index_raw(name)? {
        Some(text) => Ok(Response::from_data(text.into_bytes())),
        None => Ok(status(404, "not found")),
    }
}

/// Serve a package version's archive.
fn serve_archive(storage: &Storage, name: &str, file: &str) -> Result<Response<Body>> {
    let version = file
        .strip_prefix(&format!("{name}-"))
        .and_then(|rest| rest.strip_suffix(".tar.zst"));
    let Some(version) = version else {
        return Ok(status(404, "not found"));
    };
    if let Err(refused) = check_release(name, version) {
        return Ok(bad_request(&refused));
    }
    match storage.read_archive(name, version)? {
        Some(bytes) => Ok(Response::from_data(bytes)),
        None => Ok(status(404, "not found")),
    }
}

/// Read the request body and apply a publish.
fn handle_publish(request: &mut Request, storage: &Storage) -> Result<Response<Body>> {
    let mut body = Vec::new();
    if request.as_reader().read_to_end(&mut body).is_err() {
        return Ok(status(400, "could not read the request body"));
    }
    Ok(match ops::publish(storage, &body)? {
        PublishOutcome::Published => status(201, "published"),
        PublishOutcome::AlreadyExists => status(409, "that version is already published"),
        PublishOutcome::Rejected(rejection) => {
            tracing::info!(error = ?rejection, "publish refused");
            status(400, &rejection.to_string())
        }
    })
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
        YankOutcome::Done => status(200, if yanked { "yanked" } else { "unyanked" }),
        YankOutcome::NotFound => status(404, "no such published version"),
    })
}

/// Schedule a manual mirror refresh, honoring the once-an-hour cooldown.
fn handle_manual_refresh(mirror: &MirrorService) -> Response<Body> {
    match mirror.request_manual() {
        ManualOutcome::Scheduled => status(202, "mirror refresh scheduled"),
        ManualOutcome::AlreadyRunning => status(409, "a mirror refresh is already in progress"),
        ManualOutcome::TooSoon { retry_after } => {
            let minutes = retry_after.as_secs().div_ceil(60);
            status(
                429,
                &format!(
                    "manual refresh is limited to once an hour; try again in {minutes} minute(s)"
                ),
            )
        }
    }
}

/// Serve the sorted list of every package name in the index.
fn list_packages(storage: &Storage) -> Result<Response<Body>> {
    Ok(json_response(&storage.list_packages()?))
}

/// Serve a package's published version records as a JSON array.
fn package_records(storage: &Storage, name: &str) -> Result<Response<Body>> {
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(bad_request(&refused));
    }
    Ok(json_response(&storage.read_index(name)?))
}

/// A JSON response carrying a serialized value.
fn json_response<T: serde::Serialize>(value: &T) -> Response<Body> {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned());
    let content_type =
        tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
            .expect("a valid header");
    Response::from_string(body).with_header(content_type)
}

/// Refuse a name and version that cannot designate a stored release.
fn check_release(name: &str, version: &str) -> core::result::Result<(), InputError> {
    check_package_name("package name", name)?;
    check_stored_version(version)
}

/// The answer to a request naming something the registry cannot hold.
fn bad_request(refused: &InputError) -> Response<Body> {
    tracing::info!(error = ?refused, "request refused");
    status(400, &refused.to_string())
}

/// A plain-text response with an HTTP status code.
fn status(code: u16, message: &str) -> Response<Body> {
    Response::from_string(message).with_status_code(code)
}
