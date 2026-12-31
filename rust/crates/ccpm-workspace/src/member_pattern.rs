//! The directories an entry of `members` or `default-members` names.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The characters that make an entry a glob pattern rather than one path.
const PATTERN_CHARACTERS: [char; 3] = ['*', '?', '['];

/// The directories `entry` names below the workspace `root`.
///
/// A plain path names itself, whether or not it exists.
/// A glob pattern names the existing directories it matches, in the order of their paths.
pub(crate) fn directories_of(root: &Path, entry: &Path) -> Result<Vec<PathBuf>> {
    let pattern = unicode(entry)?;
    if !pattern.contains(PATTERN_CHARACTERS) {
        return Ok(vec![root.join(entry)]);
    }
    // The root is literal text, whatever characters its name holds.
    let full = format!("{}/{pattern}", glob::Pattern::escape(unicode(root)?));
    let matches = glob::glob(&full).map_err(|source| Error::MemberPattern {
        pattern: pattern.to_owned(),
        source,
    })?;
    let mut directories = Vec::new();
    for found in matches {
        let path = found.map_err(|source| Error::MemberSearch {
            pattern: pattern.to_owned(),
            source,
        })?;
        if path.is_dir() {
            directories.push(path);
        }
    }
    Ok(directories)
}

/// A path as the text a pattern is made of.
fn unicode(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| Error::PatternPathNotUnicode {
        path: path.to_path_buf(),
    })
}
