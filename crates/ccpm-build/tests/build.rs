//! The application build pipeline, driven through `ccpm_build::build` with mock tools.

mod support;

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ccpm_build::Error;
use support::{COMPILE_ERROR, Project, SYSTEM_INCLUDE, file_name};

/// A demo project: a registry dependency and one path library in the default merge mode.
fn demo_project() -> Project {
    let project = Project::new();
    project.application(
        "switch-deko3d = { links = \"deko3d\" }\ndisplaylib = { path = \"displaylib\" }\n",
    );
    project.library("displaylib", "");
    project
}

/// A diamond: the application uses `alpha` and `beta`, which both use `gamma`.
fn diamond_project() -> Project {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\nbeta = { path = \"beta\" }\n");
    for user in ["alpha", "beta"] {
        project.library(user, "\n[dependencies]\ngamma = { path = \"../gamma\" }\n");
    }
    project.library("gamma", "");
    project
}

/// Overwrite the linked executable with a marker that only a relink removes.
fn mark_executable(project: &Project) {
    fs::write(project.output("demoapp.elf"), "not relinked").unwrap();
}

/// Date an output before every input, as an output left over by an earlier build.
fn make_outdated(path: &Path) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH)
        .unwrap();
}

#[test]
fn builds_an_application_into_an_nro() {
    let project = demo_project();

    let report = project.build().unwrap();

    assert_eq!(report.compiled, 2);
    assert!(report.artifact.is_file());
    assert!(report.elf.is_file());
    assert!(project.path("ccpm.lock").is_file());
    assert!(project.output("deps/libdisplaylib.a").is_file());
    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn a_source_merge_library_is_compiled_inline_without_an_archive() {
    let project = demo_project();
    project.library("displaylib", "merge = \"source\"\n");

    let report = project.build().unwrap();

    assert_eq!(report.compiled, 2);
    assert!(!project.output("deps/libdisplaylib.a").exists());
    assert!(project.linked_archives().is_empty());
}

#[test]
fn a_clean_rebuild_recompiles_and_relinks_nothing() {
    let project = demo_project();
    project.build().unwrap();
    mark_executable(&project);

    let rebuild = project.build().unwrap();

    assert_eq!(rebuild.compiled, 0);
    assert_eq!(rebuild.up_to_date, 2);
    assert_eq!(project.output_lines("demoapp.elf"), ["not relinked"]);
}
