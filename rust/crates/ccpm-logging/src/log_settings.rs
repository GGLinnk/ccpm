//! What a process filters and renders its log records with.

use serde::{Deserialize, Serialize};

use crate::constants::DEFAULT_LOG_FILTER;
use crate::log_format::LogFormat;

/// What a process filters and renders its log records with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogSettings {
    /// An `EnvFilter` directive, such as `info` or `ccpm_build=debug`.
    pub filter: String,
    /// How records are rendered.
    pub format: LogFormat,
}

impl Default for LogSettings {
    fn default() -> Self {
        LogSettings {
            filter: DEFAULT_LOG_FILTER.to_owned(),
            format: LogFormat::Human,
        }
    }
}
