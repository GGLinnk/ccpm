//! Replies a plugin sends back to the host.

use ccpm_backend::{BuiltFile, PackageMeta, PinnedPackage};
use ccpm_toolchain::ToolchainDescription;
use serde::{Deserialize, Serialize};

use crate::error::RemoteError;

/// The successful result of a [`Request`](crate::Request).
///
/// One variant covers each result shape the capability traits return; the
/// host matches the variant it expects for the request it sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Reply {
    /// An operation that yields no value succeeded.
    Done,
    /// A captured toolchain description.
    Toolchain(ToolchainDescription),
    /// A package listing, as returned by a search.
    Packages(Vec<PackageMeta>),
    /// A package-metadata lookup result.
    ResolvedMeta(Option<PackageMeta>),
    /// The installed copy of a package, none when it is not installed.
    Installed(Option<PinnedPackage>),
    /// A file the plugin made, object, library, executable or artifact, and its diagnostics.
    Built(BuiltFile),
}

/// A plugin's answer to a [`Request`](crate::Request): a [`Reply`] on success
/// or a [`RemoteError`] on failure.
pub type Response = core::result::Result<Reply, RemoteError>;

#[cfg(test)]
mod tests {
    use ccpm_backend::PackageMeta;

    use super::*;
    use crate::frame::{read_message, write_message};

    #[test]
    fn response_ok_survives_a_frame_round_trip() {
        let response: Response = Ok(Reply::ResolvedMeta(Some(PackageMeta {
            name: "switch-deko3d".to_owned(),
            version: "0.5.0-1".to_owned(),
            checksum: None,
            depends: vec!["switch-glm".to_owned()],
        })));
        let mut buffer = Vec::new();
        write_message(&mut buffer, &response).unwrap();

        let mut cursor = buffer.as_slice();
        let read: Response = read_message(&mut cursor).unwrap();
        assert_eq!(read, response);
    }

    #[test]
    fn response_err_survives_a_frame_round_trip() {
        let response: Response = Err(RemoteError::failed("dkp-pacman is unavailable"));
        let mut buffer = Vec::new();
        write_message(&mut buffer, &response).unwrap();

        let mut cursor = buffer.as_slice();
        let read: Response = read_message(&mut cursor).unwrap();
        assert_eq!(read, response);
    }
}
