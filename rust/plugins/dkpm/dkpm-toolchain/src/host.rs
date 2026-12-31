//! Host-platform helpers.

/// Append the host executable suffix to a tool name.
///
/// Yields `gcc.exe` on Windows hosts and `gcc` elsewhere, so tool paths are
/// correct regardless of which OS ccpm runs on.
pub(crate) fn exe_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}
