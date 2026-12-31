//! Reading away the body of a request already answered.
//!
//! A client that sends all before it reads gets the answer only if the server takes what it sends.
//! What is left unread ends the connection, so that none of it is taken for the next request.

use http_body_util::BodyExt;
use hyper::body::Incoming;

use crate::connection::drain_limits::DrainLimits;
use crate::connection::error::DrainError;
use crate::connection::within::within;

/// Read `body` to its end within `limits`, or give it up.
pub(super) async fn drain(body: Incoming, limits: DrainLimits) {
    let read = read_away(body, limits);
    match within(limits.time, read).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::debug!(error = ?error, "gave up a body nothing wants"),
        Err(_) => tracing::debug!("gave up a body nothing wants, past its time limit"),
    }
}

/// Read every piece of `body`, up to the bound on bytes and on each silence.
async fn read_away(mut body: Incoming, limits: DrainLimits) -> Result<(), DrainError> {
    let mut read = 0_u64;
    loop {
        let frame = within(limits.idle, body.frame())
            .await
            .map_err(|_| DrainError::Stalled)?;
        let Some(frame) = frame else {
            return Ok(());
        };
        if let Some(data) = frame.map_err(DrainError::Broken)?.data_ref() {
            read = read.saturating_add(data.len() as u64);
            if read > limits.bytes {
                return Err(DrainError::TooLarge);
            }
        }
    }
}
