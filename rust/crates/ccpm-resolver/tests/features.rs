//! Which features and optional dependencies a graph activates, and what that leaves to build.

mod support;

use std::fs;

use ccpm_core::Target;
use ccpm_manifest::{Lockfile, Manifest};
use ccpm_resolver::{
    ActivationError, ActiveFeatures, Error, FeatureRequest, FeatureRoot, GraphFeatures,
    LockedPackageUnavailable, Requester, Result, activate, check_request, resolve,
};
use support::{Source, offered};
use tempfile::TempDir;

/// A tree of packages: the application `app` at its root, and libraries below it.
struct Tree {
    root: TempDir,
    application: Manifest,
}

impl Tree {
    /// A tree whose application holds these tables.
    fn new(tables: &str) -> Self {
        let application = Manifest::from_toml_str(&format!(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"c\"\nkind = \"app\"\n\n{tables}"
        ))
        .unwrap();
        application.validate().unwrap();
        Tree {
            root: TempDir::new().unwrap(),
            application,
        }
    }

    /// Add the library `name` in the directory of that name, holding these tables.
    fn library(self, name: &str, tables: &str) -> Self {
        let directory = self.root.path().join(name);
        fs::create_dir(&directory).unwrap();
        fs::write(
            directory.join("ccpm.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"lib\"\n\n[lib]\n\n{tables}"
            ),
        )
        .unwrap();
        self
    }

    fn root(&self) -> FeatureRoot<'_> {
        FeatureRoot {
            directory: self.root.path(),
            manifest: &self.application,
        }
    }

    /// The activation of `request` for the Switch.
    fn activated(&self, request: &FeatureRequest) -> Result<ActiveFeatures> {
        activate(&[self.root()], &switch(), request)
    }

    /// The activation of a command line asking for `features`.
    fn asked(&self, features: &str) -> ActiveFeatures {
        self.activated(&request(features)).unwrap()
    }

    /// What the lockfile records of the application, held to `held`.
    fn lock(&self, source: &Source, held: &Lockfile) -> Result<Lockfile> {
        resolve(
            &self.application,
            self.root.path(),
            &switch(),
            source,
            held,
            &GraphFeatures::default(),
        )
    }

    /// The same resolution for a build that asks for `features`.
    fn lock_to_build(&self, source: &Source, held: &Lockfile, features: &str) -> Result<Lockfile> {
        resolve(
            &self.application,
            self.root.path(),
            &switch(),
            source,
            held,
            &GraphFeatures {
                locked: None,
                needed: Some(&self.asked(features)),
            },
        )
    }
}

fn switch() -> Target {
    Target::new("switch").unwrap()
}

/// A command line asking for `features`, the default ones among them.
fn request(features: &str) -> FeatureRequest {
    FeatureRequest::new(&[features.to_owned()], false, true).unwrap()
}

/// The active features of `package`.
fn features<'a>(active: &'a ActiveFeatures, package: &str) -> Vec<&'a str> {
    active.features_of(package).collect()
}

/// The names of the locked packages.
fn names(lockfile: &Lockfile) -> Vec<&str> {
    lockfile
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect()
}

/// A source offering each of these at one version.
fn source(names: &[&str]) -> Source {
    Source::offering(
        names
            .iter()
            .map(|name| offered(name, "1.0-1", &[]))
            .collect(),
    )
}

/// The activation failure of a result.
fn refusal<T: std::fmt::Debug>(result: Result<T>) -> ActivationError {
    match result {
        Err(Error::Activation(error)) => error,
        other => panic!("expected an activation failure, got {other:?}"),
    }
}

