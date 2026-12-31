//! Requests the host sends to a plugin.

use std::path::PathBuf;

use ccpm_backend::{CompileUnit, LinkSpec, PackageRequest, PinnedPackage};
use ccpm_core::Target;
use serde::{Deserialize, Serialize};

use crate::capability::Capability;

/// A single capability call from the host to a plugin.
///
/// Each variant maps to one method of the `ccpm-backend` capability traits or of `Toolchain`.
/// The plugin answers every request with a [`Response`](crate::Response).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Request {
    /// Request the description of the toolchain building for a target (the `Toolchain` surface).
    ToolchainInfo {
        /// The target to build for, one the plugin declares.
        target: Target,
    },
    /// Refresh the package indexes (`PackageBackend::refresh_indexes`).
    RefreshIndexes,
    /// Search the indexes (`PackageBackend::search`).
    Search {
        /// The search query.
        query: String,
    },
    /// Resolve a package's metadata (`PackageBackend::resolved_meta`).
    ResolvedMeta {
        /// The exact package name.
        name: String,
    },
    /// Query the installed copy of a package (`PackageBackend::installed`).
    Installed {
        /// The package name.
        name: String,
    },
    /// Ensure packages are installed (`PackageBackend::ensure_installed`).
    EnsureInstalled {
        /// The packages that must be present.
        packages: Vec<String>,
    },
    /// Install exact versions of packages (`PackageBackend::install`).
    Install {
        /// The packages to install.
        packages: Vec<PinnedPackage>,
    },
    /// Compile one translation unit (`BuildBackend::compile`).
    Compile {
        /// The unit to compile.
        unit: CompileUnit,
    },
    /// Archive object files into a static library (`BuildBackend::archive`).
    Archive {
        /// The object files to archive.
        objects: Vec<PathBuf>,
        /// The static-library path to produce.
        output: PathBuf,
    },
    /// Link object files into an executable (`BuildBackend::link`).
    Link {
        /// The object files to link.
        objects: Vec<PathBuf>,
        /// The link specification.
        spec: LinkSpec,
    },
    /// Embed a raw data file as an object (`BuildBackend::embed_data`).
    EmbedData {
        /// The data file to embed.
        data_file: PathBuf,
        /// The object to produce.
        object: PathBuf,
    },
    /// Package a linked executable (`PackagingBackend::package`).
    Package {
        /// The packaging request.
        request: PackageRequest,
    },
    /// Deploy an artifact to a device (`DebugBackend::deploy`).
    Deploy {
        /// The artifact to deploy.
        artifact: PathBuf,
        /// The device host address, when one is given.
        host: Option<String>,
    },
    /// Attach a debugger to a deployed artifact (`DebugBackend::attach_gdb`).
    AttachGdb {
        /// The deployed artifact.
        artifact: PathBuf,
    },
}

impl Request {
    /// The capability a plugin declares in order to be sent this request.
    ///
    /// The toolchain query belongs to none: the targets a plugin declares decide it.
    pub fn capability(&self) -> Option<Capability> {
        match self {
            Request::ToolchainInfo { .. } => None,
            Request::RefreshIndexes
            | Request::Search { .. }
            | Request::ResolvedMeta { .. }
            | Request::Installed { .. }
            | Request::EnsureInstalled { .. }
            | Request::Install { .. } => Some(Capability::Package),
            Request::Compile { .. }
            | Request::Archive { .. }
            | Request::Link { .. }
            | Request::EmbedData { .. } => Some(Capability::Build),
            Request::Package { .. } => Some(Capability::Packaging),
            Request::Deploy { .. } | Request::AttachGdb { .. } => Some(Capability::Debug),
        }
    }
}

#[cfg(test)]
mod tests {
    use ccpm_backend::{CompileLanguage, CompileUnit, LinkSpec};

    use super::*;
    use crate::frame::{read_message, write_message};

    #[test]
    fn a_compile_request_survives_a_frame_round_trip() {
        let request = Request::Compile {
            unit: CompileUnit {
                source: PathBuf::from("src/main.cpp"),
                object: PathBuf::from("target/main.o"),
                language: CompileLanguage::Cpp,
                include_dirs: vec![PathBuf::from("include")],
                defines: vec!["__SWITCH__".to_owned()],
                flags: vec!["-O2".to_owned()],
            },
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &request).unwrap();

        let mut cursor = buffer.as_slice();
        let read: Request = read_message(&mut cursor).unwrap();
        assert_eq!(read, request);
    }

    #[test]
    fn an_archive_request_survives_a_frame_round_trip() {
        let request = Request::Archive {
            objects: vec![PathBuf::from("target/a.o"), PathBuf::from("target/b.o")],
            output: PathBuf::from("target/libfoo.a"),
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &request).unwrap();

        let mut cursor = buffer.as_slice();
        assert_eq!(read_message::<_, Request>(&mut cursor).unwrap(), request);
    }

    #[test]
    fn a_link_without_archives_omits_the_field_and_reads_back_empty() {
        let spec = LinkSpec {
            output: PathBuf::from("app.elf"),
            library_dirs: Vec::new(),
            libraries: Vec::new(),
            archives: Vec::new(),
            flags: Vec::new(),
            link_with_cxx: false,
        };

        let json = serde_json::to_string(&spec).unwrap();

        assert!(!json.contains("archives"), "{json}");
        assert_eq!(serde_json::from_str::<LinkSpec>(&json).unwrap(), spec);
    }

    #[test]
    fn a_fieldless_request_round_trips() {
        let request = Request::RefreshIndexes;
        let mut buffer = Vec::new();
        write_message(&mut buffer, &request).unwrap();

        let mut cursor = buffer.as_slice();
        assert_eq!(read_message::<_, Request>(&mut cursor).unwrap(), request);
    }
}
