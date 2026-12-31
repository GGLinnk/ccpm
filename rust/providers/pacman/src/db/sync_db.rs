//! An in-memory index of one or more repository sync databases.

use std::collections::BTreeMap;

use ccpm_http::ByteLimit;

use crate::db::archive::read_desc_texts;
use crate::db::desc::PackageDesc;
use crate::error::{Error, Result};

/// An in-memory index of package descriptors and group memberships.
///
/// Packages are keyed by name; groups map to their member package names.
#[derive(Debug, Clone, Default)]
pub struct SyncDb {
    by_name: BTreeMap<String, PackageDesc>,
    groups: BTreeMap<String, Vec<String>>,
}

impl SyncDb {
    /// Build an index from already-parsed descriptors.
    pub fn from_descs(descs: impl IntoIterator<Item = PackageDesc>) -> Self {
        let mut db = SyncDb::default();
        for desc in descs {
            db.insert(desc);
        }
        db
    }

    /// Build an index by decompressing and parsing a sync-database archive.
    ///
    /// A compressed database that decompresses to more than `limit` is refused.
    pub(crate) fn from_db_bytes(
        db_bytes: &[u8],
        repository: &str,
        limit: ByteLimit,
    ) -> Result<Self> {
        let mut db = SyncDb::default();
        for text in read_desc_texts(db_bytes, repository, limit)? {
            let desc = PackageDesc::parse(&text).map_err(|field| Error::Desc {
                repository: repository.to_owned(),
                field,
            })?;
            db.insert(desc);
        }
        Ok(db)
    }

    /// Merge another index into this one; entries already present win.
    pub(crate) fn merge(&mut self, other: SyncDb) {
        for desc in other.by_name.into_values() {
            if !self.by_name.contains_key(&desc.name) {
                self.insert(desc);
            }
        }
    }

    /// Index one descriptor and its group memberships.
    fn insert(&mut self, desc: PackageDesc) {
        for group in &desc.groups {
            let members = self.groups.entry(group.clone()).or_default();
            if !members.contains(&desc.name) {
                members.push(desc.name.clone());
            }
        }
        self.by_name.insert(desc.name.clone(), desc);
    }

    /// The descriptor of a package, if indexed.
    pub fn get(&self, name: &str) -> Option<&PackageDesc> {
        self.by_name.get(name)
    }

    /// Whether a package is indexed.
    pub fn contains(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// Whether a name is a known group.
    pub fn is_group(&self, name: &str) -> bool {
        self.groups.contains_key(name)
    }

    /// The member package names of a group.
    pub fn group_members(&self, name: &str) -> &[String] {
        self.groups.get(name).map_or(&[], Vec::as_slice)
    }

    /// Every indexed descriptor, ordered by name.
    pub fn iter(&self) -> impl Iterator<Item = &PackageDesc> {
        self.by_name.values()
    }

    /// Every descriptor whose name contains `query`.
    pub fn search<'a>(&'a self, query: &'a str) -> impl Iterator<Item = &'a PackageDesc> {
        self.by_name
            .values()
            .filter(move |desc| desc.name.contains(query))
    }

    /// The number of indexed packages.
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    /// Whether the index holds no packages.
    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use ccpm_http::DEFAULT_DECOMPRESSED_LIMIT;

    use super::*;

    fn desc(name: &str, groups: &[&str], depends: &[&str]) -> PackageDesc {
        PackageDesc {
            name: name.to_owned(),
            version: "1.0.0-1".to_owned(),
            file_name: format!("{name}-1.0.0-1-any.pkg.tar.zst"),
            sha256: "0".repeat(64),
            groups: groups.iter().map(|g| (*g).to_owned()).collect(),
            depends: depends.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    #[test]
    fn indexes_packages_and_groups() {
        let db = SyncDb::from_descs([
            desc("switch-glm", &["switch-portlibs"], &[]),
            desc("switch-mesa", &["switch-portlibs"], &["switch-glm"]),
        ]);
        assert_eq!(db.len(), 2);
        assert!(db.contains("switch-glm"));
        assert!(db.is_group("switch-portlibs"));
        assert_eq!(db.group_members("switch-portlibs").len(), 2);
        assert_eq!(db.get("switch-mesa").unwrap().depends, ["switch-glm"]);
    }

    #[test]
    fn merge_keeps_existing_entries() {
        let mut db = SyncDb::from_descs([desc("libnx", &[], &[])]);
        let mut other = SyncDb::from_descs([desc("libnx", &["dup"], &[])]);
        other.insert(desc("switch-tools", &[], &[]));
        db.merge(other);
        assert_eq!(db.len(), 2);
        // The pre-existing `libnx` entry wins, so the `dup` group is not added.
        assert!(!db.is_group("dup"));
    }

    /// A minimal version 2 `desc` entry for a single package.
    const LIBNX_DESC: &str = "%FILENAME%
libnx-4.0.0-1-any.pkg.tar.zst

%NAME%
libnx

%BASE%
libnx

%VERSION%
4.0.0-1

%CSIZE%
100

%ISIZE%
0

%SHA256SUM%
b5bb9d8014a0f9b1d61e21e796d78dccdf1352f23cd32812f4850b878ae4944c

%ARCH%
any

%BUILDDATE%
1729181726

%PACKAGER%
devkitPro builder <bot@devkitpro.org>

";

    #[test]
    fn parses_a_gzip_compressed_sync_database() {
        use std::io::Write;

        let desc_bytes = LIBNX_DESC.as_bytes();
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(desc_bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, "libnx-4.0.0-1/desc", desc_bytes)
            .unwrap();
        let tar_bytes = tar.into_inner().unwrap();

        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(&tar_bytes).unwrap();
        let db_bytes = gzip.finish().unwrap();

        let refused = SyncDb::from_db_bytes(&db_bytes, "dkp-libnx", ByteLimit::new(16));
        assert!(matches!(refused, Err(Error::DatabaseDecompress { .. })));

        let db = SyncDb::from_db_bytes(&db_bytes, "dkp-libnx", DEFAULT_DECOMPRESSED_LIMIT).unwrap();
        assert_eq!(db.len(), 1);
        let libnx = db.get("libnx").expect("libnx is indexed");
        assert_eq!(libnx.version, "4.0.0-1");
        assert_eq!(libnx.file_name, "libnx-4.0.0-1-any.pkg.tar.zst");
    }
}
