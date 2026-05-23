//! Tracing subscriber setup for the registry server.

use clap::ValueEnum;
use tracing_subscriber::EnvFilter;

/// How log records are rendered on stderr.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LogFormat {
    /// Compact, human-readable lines.
    Human,
    /// One JSON object per record, for log aggregation.
    Json,
}

/// A failure setting up logging.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The log-filter directive string did not parse.
    #[error("invalid log directive {directives:?}")]
    Filter {
        /// The directive string that failed to parse.
        directives: String,
        /// The underlying parse failure.
        #[source]
        source: tracing_subscriber::filter::ParseError,
    },
}

/// Install the global tracing subscriber.
///
/// `directives` is an `EnvFilter` directive (a bare level such as `info`, or a
/// per-target directive such as `ccpkg=debug`). It is sourced from clap, the
/// sole env-var path, so `RUST_LOG` is deliberately never consulted.
pub fn init(directives: &str, format: LogFormat) -> Result<(), Error> {
    let filter = EnvFilter::builder()
        .parse(directives)
        .map_err(|source| Error::Filter {
            directives: directives.to_owned(),
            source,
        })?;
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);
    match format {
        LogFormat::Human => builder.init(),
        LogFormat::Json => builder.json().init(),
    }
    Ok(())
}
