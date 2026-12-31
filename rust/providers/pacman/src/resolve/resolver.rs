//! Group expansion and the transitive dependency closure.

use std::collections::BTreeSet;

use crate::db::{PackageDesc, SyncDb};
use crate::error::{Error, Result};
use crate::resolve::request::ResolveRequest;
use crate::resolve::{ResolutionPlan, ResolvedPackage};

/// Resolve a request against `db` into a dependency-ordered plan.
///
/// Each requested name is either a package or a group; a group expands to its
/// members. Every selected package's `%DEPENDS%` are followed transitively.
/// A dependency not present in `db` is skipped: pacman dependencies may be
/// virtual or satisfied from a repository outside the resolved set.
pub(crate) fn resolve(db: &SyncDb, request: &ResolveRequest) -> Result<ResolutionPlan> {
    let mut roots = Vec::new();
    for name in request.names() {
        if let Some(desc) = db.get(name) {
            roots.push(desc.name.clone());
        } else if db.is_group(name) {
            roots.extend(db.group_members(name).iter().cloned());
        } else {
            return Err(Error::UnknownName { name: name.clone() });
        }
    }

    let mut visited = BTreeSet::new();
    let mut order = Vec::new();
    for root in &roots {
        visit(db, root, &mut visited, &mut order);
    }

    let packages = order
        .into_iter()
        .map(|name| {
            planned(
                db.get(&name)
                    .expect("only indexed package names are visited"),
            )
        })
        .collect();
    Ok(ResolutionPlan::new(packages, roots))
}

/// A plan of exactly the named packages, without what they depend on.
pub(crate) fn exact(db: &SyncDb, names: &[String]) -> Result<ResolutionPlan> {
    let packages = names
        .iter()
        .map(|name| {
            db.get(name)
                .map(planned)
                .ok_or_else(|| Error::UnknownName { name: name.clone() })
        })
        .collect::<Result<_>>()?;
    Ok(ResolutionPlan::new(packages, names.to_vec()))
}

/// What a plan holds of an indexed package.
fn planned(desc: &PackageDesc) -> ResolvedPackage {
    ResolvedPackage {
        name: desc.name.clone(),
        version: desc.version.clone(),
        file_name: desc.file_name.clone(),
        sha256: desc.sha256.clone(),
    }
}

/// Depth-first post-order visit, emitting dependencies before the dependent.
fn visit(db: &SyncDb, name: &str, visited: &mut BTreeSet<String>, order: &mut Vec<String>) {
    if !visited.insert(name.to_owned()) {
        return;
    }
    let Some(desc) = db.get(name) else {
        return;
    };
    for dependency in &desc.depends {
        if db.contains(dependency) {
            visit(db, dependency, visited, order);
        }
    }
    order.push(name.to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(name: &str, groups: &[&str], depends: &[&str]) -> PackageDesc {
        PackageDesc {
            name: name.to_owned(),
            version: "1.0.0-1".to_owned(),
            file_name: format!("{name}-1.0.0-1-any.pkg.tar.zst"),
            sha256: "0".repeat(64),
            groups: groups.iter().map(|g| (*g).to_owned()).collect(),
            depends: depends.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    #[test]
    fn expands_a_group_and_orders_dependencies_first() {
        let db = SyncDb::from_descs([
            desc("switch-dev", &["switch"], &["switch-tools", "libnx"]),
            desc("switch-tools", &[], &["devkita64"]),
            desc("libnx", &[], &["devkita64"]),
            desc("devkita64", &[], &[]),
        ]);
        let plan = resolve(&db, &ResolveRequest::from_names(["switch-dev".to_owned()])).unwrap();
        let order: Vec<_> = plan.packages().iter().map(|p| p.name.as_str()).collect();
        // devkita64 precedes both its dependents; switch-dev comes last.
        assert_eq!(order.first(), Some(&"devkita64"));
        assert_eq!(order.last(), Some(&"switch-dev"));
        assert_eq!(plan.len(), 4);
    }

    #[test]
    fn resolves_a_group_to_its_members() {
        let db = SyncDb::from_descs([desc("a", &["grp"], &[]), desc("b", &["grp"], &[])]);
        let plan = resolve(&db, &ResolveRequest::from_names(["grp".to_owned()])).unwrap();
        assert_eq!(plan.len(), 2);
    }

    #[test]
    fn unknown_dependencies_are_skipped() {
        let db = SyncDb::from_descs([desc("a", &[], &["not-in-repo"])]);
        let plan = resolve(&db, &ResolveRequest::from_names(["a".to_owned()])).unwrap();
        assert_eq!(plan.len(), 1);
    }

    #[test]
    fn an_exact_plan_holds_the_named_packages_and_nothing_they_depend_on() {
        let db = SyncDb::from_descs([desc("a", &[], &["b"]), desc("b", &[], &[])]);

        let plan = exact(&db, &["a".to_owned()]).unwrap();

        let planned: Vec<_> = plan.packages().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(planned, ["a"]);
        assert!(matches!(
            exact(&db, &["ghost".to_owned()]),
            Err(Error::UnknownName { name }) if name == "ghost",
        ));
    }

    #[test]
    fn rejects_an_unknown_name() {
        let db = SyncDb::from_descs([desc("a", &[], &[])]);
        assert!(matches!(
            resolve(&db, &ResolveRequest::from_names(["ghost".to_owned()])),
            Err(Error::UnknownName { name }) if name == "ghost",
        ));
    }

    #[test]
    fn tolerates_a_dependency_cycle() {
        let db = SyncDb::from_descs([desc("a", &[], &["b"]), desc("b", &[], &["a"])]);
        let plan = resolve(&db, &ResolveRequest::from_names(["a".to_owned()])).unwrap();
        assert_eq!(plan.len(), 2);
    }
}
