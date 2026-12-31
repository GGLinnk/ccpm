//! The errors of the crate.

// The module is named apart from its folder, and its file after the type it holds.
#[path = "error.rs"]
mod crate_error;

pub use crate_error::{Error, Result};
