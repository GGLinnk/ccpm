//! Running the storage work of a request off the threads serving connections.

use crate::error::{Error, Result};

/// Run `work` on the blocking pool, its log records in the span of the caller.
///
/// # Errors
///
/// The error of `work`, or [`Error::Task`] when it panicked.
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let span = tracing::Span::current();
    tokio::task::spawn_blocking(move || span.in_scope(work))
        .await
        .map_err(Error::Task)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn work_that_panics_is_an_error_of_its_request() {
        let outcome: Result<()> = blocking(|| panic!("work failing where it cannot go on")).await;

        assert!(matches!(outcome, Err(Error::Task(_))), "{outcome:?}");
    }
}
