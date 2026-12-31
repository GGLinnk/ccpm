//! Native build backend.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use ccpm_backend::{
    BuildBackend, BuiltFile, CompileLanguage, CompileUnit, Error, LinkSpec, Result,
};
use ccpm_core::BackendKind;
use dkpm_toolchain::{Devkitpro, SwitchTarget};

use crate::process::ToolRuns;

/// Compiles and links by driving the devkitA64 toolchain.
#[derive(Debug, Clone)]
pub struct NativeBuildBackend {
    devkitpro: Devkitpro,
    target: SwitchTarget,
}

impl NativeBuildBackend {
    /// Create a build backend for a devkitPro installation and Switch target.
    pub fn new(devkitpro: Devkitpro, target: SwitchTarget) -> Self {
        NativeBuildBackend { devkitpro, target }
    }

    /// Build the compiler command line for one unit.
    fn compile_command(&self, unit: &CompileUnit) -> Command {
        let compiler = match unit.language {
            CompileLanguage::C => self.target.cc(),
            CompileLanguage::Cpp => self.target.cxx(),
        };
        let mut command = Command::new(compiler);
        command
            .arg("-c")
            .arg(&unit.source)
            .arg("-o")
            .arg(&unit.object)
            // Emit a depfile so the build layer can detect stale units.
            .arg("-MMD")
            .arg("-MP");
        for include in &unit.include_dirs {
            command.arg("-I").arg(include);
        }
        for define in &unit.defines {
            command.arg(format!("-D{define}"));
        }
        command.args(&unit.flags);
        self.devkitpro.apply_env(&mut command);
        command
    }

    /// Build the archiver command line.
    ///
    /// `gcc-ar` indexes the symbols of link-time-optimization objects, as plain `ar` may not.
    /// `rcs` inserts the objects, creates the archive and writes its symbol index.
    fn archive_command(&self, objects: &[PathBuf], output: &Path) -> Command {
        let mut command = Command::new(self.target.tool("gcc-ar"));
        command.arg("rcs").arg(output).args(objects);
        self.devkitpro.apply_env(&mut command);
        command
    }

    /// Build the command assembling an embedded data file into `object`.
    fn assemble_command(&self, assembly: &Path, object: &Path) -> Command {
        let mut command = Command::new(self.target.cc());
        command.arg("-c").arg(assembly).arg("-o").arg(object);
        self.devkitpro.apply_env(&mut command);
        command
    }

    /// Build the linker command line.
    fn link_command(&self, objects: &[PathBuf], spec: &LinkSpec) -> Command {
        let driver = if spec.link_with_cxx {
            self.target.cxx()
        } else {
            self.target.cc()
        };
        let mut command = Command::new(driver);
        command
            .args(objects)
            .args(&spec.archives)
            .arg("-o")
            .arg(&spec.output);
        for dir in &spec.library_dirs {
            command.arg("-L").arg(dir);
        }
        command.args(&spec.flags);
        for library in &spec.libraries {
            command.arg(format!("-l{library}"));
        }
        self.devkitpro.apply_env(&mut command);
        command
    }
}

impl BuildBackend for NativeBuildBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn compile(&self, unit: &CompileUnit) -> Result<BuiltFile> {
        let mut runs = ToolRuns::default();
        runs.run(&mut self.compile_command(unit))?;
        Ok(runs.built(&unit.object))
    }

    fn archive(&self, objects: &[PathBuf], output: &Path) -> Result<BuiltFile> {
        remove_if_present(output)?;
        let mut runs = ToolRuns::default();
        runs.run(&mut self.archive_command(objects, output))?;
        Ok(runs.built(output))
    }

    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> Result<BuiltFile> {
        let mut runs = ToolRuns::default();
        runs.run(&mut self.link_command(objects, spec))?;
        Ok(runs.built(&spec.output))
    }

    fn embed_data(&self, data_file: &Path, object: &Path) -> Result<BuiltFile> {
        let assembly_path = object.with_extension("s");
        let mut runs = ToolRuns::default();

        let mut bin2s = Command::new(self.devkitpro.tool("bin2s"));
        bin2s.arg(data_file);
        self.devkitpro.apply_env(&mut bin2s);
        let assembly = runs.capture(&mut bin2s)?;
        std::fs::write(&assembly_path, assembly).map_err(|source| Error::Io {
            source: Box::new(source),
        })?;

        runs.run(&mut self.assemble_command(&assembly_path, object))?;
        Ok(runs.built(object))
    }
}

