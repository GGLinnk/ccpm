//! The errors of the crate.

mod chain;

// The module is named apart from its folder, and its file after the type it holds.
#[path = "error.rs"]
mod crate_error;

pub use chain::error_chain;
pub use crate_error::{Error, Result};
