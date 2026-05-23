//! Format-preserving edits to a `ccpm.toml` manifest.

use toml_edit::{DocumentMut, InlineTable, Item, Value, value};

use crate::error::{Error, Result};
use crate::manifest::Dependency;

/// The name of the dependency table.
const DEPENDENCIES: &str = "dependencies";

/// Add or replace a dependency in a manifest's `[dependencies]` table,
/// preserving the surrounding formatting and comments.
pub fn add_dependency(manifest_text: &str, name: &str, dependency: &Dependency) -> Result<String> {
    let mut document = parse(manifest_text)?;
    let table = document[DEPENDENCIES].or_insert(toml_edit::table());
    table[name] = value(inline_table(dependency));
    Ok(document.to_string())
}

/// Remove a dependency from a manifest's `[dependencies]` table.
///
/// Returns the text unchanged when the dependency is absent.
pub fn remove_dependency(manifest_text: &str, name: &str) -> Result<String> {
    let mut document = parse(manifest_text)?;
    if let Some(table) = document
        .get_mut(DEPENDENCIES)
        .and_then(Item::as_table_like_mut)
    {
        table.remove(name);
    }
    Ok(document.to_string())
}

/// Parse manifest text into an editable document.
fn parse(manifest_text: &str) -> Result<DocumentMut> {
    manifest_text
        .parse()
        .map_err(|source| Error::Edit { source })
}

/// Render a dependency as a TOML inline table.
fn inline_table(dependency: &Dependency) -> InlineTable {
    let mut table = InlineTable::new();
    match dependency {
        Dependency::Portlib {
            portlib,
            version,
            links,
        } => {
            table.insert("portlib", Value::from(portlib.as_str()));
            if let Some(version) = version {
                table.insert("version", Value::from(version.as_str()));
            }
            insert_links(&mut table, links.as_deref());
        }
        Dependency::Git { git, rev, links } => {
            table.insert("git", Value::from(git.as_str()));
            if let Some(rev) = rev {
                table.insert("rev", Value::from(rev.as_str()));
            }
            insert_links(&mut table, links.as_deref());
        }
        Dependency::Path { path, links } => {
            table.insert("path", Value::from(path.display().to_string()));
            insert_links(&mut table, links.as_deref());
        }
    }
    table
}

/// Insert the optional `links` key into a dependency inline table.
fn insert_links(table: &mut InlineTable, links: Option<&str>) {
    if let Some(links) = links {
        table.insert("links", Value::from(links));
    }
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    use super::*;

    const MANIFEST: &str = "[package]\n\
        name = \"x\"\n\
        version = \"0.1.0\"\n\
        language = \"cpp\"\n\
        kind = \"app\"\n\
        \n\
        # keep this comment\n\
        [dependencies]\n\
        existing = { portlib = \"existing\" }\n";

    #[test]
    fn adds_a_portlib_dependency_and_preserves_comments() {
        let edited = add_dependency(
            MANIFEST,
            "deko3d",
            &Dependency::Portlib {
                portlib: "deko3d".to_owned(),
                version: None,
                links: None,
            },
        )
        .unwrap();

        assert!(edited.contains("# keep this comment"));
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(manifest.dependencies.contains_key("deko3d"));
        assert!(manifest.dependencies.contains_key("existing"));
    }

    #[test]
    fn adds_a_git_dependency_with_a_revision() {
        let edited = add_dependency(
            MANIFEST,
            "nxdisplaylib",
            &Dependency::Git {
                git: "https://example.invalid/lib.git".to_owned(),
                rev: Some("main".to_owned()),
                links: None,
            },
        )
        .unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(matches!(
            manifest.dependencies.get("nxdisplaylib"),
            Some(Dependency::Git { rev: Some(rev), .. }) if rev == "main",
        ));
    }

    #[test]
    fn removes_a_dependency() {
        let edited = remove_dependency(MANIFEST, "existing").unwrap();
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(!manifest.dependencies.contains_key("existing"));
    }

    #[test]
    fn removing_an_absent_dependency_leaves_the_text_unchanged() {
        assert_eq!(remove_dependency(MANIFEST, "absent").unwrap(), MANIFEST);
    }
}