/// Remove a file, accepting that there is none.
fn remove_if_present(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::Io {
            source: Box::new(error),
        }),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn backend() -> (TempDir, NativeBuildBackend) {
        let temp = TempDir::new().unwrap();
        let devkitpro = Devkitpro::from_root(temp.path()).unwrap();
        let target = SwitchTarget::new(&devkitpro);
        (temp, NativeBuildBackend::new(devkitpro, target))
    }

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn compile_command_uses_the_cxx_compiler_for_cpp_units() {
        let (_temp, backend) = backend();
        let unit = CompileUnit {
            source: "source/main.cpp".into(),
            object: "obj/main.o".into(),
            language: CompileLanguage::Cpp,
            include_dirs: vec!["include".into()],
            defines: vec!["__SWITCH__".to_owned()],
            flags: vec!["-fno-rtti".to_owned()],
        };
        let command = backend.compile_command(&unit);

        assert!(command.get_program().to_string_lossy().contains("g++"));
        let args = args(&command);
        assert!(args.contains(&"-MMD".to_owned()));
        assert!(args.contains(&"-D__SWITCH__".to_owned()));
        assert!(args.contains(&"-fno-rtti".to_owned()));
    }

    #[test]
    fn link_command_uses_the_c_driver_and_prefixes_libraries() {
        let (_temp, backend) = backend();
        let spec = LinkSpec {
            output: "app.elf".into(),
            library_dirs: vec!["lib".into()],
            libraries: vec!["nx".to_owned()],
            archives: vec!["deps/libnxspdlog.a".into()],
            flags: vec!["-specs=switch.specs".to_owned()],
            link_with_cxx: false,
        };
        let command = backend.link_command(&[PathBuf::from("main.o")], &spec);

        assert!(command.get_program().to_string_lossy().contains("gcc"));
        let args = args(&command);
        assert!(args.contains(&"-lnx".to_owned()));
        // The dependency archive is passed as a positional input.
        assert!(args.contains(&"deps/libnxspdlog.a".to_owned()));
    }

    #[test]
    fn link_command_places_archives_after_objects_and_before_libraries() {
        let (_temp, backend) = backend();
        let spec = LinkSpec {
            output: "app.elf".into(),
            library_dirs: Vec::new(),
            libraries: vec!["nx".to_owned()],
            archives: vec!["libuser.a".into(), "libshared.a".into()],
            flags: Vec::new(),
            link_with_cxx: true,
        };
        let command = backend.link_command(&[PathBuf::from("main.o")], &spec);

        let args = args(&command);
        let position = |wanted: &str| args.iter().position(|arg| arg == wanted).unwrap();
        assert!(position("main.o") < position("libuser.a"));
        assert!(position("libuser.a") < position("libshared.a"));
        assert!(position("libshared.a") < position("-lnx"));
    }

    #[test]
    fn an_embedded_data_file_is_assembled_into_the_requested_object() {
        let (_temp, backend) = backend();
        let command =
            backend.assemble_command(Path::new("obj/a.b.bin-1.s"), Path::new("obj/a.b.bin-1.o"));

        let args = args(&command);
        assert_eq!(args, ["-c", "obj/a.b.bin-1.s", "-o", "obj/a.b.bin-1.o"]);
    }

    /// Put a program where the cross tool `name` is looked for, which fails on its arguments.
    fn failing_tool(backend: &NativeBuildBackend, name: &str) {
        let path = backend.target.tool(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // This test program, which knows none of a compiler's options.
        std::fs::copy(std::env::current_exe().unwrap(), path).unwrap();
    }

    /// The tool a failed step names.
    fn named_tool(result: Result<BuiltFile>) -> String {
        match result {
            Err(Error::ToolFailed { tool, .. }) => tool,
            other => panic!("expected a failed tool, got {other:?}"),
        }
    }

    #[test]
    fn a_failure_names_the_compiler_that_ran() {
        let (_temp, backend) = backend();
        for name in ["gcc", "g++"] {
            failing_tool(&backend, name);
        }
        let unit = |language| CompileUnit {
            source: "main".into(),
            object: "main.o".into(),
            language,
            include_dirs: Vec::new(),
            defines: Vec::new(),
            flags: Vec::new(),
        };
        let cxx_link = LinkSpec {
            output: "app.elf".into(),
            library_dirs: Vec::new(),
            libraries: Vec::new(),
            archives: Vec::new(),
            flags: Vec::new(),
            link_with_cxx: true,
        };

        assert_eq!(
            named_tool(backend.compile(&unit(CompileLanguage::C))),
            "aarch64-none-elf-gcc"
        );
        assert_eq!(
            named_tool(backend.compile(&unit(CompileLanguage::Cpp))),
            "aarch64-none-elf-g++"
        );
        assert_eq!(
            named_tool(backend.link(&[], &cxx_link)),
            "aarch64-none-elf-g++"
        );
    }

    #[test]
    fn archive_starts_from_an_absent_library() {
        let (temp, backend) = backend();
        let output = temp.path().join("libfoo.a");
        std::fs::write(&output, "a member of an earlier build").unwrap();

        // The fake installation holds no archiver, so the run itself fails.
        assert!(backend.archive(&[], &output).is_err());

        assert!(!output.exists());
    }

    #[test]
    fn archive_command_invokes_the_lto_aware_archiver() {
        let (_temp, backend) = backend();
        let command = backend.archive_command(
            &[PathBuf::from("a.o"), PathBuf::from("b.o")],
            Path::new("libfoo.a"),
        );

        assert!(command.get_program().to_string_lossy().contains("gcc-ar"));
        let args = args(&command);
        assert_eq!(args.first().map(String::as_str), Some("rcs"));
        assert!(args.contains(&"libfoo.a".to_owned()));
        assert!(args.contains(&"a.o".to_owned()));
    }
}
