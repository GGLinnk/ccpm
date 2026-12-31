//! The application build pipeline, driven through `ccpm_build::build` with mock tools.

mod features;
mod lock;
mod support;
mod workspace_members;

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ccpm_build::Error;
use support::{
    COMPILE_ERROR, COMPILE_WARNING, PARTIAL_OUTPUT, Project, SYSTEM_INCLUDE, Stage, file_name,
};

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

/// An error with its causes, as the command line shows it.
fn shown(error: &Error) -> String {
    let mut text = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(inner) = cause {
        text.push_str(&format!(": {inner}"));
        cause = inner.source();
    }
    text
}

/// The object paths the last link received.
fn linked_objects(project: &Project) -> Vec<String> {
    project
        .output_lines("demoapp.elf")
        .iter()
        .filter_map(|line| line.strip_prefix("object:"))
        .map(str::to_owned)
        .collect()
}

/// The library names the last link received, in link order.
fn linked_libraries(project: &Project) -> Vec<String> {
    project
        .output_lines("demoapp.elf")
        .iter()
        .filter_map(|line| line.strip_prefix("library:"))
        .map(str::to_owned)
        .collect()
}

/// Two libraries in `first` and `second` that declare the given package names.
fn two_declared_names(first: &str, second: &str) -> Project {
    let project = Project::new();
    project.application("first = { path = \"first\" }\nsecond = { path = \"second\" }\n");
    for (directory, name) in [("first", first), ("second", second)] {
        project.library(directory, "");
        project.replace(
            &format!("{directory}/ccpm.toml"),
            &format!("name = \"{directory}\""),
            &format!("name = \"{name}\""),
        );
    }
    project
}

/// An application using `alpha` and `beta`, where only `beta` uses `delta`.
fn unrelated_libraries_project() -> Project {
    let project = Project::new();
    project.application("alpha = { path = \"alpha\" }\nbeta = { path = \"beta\" }\n");
    project.library("alpha", "");
    project.library(
        "beta",
        "\n[dependencies]\ndelta = { path = \"../delta\" }\n",
    );
    project.library("delta", "");
    project
}

/// The include directories the mock compiler was given for an object.
fn searched_dirs(object: &Path) -> Vec<String> {
    fs::read_to_string(object)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("include:"))
        .map(str::to_owned)
        .collect()
}

/// The demo project with one embedded data file.
fn data_project() -> Project {
    let project = demo_project();
    project.replace(
        "ccpm.toml",
        "sources = [\"source\"]",
        "sources = [\"source\"]\ndata = [\"data\"]",
    );
    project.write("data/blob.bin", "old bytes");
    project
}

#[test]
fn what_the_tools_of_a_build_report_reaches_the_caller() {
    let project = demo_project();
    project.write("source/main.cpp", COMPILE_WARNING);

    project.build().unwrap();

    assert_eq!(
        project.take_reported(),
        ["packaged demoapp", "warning in main.cpp"],
    );
}

#[test]
fn an_up_to_date_unit_repeats_its_warnings_until_it_is_rebuilt_without() {
    let project = demo_project();
    project.write("source/main.cpp", COMPILE_WARNING);
    project.build().unwrap();
    project.take_reported();

    let again = project.build().unwrap();

    assert_eq!(again.compiled, 0);
    assert_eq!(
        project.take_reported(),
        ["packaged demoapp", "warning in main.cpp"],
    );

    project.write("source/main.cpp", "int main() {}");
    project.build().unwrap();
    project.take_reported();
    project.build().unwrap();
    assert_eq!(project.take_reported(), ["packaged demoapp"]);
}

#[test]
fn a_failed_build_still_reports_the_warnings_of_its_other_units() {
    let project = demo_project();
    project.write("source/main.cpp", COMPILE_WARNING);
    project.write("source/broken.cpp", COMPILE_ERROR);

    project.build().unwrap_err();

    assert_eq!(project.take_reported(), ["warning in main.cpp"]);
}

#[test]
fn a_dependency_named_outside_its_directory_is_refused() {
    let project = demo_project();
    project.replace(
        "displaylib/ccpm.toml",
        "name = \"displaylib\"",
        "name = \"..\"",
    );

    let error = project.build().unwrap_err();

    let message = shown(&error);
    assert!(message.contains("displaylib"), "{message}");
    assert!(message.contains("\"..\""), "{message}");
}

#[test]
fn two_directories_declaring_one_package_name_are_refused() {
    let project = two_declared_names("gamma", "gamma");

    let message = shown(&project.build().unwrap_err());

    assert!(message.contains("first"), "{message}");
    assert!(message.contains("second"), "{message}");
}

