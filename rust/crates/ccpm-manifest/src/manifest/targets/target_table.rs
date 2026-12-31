//! The `[targets]` table: the platforms a project builds for and the backend
//! that builds each.
//!
//! Each target maps to a spec that is either a bare backend list (the common
//! case) or a table with more settings. A backend entry is likewise either a
//! bare name or a table, so versions and per-backend options can be added
//! later without changing the shorthand form.

use std::collections::BTreeMap;

use ccpm_core::Target;
use serde::{Deserialize, Serialize};

use crate::manifest::TargetSpec;

/// `[targets]`: every platform the project builds for, mapped to its spec.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Targets(pub BTreeMap<Target, TargetSpec>);

impl Targets {
    /// Whether any target is declared.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The number of declared targets.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Iterate over the declared targets and their specs.
    pub fn iter(&self) -> impl Iterator<Item = (&Target, &TargetSpec)> {
        self.0.iter()
    }

    /// The spec for a target, if declared.
    pub fn get(&self, target: &Target) -> Option<&TargetSpec> {
        self.0.get(target)
    }

    /// The target built when none is named on the command line.
    ///
    /// A target flagged `default = true` wins; failing that, a sole declared
    /// target is the default; with several and none flagged, the choice is
    /// ambiguous and the caller must name one.
    pub fn default_target(&self) -> Option<&Target> {
        if let Some((target, _)) = self.0.iter().find(|(_, spec)| spec.is_default()) {
            return Some(target);
        }
        if self.0.len() == 1 {
            return self.0.keys().next();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use ccpm_core::BackendKind;

    use super::*;

    fn targets(text: &str) -> Targets {
        #[derive(serde::Deserialize)]
        struct Wrapper {
            targets: Targets,
        }
        let wrapper: Wrapper = toml::from_str(text).expect("targets parse");
        wrapper.targets
    }

    #[test]
    fn parses_the_shorthand_backend_list() {
        let targets = targets("[targets]\nswitch = [\"dkpm\"]\nlinux = [\"gcc\", \"llvm\"]\n");
        let linux = targets.get(&Target::new("linux").unwrap()).unwrap();
        let names: Vec<&str> = linux.backends().iter().map(|b| b.name().as_str()).collect();
        assert_eq!(names, ["gcc", "llvm"]);
        assert!(linux.is_enabled());
        assert!(!linux.is_default());
    }

    #[test]
    fn parses_the_detailed_table_form() {
        let targets =
            targets("[targets.linux]\nbackends = [\"gcc\", { name = \"llvm\" }]\ndefault = true\n");
        let linux = targets.get(&Target::new("linux").unwrap()).unwrap();
        assert!(linux.is_default());
        let names: Vec<&str> = linux.backends().iter().map(|b| b.name().as_str()).collect();
        assert_eq!(names, ["gcc", "llvm"]);
    }

    #[test]
    fn parses_a_target_dependency_overlay() {
        let targets = targets(
            "[targets.switch]\nbackends = [\"dkpm\"]\n\n\
             [targets.switch.dependencies]\nswitch-glm = \"1.0\"\n",
        );
        let switch = targets.get(&Target::new("switch").unwrap()).unwrap();
        let overlay = switch
            .dependencies()
            .expect("detailed form carries an overlay");
        assert!(overlay.contains_key("switch-glm"));
    }

    #[test]
    fn the_shorthand_form_carries_no_overlay() {
        let targets = targets("[targets]\nswitch = [\"dkpm\"]\n");
        let switch = targets.get(&Target::new("switch").unwrap()).unwrap();
        assert!(switch.dependencies().is_none());
    }

    #[test]
    fn the_flagged_target_is_the_default() {
        let targets = targets(
            "[targets]\nswitch = [\"dkpm\"]\n[targets.linux]\nbackends = [\"gcc\"]\ndefault = true\n",
        );
        assert_eq!(
            targets.default_target(),
            Some(&Target::new("linux").unwrap())
        );
    }

    #[test]
    fn a_sole_target_is_the_default() {
        let targets = targets("[targets]\nswitch = [\"dkpm\"]\n");
        assert_eq!(
            targets.default_target(),
            Some(&Target::new("switch").unwrap()),
        );
    }

    #[test]
    fn several_targets_without_a_flag_are_ambiguous() {
        let targets = targets("[targets]\nswitch = [\"dkpm\"]\nlinux = [\"gcc\"]\n");
        assert_eq!(targets.default_target(), None);
    }

    #[test]
    fn selects_an_override_only_when_it_is_a_candidate() {
        let targets = targets("[targets]\nlinux = [\"gcc\", \"llvm\"]\n");
        let linux = targets.get(&Target::new("linux").unwrap()).unwrap();
        assert_eq!(
            linux.select_backend(Some(&BackendKind::new("llvm").unwrap())),
            Some(&BackendKind::new("llvm").unwrap()),
        );
        assert_eq!(
            linux.select_backend(Some(&BackendKind::new("msvc").unwrap())),
            None
        );
        assert_eq!(
            linux.select_backend(None),
            Some(&BackendKind::new("gcc").unwrap()),
        );
    }
}
