//! Building with features, through `ccpm_build::build` with mock tools.

use std::collections::BTreeSet;
use std::fs;

use ccpm_build::Error;
use ccpm_resolver::{ActivationError, LockedPackageUnavailable};
use ccpm_workspace::Selection;

use crate::support::{FIRST_VERSION, Project};

/// An application whose feature `net` adds a path library and a registry package.
fn networked() -> Project {
    let project = Project::new();
    project.application(
        "netlib = { path = \"netlib\", optional = true, features = [\"tls\"] }\n\
         switch-curl = { optional = true, links = \"curl\" }\n\
         switch-zlib = { links = \"z\" }\n\n\
         [features]\nnet = [\"dep:netlib\", \"dep:switch-curl\"]\nfast-math = []\n",
    );
    project.library(
        "netlib",
        "\n[features]\ndefault = [\"ipv4\"]\nipv4 = []\ntls = []\nunused = []\n",
    );
    project
}

/// The feature defines the compiles of `package` were given, each once.
fn defines(project: &Project, package: &str) -> BTreeSet<String> {
    let objects = project.output(&format!("obj/{package}"));
    let mut defines = BTreeSet::new();
    for object in fs::read_dir(objects).unwrap() {
        let text = fs::read_to_string(object.unwrap().path()).unwrap();
        defines.extend(
            text.lines()
                .filter_map(|line| line.strip_prefix("define:CCPM_FEATURE_"))
                .map(str::to_owned),
        );
    }
    defines
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// The library names the last link received.
fn linked_libraries(project: &Project) -> Vec<String> {
    project
        .output_lines("demoapp.elf")
        .iter()
        .filter_map(|line| line.strip_prefix("library:"))
        .map(str::to_owned)
        .collect()
}

fn lock_text(project: &Project) -> String {
    fs::read_to_string(project.path("ccpm.lock")).unwrap()
}

#[test]
fn a_feature_turned_on_changes_the_defines_and_the_graph_and_off_restores_both() {
    let project = networked();

    let assert_off = || {
        assert_eq!(defines(&project, "demoapp"), set(&[]));
        assert!(project.linked_archives().is_empty());
        assert_eq!(linked_libraries(&project), ["z"]);
    };
    project.build().unwrap();
    assert_off();
    assert_eq!(
        project.held(),
        [("switch-zlib".to_owned(), FIRST_VERSION.to_owned())]
    );
    let lock = lock_text(&project);
    // The lockfile records what every feature asks for, installed or not.
    for name in ["netlib", "switch-curl", "switch-zlib"] {
        assert!(lock.contains(&format!("name = \"{name}\"")), "{lock}");
    }

    project.ask(&["net", "fast-math"]);
    let report = project.build().unwrap();

    assert_eq!(report.compiled, 2);
    assert_eq!(defines(&project, "demoapp"), set(&["FAST_MATH", "NET"]));
    assert_eq!(
        defines(&project, "netlib"),
        set(&["DEFAULT", "IPV4", "TLS"])
    );
    assert_eq!(project.linked_archives(), ["libnetlib.a"]);
    assert_eq!(linked_libraries(&project), ["curl", "z"]);
    assert!(project.held().iter().any(|(name, _)| name == "switch-curl"));
    assert_eq!(lock_text(&project), lock);

    project.ask(&[]);
    let report = project.build().unwrap();

    assert_eq!(report.compiled, 1);
    assert_off();
    assert_eq!(lock_text(&project), lock);
}

#[test]
fn the_sources_of_a_merged_library_see_its_features_and_not_the_applications() {
    let project = Project::new();
    project.application(
        "inline = { path = \"inline\", features = [\"wide\"] }\n\n[features]\ndefault = [\"app\"]\napp = []\n",
    );
    project.library("inline", "merge = \"source\"\n\n[features]\nwide = []\n");

    project.build().unwrap();

    // Both are compiled as part of the application, each with its own features.
    let objects = fs::read_dir(project.output("obj/demoapp")).unwrap();
    let mut seen: Vec<BTreeSet<String>> = objects
        .map(|object| object.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "o"))
        .map(|object| {
            fs::read_to_string(object)
                .unwrap()
                .lines()
                .filter_map(|line| line.strip_prefix("define:CCPM_FEATURE_"))
                .map(str::to_owned)
                .collect()
        })
        .collect();
    seen.sort();
    assert_eq!(seen, [set(&["APP", "DEFAULT"]), set(&["WIDE"])]);
}

#[test]
fn an_unknown_feature_stops_the_build_before_anything_is_made() {
    let project = networked();
    project.ask(&["nett"]);

    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::Resolve(ccpm_resolver::Error::Activation(
                ActivationError::UnknownFeatures { features, .. }
            )) if features == &["nett"]
        ),
        "{error:?}"
    );
    assert!(!project.path("target").exists());
    assert!(!project.path("ccpm.lock").exists());
}

