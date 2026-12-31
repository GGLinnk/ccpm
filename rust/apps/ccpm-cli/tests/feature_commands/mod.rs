//! What the commands of `ccpm` do with features.

use std::fs;

use crate::Home;
use crate::package_source::{failed, succeeded};

/// What the package source offers.
const OFFERED: &str = "curl=1.0.0-1";

impl Home {
    /// A home holding the fake plugin and an application with features and an optional dependency.
    fn featured() -> Self {
        let home = Home::new();
        home.install_fake_plugin();
        fs::write(
            home.0.path().join("ccpm.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n\n\
             [package.build]\nsources = [\"source\"]\n\n[targets]\nswitch = [\"fake\"]\n\n\
             [dependencies]\ncurl = { optional = true }\n\n\
             [features]\ndefault = [\"tls\"]\ntls = []\nnet = [\"dep:curl\"]\n",
        )
        .unwrap();
        fs::create_dir_all(home.0.path().join("source")).unwrap();
        fs::write(home.0.path().join("source").join("main.c"), "").unwrap();
        home
    }

    /// The feature defines a build of the application compiles with.
    ///
    /// The output of an earlier build is removed, so every source is compiled again.
    fn built_defines(&self, arguments: &[&str], environment: &[(&str, &str)]) -> Vec<String> {
        succeeded(&self.offering(OFFERED, &["clean"], &[]));
        let journal = self.0.path().join("journal");
        let _ = fs::remove_file(&journal);
        let mut all = vec![("FAKE_PLUGIN_JOURNAL", journal.to_str().unwrap())];
        all.extend_from_slice(environment);
        let mut command = vec!["build"];
        command.extend_from_slice(arguments);
        succeeded(&self.offering(OFFERED, &command, &all));
        fs::read_to_string(journal)
            .unwrap()
            .lines()
            .filter_map(|line| line.strip_prefix("define CCPM_FEATURE_"))
            .map(str::to_owned)
            .collect()
    }
}

#[test]
fn a_build_takes_its_features_from_its_options_and_their_variables() {
    let home = Home::featured();

    assert_eq!(home.built_defines(&[], &[]), ["DEFAULT", "TLS"]);
    assert_eq!(
        home.built_defines(&["--features", "net"], &[]),
        ["DEFAULT", "NET", "TLS"]
    );
    assert_eq!(
        home.built_defines(&[], &[("CCPM_FEATURES", "net,tls")]),
        ["DEFAULT", "NET", "TLS"]
    );
    assert!(
        home.built_defines(&["--no-default-features"], &[])
            .is_empty()
    );
    assert_eq!(
        home.built_defines(&["-F", "net"], &[("CCPM_NO_DEFAULT_FEATURES", "true")]),
        ["NET"]
    );
    for (arguments, environment) in [
        (&["--all-features"][..], &[][..]),
        (&[][..], &[("CCPM_ALL_FEATURES", "true")][..]),
    ] {
        assert_eq!(
            home.built_defines(arguments, environment),
            ["DEFAULT", "NET", "TLS"]
        );
    }
}

#[test]
fn an_optional_dependency_is_locked_by_every_build_and_installed_when_asked_for() {
    let home = Home::featured();

    succeeded(&home.offering(OFFERED, &["build"], &[]));

    assert!(home.held().is_empty(), "{:?}", home.held());
    let lock = home.lock_text();
    assert!(lock.contains("name = \"curl\""), "{lock}");

    succeeded(&home.offering(OFFERED, &["build", "--features", "net", "--locked"], &[]));

    assert_eq!(home.held(), ["curl=1.0.0-1"]);
    assert_eq!(home.lock_text(), lock);
}

#[test]
fn the_tree_shows_the_dependencies_of_the_features_asked_for() {
    let home = Home::featured();

    let without = succeeded(&home.offering(OFFERED, &["tree"], &[]));
    let with = succeeded(&home.offering(OFFERED, &["tree", "--features", "net"], &[]));

    assert!(!without.contains("curl"), "{without}");
    assert!(with.contains("curl 1.0.0-1"), "{with}");
}

#[test]
fn a_feature_that_cannot_be_given_is_refused_with_what_is_wrong() {
    let home = Home::featured();
    let manifest = home.0.path().join("ccpm.toml");

    let unknown = failed(&home.offering(OFFERED, &["build", "--features", "nett"], &[]));
    for expected in ["nett", "ccpm.toml"] {
        assert!(unknown.contains(expected), "{expected}: {unknown}");
    }
    let unknown = failed(&home.offering(OFFERED, &["tree", "--features", "nett"], &[]));
    assert!(unknown.contains("nett"), "{unknown}");
    let explicit = failed(&home.offering(OFFERED, &["build", "--features", "dep:curl"], &[]));
    assert!(explicit.contains("only a manifest"), "{explicit}");
    assert!(!home.0.path().join("target").exists());

    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        text.replace("tls = []", "tls = [\"net\"]\nloop = [\"loop\"]"),
    )
    .unwrap();
    let cycle = failed(&home.offering(OFFERED, &["build"], &[]));
    for expected in ["ccpm.toml", "cycle", "loop -> loop"] {
        assert!(cycle.contains(expected), "{expected}: {cycle}");
    }
}
