//! The ccpkg registry client.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::http::HttpFetcher;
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
    fetcher: HttpFetcher,
}

impl CcpkgClient {
    /// Build a client for a registry.
    pub fn new(registry: CcpkgRegistry) -> Self {
        CcpkgClient {
            registry,
            fetcher: HttpFetcher::new(),
        }
    }

    /// The published records of a package, oldest first.
    ///
    /// Returns an empty list when the package is not in the index.
    pub fn records(&self, name: &str) -> Result<Vec<IndexRecord>> {
        let url = self.registry.index_url(name);
        match self.fetcher.get_optional(&url)? {
            Some(bytes) => {
                let text = String::from_utf8(bytes).map_err(|_| Error::IndexEncoding { url })?;
                parse_index_file(&text)
            }
            None => Ok(Vec::new()),
        }
    }

    /// Publish a package version to the registry, authenticated by `token`.
    pub fn publish(&self, token: &str, request: &PublishRequest) -> Result<()> {
        let body = serde_json::to_vec(request).expect("a publish request serializes");
        self.fetcher.put(&self.registry.publish_url(), token, body)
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
