//! The commands of `ccpm` run in a workspace.

use std::fs;
use std::process::Output;

use crate::{Home, printed};

impl Home {
    /// Write a file below this home, creating its directories.
    fn write(&self, relative: &str, text: &str) {
        let path = self.0.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A home holding the virtual workspace the fake plugin builds.
    ///
    /// Its applications `one` and `two` use the library `shared`.
    fn workspace() -> Self {
        let home = Home::new();
        home.install_fake_plugin();
        home.write(
            "ccpm.toml",
            "[workspace]\nmembers = [\"apps/*\", \"shared\"]\n\n\
             [workspace.package]\nversion = \"2.1.0\"\n\n\
             [workspace.dependencies]\nshared = { path = \"shared\" }\n\n\
             [workspace.targets]\nswitch = [\"fake\"]\n",
        );
        for name in ["one", "two"] {
            home.write(
                &format!("apps/{name}/ccpm.toml"),
                &format!(
                    "[package]\nname = \"{name}\"\nversion.workspace = true\nlanguage = \"c\"\n\
                     kind = \"app\"\n\n[package.build]\nsources = [\"source\"]\n\n\
                     [dependencies]\nshared.workspace = true\n"
                ),
            );
            home.write(&format!("apps/{name}/source/{name}.c"), "");
        }
        home.write(
            "shared/ccpm.toml",
            "[package]\nname = \"shared\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
             kind = \"lib\"\n\n[lib]\nsources = [\"source\"]\n",
        );
        home.write("shared/source/shared.c", "");
        home
    }

    /// Run a command of the workspace in `directory`, with a working fake plugin.
    fn command(&self, directory: &str, arguments: &[&str]) -> Output {
        let journal = self.0.path().join("journal");
        self.run_in(
            &self.0.path().join(directory),
            arguments,
            &[
                ("FAKE_PLUGIN_TOOLCHAIN", "ready"),
                ("FAKE_PLUGIN_JOURNAL", journal.to_str().unwrap()),
            ],
            "",
        )
    }

    /// The file names of what the plugin was asked for, for one operation, in order of name.
    fn asked(&self, operation: &str) -> Vec<String> {
        let journal = fs::read_to_string(self.0.path().join("journal")).unwrap_or_default();
        let mut names: Vec<String> = journal
            .lines()
            .filter_map(|line| line.strip_prefix(operation)?.strip_prefix(' '))
            .map(|path| path.rsplit(['/', '\\']).next().unwrap().to_owned())
            .collect();
        names.sort();
        names
    }

    /// Whether a file or directory is below this home.
    fn holds(&self, relative: &str) -> bool {
        self.0.path().join(relative).exists()
    }
}

/// The standard output of a command that succeeded.
fn succeeded(output: &Output) -> String {
    assert!(output.status.success(), "{}", printed(output));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// What a command that failed printed.
fn failed(output: &Output) -> String {
    let printed = printed(output);
    assert!(!output.status.success(), "{printed}");
    printed
}

#[test]
fn a_build_at_the_root_compiles_the_shared_library_once() {
    let home = Home::workspace();

    let stdout = succeeded(&home.command("", &["build"]));

    assert_eq!(home.asked("compile"), ["one.c", "shared.c", "two.c"]);
    for artifact in ["one.nro", "two.nro", "libshared.a"] {
        assert!(stdout.contains(artifact), "{stdout}");
    }
    assert!(home.holds("target/switch/dev/one.nro"));
    assert!(home.holds("ccpm.lock"));
    for member in ["apps/one", "apps/two", "shared"] {
        assert!(!home.holds(&format!("{member}/target")), "{member}");
        assert!(!home.holds(&format!("{member}/ccpm.lock")), "{member}");
    }
}

#[test]
fn a_build_in_a_member_builds_it_alone_into_the_root() {
    let home = Home::workspace();

    let stdout = succeeded(&home.command("apps/two", &["build"]));

    assert!(stdout.contains("two.nro"), "{stdout}");
    assert!(!stdout.contains("one.nro"), "{stdout}");
    assert_eq!(home.asked("compile"), ["shared.c", "two.c"]);
    assert!(home.holds("target/switch/dev/two.nro"));
    assert!(!home.holds("apps/two/target"));
    let lock = fs::read_to_string(home.0.path().join("ccpm.lock")).unwrap();
    for name in ["one", "two", "shared"] {
        assert!(lock.contains(&format!("name = \"{name}\"")), "{lock}");
    }
}

#[test]
fn members_are_built_by_name_and_left_out_by_name() {
    let by_name = Home::workspace();
    succeeded(&by_name.command("", &["build", "-p", "one"]));
    let left_out = Home::workspace();
    succeeded(&left_out.command("apps/one", &["build", "--workspace", "--exclude", "one"]));

    assert_eq!(by_name.asked("package"), ["one.elf"]);
    assert_eq!(left_out.asked("package"), ["two.elf"]);
}

#[test]
fn an_unknown_package_is_refused_with_those_there_are() {
    let home = Home::workspace();

    let printed = failed(&home.command("", &["build", "--package", "absent"]));

    assert!(printed.contains("\"absent\""), "{printed}");
    for member in ["one", "two", "shared"] {
        assert!(printed.contains(member), "{member}: {printed}");
    }
}

#[test]
fn run_takes_the_one_application_selected() {
    let home = Home::workspace();

    let printed = failed(&home.command("", &["run"]));

    assert!(printed.contains("one, two"), "{printed}");
    assert!(printed.contains("--package"), "{printed}");
    assert!(home.asked("compile").is_empty(), "{printed}");

    succeeded(&home.command("", &["run", "--package", "two"]));
    assert_eq!(home.asked("deploy"), ["two.nro"]);
}

#[test]
fn the_tree_of_a_workspace_shows_each_member_with_what_it_depends_on() {
    let home = Home::workspace();

    let stdout = succeeded(&home.command("", &["tree"]));

    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines,
        [
            "one",
            "└── shared 0.1.0 (path)",
            "two",
            "└── shared 0.1.0 (path)",
            "shared",
        ],
    );
}

#[test]
fn update_writes_the_lock_of_the_root_from_a_member() {
    let home = Home::workspace();

    let stdout = succeeded(&home.command("apps/one", &["update"]));

    assert!(stdout.contains("3 package(s)"), "{stdout}");
    assert!(home.holds("ccpm.lock"));
    assert!(!home.holds("apps/one/ccpm.lock"));
}

#[test]
fn clean_in_a_member_removes_the_target_directory_of_the_root() {
    let home = Home::workspace();
    succeeded(&home.command("", &["build"]));

    succeeded(&home.command("apps/one", &["clean"]));

    assert!(!home.holds("target"));
}

#[test]
fn the_toolchain_of_a_virtual_workspace_is_that_of_its_members() {
    let home = Home::workspace();

    let stdout = succeeded(&home.command("", &["toolchain", "status"]));

    assert!(
        stdout.contains("the fake toolchain is installed"),
        "{stdout}"
    );
}

#[test]
fn a_manifest_that_does_not_load_is_not_reported_as_a_missing_project() {
    let home = Home::workspace();
    home.write("apps/two/ccpm.toml", "[package]\n");

    let printed = failed(&home.command("", &["build"]));

    assert!(printed.contains("loading the ccpm project"), "{printed}");
    assert!(!printed.contains("no ccpm"), "{printed}");
}

#[test]
fn an_inherited_field_the_root_lacks_is_reported_naming_both() {
    let home = Home::workspace();
    home.write(
        "ccpm.toml",
        "[workspace]\nmembers = [\"apps/*\", \"shared\"]\n\n\
         [workspace.dependencies]\nshared = { path = \"shared\" }\n\n\
         [workspace.targets]\nswitch = [\"fake\"]\n",
    );

    let printed = failed(&home.command("", &["build"]));

    assert!(printed.contains("`package.version`"), "{printed}");
    assert!(printed.contains("workspace.package.version"), "{printed}");
    let member = ["apps", "one", "ccpm.toml"].join(std::path::MAIN_SEPARATOR_STR);
    assert!(printed.contains(&member), "{printed}");
}
