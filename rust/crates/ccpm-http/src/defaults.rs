//! The constants of the crate.

use crate::byte_limit::ByteLimit;

/// The user agent of every request.
///
/// devkitPro's mirrors reject browser-like agents.
pub(crate) const USER_AGENT: &str = concat!("ccpm/", env!("CARGO_PKG_VERSION"));

/// Longest connection setup, in seconds, unless configured otherwise.
pub const CONNECT_TIME_LIMIT_SECONDS: u64 = 30;

/// Longest silence of a server, in seconds, unless configured otherwise.
pub const IDLE_TIME_LIMIT_SECONDS: u64 = 60;

/// Largest part of the answer of a refusal that is shown.
pub(crate) const REFUSAL_REASON_LIMIT: ByteLimit = ByteLimit::new(1024);

/// The HTTP status of a missing resource.
pub(crate) const STATUS_NOT_FOUND: u16 = 404;

/// Largest index file accepted from a registry.
pub const INDEX_RESPONSE_LIMIT: ByteLimit = ByteLimit::new(64 * 1024 * 1024);

/// Largest repository database or package archive accepted from a server.
pub const ARCHIVE_RESPONSE_LIMIT: ByteLimit = ByteLimit::new(1024 * 1024 * 1024);

/// Largest size a downloaded database or package may decompress to, unless configured otherwise.
///
/// The largest devkitPro package installs 353 million bytes.
pub const DEFAULT_DECOMPRESSED_LIMIT: ByteLimit = ByteLimit::new(2 * 1024 * 1024 * 1024);

/// Smallest RSA modulus a certificate or handshake signature is accepted with.
pub(crate) const MINIMUM_RSA_MODULUS_BITS: usize = 2048;

/// Records one AES-GCM key may encrypt.
pub(crate) const AES_GCM_RECORD_LIMIT: u64 = 1 << 24;

/// Records one TLS 1.3 AES-256-GCM key may encrypt, half of what rustls allows over TCP.
pub(crate) const TLS13_AES_256_GCM_RECORD_LIMIT: u64 = 1 << 23;
