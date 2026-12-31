//! Compiling a package's sources into object files.
//!
//! The application and every static library dependency compile through this module.

use std::path::{Path, PathBuf};

use ccpm_backend::{BuildBackend, CompileLanguage, CompileUnit};
use ccpm_manifest::BuildConfig;
use ccpm_toolchain::Toolchain;
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::layout::{create_dir, object_path};
use crate::compile::flags;
use crate::compile::sources::SourceFile;
use crate::fingerprint;

/// The compile inputs every package of one build shares.
pub(crate) struct CompileSettings<'a> {
    /// Toolchain and profile flags applied to every unit (arch, `-O`, `-g`, `-flto`).
    pub base_flags: &'a [String],
    /// Defines announcing the target and backend (`CCPM_TARGET_*`, `CCPM_BACKEND_*`).
    pub target_backend_defines: &'a [String],
    /// The toolchain, for its target defines.
    pub toolchain: &'a dyn Toolchain,
    /// The backend executing the compile.
    pub build_backend: &'a dyn BuildBackend,
}

/// The outcome of compiling a package's sources.
pub(crate) struct Compiled {
    /// Every object file, compiled by this run or already current.
    pub objects: Vec<PathBuf>,
    /// How many units this run compiled.
    pub compiled: usize,
    /// How many units were already up to date.
    pub up_to_date: usize,
    /// One failure for each unit that did not compile, which leaves its object unusable.
    pub failures: Vec<Error>,
}

/// Compile a package's sources into objects under `object_dir`.
///
/// Language flags and defines come from the package's own build config, over the shared settings.
/// Every stale unit is attempted, and the outcome carries each one that failed.
pub(crate) fn compile_package(
    package_name: &str,
    sources: &[SourceFile],
    build: &BuildConfig,
    include_dirs: &[PathBuf],
    settings: &CompileSettings<'_>,
    object_dir: &Path,
) -> Result<Compiled> {
    let cxx_flags = flags::cxx_only_flags(build);
    let c_flags = flags::c_only_flags(build);
    let mut defines = flags::all_defines(build, settings.toolchain);
    defines.extend(settings.target_backend_defines.iter().cloned());

    let units: Vec<CompileUnit> = sources
        .iter()
        .map(|source| {
            let mut unit_flags = settings.base_flags.to_vec();
            match source.language {
                CompileLanguage::Cpp => unit_flags.extend(cxx_flags.iter().cloned()),
                CompileLanguage::C => unit_flags.extend(c_flags.iter().cloned()),
            }
            CompileUnit {
                source: source.path.clone(),
                object: object_path(object_dir, &source.path),
                language: source.language,
                include_dirs: include_dirs.to_vec(),
                defines: defines.clone(),
                flags: unit_flags,
            }
        })
        .collect();

    let stale: Vec<&CompileUnit> = units
        .iter()
        .filter(|unit| fingerprint::unit_is_stale(unit))
        .collect();
    let compiled = stale.len();
    let up_to_date = units.len() - compiled;
    tracing::info!(
        package = package_name,
        compiling = compiled,
        up_to_date,
        units = units.len(),
        "compiling translation units",
    );
    create_dir(object_dir)?;
    let failures = stale
        .par_iter()
        .filter_map(|unit| {
            let cause = compile_unit(unit, settings.build_backend).err()?;
            let source = unit.source.display();
            tracing::error!(%source, error = %cause, "unit failed to compile");
            Some(Error::UnitFailed {
                source_file: unit.source.clone(),
                cause: Box::new(cause),
            })
        })
        .collect();

    let objects = units.iter().map(|unit| unit.object.clone()).collect();
    Ok(Compiled {
        objects,
        compiled,
        up_to_date,
        failures,
    })
}

/// Compile one unit and record the inputs that built its object.
fn compile_unit(unit: &CompileUnit, backend: &dyn BuildBackend) -> Result<()> {
    tracing::debug!(source = %unit.source.display(), "compiling unit");
    let record = fingerprint::unit_record_path(&unit.object);
    // An empty record matches no unit, so an interrupted compile leaves this one stale.
    fingerprint::write(&record, "")?;
    backend.compile(unit)?;
    fingerprint::write(&record, &fingerprint::unit_inputs(unit))
}
