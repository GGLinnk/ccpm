//! Pure-Rust pacman repository client.
//!
//! Fetches repository sync databases over HTTPS, resolves package and group
//! dependency closures, and downloads, verifies, and extracts packages into a
//! prefix directory. No `dkp-pacman`, no system pacman, no C bindings beyond
//! what the upstream ALPM crates pull in for descriptor parsing.

mod client;
mod db;
mod error;
mod http;
mod install;
mod prefix;
mod repository;
mod resolve;

pub use client::PacmanClient;
pub use db::{PackageDesc, SyncDb};
pub use error::{Error, Result};
pub use install::{InstallLedger, InstallResult, InstalledPackage};
pub use prefix::InstallPrefix;
pub use repository::Repository;
pub use resolve::{ResolutionPlan, ResolveRequest, ResolvedPackage};
