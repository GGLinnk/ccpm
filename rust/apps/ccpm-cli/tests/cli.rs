//! The `ccpm` executable: its log stream, the way it takes a token and its builds.

use std::env;
use std::fs;
use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use ccpm_plugin_protocol::PROTOCOL_VERSION;
use tempfile::TempDir;

mod workspace_commands;

/// A token no output may carry.
const TOKEN: &str = "hunter2-token-value";

/// The manifest of a project the registry can serve.
const DEMO_MANIFEST: &str =
    "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n";

/// An empty home directory holding the only files `ccpm` may write.
struct Home(TempDir);

impl Home {
    fn new() -> Self {
        Home(TempDir::new().unwrap())
    }

    fn token_file(&self) -> PathBuf {
        self.0.path().join(".ccpm").join("ccpkg-token")
    }

    /// Run `ccpm` in this home with `input` on standard input.
    fn run(&self, arguments: &[&str], environment: &[(&str, &str)], input: &str) -> Output {
        self.run_in("", arguments, environment, input)
    }

    /// Run `ccpm` in the directory `directory` of this home with `input` on standard input.
    fn run_in(
        &self,
        directory: &str,
        arguments: &[&str],
        environment: &[(&str, &str)],
        input: &str,
    ) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ccpm"));
        for (name, _) in env::vars_os() {
            let upper = name.to_string_lossy().to_ascii_uppercase();
            if upper.starts_with("CCPM_") || upper.ends_with("_PROXY") {
                command.env_remove(name);
            }
        }
        let mut child = command
            .args(arguments)
            .current_dir(self.0.path().join(directory))
            .env("HOME", self.0.path())
            .env("USERPROFILE", self.0.path())
            .envs(environment.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A command that ends without reading its input closes the pipe first.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// Publish a small project to an HTTPS address nothing listens on, which builds a TLS client.
    fn publish(&self, arguments: &[&str], environment: &[(&str, &str)]) -> Output {
        self.publish_to("https://127.0.0.1:1", DEMO_MANIFEST, arguments, environment)
    }

    /// Publish the project `manifest` describes to `registry`, with a stored token.
    fn publish_to(
        &self,
        registry: &str,
        manifest: &str,
        arguments: &[&str],
        environment: &[(&str, &str)],
    ) -> Output {
        fs::write(self.0.path().join("ccpm.toml"), manifest).unwrap();
        fs::create_dir_all(self.token_file().parent().unwrap()).unwrap();
        fs::write(self.token_file(), TOKEN).unwrap();
        let mut all = arguments.to_vec();
        all.extend(["publish", "--registry", registry]);
        self.run(&all, environment, "")
    }
}

impl Home {
    /// Install the fake plugin in the store, under the name `fake`.
    fn install_fake_plugin(&self) {
        let directory = self.0.path().join(".ccpm").join("plugins").join("fake");
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("plugin.toml"),
            format!(
                "[plugin]\nname = \"fake\"\nversion = \"0.0.0\"\n\
                 protocol-version = {PROTOCOL_VERSION}\n"
            ),
        )
        .unwrap();
        let built = Path::new(env!("CARGO_BIN_EXE_ccpm"))
            .with_file_name("examples")
            .join(format!("fake-plugin{}", env::consts::EXE_SUFFIX));
        let installed = format!("ccpm-plugin-fake{}", env::consts::EXE_SUFFIX);
        fs::copy(built, directory.join(installed)).unwrap();
    }
}

