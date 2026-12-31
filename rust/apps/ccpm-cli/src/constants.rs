//! The constants of the command line.

/// Longest API token accepted, in bytes: it travels in one request header.
pub(crate) const MAX_TOKEN_BYTES: usize = 4096;

/// Bytes of the longest line ending a token is piped with.
pub(crate) const LINE_ENDING_BYTES: usize = "\r\n".len();

/// The mode of a file only its owner reads and writes.
#[cfg(unix)]
pub(crate) const OWNER_ONLY_MODE: u32 = 0o600;

/// A minimal Switch application source file.
pub(crate) const SOURCE_STUB: &str = "\
#include <cstdio>

#include <switch.h>

int main(int argc, char** argv) {
    consoleInit(NULL);
    printf(\"Hello from ccpm!\\n\");
    while (appletMainLoop()) {
        consoleUpdate(NULL);
    }
    consoleExit(NULL);
    return 0;
}
";
