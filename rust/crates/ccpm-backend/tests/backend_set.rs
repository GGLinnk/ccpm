//! Verifies the capability traits are object-safe and compose into a
//! `BackendSet`, using stub implementations that mirror the Rust backend.

use std::path::{Path, PathBuf};

use ccpm_backend::{
    AppMetadata, BackendSet, BuildBackend, BuiltFile, CompileUnit, DebugBackend, Error, LinkSpec,
    PackageBackend, PackageMeta, PackageRequest, PackagingBackend, PinnedPackage, Result,
};
use ccpm_core::BackendKind;

/// A backend that supports nothing, like the Rust backend stubs.
struct Unsupported;

fn unsupported(capability: &'static str) -> Error {
    Error::BackendUnsupported {
        backend: BackendKind::rust(),
        capability,
    }
}

impl PackageBackend for Unsupported {
    fn kind(&self) -> BackendKind {
        BackendKind::rust()
    }
    fn refresh_indexes(&self) -> Result<()> {
        Err(unsupported("refresh_indexes"))
    }
    fn search(&self, _query: &str) -> Result<Vec<PackageMeta>> {
        Err(unsupported("search"))
    }
    fn resolved_meta(&self, _name: &str) -> Result<Option<PackageMeta>> {
        Err(unsupported("resolved_meta"))
    }
    fn installed(&self, _name: &str) -> Result<Option<PinnedPackage>> {
        Err(unsupported("installed"))
    }
    fn ensure_installed(&self, _packages: &[String]) -> Result<()> {
        Err(unsupported("ensure_installed"))
    }
    fn install(&self, _packages: &[PinnedPackage]) -> Result<()> {
        Err(unsupported("install"))
    }
}

impl BuildBackend for Unsupported {
    fn kind(&self) -> BackendKind {
        BackendKind::rust()
    }
    fn compile(&self, _unit: &CompileUnit) -> Result<BuiltFile> {
        Err(unsupported("compile"))
    }
    fn archive(&self, _objects: &[PathBuf], _output: &Path) -> Result<BuiltFile> {
        Err(unsupported("archive"))
    }
    fn link(&self, _objects: &[PathBuf], _spec: &LinkSpec) -> Result<BuiltFile> {
        Err(unsupported("link"))
    }
    fn embed_data(&self, _data_file: &Path, _object: &Path) -> Result<BuiltFile> {
        Err(unsupported("embed_data"))
    }
}

impl PackagingBackend for Unsupported {
    fn kind(&self) -> BackendKind {
        BackendKind::rust()
    }
    fn package(&self, _request: &PackageRequest) -> Result<BuiltFile> {
        Err(unsupported("package"))
    }
}

impl DebugBackend for Unsupported {
    fn kind(&self) -> BackendKind {
        BackendKind::rust()
    }
    fn deploy(&self, _nro: &Path, _host: Option<&str>) -> Result<()> {
        Err(unsupported("deploy"))
    }
    fn attach_gdb(&self, _nro: &Path) -> Result<()> {
        Err(unsupported("attach_gdb"))
    }
}

#[test]
fn backend_set_holds_and_dispatches_each_capability() {
    let set = BackendSet::new(
        Box::new(Unsupported),
        Box::new(Unsupported),
        Box::new(Unsupported),
        Box::new(Unsupported),
    );

    assert_eq!(set.build().kind(), BackendKind::rust());
    assert!(matches!(
        set.package().refresh_indexes(),
        Err(Error::BackendUnsupported {
            capability: "refresh_indexes",
            ..
        }),
    ));
    assert!(matches!(
        set.packaging().package(&PackageRequest {
            executable: PathBuf::from("app.elf"),
            output_dir: PathBuf::from("target"),
            package_name: "app".to_owned(),
            metadata: AppMetadata {
                title: "App".to_owned(),
                author: "Author".to_owned(),
                version: "1.0.0".to_owned(),
            },
            icon: None,
            bundle_dir: None,
        }),
        Err(Error::BackendUnsupported { .. }),
    ));
    assert!(matches!(
        set.debug().attach_gdb(Path::new("app.nro")),
        Err(Error::BackendUnsupported { .. }),
    ));
}
