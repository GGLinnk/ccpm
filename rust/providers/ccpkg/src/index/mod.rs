//! The ccpkg sparse package index.
//!
//! The index is a tree of static files, one per package, fetched over HTTPS.
//! Each file is newline-delimited JSON: one [`IndexRecord`] per published version, in publication order.

mod dependency;
mod parse;
mod path;
mod record;

pub use dependency::IndexDependency;
pub use parse::parse_index_file;
pub use path::index_path;
pub use record::IndexRecord;
