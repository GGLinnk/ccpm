//! A packaging backend recording artifacts to disk.

use std::fs;

use ccpm_backend::{
    BuiltFile, Diagnostic, PackageRequest, PackagingBackend, Result as BackendResult,
};
use ccpm_core::BackendKind;

/// A packaging backend that records artifacts to disk.
pub(super) struct MockPackaging;

impl PackagingBackend for MockPackaging {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn package(&self, request: &PackageRequest) -> BackendResult<BuiltFile> {
        let artifact = request
            .output_dir
            .join(format!("{}.nro", request.package_name));
        fs::write(&artifact, b"artifact").unwrap();
        Ok(BuiltFile {
            path: artifact,
            diagnostics: vec![Diagnostic {
                tool: "packager".to_owned(),
                text: format!("packaged {}", request.package_name),
            }],
        })
    }
}
