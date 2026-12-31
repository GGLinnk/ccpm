//! The subprocess-backed implementation of the ccpm backend capabilities.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use ccpm_backend::{
    BuildBackend, CompileUnit, DebugBackend, LinkSpec, PackageBackend, PackageMeta, PackageRequest,
    PackagingBackend,
};
use ccpm_core::BackendKind;
use ccpm_plugin_protocol::{Reply, Request};
use ccpm_toolchain::ToolchainDescription;

use crate::connection::PluginConnection;
use crate::error::{Error, Result};

/// A backend served by a plugin running as a child process.
///
/// One `ProcessBackend` speaks to one plugin process; cloning it shares that
/// process, so the same handle satisfies every capability trait in a
/// `BackendSet`. Calls are serialized through the connection.
#[derive(Clone)]
pub struct ProcessBackend {
    inner: Arc<Inner>,
}

/// The shared state behind a [`ProcessBackend`] and its clones.
struct Inner {
    connection: Mutex<PluginConnection>,
    backend: BackendKind,
    toolchain: Option<ToolchainDescription>,
    process: Mutex<Option<Child>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        // Closing the connection sends EOF to the plugin; reap the process so
        // a finished plugin does not linger.
        if let Ok(mut process) = self.process.lock()
            && let Some(mut child) = process.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl ProcessBackend {
    /// Spawn a plugin executable and complete the handshake.
    pub fn spawn(executable: &Path, backend: BackendKind) -> Result<Self> {
        let mut child = Command::new(executable)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|source| Error::Spawn {
                executable: executable.to_path_buf(),
                source,
            })?;
        let stdin = child
            .stdin
            .take()
            .expect("the child was spawned with piped stdin");
        let stdout = child
            .stdout
            .take()
            .expect("the child was spawned with piped stdout");
        let connection = PluginConnection::new(Box::new(stdin), Box::new(stdout));
        Self::connect(connection, backend, Some(child))
    }

    /// Complete the handshake over a connection and cache the toolchain.
    pub(crate) fn connect(
        mut connection: PluginConnection,
        backend: BackendKind,
        process: Option<Child>,
    ) -> Result<Self> {
        connection.handshake()?;
        let toolchain = match connection.call(&Request::ToolchainInfo) {
            Ok(Reply::Toolchain(description)) => Some(description),
            Ok(other) => {
                return Err(Error::Handshake {
                    reason: format!("expected a toolchain description, got {other:?}"),
                });
            }
            // The plugin has no toolchain installed yet; it can still serve
            // package operations, so the connection stays usable.
            Err(_) => None,
        };
        Ok(ProcessBackend {
            inner: Arc::new(Inner {
                connection: Mutex::new(connection),
                backend,
                toolchain,
                process: Mutex::new(process),
            }),
        })
    }

    /// The toolchain description the plugin reported at connection time.
    ///
    /// `None` when the plugin has no toolchain installed yet.
    pub fn toolchain(&self) -> Option<ToolchainDescription> {
        self.inner.toolchain.clone()
    }

    /// Send one request over the shared connection.
    fn call(&self, request: Request) -> ccpm_backend::Result<Reply> {
        self.inner
            .connection
            .lock()
            .expect("the plugin connection mutex is not poisoned")
            .call(&request)
    }
}

/// Extract an artifact path from a reply, or report a protocol violation.
fn expect_artifact(reply: Reply) -> ccpm_backend::Result<PathBuf> {
    match reply {
        Reply::Artifact(path) => Ok(path),
        other => Err(unexpected(other)),
    }
}

/// Confirm a no-value reply, or report a protocol violation.
fn expect_done(reply: Reply) -> ccpm_backend::Result<()> {
    match reply {
        Reply::Done => Ok(()),
        other => Err(unexpected(other)),
    }
}

/// Build the error for a reply that does not match the request.
fn unexpected(reply: Reply) -> ccpm_backend::Error {
    ccpm_backend::Error::Plugin {
        message: format!("plugin returned an unexpected reply: {reply:?}"),
    }
}

impl PackageBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn refresh_indexes(&self) -> ccpm_backend::Result<()> {
        expect_done(self.call(Request::RefreshIndexes)?)
    }

    fn search(&self, query: &str) -> ccpm_backend::Result<Vec<PackageMeta>> {
        match self.call(Request::Search {
            query: query.to_owned(),
        })? {
            Reply::Packages(packages) => Ok(packages),
            other => Err(unexpected(other)),
        }
    }

    fn resolved_meta(&self, name: &str) -> ccpm_backend::Result<Option<PackageMeta>> {
        match self.call(Request::ResolvedMeta {
            name: name.to_owned(),
        })? {
            Reply::ResolvedMeta(meta) => Ok(meta),
            other => Err(unexpected(other)),
        }
    }

    fn installed(&self, name: &str) -> ccpm_backend::Result<bool> {
        match self.call(Request::Installed {
            name: name.to_owned(),
        })? {
            Reply::Installed(installed) => Ok(installed),
            other => Err(unexpected(other)),
        }
    }

    fn ensure_installed(&self, packages: &[String]) -> ccpm_backend::Result<()> {
        expect_done(self.call(Request::EnsureInstalled {
            packages: packages.to_vec(),
        })?)
    }
}