/// Everything a run printed.
fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn logs_the_tls_provider_to_standard_error() {
    let output = Home::new().publish(&[], &[]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("TLS provider"), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
}

#[test]
fn takes_its_log_filter_from_its_option_and_variable() {
    let by_option = Home::new().publish(&["--log-level", "off"], &[]);
    let by_variable = Home::new().publish(&[], &[("CCPM_LOG", "off")]);

    for output in [by_option, by_variable] {
        let printed = printed(&output);
        assert!(!printed.contains("TLS provider"), "{printed}");
        assert!(printed.contains("publishing to the registry"), "{printed}");
    }
}

#[test]
fn never_reads_rust_log() {
    let output = Home::new().publish(&[], &[("RUST_LOG", "off")]);

    let printed = printed(&output);
    assert!(printed.contains("TLS provider"), "{printed}");
}

#[test]
fn never_prints_the_token_it_publishes_with() {
    let output = Home::new().publish(&["--log-level", "trace"], &[]);

    let printed = printed(&output);
    assert!(printed.contains("publishing to the registry"), "{printed}");
    assert!(!printed.contains(TOKEN), "{printed}");
}

#[test]
fn publish_sends_nothing_under_a_name_the_registry_cannot_serve() {
    let unserved_package = DEMO_MANIFEST.replace("\"demo\"", "\"bibliothèque\"");
    let unserved_dependency = format!("{DEMO_MANIFEST}[dependencies]\n\"my lib\" = \"1.0\"\n");
    for (manifest, refusal) in [
        (unserved_package, "the package name holds 'è'"),
        (unserved_dependency, "the dependency name holds ' '"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let registry = format!("https://{}", listener.local_addr().unwrap());
        let reached = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&reached);
        thread::spawn(move || {
            for connection in listener.incoming() {
                // Recorded before the connection closes, so before the client can end.
                seen.store(true, Ordering::SeqCst);
                drop(connection);
            }
        });

        let output = Home::new().publish_to(&registry, &manifest, &[], &[]);

        let printed = printed(&output);
        assert!(!output.status.success(), "{printed}");
        assert!(printed.contains(refusal), "{printed}");
        assert!(!reached.load(Ordering::SeqCst), "{printed}");
    }
}

#[test]
fn login_reads_the_token_from_standard_input() {
    let home = Home::new();
    let output = home.run(&["login"], &[], &format!("{TOKEN}\n"));

    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(home.token_file()).unwrap(), TOKEN);
    assert!(!printed(&output).contains(TOKEN), "{output:?}");
}

#[test]
fn login_takes_the_token_from_its_variable() {
    let home = Home::new();
    let output = home.run(&["login"], &[("CCPM_TOKEN", TOKEN)], "");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(home.token_file()).unwrap(), TOKEN);
    assert!(!printed(&output).contains(TOKEN), "{output:?}");
}

#[test]
fn login_refuses_a_token_on_the_command_line_without_repeating_it() {
    let assigned = format!("--token={TOKEN}");
    let misspelled = format!("--tokne={TOKEN}");
    for arguments in [
        vec!["login", TOKEN],
        vec!["login", "--token", TOKEN],
        vec!["login", &assigned],
        vec!["login", &misspelled],
        vec!["login", "first", TOKEN],
        vec!["login", "--", TOKEN],
    ] {
        let home = Home::new();
        let output = home.run(&arguments, &[], "");

        let printed = printed(&output);
        assert!(!output.status.success(), "{arguments:?}: {printed}");
        assert!(!printed.contains(TOKEN), "{arguments:?}: {printed}");
        assert!(
            printed.contains("standard input"),
            "{arguments:?}: {printed}"
        );
        assert!(!home.token_file().exists(), "{arguments:?}");
    }
}

#[test]
fn login_refuses_what_cannot_be_a_token() {
    let overlong = "t".repeat(5000);
    for input in ["", "\n", "two words\n", &overlong] {
        let home = Home::new();
        let output = home.run(&["login"], &[], input);

        assert!(!output.status.success(), "{input:?}: {output:?}");
        assert!(!home.token_file().exists(), "{input:?}");
    }
}

