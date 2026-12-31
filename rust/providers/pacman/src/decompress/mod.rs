//! Bounded decompression of downloaded databases and packages.

mod bounded;
mod compression;
mod constants;
mod error;
#[cfg(test)]
mod sparse_fixture;
mod unpacked;

pub(crate) use bounded::decompress;
pub(crate) use compression::Compression;
pub use error::DecompressError;
#[cfg(test)]
pub(crate) use sparse_fixture::sparse_archive;
pub(crate) use unpacked::expands_past;
