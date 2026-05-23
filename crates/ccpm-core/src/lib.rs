//! Shared types and errors for ccpm.

mod error;
mod model;

pub use error::{Error, Result};
pub use model::{BackendKind, Language, PacmanVersion, PacmanVersionReq, Profile, Target, Version};
