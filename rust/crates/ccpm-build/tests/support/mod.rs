//! Mock backends, a mock toolchain, and a project tree for driving `ccpm_build::build`.
//!
//! The mock tools write what they were asked to do into their outputs, so a test reads it from disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ccpm_backend::{
    BackendSet, BuildBackend, CompileUnit, DebugBackend, Error as BackendError, LinkSpec,
    PackageBackend, PackageMeta, PackageRequest, PackagingBackend, Result as BackendResult,
};
use ccpm_build::{BuildReport, BuildRequest, Error, build};
use ccpm_core::{BackendKind, Profile, Target};
use ccpm_toolchain::Toolchain;
use ccpm_workspace::LoadedPackage;
use tempfile::TempDir;

/// A source line that makes the mock compiler reject its unit.
pub const COMPILE_ERROR: &str = "#error";

/// The system include directory the mock toolchain reports.
pub const SYSTEM_INCLUDE: &str = "sysroot/include";

/// What an interrupted mock tool leaves in its output.
pub const PARTIAL_OUTPUT: &str = "partial";

/// A tool step a test can interrupt while it writes its output.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Compile,
    Archive,
    Link,
}

/// A build backend that records each request into the output it produces.
struct MockBuild {
    link_fails: Arc<AtomicBool>,
    interrupted: Arc<Mutex<Option<Stage>>>,
}

impl MockBuild {
    /// Leave a partial `output` and fail, when `stage` is the interrupted one.
    fn interruption(&self, stage: Stage, output: &Path) -> BackendResult<()> {
        if *self.interrupted.lock().unwrap() != Some(stage) {
            return Ok(());
        }
        fs::write(output, PARTIAL_OUTPUT).unwrap();
        Err(tool_failure("interrupted"))
    }
}

impl BuildBackend for MockBuild {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn compile(&self, unit: &CompileUnit) -> BackendResult<PathBuf> {
        if fs::read_to_string(&unit.source)
            .unwrap()
            .contains(COMPILE_ERROR)
        {
            return Err(tool_failure("cc"));
        }
        self.interruption(Stage::Compile, &unit.object)?;
        let includes = unit
            .include_dirs
            .iter()
            .map(|dir| format!("include:{}", dir.display()));
        let defines = unit.defines.iter().map(|define| format!("define:{define}"));
        let lines: Vec<String> = includes.chain(defines).collect();
        // Like a compiler, the mock does not create the object's directory.
        fs::write(&unit.object, lines.join("\n")).unwrap();
        Ok(unit.object.clone())
    }

    fn archive(&self, objects: &[PathBuf], output: &Path) -> BackendResult<PathBuf> {
        self.interruption(Stage::Archive, output)?;
        let members: Vec<String> = objects
            .iter()
            .map(|object| object.display().to_string())
            .collect();
        fs::write(output, members.join("\n")).unwrap();
        Ok(output.to_path_buf())
    }

    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> BackendResult<PathBuf> {
        if self.link_fails.load(Ordering::SeqCst) {
            return Err(tool_failure("ld"));
        }
        self.interruption(Stage::Link, &spec.output)?;
        let driver = if spec.link_with_cxx { "cxx" } else { "c" };
        let mut lines = vec![format!("driver:{driver}")];
        lines.extend(
            objects
                .iter()
                .map(|object| format!("object:{}", object.display())),
        );
        lines.extend(
            spec.archives
                .iter()
                .map(|archive| format!("archive:{}", archive.display())),
        );
        fs::write(&spec.output, lines.join("\n")).unwrap();
        Ok(spec.output.clone())
    }

    fn embed_data(&self, data_file: &Path, output_dir: &Path) -> BackendResult<PathBuf> {
        let object = output_dir
            .join(data_file.file_name().unwrap())
            .with_extension("o");
        fs::write(&object, fs::read(data_file).unwrap()).unwrap();
        Ok(object)
    }
}

/// A tool that exited unsuccessfully.
fn tool_failure(tool: &str) -> BackendError {
    BackendError::ToolFailed {
        tool: tool.to_owned(),
        exit_code: Some(1),
        stderr: String::new(),
    }
}

/// A package backend resolving a fixed set of packages, all installed.
struct MockPackage;

impl PackageBackend for MockPackage {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn refresh_indexes(&self) -> BackendResult<()> {
        Ok(())
    }
    fn search(&self, _query: &str) -> BackendResult<Vec<PackageMeta>> {
        Ok(Vec::new())
    }
    fn resolved_meta(&self, name: &str) -> BackendResult<Option<PackageMeta>> {
        Ok((name == "switch-deko3d").then(|| PackageMeta {
            name: name.to_owned(),
            version: "0.5.0-1".to_owned(),
            checksum: None,
            depends: Vec::new(),
        }))
    }
    fn installed(&self, _name: &str) -> BackendResult<bool> {
        Ok(true)
    }
    fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
        Ok(())
    }
}

/// A packaging backend that records artifacts to disk.
struct MockPackaging;

impl PackagingBackend for MockPackaging {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn package(&self, request: &PackageRequest) -> BackendResult<PathBuf> {
        let artifact = request
            .output_dir
            .join(format!("{}.nro", request.package_name));
        fs::write(&artifact, b"artifact").unwrap();
        Ok(artifact)
    }
}

/// A debug backend that supports nothing.
struct MockDebug;

impl DebugBackend for MockDebug {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn deploy(&self, _nro: &Path, _host: Option<&str>) -> BackendResult<()> {
        Err(BackendError::BackendUnsupported {
            backend: BackendKind::native(),
            capability: "deploy",
        })
    }
    fn attach_gdb(&self, _nro: &Path) -> BackendResult<()> {
        Err(BackendError::BackendUnsupported {
            backend: BackendKind::native(),
            capability: "attach_gdb",
        })
    }
}

/// A toolchain stub; the mock build backend never invokes real tools.
struct MockToolchain;

impl Toolchain for MockToolchain {
    fn target(&self) -> Target {
        Target::new("switch").expect("\"switch\" is a valid target identifier")
    }
    fn c_compiler(&self) -> PathBuf {
        PathBuf::from("cc")
    }
    fn cxx_compiler(&self) -> PathBuf {
        PathBuf::from("c++")
    }
    fn compile_flags(&self) -> Vec<String> {
        Vec::new()
    }
    fn link_flags(&self) -> Vec<String> {
        Vec::new()
    }
    fn target_defines(&self) -> Vec<String> {
        Vec::new()
    }
    fn system_include_dirs(&self) -> Vec<PathBuf> {
        vec![PathBuf::from(SYSTEM_INCLUDE)]
    }
    fn system_library_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn default_libraries(&self) -> Vec<String> {
        Vec::new()
    }
}

/// An application project tree in a temporary directory.
pub struct Project {
    root: TempDir,
    link_fails: Arc<AtomicBool>,
    interrupted: Arc<Mutex<Option<Stage>>>,
}

impl Project {
    /// An empty project tree.
    pub fn new() -> Self {
        Project {
            root: TempDir::new().unwrap(),
            link_fails: Arc::default(),
            interrupted: Arc::default(),
        }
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
        let package = LoadedPackage::discover(self.root.path()).unwrap();
        let backends = BackendSet::new(
            Box::new(MockPackage),
            Box::new(MockBuild {
                link_fails: Arc::clone(&self.link_fails),
                interrupted: Arc::clone(&self.interrupted),
            }),
            Box::new(MockPackaging),
            Box::new(MockDebug),
        );
        build(&BuildRequest {
            package: &package,
            profile: Profile::Dev,
            toolchain: &MockToolchain,
            backends: &backends,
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
