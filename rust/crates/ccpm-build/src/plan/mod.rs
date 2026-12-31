//! Planning a build: the steps it takes, as data.
//!
//! Planning reads manifests and source directories.
//! It runs no tool and writes nothing, so a plan is inspected or executed by its caller.

mod application;
mod build_graph;
mod build_step;
mod flags;
mod layout;
mod path_graph;
mod plan_settings;
mod planner;
mod sources;
mod step_action;
#[cfg(test)]
mod stub_toolchain;

pub(crate) use application::application_package;
pub(crate) use build_graph::BuildGraph;
pub(crate) use build_step::BuildStep;
pub use layout::BuildLayout;
pub(crate) use plan_settings::PlanSettings;
pub(crate) use planner::Planner;
pub(crate) use step_action::StepAction;
