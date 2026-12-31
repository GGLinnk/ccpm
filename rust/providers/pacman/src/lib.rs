//! Pure-Rust pacman repository client.
//!
//! Fetches repository sync databases over HTTPS, resolves package and group
//! dependency closures, and downloads, verifies, and extracts packages into a
//! prefix directory, without `dkp-pacman`, a system pacman or any C code.

mod client;
mod db;
mod decompress;
mod error;
mod install;
mod prefix;
mod repository;
mod resolve;

pub use client::PacmanClient;
pub use db::{PackageDesc, SyncDb};
pub use decompress::DecompressError;
pub use error::{Error, Result};
pub use install::{InstallLedger, InstallResult, InstalledPackage};
pub use prefix::InstallPrefix;
pub use repository::Repository;
pub use resolve::{ResolutionPlan, ResolveRequest, ResolvedPackage};
