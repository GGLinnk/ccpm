//! The build orchestrator.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::{
    AppMetadata, BackendSet, BuildBackend, CompileLanguage, CompileUnit, LinkSpec, PackageRequest,
};
use ccpm_core::Profile;
use ccpm_manifest::{BuildConfig, Dependency, LockedSource, Package, PackageKind};
use ccpm_toolchain::Toolchain;
use ccpm_workspace::LoadedPackage;
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::layout::BuildLayout;
use crate::{fingerprint, flags, sources};

/// The inputs to a build.
pub struct BuildRequest<'a> {
    /// The application package to build.
    pub package: &'a LoadedPackage,
    /// The profile to build.
    pub profile: Profile,
    /// The build toolchain.
    pub toolchain: &'a dyn Toolchain,
    /// The backends executing each capability.
    pub backends: &'a BackendSet,
}

/// The outcome of a successful build.
#[derive(Debug, Clone)]
pub struct BuildReport {
    /// The produced artifact.
    pub artifact: PathBuf,
    /// The linked ELF.
    pub elf: PathBuf,
    /// The number of translation units compiled this run.
    pub compiled: usize,
    /// The number of translation units already up to date.
    pub up_to_date: usize,
}

/// Build an application package end to end, producing an NRO.
pub fn build(request: &BuildRequest<'_>) -> Result<BuildReport> {
    let manifest = request.package.manifest();
    let app_dir = request.package.root();
    let package = manifest
        .package
        .as_ref()
        .filter(|package| package.kind == PackageKind::App)
        .ok_or_else(|| Error::NotAnApplication {
            manifest_path: request.package.manifest_path().to_path_buf(),
        })?;

    let _span =
        tracing::info_span!("build", package = %package.name, profile = ?request.profile).entered();

    // Resolve dependencies and write the lockfile.
    let build_target = request.toolchain.target();
    let target_dependencies = manifest.dependencies_for(&build_target);
    let lockfile =
        ccpm_resolver::resolve(manifest, app_dir, &build_target, request.backends.package())?;
    lockfile.write_to_path(app_dir.join("ccpm.lock"))?;

    // Verify every required registry package is installed.
    let registry_packages: Vec<String> = lockfile
        .packages
        .iter()
        .filter(|locked| matches!(locked.source, LockedSource::Registry { .. }))
        .map(|locked| locked.name.clone())
        .collect();
    request
        .backends
        .package()
        .ensure_installed(&registry_packages)?;

    // Discover sources, including source-merged libraries.
    let mut source_files = sources::discover_app_sources(&package.build, app_dir)?;
    let merged = sources::merged_libraries(manifest, app_dir, &build_target)?;
    source_files.extend(merged.sources);

    let layout = BuildLayout::new(app_dir, &build_target, request.profile);
    create_dir(&layout.object_dir())?;

    // Assemble the include search path.
    let mut include_dirs: Vec<PathBuf> = package
        .build
        .includes
        .iter()
        .map(|dir| app_dir.join(dir))
        .collect();
    include_dirs.extend(merged.include_dirs);
    include_dirs.extend(request.toolchain.system_include_dirs());

    // Compose flags.
    let profile_config = request.package.effective_profile(request.profile);
    let base_flags =
        flags::arch_and_profile_flags(request.profile, &profile_config, request.toolchain);
    let cxx_flags = flags::cxx_only_flags(&package.build);
    let c_flags = flags::c_only_flags(&package.build);
    let mut defines = flags::all_defines(&package.build, request.toolchain);
    defines.extend(flags::target_backend_defines(
        &request.toolchain.target(),
        &request.backends.build().kind(),
    ));

    // A compile-flag change forces every unit to be rebuilt.
    let language_flags: Vec<String> = cxx_flags.iter().chain(c_flags.iter()).cloned().collect();
    let fingerprint_value =
        compose_fingerprint(&base_flags, &language_flags, &defines, &include_dirs);
    let forced =
        fingerprint::read(&layout.fingerprint()).as_deref() != Some(fingerprint_value.as_str());

    // Build the compile units.
    let units: Vec<CompileUnit> = source_files
        .iter()
        .map(|source| {
            let mut unit_flags = base_flags.clone();
            match source.language {
                CompileLanguage::Cpp => unit_flags.extend(cxx_flags.iter().cloned()),
                CompileLanguage::C => unit_flags.extend(c_flags.iter().cloned()),
            }
            CompileUnit {
                source: source.path.clone(),
                object: layout.object_for(&source.path),
                language: source.language,
                include_dirs: include_dirs.clone(),
                defines: defines.clone(),
                flags: unit_flags,
            }
        })
        .collect();

    // Compile in parallel, skipping units that are already up to date.
    let build_backend = request.backends.build();
    let stale: Vec<&CompileUnit> = units
        .iter()
        .filter(|unit| forced || fingerprint::is_stale(&unit.source, &unit.object))
        .collect();
    let compiled = stale.len();
    let up_to_date = units.len() - compiled;
    tracing::info!(
        compiling = compiled,
        up_to_date,
        units = units.len(),
        "compiling translation units",
    );
    stale
        .par_iter()
        .map(|unit| {
            tracing::debug!(source = %unit.source.display(), "compiling unit");
            build_backend.compile(unit).map(|_| ())
        })
        .collect::<core::result::Result<Vec<()>, ccpm_backend::Error>>()?;

    // Embed raw data files and collect every object to link.
    let mut objects: Vec<PathBuf> = units.iter().map(|unit| unit.object.clone()).collect();
    objects.extend(embed_data(&package.build, app_dir, &layout, build_backend)?);

    // Link, unless the ELF is already current.
    let elf = layout.elf(&package.name);
    if compiled > 0 || forced || !elf.exists() {
        let mut link_flags = request.toolchain.link_flags();
        link_flags.push(format!("-Wl,-Map,{}", elf.with_extension("map").display()));
        if profile_config
            .strip
            .unwrap_or(matches!(request.profile, Profile::Release))
        {
            link_flags.push("-s".to_owned());
        }
        // Link-time optimization must be passed at link as well as compile.
        if profile_config.lto.unwrap_or(false) {
            link_flags.push("-flto".to_owned());
        }
        let spec = LinkSpec {
            output: elf.clone(),
            library_dirs: request.toolchain.system_library_dirs(),
            libraries: flags::link_libraries(
                &registry_link_names(&target_dependencies),
                request.toolchain,
            ),
            flags: link_flags,
            link_with_cxx: units
                .iter()
                .any(|unit| unit.language == CompileLanguage::Cpp),
        };
        tracing::info!(elf = %elf.display(), objects = objects.len(), "linking");
        build_backend.link(&objects, &spec)?;
    }

    // Package the linked executable into the target's final artifact.
    let artifact = request.backends.packaging().package(&PackageRequest {
        executable: elf.clone(),
        output_dir: layout.profile_dir().to_path_buf(),
        package_name: package.name.clone(),
        metadata: compose_metadata(package),
        icon: package.assets.icon.as_ref().map(|icon| app_dir.join(icon)),
        bundle_dir: package
            .assets
            .romfs
            .as_ref()
            .map(|romfs| app_dir.join(romfs)),
    })?;

    fingerprint::write(&layout.fingerprint(), &fingerprint_value)?;

    tracing::info!(
        artifact = %artifact.display(),
        compiled,
        up_to_date,
        "build complete",
    );
    Ok(BuildReport {
        artifact,
        elf,
        compiled,
        up_to_date,
    })
}

