//! Backend-agnostic build-graph orchestration.
//!
//! The orchestrator drives the Switch application build pipeline: resolve
//! dependencies, discover and source-merge inputs, compile in parallel with
//! incremental skipping, link, and package into an NRO. Every compile, link,
//! and packaging step is delegated to a backend trait object, so the
//! pipeline is the same regardless of which backend executes it.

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
