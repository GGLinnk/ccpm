//! Native package backend, backed by the pure-Rust pacman provider.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ccpm_backend::{Error, PackageBackend, PackageMeta, PinnedPackage, Result};
use ccpm_core::BackendKind;
use ccpm_http::ByteLimit;
use ccpm_pacman::{InstallPrefix, PackageDesc, PacmanClient, Repository, ResolveRequest};

use crate::native_backend::constants::REPOSITORY_BASE;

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

    fn installed(&self, name: &str) -> Result<Option<PinnedPackage>> {
        let installed = self
            .state()
            .client
            .installed_package(name)
            .map_err(provider_error)?;
        Ok(installed.map(|package| PinnedPackage {
            name: package.name,
            version: package.version,
            checksum: Some(package.sha256),
        }))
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

    fn install(&self, packages: &[PinnedPackage]) -> Result<()> {
        if packages.is_empty() {
            return Ok(());
        }
        self.with_index(|client| {
            for package in packages {
                require_offered(client.descriptor(&package.name), package)?;
            }
            let names: Vec<String> = packages
                .iter()
                .map(|package| package.name.clone())
                .collect();
            client.install_exact(&names).map_err(provider_error)?;
            Ok(())
        })
    }
}

/// Refuse to install a version the index does not hold.
fn require_offered(offered: Option<&PackageDesc>, wanted: &PinnedPackage) -> Result<()> {
    let holds = offered.is_some_and(|desc| {
        wanted.matches(&PinnedPackage {
            name: desc.name.clone(),
            version: desc.version.clone(),
            checksum: Some(desc.sha256.clone()),
        })
    });
    if holds {
        return Ok(());
    }
    Err(Error::PackageNotOffered {
        package: wanted.name.clone(),
        version: wanted.version.clone(),
    })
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
    use std::fs;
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

        assert!(backend.installed("switch-glm").unwrap().is_none());
    }

    #[test]
    fn only_the_version_the_index_holds_is_installed() {
        let desc = PackageDesc {
            name: "switch-glm".to_owned(),
            version: "1.1.0-1".to_owned(),
            file_name: "switch-glm-1.1.0-1-any.pkg.tar.zst".to_owned(),
            sha256: "0".repeat(64),
            groups: Vec::new(),
            depends: Vec::new(),
        };
        let wanted = |version: &str, checksum: String| PinnedPackage {
            name: "switch-glm".to_owned(),
            version: version.to_owned(),
            checksum: Some(checksum),
        };

        assert!(require_offered(Some(&desc), &wanted("1.1.0-1", "0".repeat(64))).is_ok());
        for refused in [
            wanted("1.0.0-1", "0".repeat(64)),
            wanted("1.1.0-1", "1".repeat(64)),
        ] {
            assert!(matches!(
                require_offered(Some(&desc), &refused),
                Err(Error::PackageNotOffered { .. }),
            ));
        }
        assert!(require_offered(None, &wanted("1.1.0-1", "0".repeat(64))).is_err());
    }

    #[test]
    fn a_package_the_ledger_records_is_installed_at_its_version() {
        let temp = tempfile::TempDir::new().unwrap();
        let prefix = temp.path().join("prefix");
        fs::create_dir_all(prefix.join(".ccpm-pacman")).unwrap();
        fs::write(
            prefix.join(".ccpm-pacman").join("installed.json"),
            r#"{"libnx":{"name":"libnx","version":"4.12.0-1","sha256":"c695"}}"#,
        )
        .unwrap();
        let backend = NativePackageBackend::new(prefix).unwrap();

        let installed = backend.installed("libnx").unwrap().unwrap();

        assert_eq!(
            (installed.version.as_str(), installed.checksum.as_deref()),
            ("4.12.0-1", Some("c695")),
        );
    }

    #[test]
    fn nothing_is_installed_in_a_fresh_prefix() {
        let temp = tempfile::TempDir::new().unwrap();
        let backend = NativePackageBackend::new(temp.path().join("prefix")).unwrap();
        assert!(backend.installed("switch-glm").unwrap().is_none());
    }
}
