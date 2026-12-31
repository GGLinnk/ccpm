//! The subprocess-backed implementation of the ccpm backend capabilities.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

use ccpm_backend::{
    BuildBackend, BuiltFile, CompileUnit, DebugBackend, LinkSpec, PackageBackend, PackageMeta,
    PackageRequest, PackagingBackend, PinnedPackage,
};
use ccpm_core::{BackendKind, Target};
use ccpm_logging::LogSettings;
use ccpm_plugin_protocol::{Ready, RemoteError, Reply, Request};
use ccpm_toolchain::ToolchainDescription;

use crate::connection::{PluginConnection, backend_error};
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
    /// What the plugin declared when the connection opened.
    ready: Ready,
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
    ///
    /// The plugin is told `log`, the log settings of this process.
    pub fn spawn(executable: &Path, backend: BackendKind, log: LogSettings) -> Result<Self> {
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
        Self::connect(connection, backend, log, Some(child))
    }

    /// Complete the handshake over a connection and keep what the plugin declares.
    pub(crate) fn connect(
        mut connection: PluginConnection,
        backend: BackendKind,
        log: LogSettings,
        process: Option<Child>,
    ) -> Result<Self> {
        let ready = connection.handshake(log)?;
        Ok(ProcessBackend {
            inner: Arc::new(Inner {
                connection: Mutex::new(connection),
                backend,
                ready,
                process: Mutex::new(process),
            }),
        })
    }

    /// The targets the plugin declares it builds for.
    pub fn targets(&self) -> &[Target] {
        &self.inner.ready.targets
    }

    /// Refuse a target the plugin does not declare.
    ///
    /// # Errors
    ///
    /// [`ccpm_backend::Error::TargetUnsupported`], naming the targets it declares.
    pub fn require_target(&self, target: &Target) -> ccpm_backend::Result<()> {
        if self.targets().contains(target) {
            return Ok(());
        }
        Err(ccpm_backend::Error::TargetUnsupported {
            backend: self.inner.backend.clone(),
            target: target.clone(),
            provided: self.targets().to_vec(),
        })
    }

    /// The description of the toolchain building for `target`, asked of the plugin.
    ///
    /// # Errors
    ///
    /// [`ccpm_backend::Error::TargetUnsupported`] for a target the plugin does not provide.
    /// [`ccpm_backend::Error::ToolchainNotInstalled`] when it has no toolchain.
    /// Otherwise the failure it reported, or that of the exchange.
    pub fn require_toolchain(&self, target: &Target) -> ccpm_backend::Result<ToolchainDescription> {
        self.require_target(target)?;
        let request = Request::ToolchainInfo {
            target: target.clone(),
        };
        let answer = self.connection()?.exchange(&request)?;
        match answer {
            Ok(Reply::Toolchain(description)) if description.target == *target => Ok(description),
            Ok(Reply::Toolchain(description)) => {
                Err(ccpm_backend::Error::ToolchainTargetMismatch {
                    backend: self.inner.backend.clone(),
                    requested: target.clone(),
                    described: description.target,
                })
            }
            Ok(other) => Err(unexpected(other)),
            Err(RemoteError::TargetUnsupported { target, provided }) => {
                Err(ccpm_backend::Error::TargetUnsupported {
                    backend: self.inner.backend.clone(),
                    target,
                    provided,
                })
            }
            Err(failure @ RemoteError::ToolchainNotInstalled) => Err(backend_error(failure)),
            Err(failure) => {
                tracing::warn!(error = %failure, "the plugin could not describe its toolchain");
                Err(backend_error(failure))
            }
        }
    }

    /// The shared connection, unless an exchange was cut short on it.
    fn connection(&self) -> ccpm_backend::Result<MutexGuard<'_, PluginConnection>> {
        self.inner
            .connection
            .lock()
            .map_err(|_| ccpm_backend::Error::Io {
                source: Box::new(Error::ConnectionAbandoned),
            })
    }

    /// Send one request over the shared connection.
    ///
    /// A request of a capability the plugin did not declare is refused without being sent.
    fn call(&self, request: Request) -> ccpm_backend::Result<Reply> {
        if let Some(capability) = request.capability()
            && !self.inner.ready.capabilities.contains(&capability)
        {
            return Err(ccpm_backend::Error::BackendUnsupported {
                backend: self.inner.backend.clone(),
                capability: capability.name(),
            });
        }
        self.connection()?.call(&request)
    }
}