#[test]
fn a_build_prints_what_the_compiler_reports_with_the_log_off() {
    let home = Home::new();
    home.install_fake_plugin();
    fs::write(
        home.0.path().join("ccpm.toml"),
        format!(
            "{DEMO_MANIFEST}[package.build]\nsources = [\"source\"]\n\
                 [targets]\nswitch = [\"fake\"]\n"
        ),
    )
    .unwrap();
    fs::create_dir(home.0.path().join("source")).unwrap();
    fs::write(home.0.path().join("source").join("main.c"), "#warning\n").unwrap();

    let output = home.run(
        &["--log-level", "off", "build"],
        &[("FAKE_PLUGIN_TOOLCHAIN", "ready")],
        "",
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{}", printed(&output));
    assert!(stderr.contains("fake-cc reported:"), "{stderr}");
    assert!(stderr.contains("main.c: warning: #warning"), "{stderr}");
}

#[test]
fn toolchain_status_reports_why_a_plugin_could_not_describe_its_toolchain() {
    let home = Home::new();
    home.install_fake_plugin();

    let output = home.run(&["toolchain", "--backend", "fake", "status"], &[], "");

    let printed = printed(&output);
    assert!(!output.status.success(), "{printed}");
    assert!(
        printed.contains("the toolchain database is corrupt"),
        "{printed}"
    );
}

#[test]
fn toolchain_status_reports_a_plugin_without_a_toolchain() {
    let home = Home::new();
    home.install_fake_plugin();

    let output = home.run(
        &["toolchain", "--backend", "fake", "status"],
        &[("FAKE_PLUGIN_TOOLCHAIN", "missing")],
        "",
    );

    let printed = printed(&output);
    assert!(output.status.success(), "{printed}");
    assert!(printed.contains("toolchain is not installed"), "{printed}");
}

#[test]
fn an_installed_plugin_of_the_previous_protocol_is_refused_with_what_to_do() {
    let home = Home::new();
    home.install_fake_plugin();
    let previous = PROTOCOL_VERSION - 1;

    let output = home.run(
        &["toolchain", "--backend", "fake", "status"],
        &[("FAKE_PLUGIN_PROTOCOL", &previous.to_string())],
        "",
    );

    let printed = printed(&output);
    assert!(!output.status.success(), "{printed}");
    let versions = format!("plugin speaks protocol v{previous}, host speaks v{PROTOCOL_VERSION}");
    assert!(printed.contains(&versions), "{printed}");
    assert!(
        printed.contains("install ccpm and the plugin from the same release"),
        "{printed}"
    );
}

#[test]
fn tree_reports_why_a_plugin_could_not_describe_its_toolchain() {
    let home = Home::new();
    home.install_fake_plugin();
    fs::write(
        home.0.path().join("ccpm.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n\
         [targets]\nswitch = [\"fake\"]\n",
    )
    .unwrap();

    // The connection logs the same cause, so the log is silenced to read the error alone.
    let output = home.run(&["--log-level", "off", "tree"], &[], "");

    let printed = printed(&output);
    assert!(!output.status.success(), "{printed}");
    assert!(
        printed.contains("the toolchain database is corrupt"),
        "{printed}"
    );
    assert!(!printed.contains("is not installed"), "{printed}");
}

#[test]
fn building_a_target_the_plugin_does_not_provide_fails_with_its_own_error() {
    let home = Home::new();
    home.install_fake_plugin();
    fs::write(
        home.0.path().join("ccpm.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n\
         [targets]\nswitch = { backends = [\"fake\"], default = true }\n3ds = [\"fake\"]\n",
    )
    .unwrap();

    let output = home.run(
        &["build", "--target", "3ds"],
        &[("FAKE_PLUGIN_TOOLCHAIN", "missing")],
        "",
    );

    let printed = printed(&output);
    assert!(!output.status.success(), "{printed}");
    assert!(
        printed.contains("the fake backend does not provide the 3ds target; it provides switch"),
        "{printed}"
    );
}

#[test]
fn the_log_settings_of_ccpm_reach_the_plugin() {
    let home = Home::new();
    home.install_fake_plugin();
    let missing = [("FAKE_PLUGIN_TOOLCHAIN", "missing")];
    let arguments = [
        "--log-level",
        "ccpm_build=debug",
        "--log-format",
        "json",
        "toolchain",
        "--backend",
        "fake",
        "status",
    ];

    let output = home.run(&arguments, &missing, "");

    let printed = printed(&output);
    assert!(
        printed.contains(
            "fake plugin log settings: {\"filter\": \"ccpm_build=debug\", \"format\": \"json\"}"
        ),
        "{printed}"
    );
}

#[cfg(unix)]
#[test]
fn login_stores_a_token_only_its_owner_reads() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    fs::create_dir_all(home.token_file().parent().unwrap()).unwrap();
    fs::write(home.token_file(), "older-token").unwrap();
    fs::set_permissions(home.token_file(), fs::Permissions::from_mode(0o644)).unwrap();

    let output = home.run(&["login"], &[], TOKEN);

    assert!(output.status.success(), "{output:?}");
    let mode = fs::metadata(home.token_file())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}
