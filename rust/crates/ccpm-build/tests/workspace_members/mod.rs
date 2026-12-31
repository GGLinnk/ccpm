//! Building the members of a workspace through `ccpm_build::build` with mock tools.

use std::fs;

use ccpm_build::{BuildReport, Error};
use ccpm_manifest::{LockedSource, Lockfile};
use ccpm_workspace::Selection;

use crate::support::{COMPILE_ERROR, COMPILE_WARNING, Project};

/// A virtual workspace of the applications `one` and `two` over the library `shared`.
///
/// The applications take their version and the library from the workspace root.
fn two_applications() -> Project {
    let project = Project::new();
    project.write(
        "ccpm.toml",
        "[workspace]\nmembers = [\"apps/*\", \"libs/shared\"]\n\n\
         [workspace.package]\nversion = \"2.1.0\"\n\n\
         [workspace.dependencies]\nshared = { path = \"libs/shared\" }\n",
    );
    for name in ["one", "two"] {
        application(
            &project,
            &format!("apps/{name}"),
            name,
            "shared.workspace = true\n",
        );
    }
    project.write(
        "libs/shared/ccpm.toml",
        "[package]\nname = \"shared\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"lib\"\n\n\
         [lib]\nsources = [\"source\"]\nincludes = [\"include\"]\n",
    );
    project.write("libs/shared/source/shared.c", "");
    project
}

/// Write an application named `name` in `directory`, with one source.
fn application(project: &Project, directory: &str, name: &str, dependencies: &str) {
    project.write(
        &format!("{directory}/ccpm.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion.workspace = true\nlanguage = \"c\"\n\
             kind = \"app\"\n\n[package.build]\nsources = [\"source\"]\n\n\
             [dependencies]\n{dependencies}"
        ),
    );
    project.write(&format!("{directory}/source/{name}.c"), "");
}

/// The names of the packages a build made something of, in order of name.
fn built(report: &BuildReport) -> Vec<&str> {
    let mut names: Vec<&str> = report
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect();
    names.sort_unstable();
    names
}

/// Each locked package as its name, version and path.
fn locked(project: &Project) -> Vec<(String, String, String)> {
    Lockfile::from_path(project.path("ccpm.lock"))
        .unwrap()
        .packages
        .into_iter()
        .map(|package| {
            let LockedSource::Path { path } = package.source else {
                panic!("expected a path package, got {package:?}");
            };
            let path = path.to_string_lossy().into_owned();
            (package.name, package.version, path)
        })
        .collect()
}

/// A locked package as `locked` shows it.
fn entry(name: &str, version: &str, path: &str) -> (String, String, String) {
    (name.to_owned(), version.to_owned(), path.to_owned())
}

#[test]
fn the_root_builds_every_member_and_compiles_the_shared_library_once() {
    let project = two_applications();

    let report = project.build().unwrap();

    assert_eq!(built(&report), ["one", "shared", "two"]);
    // One unit for each application and one for the library they share.
    assert_eq!(report.compiled, 3);
    for artifact in ["one.nro", "two.nro", "deps/libshared.a"] {
        assert!(project.output(artifact).is_file(), "{artifact}");
    }
    for application in ["one.elf", "two.elf"] {
        let linked = project.output_lines(application);
        assert!(
            linked
                .iter()
                .any(|line| line.starts_with("archive:") && line.ends_with("libshared.a")),
            "{linked:?}"
        );
    }
    for member in ["apps/one", "apps/two", "libs/shared"] {
        assert!(!project.path(member).join("target").exists(), "{member}");
        assert!(!project.path(member).join("ccpm.lock").exists(), "{member}");
    }
}

#[test]
fn a_member_builds_into_the_target_directory_and_the_lock_of_the_root() {
    let project = two_applications();
    project.build().unwrap();
    let lock = fs::read_to_string(project.path("ccpm.lock")).unwrap();

    let report = project
        .build_from("apps/one", Selection::default())
        .unwrap();

    assert_eq!(built(&report), ["one"]);
    // The root build left every unit of this member up to date.
    assert_eq!(report.compiled, 0);
    assert_eq!(report.up_to_date, 2);
    assert!(!project.path("apps/one/target").exists());
    assert_eq!(fs::read_to_string(project.path("ccpm.lock")).unwrap(), lock);
}

#[test]
fn a_member_built_first_leaves_nothing_of_its_own_to_compile_again_at_the_root() {
    let project = two_applications();

    let member = project
        .build_from("apps/one", Selection::default())
        .unwrap();
    let root = project.build().unwrap();

    assert_eq!(member.compiled, 2);
    // Only the other application is left.
    assert_eq!(root.compiled, 1);
}

#[test]
fn the_one_lock_lists_the_members_with_paths_from_the_root() {
    let project = two_applications();

    project
        .build_from("apps/two", Selection::default())
        .unwrap();

    assert_eq!(
        locked(&project),
        [
            entry("one", "2.1.0", "apps/one"),
            entry("shared", "0.1.0", "libs/shared"),
            entry("two", "2.1.0", "apps/two"),
        ]
    );
}

