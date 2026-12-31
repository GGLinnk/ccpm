//! What the commands of `ccpm` do to `ccpm.lock`.

use std::fs;
use std::process::Output;

use crate::{Home, printed};

/// The source offering the version first locked.
const FIRST: &str = "glm=1.0.0-1,curl=1.0.0-1,zlib=1.0.0-1";

/// The source after it moved.
const NEXT: &str = "glm=1.1.0-1,curl=1.1.0-1,zlib=1.1.0-1";

impl Home {
    /// Write an application on `glm` whose manifest ends with `targets`.
    fn application_on_glm(&self, targets: &str) {
        fs::write(
            self.0.path().join("ccpm.toml"),
            format!(
                "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"app\"\n\n[package.build]\nsources = [\"source\"]\n\n\
                 [dependencies]\nglm = {{}}\n\n{targets}"
            ),
        )
        .unwrap();
        fs::create_dir_all(self.0.path().join("source")).unwrap();
        fs::write(self.0.path().join("source").join("main.c"), "").unwrap();
    }

    /// A home holding the fake plugin and an application on `glm` for `switch`.
    fn locking() -> Self {
        let home = Home::new();
        home.install_fake_plugin();
        home.application_on_glm("[targets]\nswitch = [\"fake\"]\n");
        home
    }

    /// Run a command with a working fake plugin, whose source offers `packages`.
    fn offering(&self, packages: &str, arguments: &[&str], environment: &[(&str, &str)]) -> Output {
        let mut all = vec![
            ("FAKE_PLUGIN_TOOLCHAIN", "ready"),
            ("FAKE_PLUGIN_PACKAGES", packages),
        ];
        all.extend_from_slice(environment);
        self.run(arguments, &all, "")
    }

    /// The text of `ccpm.lock`, empty when there is none.
    fn lock_text(&self) -> String {
        fs::read_to_string(self.0.path().join("ccpm.lock")).unwrap_or_default()
    }

    /// Each locked package as its name and version.
    fn locked(&self) -> Vec<(String, String)> {
        let lock: toml::Table = self.lock_text().parse().unwrap();
        lock["package"]
            .as_array()
            .unwrap()
            .iter()
            .map(|package| {
                let field = |name: &str| package[name].as_str().unwrap().to_owned();
                (field("name"), field("version"))
            })
            .collect()
    }
}

/// What a command printed, having succeeded.
fn succeeded(output: &Output) -> String {
    let printed = printed(output);
    assert!(output.status.success(), "{printed}");
    printed
}

/// What a command printed, having failed.
fn failed(output: &Output) -> String {
    let printed = printed(output);
    assert!(!output.status.success(), "{printed}");
    printed
}

fn entry(name: &str, version: &str) -> (String, String) {
    (name.to_owned(), version.to_owned())
}

#[test]
fn a_build_keeps_the_locked_version_until_an_update_moves_it() {
    let home = Home::locking();
    succeeded(&home.offering(FIRST, &["build"], &[]));
    let first = home.lock_text();

    let printed = failed(&home.offering(NEXT, &["build"], &[]));

    for expected in ["glm", "1.0.0-1", "1.1.0-1", "ccpm update"] {
        assert!(printed.contains(expected), "{expected}: {printed}");
    }
    assert_eq!(home.lock_text(), first);

    succeeded(&home.offering(NEXT, &["update"], &[]));
    assert_eq!(home.locked(), [entry("glm", "1.1.0-1")]);
    succeeded(&home.offering(NEXT, &["build"], &[]));
}

#[test]
fn a_locked_command_changes_no_lockfile() {
    let home = Home::locking();
    for (arguments, environment) in [
        (&["build", "--locked"][..], &[][..]),
        (&["run", "--locked"][..], &[][..]),
        (&["update", "--locked"][..], &[][..]),
        (&["build"][..], &[("CCPM_LOCKED", "true")][..]),
    ] {
        let printed = failed(&home.offering(FIRST, arguments, environment));

        assert!(printed.contains("--locked"), "{arguments:?}: {printed}");
        assert!(home.lock_text().is_empty(), "{arguments:?}: {printed}");
    }
    succeeded(&home.offering(FIRST, &["build"], &[]));
    let first = home.lock_text();

    succeeded(&home.offering(FIRST, &["build", "--locked"], &[]));
    succeeded(&home.offering(FIRST, &["update", "--locked"], &[]));
    let printed = failed(&home.offering(NEXT, &["update", "--locked"], &[]));

    assert!(printed.contains("glm"), "{printed}");
    assert_eq!(home.lock_text(), first);
}

#[test]
fn the_tree_shows_the_locked_versions_or_says_why_it_cannot() {
    let home = Home::locking();
    succeeded(&home.offering(FIRST, &["build"], &[]));

    let shown = succeeded(&home.offering(FIRST, &["tree"], &[]));
    let refused = failed(&home.offering(NEXT, &["tree"], &[]));

    assert!(shown.contains("glm 1.0.0-1 (registry)"), "{shown}");
    assert!(refused.contains("ccpm update"), "{refused}");
}

/// Targets with a dependency each, `switch` being the default one.
const TWO_TARGETS: &str = "[targets.switch]\nbackends = [\"fake\"]\ndefault = true\n\n\
    [targets.switch.dependencies]\ncurl = {}\n\n\
    [targets.pc]\nbackends = [\"fake\"]\n\n\
    [targets.pc.dependencies]\nzlib = {}\n";

/// The fake plugin declaring both of them.
const BOTH: (&str, &str) = ("FAKE_PLUGIN_TARGETS", "switch,pc");

#[test]
fn an_update_resolves_every_target_and_a_build_keeps_those_it_does_not_build() {
    let home = Home::locking();
    home.application_on_glm(TWO_TARGETS);

    succeeded(&home.offering(FIRST, &["update"], &[BOTH]));

    let every = ["curl", "glm", "zlib"].map(|name| entry(name, "1.0.0-1"));
    assert_eq!(home.locked(), every);
    succeeded(&home.offering(FIRST, &["build", "--locked"], &[BOTH]));
    assert_eq!(home.locked(), every);
}

#[test]
fn an_update_keeps_the_entries_of_a_target_no_plugin_provides() {
    let home = Home::locking();
    home.application_on_glm(TWO_TARGETS);
    succeeded(&home.offering(FIRST, &["update"], &[BOTH]));

    let printed = succeeded(&home.offering(NEXT, &["update"], &[]));

    assert!(printed.contains("warning: not updated"), "{printed}");
    assert!(printed.contains("pc"), "{printed}");
    assert_eq!(
        home.locked(),
        [
            entry("curl", "1.1.0-1"),
            entry("glm", "1.1.0-1"),
            entry("zlib", "1.0.0-1"),
        ],
    );
}

#[test]
fn an_update_that_can_resolve_no_target_says_why() {
    let home = Home::locking();

    let printed = failed(&home.offering(FIRST, &["update"], &[("FAKE_PLUGIN_TARGETS", "pc")]));

    assert!(printed.contains("switch"), "{printed}");
    assert!(home.lock_text().is_empty(), "{printed}");
}
