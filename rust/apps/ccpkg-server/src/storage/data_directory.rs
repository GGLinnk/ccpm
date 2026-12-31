//! The registry's on-disk layout.
//!
//! A registry's data directory holds `index/` (the sparse-index files, one
//! per package, in cargo's bucketed layout) and `archives/` (the package
//! archives, one directory per package).

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ccpm_ccpkg::{IndexRecord, index_path};

use crate::error::{Error, Result};
use crate::storage::{AddOutcome, YankOutcome};
use crate::validate::check_record;

/// The data directory of a running registry.
///
/// Cloning shares the write lock, so every clone serializes its index read-modify-write sequences.
/// Publishes, yanks and the mirror worker are such clones.
///
/// Reads stay lock-free: a write lands by renaming a temporary file over its target.
/// A reader therefore observes the old file or the new one, never a partly written one.
#[derive(Debug, Clone)]
pub struct Storage {
    root: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

impl Storage {
    /// Open the storage rooted at `root`, creating its directory tree.
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.to_path_buf();
        for subdirectory in ["index", "archives"] {
            create_dir(&root.join(subdirectory))?;
        }
        Ok(Storage {
            root,
            write_lock: Arc::new(Mutex::new(())),
        })
    }

    /// The index file of a package.
    fn index_file(&self, name: &str) -> PathBuf {
        self.root.join("index").join(index_path(name))
    }

    /// The archive file of a package version.
    fn archive_file(&self, name: &str, version: &str) -> PathBuf {
        self.root
            .join("archives")
            .join(name)
            .join(format!("{name}-{version}.tar.zst"))
    }

    /// The raw newline-delimited JSON of a package's index file.
    pub fn read_index_raw(&self, name: &str) -> Result<Option<String>> {
        match fs::read_to_string(self.index_file(name)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::Io {
                operation: "reading the index of",
                path: self.index_file(name),
                source,
            }),
        }
    }

    /// The parsed records of a package, oldest first; empty when unpublished.
    pub fn read_index(&self, name: &str) -> Result<Vec<IndexRecord>> {
        let Some(text) = self.read_index_raw(name)? else {
            return Ok(Vec::new());
        };
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                serde_json::from_str(line).map_err(|source| Error::Index {
                    name: name.to_owned(),
                    source,
                })
            })
            .collect()
    }

    /// Atomically add a new version and its archive to a package, unless that version exists.
    ///
    /// The record is checked first, so that no writer names a file outside the registry.
    /// Names differing only by letter case share an index, so one of them alone holds it.
    /// The registry write lock serializes it, so concurrent publishes and mirror runs lose no record.
    pub fn add_version(&self, record: IndexRecord, archive: &[u8]) -> Result<AddOutcome> {
        if let Err(refused) = check_record(&record) {
            return Ok(AddOutcome::Refused(refused));
        }
        let _guard = self.lock_writes();
        let mut records = self.read_index(&record.name)?;
        if !records.iter().any(|existing| existing.name == record.name)
            && let Some(other) = records.first()
        {
            return Ok(AddOutcome::NameTaken {
                existing: other.name.clone(),
            });
        }
        if records.iter().any(|existing| existing.vers == record.vers) {
            return Ok(AddOutcome::AlreadyPresent);
        }
        self.store_archive(&record.name, &record.vers, archive)?;
        let name = record.name.clone();
        records.push(record);
        self.write_index(&name, &records)?;
        Ok(AddOutcome::Added)
    }

    /// Atomically set or clear a published version's yank flag, under the registry write lock.
    pub fn set_yank(&self, name: &str, version: &str, yanked: bool) -> Result<YankOutcome> {
        let _guard = self.lock_writes();
        let mut records = self.read_index(name)?;
        let Some(record) = records
            .iter_mut()
            .find(|record| record.name == name && record.vers == version)
        else {
            return Ok(YankOutcome::NotFound);
        };
        record.yanked = yanked;
        self.write_index(name, &records)?;
        Ok(YankOutcome::Done)
    }

    /// Hold the write lock for one read-modify-write sequence.
    ///
    /// Every write lands by a rename and the lock holds no value, so a panic leaves nothing to repair.
    fn lock_writes(&self) -> MutexGuard<'_, ()> {
        self.write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Replace a package's index file with `records`, atomically.
    ///
    /// Private: every mutation goes through [`Storage::add_version`] or
    /// [`Storage::set_yank`], so the write lock is never bypassed.
    fn write_index(&self, name: &str, records: &[IndexRecord]) -> Result<()> {
        let path = self.index_file(name);
        if let Some(parent) = path.parent() {
            create_dir(parent)?;
        }
        let mut text = String::new();
        for record in records {
            let line = serde_json::to_string(record).map_err(|source| Error::Index {
                name: name.to_owned(),
                source,
            })?;
            text.push_str(&line);
            text.push('\n');
        }
        write_atomic(&path, text.as_bytes()).map_err(|source| Error::Io {
            operation: "writing the index of",
            path,
            source,
        })
    }

    /// Store a package version's archive, atomically.
    fn store_archive(&self, name: &str, version: &str, bytes: &[u8]) -> Result<()> {
        let path = self.archive_file(name, version);
        if let Some(parent) = path.parent() {
            create_dir(parent)?;
        }
        write_atomic(&path, bytes).map_err(|source| Error::Io {
            operation: "writing the archive of",
            path,
            source,
        })
    }

    /// Open a package version's archive, if stored, with its length.
    pub fn open_archive(&self, name: &str, version: &str) -> Result<Option<(fs::File, u64)>> {
        let path = self.archive_file(name, version);
        let opened = fs::File::open(&path).and_then(|file| {
            let length = file.metadata()?.len();
            Ok((file, length))
        });
        match opened {
            Ok(archive) => Ok(Some(archive)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::Io {
                operation: "reading the archive of",
                path,
                source,
            }),
        }
    }

    /// A file of the data directory that no name reaches, gone once closed.
    pub fn upload_file(&self) -> Result<fs::File> {
        tempfile::tempfile_in(&self.root).map_err(|source| Error::Io {
            operation: "creating a file for an upload in",
            path: self.root.clone(),
            source,
        })
    }

    /// Every package name present in the index, sorted.
    pub fn list_packages(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        collect_index_files(&self.root.join("index"), &mut names)?;
        names.sort();
        Ok(names)
    }
}

