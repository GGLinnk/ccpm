//! Shared types and errors for ccpm.

mod define;
mod error;
mod file_name;
mod model;

pub use define::{define_token, feature_define, package_feature_define};
pub use error::{Error, Result, error_chain};
pub use file_name::{windows_device, windows_drops_the_end};
pub use model::{
    BackendKind, Language, LanguageStandard, PacmanVersion, PacmanVersionReq, Profile, Target,
    Version,
};
