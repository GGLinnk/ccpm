//! The `publish` subcommand.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use base64::Engine;
use ccpm_ccpkg::{
    CcpkgClient, CcpkgRegistry, IndexDependency, PackageNameError, PublishRequest,
    check_package_name,
};
use ccpm_http::TimeLimits;
use ccpm_manifest::{Dependency, Manifest};
use ccpm_workspace::LoadedPackage;

use crate::cli::PublishArgs;

/// Publish the current package to a ccpkg registry.
pub fn run(args: &PublishArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let package = LoadedPackage::discover(&cwd)
        .context("no ccpm project found in the current directory or any parent")?;
    let manifest = package.manifest();
    let metadata = manifest
        .package
        .as_ref()
        .context("the manifest declares no [package] section to publish")?;
    check_names(&metadata.name, manifest).context("no registry can serve this package")?;

    let archive = package_archive(package.root()).context("packaging the project")?;
    let request = PublishRequest {
        name: metadata.name.clone(),
        vers: metadata.version.to_string(),
        deps: dependency_records(manifest),
        links: None,
        archive_base64: base64::engine::general_purpose::STANDARD.encode(&archive),
    };

    let token = read_token()?;
    let registry_url = match &args.registry {
        Some(url) => url.clone(),
        None => crate::config::Config::load(&cwd)?
            .default_registry()
            .to_owned(),
    };
    let registry = CcpkgRegistry::new(&registry_url).context("the registry URL is invalid")?;
    let limits = TimeLimits::from_secs(args.connect_timeout, args.idle_timeout);
    CcpkgClient::new(registry, limits)
        .publish(&token, &request)
        .context("publishing to the registry")?;

    println!("Published {} {}", request.name, request.vers);
    Ok(())
}

/// Refuse a package `name`, or a dependency of `manifest`, that no registry serves.
fn check_names(name: &str, manifest: &Manifest) -> core::result::Result<(), PackageNameError> {
    check_package_name("package name", name)?;
    manifest
        .dependencies
        .keys()
        .try_for_each(|name| check_package_name("dependency name", name))
}

/// The path the ccpkg API token is stored at.
pub(crate) fn token_path() -> Result<PathBuf> {
    let home = home::home_dir().context("could not determine the home directory")?;
    Ok(home.join(".ccpm").join("ccpkg-token"))
}

/// Read the stored ccpkg API token.
fn read_token() -> Result<String> {
    let path = token_path()?;
    let token = fs::read_to_string(&path).with_context(|| {
        format!(
            "no ccpkg API token found; run `ccpm login` first (looked at {})",
            path.display(),
        )
    })?;
    Ok(token.trim().to_owned())
}

/// Build a gzip-compressed tar of the project, excluding the build output.
fn package_archive(root: &Path) -> Result<Vec<u8>> {
    let mut tar = tar::Builder::new(Vec::new());
    for entry in fs::read_dir(root).with_context(|| format!("reading {}", root.display()))? {
        let entry = entry.with_context(|| format!("reading {}", root.display()))?;
        let name = entry.file_name();
        if name == "target" || name == "ccpm.lock" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            tar.append_dir_all(&name, &path)
                .with_context(|| format!("adding {}", path.display()))?;
        } else {
            tar.append_path_with_name(&path, &name)
                .with_context(|| format!("adding {}", path.display()))?;
        }
    }
    let tar_bytes = tar.into_inner().context("finishing the tar archive")?;
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(&tar_bytes)
        .context("compressing the archive")?;
    gzip.finish().context("compressing the archive")
}

/// The dependency records carried in the publish envelope.
fn dependency_records(manifest: &Manifest) -> Vec<IndexDependency> {
    manifest
        .dependencies
        .iter()
        .map(|(name, dependency)| {
            let req = match dependency {
                Dependency::Version(version) => version.clone(),
                Dependency::Registry(registry) => {
                    registry.version.clone().unwrap_or_else(|| "*".to_owned())
                }
                Dependency::Git(git) => git.rev.clone().unwrap_or_else(|| "*".to_owned()),
                Dependency::Path(_) => "*".to_owned(),
            };
            IndexDependency {
                name: name.clone(),
                req,
            }
        })
        .collect()
}