#[test]
fn default_features_are_on_until_a_command_turns_them_off() {
    let tree = Tree::new("[features]\ndefault = [\"tls\"]\ntls = []\nextra = []\n");

    assert_eq!(features(&tree.asked(""), "app"), ["default", "tls"]);
    assert_eq!(
        features(&tree.asked("extra"), "app"),
        ["default", "extra", "tls"]
    );
    let quiet = FeatureRequest::new(&["extra".to_owned()], false, false).unwrap();
    assert_eq!(features(&tree.activated(&quiet).unwrap(), "app"), ["extra"]);
    let every = FeatureRequest::new(&[], true, false).unwrap();
    assert_eq!(
        features(&tree.activated(&every).unwrap(), "app"),
        ["default", "extra", "tls"]
    );
}

#[test]
fn a_package_takes_the_union_of_what_its_users_ask() {
    let tree = Tree::new("[dependencies]\nnet = { path = \"net\" }\nweb = { path = \"web\" }\n")
        .library(
            "net",
            "[dependencies]\nlog = { path = \"../log\", default-features = false, \
         features = [\"file\"] }\n",
        )
        .library(
            "web",
            "[dependencies]\nlog = { path = \"../log\", features = [\"color\"] }\n",
        )
        .library(
            "log",
            "[features]\ndefault = [\"std\"]\nstd = []\nfile = []\ncolor = []\nunused = []\n",
        );

    let active = tree.asked("");

    // `web` keeps the default features, which `net` alone does not turn off.
    assert_eq!(
        features(&active, "log"),
        ["color", "default", "file", "std"]
    );
}

#[test]
fn a_dependency_every_user_declares_without_default_features_takes_none() {
    let tree = Tree::new("[dependencies]\nlog = { path = \"log\", default-features = false }\n")
        .library("log", "[features]\ndefault = [\"std\"]\nstd = []\n");

    assert!(features(&tree.asked(""), "log").is_empty());
}

#[test]
fn an_optional_dependency_is_locked_and_built_only_when_a_feature_turns_it_on() {
    let tree = Tree::new(
        "[dependencies]\ncurl = { optional = true }\nzlib = {}\n\
         extra = { path = \"extra\", optional = true }\n",
    )
    .library("extra", "[dependencies]\nsdl = {}\n");

    let locked = tree
        .lock(&source(&["curl", "zlib", "sdl"]), &Lockfile::default())
        .unwrap();

    assert_eq!(names(&locked), ["curl", "extra", "sdl", "zlib"]);
    assert_eq!(names(&tree.asked("").restrict(&locked)), ["zlib"]);
    assert_eq!(
        names(&tree.asked("curl").restrict(&locked)),
        ["curl", "zlib"]
    );
    assert_eq!(
        names(&tree.asked("extra").restrict(&locked)),
        ["extra", "sdl", "zlib"]
    );
}

#[test]
fn a_weak_feature_waits_for_something_else_to_activate_the_dependency() {
    for features_table in [
        "[features]\nssl = [\"net?/ssl\"]\nnetwork = [\"dep:net\"]\n",
        // The same, the weak value read after what activates the dependency.
        "[features]\nssl = [\"net?/ssl\"]\nanet = [\"dep:net\"]\n",
    ] {
        let tree = Tree::new(&format!(
            "[dependencies]\nnet = {{ path = \"net\", optional = true }}\n\n{features_table}"
        ))
        .library("net", "[features]\nssl = []\n");
        let activator = if features_table.contains("anet") {
            "anet"
        } else {
            "network"
        };

        let alone = tree.asked("ssl");
        let both = tree.asked(&format!("ssl,{activator}"));

        assert!(features(&alone, "net").is_empty(), "{features_table}");
        assert_eq!(features(&both, "net"), ["ssl"], "{features_table}");
    }
}

#[test]
fn a_feature_of_a_dependency_activates_it_and_the_feature_of_its_name() {
    let tree = Tree::new(
        "[dependencies]\nnet = { path = \"net\", optional = true }\n\n\
         [features]\nssl = [\"net/ssl\"]\n",
    )
    .library("net", "[features]\nssl = []\n");

    let active = tree.asked("ssl");

    assert_eq!(features(&active, "app"), ["net", "ssl"]);
    assert_eq!(features(&active, "net"), ["ssl"]);
    assert_eq!(features(&tree.asked("net/ssl"), "net"), ["ssl"]);
}

