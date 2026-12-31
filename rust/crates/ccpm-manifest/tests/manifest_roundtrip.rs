//! End-to-end parse, validate, and round-trip checks against manifests that
//! mirror the reference Switch homebrew projects.

use ccpm_core::{BackendKind, Language, LanguageStandard, Target};
use ccpm_manifest::{Dependency, LockedPackage, LockedSource, Lockfile, Manifest, PackageKind};

const NXDIAG_APP_MANIFEST: &str = r#"
[package]
name = "nxdiag"
version = "1.0.0"
authors = ["GGLinnk"]
language = "cpp"
kind = "app"
description = "Nintendo Switch diagnostics homebrew"

[targets]
switch = ["dkpm"]

[package.nacp]
title = "NX Diag"
author = "GGLinnk"
version = "1.0.0"

[package.assets]
icon = "icon.jpg"
romfs = "romfs"

[package.build]
sources = ["source"]
includes = ["source"]
data = ["data"]
cxx-std = "gnu++17"
defines = ["__SWITCH__"]
cxxflags = ["-fno-rtti", "-fno-exceptions"]

[dependencies]
switch-deko3d = { links = "deko3d" }
switch-libjson-c = { links = "json-c" }
switch-glm = ">=0.9"
nxdisplaylib = { git = "https://github.com/GGLinnk/nxdisplaylib.git", rev = "main" }

[features]
default = []

[profile.dev]
opt-level = 0
debug = true

[profile.release]
opt-level = 2
debug = false
strip = true
"#;

const NXDISPLAYLIB_LIB_MANIFEST: &str = r#"
[package]
name = "nxdisplaylib"
version = "0.3.0"
language = "cpp"
kind = "lib"

[lib]
sources = ["source"]
includes = ["include"]
merge = "source"
"#;

#[test]
fn parses_the_app_manifest_fields() {
    let manifest = Manifest::from_toml_str(NXDIAG_APP_MANIFEST).expect("app manifest parses");

    let package = manifest.package.as_ref().expect("has [package]");
    assert_eq!(package.name, "nxdiag");
    assert_eq!(package.version.to_string(), "1.0.0");
    assert_eq!(package.language, Language::Cpp);
    assert_eq!(package.kind, PackageKind::App);
    assert_eq!(
        manifest.targets.default_target(),
        Some(&Target::new("switch").unwrap()),
    );
    assert_eq!(package.build.cxx_std, Some(LanguageStandard::GnuCpp17));

    let json_c = manifest
        .dependencies
        .get("switch-libjson-c")
        .expect("switch-libjson-c dep");
    assert_eq!(json_c.links(), Some("json-c"));
    assert_eq!(
        manifest.dependencies.get("switch-glm"),
        Some(&Dependency::Version(">=0.9".to_owned())),
    );
    assert!(matches!(
        manifest.dependencies.get("nxdisplaylib"),
        Some(Dependency::Git(_)),
    ));

    let switch = Target::new("switch").unwrap();
    let switch_spec = manifest
        .targets
        .get(&switch)
        .expect("switch target declared");
    assert_eq!(
        switch_spec.select_backend(None),
        Some(&BackendKind::new("dkpm").unwrap()),
    );
}

#[test]
fn app_manifest_passes_validation() {
    let manifest = Manifest::from_toml_str(NXDIAG_APP_MANIFEST).unwrap();
    manifest.validate().expect("app manifest is valid");
}

#[test]
fn app_manifest_survives_a_serialize_round_trip() {
    let manifest = Manifest::from_toml_str(NXDIAG_APP_MANIFEST).unwrap();
    let serialized = manifest.to_toml_string().expect("serializes");
    let reparsed = Manifest::from_toml_str(&serialized).expect("reparses");
    assert_eq!(manifest, reparsed);
}

#[test]
fn parses_and_validates_the_library_manifest() {
    let manifest =
        Manifest::from_toml_str(NXDISPLAYLIB_LIB_MANIFEST).expect("library manifest parses");

    let package = manifest.package.as_ref().expect("has [package]");
    assert_eq!(package.kind, PackageKind::Lib);
    let library = manifest.lib.as_ref().expect("has [lib]");
    assert_eq!(library.includes, [std::path::PathBuf::from("include")]);

    manifest.validate().expect("library manifest is valid");
}

#[test]
fn rejects_unknown_manifest_keys() {
    let text = "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\nbogus = true\n";
    assert!(Manifest::from_toml_str(text).is_err());
}

#[test]
fn lockfile_survives_a_serialize_round_trip() {
    let lockfile = Lockfile {
        version: ccpm_manifest::LOCKFILE_VERSION,
        packages: vec![
            LockedPackage {
                name: "switch-deko3d".to_owned(),
                version: "0.5.0-1".to_owned(),
                checksum: Some("0".repeat(64)),
                dependencies: Vec::new(),
                source: LockedSource::Registry {
                    registry: "switch-deko3d".to_owned(),
                },
            },
            LockedPackage {
                name: "nxdisplaylib".to_owned(),
                version: "0.3.0".to_owned(),
                checksum: None,
                dependencies: vec!["switch-deko3d".to_owned()],
                source: LockedSource::Git {
                    git: "https://github.com/GGLinnk/nxdisplaylib.git".to_owned(),
                    rev: "main".to_owned(),
                    commit: None,
                },
            },
        ],
    };

    let serialized = lockfile.to_toml_string().expect("serializes");
    let reparsed = Lockfile::from_toml_str(&serialized).expect("reparses");
    assert_eq!(lockfile, reparsed);
}
