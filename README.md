# ccpm

A cargo-style package and project manager for C and C++, written in Rust.

![status](https://img.shields.io/badge/status-work%20in%20progress-orange)
[![CI](https://github.com/GGLinnk/ccpm/actions/workflows/ci.yml/badge.svg)](https://github.com/GGLinnk/ccpm/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-edition%202024-orange?logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

ccpm brings the cargo workflow to C and C++.  
You describe a project in one manifest, lock its dependencies, and build it with a single command.  
devkitPro and the Nintendo Switch are the first supported target.

> [!WARNING]
> ccpm is a work in progress.  
> It is under active development and not yet stable, so expect rough edges and breaking changes.

## Features

- One `ccpm.toml` manifest per project, with a generated `ccpm.lock` lockfile.
- `dev` and `release` build profiles.
- Workspaces: members built together or by name, with one lockfile and one `target` directory,
  and the profiles, targets and `{ workspace = true }` values of their root.
- Libraries from a local path, built as static archives or compiled into the application.
- Build features and optional dependencies, in the model of cargo.
- devkitPro portlibs as versioned dependencies, installed when a build needs them.
- A subprocess plugin system that adds toolchains and targets without rebuilding ccpm.
- devkitPro support: install the toolchain, build, and package a Switch `.nro`.
- The ccpkg registry: a sparse HTTP index, a publish API, and a devkitPro mirror.
- Runs on Linux, macOS, and Windows.
- No C or C++ code is compiled to build ccpm itself.

Not there yet:

- A Git dependency is recorded in the lockfile, but it is not fetched or built.
- A build takes no dependency from a ccpkg registry.

## Install

ccpm builds from source with a recent stable Rust toolchain:

```sh
git clone https://github.com/GGLinnk/ccpm.git
cd ccpm
cargo install --locked --path rust/apps/ccpm-cli
cargo install --locked --path rust/plugins/dkpm/dkpm-plugin
```

This installs the `ccpm` binary and its devkitPro plugin onto your `PATH`.  
ccpm looks for the plugin beside its own binary first.

## Quickstart

Create a project, install the toolchain, and build it:

```sh
ccpm new hello-switch
cd hello-switch
ccpm toolchain install --target switch
ccpm build
```

Build in release mode and deploy to a Switch on your network:

```sh
ccpm run --release --host 192.168.1.42
```

## Commands

| Command | What it does |
| --- | --- |
| `ccpm new <name>` | Create a new project in a new directory. |
| `ccpm init [path]` | Add a manifest to an existing directory. |
| `ccpm build` | Build the current project, or the members of a workspace. |
| `ccpm run` | Build and deploy to a Switch. |
| `ccpm add <pkg>[@<version>]` | Add a dependency to the manifest. |
| `ccpm remove <pkg>` | Remove a dependency. |
| `ccpm search <query>` | Search the packages of the plugin's repositories. |
| `ccpm update` | Move the locked versions to what their sources offer. |
| `ccpm publish` | Publish the current package to a ccpkg registry. |
| `ccpm login` | Store the API token of one registry, typed at a prompt. |
| `ccpm clean` | Remove the build output. |
| `ccpm tree` | Print the resolved dependency tree. |
| `ccpm toolchain` | Install or check a devkitPro toolchain. |
| `ccpm plugin` | List, add, link, or remove plugins. |

## Lockfile

A build keeps the versions `ccpm.lock` records, and only `ccpm update` moves them.
devkitPro keeps one version of each package: once it moves one, a build still uses the installed copy.
A build stops when a locked version is neither installed nor published, and names what it found.
Installing a package names the installed version it replaces.

`--locked`, or `CCPM_LOCKED=true`, makes `build`, `run` and `update` fail rather than change the file.
A CI uses it to hold a project to the lockfile it committed.

## Features of a package

A package declares features and optional dependencies in `ccpm.toml`, as a cargo package does:

```toml
[dependencies]
switch-curl = { optional = true, links = "curl" }
netlib = { path = "netlib", default-features = false, features = ["tls"] }

[features]
default = ["logging"]
logging = []
online = ["dep:switch-curl", "netlib/http2"]
```

An optional dependency nothing names with `dep:` is a feature of the same name.

Each active feature is a define, under two names:

| Define | Who sees it |
| --- | --- |
| `CCPM_FEATURE_<FEATURE>` | The sources of the package alone. |
| `CCPM_PACKAGE_<PACKAGE>_FEATURE_<FEATURE>` | The package and every source that can include its headers. |

Names read there in capitals, with `_` for every other character than an ASCII letter or digit.
Two features that would give one define are refused, of one package or of two.

**In a header, test the long name.**
A header is compiled again in each source that includes it, and only the long name reads the same in all of them.
With the short one, a library and its user would declare two different things, without any message.

```c
typedef struct {
    int socket;
#ifdef CCPM_PACKAGE_NETLIB_FEATURE_TLS
    void *session;
#endif
} netlib_connection;
```

A header tests the features of its own package and of the packages it depends on.
A `merge = "source"` library reads the headers of the application, but not those of its other libraries:
a header of the application that such a library includes tests the application's features alone.

`build`, `run` and `tree` take the features of the packages they operate on:

| Option | Variable | Effect |
| --- | --- | --- |
| `-F`, `--features` | `CCPM_FEATURES` | Activate these features; `package/feature` names another package. |
| `--all-features` | `CCPM_ALL_FEATURES` | Activate every feature. |
| `--no-default-features` | `CCPM_NO_DEFAULT_FEATURES` | Leave `default` off. |

`ccpm.lock` records what every feature needs, so choosing features never changes it.
An optional dependency is installed and built only when an active feature asks for it.
A feature may not include itself, even through others.
Registry packages declare no features, and the features asked of a Git dependency have no effect yet.

## Downloads

ccpm downloads over HTTPS only, redirects included.  
On x86_64 and aarch64 processors with the needed instructions, [graviola](https://github.com/ctz/graviola)
provides the cryptography.  
Other machines use [rustls-rustcrypto](https://github.com/RustCrypto/rustls-rustcrypto), whose authors do not
recommend it for production yet.

The devkitPro plugin refuses a package that decompresses to more than 2 GiB.  
The `CCPM_PLUGIN_DKPM_MAX_DECOMPRESSED_BYTES` environment variable changes that limit.

## Logs

`ccpm`, its devkitPro plugin and the registry server write their logs to standard error, at the `info` level.  
Each takes a level such as `warn`, or a filter such as `ccpm_build=debug`, and a `human` or `json` format:

| Program | Level | Format |
| --- | --- | --- |
| `ccpm` | `--log-level`, `CCPM_LOG` | `--log-format`, `CCPM_LOG_FORMAT` |
| The devkitPro plugin | `CCPM_PLUGIN_DKPM_LOG` | `CCPM_PLUGIN_DKPM_LOG_FORMAT` |
| `ccpkg` | `--log-level`, `CCPKG_LOG` | `--log-format`, `CCPKG_LOG_FORMAT` |

`ccpm` gives the plugin its level and format, and the variables of the plugin come first.  
`RUST_LOG` is not read.

## The ccpkg registry

ccpkg is the package registry of ccpm.  
It serves a sparse HTTP index of every published package and version, with a publish API.  
No public instance is online yet.

Run your own registry and web frontend with Docker:

```sh
docker compose up -d
```

The server exposes the index on port 8080, and the web frontend serves on port 3000.

The server speaks plain HTTP, while ccpm only accepts an HTTPS registry.  
Put it behind a reverse proxy that terminates TLS, then publish to that address:

```sh
ccpm login --registry https://ccpkg.example.org
ccpm publish --registry https://ccpkg.example.org
```

`ccpm login` asks for the token without showing it, and records it for one registry.
`ccpm publish` sends a token to the registry it was given for, and to no other.
Without `--registry` or `CCPM_REGISTRY`, `publish` takes the registry of the project's `.ccpm/config.toml`,
then the one of the file in the home directory; `login` never takes the one of a project.
A script pipes the token on standard input, or sets `CCPM_TOKEN`.
A token written on the command line is refused, since the shell history would keep it.
Tokens are stored in `~/.ccpm/credentials.toml`; `~/.ccpm/ccpkg-token` is not read and may be deleted.
A publish gives up after 30 seconds without a connection, or 60 seconds of silence.
`--connect-timeout` and `--idle-timeout`, in seconds, change these limits, and 0 lifts one.

The accepted tokens are the lines of the `tokens` file in the server's data directory.

### devkitPro mirror

ccpkg mirrors devkitPro's `dkp-libs` repository and keeps each version it has mirrored, even after upstream prunes it.

- The mirror refreshes automatically once a week.
- An optional mode allows a manual refresh at most once an hour.

Enable the manual refresh endpoint when starting the server:

```sh
ccpkg serve --allow-manual-refresh
```

Every server option also reads from an environment variable, so the same settings work in a shell or in a container.

A publish takes a semantic version, and a package name of ASCII letters, digits and `@ . _ + -`.  
A package keeps the letter case it was first published with, and names each dependency once.  
Such a name starts with neither `.` nor `-`, ends with no `.`, and names no Windows device such as `nul`.  
A publish request of more than 128 MiB is refused.  
`--max-publish-bytes` or `CCPKG_MAX_PUBLISH_BYTES` changes that limit.  
Decoding a publish takes about twice its size in memory: 256 MiB at the default limit.  
Two are decoded at once at most, so 512 MiB, which `--max-concurrent-publishes` or `CCPKG_MAX_CONCURRENT_PUBLISHES` changes.  
The mirror refuses a devkitPro database that decompresses to more than 2 GiB.  
`--max-decompressed-bytes` or `CCPKG_MAX_DECOMPRESSED_BYTES` changes that limit.

### Connections

A slow or silent client holds up no other one.  
A refused request is answered at once, and what is left of its body is read away within these bounds.

| Option of `ccpkg serve` | Default | What it bounds |
| --- | --- | --- |
| `--max-connections` | 256 | Connections served at once, further clients waiting |
| `--header-timeout` | 75 s | Wait for the headers of a request, an idle connection included |
| `--max-header-bytes` | 64 KiB | Size of the headers of a request |
| `--max-headers` | 100 | Header fields of a request |
| `--body-timeout` | 30 s | Silence of a client sending a body |
| `--min-body-rate` | 4096 bytes/s | Slowest publish body, judged after twice the silence limit |
| `--write-timeout` | 60 s | Wait for a client to take part of an answer |
| `--drain-timeout` | 60 s | Time spent reading away the body of an answered request |
| `--max-drained-bytes` | publish limit + 1 MiB | Bytes read away from such a body |
| `--linger-timeout` | 5 s | Time a closing connection is still read, so its last answer arrives |
| `--stop-timeout` | 2 s | Wait for the requests under way once the server is asked to stop |

Each option has its variable, `CCPKG_MAX_CONNECTIONS` for `--max-connections`.  
0 lifts a limit; for `--max-header-bytes` and `--max-headers` it leaves the bound of the HTTP library, and `--stop-timeout 0` stops at once.  
The requests of the mirror take `--mirror-connect-timeout`, 30 s, and `--mirror-idle-timeout`, 60 s.  
A container host must give the server longer than `--stop-timeout` before it kills it.

## Targets and plugins

ccpm keeps the package manager generic and moves toolchain knowledge into plugins.  
A plugin is a small executable that ccpm drives over a protocol, so a new target ships without changing the core.  
devkitPro and the Nintendo Switch are the first target, with 3DS, Wii, and GBA on the roadmap.

Manage plugins from the CLI:

```sh
ccpm plugin list
ccpm plugin add ./path/to/plugin
```

## License

ccpm is released under the [MIT License](LICENSE).

---

> [!NOTE]
> Large language models were involved in building this project.
