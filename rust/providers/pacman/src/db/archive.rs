//! Decompressing and walking a repository sync-database archive.

use std::io::Read;

use ccpm_http::ByteLimit;
use tar::Archive;

use crate::decompress::{Compression, DecompressError, decompress, expands_past};
use crate::error::{Error, Result};

/// Read the text of every `desc` entry in a repository sync-database archive.
///
/// A sync database is a tar archive, usually gzip-compressed, holding one
/// `<pkg>-<ver>/desc` text file per package.
/// A database that decompresses or unpacks to more than `limit` is refused.
pub(crate) fn read_desc_texts(
    db_bytes: &[u8],
    repository: &str,
    limit: ByteLimit,
) -> Result<Vec<String>> {
    let decompressed;
    let tar_bytes = if Compression::detect(db_bytes) == Some(Compression::Gzip) {
        decompressed = decompress(db_bytes, limit).map_err(|source| Error::DatabaseDecompress {
            repository: repository.to_owned(),
            source,
        })?;
        decompressed.as_slice()
    } else {
        db_bytes
    };
    let unreadable = |source| Error::Database {
        repository: repository.to_owned(),
        source,
    };
    if expands_past(tar_bytes, limit).map_err(unreadable)? {
        return Err(Error::DatabaseDecompress {
            repository: repository.to_owned(),
            source: DecompressError::TooLarge { limit },
        });
    }
    let mut texts = Vec::new();
    collect_desc_texts(Archive::new(tar_bytes), &mut texts).map_err(unreadable)?;
    Ok(texts)
}

/// Walk a tar archive, reading the text of every entry named `desc`.
fn collect_desc_texts<R: Read>(
    mut archive: Archive<R>,
    texts: &mut Vec<String>,
) -> std::io::Result<()> {
    for entry in archive.entries()? {
        let mut entry = entry?;
        let is_desc = entry.path()?.file_name() == Some("desc".as_ref());
        if is_desc {
            let mut text = String::new();
            entry.read_to_string(&mut text)?;
            texts.push(text);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decompress::sparse_archive;

    #[test]
    fn refuses_an_entry_expanding_past_the_limit() {
        let limit = ByteLimit::new(64 * 1024);
        let database = sparse_archive("pkg-1.0-1/desc", 1024 * 1024);

        let refused = read_desc_texts(&database, "dkp-libs", limit);

        assert!(
            matches!(
                refused,
                Err(Error::DatabaseDecompress {
                    source: DecompressError::TooLarge { .. },
                    ..
                }),
            ),
            "{:?}",
            refused.map(|texts| texts.iter().map(String::len).collect::<Vec<_>>()),
        );
    }
}
