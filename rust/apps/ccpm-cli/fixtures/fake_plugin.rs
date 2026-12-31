//! A plugin for the tests of `ccpm`, which makes the files of a build without any toolchain.
//!
//! `FAKE_PLUGIN_TOOLCHAIN` chooses what it says about its toolchain: `ready` builds.
//! `FAKE_PLUGIN_PROTOCOL` makes it speak another protocol version than the current one.
//! `FAKE_PLUGIN_JOURNAL` names a file it appends one line to for each file it makes or deploys.
//! A compile appends one for each feature define too.
//! `FAKE_PLUGIN_PACKAGES` lists the packages its source offers, as `name=version,name=version`.
//! `FAKE_PLUGIN_TARGETS` lists the targets it declares, separated by commas, instead of `switch`.
//! `FAKE_PLUGIN_PREFIX` names a file holding its installed packages, one `name=version` a line.
//! A source holding `#warning` compiles with a diagnostic.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ccpm_backend::{BuiltFile, Diagnostic, PackageMeta, PinnedPackage};
use ccpm_core::Target;
use ccpm_plugin_protocol::{
    Capability, Error, PROTOCOL_VERSION, Ready, RemoteError, Reply, Request, Response,
    read_message, write_message,
};
use ccpm_toolchain::ToolchainDescription;

/// What the fake plugin reads of the host's opening message.
#[derive(serde::Deserialize)]
struct Greeting {
    #[serde(default)]
    log: Option<BTreeMap<String, String>>,
}

fn main() -> Result<(), Error> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let greeting: Greeting = read_message(&mut input)?;
    match greeting.log {
        Some(log) => eprintln!("fake plugin log settings: {log:?}"),
        None => eprintln!("fake plugin log settings: none"),
    }
    write_message(
        &mut output,
        &Ready {
            protocol_version: spoken_protocol(),
            name: "fake".to_owned(),
            version: "0.0.0".to_owned(),
            targets: targets(),
            capabilities: vec![
                Capability::Package,
                Capability::Build,
                Capability::Packaging,
                Capability::Debug,
            ],
        },
    )?;
    loop {
        let request: Request = match read_message(&mut input) {
            Ok(request) => request,
            Err(Error::Disconnected) => return Ok(()),
            Err(error) => return Err(error),
        };
        let response: Response = match env::var("FAKE_PLUGIN_TOOLCHAIN").as_deref() {
            Ok("ready") => serve(request),
            Ok("missing") => Err(RemoteError::ToolchainNotInstalled),
            _ => Err(RemoteError::failed("the toolchain database is corrupt")),
        };
        write_message(&mut output, &response)?;
    }
}

/// Answer one request as a working backend would.
fn serve(request: Request) -> Response {
    let reply = match request {
        Request::ToolchainInfo { target } => Reply::Toolchain(ToolchainDescription {
            target,
            c_compiler: PathBuf::from("cc"),
            cxx_compiler: PathBuf::from("c++"),
            compile_flags: Vec::new(),
            link_flags: Vec::new(),
            target_defines: Vec::new(),
            system_include_dirs: Vec::new(),
            system_library_dirs: Vec::new(),
            default_libraries: Vec::new(),
        }),
        Request::EnsureInstalled { .. } => Reply::Done,
        Request::Installed { name } => Reply::Installed(installed(&name)),
        Request::Install { packages } => {
            install(&packages)?;
            Reply::Done
        }
        Request::ResolvedMeta { name } => Reply::ResolvedMeta(offered(&name)),
        Request::Compile { unit } => {
            let source = fs::read_to_string(&unit.source).map_err(failed)?;
            for define in unit.defines.iter().filter(|define| is_feature(define)) {
                note("define", Path::new(define))?;
            }
            let mut built = make("compile", &unit.source, &unit.object)?;
            if source.contains("#warning") {
                built.diagnostics.push(Diagnostic {
                    tool: "fake-cc".to_owned(),
                    text: format!("{}: warning: #warning", unit.source.display()),
                });
            }
            Reply::Built(built)
        }
        Request::Archive { output, .. } => Reply::Built(make("archive", &output, &output)?),
        Request::Link { spec, .. } => Reply::Built(make("link", &spec.output, &spec.output)?),
        Request::EmbedData { data_file, object } => {
            Reply::Built(make("embed", &data_file, &object)?)
        }
        Request::Package { request } => {
            let artifact = request
                .output_dir
                .join(format!("{}.nro", request.package_name));
            Reply::Built(make("package", &request.executable, &artifact)?)
        }
        Request::Deploy { artifact, .. } => {
            note("deploy", &artifact)?;
            Reply::Done
        }
        _ => return Err(RemoteError::failed("unexpected request")),
    };
    Ok(reply)
}