#[test]
fn dep_leaves_the_dependency_without_a_feature_of_its_name() {
    let tree = Tree::new(
        "[dependencies]\ncurl = { optional = true }\n\n[features]\nnetwork = [\"dep:curl\"]\n",
    );

    let locked = tree.lock(&source(&["curl"]), &Lockfile::default()).unwrap();

    let active = tree.asked("network");
    assert_eq!(features(&active, "app"), ["network"]);
    assert_eq!(names(&active.restrict(&locked)), ["curl"]);
}

#[test]
fn an_optional_dependency_of_a_library_is_locked_only_when_something_asks_for_it() {
    let library = "[dependencies]\ncurl = { optional = true }\nsdl = { optional = true }\n";
    let tree = Tree::new("[dependencies]\nnet = { path = \"net\", features = [\"curl\"] }\n")
        .library("net", library);

    // `sdl` is of a dependency, and nothing asks for it: the source is not asked for it either.
    let locked = tree.lock(&source(&["curl"]), &Lockfile::default()).unwrap();

    assert_eq!(names(&locked), ["curl", "net"]);
    assert_eq!(locked.packages[1].dependencies, ["curl"]);
}

#[test]
fn a_dependency_of_another_target_is_activated_for_that_target_alone() {
    let tree = Tree::new(
        "[dependencies]\n\n[features]\nnetwork = [\"dep:curl\", \"curl/ssl\"]\n\n\
         [targets.pc]\nbackends = [\"gcc\"]\n\n\
         [targets.pc.dependencies]\ncurl = { optional = true }\n",
    );

    let active = tree.asked("network");

    assert_eq!(features(&active, "app"), ["network"]);
    let locked = tree.lock(&source(&[]), &Lockfile::default()).unwrap();
    assert!(locked.packages.is_empty());
}

#[test]
fn a_feature_no_selected_package_has_is_refused_naming_its_manifest() {
    let tree = Tree::new("[dependencies]\nzlib = {}\n\n[features]\ntls = []\n");

    check_request(&[tree.root()], &request("tls,app/tls,zlib/x")).unwrap();
    let error = refusal(check_request(&[tree.root()], &request("tsl,other/tls,tls")));

    let manifest = tree.root.path().join("ccpm.toml");
    assert_eq!(
        error,
        ActivationError::UnknownFeatures {
            features: vec!["tsl".to_owned(), "other/tls".to_owned()],
            manifests: vec![manifest.clone()],
        }
    );
    assert!(
        error.to_string().contains(&manifest.display().to_string()),
        "{error}"
    );
}

#[test]
fn a_feature_a_dependency_does_not_declare_is_refused_naming_both_manifests() {
    let tree = Tree::new("[dependencies]\nnet = { path = \"net\", features = [\"ssl\"] }\n")
        .library("net", "");

    let error = refusal(tree.activated(&FeatureRequest::default()));

    let asking = tree.root.path().join("ccpm.toml");
    assert!(
        matches!(&error, ActivationError::FeatureNotDeclared { requester, package, feature, .. }
            if *requester == Requester::Manifest(asking.clone())
                && package == "net" && feature == "ssl"),
        "{error:?}"
    );
    let message = error.to_string();
    let asked = tree.root.path().join("net").join("ccpm.toml");
    assert!(message.contains(&asking.display().to_string()), "{message}");
    assert!(message.contains(&asked.display().to_string()), "{message}");
}

#[test]
fn a_registry_package_has_no_feature_to_ask_for() {
    for tables in [
        "[dependencies]\ncurl = { features = [\"ssl\"] }\n",
        "[dependencies]\ncurl = {}\n\n[features]\nssl = [\"curl/ssl\"]\n",
    ] {
        let tree = Tree::new(tables);

        // The lockfile records every feature, so it is refused whatever a build asks for.
        let error = refusal(tree.lock(&source(&["curl"]), &Lockfile::default()));

        assert!(
            matches!(&error, ActivationError::RegistryFeature { package, feature, .. }
                if package == "curl" && feature == "ssl"),
            "{error:?}"
        );
    }
}

