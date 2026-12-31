//! The errors of the crate.

// The module is named apart from its folder, and its file after the type it holds.
#[path = "error.rs"]
mod crate_error;
mod stated_requirement;

pub use crate_error::{Error, Result};
pub use stated_requirement::StatedRequirement;
