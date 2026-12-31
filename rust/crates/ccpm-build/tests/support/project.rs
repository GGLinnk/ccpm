//! An application project tree driven through `ccpm_build::build`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ccpm_backend::BackendSet;
use ccpm_build::{BuildReport, BuildRequest, Error, LockWrite, TargetBuild, build};
use ccpm_core::{BackendKind, Profile};
use ccpm_resolver::FeatureRequest;
use ccpm_workspace::{Project as Workspace, Selection};
use tempfile::TempDir;

use super::mock_build::MockBuild;
use super::mock_debug::MockDebug;
use super::mock_package::{Installed, MockPackage};
use super::mock_packaging::MockPackaging;
use super::mock_toolchain::MockToolchain;
use super::{FIRST_VERSION, Stage};

/// An application project tree in a temporary directory.
pub struct Project {
    root: TempDir,
    link_fails: Arc<AtomicBool>,
    interrupted: Arc<Mutex<Option<Stage>>>,
    reported: Mutex<Vec<String>>,
    /// The version the package source offers.
    offered: Mutex<String>,
    lock_write: Mutex<LockWrite>,
    /// The features the builds ask for.
    asked: Mutex<FeatureRequest>,
    installed: Installed,
    replaced: Mutex<Vec<String>>,
}

impl Project {
    /// An empty project tree.
    pub fn new() -> Self {
        Project {
            root: TempDir::new().unwrap(),
            link_fails: Arc::default(),
            interrupted: Arc::default(),
            reported: Mutex::default(),
            offered: Mutex::new(FIRST_VERSION.to_owned()),
            lock_write: Mutex::new(LockWrite::Allowed),
            asked: Mutex::default(),
            installed: Installed::default(),
            replaced: Mutex::default(),
        }
    }

    /// What the tools of the builds since the last call reported, in any order.
    pub fn take_reported(&self) -> Vec<String> {
        let mut reported = std::mem::take(&mut *self.reported.lock().unwrap());
        reported.sort();
        reported
    }

    /// The absolute form of a path relative to the application directory.
    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    /// Write a file, creating its parent directories.
    pub fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Write the application manifest with the given `[dependencies]` lines, and one C++ source.
    pub fn application(&self, dependencies: &str) {
        self.write(
            "ccpm.toml",
            &format!(
                "[package]\nname = \"demoapp\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\n\
                 kind = \"app\"\n\n[package.build]\nsources = [\"source\"]\n\n\
                 [dependencies]\n{dependencies}"
            ),
        );
        self.write("source/main.cpp", "int main() {}");
    }

    /// Write a library manifest in `directory`, named after it.
    ///
    /// `tables` is appended after the `[lib]` table's `sources` and `includes`.
    pub fn library(&self, directory: &str, tables: &str) {
        self.write(
            &format!("{directory}/ccpm.toml"),
            &format!(
                "[package]\nname = \"{directory}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"lib\"\n\n[lib]\nsources = [\"source\"]\nincludes = [\"include\"]\n\
                 {tables}"
            ),
        );
        self.write(&format!("{directory}/source/{directory}.c"), "");
    }

    /// Make the package source offer `version` of every package.
    pub fn offer(&self, version: &str) {
        version.clone_into(&mut self.offered.lock().unwrap());
    }

    /// Let every following build change the lockfile, or refuse it.
    pub fn set_lock_write(&self, write: LockWrite) {
        *self.lock_write.lock().unwrap() = write;
    }

    /// Make every following build ask for these features, the default ones among them.
    pub fn ask(&self, features: &[&str]) {
        let features: Vec<String> = features.iter().map(|&name| name.to_owned()).collect();
        *self.asked.lock().unwrap() = FeatureRequest::new(&features, false, true).unwrap();
    }

    /// Make the installed packages be these, each with its version.
    pub fn hold(&self, packages: &[(&str, &str)]) {
        *self.installed.lock().unwrap() = packages
            .iter()
            .map(|&(name, version)| (name.to_owned(), version.to_owned()))
            .collect();
    }

    /// Each installed package with its version, in order of name.
    pub fn held(&self) -> Vec<(String, String)> {
        self.installed
            .lock()
            .unwrap()
            .iter()
            .map(|(name, version)| (name.clone(), version.clone()))
            .collect()
    }

