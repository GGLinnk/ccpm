//! Decompressing and walking a repository sync-database archive.

use std::io::Read;

use flate2::read::GzDecoder;
use tar::Archive;

use crate::error::{Error, Result};

/// The two-byte magic that prefixes a gzip stream.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Read the text of every `desc` entry in a repository sync-database archive.
///
/// A sync database is a tar archive, usually gzip-compressed, holding one
/// `<pkg>-<ver>/desc` text file per package.
pub(crate) fn read_desc_texts(db_bytes: &[u8], repository: &str) -> Result<Vec<String>> {
    let wrap = |source| Error::Database {
        repository: repository.to_owned(),
        source,
    };
    let mut texts = Vec::new();
    if db_bytes.starts_with(&GZIP_MAGIC) {
        collect_desc_texts(Archive::new(GzDecoder::new(db_bytes)), &mut texts).map_err(wrap)?;
    } else {
        collect_desc_texts(Archive::new(db_bytes), &mut texts).map_err(wrap)?;
    }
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
