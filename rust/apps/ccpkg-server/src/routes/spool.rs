//! A publish body held on disk while it arrives.

use std::io::{self, SeekFrom};

use tokio::io::{AsyncSeekExt, AsyncWriteExt};

/// The body of one publish, in a file of its own that no name reaches.
pub(super) struct Spool {
    file: tokio::fs::File,
    length: u64,
}

impl Spool {
    /// An empty spool over `file`.
    pub fn new(file: std::fs::File) -> Self {
        Spool {
            file: tokio::fs::File::from_std(file),
            length: 0,
        }
    }

    /// The bytes held.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// Add a piece of the body.
    ///
    /// # Errors
    ///
    /// A failure to write it.
    pub async fn append(&mut self, piece: &[u8]) -> io::Result<()> {
        self.file.write_all(piece).await?;
        self.length += piece.len() as u64;
        Ok(())
    }

    /// The file holding the whole body, ready to be read from its start.
    ///
    /// # Errors
    ///
    /// A write that had not landed yet.
    pub async fn into_file(mut self) -> io::Result<std::fs::File> {
        self.file.flush().await?;
        self.file.seek(SeekFrom::Start(0)).await?;
        Ok(self.file.into_std().await)
    }
}
