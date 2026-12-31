//! The digest naming outputs and telling a changed file from the recorded one.

use std::hash::{DefaultHasher, Hash, Hasher};

/// A digest of a value, equal for equal values within one release of ccpm's compiler.
pub(crate) fn digest(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
