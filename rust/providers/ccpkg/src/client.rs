//! The ccpkg registry client.

use std::collections::BTreeMap;

use ccpm_http::{ARCHIVE_RESPONSE_LIMIT, HttpClient, INDEX_RESPONSE_LIMIT, TimeLimits};

use crate::archive;
use crate::error::{Error, Result};
use crate::index::{IndexRecord, parse_index_file};
use crate::publish::PublishRequest;
use crate::registry::CcpkgRegistry;
use crate::resolve::{RecordSet, solve};

/// A client for one ccpkg registry.
///
/// Reads the sparse index over HTTP: the records of a package are the
/// published versions a resolver chooses among.
#[derive(Debug)]
pub struct CcpkgClient {
    registry: CcpkgRegistry,
    http: HttpClient,
}

impl CcpkgClient {
    /// Build a client for a registry, waiting on it no longer than `limits`.
    pub fn new(registry: CcpkgRegistry, limits: TimeLimits) -> Self {
        CcpkgClient {
            registry,
            http: HttpClient::new(limits),
        }
    }

    /// The published records of a package, oldest first.
    ///
    /// Returns an empty list when the package is not in the index.
    pub fn records(&self, name: &str) -> Result<Vec<IndexRecord>> {
        let url = self.registry.index_url(name);
        match self.http.get_optional(&url, INDEX_RESPONSE_LIMIT)? {
            Some(bytes) => {
                let text = String::from_utf8(bytes)
                    .map_err(|source| Error::IndexEncoding { url, source })?;
                parse_index_file(&text)
            }
            None => Ok(Vec::new()),
        }
    }

    /// Download a package version's archive, verifying it against the
    /// `expected` SHA-256 checksum the index recorded.
    ///
    /// Errors if the registry has no such archive, or if the bytes do not
    /// hash to `expected`.
    pub fn download_archive(&self, name: &str, version: &str, expected: &str) -> Result<Vec<u8>> {
        let url = self.registry.archive_url(name, version);
        let bytes = self
            .http
            .get_optional(&url, ARCHIVE_RESPONSE_LIMIT)?
            .ok_or_else(|| Error::ArchiveNotFound {
                name: name.to_owned(),
                version: version.to_owned(),
            })?;
        archive::verify_sha256(&bytes, expected, name, version)?;
        Ok(bytes)
    }

    /// Publish a package version to the registry, authenticated by `token`.
    pub fn publish(&self, token: &str, request: &PublishRequest) -> Result<()> {
        let body = serde_json::to_vec(request).expect("a publish request serializes");
        self.http
            .put_with_token(&self.registry.publish_url(), token, &body)?;
        Ok(())
    }

    /// Resolve a set of `(package, requirement)` roots to exact versions.
    ///
    /// Fetches the index of every package in the dependency closure, then
    /// solves the version constraints.
    pub fn resolve(&self, roots: &[(String, String)]) -> Result<BTreeMap<String, String>> {
        let mut records = RecordSet::new();
        let mut pending: Vec<String> = roots.iter().map(|(name, _)| name.clone()).collect();
        while let Some(name) = pending.pop() {
            if records.contains_key(&name) {
                continue;
            }
            let fetched = self.records(&name)?;
            for record in &fetched {
                for dependency in &record.deps {
                    if !records.contains_key(&dependency.name) {
                        pending.push(dependency.name.clone());
                    }
                }
            }
            records.insert(name, fetched);
        }
        solve(&records, roots)
    }
}
