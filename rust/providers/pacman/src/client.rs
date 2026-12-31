//! The pacman repository client façade.

use crate::db::{PackageDesc, SyncDb};
use crate::error::Result;
use crate::http::HttpFetcher;
use crate::install::{self, InstallLedger, InstallResult};
use crate::prefix::InstallPrefix;
use crate::repository::Repository;
use crate::resolve::{self, ResolutionPlan, ResolveRequest};

/// A pacman client over one or more repositories, installing into a prefix.
///
/// [`refresh`](Self::refresh) fetches the repository sync databases into an
/// in-memory index; the query and resolution methods read that index;
/// [`ensure_installed`](Self::ensure_installed) downloads and extracts
/// packages into the prefix.
#[derive(Debug)]
pub struct PacmanClient {
    repositories: Vec<Repository>,
    prefix: InstallPrefix,
    fetcher: HttpFetcher,
    index: SyncDb,
}

impl PacmanClient {
    /// Build a client over `repositories`, installing into `prefix`.
    ///
    /// The index is empty until [`refresh`](Self::refresh) is called.
    pub fn new(repositories: Vec<Repository>, prefix: InstallPrefix) -> Self {
        PacmanClient {
            repositories,
            prefix,
            fetcher: HttpFetcher::new(),
            index: SyncDb::default(),
        }
    }

    /// Fetch every repository's sync database and rebuild the in-memory index.
    pub fn refresh(&mut self) -> Result<()> {
        let mut index = SyncDb::default();
        for repository in &self.repositories {
            let bytes = self.fetcher.get_bytes(&repository.db_url())?;
            index.merge(SyncDb::from_db_bytes(&bytes, repository.name())?);
        }
        self.index = index;
        Ok(())
    }

    /// Every indexed package whose name contains `query`.
    pub fn search(&self, query: &str) -> Vec<PackageDesc> {
        self.index.search(query).cloned().collect()
    }

    /// The descriptor of an indexed package, if present.
    pub fn descriptor(&self, name: &str) -> Option<&PackageDesc> {
        self.index.get(name)
    }

    /// Whether a package is recorded as installed in the prefix.
    pub fn installed(&self, name: &str) -> Result<bool> {
        Ok(InstallLedger::load(&self.prefix)?.contains(name))
    }

    /// Resolve a request into a dependency-ordered installation plan.
    pub fn resolve(&self, request: &ResolveRequest) -> Result<ResolutionPlan> {
        resolve::resolve(&self.index, request)
    }

    /// Download a package archive by file name, trying each repository.
    pub fn download_archive(&self, file_name: &str) -> Result<Vec<u8>> {
        install::fetch_package(&self.fetcher, &self.repositories, file_name)
    }

    /// Resolve a request, then download, verify, and extract every package.
    pub fn ensure_installed(&mut self, request: &ResolveRequest) -> Result<Vec<InstallResult>> {
        let plan = self.resolve(request)?;
        let mut ledger = InstallLedger::load(&self.prefix)?;
        install::install(
            &self.fetcher,
            &self.repositories,
            &plan,
            &self.prefix,
            &mut ledger,
        )
    }
}
