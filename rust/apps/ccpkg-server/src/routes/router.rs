//! Which handler answers a request.

use std::sync::Arc;
use std::time::Instant;

use hyper::{Method, Request, StatusCode};
use tracing::Instrument;

use crate::connection::RequestBody;
use crate::error::Result;
use crate::routes::registry::Registry;
use crate::routes::reply::{self, Reply};
use crate::routes::{publish, read, refresh, yank};

/// Answer one request, and log it.
pub async fn route(registry: Arc<Registry>, request: Request<RequestBody>) -> Reply {
    let started = Instant::now();
    let method = request.method();
    let url = request
        .uri()
        .path_and_query()
        .map_or_else(|| request.uri().path(), |target| target.as_str());
    let span = tracing::info_span!("request", %method, %url);
    async move {
        let reply = reply::of(dispatch(&registry, request).await);
        let status = reply.status().as_u16();
        let latency_ms = started.elapsed().as_millis();
        tracing::info!(status, latency_ms, "handled request");
        reply
    }
    .instrument(span)
    .await
}

/// Route one request.
///
/// A route that does not read the body drops it, which reads it away.
async fn dispatch(registry: &Registry, request: Request<RequestBody>) -> Result<Reply> {
    let (head, body) = request.into_parts();
    let segments: Vec<&str> = head
        .uri
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let authorized = || registry.tokens.authorizes(&head.headers);

    match (&head.method, segments.as_slice()) {
        (&Method::GET, ["index", rest @ ..]) => read::index(registry, rest).await,
        (&Method::GET, ["archives", name, file]) => read::archive(registry, name, file).await,
        (&Method::GET, ["api", "v1", "packages"]) => read::packages(registry).await,
        (&Method::GET, ["api", "v1", "packages", name]) => read::records(registry, name).await,
        (&Method::GET, ["health"]) => Ok(reply::text(StatusCode::OK, "ok")),
        (&Method::PUT, ["api", "v1", "publish"]) if authorized() => {
            publish::publish(registry, body).await
        }
        (&Method::PUT, ["api", "v1", "publish"]) => Ok(reply::unauthorized("publish")),
        (&Method::POST, ["api", "v1", "yank", name, version]) if authorized() => {
            yank::set(registry, name, version, true).await
        }
        (&Method::POST, ["api", "v1", "yank", _, _]) => Ok(reply::unauthorized("yank")),
        (&Method::POST, ["api", "v1", "unyank", name, version]) if authorized() => {
            yank::set(registry, name, version, false).await
        }
        (&Method::POST, ["api", "v1", "unyank", _, _]) => Ok(reply::unauthorized("unyank")),
        (&Method::POST, ["api", "v1", "mirror"]) if registry.mirror.manual_enabled() => {
            Ok(if authorized() {
                refresh::reply_to(registry.mirror.request_manual())
            } else {
                reply::unauthorized("refresh the mirror")
            })
        }
        _ => Ok(reply::not_found()),
    }
}
