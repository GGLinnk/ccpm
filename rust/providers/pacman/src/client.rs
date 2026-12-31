//! The pacman repository client façade.

use ccpm_http::{
    ARCHIVE_RESPONSE_LIMIT, ByteLimit, DEFAULT_DECOMPRESSED_LIMIT, HttpClient, TimeLimits,
};

use crate::db::{PackageDesc, SyncDb};
use crate::error::Result;
use crate::install::{self, InstallLedger, InstallResult, InstalledPackage};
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
    http: HttpClient,
    index: SyncDb,
    decompressed_limit: ByteLimit,
}

impl PacmanClient {
    /// Build a client over `repositories`, installing into `prefix`.
    ///
    /// The index is empty until [`refresh`](Self::refresh) is called.
    pub fn new(repositories: Vec<Repository>, prefix: InstallPrefix) -> Self {
        PacmanClient {
            repositories,
            prefix,
            http: HttpClient::default(),
            index: SyncDb::default(),
            decompressed_limit: DEFAULT_DECOMPRESSED_LIMIT,
        }
    }

    /// Set the largest size a database or a package may decompress to.
    ///
    /// It is [`DEFAULT_DECOMPRESSED_LIMIT`] until set.
    pub fn set_decompressed_limit(&mut self, limit: ByteLimit) {
        self.decompressed_limit = limit;
    }

    /// Set how long a request waits for a repository.
    ///
    /// The limits are those of [`TimeLimits::default`] until set.
    pub fn set_time_limits(&mut self, limits: TimeLimits) {
        self.http = HttpClient::new(limits);
    }

    /// Fetch every repository's sync database and rebuild the in-memory index.
    pub fn refresh(&mut self) -> Result<()> {
        let mut index = SyncDb::default();
        for repository in &self.repositories {
            let bytes = self
                .http
                .get(&repository.db_url(), ARCHIVE_RESPONSE_LIMIT)?;
            index.merge(SyncDb::from_db_bytes(
                &bytes,
                repository.name(),
                self.decompressed_limit,
            )?);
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

    /// The record of an installed package, none when it is not installed.
    pub fn installed_package(&self, name: &str) -> Result<Option<InstalledPackage>> {
        Ok(InstallLedger::load(&self.prefix)?.get(name).cloned())
    }

    /// Download, verify, and extract exactly the named packages, nothing they depend on.
    pub fn install_exact(&mut self, names: &[String]) -> Result<Vec<InstallResult>> {
        let plan = resolve::exact(&self.index, names)?;
        self.install_plan(&plan)
    }

    /// Resolve a request into a dependency-ordered installation plan.
    pub fn resolve(&self, request: &ResolveRequest) -> Result<ResolutionPlan> {
        resolve::resolve(&self.index, request)
    }

    /// Download a package archive by file name, trying each repository.
    pub fn download_archive(&self, file_name: &str) -> Result<Vec<u8>> {
        install::fetch_package(&self.http, &self.repositories, file_name)
    }

    /// Resolve a request, then download, verify, and extract every package.
    pub fn ensure_installed(&mut self, request: &ResolveRequest) -> Result<Vec<InstallResult>> {
        let plan = self.resolve(request)?;
        self.install_plan(&plan)
    }

    /// Download, verify, and extract every package of a plan.
    fn install_plan(&self, plan: &ResolutionPlan) -> Result<Vec<InstallResult>> {
        let mut ledger = InstallLedger::load(&self.prefix)?;
        install::install(
            &self.http,
            &self.repositories,
            plan,
            &self.prefix,
            &mut ledger,
            self.decompressed_limit,
        )
    }
}
