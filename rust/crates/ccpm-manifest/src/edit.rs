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
    table[name] = dependency_item(dependency);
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

/// Render a dependency as a TOML value: a bare version string for the
/// shorthand form, an inline table otherwise.
fn dependency_item(dependency: &Dependency) -> Item {
    if let Dependency::Version(requirement) = dependency {
        return value(requirement.as_str());
    }

    let mut table = InlineTable::new();
    match dependency {
        Dependency::Version(_) => unreachable!("handled above"),
        Dependency::Registry(registry) => {
            if let Some(version) = &registry.version {
                table.insert("version", Value::from(version.as_str()));
            }
            insert_links(&mut table, registry.links.as_deref());
        }
        Dependency::Git(git) => {
            table.insert("git", Value::from(git.git.as_str()));
            if let Some(rev) = &git.rev {
                table.insert("rev", Value::from(rev.as_str()));
            }
            insert_links(&mut table, git.links.as_deref());
        }
        Dependency::Path(path) => {
            table.insert("path", Value::from(path.path.display().to_string()));
            insert_links(&mut table, path.links.as_deref());
        }
    }
    value(table)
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

    use crate::manifest::{GitDependency, RegistryDependency};

    const MANIFEST: &str = "[package]\n\
        name = \"x\"\n\
        version = \"0.1.0\"\n\
        language = \"cpp\"\n\
        kind = \"app\"\n\
        \n\
        # keep this comment\n\
        [dependencies]\n\
        existing = { links = \"existing\" }\n";

    #[test]
    fn adds_a_registry_dependency_and_preserves_comments() {
        let edited = add_dependency(
            MANIFEST,
            "switch-deko3d",
            &Dependency::Registry(RegistryDependency {
                version: None,
                links: Some("deko3d".to_owned()),
            }),
        )
        .unwrap();

        assert!(edited.contains("# keep this comment"));
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(
            manifest.dependencies.get("switch-deko3d").unwrap().links(),
            Some("deko3d"),
        );
        assert!(manifest.dependencies.contains_key("existing"));
    }

    #[test]
    fn adds_a_version_shorthand_as_a_bare_string() {
        let edited = add_dependency(
            MANIFEST,
            "switch-glm",
            &Dependency::Version(">=0.9".to_owned()),
        )
        .unwrap();

        assert!(edited.contains("switch-glm = \">=0.9\""));
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(
            manifest.dependencies.get("switch-glm"),
            Some(&Dependency::Version(">=0.9".to_owned())),
        );
    }

    #[test]
    fn adds_a_git_dependency_with_a_revision() {
        let edited = add_dependency(
            MANIFEST,
            "nxdisplaylib",
            &Dependency::Git(GitDependency {
                git: "https://example.invalid/lib.git".to_owned(),
                rev: Some("main".to_owned()),
                links: None,
            }),
        )
        .unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(matches!(
            manifest.dependencies.get("nxdisplaylib"),
            Some(Dependency::Git(GitDependency { rev: Some(rev), .. })) if rev == "main",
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