/// Create a directory and every missing parent.
fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Join the compile-affecting inputs into a stable fingerprint string.
fn compose_fingerprint(
    base: &[String],
    cxx: &[String],
    defines: &[String],
    includes: &[PathBuf],
) -> String {
    let mut parts: Vec<String> = base.to_vec();
    parts.extend(cxx.iter().cloned());
    parts.extend(defines.iter().map(|define| format!("-D{define}")));
    parts.extend(includes.iter().map(|dir| dir.display().to_string()));
    parts.join("\n")
}

/// Resolve the application metadata, defaulting each field to the package's.
fn compose_metadata(package: &Package) -> AppMetadata {
    let nacp = package.nacp.as_ref();
    AppMetadata {
        title: nacp
            .and_then(|nacp| nacp.title.clone())
            .unwrap_or_else(|| package.name.clone()),
        author: nacp
            .and_then(|nacp| nacp.author.clone())
            .or_else(|| package.authors.first().cloned())
            .unwrap_or_else(|| package.name.clone()),
        version: nacp
            .and_then(|nacp| nacp.version.as_ref().map(ToString::to_string))
            .unwrap_or_else(|| package.version.to_string()),
    }
}

/// The linker library names contributed by direct registry dependencies.
///
/// Each uses its explicit `links` name when declared, falling back to the full
/// package name. A package whose name differs from its library (devkitPro's
/// `switch-deko3d` links as `-ldeko3d`) must declare `links`.
fn registry_link_names(dependencies: &BTreeMap<String, Dependency>) -> Vec<String> {
    dependencies
        .iter()
        .filter(|(_, dependency)| dependency.is_registry())
        .map(|(name, dependency)| dependency.links().unwrap_or(name).to_owned())
        .collect()
}

