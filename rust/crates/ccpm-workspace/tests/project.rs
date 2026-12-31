//! Membership, selection and the choice of targets of a workspace.

use std::fs;
use std::path::Path;

use ccpm_core::{BackendKind, Target};
use ccpm_workspace::{Error, Project, Selection, TargetGroup, group_by_target};
use tempfile::TempDir;

/// Write `text` as the manifest of `directory`, below `root`.
fn write(root: &Path, directory: &str, text: &str) {
    let directory = root.join(directory);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("ccpm.toml"), text).unwrap();
}

/// An application named `name`, with `tables` after its `[package]`.
fn app(name: &str, tables: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n\
         {tables}"
    )
}

/// A library named `name`, with `tables` after its `[lib]`.
fn library(name: &str, tables: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"lib\"\n\n\
         [lib]\n{tables}"
    )
}

/// A virtual workspace of the applications `one` and `two` over the library `shared`.
fn two_applications(root_tables: &str) -> TempDir {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        ".",
        &format!(
            "[workspace]\nmembers = [\"apps/*\"]\n{root_tables}\n\
             [workspace.targets]\nswitch = [\"dkpm\"]\n"
        ),
    );
    for name in ["one", "two"] {
        let tables = "\n[dependencies]\nshared = { path = \"../../libs/shared\" }\n";
        write(root.path(), &format!("apps/{name}"), &app(name, tables));
    }
    write(root.path(), "libs/shared", &library("shared", ""));
    root
}

/// The names of the packages a selection from `start` comes to.
fn selected(start: &Path, selection: &Selection<'_>) -> Vec<String> {
    let project = Project::discover(start).unwrap();
    let mut names: Vec<String> = project
        .select(selection)
        .unwrap()
        .packages
        .iter()
        .map(|package| package.name().to_owned())
        .collect();
    names.sort();
    names
}

/// Each group as its target, backend and package names.
fn described(groups: &[TargetGroup<'_>]) -> Vec<(String, String, Vec<String>)> {
    groups
        .iter()
        .map(|group| {
            (
                group.target.to_string(),
                group.backend.to_string(),
                group
                    .packages
                    .iter()
                    .map(|package| package.name().to_owned())
                    .collect(),
            )
        })
        .collect()
}

/// A group as `described` shows it.
fn group(target: &str, backend: &str, packages: &[&str]) -> (String, String, Vec<String>) {
    (
        target.to_owned(),
        backend.to_owned(),
        packages.iter().map(|name| (*name).to_owned()).collect(),
    )
}

#[test]
fn members_are_the_matches_and_the_path_dependencies_below_the_root() {
    let root = two_applications("exclude = [\"apps/two\"]\n");
    let project = Project::discover(root.path()).unwrap();

    let mut names: Vec<&str> = project
        .members()
        .iter()
        .map(|member| member.name())
        .collect();
    names.sort_unstable();

    assert_eq!(names, ["one", "shared"]);
}

#[test]
fn a_members_directory_and_the_root_find_the_same_workspace() {
    let root = two_applications("");

    let from_root = Project::discover(root.path()).unwrap();
    let from_member = Project::discover(&root.path().join("apps/one")).unwrap();

    assert!(from_root.current().is_none());
    assert_eq!(from_root.root(), from_member.root());
    let current = from_member.current().unwrap();
    assert_eq!(current.name(), "one");
    let listed = from_root
        .members()
        .iter()
        .find(|member| member.name() == "one")
        .unwrap();
    // One spelling of the member, whichever directory the command runs in.
    assert_eq!(current.root(), listed.root());
}

#[test]
fn nothing_selected_means_the_member_or_else_every_member() {
    let root = two_applications("");
    let nothing = Selection::default();

    assert_eq!(selected(&root.path().join("apps/two"), &nothing), ["two"]);
    assert_eq!(selected(root.path(), &nothing), ["one", "shared", "two"]);
}

#[test]
fn the_root_names_its_default_members() {
    let root = two_applications("default-members = [\"apps/two\"]\n");

    assert_eq!(selected(root.path(), &Selection::default()), ["two"]);
    // A member's own directory still names that member.
    let from_member = root.path().join("apps/one");
    assert_eq!(selected(&from_member, &Selection::default()), ["one"]);
}

#[test]
fn a_root_package_is_what_the_root_builds() {
    let root = TempDir::new().unwrap();
    let manifest = app("top", "\n[workspace]\nmembers = [\"other\"]\n");
    write(root.path(), ".", &manifest);
    write(root.path(), "other", &app("other", ""));

    assert_eq!(selected(root.path(), &Selection::default()), ["top"]);
    let all = Selection {
        workspace: true,
        ..Selection::default()
    };
    assert_eq!(selected(root.path(), &all), ["other", "top"]);
}

#[test]
fn members_are_selected_by_name_and_left_out_by_name() {
    let root = two_applications("");
    let from_member = root.path().join("apps/one");
    let two = ["two".to_owned()];
    let named = Selection {
        packages: &two,
        ..Selection::default()
    };
    let all_but_two = Selection {
        workspace: true,
        exclude: &two,
        ..Selection::default()
    };

    assert_eq!(selected(&from_member, &named), ["two"]);
    assert_eq!(selected(&from_member, &all_but_two), ["one", "shared"]);
}

#[test]
fn an_unknown_name_is_refused_with_the_members() {
    let root = two_applications("");
    let project = Project::discover(root.path()).unwrap();
    let absent = ["absent".to_owned()];

    let refused = project.select(&Selection {
        packages: &absent,
        ..Selection::default()
    });

    assert!(
        matches!(&refused, Err(Error::UnknownPackage { name, members })
            if name == "absent" && members.len() == 3),
        "{refused:?}"
    );
}

#[test]
fn two_members_declaring_one_name_whatever_its_case_are_refused() {
    let root = two_applications("");
    write(root.path(), "apps/two", &app("ONE", ""));

    let refused = Project::discover(root.path());

    assert!(
        matches!(&refused, Err(Error::DuplicateMemberName { .. })),
        "{refused:?}"
    );
    let message = refused.unwrap_err().to_string();
    assert!(
        message.contains("\"one\"") && message.contains("\"ONE\""),
        "{message}"
    );
}

#[test]
fn a_workspace_without_a_member_has_nothing_to_select() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".", "[workspace]\n");
    let project = Project::discover(root.path()).unwrap();

    assert!(matches!(
        project.select(&Selection::default()),
        Err(Error::NoMembers { .. }),
    ));
}

