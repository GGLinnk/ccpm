//! The rendering of log records.

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// How log records are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LogFormat {
    /// Compact, human-readable lines.
    Human,
    /// One JSON object per record, for log aggregation.
    Json,
}