impl BuildBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn compile(&self, unit: &CompileUnit) -> ccpm_backend::Result<PathBuf> {
        expect_artifact(self.call(Request::Compile { unit: unit.clone() })?)
    }

    fn archive(&self, objects: &[PathBuf], output: &Path) -> ccpm_backend::Result<PathBuf> {
        expect_artifact(self.call(Request::Archive {
            objects: objects.to_vec(),
            output: output.to_path_buf(),
        })?)
    }

    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> ccpm_backend::Result<PathBuf> {
        expect_artifact(self.call(Request::Link {
            objects: objects.to_vec(),
            spec: spec.clone(),
        })?)
    }

    fn embed_data(&self, data_file: &Path, output_dir: &Path) -> ccpm_backend::Result<PathBuf> {
        expect_artifact(self.call(Request::EmbedData {
            data_file: data_file.to_path_buf(),
            output_dir: output_dir.to_path_buf(),
        })?)
    }
}

impl PackagingBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn package(&self, request: &PackageRequest) -> ccpm_backend::Result<PathBuf> {
        expect_artifact(self.call(Request::Package {
            request: request.clone(),
        })?)
    }
}

impl DebugBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn deploy(&self, nro: &Path, host: Option<&str>) -> ccpm_backend::Result<()> {
        expect_done(self.call(Request::Deploy {
            artifact: nro.to_path_buf(),
            host: host.map(str::to_owned),
        })?)
    }

    fn attach_gdb(&self, nro: &Path) -> ccpm_backend::Result<()> {
        expect_done(self.call(Request::AttachGdb {
            artifact: nro.to_path_buf(),
        })?)
    }
}

#[cfg(test)]
mod tests {
    use std::io::pipe;
    use std::thread;

    use ccpm_core::Target;
    use ccpm_plugin_protocol::{
        Hello, PROTOCOL_VERSION, Ready, RemoteError, Response, read_message, write_message,
    };

    use super::*;

    /// A toolchain description a fake plugin reports at handshake time.
    fn sample_toolchain() -> ToolchainDescription {
        ToolchainDescription {
            target: Target::new("switch").unwrap(),
            c_compiler: PathBuf::from("gcc"),
            cxx_compiler: PathBuf::from("g++"),
            compile_flags: Vec::new(),
            link_flags: Vec::new(),
            target_defines: Vec::new(),
            system_include_dirs: Vec::new(),
            system_library_dirs: Vec::new(),
            default_libraries: Vec::new(),
        }
    }

    /// Connect a `ProcessBackend` to a fake plugin thread driven by `handler`.
    fn connect_fake(handler: impl Fn(Request) -> Response + Send + 'static) -> ProcessBackend {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            write_message(
                &mut output,
                &Ready {
                    protocol_version: PROTOCOL_VERSION,
                    name: "fake".to_owned(),
                    version: "0.1.0".to_owned(),
                    targets: vec![Target::new("switch").unwrap()],
                    capabilities: Vec::new(),
                },
            )
            .unwrap();
            while let Ok(request) = read_message::<_, Request>(&mut input) {
                let response: Response = if matches!(request, Request::ToolchainInfo) {
                    Ok(Reply::Toolchain(sample_toolchain()))
                } else {
                    handler(request)
                };
                write_message(&mut output, &response).unwrap();
            }
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        ProcessBackend::connect(connection, BackendKind::new("fake").unwrap(), None).unwrap()
    }

    #[test]
    fn an_installed_query_round_trips_through_the_plugin() {
        let backend = connect_fake(|request| match request {
            Request::Installed { name } => Ok(Reply::Installed(name == "switch-glm")),
            _ => Ok(Reply::Done),
        });
        assert!(backend.installed("switch-glm").unwrap());
        assert!(!backend.installed("absent").unwrap());
    }

    #[test]
    fn a_compile_request_returns_the_artifact_path() {
        let backend = connect_fake(|request| match request {
            Request::Compile { .. } => Ok(Reply::Artifact(PathBuf::from("out/main.o"))),
            _ => Ok(Reply::Done),
        });
        let unit = CompileUnit {
            source: PathBuf::from("main.cpp"),
            object: PathBuf::from("out/main.o"),
            language: ccpm_backend::CompileLanguage::Cpp,
            include_dirs: Vec::new(),
            defines: Vec::new(),
            flags: Vec::new(),
        };
        assert_eq!(backend.compile(&unit).unwrap(), PathBuf::from("out/main.o"));
    }

    #[test]
    fn an_archive_request_carries_its_objects_and_output() {
        let backend = connect_fake(|request| match request {
            Request::Archive { objects, output } if objects == [PathBuf::from("a.o")] => {
                Ok(Reply::Artifact(output))
            }
            _ => Err(RemoteError::failed("unexpected request")),
        });

        let archive = backend
            .archive(&[PathBuf::from("a.o")], Path::new("libfoo.a"))
            .unwrap();

        assert_eq!(archive, PathBuf::from("libfoo.a"));
    }

    #[test]
    fn a_plugin_error_surfaces_as_a_backend_error() {
        let backend = connect_fake(|_| Err(RemoteError::failed("the index is offline")));
        let error = backend.refresh_indexes().unwrap_err();
        assert!(matches!(
            error,
            ccpm_backend::Error::Plugin { message } if message == "the index is offline",
        ));
    }

    #[test]
    fn the_toolchain_is_cached_from_the_handshake() {
        let backend = connect_fake(|_| Ok(Reply::Done));
        let toolchain = backend
            .toolchain()
            .expect("the fake plugin reports a toolchain");
        assert_eq!(toolchain.target, Target::new("switch").unwrap());
    }
}
