//! Bounded decompression of downloaded databases and packages.

mod bounded;
mod compression;
mod error;

pub(crate) use bounded::decompress;
pub(crate) use compression::Compression;
pub use error::DecompressError;
