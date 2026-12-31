//! Accepting connections and serving each within its limits.

use std::convert::Infallible;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ccpm_http::ByteLimit;
use http_body_util::BodyExt;
use hyper::body::Body;
use hyper::header::{CONNECTION, EXPECT, HeaderValue};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, Version};
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_io_timeout::TimeoutStream;

use crate::connection::args::ConnectionArgs;
use crate::connection::constants::ACCEPT_RETRY_DELAY;
use crate::connection::error::ServeError;
use crate::connection::limits::Limits;
use crate::connection::lingering_stream::LingeringStream;
use crate::connection::request_body::RequestBody;
use crate::connection::stop_signal::StopSignal;

/// Serve the connections of `listener` through `answer` until asked to stop.
///
/// `publish_limit` sizes what is read away from an answered request.
///
/// # Errors
///
/// [`ServeError::Signal`] when the request to stop cannot be listened for.
pub async fn listen<H, F, B>(
    listener: TcpListener,
    args: &ConnectionArgs,
    publish_limit: ByteLimit,
    answer: H,
) -> Result<(), ServeError>
where
    H: Fn(Request<RequestBody>) -> F + Clone + Send + 'static,
    F: Future<Output = Response<B>> + Send + 'static,
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let limits = args.limits(publish_limit);
    let slots = limits
        .max_connections
        .map(|count| Arc::new(Semaphore::new(count)));
    let http = protocol(&limits);
    let graceful = GracefulShutdown::new();
    let mut stop = StopSignal::listen().map_err(ServeError::Signal)?;
    loop {
        // The slot is taken first: past the limit, clients wait to be accepted.
        let slot = tokio::select! {
            slot = slot_of(slots.as_ref()) => slot,
            () = stop.received() => break,
        };
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = stop.received() => break,
        };
        let stream = match accepted {
            Ok((stream, _)) => stream,
            Err(error) => {
                tracing::warn!(%error, "could not accept a connection");
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        serve_connection(&http, &graceful, stream, &limits, slot, answer.clone());
    }
    drop(listener);
    let under_way = graceful.count();
    tracing::info!(under_way, "asked to stop");
    if tokio::time::timeout(limits.stop_timeout, graceful.shutdown())
        .await
        .is_err()
    {
        tracing::warn!("stopping with requests still under way");
    }
    Ok(())
}

/// How every connection speaks HTTP.
fn protocol(limits: &Limits) -> http1::Builder {
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(limits.header_timeout)
        // A client may close its side once its request is sent.
        .half_close(true);
    if let Some(bytes) = limits.max_header_bytes {
        http.max_header_size(bytes);
    }
    if let Some(count) = limits.max_headers {
        http.max_headers(count);
    }
    http
}

/// A connection slot, once one is free; `None` when their number has no limit.
async fn slot_of(slots: Option<&Arc<Semaphore>>) -> Option<OwnedSemaphorePermit> {
    let slots = slots?;
    if slots.available_permits() == 0 {
        tracing::warn!("every connection slot is taken, further clients wait");
    }
    // The semaphore is never closed, so the wait ends only with a slot.
    Arc::clone(slots).acquire_owned().await.ok()
}

/// Whether the client of `request` waits to be asked before it sends a body.
fn holds_back_its_body(request: &Request<hyper::body::Incoming>) -> bool {
    request.version() > Version::HTTP_10
        && !request.body().is_end_stream()
        && request
            .headers()
            .get(EXPECT)
            .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"100-continue"))
}

/// Serve one connection on a task of its own; `slot` is held until the socket is closed.
fn serve_connection<H, F, B>(
    http: &http1::Builder,
    graceful: &GracefulShutdown,
    stream: TcpStream,
    limits: &Limits,
    slot: Option<OwnedSemaphorePermit>,
    answer: H,
) where
    H: Fn(Request<RequestBody>) -> F + Clone + Send + 'static,
    F: Future<Output = Response<B>> + Send + 'static,
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    if let Err(error) = stream.set_nodelay(true) {
        tracing::debug!(%error, "could not send answers without delay");
    }
    let stream = LingeringStream::new(stream, slot, limits.linger_time, limits.drain.bytes);
    let mut stream = TimeoutStream::new(stream);
    stream.set_write_timeout(limits.write_timeout);
    let (pace, drain) = (limits.pace, limits.drain);
    let service = service_fn(move |request: Request<hyper::body::Incoming>| {
        let held_back = Arc::new(AtomicBool::new(holds_back_its_body(&request)));
        let request =
            request.map(|body| RequestBody::new(body, Arc::clone(&held_back), pace, drain));
        let answered = answer(request);
        async move {
            let mut reply = answered.await;
            // An answer given without asking for the body leaves no request after it to read.
            if held_back.load(Ordering::Acquire) {
                reply
                    .headers_mut()
                    .insert(CONNECTION, HeaderValue::from_static("close"));
            }
            Ok::<_, Infallible>(reply.map(BodyExt::boxed_unsync))
        }
    });
    let connection = http.serve_connection(TokioIo::new(Box::pin(stream)), service);
    let connection = graceful.watch(connection);
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            // A connection closed for its silence is the ordinary end of an idle one.
            if error.is_timeout() {
                tracing::debug!(error = ?error, "closed a silent connection");
            } else {
                tracing::warn!(error = ?error, "connection failed");
            }
        }
    });
}