/// Embed every raw data file as a linkable object.
fn embed_data(
    build: &BuildConfig,
    app_dir: &Path,
    layout: &BuildLayout,
    backend: &dyn BuildBackend,
) -> Result<Vec<PathBuf>> {
    let mut objects = Vec::new();
    for data_dir in &build.data {
        let resolved = app_dir.join(data_dir);
        if !resolved.is_dir() {
            return Err(Error::MissingInputDir { path: resolved });
        }
        let entries = fs::read_dir(&resolved).map_err(|source| Error::Io {
            path: resolved.clone(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::Io {
                path: resolved.clone(),
                source,
            })?;
            let path = entry.path();
            if path.is_file() {
                objects.push(backend.embed_data(&path, &layout.object_dir())?);
            }
        }
    }
    Ok(objects)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ccpm_backend::{
        DebugBackend, Error as BackendError, PackageBackend, PackageMeta, PackagingBackend,
        Result as BackendResult,
    };
    use ccpm_core::{BackendKind, Target};
    use tempfile::TempDir;

    use super::*;

    /// A build backend that records artifacts to disk without running tools.
    struct MockBuild;

    impl BuildBackend for MockBuild {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn compile(&self, unit: &CompileUnit) -> BackendResult<PathBuf> {
            write_stub(&unit.object);
            Ok(unit.object.clone())
        }
        fn link(&self, _objects: &[PathBuf], spec: &LinkSpec) -> BackendResult<PathBuf> {
            write_stub(&spec.output);
            Ok(spec.output.clone())
        }
        fn embed_data(&self, data_file: &Path, output_dir: &Path) -> BackendResult<PathBuf> {
            let object = output_dir
                .join(data_file.file_name().unwrap())
                .with_extension("o");
            write_stub(&object);
            Ok(object)
        }
    }

    /// A package backend resolving a fixed set of packages, all installed.
    struct MockPackage {
        available: Vec<PackageMeta>,
    }

    impl PackageBackend for MockPackage {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn refresh_indexes(&self) -> BackendResult<()> {
            Ok(())
        }
        fn search(&self, _query: &str) -> BackendResult<Vec<PackageMeta>> {
            Ok(Vec::new())
        }
        fn resolved_meta(&self, name: &str) -> BackendResult<Option<PackageMeta>> {
            Ok(self
                .available
                .iter()
                .find(|meta| meta.name == name)
                .cloned())
        }
        fn installed(&self, _name: &str) -> BackendResult<bool> {
            Ok(true)
        }
        fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
            Ok(())
        }
    }

    /// A packaging backend that records artifacts to disk.
    struct MockPackaging;

    impl PackagingBackend for MockPackaging {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn package(&self, request: &PackageRequest) -> BackendResult<PathBuf> {
            let artifact = request
                .output_dir
                .join(format!("{}.nro", request.package_name));
            write_stub(&artifact);
            Ok(artifact)
        }
    }

    /// A debug backend that supports nothing.
    struct MockDebug;

    impl DebugBackend for MockDebug {
        fn kind(&self) -> BackendKind {
            BackendKind::native()
        }
        fn deploy(&self, _nro: &Path, _host: Option<&str>) -> BackendResult<()> {
            Err(BackendError::BackendUnsupported {
                backend: BackendKind::native(),
                capability: "deploy",
            })
        }
        fn attach_gdb(&self, _nro: &Path) -> BackendResult<()> {
            Err(BackendError::BackendUnsupported {
                backend: BackendKind::native(),
                capability: "attach_gdb",
            })
        }
    }

    /// Write a placeholder artifact file, creating parent directories.
    fn write_stub(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"stub").unwrap();
    }

    /// A toolchain stub; the mock build backend never invokes real tools.
    struct MockToolchain;

    impl Toolchain for MockToolchain {
        fn target(&self) -> Target {
            Target::new("switch").expect("\"switch\" is a valid target identifier")
        }
        fn c_compiler(&self) -> PathBuf {
            PathBuf::from("cc")
        }
        fn cxx_compiler(&self) -> PathBuf {
            PathBuf::from("c++")
        }
        fn compile_flags(&self) -> Vec<String> {
            Vec::new()
        }
        fn link_flags(&self) -> Vec<String> {
            Vec::new()
        }
        fn target_defines(&self) -> Vec<String> {
            Vec::new()
        }
        fn system_include_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn system_library_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn default_libraries(&self) -> Vec<String> {
            Vec::new()
        }
    }

    fn mock_backends() -> BackendSet {
        BackendSet::new(
            Box::new(MockPackage {
                available: vec![PackageMeta {
                    name: "switch-deko3d".to_owned(),
                    version: "0.5.0-1".to_owned(),
                    checksum: None,
                    depends: Vec::new(),
                }],
            }),
            Box::new(MockBuild),
            Box::new(MockPackaging),
            Box::new(MockDebug),
        )
    }

    const APP_MANIFEST: &str = r#"
