//! The size a tar archive takes once unpacked.

use std::io;

use ccpm_http::ByteLimit;
use tar::Archive;

/// Whether the entries of the tar `bytes` unpack to more than `limit`.
///
/// A sparse entry stands for more bytes than the archive holds of it.
pub(crate) fn expands_past(bytes: &[u8], limit: ByteLimit) -> io::Result<bool> {
    let mut unpacked = 0_u64;
    for entry in Archive::new(bytes).entries()? {
        unpacked = unpacked.saturating_add(entry?.size());
        if unpacked > limit.bytes() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decompress::sparse_archive;

    #[test]
    fn counts_what_an_entry_unpacks_to_up_to_exactly_the_limit() {
        let archive = sparse_archive("sparse", 1024 * 1024);

        assert!(!expands_past(&archive, ByteLimit::new(1024 * 1024)).unwrap());
        assert!(expands_past(&archive, ByteLimit::new(1024 * 1024 - 1)).unwrap());
    }
}
