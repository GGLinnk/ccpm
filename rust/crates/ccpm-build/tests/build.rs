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

#[test]
fn a_shared_dependency_is_linked_after_every_library_that_uses_it() {
    let project = diamond_project();

    project.build().unwrap();

    let archives = project.linked_archives();
    let position = |name: &str| {
        archives
            .iter()
            .position(|archive| archive == name)
            .unwrap_or_else(|| panic!("{name} is not linked: {archives:?}"))
    };
    assert_eq!(archives.len(), 3);
    assert!(position("libalpha.a") < position("libgamma.a"));
    assert!(position("libbeta.a") < position("libgamma.a"));
}

#[test]
fn a_dependency_cycle_is_reported() {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\n");
    project.library("alpha", "\n[dependencies]\nbeta = { path = \"../beta\" }\n");
    project.library(
        "beta",
        "\n[dependencies]\nalpha = { path = \"../alpha\" }\n",
    );

    assert!(matches!(project.build(), Err(Error::Resolve(_))));
}

#[test]
fn a_library_searches_its_own_headers_then_other_libraries_then_the_system() {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\nbeta = { path = \"beta\" }\n");
    project.library("alpha", "");
    project.library("beta", "");

    project.build().unwrap();

    let members = project.output_lines("deps/libbeta.a");
    let includes: Vec<String> = fs::read_to_string(&members[0])
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("include:"))
        .map(str::to_owned)
        .collect();
    assert_eq!(includes.len(), 3, "{includes:?}");
    assert!(Path::new(&includes[0]).ends_with("beta/include"));
    assert!(Path::new(&includes[1]).ends_with("alpha/include"));
    assert_eq!(includes[2], SYSTEM_INCLUDE);
}