/// Collect the name of every index file under `dir`, recursing into buckets.
fn collect_index_files(dir: &Path, names: &mut Vec<String>) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(Error::Io {
                operation: "listing",
                path: dir.to_path_buf(),
                source,
            });
        }
    };
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            operation: "listing",
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect_index_files(&path, names)?;
        } else if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            // Skip the hidden temp files written by `write_atomic`; a package
            // name never begins with a dot, so this only ever drops temps.
            if !name.starts_with('.') {
                names.push(name.to_owned());
            }
        }
    }
    Ok(())
}

/// Create a directory and every missing parent.
fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|source| Error::Io {
        operation: "creating",
        path: path.to_path_buf(),
        source,
    })
}

/// Write bytes to `path` atomically: write a sibling temp file, then rename it
/// over the target. A concurrent reader therefore never sees a half-written
/// file. The temp name is hidden (leading dot) and process-scoped; the index
/// walk skips dot-files so a stray temp never appears as a package.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("entry");
    let temp = directory.join(format!(".{file_name}.{}.tmp", std::process::id()));
    fs::write(&temp, bytes)?;
    // rename overwrites the destination atomically on the same filesystem on
    // both Unix and Windows; the temp sits beside the target to guarantee it.
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn record(name: &str, vers: &str) -> IndexRecord {
        IndexRecord {
            name: name.to_owned(),
            vers: vers.to_owned(),
            deps: Vec::new(),
            cksum: "00".to_owned(),
            links: None,
            yanked: false,
        }
    }

    #[test]
    fn add_version_is_idempotent_per_version() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();

        assert!(matches!(
            storage
                .add_version(record("switch-glm", "1.0.0"), b"a")
                .unwrap(),
            AddOutcome::Added,
        ));
        assert!(matches!(
            storage
                .add_version(record("switch-glm", "1.0.0"), b"a")
                .unwrap(),
            AddOutcome::AlreadyPresent,
        ));
        assert_eq!(storage.read_index("switch-glm").unwrap().len(), 1);
    }

    #[test]
    fn set_yank_marks_and_reports_missing() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        storage
            .add_version(record("switch-glm", "1.0.0"), b"a")
            .unwrap();

        assert!(matches!(
            storage.set_yank("switch-glm", "1.0.0", true).unwrap(),
            YankOutcome::Done,
        ));
        assert!(storage.read_index("switch-glm").unwrap()[0].yanked);
        assert!(matches!(
            storage.set_yank("switch-glm", "9.9.9", true).unwrap(),
            YankOutcome::NotFound,
        ));
    }

    #[test]
    fn a_writer_that_panicked_does_not_stop_the_next_ones() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        let failing = storage.clone();
        let panicked = thread::spawn(move || {
            let _guard = failing.write_lock.lock().unwrap();
            panic!("a writer failing while it holds the lock");
        })
        .join();
        assert!(panicked.is_err());

        assert!(matches!(
            storage
                .add_version(record("switch-glm", "1.0.0"), b"a")
                .unwrap(),
            AddOutcome::Added,
        ));
        assert!(matches!(
            storage.set_yank("switch-glm", "1.0.0", true).unwrap(),
            YankOutcome::Done,
        ));
    }

    /// Every file under `directory`.
    fn files_under(directory: &Path) -> Vec<PathBuf> {
        fs::read_dir(directory)
            .unwrap()
            .flat_map(|entry| {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files_under(&path)
                } else {
                    vec![path]
                }
            })
            .collect()
    }

    #[test]
    fn writes_nothing_for_a_name_or_version_that_leaves_the_registry() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(&temp.path().join("a").join("b").join("data")).unwrap();

        for (name, version) in [("../../../escaped", "1.0.0"), ("kept", "../../x")] {
            let outcome = storage.add_version(record(name, version), b"a").unwrap();

            assert!(
                matches!(outcome, AddOutcome::Refused(_)),
                "{name} {version}"
            );
        }
        assert_eq!(files_under(temp.path()), Vec::<PathBuf>::new());
    }

    #[test]
    fn one_letter_case_of_a_name_holds_its_index() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        storage.add_version(record("foo", "1.0.0"), b"a").unwrap();

        let other = storage.add_version(record("FOO", "3.0.0"), b"a").unwrap();
        let same = storage.add_version(record("foo", "2.0.0"), b"a").unwrap();

        assert!(matches!(
            other,
            AddOutcome::NameTaken { existing } if existing == "foo",
        ));
        assert!(matches!(same, AddOutcome::Added));
        assert!(matches!(
            storage.set_yank("FOO", "1.0.0", true).unwrap(),
            YankOutcome::NotFound,
        ));
        let names: Vec<String> = storage
            .read_index("foo")
            .unwrap()
            .into_iter()
            .map(|record| record.name)
            .collect();
        assert_eq!(names, ["foo", "foo"]);
    }

    #[test]
    fn a_reader_beside_a_writer_meets_no_write_half_done() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        storage
            .add_version(record("switch-glm", "1.0.0"), b"a")
            .unwrap();

        thread::scope(|scope| {
            let writer = scope.spawn(|| {
                for index in 1..64u32 {
                    storage
                        .add_version(record("switch-glm", &format!("1.0.{index}")), b"a")
                        .unwrap();
                }
            });
            while !writer.is_finished() {
                assert!(!storage.read_index("switch-glm").unwrap().is_empty());
                assert!(
                    storage
                        .open_archive("switch-glm", "1.0.0")
                        .unwrap()
                        .is_some()
                );
            }
        });
    }

    // The write lock must serialize concurrent read-modify-write sequences;
    // without it, racing appends to one package's index lose records.
    #[test]
    fn concurrent_add_version_loses_no_records() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        let versions = 32u32;

        thread::scope(|scope| {
            for index in 0..versions {
                let storage = storage.clone();
                scope.spawn(move || {
                    storage
                        .add_version(record("switch-glm", &format!("1.0.{index}")), b"a")
                        .unwrap();
                });
            }
        });

        assert_eq!(
            storage.read_index("switch-glm").unwrap().len(),
            versions as usize,
        );
    }
}
