//! The failure to install a log stream.

use tracing_subscriber::filter::ParseError;
use tracing_subscriber::util::TryInitError;

/// A failure setting up logging.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LoggingError {
    /// The log-filter directive string did not parse.
    #[error("invalid log directive {directives:?}")]
    Filter {
        /// The directive string that failed to parse.
        directives: String,
        /// The underlying parse failure.
        #[source]
        source: ParseError,
    },

    /// The process already has a log stream.
    #[error("installing the log stream")]
    Install(#[source] TryInitError),
}
