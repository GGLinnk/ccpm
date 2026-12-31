//! API-token authentication.
//!
//! Publishing and yanking require a bearer token listed in the registry's
//! `tokens` file (one token per line); read access is unauthenticated.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use hyper::HeaderMap;
use hyper::header::AUTHORIZATION;

use crate::error::{Error, Result};

/// The set of API tokens a registry accepts.
#[derive(Debug, Clone, Default)]
pub struct Tokens {
    accepted: HashSet<String>,
}

impl Tokens {
    /// Load the tokens from a file, treating an absent file as empty.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(source) => {
                return Err(Error::Io {
                    operation: "reading the token file",
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        Ok(Tokens {
            accepted: text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(ToOwned::to_owned)
                .collect(),
        })
    }

    /// Whether the headers of a request carry an accepted bearer token.
    ///
    /// A registry with no tokens accepts none, so writes are closed until a
    /// token is provisioned.
    pub fn authorizes(&self, headers: &HeaderMap) -> bool {
        headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|token| self.accepted.contains(token.trim()))
    }
}
