//! Core domain model: descriptor types shared across ccpm crates.

mod backend;
mod language;
mod language_standard;
mod pacman;
mod profile;
mod target;
mod version;

pub use backend::BackendKind;
pub use language::Language;
pub use language_standard::LanguageStandard;
pub use pacman::{PacmanVersion, PacmanVersionReq};
pub use profile::Profile;
pub use target::Target;
pub use version::Version;
