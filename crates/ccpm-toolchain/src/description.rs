//! A serializable snapshot of a toolchain.

use std::path::PathBuf;

use ccpm_core::Target;
use serde::{Deserialize, Serialize};

use crate::toolchain::Toolchain;

/// A captured, serializable snapshot of a [`Toolchain`].
///
/// A plugin answers the host's toolchain query with one description rather
/// than a round trip per accessor; the host caches it and uses it directly,
/// since `ToolchainDescription` itself implements [`Toolchain`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainDescription {
    /// The build target the toolchain produces artifacts for.
    pub target: Target,
    /// The C compiler executable.
    pub c_compiler: PathBuf,
    /// The C++ compiler executable.
    pub cxx_compiler: PathBuf,
    /// Flags applied to every translation unit.
    pub compile_flags: Vec<String>,
    /// Flags applied to every link.
    pub link_flags: Vec<String>,
    /// Preprocessor defines the target mandates.
    pub target_defines: Vec<String>,
    /// System include directories the toolchain provides.
    pub system_include_dirs: Vec<PathBuf>,
    /// System library directories the toolchain provides.
    pub system_library_dirs: Vec<PathBuf>,
    /// Libraries every artifact links against.
    pub default_libraries: Vec<String>,
}

impl ToolchainDescription {
    /// Capture a snapshot of any toolchain.
    pub fn capture(toolchain: &dyn Toolchain) -> Self {
        ToolchainDescription {
            target: toolchain.target(),
            c_compiler: toolchain.c_compiler(),
            cxx_compiler: toolchain.cxx_compiler(),
            compile_flags: toolchain.compile_flags(),
            link_flags: toolchain.link_flags(),
            target_defines: toolchain.target_defines(),
            system_include_dirs: toolchain.system_include_dirs(),
            system_library_dirs: toolchain.system_library_dirs(),
            default_libraries: toolchain.default_libraries(),
        }
    }
}

impl Toolchain for ToolchainDescription {
    fn target(&self) -> Target {
        self.target.clone()
    }

    fn c_compiler(&self) -> PathBuf {
        self.c_compiler.clone()
    }

    fn cxx_compiler(&self) -> PathBuf {
        self.cxx_compiler.clone()
    }

    fn compile_flags(&self) -> Vec<String> {
        self.compile_flags.clone()
    }

    fn link_flags(&self) -> Vec<String> {
        self.link_flags.clone()
    }

    fn target_defines(&self) -> Vec<String> {
        self.target_defines.clone()
    }

    fn system_include_dirs(&self) -> Vec<PathBuf> {
        self.system_include_dirs.clone()
    }

    fn system_library_dirs(&self) -> Vec<PathBuf> {
        self.system_library_dirs.clone()
    }

    fn default_libraries(&self) -> Vec<String> {
        self.default_libraries.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toolchain stub with a distinct value per accessor.
    struct StubToolchain;

    impl Toolchain for StubToolchain {
        fn target(&self) -> Target {
            Target::new("switch").unwrap()
        }
        fn c_compiler(&self) -> PathBuf {
            PathBuf::from("gcc")
        }
        fn cxx_compiler(&self) -> PathBuf {
            PathBuf::from("g++")
        }
        fn compile_flags(&self) -> Vec<String> {
            vec!["-O2".to_owned()]
        }
        fn link_flags(&self) -> Vec<String> {
            vec!["-s".to_owned()]
        }
        fn target_defines(&self) -> Vec<String> {
            vec!["__SWITCH__".to_owned()]
        }
        fn system_include_dirs(&self) -> Vec<PathBuf> {
            vec![PathBuf::from("/inc")]
        }
        fn system_library_dirs(&self) -> Vec<PathBuf> {
            vec![PathBuf::from("/lib")]
        }
        fn default_libraries(&self) -> Vec<String> {
            vec!["nx".to_owned()]
        }
    }

    #[test]
    fn a_captured_description_is_itself_an_equivalent_toolchain() {
        let captured = ToolchainDescription::capture(&StubToolchain);
        let toolchain: &dyn Toolchain = &captured;
        assert_eq!(toolchain.target(), Target::new("switch").unwrap());
        assert_eq!(toolchain.cxx_compiler(), PathBuf::from("g++"));
        assert_eq!(toolchain.compile_flags(), ["-O2"]);
        assert_eq!(toolchain.target_defines(), ["__SWITCH__"]);
        assert_eq!(toolchain.default_libraries(), ["nx"]);
    }

    #[test]
    fn round_trips_as_json() {
        let captured = ToolchainDescription::capture(&StubToolchain);
        let json = serde_json::to_string(&captured).unwrap();
        let read: ToolchainDescription = serde_json::from_str(&json).unwrap();
        assert_eq!(read, captured);
    }
}
