//! Installation of the global tracing subscriber.

use std::io::{self, IsTerminal};

use tracing::{Level, Metadata};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::constants::WIRE_DUMP_TARGETS;
use crate::error::LoggingError;
use crate::log_format::LogFormat;

/// Install the log stream of this process on standard error.
///
/// `directives` is an `EnvFilter` directive, such as `info` or `ccpm_build=debug`.
/// It is the only filter: `RUST_LOG` is never consulted.
/// No directive enables the records that dump credentials.
///
/// # Errors
///
/// [`LoggingError`] when the directives do not parse or a stream is already installed.
pub fn init(directives: &str, format: LogFormat) -> Result<(), LoggingError> {
    install(directives, format, io::stderr, io::stderr().is_terminal())
}

/// Install the log stream of this process on `writer`, without terminal colors.
///
/// # Errors
///
/// Those of [`init`].
pub fn init_with_writer<W>(
    directives: &str,
    format: LogFormat,
    writer: W,
) -> Result<(), LoggingError>
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    install(directives, format, writer, false)
}

fn install<W>(
    directives: &str,
    format: LogFormat,
    writer: W,
    to_terminal: bool,
) -> Result<(), LoggingError>
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let filter =
        EnvFilter::builder()
            .parse(directives)
            .map_err(|source| LoggingError::Filter {
                directives: directives.to_owned(),
                source,
            })?;
    let registry = tracing_subscriber::registry()
        .with(filter)
        .with(filter_fn(carries_no_credential));
    let mut layer = tracing_subscriber::fmt::layer().with_writer(writer);
    // Colors are only turned off here: turning them on would override `NO_COLOR`.
    if !to_terminal {
        layer = layer.with_ansi(false);
    }
    match format {
        LogFormat::Human => registry.with(layer).try_init(),
        LogFormat::Json => registry.with(layer.json()).try_init(),
    }
    .map_err(LoggingError::Install)
}

/// Whether records of this kind can be written without writing a credential.
fn carries_no_credential(metadata: &Metadata<'_>) -> bool {
    *metadata.level() != Level::TRACE
        || !WIRE_DUMP_TARGETS
            .iter()
            .any(|target| metadata.target().starts_with(target))
}
