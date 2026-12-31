//! The log stream of the ccpm executables.
//!
//! Records go to standard error, so standard output keeps results and protocol frames only.
//! Each executable takes its filter and format from its own arguments.

#![forbid(unsafe_code)]

mod constants;
mod error;
mod log_format;
mod subscriber;

pub use error::LoggingError;
pub use log_format::LogFormat;
pub use subscriber::{init, init_with_writer};
