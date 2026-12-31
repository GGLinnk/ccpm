//! Requests the host sends to a plugin.

use std::path::PathBuf;

use ccpm_backend::{CompileUnit, LinkSpec, PackageRequest};
use serde::{Deserialize, Serialize};

/// A single capability call from the host to a plugin.
///
/// Each variant maps to one method of the `ccpm-backend` capability traits or of `Toolchain`.
/// The plugin answers every request with a [`Response`](crate::Response).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Request {
    /// Request the plugin's toolchain description (the `Toolchain` surface).
    ToolchainInfo,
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
    /// Query whether a package is installed (`PackageBackend::installed`).
    Installed {
        /// The package name.
        name: String,
    },
    /// Ensure packages are installed (`PackageBackend::ensure_installed`).
    EnsureInstalled {
        /// The packages that must be present.
        packages: Vec<String>,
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
        /// The directory the object is written to.
        output_dir: PathBuf,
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
