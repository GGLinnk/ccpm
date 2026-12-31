//! The preprocessor defines that announce a build to source code.

mod token;

pub use token::{define_token, feature_define, package_feature_define};