#[test]
fn a_member_of_another_backend_is_not_resolved_through_this_one() {
    let project = two_applications();
    // The mock backend knows no such package, and does not build this member.
    project.replace(
        "apps/two/ccpm.toml",
        "[dependencies]\n",
        "[targets]\nswitch = [\"other\"]\n\n[dependencies]\nonly-elsewhere = {}\n",
    );
    let one = ["one".to_owned()];

    let report = project
        .build_from(
            "",
            Selection {
                packages: &one,
                ..Selection::default()
            },
        )
        .unwrap();

    assert_eq!(built(&report), ["one"]);
    let lock = fs::read_to_string(project.path("ccpm.lock")).unwrap();
    assert!(!lock.contains("only-elsewhere"), "{lock}");
}

#[test]
fn a_named_member_is_built_with_what_it_depends_on_alone() {
    let project = two_applications();
    let two = ["two".to_owned()];

    let report = project
        .build_from(
            "",
            Selection {
                packages: &two,
                ..Selection::default()
            },
        )
        .unwrap();

    assert_eq!(built(&report), ["two"]);
    assert_eq!(report.compiled, 2);
    assert!(!project.output("one.elf").exists());
}

#[test]
fn a_library_member_alone_is_built_into_its_archive() {
    let project = two_applications();

    let report = project
        .build_from("libs/shared", Selection::default())
        .unwrap();

    assert_eq!(built(&report), ["shared"]);
    assert_eq!(report.packages[0].executable, None);
    assert!(report.packages[0].artifact.is_file());
    assert_eq!(report.compiled, 1);
}

#[test]
fn a_root_package_shares_the_workspace_of_its_members() {
    let project = Project::new();
    project.write(
        "ccpm.toml",
        "[package]\nname = \"top\"\nversion = \"1.0.0\"\nlanguage = \"c\"\nkind = \"app\"\n\n\
         [package.build]\nsources = [\"source\"]\n\n[workspace]\nmembers = [\"other\"]\n\n\
         [workspace.package]\nversion = \"2.1.0\"\n",
    );
    project.write("source/top.c", "");
    application(&project, "other", "other", "");

    let report = project.build_from("other", Selection::default()).unwrap();

    assert_eq!(built(&report), ["other"]);
    assert!(project.output("other.nro").is_file());
    assert!(!project.path("other/target").exists());
    assert_eq!(
        locked(&project),
        [entry("other", "2.1.0", "other"), entry("top", "1.0.0", "."),]
    );
}

#[test]
fn an_application_that_fails_does_not_keep_the_others_from_being_packaged() {
    let project = two_applications();
    project.write("apps/one/source/one.c", COMPILE_ERROR);
    project.write("apps/two/source/two.c", COMPILE_WARNING);

    let error = project.build().unwrap_err();

    assert!(matches!(error, Error::UnitFailed { .. }), "{error:?}");
    assert!(project.output("two.nro").is_file());
    assert!(!project.output("one.nro").exists());
    assert_eq!(
        project.take_reported(),
        ["packaged two", "warning in two.c"]
    );
}

#[test]
fn a_dependency_outside_the_members_taking_the_name_of_one_is_refused() {
    let project = two_applications();
    project.replace(
        "ccpm.toml",
        "[workspace]\n",
        "[workspace]\nexclude = [\"elsewhere\"]\n",
    );
    project.library("elsewhere", "");
    project.replace(
        "elsewhere/ccpm.toml",
        "name = \"elsewhere\"",
        "name = \"ONE\"",
    );
    project.replace(
        "apps/two/ccpm.toml",
        "shared.workspace = true\n",
        "shared.workspace = true\nelsewhere = { path = \"../../elsewhere\" }\n",
    );

    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::Resolve(ccpm_resolver::Error::PackageNameCollision { .. })
        ),
        "{error:?}"
    );
    assert!(!project.path("target").exists());
}

#[test]
fn two_backends_of_one_target_are_not_given_one_file_to_make_each_its_way() {
    let project = two_applications();

    let error = project.build_with_two_backends(["one", "two"]).unwrap_err();

    assert!(
        matches!(&error, Error::ConflictingOutput { .. }),
        "{error:?}"
    );
    assert!(!project.path("target").exists());
}

#[test]
fn a_requirement_of_each_member_is_checked_against_the_version_offered() {
    let project = two_applications();
    // The mock backend offers 0.5.0-1, which the first member accepts and the second does not.
    for (name, requirement) in [("one", ">=0.4"), ("two", "<0.5")] {
        project.replace(
            &format!("apps/{name}/ccpm.toml"),
            "shared.workspace = true\n",
            &format!("shared.workspace = true\nswitch-zlib = \"{requirement}\"\n"),
        );
    }

    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::Resolve(ccpm_resolver::Error::VersionUnavailable { dependency, .. })
                if dependency == "switch-zlib"
        ),
        "{error:?}"
    );
    let message = error.to_string();
    assert!(message.contains("\">=0.4\" from one"), "{message}");
    assert!(message.contains("\"<0.5\" from two"), "{message}");
    assert!(!project.path("target").exists());
}