[package]
name = "demoapp"
version = "1.0.0"
authors = ["GGLinnk"]
language = "cpp"
kind = "app"

[package.build]
sources = ["source"]
includes = ["include"]

[package.nacp]
title = "Demo"

[dependencies]
switch-deko3d = { links = "deko3d" }
displaylib = { path = "displaylib" }
"#;

    const LIB_MANIFEST: &str = r#"
[package]
name = "nxdisplaylib"
version = "0.3.0"
language = "cpp"
kind = "lib"

[lib]
sources = ["source"]
includes = ["include"]
"#;

    /// Lay out a demo project tree and return its directory.
    fn demo_project() -> TempDir {
        let temp = TempDir::new().unwrap();
        let app = temp.path();
        fs::write(app.join("ccpm.toml"), APP_MANIFEST).unwrap();
        fs::create_dir_all(app.join("source")).unwrap();
        fs::write(app.join("source").join("main.cpp"), "int main() {}").unwrap();
        let lib = app.join("displaylib");
        fs::create_dir_all(lib.join("source")).unwrap();
        fs::write(lib.join("ccpm.toml"), LIB_MANIFEST).unwrap();
        fs::write(lib.join("source").join("disp.cpp"), "void disp() {}").unwrap();
        temp
    }

    #[test]
    fn builds_an_application_into_an_nro() {
        let project = demo_project();
        let package = LoadedPackage::discover(project.path()).unwrap();
        let backends = mock_backends();

        let report = build(&BuildRequest {
            package: &package,
            profile: Profile::Dev,
            toolchain: &MockToolchain,
            backends: &backends,
        })
        .unwrap();

        // The app source and the source-merged library source were compiled.
        assert_eq!(report.compiled, 2);
        assert!(report.artifact.is_file());
        assert!(report.elf.is_file());
        assert!(project.path().join("ccpm.lock").is_file());
    }

    #[test]
    fn a_clean_rebuild_recompiles_nothing() {
        let project = demo_project();
        let package = LoadedPackage::discover(project.path()).unwrap();
        let backends = mock_backends();
        let request = BuildRequest {
            package: &package,
            profile: Profile::Dev,
            toolchain: &MockToolchain,
            backends: &backends,
        };

        build(&request).unwrap();
        let rebuild = build(&request).unwrap();

        assert_eq!(rebuild.compiled, 0);
        assert_eq!(rebuild.up_to_date, 2);
    }
}
