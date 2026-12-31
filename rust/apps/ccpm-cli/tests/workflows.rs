//! What the CI of the repository and the action it publishes run.

/// Each file that runs actions, with its name.
const FILES: [(&str, &str); 2] = [
    ("action.yml", include_str!("../../../../action.yml")),
    (
        ".github/workflows/ci.yml",
        include_str!("../../../../.github/workflows/ci.yml"),
    ),
];

/// Hexadecimal digits of a full commit name.
const COMMIT_DIGITS: usize = 40;

#[test]
fn every_action_is_pinned_to_a_commit() {
    for (file, text) in FILES {
        let actions: Vec<&str> = text
            .lines()
            .filter_map(|line| {
                line.trim_start()
                    .trim_start_matches("- ")
                    .strip_prefix("uses:")
            })
            .map(str::trim)
            .collect();

        assert!(!actions.is_empty(), "{file} names no action");
        for action in actions {
            let revision = action
                .split_once('@')
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .unwrap_or_default();
            assert!(
                revision.len() == COMMIT_DIGITS && revision.chars().all(|c| c.is_ascii_hexdigit()),
                "{file} follows a movable revision: {action}",
            );
        }
    }
}

#[test]
fn no_input_is_substituted_into_a_shell_line() {
    for (file, text) in FILES {
        for line in text.lines().filter(|line| line.contains("${{ inputs.")) {
            // An input reaches a script through a variable of its environment, never its text.
            let is_variable = line
                .trim_start()
                .split_once(": ${{ inputs.")
                .is_some_and(|(name, _)| name.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
            assert!(is_variable, "{file} substitutes an input: {}", line.trim());
        }
    }
}
