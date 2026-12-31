//! Decompressing and walking a repository sync-database archive.

use std::io::Read;

use ccpm_http::ByteLimit;
use tar::Archive;

use crate::decompress::{Compression, decompress};
use crate::error::{Error, Result};

/// Read the text of every `desc` entry in a repository sync-database archive.
///
/// A sync database is a tar archive, usually gzip-compressed, holding one
/// `<pkg>-<ver>/desc` text file per package.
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
    let mut texts = Vec::new();
    collect_desc_texts(Archive::new(tar_bytes), &mut texts).map_err(|source| Error::Database {
        repository: repository.to_owned(),
        source,
    })?;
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
