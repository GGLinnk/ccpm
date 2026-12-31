//! The rendering of log records.

use clap::ValueEnum;

/// How log records are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    /// Compact, human-readable lines.
    Human,
    /// One JSON object per record, for log aggregation.
    Json,
}
