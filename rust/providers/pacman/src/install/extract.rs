//! Extracting a package archive into the install prefix.
//!
//! devkitPro packages ship as `.pkg.tar.zst` or, for older entries,
//! `.pkg.tar.xz`; the compression is detected by magic bytes. Archive entries
//! are relocated under the prefix, which also resolves the hard links the
//! toolchain packages carry between their tool binaries.

use std::path::{Component, Path, PathBuf};

use ccpm_http::ByteLimit;
use tar::Archive;

use crate::decompress::{DecompressError, decompress, expands_past};
use crate::error::{Error, Result};
use crate::prefix::InstallPrefix;

/// Decompress and extract a package archive's data files into the prefix.
///
/// The `.PKGINFO`, `.MTREE`, `.BUILDINFO`, and `.INSTALL` metadata entries are
/// skipped; every other entry is unpacked under the prefix root.
/// Entries whose path would escape the prefix are skipped by the archive reader.
/// Nothing is written when the archive decompresses or unpacks to more than `limit`.
pub(crate) fn extract_package(
    archive: &[u8],
    prefix: &InstallPrefix,
    package: &str,
    limit: ByteLimit,
) -> Result<Vec<PathBuf>> {
    let fail = |source| Error::Extract {
        package: package.to_owned(),
        source,
    };
    let refused = |source| Error::PackageDecompress {
        package: package.to_owned(),
        source,
    };
    let decompressed = decompress(archive, limit).map_err(refused)?;
    if expands_past(&decompressed, limit).map_err(fail)? {
        return Err(refused(DecompressError::TooLarge { limit }));
    }
    let mut tar = Archive::new(decompressed.as_slice());
    let mut installed = Vec::new();
    for entry in tar.entries().map_err(fail)? {
        let mut entry = entry.map_err(fail)?;
        let entry_path = entry.path().map_err(fail)?.into_owned();
        if is_metadata(&entry_path) {
            continue;
        }
        if entry.unpack_in(prefix.root()).map_err(fail)? {
            installed.push(prefix.root().join(&entry_path));
        }
    }
    Ok(installed)
}

/// Whether an archive entry is package metadata rather than an installed file.
fn is_metadata(path: &Path) -> bool {
    matches!(
        path.components().next(),
        Some(Component::Normal(name)) if name.to_string_lossy().starts_with('.'),
    )
}

#[cfg(test)]
mod tests {
    use ccpm_http::DEFAULT_DECOMPRESSED_LIMIT;

    use super::*;
    use crate::decompress::sparse_archive;

    #[test]
    fn recognizes_metadata_entries() {
        assert!(is_metadata(Path::new(".PKGINFO")));
        assert!(is_metadata(Path::new(".MTREE")));
        assert!(is_metadata(Path::new(".BUILDINFO")));
        assert!(!is_metadata(Path::new("opt/devkitpro/devkitA64/bin/gcc")));
        assert!(!is_metadata(Path::new(
            "opt/devkitpro/libnx/include/switch.h"
        )));
    }

    #[test]
    fn writes_nothing_from_a_package_whose_entry_expands_past_the_limit() {
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gzip, &sparse_archive("opt/sparse", 1024 * 1024)).unwrap();
        let package = gzip.finish().unwrap();
        let temp = tempfile::TempDir::new().unwrap();
        let prefix = InstallPrefix::new(temp.path()).unwrap();

        let refused = extract_package(&package, &prefix, "pkg", ByteLimit::new(64 * 1024));

        assert!(
            matches!(
                refused,
                Err(Error::PackageDecompress {
                    source: DecompressError::TooLarge { .. },
                    ..
                }),
            ),
            "{refused:?}",
        );
        assert!(!prefix.root().join("opt").exists());
    }

    #[test]
    fn writes_nothing_from_a_package_over_the_limit() {
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, "opt/file", &b"hello"[..])
            .unwrap();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gzip, &tar.into_inner().unwrap()).unwrap();
        let package = gzip.finish().unwrap();

        let temp = tempfile::TempDir::new().unwrap();
        let prefix = InstallPrefix::new(temp.path()).unwrap();
        let refused = extract_package(&package, &prefix, "pkg", ByteLimit::new(4));
        assert!(matches!(
            refused,
            Err(Error::PackageDecompress {
                source: DecompressError::TooLarge { .. },
                ..
            }),
        ));
        assert!(!prefix.root().join("opt").exists());

        let installed = extract_package(&package, &prefix, "pkg", DEFAULT_DECOMPRESSED_LIMIT);
        assert_eq!(installed.unwrap(), [prefix.root().join("opt/file")]);
    }
}
