//! A blocking HTTP fetcher for the sparse index.

use crate::error::{Error, Result};

/// Maximum index-file size accepted from a registry, in bytes.
const MAX_RESPONSE_BYTES: u64 = 64 * 1024 * 1024;

/// A blocking HTTP client for sparse-index files.
#[derive(Debug, Clone)]
pub(crate) struct HttpFetcher {
    agent: ureq::Agent,
}

impl HttpFetcher {
    /// Build a fetcher with a connection-pooling agent.
    pub(crate) fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(concat!("ccpm-ccpkg/", env!("CARGO_PKG_VERSION")))
            .build();
        HttpFetcher {
            agent: ureq::Agent::new_with_config(config),
        }
    }

    /// Fetch a URL, returning `None` when the registry answers `404`.
    pub(crate) fn get_optional(&self, url: &str) -> Result<Option<Vec<u8>>> {
        match self.agent.get(url).call() {
            Ok(mut response) => {
                let bytes = response
                    .body_mut()
                    .with_config()
                    .limit(MAX_RESPONSE_BYTES)
                    .read_to_vec()
                    .map_err(|source| Error::Http {
                        url: url.to_owned(),
                        source: Box::new(source),
                    })?;
                Ok(Some(bytes))
            }
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(source) => Err(Error::Http {
                url: url.to_owned(),
                source: Box::new(source),
            }),
        }
    }

    /// Send a `PUT` request with a bearer token and a body.
    pub(crate) fn put(&self, url: &str, token: &str, body: Vec<u8>) -> Result<()> {
        self.agent
            .put(url)
            .header("Authorization", format!("Bearer {token}"))
            .send(&body[..])
            .map(|_| ())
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