/// Write `output`, and note in the journal what was made from `input`.
fn make(operation: &str, input: &Path, output: &Path) -> Result<BuiltFile, RemoteError> {
    fs::write(output, operation).map_err(failed)?;
    note(operation, input)?;
    Ok(BuiltFile::silent(output))
}

/// Append to the journal, when one is named, what was done with `input`.
fn note(operation: &str, input: &Path) -> Result<(), RemoteError> {
    let Some(journal) = env::var_os("FAKE_PLUGIN_JOURNAL") else {
        return Ok(());
    };
    let mut journal = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(journal)
        .map_err(failed)?;
    writeln!(journal, "{operation} {}", input.display()).map_err(failed)
}

/// Whether a define announces a feature.
fn is_feature(define: &str) -> bool {
    define.starts_with("CCPM_FEATURE_")
}

/// A failure of the fake plugin's own work.
fn failed(error: io::Error) -> RemoteError {
    RemoteError::failed(error.to_string())
}

/// The targets the fake plugin declares.
fn targets() -> Vec<Target> {
    let named = env::var("FAKE_PLUGIN_TARGETS").unwrap_or_else(|_| "switch".to_owned());
    named
        .split(',')
        .map(|name| Target::new(name).expect("the tests name valid target identifiers"))
        .collect()
}

/// The installed packages, the version of each by name.
fn prefix() -> BTreeMap<String, String> {
    env::var_os("FAKE_PLUGIN_PREFIX")
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, version)| (name.to_owned(), version.to_owned()))
        .collect()
}

/// The installed copy of `name`, none when there is none.
fn installed(name: &str) -> Option<PinnedPackage> {
    prefix().remove(name).map(|version| PinnedPackage {
        name: name.to_owned(),
        version,
        checksum: None,
    })
}

/// Record these packages as installed, when a prefix is named.
fn install(packages: &[PinnedPackage]) -> Result<(), RemoteError> {
    let Some(path) = env::var_os("FAKE_PLUGIN_PREFIX") else {
        return Ok(());
    };
    let mut held = prefix();
    for package in packages {
        held.insert(package.name.clone(), package.version.clone());
    }
    let lines: Vec<String> = held
        .iter()
        .map(|(name, version)| format!("{name}={version}"))
        .collect();
    fs::write(path, lines.join("\n")).map_err(failed)
}

/// The package `name` as the source of the fake plugin offers it, none when it does not.
fn offered(name: &str) -> Option<PackageMeta> {
    let packages = env::var("FAKE_PLUGIN_PACKAGES").ok()?;
    let (_, version) = packages
        .split(',')
        .filter_map(|package| package.split_once('='))
        .find(|(listed, _)| *listed == name)?;
    Some(PackageMeta {
        name: name.to_owned(),
        version: version.to_owned(),
        checksum: None,
        depends: Vec::new(),
    })
}

/// The protocol version the handshake declares.
fn spoken_protocol() -> u32 {
    env::var("FAKE_PLUGIN_PROTOCOL")
        .ok()
        .and_then(|version| version.parse().ok())
        .unwrap_or(PROTOCOL_VERSION)
}
