//! Waiting no longer than a limit that may be lifted.

use std::future::Future;
use std::time::Duration;

use tokio::time::error::Elapsed;

/// The output of `future`, unless `limit` passes first.
///
/// # Errors
///
/// [`Elapsed`] when there is a limit and it passed.
pub(super) async fn within<F: Future>(
    limit: Option<Duration>,
    future: F,
) -> Result<F::Output, Elapsed> {
    match limit {
        Some(limit) => tokio::time::timeout(limit, future).await,
        None => Ok(future.await),
    }
}
