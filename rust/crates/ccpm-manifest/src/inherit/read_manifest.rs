//! Reading a manifest file, completed from its workspace.

use std::path::Path;

use toml::{Table, Value};

use crate::discover::{manifest_dir, one_spelling};
use crate::error::{Error, Result};
use crate::inherit::rebase::rebased_targets;
use crate::inherit::substitute::{first_inherited, substitute};
use crate::inherit::{EnclosingWorkspace, InheritanceError};
use crate::manifest::Manifest;
use crate::toml_io;

/// Read the manifest at `path`, with what it takes from its workspace in place.
///
/// Each `{ workspace = true }` entry holds the root's value.
/// A package declaring no `[targets]` holds those of `[workspace.targets]`.
pub(crate) fn read_manifest(path: &Path) -> Result<Manifest> {
    let mut table: Table = toml_io::read_manifest_file(path)?;
    let inherited = first_inherited(&table);
    let package = table.get("package").and_then(Value::as_table);
    let takes_targets = package.is_some()
        && table
            .get("targets")
            .and_then(Value::as_table)
            .is_none_or(Table::is_empty);
    if inherited.is_none() && !takes_targets {
        return toml_io::read_manifest_file(path);
    }

    let named = package
        .and_then(|package| package.get("workspace"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let declared = manifest_dir(path);
    // A bare file name is in the current directory.
    let declared = if declared.as_os_str().is_empty() {
        Path::new(".")
    } else {
        &declared
    };
    let directory = one_spelling(declared).map_err(|source| InheritanceError::Directory {
        path: declared.to_path_buf(),
        source,
    })?;
    let enclosing = EnclosingWorkspace::of(&directory, named.as_deref().map(Path::new))?;

    let mut manifest: Manifest = match inherited {
        None => toml_io::read_manifest_file(path)?,
        Some(entry) => {
            let enclosing = enclosing
                .as_ref()
                .ok_or_else(|| InheritanceError::NoWorkspace {
                    manifest: path.to_path_buf(),
                    entry,
                })?;
            substitute(&mut table, path, &directory, enclosing)?;
            Value::Table(table)
                .try_into()
                .map_err(|source| Error::ParseFile {
                    path: path.to_path_buf(),
                    source: Box::new(source),
                })?
        }
    };
    if takes_targets && let Some(enclosing) = enclosing {
        manifest.targets =
            rebased_targets(&enclosing.workspace.targets, &enclosing.root, &directory);
    }
    Ok(manifest)
}
