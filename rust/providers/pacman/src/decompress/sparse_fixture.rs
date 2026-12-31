//! A tar archive holding one sparse entry, for the tests of the unpacked size.

/// A plain tar whose single entry `path` holds no data and expands to `size` zeros.
pub(crate) fn sparse_archive(path: &str, size: u64) -> Vec<u8> {
    /// The octal digits of a numeric field of a tar header, then its end.
    fn octal(value: u64) -> [u8; 12] {
        let mut field = [0; 12];
        field[..11].copy_from_slice(format!("{value:011o}").as_bytes());
        field
    }

    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::GNUSparse);
    header.set_path(path).unwrap();
    header.set_mode(0o644);
    header.set_size(0);
    let gnu = header.as_gnu_mut().unwrap();
    // An empty block at the end of the file makes everything before it a hole.
    gnu.sparse[0].offset = octal(size);
    gnu.sparse[0].numbytes = octal(0);
    gnu.realsize = octal(size);
    header.set_cksum();

    let mut builder = tar::Builder::new(Vec::new());
    builder.append(&header, std::io::empty()).unwrap();
    builder.into_inner().unwrap()
}