#[test]
fn a_feature_of_a_git_dependency_is_accepted_while_nothing_fetches_it() {
    let tree = Tree::new(
        "[dependencies]\nnet = { git = \"https://example.invalid/net.git\", features = [\"tls\"] }\n\n\
         [features]\nssl = [\"net/ssl\"]\n",
    );

    let locked = tree.lock(&source(&[]), &Lockfile::default()).unwrap();

    assert_eq!(names(&tree.asked("ssl").restrict(&locked)), ["net"]);
}

#[test]
fn two_packages_whose_features_give_one_define_are_refused_naming_both() {
    for (first, first_feature, second, second_feature, define) in [
        (
            "net-lib",
            "tls",
            "net_lib",
            "tls",
            "CCPM_PACKAGE_NET_LIB_FEATURE_TLS",
        ),
        (
            "a",
            "feature_b",
            "a_feature",
            "b",
            "CCPM_PACKAGE_A_FEATURE_FEATURE_B",
        ),
    ] {
        // Refused whether or not the features are active, as within one package.
        let tree = Tree::new(&format!(
            "[dependencies]\n{first} = {{ path = \"{first}\" }}\n\
             {second} = {{ path = \"{second}\" }}\n"
        ))
        .library(first, &format!("[features]\n{first_feature} = []\n"))
        .library(second, &format!("[features]\n{second_feature} = []\n"));

        let error = refusal(tree.activated(&FeatureRequest::default())).to_string();

        let manifest = |package: &str| tree.root.path().join(package).join("ccpm.toml");
        for expected in [
            define.to_owned(),
            format!("`{first_feature}` of {first}"),
            format!("`{second_feature}` of {second}"),
            manifest(first).display().to_string(),
            manifest(second).display().to_string(),
        ] {
            assert!(error.contains(&expected), "{expected}: {error}");
        }
    }
}

#[test]
fn two_directories_of_one_name_are_refused_for_their_name_before_their_defines() {
    let tree =
        Tree::new("[dependencies]\nnet = { path = \"net\" }\nother = { path = \"other\" }\n")
            .library("net", "[features]\ntls = []\n")
            .library("other", "[features]\ntls = []\n");
    let manifest = tree.root.path().join("other").join("ccpm.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        text.replace("name = \"other\"", "name = \"Net\""),
    )
    .unwrap();

    let refused = tree.lock(&source(&[]), &Lockfile::default());

    assert!(
        matches!(refused, Err(Error::PackageNameCollision { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_locked_package_nothing_active_needs_may_be_gone_and_keeps_its_entry() {
    let tree = Tree::new("[dependencies]\ncurl = { optional = true }\nzlib = {}\n");
    let held = tree
        .lock(&source(&["curl", "zlib"]), &Lockfile::default())
        .unwrap();
    let moved = Source::offering(vec![
        offered("curl", "2.0-1", &[]),
        offered("zlib", "1.0-1", &[]),
    ]);

    let kept = tree.lock_to_build(&moved, &held, "").unwrap();

    assert_eq!(kept, held);
    for needing in [
        tree.lock_to_build(&moved, &held, "curl"),
        tree.lock(&moved, &held),
    ] {
        assert!(matches!(
            needing,
            Err(Error::LockedPackagesUnavailable { packages })
                if matches!(&packages[..], [LockedPackageUnavailable::VersionMoved { package, .. }]
                    if package == "curl"),
        ));
    }
    let holding = moved.holding(&[offered("curl", "1.0-1", &[])]);
    assert_eq!(tree.lock_to_build(&holding, &held, "curl").unwrap(), held);
}
