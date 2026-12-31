//! A bound on a number of bytes.

use std::fmt;

/// The largest number of bytes an operation accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ByteLimit(u64);

impl ByteLimit {
    /// A limit of `bytes` bytes.
    pub const fn new(bytes: u64) -> Self {
        ByteLimit(bytes)
    }

    /// The limit in bytes.
    pub const fn bytes(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ByteLimit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_its_unit_when_displayed() {
        assert_eq!(ByteLimit::new(1024).to_string(), "1024 bytes");
    }
}
