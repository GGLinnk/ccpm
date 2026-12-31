//! Shared types and errors for ccpm.

mod error;
mod model;

pub use error::{Error, Result, error_chain};
pub use model::{
    BackendKind, Language, LanguageStandard, PacmanVersion, PacmanVersionReq, Profile, Target,
    Version,
};
