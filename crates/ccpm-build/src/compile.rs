//! Compiling a package's sources into object files.
//!
//! Shared by the application build and by every library dependency built into
//! a static archive, so both compose flags and skip up-to-date units the same
//! way.

use std::path::PathBuf;

use ccpm_backend::{BuildBackend, CompileLanguage, CompileUnit};
use ccpm_manifest::BuildConfig;
use ccpm_toolchain::Toolchain;
use rayon::prelude::*;

use crate::error::Result;
use crate::layout::BuildLayout;
use crate::sources::SourceFile;
use crate::{fingerprint, flags};

/// Inputs shared by every compile in one build: the toolchain, the backend,
/// and the flags that do not vary between packages.
pub(crate) struct CompileSettings<'a> {
    /// Toolchain and profile flags applied to every unit (arch, `-O`, `-g`,
    /// `-flto`).
    pub base_flags: &'a [String],
    /// Defines announcing the target and backend (`CCPM_TARGET_*`,
    /// `CCPM_BACKEND_*`).
    pub target_backend_defines: &'a [String],
    /// The toolchain, for per-language defaults and target defines.
    pub toolchain: &'a dyn Toolchain,
    /// The backend executing the compile.
    pub build_backend: &'a dyn BuildBackend,
}

/// The outcome of compiling a package's sources.
pub(crate) struct Compiled {
    /// Every object file, whether freshly compiled or already current.
    pub objects: Vec<PathBuf>,
    /// How many units were (re)compiled this run.
    pub compiled: usize,
}

/// Compile a package's sources into objects under `layout`, composing the
/// language flags and defines from the package's own build config over the
/// shared settings. When `forced`, every unit recompiles regardless of
/// staleness.
pub(crate) fn compile_package(
    sources: &[SourceFile],
    build: &BuildConfig,
    include_dirs: &[PathBuf],
    settings: &CompileSettings<'_>,
    forced: bool,
    layout: &BuildLayout,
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
                object: layout.object_for(&source.path),
                language: source.language,
                include_dirs: include_dirs.to_vec(),
                defines: defines.clone(),
                flags: unit_flags,
            }
        })
        .collect();

    let stale: Vec<&CompileUnit> = units
        .iter()
        .filter(|unit| forced || fingerprint::is_stale(&unit.source, &unit.object))
        .collect();
    let compiled = stale.len();
    stale
        .par_iter()
        .map(|unit| {
            tracing::debug!(source = %unit.source.display(), "compiling unit");
            settings.build_backend.compile(unit).map(|_| ())
        })
        .collect::<core::result::Result<Vec<()>, ccpm_backend::Error>>()?;

    let objects = units.iter().map(|unit| unit.object.clone()).collect();
    Ok(Compiled { objects, compiled })
}
