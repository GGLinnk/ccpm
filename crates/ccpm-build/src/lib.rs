//! Backend-agnostic build-graph orchestration.
//!
//! The orchestrator resolves dependencies, builds the libraries, compiles, links and packages.
//! Compiles run in parallel and skip what is up to date.
//! Every compile, archive, link and packaging step is delegated to a backend trait object.

mod compile;
mod dependencies;
mod error;
mod fingerprint;
mod flags;
mod layout;
mod orchestrate;
mod sources;

pub use error::{Error, Result};
pub use layout::BuildLayout;
pub use orchestrate::{BuildReport, BuildRequest, build};