#[test]
fn a_moved_package_no_active_feature_needs_does_not_stop_a_build() {
    let project = Project::new();
    project.application("switch-curl = { optional = true }\nswitch-zlib = {}\n");
    project.build().unwrap();
    let lock = lock_text(&project);
    project.offer("0.6.0-1");

    project.build().unwrap();

    assert_eq!(lock_text(&project), lock);
    project.ask(&["switch-curl"]);
    let error = project.build().unwrap_err();
    assert!(
        matches!(
            &error,
            Error::Resolve(ccpm_resolver::Error::LockedPackagesUnavailable { packages })
                if matches!(&packages[..], [LockedPackageUnavailable::VersionMoved { package, .. }]
                    if package == "switch-curl")
        ),
        "{error:?}"
    );
}

/// A virtual workspace of `one`, which asks `shared` for `alpha`, and `two`, which asks for `beta`
/// and has an optional library of its own below the root.
fn workspace() -> Project {
    let project = Project::new();
    project.write(
        "ccpm.toml",
        "[workspace]\nmembers = [\"one\", \"two\", \"shared\"]\n\n\
         [workspace.dependencies]\nshared = { path = \"shared\" }\n",
    );
    for (name, tables) in [
        (
            "one",
            "shared = { workspace = true, features = [\"alpha\"] }\n\n[features]\nloud = [\"shared/loud\"]\n",
        ),
        (
            "two",
            "shared = { workspace = true, features = [\"beta\"] }\n\
             extra = { path = \"../extra\", optional = true }\nswitch-curl = {}\n",
        ),
    ] {
        project.write(
            &format!("{name}/ccpm.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"app\"\n\n[package.build]\nsources = [\"source\"]\n\n\
                 [dependencies]\n{tables}"
            ),
        );
        project.write(&format!("{name}/source/{name}.c"), "");
    }
    project.library("shared", "\n[features]\nalpha = []\nbeta = []\nloud = []\n");
    project.library("extra", "");
    project
}

#[test]
fn the_members_built_together_share_the_union_of_what_they_ask() {
    let project = workspace();

    project.build().unwrap();
    assert_eq!(defines(&project, "shared"), set(&["ALPHA", "BETA"]));

    // A member built alone takes what it asks, and what the command line asks of it.
    let one = ["one".to_owned()];
    let alone = Selection {
        packages: &one,
        ..Selection::default()
    };
    project.ask(&["one/loud"]);
    project.build_from("", alone).unwrap();
    assert_eq!(defines(&project, "shared"), set(&["ALPHA", "LOUD"]));
}

#[test]
fn a_build_installs_what_its_packages_need_and_locks_every_member() {
    let project = workspace();
    let one = ["one".to_owned()];
    let alone = Selection {
        packages: &one,
        ..Selection::default()
    };

    project.build_from("", alone).unwrap();

    // `switch-curl` is of the other member.
    assert!(project.held().is_empty(), "{:?}", project.held());
    let lock = lock_text(&project);
    // An optional library below the root is a member, its path written from the root.
    for entry in [
        "name = \"extra\"",
        "path = \"extra\"",
        "name = \"switch-curl\"",
    ] {
        assert!(lock.contains(entry), "{entry}: {lock}");
    }
}

/// The defines in the long form each compile output of `package` holds, by package and feature.
fn package_defines(project: &Project, package: &str) -> BTreeSet<String> {
    let objects = project.output(&format!("obj/{package}"));
    let mut defines = BTreeSet::new();
    for object in fs::read_dir(objects).unwrap() {
        let text = fs::read_to_string(object.unwrap().path()).unwrap();
        defines.extend(
            text.lines()
                .filter_map(|line| line.strip_prefix("define:CCPM_PACKAGE_"))
                .map(str::to_owned),
        );
    }
    defines
}

/// An application on `outer`, which is on `inner`, and on `bare`, which exports no header.
///
/// Each has a `default` feature of one feature.
fn layered() -> Project {
    let project = Project::new();
    project.application(
        "outer = { path = \"outer\" }\nbare = { path = \"bare\" }\n\n\
         [features]\ndefault = [\"app\"]\napp = []\n",
    );
    project.library(
        "outer",
        "\n[dependencies]\ninner = { path = \"../inner\" }\n\n[features]\ndefault = [\"o\"]\no = []\n",
    );
    project.library("inner", "\n[features]\ndefault = [\"i\"]\ni = []\n");
    project.library("bare", "\n[features]\ndefault = [\"b\"]\nb = []\n");
    project.replace("bare/ccpm.toml", "includes = [\"include\"]\n", "");
    project
}

/// The long form of `default` and of one feature for each of these packages.
fn long(packages: &[(&str, &str)]) -> BTreeSet<String> {
    packages
        .iter()
        .flat_map(|(package, feature)| {
            [
                format!("{package}_FEATURE_DEFAULT"),
                format!("{package}_FEATURE_{feature}"),
            ]
        })
        .collect()
}

