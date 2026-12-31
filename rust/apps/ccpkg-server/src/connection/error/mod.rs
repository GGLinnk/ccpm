//! The errors of the connection layer.

mod body_error;
mod drain_error;
mod serve_error;

pub use body_error::BodyError;
pub(super) use drain_error::DrainError;
pub use serve_error::ServeError;
