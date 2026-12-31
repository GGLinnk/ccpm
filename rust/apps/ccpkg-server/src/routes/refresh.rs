//! The answer of the manual mirror-refresh route.

use hyper::StatusCode;

use crate::routes::constants::SECONDS_PER_MINUTE;
use crate::routes::reply::{self, Reply};
use crate::schedule::ManualOutcome;

/// The answer to what became of a request to refresh the mirror.
pub(super) fn reply_to(outcome: ManualOutcome) -> Reply {
    match outcome {
        ManualOutcome::Scheduled => reply::text(StatusCode::ACCEPTED, "mirror refresh scheduled"),
        ManualOutcome::AlreadyRunning => reply::text(
            StatusCode::CONFLICT,
            "a mirror refresh is already in progress",
        ),
        ManualOutcome::WorkerStopped => {
            tracing::error!("the mirror worker has stopped");
            reply::text(
                StatusCode::SERVICE_UNAVAILABLE,
                "the mirror refresh is unavailable",
            )
        }
        ManualOutcome::TooSoon { retry_after } => {
            let minutes = retry_after.as_secs().div_ceil(SECONDS_PER_MINUTE);
            reply::text(
                StatusCode::TOO_MANY_REQUESTS,
                format!(
                    "manual refresh is limited to once an hour; try again in {minutes} minute(s)"
                ),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn answers_each_outcome_with_its_own_status() {
        let too_soon = ManualOutcome::TooSoon {
            retry_after: Duration::from_secs(61),
        };
        for (outcome, status) in [
            (ManualOutcome::Scheduled, StatusCode::ACCEPTED),
            (ManualOutcome::AlreadyRunning, StatusCode::CONFLICT),
            (
                ManualOutcome::WorkerStopped,
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (too_soon, StatusCode::TOO_MANY_REQUESTS),
        ] {
            assert_eq!(reply_to(outcome).status(), status);
        }
    }
}
