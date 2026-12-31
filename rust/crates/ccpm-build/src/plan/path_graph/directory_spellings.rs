//! The one spelling each directory of a build is named by.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use ccpm_manifest::one_spelling;

/// Directory identity to the spelling a build uses for it.
///
/// Every consumer of a directory then plans the same steps, however its manifest writes it.
#[derive(Debug, Default)]
pub(in crate::plan) struct DirectorySpellings(BTreeMap<PathBuf, PathBuf>);

impl DirectorySpellings {
    /// The spelling of an existing directory: the first one met, else that of `declared`.
    pub(in crate::plan) fn of(&mut self, declared: &Path) -> io::Result<PathBuf> {
        let spelled = one_spelling(declared)?;
        let identity = fs::canonicalize(&spelled)?;
        Ok(self.0.entry(identity).or_insert(spelled).clone())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn a_directory_keeps_the_first_spelling_it_was_given() {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("libs").join("shared")).unwrap();
        fs::create_dir(root.path().join("apps")).unwrap();
        let mut spellings = DirectorySpellings::default();
        let first = spellings.of(&root.path().join("libs/shared")).unwrap();

        let again = spellings.of(&root.path().join("apps/../libs/shared"));

        assert_eq!(again.unwrap(), first);
    }

    // Letter case tells two directories apart on the other hosts.
    #[cfg(windows)]
    #[test]
    fn a_spelling_differing_by_letter_case_is_the_same_directory() {
        let root = TempDir::new().unwrap();
        fs::create_dir(root.path().join("shared")).unwrap();
        let mut spellings = DirectorySpellings::default();
        let first = spellings.of(&root.path().join("shared")).unwrap();

        let again = spellings.of(&root.path().join("SHARED"));

        assert_eq!(again.unwrap(), first);
    }
}
