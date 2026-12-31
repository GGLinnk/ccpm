//! Periodic and on-demand mirror refresh.
//!
//! A background worker thread refreshes the devkitPro mirror once a week.
//! In manual mode it also refreshes on demand, at most once an hour.
//! One worker serves both, so a refresh never runs twice at once.
//! The storage write lock serializes its index writes with the publishes over HTTP.

mod constants;
mod error;
mod manual_outcome;
mod mirror_service;

pub use manual_outcome::ManualOutcome;
pub use mirror_service::MirrorService;
