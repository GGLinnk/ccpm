//! Error type for the ccpkg client.

/// An error produced while operating against a ccpkg registry.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A registry was constructed with a non-HTTPS index URL.
    #[error("the registry URL {url:?} is not HTTPS")]
    RegistryNotHttps {
        /// The rejected registry URL.
        url: String,
    },

    /// An HTTP request to the registry failed.
    #[error("fetching {url} failed")]
    Http {
        /// The URL that was being fetched.
        url: String,
        /// The underlying transport failure.
        #[source]
        source: Box<ureq::Error>,
    },

    /// An index file was not valid UTF-8.
    #[error("the index file {url} is not valid UTF-8")]
    IndexEncoding {
        /// The index file that failed to decode.
        url: String,
    },

    /// A sparse-index file held a malformed record.
    #[error("malformed ccpkg index record")]
    MalformedIndex {
        /// The underlying JSON parse failure.
        #[source]
        source: serde_json::Error,
    },

    /// An index record carried a version that is not valid semver.
    #[error("package {package} has an invalid version {value:?}")]
    InvalidVersion {
        /// The package the version belongs to.
        package: String,
        /// The rejected version string.
        value: String,
    },

    /// A dependency carried a requirement that is not valid semver.
    #[error("{package} declares an invalid version requirement {value:?}")]
    InvalidRequirement {
        /// The package the requirement was declared on.
        package: String,
        /// The rejected requirement string.
        value: String,
    },

    /// The dependency graph has no consistent solution.
    #[error("dependency resolution failed")]
    Unresolvable {
        /// The conflict pubgrub reported.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },

    /// The registry has no archive for a package version.
    #[error("the registry has no archive for {name} {version}")]
    ArchiveNotFound {
        /// The package whose archive is missing.
        name: String,
        /// The version whose archive is missing.
        version: String,
    },

    /// A downloaded archive did not hash to the checksum the index recorded.
    #[error("{package} {version} failed verification: expected {expected}, computed {computed}")]
    ChecksumMismatch {
        /// The package that failed verification.
        package: String,
        /// The version that failed verification.
        version: String,
        /// The checksum the index recorded.
        expected: String,
        /// The checksum the download actually hashed to.
        computed: String,
    },
}

/// Result alias for fallible ccpkg-client operations.
pub type Result<T> = core::result::Result<T, Error>;
