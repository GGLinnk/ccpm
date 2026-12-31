//! The `[package]` table.

use std::path::PathBuf;

use ccpm_core::{Language, Version};
use serde::{Deserialize, Serialize};

use crate::manifest::assets::Assets;
use crate::manifest::build_config::BuildConfig;
use crate::manifest::kind::PackageKind;
use crate::manifest::nacp::Nacp;

/// The `[package]` table: identity and build inputs of one package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Package {
    /// Package name.
    pub name: String,
    /// The directory of the workspace root, when it is not above this package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<PathBuf>,
    /// Package version.
    pub version: Version,
    /// Package authors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// Language the package's sources are written in.
    pub language: Language,
    /// Whether the package is an application or a library.
    pub kind: PackageKind,
    /// Free-form package description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Switch application metadata; relevant to application packages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nacp: Option<Nacp>,
    /// Icon and romfs inputs.
    #[serde(default)]
    pub assets: Assets,
    /// Source layout and compiler settings for application packages.
    #[serde(default)]
    pub build: BuildConfig,
}
