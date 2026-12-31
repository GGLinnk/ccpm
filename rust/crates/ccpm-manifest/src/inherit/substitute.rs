//! Putting the values of a workspace root in place of `{ workspace = true }`.

use std::path::Path;

use toml::{Table, Value};

use crate::error::{Error, Result};
use crate::inherit::member_entry::MemberEntry;
use crate::inherit::rebase::rebased_dependency;
use crate::inherit::{EnclosingWorkspace, InheritanceError};

/// The key that marks an inherited entry.
const MARKER: &str = "workspace";

/// The `[package]` fields a workspace root can give.
const PACKAGE_FIELDS: [&str; 3] = ["version", "authors", "description"];

/// What a `[package]` field takes beside the marker.
const BESIDE_A_FIELD: &str = "nothing else";

/// What a dependency takes beside the marker.
const BESIDE_A_DEPENDENCY: &str = "beside it `optional`, `features` and `default-features` alone";

/// The first entry of a manifest that asks for its workspace's value.
pub(super) fn first_inherited(manifest: &Table) -> Option<String> {
    let package = manifest.get("package").and_then(Value::as_table);
    let field = PACKAGE_FIELDS
        .iter()
        .find(|field| package.is_some_and(|table| table.get(**field).is_some_and(is_marked)))
        .map(|field| format!("package.{field}"));
    field.or_else(|| {
        dependency_tables(manifest)
            .into_iter()
            .find_map(|(prefix, table)| {
                table
                    .iter()
                    .find(|(_, value)| is_marked(value))
                    .map(|(name, _)| format!("{prefix}.{name}"))
            })
    })
}

/// Replace every inherited entry of the manifest at `manifest_path` by the root's value.
///
/// `directory` is that of the manifest, which inherited paths are made relative to.
pub(super) fn substitute(
    manifest: &mut Table,
    manifest_path: &Path,
    directory: &Path,
    enclosing: &EnclosingWorkspace,
) -> Result<()> {
    let missing = |entry: &str, root_entry: String| InheritanceError::MissingAtRoot {
        manifest: manifest_path.to_path_buf(),
        entry: entry.to_owned(),
        root_manifest: enclosing.manifest_path.clone(),
        root_entry,
    };
    if let Some(package) = manifest.get_mut("package").and_then(Value::as_table_mut) {
        for field in PACKAGE_FIELDS {
            let Some(value) = package.get_mut(field).filter(|value| is_marked(value)) else {
                continue;
            };
            let entry = format!("package.{field}");
            check_marker(value, manifest_path, &entry)?;
            *value = package_value(enclosing, field)
                .ok_or_else(|| missing(&entry, format!("workspace.package.{field}")))?;
        }
    }
    for (prefix, table) in dependency_tables_mut(manifest) {
        for (name, value) in table.iter_mut().filter(|(_, value)| is_marked(value)) {
            let entry = format!("{prefix}.{name}");
            let member = member_entry(value, manifest_path, &entry)?;
            let shared = enclosing
                .workspace
                .dependencies
                .get(name)
                .ok_or_else(|| missing(&entry, format!("workspace.dependencies.{name}")))?;
            let shared = rebased_dependency(shared, &enclosing.root, directory);
            let declared = member.applied_to(shared);
            *value = Value::try_from(declared).map_err(|source| Error::Serialize { source })?;
        }
    }
    Ok(())
}

/// Whether a value asks for its workspace's.
fn is_marked(value: &Value) -> bool {
    value
        .as_table()
        .is_some_and(|table| table.contains_key(MARKER))
}

/// Refuse a marked value holding anything but `workspace = true`.
fn check_marker(value: &Value, manifest_path: &Path, entry: &str) -> Result<()> {
    let alone = value.as_table().is_some_and(|table| table.len() == 1);
    if alone && value.get(MARKER).and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    Err(InheritanceError::Malformed {
        manifest: manifest_path.to_path_buf(),
        entry: entry.to_owned(),
        beside: BESIDE_A_FIELD,
        source: None,
    }
    .into())
}

/// What a marked dependency holds, refusing anything a member may not say beside the marker.
fn member_entry(value: &Value, manifest_path: &Path, entry: &str) -> Result<MemberEntry> {
    let malformed = |source| InheritanceError::Malformed {
        manifest: manifest_path.to_path_buf(),
        entry: entry.to_owned(),
        beside: BESIDE_A_DEPENDENCY,
        source,
    };
    let member: MemberEntry = value
        .clone()
        .try_into()
        .map_err(|source| malformed(Some(Box::new(source))))?;
    if !member.workspace {
        return Err(malformed(None).into());
    }
    Ok(member)
}

/// The value the root's `[workspace.package]` gives a field, if it declares it.
fn package_value(enclosing: &EnclosingWorkspace, field: &str) -> Option<Value> {
    let package = enclosing.workspace.package.as_ref()?;
    match field {
        "version" => package
            .version
            .as_ref()
            .map(|version| Value::from(version.to_string())),
        "authors" => (!package.authors.is_empty()).then(|| Value::from(package.authors.clone())),
        "description" => package.description.clone().map(Value::from),
        _ => None,
    }
}

/// Every dependency table of a manifest, with its dotted name.
fn dependency_tables(manifest: &Table) -> Vec<(String, &Table)> {
    let global = manifest
        .get("dependencies")
        .and_then(Value::as_table)
        .map(|table| ("dependencies".to_owned(), table));
    let targets = manifest.get("targets").and_then(Value::as_table);
    let overlays = targets.into_iter().flatten().filter_map(|(target, spec)| {
        spec.get("dependencies")
            .and_then(Value::as_table)
            .map(|table| (format!("targets.{target}.dependencies"), table))
    });
    global.into_iter().chain(overlays).collect()
}

/// Every dependency table of a manifest, with its dotted name, to write to.
fn dependency_tables_mut(manifest: &mut Table) -> Vec<(String, &mut Table)> {
    let mut tables = Vec::new();
    for (key, value) in manifest.iter_mut() {
        match key.as_str() {
            "dependencies" => {
                if let Some(table) = value.as_table_mut() {
                    tables.push((key.clone(), table));
                }
            }
            "targets" => {
                let targets = value.as_table_mut().into_iter().flatten();
                for (target, spec) in targets {
                    let overlay = spec.get_mut("dependencies").and_then(Value::as_table_mut);
                    if let Some(table) = overlay {
                        tables.push((format!("targets.{target}.dependencies"), table));
                    }
                }
            }
            _ => {}
        }
    }
    tables
}
