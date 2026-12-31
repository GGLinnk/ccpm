//! The body of a request, which no route can leave on its connection.

use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::body::{Body, Incoming};
use tokio::runtime::Handle;
use tracing::Instrument;

use crate::connection::drain::drain;
use crate::connection::drain_limits::DrainLimits;
use crate::connection::error::BodyError;
use crate::connection::pace::Pace;
use crate::connection::pace_limits::PaceLimits;

/// A request body, held to its pace while read and read away when dropped unread.
pub struct RequestBody {
    incoming: Option<Incoming>,
    /// Whether the client waits to be asked before it sends.
    waits: bool,
    limits: PaceLimits,
    /// Set once the body is asked for.
    pace: Option<Pace>,
    drain: DrainLimits,
}

impl RequestBody {
    /// Wrap the body of a request; `waits` when it came with `Expect: 100-continue`.
    pub(super) fn new(
        incoming: Incoming,
        waits: bool,
        limits: PaceLimits,
        drain: DrainLimits,
    ) -> Self {
        RequestBody {
            incoming: Some(incoming),
            waits,
            limits,
            pace: None,
            drain,
        }
    }

    /// The length the request declares, when it declares one.
    pub fn declared_length(&self) -> Option<u64> {
        self.incoming.as_ref()?.size_hint().exact()
    }

    /// The next piece of the body, `None` at its end.
    ///
    /// # Errors
    ///
    /// A [`BodyError`]; a body that is late is given up, which ends the connection after the answer.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, BodyError> {
        let limits = self.limits;
        let pace = self.pace.get_or_insert_with(|| Pace::start(limits));
        loop {
            let Some(incoming) = self.incoming.as_mut() else {
                return Ok(None);
            };
            let frame = match pace.deadline() {
                Some((due, late)) => match tokio::time::timeout_at(due, incoming.frame()).await {
                    Ok(frame) => frame,
                    Err(_) => {
                        self.incoming = None;
                        return Err(late);
                    }
                },
                None => incoming.frame().await,
            };
            let Some(frame) = frame else {
                return Ok(None);
            };
            // Trailers carry nothing the registry reads.
            if let Ok(data) = frame.map_err(BodyError::Broken)?.into_data() {
                pace.count(data.len());
                return Ok(Some(data));
            }
        }
    }
}

impl Drop for RequestBody {
    fn drop(&mut self) {
        // Reading a body its client still holds back would ask for it, after the answer.
        let held_back = self.waits && self.pace.is_none();
        if let Some(incoming) = self.incoming.take()
            && !held_back
            && !incoming.is_end_stream()
            // None only while the process stops, which closes the connection anyway.
            && let Ok(runtime) = Handle::try_current()
        {
            runtime.spawn(drain(incoming, self.drain).in_current_span());
        }
    }
}