#[test]
fn a_listed_directory_without_a_manifest_is_refused() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".", "[workspace]\nmembers = [\"absent\"]\n");

    assert!(matches!(
        Project::discover(root.path()),
        Err(Error::MemberManifestMissing { .. }),
    ));
}

#[test]
fn a_package_below_the_root_that_is_no_member_stands_alone() {
    let root = two_applications("");
    write(root.path(), "scratch", &app("scratch", ""));

    let project = Project::discover(&root.path().join("scratch")).unwrap();

    assert!(project.workspace().is_none());
    assert_eq!(project.root(), root.path().join("scratch"));
}

#[test]
fn packages_of_one_target_are_one_group_which_its_libraries_join() {
    let root = two_applications("");
    let project = Project::discover(root.path()).unwrap();
    let selected = project.select(&Selection::default()).unwrap();

    let groups = group_by_target(&selected, None, None).unwrap();

    assert_eq!(
        described(&groups),
        [group("switch", "dkpm", &["one", "two", "shared"])]
    );
}

#[test]
fn members_of_different_targets_are_built_for_their_own() {
    let root = two_applications("");
    write(
        root.path(),
        "apps/two",
        &app("two", "\n[targets]\nlinux = [\"gcc\"]\n"),
    );
    let project = Project::discover(root.path()).unwrap();
    let selected = project.select(&Selection::default()).unwrap();

    let groups = group_by_target(&selected, None, None).unwrap();

    // The library takes the workspace's targets, so it is built beside the switch application.
    assert_eq!(
        described(&groups),
        [
            group("switch", "dkpm", &["one", "shared"]),
            group("linux", "gcc", &["two"]),
        ]
    );
}

#[test]
fn a_named_target_leaves_out_what_does_not_declare_it_unless_it_is_required() {
    let root = two_applications("");
    write(
        root.path(),
        "apps/two",
        &app("two", "\n[targets]\nlinux = [\"gcc\"]\n"),
    );
    let project = Project::discover(root.path()).unwrap();
    let linux = Target::new("linux").unwrap();

    let every = project.select(&Selection::default()).unwrap();
    let groups = group_by_target(&every, Some(&linux), None).unwrap();
    assert_eq!(described(&groups), [group("linux", "gcc", &["two"])]);

    let one = ["one".to_owned(), "two".to_owned()];
    let named = project
        .select(&Selection {
            packages: &one,
            ..Selection::default()
        })
        .unwrap();
    assert!(matches!(
        group_by_target(&named, Some(&linux), None),
        Err(Error::TargetNotDeclared { package, .. }) if package == "one",
    ));

    let none = Target::new("3ds").unwrap();
    assert!(matches!(
        group_by_target(&every, Some(&none), None),
        Err(Error::NothingForTarget { .. }),
    ));
}

#[test]
fn a_backend_the_target_does_not_list_is_refused() {
    let root = two_applications("");
    let project = Project::discover(root.path()).unwrap();
    let selected = project.select(&Selection::default()).unwrap();
    let other = BackendKind::new("other").unwrap();

    assert!(matches!(
        group_by_target(&selected, None, Some(&other)),
        Err(Error::BackendNotCandidate { .. }),
    ));
}

#[test]
fn a_library_alone_takes_a_target_as_an_application_does() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".", &library("solo", ""));
    let project = Project::discover(root.path()).unwrap();
    let selected = project.select(&Selection::default()).unwrap();
    let switch = Target::new("switch").unwrap();
    let dkpm = BackendKind::new("dkpm").unwrap();

    assert!(matches!(
        group_by_target(&selected, None, None),
        Err(Error::NoTarget { .. }),
    ));
    let groups = group_by_target(&selected, Some(&switch), Some(&dkpm)).unwrap();
    assert_eq!(described(&groups), [group("switch", "dkpm", &["solo"])]);
}

#[test]
fn a_project_declares_every_backend_of_every_target_of_its_members() {
    let root = two_applications("");
    write(
        root.path(),
        "apps/two",
        &app(
            "two",
            "\n[targets]\nswitch = [\"dkpm\", \"other\"]\nlinux = [\"gcc\"]\n",
        ),
    );
    let project = Project::discover(root.path()).unwrap();

    let declared: Vec<(String, String)> = project
        .declared_builds()
        .into_iter()
        .map(|(target, backend)| (target.to_string(), backend.to_string()))
        .collect();

    let expected = [("linux", "gcc"), ("switch", "dkpm"), ("switch", "other")]
        .map(|(target, backend)| (target.to_owned(), backend.to_owned()));
    assert_eq!(declared, expected);
}
