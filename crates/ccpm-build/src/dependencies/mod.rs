//! Resolving path dependencies into linkable build inputs.
//!
//! The cargo model: each library dependency is its own package, archived and linked into the consumer.
//! A library may opt into `merge = "source"` to be compiled inline.

mod library_build;
mod path_graph;

pub(crate) use library_build::build_dependencies;
