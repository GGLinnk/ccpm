//! The rendering of an error with its causes.

/// Render an error together with its full source chain.
pub fn error_chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    #[test]
    fn a_chain_lists_every_cause_in_order() {
        let cause = semver::Version::parse("x").unwrap_err();
        let shown = cause.to_string();
        let error = Error::InvalidVersion {
            value: "x".to_owned(),
            source: cause,
        };

        assert_eq!(
            error_chain(&error),
            format!("invalid semantic version: \"x\": {shown}"),
        );
    }
}
