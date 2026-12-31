//! A blocking HTTPS fetcher built on `ureq`.

use crate::error::{Error, Result};

/// Maximum response body size accepted from a repository, in bytes.
///
/// devkitPro toolchain packages run to tens of megabytes; one gigabyte bounds
/// memory use while staying generous enough for the largest archive.
const MAX_RESPONSE_BYTES: u64 = 1024 * 1024 * 1024;

/// A blocking HTTPS client for repository databases and package archives.
#[derive(Debug, Clone)]
pub(crate) struct HttpFetcher {
    agent: ureq::Agent,
}

impl HttpFetcher {
    /// Build a fetcher with a connection-pooling agent.
    ///
    /// An explicit non-browser `User-Agent` is set: pacman mirrors fronted by
    /// a WAF (devkitPro's among them) reject browser-like agents.
    pub(crate) fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(concat!("ccpm-pacman/", env!("CARGO_PKG_VERSION")))
            .build();
        HttpFetcher {
            agent: ureq::Agent::new_with_config(config),
        }
    }

    /// Fetch a URL in full, returning the response body bytes.
    pub(crate) fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let mut response = self.agent.get(url).call().map_err(|source| Error::Http {
            url: url.to_owned(),
            source: Box::new(source),
        })?;
        response
            .body_mut()
            .with_config()
            .limit(MAX_RESPONSE_BYTES)
            .read_to_vec()
            .map_err(|source| Error::Http {
                url: url.to_owned(),
                source: Box::new(source),
            })
    }
}

impl Default for HttpFetcher {
    fn default() -> Self {
        Self::new()
    }
}
