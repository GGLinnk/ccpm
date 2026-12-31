//! Translating plugin requests into native-backend calls.

use ccpm_backend::BuiltFile;
use ccpm_core::error_chain;
use ccpm_plugin_protocol::{RemoteError, Reply, Request, Response};
use ccpm_toolchain::ToolchainDescription;

use crate::dispatch::{Capabilities, ToolchainCapabilities};
use crate::targets::provided_targets;

/// Answer one request by calling the matching capability.
pub(crate) fn dispatch(request: &Request, capabilities: &Capabilities<'_>) -> Response {
    match request {
        Request::RefreshIndexes => done(capabilities.package.refresh_indexes()),
        Request::Search { query } => capabilities
            .package
            .search(query)
            .map(Reply::Packages)
            .map_err(remote_error),
        Request::ResolvedMeta { name } => capabilities
            .package
            .resolved_meta(name)
            .map(Reply::ResolvedMeta)
            .map_err(remote_error),
        Request::Installed { name } => capabilities
            .package
            .installed(name)
            .map(Reply::Installed)
            .map_err(remote_error),
        Request::EnsureInstalled { packages } => {
            done(capabilities.package.ensure_installed(packages))
        }
        Request::Install { packages } => done(capabilities.package.install(packages)),
        Request::ToolchainInfo { target } => {
            let provided = provided_targets();
            if !provided.contains(target) {
                return Err(RemoteError::TargetUnsupported {
                    target: target.clone(),
                    provided,
                });
            }
            let toolchain = require_toolchain(capabilities)?;
            Ok(Reply::Toolchain(ToolchainDescription::capture(
                toolchain.toolchain,
            )))
        }
        Request::Compile { unit } => built(require_toolchain(capabilities)?.build.compile(unit)),
        Request::Archive { objects, output } => built(
            require_toolchain(capabilities)?
                .build
                .archive(objects, output),
        ),
        Request::Link { objects, spec } => {
            built(require_toolchain(capabilities)?.build.link(objects, spec))
        }
        Request::EmbedData { data_file, object } => built(
            require_toolchain(capabilities)?
                .build
                .embed_data(data_file, object),
        ),
        Request::Package { request } => {
            built(require_toolchain(capabilities)?.packaging.package(request))
        }
        Request::Deploy { artifact, host } => done(
            require_toolchain(capabilities)?
                .debug
                .deploy(artifact, host.as_deref()),
        ),
        Request::AttachGdb { artifact } => {
            done(require_toolchain(capabilities)?.debug.attach_gdb(artifact))
        }
        // A later protocol version may carry requests this plugin predates.
        _ => Err(RemoteError::failed(
            "the plugin does not support this request",
        )),
    }
}

/// Borrow the toolchain capabilities, or report that none is installed.
fn require_toolchain<'a>(
    capabilities: &'a Capabilities<'_>,
) -> core::result::Result<&'a ToolchainCapabilities<'a>, RemoteError> {
    capabilities
        .toolchain
        .as_ref()
        .ok_or(RemoteError::ToolchainNotInstalled)
}

/// Map a no-value backend result onto a reply.
fn done(result: ccpm_backend::Result<()>) -> Response {
    result.map(|()| Reply::Done).map_err(remote_error)
}

/// Map the result of making a file onto a reply.
fn built(result: ccpm_backend::Result<BuiltFile>) -> Response {
    result.map(Reply::Built).map_err(remote_error)
}