#[test]
fn a_source_sees_the_features_of_every_package_whose_headers_it_can_include() {
    let project = layered();

    project.build().unwrap();

    assert_eq!(
        package_defines(&project, "demoapp"),
        long(&[("DEMOAPP", "APP"), ("OUTER", "O"), ("INNER", "I")])
    );
    assert_eq!(
        package_defines(&project, "outer"),
        long(&[("OUTER", "O"), ("INNER", "I")])
    );
    assert_eq!(package_defines(&project, "inner"), long(&[("INNER", "I")]));
    // Its own sources alone read what it has.
    assert_eq!(package_defines(&project, "bare"), long(&[("BARE", "B")]));
}

#[test]
fn the_short_form_stays_private_to_its_package() {
    let project = layered();

    project.build().unwrap();

    assert_eq!(defines(&project, "demoapp"), set(&["APP", "DEFAULT"]));
    assert_eq!(defines(&project, "outer"), set(&["DEFAULT", "O"]));
    assert_eq!(defines(&project, "inner"), set(&["DEFAULT", "I"]));
}

/// The long form defines of each object of the application, one set for each, in order.
fn application_objects(project: &Project) -> Vec<BTreeSet<String>> {
    let mut seen: Vec<BTreeSet<String>> = fs::read_dir(project.output("obj/demoapp"))
        .unwrap()
        .map(|object| object.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "o"))
        .map(|object| {
            fs::read_to_string(object)
                .unwrap()
                .lines()
                .filter_map(|line| line.strip_prefix("define:CCPM_PACKAGE_"))
                .map(str::to_owned)
                .collect()
        })
        .collect();
    seen.sort();
    seen
}

#[test]
fn a_merged_library_reads_the_headers_of_the_application_as_the_application_does() {
    let project = Project::new();
    project.application(
        "inline = { path = \"inline\" }\n\n[features]\ndefault = [\"app\"]\napp = []\n",
    );
    project.library(
        "inline",
        "merge = \"source\"\n\n[features]\ndefault = [\"m\"]\nm = []\n",
    );

    project.build().unwrap();
    // The application exports no folder of headers, so the library reads none of them.
    let both = long(&[("DEMOAPP", "APP"), ("INLINE", "M")]);
    assert_eq!(
        application_objects(&project),
        [both.clone(), long(&[("INLINE", "M")])]
    );

    project.replace(
        "ccpm.toml",
        "sources = [\"source\"]",
        "sources = [\"source\"]\nincludes = [\"include\"]",
    );
    project.build().unwrap();

    assert_eq!(application_objects(&project), [both.clone(), both]);
}

/// The objects of one package.
fn objects_of(project: &Project, package: &str) -> impl Iterator<Item = std::path::PathBuf> {
    fs::read_dir(project.output(&format!("obj/{package}")))
        .unwrap()
        .map(|object| object.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "o"))
}

/// Mark the objects of these packages, which only compiling them again removes.
fn mark_objects(project: &Project, packages: &[&str]) {
    for package in packages {
        for object in objects_of(project, package) {
            fs::write(object, "untouched").unwrap();
        }
    }
}

/// The packages among these with an object compiled again since it was marked.
fn compiled_again<'a>(project: &Project, packages: &[&'a str]) -> Vec<&'a str> {
    packages
        .iter()
        .copied()
        .filter(|package| {
            objects_of(project, package)
                .any(|object| fs::read_to_string(object).unwrap() != "untouched")
        })
        .collect()
}

#[test]
fn a_feature_of_a_dependency_compiles_again_those_that_read_its_headers_and_no_other() {
    let project = Project::new();
    project.application(
        "user = { path = \"user\" }\nother = { path = \"other\" }\nshape = { path = \"shape\" }\n\
         bare = { path = \"bare\" }\n",
    );
    project.library(
        "user",
        "\n[dependencies]\nshape = { path = \"../shape\" }\n",
    );
    project.library("other", "");
    project.library("shape", "\n[features]\nwide = []\n");
    project.library("bare", "\n[features]\nwide = []\n");
    project.replace("bare/ccpm.toml", "includes = [\"include\"]\n", "");
    let all = ["demoapp", "user", "other", "shape", "bare"];
    project.build().unwrap();

    mark_objects(&project, &all);
    project.ask(&["shape/wide"]);
    project.build().unwrap();

    assert_eq!(compiled_again(&project, &all), ["demoapp", "user", "shape"]);

    mark_objects(&project, &all);
    project.ask(&["shape/wide", "bare/wide"]);
    project.build().unwrap();

    // Nothing reads a header of a package that exports none.
    assert_eq!(compiled_again(&project, &all), ["bare"]);
}
