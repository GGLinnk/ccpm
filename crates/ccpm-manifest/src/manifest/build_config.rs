//! The `[package.build]` table.

use std::path::PathBuf;

use ccpm_core::LanguageStandard;
use serde::{Deserialize, Serialize};

/// Source layout and compiler settings for an application package.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct BuildConfig {
    /// Directories scanned for compilable source files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<PathBuf>,
    /// Directories added to the compiler include path.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<PathBuf>,
    /// Directories of raw data files embedded via bin2s.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<PathBuf>,
    /// C++ standard applied to C++ translation units as `-std=<value>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cxx_std: Option<LanguageStandard>,
    /// C standard applied to C translation units as `-std=<value>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_std: Option<LanguageStandard>,
    /// Preprocessor defines passed as `-D<value>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defines: Vec<String>,
    /// Extra flags appended to the C++ compiler command line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cxxflags: Vec<String>,
}