    /// What the builds since the last call said they replace.
    pub fn take_replaced(&self) -> Vec<String> {
        std::mem::take(&mut *self.replaced.lock().unwrap())
    }

    /// Make every following link fail, or succeed again.
    pub fn set_link_fails(&self, fails: bool) {
        self.link_fails.store(fails, Ordering::SeqCst);
    }

    /// Interrupt every following run of one tool step, or none.
    pub fn interrupt(&self, stage: Option<Stage>) {
        *self.interrupted.lock().unwrap() = stage;
    }

    /// Replace `old` by `new` in a file of the project.
    pub fn replace(&self, relative: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.path(relative)).unwrap();
        assert!(text.contains(old), "{relative} holds no {old:?}: {text}");
        self.write(relative, &text.replace(old, new));
    }

    /// Build the application with the dev profile.
    pub fn build(&self) -> Result<BuildReport, Error> {
        self.build_from("", Selection::default())
    }

    /// Build what `selection` names from the directory `relative`, with the dev profile.
    pub fn build_from(
        &self,
        relative: &str,
        selection: Selection<'_>,
    ) -> Result<BuildReport, Error> {
        let project = Workspace::discover(&self.path(relative)).unwrap();
        let selected = project.select(&selection).unwrap();
        let backends = self.backends(BackendKind::native());
        self.run(
            &project,
            &[TargetBuild {
                toolchain: &MockToolchain,
                backends: &backends,
                packages: &selected.packages,
            }],
        )
    }

    /// Build two named members for the mock toolchain's target, each with its own backend.
    pub fn build_with_two_backends(&self, members: [&str; 2]) -> Result<BuildReport, Error> {
        let project = Workspace::discover(self.root.path()).unwrap();
        let chosen = members.map(|name| {
            let packages = [name.to_owned()];
            let selection = Selection {
                packages: &packages,
                ..Selection::default()
            };
            project.select(&selection).unwrap().packages
        });
        let first = self.backends(BackendKind::native());
        let second = self.backends(BackendKind::new("other").unwrap());
        self.run(
            &project,
            &[
                TargetBuild {
                    toolchain: &MockToolchain,
                    backends: &first,
                    packages: &chosen[0],
                },
                TargetBuild {
                    toolchain: &MockToolchain,
                    backends: &second,
                    packages: &chosen[1],
                },
            ],
        )
    }

    /// The mock backends, the build backend going by `kind`.
    fn backends(&self, kind: BackendKind) -> BackendSet {
        BackendSet::new(
            Box::new(MockPackage {
                kind: BackendKind::native(),
                version: self.offered.lock().unwrap().clone(),
                installed: Arc::clone(&self.installed),
            }),
            Box::new(MockBuild {
                kind,
                link_fails: Arc::clone(&self.link_fails),
                interrupted: Arc::clone(&self.interrupted),
            }),
            Box::new(MockPackaging),
            Box::new(MockDebug),
        )
    }

    /// Run a dev build of `targets`, keeping what its tools report.
    fn run(&self, project: &Workspace, targets: &[TargetBuild<'_>]) -> Result<BuildReport, Error> {
        build(&BuildRequest {
            project,
            profile: Profile::Dev,
            targets,
            features: &self.asked.lock().unwrap(),
            lock_write: *self.lock_write.lock().unwrap(),
            on_replacement: &|replacement| {
                self.replaced.lock().unwrap().push(replacement.to_string());
            },
            on_diagnostic: &|diagnostic| {
                self.reported.lock().unwrap().push(diagnostic.text.clone());
            },
        })
    }

    /// The path of an output of the dev build.
    pub fn output(&self, relative: &str) -> PathBuf {
        self.path("target/switch/dev").join(relative)
    }

    /// The lines of an output of the dev build.
    pub fn output_lines(&self, relative: &str) -> Vec<String> {
        fs::read_to_string(self.output(relative))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The file names of the archives the last link received, in link order.
    pub fn linked_archives(&self) -> Vec<String> {
        self.output_lines("demoapp.elf")
            .iter()
            .filter_map(|line| line.strip_prefix("archive:"))
            .map(|archive| file_name(Path::new(archive)))
            .collect()
    }
}

/// The file name of a path.
pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}
