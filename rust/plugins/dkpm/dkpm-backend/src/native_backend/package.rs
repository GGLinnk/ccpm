//! Native package backend, backed by the pure-Rust pacman provider.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ccpm_backend::{Error, PackageBackend, PackageMeta, Result};
use ccpm_core::BackendKind;
use ccpm_http::ByteLimit;
use ccpm_pacman::{InstallPrefix, PackageDesc, PacmanClient, Repository, ResolveRequest};

/// The base URL devkitPro serves its package repositories from.
const REPOSITORY_BASE: &str = "https://pkg.devkitpro.org/packages";

/// Resolves and installs devkitPro packages through the pacman provider.
///
/// devkitPro packages are fetched and extracted by ccpm itself; no `dkp-pacman`
/// or system package manager is involved.
#[derive(Debug)]
pub struct NativePackageBackend {
    state: Mutex<State>,
}

/// The provider client paired with whether its index has been fetched.
#[derive(Debug)]
struct State {
    client: PacmanClient,
    refreshed: bool,
}

impl NativePackageBackend {
    /// Build a package backend installing into the devkitPro toolchain prefix.
    pub fn new(prefix: PathBuf) -> Result<Self> {
        let prefix = InstallPrefix::new(prefix).map_err(provider_error)?;
        let client = PacmanClient::new(devkitpro_repositories()?, prefix);
        Ok(NativePackageBackend {
            state: Mutex::new(State {
                client,
                refreshed: false,
            }),
        })
    }

    /// Set the largest size a repository database or a package may decompress to.
    pub fn set_decompressed_limit(&mut self, limit: ByteLimit) {
        self.state
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .client
            .set_decompressed_limit(limit);
    }

    /// Lock the provider state.
    ///
    /// The client replaces its index whole, so a request that panicked leaves a usable client.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Run `body` against the client, fetching the repository index first.
    fn with_index<T>(&self, body: impl FnOnce(&mut PacmanClient) -> Result<T>) -> Result<T> {
        let mut state = self.state();
        if !state.refreshed {
            state.client.refresh().map_err(provider_error)?;
            state.refreshed = true;
        }
        body(&mut state.client)
    }
}

impl PackageBackend for NativePackageBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn refresh_indexes(&self) -> Result<()> {
        let mut state = self.state();
        state.client.refresh().map_err(provider_error)?;
        state.refreshed = true;
        Ok(())
    }

    fn search(&self, query: &str) -> Result<Vec<PackageMeta>> {
        self.with_index(|client| Ok(client.search(query).iter().map(to_meta).collect()))
    }

    fn resolved_meta(&self, name: &str) -> Result<Option<PackageMeta>> {
        self.with_index(|client| Ok(client.descriptor(name).map(to_meta)))
    }

    fn installed(&self, name: &str) -> Result<bool> {
        self.state()
            .client
            .installed(name)
            .map_err(provider_error)
    }

    fn ensure_installed(&self, packages: &[String]) -> Result<()> {
        if packages.is_empty() {
            return Ok(());
        }
        let request = ResolveRequest::from_names(packages.iter().cloned());
        self.with_index(|client| {
            client.ensure_installed(&request).map_err(provider_error)?;
            Ok(())
        })
    }
}

/// The devkitPro repositories: the shared-library repo and the host repo.
fn devkitpro_repositories() -> Result<Vec<Repository>> {
    let (segment, name) = host_repository();
    let libs = Repository::new(REPOSITORY_BASE, "dkp-libs");
    let host = Repository::new(format!("{REPOSITORY_BASE}/{segment}/x86_64"), name);
    [libs, host]
        .into_iter()
        .collect::<core::result::Result<_, _>>()
        .map_err(provider_error)
}

/// The devkitPro host repository: its URL path segment and repository name.
const fn host_repository() -> (&'static str, &'static str) {
    #[cfg(target_os = "windows")]
    {
        ("windows", "dkp-windows")
    }
    #[cfg(target_os = "macos")]
    {
        ("osx", "dkp-osx")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        ("linux", "dkp-linux")
    }
}

/// Project a provider descriptor onto the backend's package metadata type.
fn to_meta(desc: &PackageDesc) -> PackageMeta {
    PackageMeta {
        name: desc.name.clone(),
        version: desc.version.clone(),
        checksum: Some(desc.sha256.clone()),
        depends: desc.depends.clone(),
    }
}

/// Wrap a pacman-provider error as a backend error.
fn provider_error(source: ccpm_pacman::Error) -> Error {
    Error::Io {
        source: Box::new(source),
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn reports_the_native_backend_kind() {
        let temp = tempfile::TempDir::new().unwrap();
        let backend = NativePackageBackend::new(temp.path().join("prefix")).unwrap();
        assert_eq!(backend.kind(), BackendKind::native());
    }

    #[test]
    fn ensure_installed_of_nothing_is_a_no_op() {
        let temp = tempfile::TempDir::new().unwrap();
        let backend = NativePackageBackend::new(temp.path().join("prefix")).unwrap();
        // An empty request must not touch the network.
        assert!(backend.ensure_installed(&[]).is_ok());
    }

    #[test]
    fn a_request_that_panicked_does_not_stop_the_next_ones() {
        let temp = tempfile::TempDir::new().unwrap();
        let backend = NativePackageBackend::new(temp.path().join("prefix")).unwrap();
        let panicked = thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _guard = backend.state.lock().unwrap();
                    panic!("a request failing while it holds the client");
                })
                .join()
        });
        assert!(panicked.is_err());

        assert!(!backend.installed("switch-glm").unwrap());
    }

    #[test]
    fn nothing_is_installed_in_a_fresh_prefix() {
        let temp = tempfile::TempDir::new().unwrap();
        let backend = NativePackageBackend::new(temp.path().join("prefix")).unwrap();
        assert!(!backend.installed("switch-glm").unwrap());
    }
}