#[test]
fn removing_a_library_source_drops_it_from_the_archive_and_relinks() {
    let project = demo_project();
    project.write("displaylib/source/extra.c", "");
    project.build().unwrap();
    assert_eq!(project.output_lines("deps/libdisplaylib.a").len(), 2);
    mark_executable(&project);

    fs::remove_file(project.path("displaylib/source/extra.c")).unwrap();
    project.build().unwrap();

    let members = project.output_lines("deps/libdisplaylib.a");
    assert_eq!(members.len(), 1, "{members:?}");
    assert!(file_name(Path::new(&members[0])).contains("displaylib.c"));
    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn removing_an_application_source_relinks_without_its_object() {
    let project = demo_project();
    project.write("source/extra.cpp", "");
    project.build().unwrap();

    fs::remove_file(project.path("source/extra.cpp")).unwrap();
    project.build().unwrap();

    let linked = project.output_lines("demoapp.elf");
    assert!(!linked.iter().any(|line| line.contains("extra.cpp")));
}

#[test]
fn a_changed_link_setting_relinks() {
    let project = demo_project();
    project.build().unwrap();
    mark_executable(&project);

    let manifest = fs::read_to_string(project.path("ccpm.toml")).unwrap();
    project.write(
        "ccpm.toml",
        &format!("{manifest}\n[profile.dev]\nstrip = true\n"),
    );
    let rebuild = project.build().unwrap();

    assert_eq!(rebuild.compiled, 0);
    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn a_changed_library_define_recompiles_that_library() {
    let project = demo_project();
    project.build().unwrap();

    let manifest = fs::read_to_string(project.path("displaylib/ccpm.toml")).unwrap();
    project.write(
        "displaylib/ccpm.toml",
        &manifest.replace("[lib]", "[package.build]\ndefines = [\"FAST\"]\n\n[lib]"),
    );
    let rebuild = project.build().unwrap();

    assert_eq!(rebuild.compiled, 1);
    let members = project.output_lines("deps/libdisplaylib.a");
    let object = fs::read_to_string(&members[0]).unwrap();
    assert!(object.lines().any(|line| line == "define:FAST"));
}

#[test]
fn switching_a_library_to_source_merge_recompiles_it_for_the_application() {
    let project = demo_project();
    let manifest = fs::read_to_string(project.path("ccpm.toml")).unwrap();
    project.write(
        "ccpm.toml",
        &manifest.replace(
            "sources = [\"source\"]",
            "sources = [\"source\"]\ndefines = [\"APP_ONLY\"]",
        ),
    );
    project.build().unwrap();

    project.library("displaylib", "merge = \"source\"\n");
    let rebuild = project.build().unwrap();

    assert_eq!(rebuild.compiled, 1);
    assert!(project.linked_archives().is_empty());
    let linked = project.output_lines("demoapp.elf");
    let merged_object = linked
        .iter()
        .filter_map(|line| line.strip_prefix("object:"))
        .find(|object| object.contains("displaylib.c"))
        .unwrap();
    let inputs = fs::read_to_string(merged_object).unwrap();
    assert!(inputs.lines().any(|line| line == "define:APP_ONLY"));
}

#[test]
fn packages_compiling_the_same_source_keep_their_own_objects() {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\nbeta = { path = \"beta\" }\n");
    project.write("common/shared.c", "");
    let common = project.path("common");
    for name in ["alpha", "beta"] {
        project.write(
            &format!("{name}/ccpm.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"lib\"\n\n[package.build]\ndefines = [\"OWNER_{name}\"]\n\n\
                 [lib]\nsources = ['{}']\n",
                common.display()
            ),
        );
    }

    project.build().unwrap();

    for name in ["alpha", "beta"] {
        let members = project.output_lines(&format!("deps/lib{name}.a"));
        let object = fs::read_to_string(&members[0]).unwrap();
        let owner = format!("define:OWNER_{name}");
        assert!(object.lines().any(|line| line == owner), "{object}");
    }
    assert_eq!(project.build().unwrap().compiled, 0);
}

#[test]
fn a_link_that_failed_is_retried_by_the_next_build() {
    let project = demo_project();
    project.build().unwrap();
    project.write("displaylib/source/extra.c", "");
    project.set_link_fails(true);
    assert!(project.build().is_err());
    mark_executable(&project);
    make_outdated(&project.output("demoapp.elf"));

    project.set_link_fails(false);
    let retry = project.build().unwrap();

    assert_eq!(retry.compiled, 0);
    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn a_failed_unit_does_not_discard_the_other_units() {
    let project = demo_project();
    project.write("source/broken.cpp", COMPILE_ERROR);
    let good_units = ["first.cpp", "second.cpp", "third.cpp"];
    for name in good_units {
        project.write(&format!("source/{name}"), "");
    }

    assert!(project.build().is_err());
    project.write("source/broken.cpp", "");
    let rebuild = project.build().unwrap();

    assert_eq!(rebuild.compiled, 1);
}

#[test]
fn a_c_application_with_a_cxx_library_links_with_the_cxx_driver() {
    let project = demo_project();
    fs::remove_file(project.path("source/main.cpp")).unwrap();
    project.write("source/main.c", "int main(void) { return 0; }");
    project.write("displaylib/source/screen.cpp", "");

    project.build().unwrap();

    assert_eq!(project.output_lines("demoapp.elf")[0], "driver:cxx");
}

#[test]
fn a_package_name_declared_twice_builds_the_directory_the_lockfile_records() {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\nbeta = { path = \"beta\" }\n");
    project.library(
        "alpha",
        "\n[dependencies]\ngamma = { path = \"../gamma\" }\n",
    );
    project.library(
        "beta",
        "\n[dependencies]\ngamma = { path = \"../other\" }\n",
    );
    project.library("gamma", "");
    project.library("other", "");
    let manifest = fs::read_to_string(project.path("other/ccpm.toml")).unwrap();
    project.write(
        "other/ccpm.toml",
        &manifest.replace("name = \"other\"", "name = \"gamma\""),
    );

    project.build().unwrap();

    let members = project.output_lines("deps/libgamma.a");
    assert!(file_name(Path::new(&members[0])).contains("gamma.c"));
    let lockfile = fs::read_to_string(project.path("ccpm.lock")).unwrap();
    assert!(lockfile.contains("../gamma"), "{lockfile}");
}
