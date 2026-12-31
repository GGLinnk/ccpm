//! The `update` subcommand.

use anyhow::{Context, Result};

use crate::context::{self, ProjectEnv};

/// Re-resolve the dependency graph and rewrite `ccpm.lock`.
pub fn run() -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let env = ProjectEnv::load(&cwd, None, None)?;
    let target = context::require_toolchain(&env.plugin)?.target;

    let lockfile = ccpm_resolver::resolve(
        env.package.manifest(),
        env.package.root(),
        &target,
        &env.plugin,
    )
    .context("resolving dependencies")?;

    let lock_path = env.package.root().join("ccpm.lock");
    lockfile
        .write_to_path(&lock_path)
        .with_context(|| format!("writing {}", lock_path.display()))?;
    println!("Updated ccpm.lock ({} package(s))", lockfile.packages.len());
    Ok(())
}
