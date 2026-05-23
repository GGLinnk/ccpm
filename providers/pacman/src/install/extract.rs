//! Extracting a package archive into the install prefix.
//!
//! devkitPro packages ship as `.pkg.tar.zst` or, for older entries,
//! `.pkg.tar.xz`; the compression is detected by magic bytes. Archive entries
//! are relocated under the prefix, which also resolves the hard links the
//! toolchain packages carry between their tool binaries.

use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use ruzstd::decoding::StreamingDecoder;
use tar::Archive;

use crate::error::{Error, Result};
use crate::prefix::InstallPrefix;

/// Decompress and extract a package archive's data files into the prefix.
///
/// The `.PKGINFO`, `.MTREE`, `.BUILDINFO`, and `.INSTALL` metadata entries are
/// skipped; every other entry is unpacked under the prefix root. Entries whose
/// path would escape the prefix are skipped by the archive reader.
pub(crate) fn extract_package(
    archive: &[u8],
    prefix: &InstallPrefix,
    package: &str,
) -> Result<Vec<PathBuf>> {
    let fail = |source| Error::Extract {
        package: package.to_owned(),
        source,
    };
    let decompressed = decompress(archive, package)?;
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

/// Decompress a package archive, detecting zstd, xz, or gzip by magic bytes.
fn decompress(archive: &[u8], package: &str) -> Result<Vec<u8>> {
    let fail = |source| Error::Extract {
        package: package.to_owned(),
        source,
    };
    let mut output = Vec::new();
    match archive {
        [0x28, 0xb5, 0x2f, 0xfd, ..] => {
            let mut decoder =
                StreamingDecoder::new(archive).map_err(|error| fail(io::Error::other(error)))?;
            decoder.read_to_end(&mut output).map_err(fail)?;
        }
        [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00, ..] => {
            let mut input = archive;
            lzma_rs::xz_decompress(&mut input, &mut output)
                .map_err(|error| fail(io::Error::other(error)))?;
        }
        [0x1f, 0x8b, ..] => {
            GzDecoder::new(archive)
                .read_to_end(&mut output)
                .map_err(fail)?;
        }
        _ => {
            return Err(fail(io::Error::other(
                "unrecognized package compression (expected zstd, xz, or gzip)",
            )));
        }
    }
    Ok(output)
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
    use super::*;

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
    fn rejects_an_unrecognized_compression() {
        assert!(matches!(
            decompress(b"not a compressed archive", "pkg"),
            Err(Error::Extract { .. }),
        ));
    }
}