/// Extract the file made from a reply, or report a protocol violation.
fn expect_built(reply: Reply) -> ccpm_backend::Result<BuiltFile> {
    match reply {
        Reply::Built(built) => Ok(built),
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

    fn installed(&self, name: &str) -> ccpm_backend::Result<Option<PinnedPackage>> {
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

    fn install(&self, packages: &[PinnedPackage]) -> ccpm_backend::Result<()> {
        expect_done(self.call(Request::Install {
            packages: packages.to_vec(),
        })?)
    }
}

impl BuildBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn compile(&self, unit: &CompileUnit) -> ccpm_backend::Result<BuiltFile> {
        expect_built(self.call(Request::Compile { unit: unit.clone() })?)
    }

    fn archive(&self, objects: &[PathBuf], output: &Path) -> ccpm_backend::Result<BuiltFile> {
        expect_built(self.call(Request::Archive {
            objects: objects.to_vec(),
            output: output.to_path_buf(),
        })?)
    }

    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> ccpm_backend::Result<BuiltFile> {
        expect_built(self.call(Request::Link {
            objects: objects.to_vec(),
            spec: spec.clone(),
        })?)
    }

    fn embed_data(&self, data_file: &Path, object: &Path) -> ccpm_backend::Result<BuiltFile> {
        expect_built(self.call(Request::EmbedData {
            data_file: data_file.to_path_buf(),
            object: object.to_path_buf(),
        })?)
    }
}

impl PackagingBackend for ProcessBackend {
    fn kind(&self) -> BackendKind {
        self.inner.backend.clone()
    }

    fn package(&self, request: &PackageRequest) -> ccpm_backend::Result<BuiltFile> {
        expect_built(self.call(Request::Package {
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

    use ccpm_backend::Diagnostic;
    use ccpm_core::Target;
    use ccpm_plugin_protocol::{
        Capability, Hello, PROTOCOL_VERSION, RemoteError, Response, read_message, write_message,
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

    /// The handshake reply of a fake plugin.
    fn ready() -> Ready {
        Ready {
            protocol_version: PROTOCOL_VERSION,
            name: "fake".to_owned(),
            version: "0.1.0".to_owned(),
            targets: vec![Target::new("switch").unwrap()],
            capabilities: vec![
                Capability::Package,
                Capability::Build,
                Capability::Packaging,
                Capability::Debug,
            ],
        }
    }

    /// Connect a `ProcessBackend` over a connection to a fake plugin.
    fn connect(connection: PluginConnection) -> Result<ProcessBackend> {
        let backend = BackendKind::new("fake").unwrap();
        ProcessBackend::connect(connection, backend, LogSettings::default(), None)
    }

    /// Connect a `ProcessBackend` to a fake plugin thread driven by `handler`.
    fn connect_fake(handler: impl Fn(Request) -> Response + Send + 'static) -> ProcessBackend {
        connect_with_toolchain(Ok(Reply::Toolchain(sample_toolchain())), handler)
    }

    /// Connect to a fake plugin answering the toolchain query with `toolchain`.
    fn connect_with_toolchain(
        toolchain: Response,
        handler: impl Fn(Request) -> Response + Send + 'static,
    ) -> ProcessBackend {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            write_message(&mut output, &ready()).unwrap();
            while let Ok(request) = read_message::<_, Request>(&mut input) {
                let response: Response = if matches!(request, Request::ToolchainInfo { .. }) {
                    toolchain.clone()
                } else {
                    handler(request)
                };
                write_message(&mut output, &response).unwrap();
            }
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        connect(connection).unwrap()
    }

    /// The reply of a plugin that made `path` and reported nothing.
    fn built(path: impl Into<PathBuf>) -> Reply {
        Reply::Built(BuiltFile::silent(path))
    }

    #[test]
    fn a_request_for_an_undeclared_capability_never_reaches_the_plugin() {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            let package_only = Ready {
                capabilities: vec![Capability::Package],
                ..ready()
            };
            write_message(&mut output, &package_only).unwrap();
            // It would serve an archive, so only the host can refuse one.
            while let Ok(request) = read_message::<_, Request>(&mut input) {
                let response: Response = match request {
                    Request::Archive { output, .. } => Ok(built(output)),
                    _ => Err(RemoteError::ToolchainNotInstalled),
                };
                write_message(&mut output, &response).unwrap();
            }
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        let backend = connect(connection).unwrap();

        let refused = backend.archive(&[], Path::new("libfoo.a"));

        assert!(
            matches!(
                refused,
                Err(ccpm_backend::Error::BackendUnsupported {
                    capability: "build",
                    ..
                })
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn an_installed_query_round_trips_through_the_plugin() {
        let backend = connect_fake(|request| match request {
            Request::Installed { name } => Ok(Reply::Installed(
                (name == "switch-glm").then(|| pinned("switch-glm")),
            )),
            _ => Ok(Reply::Done),
        });
        assert_eq!(
            backend.installed("switch-glm").unwrap(),
            Some(pinned("switch-glm")),
        );
        assert_eq!(backend.installed("absent").unwrap(), None);
    }

    #[test]
    fn an_exact_install_reaches_the_plugin_with_its_versions() {
        let backend = connect_fake(|request| match request {
            Request::Install { packages } if packages == [pinned("switch-glm")] => Ok(Reply::Done),
            other => Err(RemoteError::failed(format!("unexpected {other:?}"))),
        });

        backend.install(&[pinned("switch-glm")]).unwrap();
    }

    /// A package at one version.
    fn pinned(name: &str) -> PinnedPackage {
        PinnedPackage {
            name: name.to_owned(),
            version: "1.0.0-1".to_owned(),
            checksum: None,
        }
    }

    #[test]
    fn a_compile_request_returns_the_object_and_what_the_compiler_reported() {
        let reported = BuiltFile {
            path: PathBuf::from("out/main.o"),
            diagnostics: vec![Diagnostic {
                tool: "cc".to_owned(),
                text: "main.cpp:1: warning: unused variable".to_owned(),
            }],
        };
        let answered = reported.clone();
        let backend = connect_fake(move |request| match request {
            Request::Compile { .. } => Ok(Reply::Built(answered.clone())),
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
        assert_eq!(backend.compile(&unit).unwrap(), reported);
    }

    #[test]
    fn an_archive_request_carries_its_objects_and_output() {
        let backend = connect_fake(|request| match request {
            Request::Archive { objects, output } if objects == [PathBuf::from("a.o")] => {
                Ok(built(output))
            }
            _ => Err(RemoteError::failed("unexpected request")),
        });

        let archive = backend
            .archive(&[PathBuf::from("a.o")], Path::new("libfoo.a"))
            .unwrap();

        assert_eq!(archive, BuiltFile::silent("libfoo.a"));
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

    /// The target the fake toolchain builds for.
    fn switch() -> Target {
        Target::new("switch").unwrap()
    }

    #[test]
    fn a_connection_lost_during_the_toolchain_query_is_a_reported_failure() {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            write_message(&mut output, &ready()).unwrap();
            // Both pipes close once the toolchain query has arrived.
            let _query: Request = read_message(&mut input).unwrap();
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        let backend = connect(connection).unwrap();

        let described = backend.require_toolchain(&switch());

        assert!(
            matches!(described, Err(ccpm_backend::Error::Io { .. })),
            "{described:?}"
        );
    }

    #[test]
    fn a_plugin_without_a_toolchain_says_so_and_stays_usable() {
        let backend = connect_with_toolchain(Err(RemoteError::ToolchainNotInstalled), |_| {
            Ok(Reply::Installed(None))
        });

        assert!(matches!(
            backend.require_toolchain(&switch()),
            Err(ccpm_backend::Error::ToolchainNotInstalled),
        ));
        assert_eq!(backend.installed("switch-glm").unwrap(), None);
    }

    #[test]
    fn a_failure_to_describe_the_toolchain_keeps_its_cause_and_the_connection() {
        let failure = Err(RemoteError::failed("the toolchain database is corrupt"));
        let backend = connect_with_toolchain(failure, |_| Ok(Reply::Installed(None)));

        assert!(matches!(
            backend.require_toolchain(&switch()),
            Err(ccpm_backend::Error::Plugin { message })
                if message == "the toolchain database is corrupt",
        ));
        assert_eq!(backend.installed("switch-glm").unwrap(), None);
    }

    #[test]
    fn an_undeclared_target_is_refused_without_asking_the_plugin() {
        // The fake would describe a toolchain to anyone asking.
        let backend = connect_fake(|_| Ok(Reply::Done));
        let handheld = Target::new("3ds").unwrap();

        let refused = backend.require_toolchain(&handheld);

        assert!(
            matches!(
                &refused,
                Err(ccpm_backend::Error::TargetUnsupported { target, provided, .. })
                    if *target == handheld && *provided == [switch()]
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn a_toolchain_described_for_another_target_is_refused() {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            let both = Ready {
                targets: vec![switch(), Target::new("3ds").unwrap()],
                ..ready()
            };
            write_message(&mut output, &both).unwrap();
            while read_message::<_, Request>(&mut input).is_ok() {
                let response: Response = Ok(Reply::Toolchain(sample_toolchain()));
                write_message(&mut output, &response).unwrap();
            }
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        let backend = connect(connection).unwrap();

        let described = backend.require_toolchain(&Target::new("3ds").unwrap());

        assert!(
            matches!(
                described,
                Err(ccpm_backend::Error::ToolchainTargetMismatch { .. })
            ),
            "{described:?}"
        );
    }

    #[test]
    fn a_connection_abandoned_by_a_panic_is_refused_with_its_cause() {
        let backend = connect_fake(|_| Ok(Reply::Installed(None)));
        let failing = backend.clone();
        let panicked = thread::spawn(move || {
            let _guard = failing.inner.connection.lock().unwrap();
            panic!("a request failing in the middle of an exchange");
        })
        .join();
        assert!(panicked.is_err());

        let error = backend.installed("switch-glm").unwrap_err();

        let shown = ccpm_core::error_chain(&error);
        assert!(
            shown.contains("the plugin connection is unusable"),
            "{shown}"
        );
    }

    #[test]
    fn the_toolchain_is_asked_for_the_named_target() {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut input = request_reader;
            let mut output = reply_writer;
            let _hello: Hello = read_message(&mut input).unwrap();
            write_message(&mut output, &ready()).unwrap();
            while let Ok(request) = read_message::<_, Request>(&mut input) {
                let response: Response = match request {
                    Request::ToolchainInfo { target } if target == switch() => {
                        Ok(Reply::Toolchain(sample_toolchain()))
                    }
                    _ => Err(RemoteError::failed("unexpected request")),
                };
                write_message(&mut output, &response).unwrap();
            }
        });
        let connection = PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));
        let backend = connect(connection).unwrap();

        let toolchain = backend.require_toolchain(&switch()).unwrap();

        assert_eq!(toolchain, sample_toolchain());
    }
}
