//! Filesystem discovery of ccpm manifests.

use std::path::{Path, PathBuf};

/// The manifest file name ccpm looks for in a project directory.
pub const MANIFEST_FILE_NAME: &str = "ccpm.toml";

/// Collect every `ccpm.toml` found by walking upward from `start`, ordered
/// nearest directory first.
pub fn manifests_upward(start: &Path) -> Vec<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join(MANIFEST_FILE_NAME))
        .filter(|candidate| candidate.is_file())
        .collect()
}

/// Return the nearest `ccpm.toml` at or above `start`, if any.
pub fn find_manifest_upward(start: &Path) -> Option<PathBuf> {
    manifests_upward(start).into_iter().next()
}

/// The directory that contains a manifest file.
pub(crate) fn manifest_dir(manifest_path: &Path) -> PathBuf {
    manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn finds_manifests_from_nearest_to_farthest() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join(MANIFEST_FILE_NAME), "").unwrap();
        let nested = temp.path().join("app").join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join(MANIFEST_FILE_NAME), "").unwrap();

        let found = manifests_upward(&nested);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], nested.join(MANIFEST_FILE_NAME));
        assert_eq!(found[1], temp.path().join(MANIFEST_FILE_NAME));
    }

    #[test]
    fn returns_empty_when_no_manifest_exists() {
        let temp = TempDir::new().unwrap();
        assert!(manifests_upward(temp.path()).is_empty());
        assert!(find_manifest_upward(temp.path()).is_none());
    }
}