/// Convert a backend error into the structured wire error type.
fn remote_error(error: ccpm_backend::Error) -> RemoteError {
    match error {
        ccpm_backend::Error::ToolchainNotInstalled => RemoteError::ToolchainNotInstalled,
        ccpm_backend::Error::MissingPackages {
            packages,
            install_command,
        } => RemoteError::MissingPackages {
            packages,
            install_command,
        },
        ccpm_backend::Error::ToolFailed {
            tool,
            exit_code,
            stderr,
        } => RemoteError::ToolFailed {
            tool,
            exit_code,
            stderr,
        },
        other => RemoteError::Failed {
            message: error_chain(&other),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use ccpm_backend::{
        BuildBackend, CompileLanguage, CompileUnit, DebugBackend, Diagnostic, Error, LinkSpec,
        PackageBackend, PackageMeta, PackageRequest, PackagingBackend, PinnedPackage,
        Result as BackendResult,
    };
    use ccpm_core::{BackendKind, Target};
    use ccpm_toolchain::Toolchain;

    use super::*;

    /// A capability stub implementing every backend trait with canned answers.
    struct Stub;

    impl Toolchain for Stub {
        fn target(&self) -> Target {
            Target::new("switch").unwrap()
        }
        fn c_compiler(&self) -> PathBuf {
            PathBuf::from("cc")
        }
        fn cxx_compiler(&self) -> PathBuf {
            PathBuf::from("c++")
        }
        fn compile_flags(&self) -> Vec<String> {
            Vec::new()
        }
        fn link_flags(&self) -> Vec<String> {
            Vec::new()
        }
        fn target_defines(&self) -> Vec<String> {
            Vec::new()
        }
        fn system_include_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn system_library_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn default_libraries(&self) -> Vec<String> {
            Vec::new()
        }
    }

    impl PackageBackend for Stub {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn refresh_indexes(&self) -> BackendResult<()> {
            Err(Error::Plugin {
                message: "the index is offline".to_owned(),
            })
        }
        fn search(&self, _query: &str) -> BackendResult<Vec<PackageMeta>> {
            Ok(Vec::new())
        }
        fn resolved_meta(&self, _name: &str) -> BackendResult<Option<PackageMeta>> {
            Ok(None)
        }
        fn installed(&self, name: &str) -> BackendResult<Option<PinnedPackage>> {
            Ok((name == "present").then(installed_copy))
        }
        fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
            Ok(())
        }
        fn install(&self, packages: &[PinnedPackage]) -> BackendResult<()> {
            if packages == [installed_copy()] {
                return Ok(());
            }
            Err(Error::MissingPackages {
                packages: packages
                    .iter()
                    .map(|package| package.name.clone())
                    .collect(),
                install_command: String::new(),
            })
        }
    }

    impl BuildBackend for Stub {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn compile(&self, unit: &CompileUnit) -> BackendResult<BuiltFile> {
            Ok(BuiltFile {
                path: unit.object.clone(),
                diagnostics: vec![warning()],
            })
        }
        fn archive(&self, _objects: &[PathBuf], output: &Path) -> BackendResult<BuiltFile> {
            Ok(BuiltFile::silent(output))
        }
        fn link(&self, _objects: &[PathBuf], spec: &LinkSpec) -> BackendResult<BuiltFile> {
            Ok(BuiltFile::silent(&spec.output))
        }
        fn embed_data(&self, _data_file: &Path, object: &Path) -> BackendResult<BuiltFile> {
            Ok(BuiltFile::silent(object))
        }
    }

    impl PackagingBackend for Stub {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn package(&self, request: &PackageRequest) -> BackendResult<BuiltFile> {
            Ok(BuiltFile::silent(
                request.output_dir.join(&request.package_name),
            ))
        }
    }

    impl DebugBackend for Stub {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn deploy(&self, _nro: &Path, _host: Option<&str>) -> BackendResult<()> {
            Ok(())
        }
        fn attach_gdb(&self, _nro: &Path) -> BackendResult<()> {
            Ok(())
        }
    }

    /// What the stub compiler reports on every unit.
    fn warning() -> Diagnostic {
        Diagnostic {
            tool: "cc".to_owned(),
            text: "main.c:1: warning: unused variable".to_owned(),
        }
    }

    /// Capabilities with the toolchain present.
    fn capabilities() -> Capabilities<'static> {
        Capabilities {
            package: &Stub,
            toolchain: Some(ToolchainCapabilities {
                toolchain: &Stub,
                build: &Stub,
                packaging: &Stub,
                debug: &Stub,
            }),
        }
    }

    /// Capabilities with no toolchain installed.
    fn capabilities_without_toolchain() -> Capabilities<'static> {
        Capabilities {
            package: &Stub,
            toolchain: None,
        }
    }

    /// The package the stub has installed.
    fn installed_copy() -> PinnedPackage {
        PinnedPackage {
            name: "present".to_owned(),
            version: "1.0.0-1".to_owned(),
            checksum: None,
        }
    }

    /// The toolchain query for a target.
    fn toolchain_of(target: &str) -> Request {
        Request::ToolchainInfo {
            target: Target::new(target).unwrap(),
        }
    }

    #[test]
    fn a_toolchain_is_not_described_for_a_target_the_plugin_does_not_provide() {
        let response = dispatch(&toolchain_of("3ds"), &capabilities());

        assert!(
            matches!(
                &response,
                Err(RemoteError::TargetUnsupported { target, .. }) if target.as_str() == "3ds"
            ),
            "{response:?}"
        );
    }

    #[test]
    fn toolchain_info_returns_the_captured_toolchain() {
        let reply = dispatch(&toolchain_of("switch"), &capabilities()).unwrap();
        match reply {
            Reply::Toolchain(description) => {
                assert_eq!(description.target, Target::new("switch").unwrap());
            }
            other => panic!("expected a toolchain reply, got {other:?}"),
        }
    }

    #[test]
    fn an_installed_query_is_answered_by_the_package_backend() {
        let present = dispatch(
            &Request::Installed {
                name: "present".to_owned(),
            },
            &capabilities(),
        );
        assert_eq!(present, Ok(Reply::Installed(Some(installed_copy()))));
    }

    #[test]
    fn an_exact_install_is_made_by_the_package_backend_without_a_toolchain() {
        let made = dispatch(
            &Request::Install {
                packages: vec![installed_copy()],
            },
            &capabilities_without_toolchain(),
        );
        assert_eq!(made, Ok(Reply::Done));
    }

    #[test]
    fn a_backend_error_becomes_a_remote_error() {
        let response = dispatch(&Request::RefreshIndexes, &capabilities());
        assert!(matches!(
            response,
            Err(RemoteError::Failed { message }) if message.contains("offline"),
        ));
    }

    /// A build backend keeping what it was asked to archive.
    #[derive(Default)]
    struct RecordingArchiver {
        request: Mutex<Option<(Vec<PathBuf>, PathBuf)>>,
    }

    impl BuildBackend for RecordingArchiver {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn compile(&self, unit: &CompileUnit) -> BackendResult<BuiltFile> {
            Stub.compile(unit)
        }
        fn archive(&self, objects: &[PathBuf], output: &Path) -> BackendResult<BuiltFile> {
            *self.request.lock().unwrap() = Some((objects.to_vec(), output.to_path_buf()));
            Ok(BuiltFile::silent(output))
        }
        fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> BackendResult<BuiltFile> {
            Stub.link(objects, spec)
        }
        fn embed_data(&self, data_file: &Path, object: &Path) -> BackendResult<BuiltFile> {
            Stub.embed_data(data_file, object)
        }
    }

    #[test]
    fn an_archive_request_reaches_the_build_backend_whole() {
        let archiver = RecordingArchiver::default();
        let capabilities = Capabilities {
            package: &Stub,
            toolchain: Some(ToolchainCapabilities {
                toolchain: &Stub,
                build: &archiver,
                packaging: &Stub,
                debug: &Stub,
            }),
        };
        let objects = vec![PathBuf::from("a.o"), PathBuf::from("b.o")];
        let request = Request::Archive {
            objects: objects.clone(),
            output: PathBuf::from("libfoo.a"),
        };

        let response = dispatch(&request, &capabilities);

        assert_eq!(response, Ok(Reply::Built(BuiltFile::silent("libfoo.a"))));
        assert_eq!(
            archiver.request.into_inner().unwrap(),
            Some((objects, PathBuf::from("libfoo.a"))),
        );
    }

    #[test]
    fn an_embed_request_names_the_object_the_backend_produces() {
        let request = Request::EmbedData {
            data_file: PathBuf::from("data/blob.bin"),
            object: PathBuf::from("obj/blob.o"),
        };

        let response = dispatch(&request, &capabilities());

        assert_eq!(response, Ok(Reply::Built(BuiltFile::silent("obj/blob.o"))));
    }

    #[test]
    fn a_compile_reply_carries_what_the_compiler_reported() {
        let request = Request::Compile {
            unit: CompileUnit {
                source: PathBuf::from("main.c"),
                object: PathBuf::from("main.o"),
                language: CompileLanguage::C,
                include_dirs: Vec::new(),
                defines: Vec::new(),
                flags: Vec::new(),
            },
        };

        let response = dispatch(&request, &capabilities());

        assert_eq!(
            response,
            Ok(Reply::Built(BuiltFile {
                path: PathBuf::from("main.o"),
                diagnostics: vec![warning()],
            })),
        );
    }

    #[test]
    fn package_requests_work_without_a_toolchain() {
        let response = dispatch(
            &Request::Installed {
                name: "present".to_owned(),
            },
            &capabilities_without_toolchain(),
        );
        assert_eq!(response, Ok(Reply::Installed(Some(installed_copy()))));
    }

    #[test]
    fn build_requests_fail_clearly_without_a_toolchain() {
        let response = dispatch(&toolchain_of("switch"), &capabilities_without_toolchain());
        assert_eq!(response, Err(RemoteError::ToolchainNotInstalled));
    }
}