#[test]
fn package_names_differing_only_by_case_are_refused() {
    let project = two_declared_names("gamma", "Gamma");

    let message = shown(&project.build().unwrap_err());

    assert!(message.contains("\"gamma\""), "{message}");
    assert!(message.contains("\"Gamma\""), "{message}");
}

#[test]
fn one_directory_reached_by_two_paths_is_one_package() {
    let project = diamond_project();
    project.replace("beta/ccpm.toml", "../gamma", "../alpha/../gamma");

    project.build().unwrap();

    assert_eq!(project.linked_archives().len(), 3);
}

#[test]
fn every_unit_that_fails_is_reported() {
    let project = demo_project();
    project.write("displaylib/source/broken_library.c", COMPILE_ERROR);
    project.write("source/broken_one.cpp", COMPILE_ERROR);
    project.write("source/broken_two.cpp", COMPILE_ERROR);

    let message = shown(&project.build().unwrap_err());

    for unit in ["broken_library.c", "broken_one.cpp", "broken_two.cpp"] {
        assert!(message.contains(unit), "{unit} is missing from: {message}");
    }
    assert!(!project.output("deps/libdisplaylib.a").exists());
}

#[test]
fn a_changed_data_file_relinks() {
    let project = data_project();
    project.build().unwrap();
    mark_executable(&project);

    project.write("data/blob.bin", "new bytes");
    project.build().unwrap();

    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn an_unchanged_data_file_does_not_relink() {
    let project = data_project();
    project.build().unwrap();
    mark_executable(&project);

    project.build().unwrap();

    assert_eq!(project.output_lines("demoapp.elf"), ["not relinked"]);
}

#[test]
fn an_interrupted_link_is_redone() {
    let project = demo_project();
    project.build().unwrap();
    // The link runs again on the inputs of the last successful one.
    make_outdated(Path::new(&linked_objects(&project)[0]));
    project.interrupt(Some(Stage::Link));
    assert!(project.build().is_err());

    project.interrupt(None);
    project.build().unwrap();

    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn an_interrupted_archive_is_redone() {
    let project = demo_project();
    project.build().unwrap();
    let members = project.output_lines("deps/libdisplaylib.a");
    // The archive is written again with the members of the last successful one.
    make_outdated(Path::new(&members[0]));
    project.interrupt(Some(Stage::Archive));
    assert!(project.build().is_err());

    project.interrupt(None);
    project.build().unwrap();

    assert_eq!(project.output_lines("deps/libdisplaylib.a"), members);
}

#[test]
fn an_interrupted_compile_is_redone_once_the_inputs_are_reverted() {
    let project = demo_project();
    project.build().unwrap();
    let object = project.output_lines("deps/libdisplaylib.a")[0].clone();
    project.replace(
        "displaylib/ccpm.toml",
        "[lib]",
        "[package.build]\ndefines = [\"FAST\"]\n\n[lib]",
    );
    project.interrupt(Some(Stage::Compile));
    assert!(project.build().is_err());
    assert_eq!(fs::read_to_string(&object).unwrap(), PARTIAL_OUTPUT);

    project.interrupt(None);
    project.replace(
        "displaylib/ccpm.toml",
        "[package.build]\ndefines = [\"FAST\"]\n\n",
        "",
    );
    project.build().unwrap();

    assert_ne!(fs::read_to_string(&object).unwrap(), PARTIAL_OUTPUT);
}

#[test]
fn a_failed_relink_for_a_changed_setting_is_retried() {
    let project = demo_project();
    project.build().unwrap();
    project.write(
        "ccpm.toml",
        &format!(
            "{}\n[profile.dev]\nstrip = true\n",
            fs::read_to_string(project.path("ccpm.toml")).unwrap()
        ),
    );
    project.set_link_fails(true);
    assert!(project.build().is_err());
    mark_executable(&project);

    project.set_link_fails(false);
    project.build().unwrap();

    assert_eq!(project.linked_archives(), ["libdisplaylib.a"]);
}

#[test]
fn sources_that_flatten_to_one_name_keep_their_own_objects() {
    let project = demo_project();
    project.write("source/a_b.cpp", "");
    project.write("source/a/b.cpp", "");

    project.build().unwrap();

    let mut objects = linked_objects(&project);
    assert_eq!(objects.len(), 3);
    objects.sort();
    objects.dedup();
    assert_eq!(objects.len(), 3, "{objects:?}");
}

#[test]
fn builds_an_application_into_an_nro() {
    let project = demo_project();

    let report = project.build().unwrap();

    assert_eq!(report.compiled, 2);
    let [built] = report.packages.as_slice() else {
        panic!("expected one package, got {:?}", report.packages);
    };
    assert!(built.artifact.is_file());
    assert!(built.executable.as_ref().unwrap().is_file());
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
fn a_library_searches_its_own_headers_then_those_it_depends_on_then_the_system() {
    let project = unrelated_libraries_project();

    project.build().unwrap();

    let members = project.output_lines("deps/libbeta.a");
    let includes = searched_dirs(Path::new(&members[0]));
    assert_eq!(includes.len(), 3, "{includes:?}");
    assert!(Path::new(&includes[0]).ends_with("beta/include"));
    assert!(Path::new(&includes[1]).ends_with("delta/include"));
    assert_eq!(includes[2], SYSTEM_INCLUDE);
}

#[test]
fn the_application_searches_every_library_it_reaches() {
    let project = unrelated_libraries_project();

    project.build().unwrap();

    let includes = searched_dirs(Path::new(&linked_objects(&project)[0]));
    for library in ["alpha", "beta", "delta"] {
        let exported = format!("{library}/include");
        assert!(
            includes
                .iter()
                .any(|include| Path::new(include).ends_with(&exported)),
            "{exported} is not searched: {includes:?}"
        );
    }
}

#[test]
fn a_source_merged_library_searches_only_what_it_depends_on_beside_the_application() {
    let project = unrelated_libraries_project();
    project.replace(
        "ccpm.toml",
        "sources = [\"source\"]",
        "sources = [\"source\"]\nincludes = [\"private\"]",
    );
    project.replace("beta/ccpm.toml", "[lib]", "[lib]\nmerge = \"source\"");

    project.build().unwrap();

    let objects = linked_objects(&project);
    let merged = objects
        .iter()
        .find(|object| object.contains("beta.c"))
        .unwrap();
    let includes = searched_dirs(Path::new(merged));
    assert_eq!(includes.len(), 4, "{includes:?}");
    assert!(Path::new(&includes[0]).ends_with("beta/include"));
    assert!(Path::new(&includes[1]).ends_with("delta/include"));
    assert!(Path::new(&includes[2]).ends_with("private"));
    assert_eq!(includes[3], SYSTEM_INCLUDE);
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
fn the_registry_libraries_of_every_package_are_linked_after_those_of_their_users() {
    let project = Project::new();
    project.application(
        "switch-deko3d = { links = \"deko3d\" }\ndisplaylib = { path = \"displaylib\" }\n",
    );
    project.library(
        "displaylib",
        "\n[dependencies]\nswitch-curl = { links = \"curl\" }\nnet = { path = \"../net\" }\n",
    );
    project.library("net", "\n[dependencies]\nswitch-zlib = { links = \"z\" }\n");

    project.build().unwrap();

    assert_eq!(linked_libraries(&project), ["deko3d", "curl", "z"]);
}

#[test]
fn a_library_keeps_its_link_order_beside_a_name_the_application_also_declares() {
    let project = Project::new();
    project
        .application("switch-zlib = { links = \"z\" }\ndisplaylib = { path = \"displaylib\" }\n");
    project.library(
        "displaylib",
        "\n[dependencies]\nswitch-curl = { links = \"curl\" }\nswitch-zlib = { links = \"z\" }\n",
    );

    project.build().unwrap();

    // `curl` needs `z`, which a static linker only finds after it.
    assert_eq!(linked_libraries(&project), ["z", "curl", "z"]);
}

#[test]
fn data_files_of_one_stem_keep_their_own_objects() {
    let project = data_project();
    project.write("data/a.b.bin", "first");
    project.write("data/a.c.bin", "second");

    project.build().unwrap();

    let mut contents: Vec<String> = linked_objects(&project)
        .iter()
        .map(|object| fs::read_to_string(object).unwrap())
        .filter(|content| ["first", "second", "old bytes"].contains(&content.as_str()))
        .collect();
    contents.sort();
    assert_eq!(contents, ["first", "old bytes", "second"]);
}

#[test]
fn a_removed_header_recompiles_the_units_that_included_it() {
    let project = demo_project();
    project.write("include/value.h", "");
    make_outdated(&project.path("include/value.h"));
    project.build().unwrap();
    let object = linked_objects(&project)[0].clone();
    // The depfile a compiler leaves for a unit that included the header.
    let escaped = |path: &Path| path.display().to_string().replace(' ', "\\ ");
    fs::write(
        Path::new(&object).with_extension("d"),
        format!(
            "{}: {}\n",
            escaped(Path::new(&object)),
            escaped(&project.path("include/value.h"))
        ),
    )
    .unwrap();
    assert_eq!(project.build().unwrap().compiled, 0);

    fs::remove_file(project.path("include/value.h")).unwrap();

    assert_eq!(project.build().unwrap().compiled, 1);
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
