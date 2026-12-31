//! The tool steps a test can interrupt.

/// A tool step a test can interrupt while it writes its output.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Compile,
    Archive,
    Link,
}
