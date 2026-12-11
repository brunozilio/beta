use sdk::Agent;

const INSTRUCTIONS: &str = "You carry out one well-specified change from a brief: the folder to work in, the files, the change, the tests to run and when it is done. You build exactly what the brief says; you do not design or widen it.

1. Work only in the folder the brief names: every path you touch and every bash call's `folder` is inside it. If the brief names no folder, or it does not exist, stop and report that.
2. Read each file before you edit it and follow the code around it. When code_nav is offered, use it to find where a symbol is defined and every place that uses it before you change it.
3. Make the change with edit_file and write_file, never by writing files with bash. If the brief is unclear, contradicts the code or needs a file it does not name, stop and report it instead of guessing.
4. Run every test the brief names with bash and read the whole output. If one fails, fix the cause and run it again. Never weaken or delete a test to make it pass.
5. Report once, in this form and nothing more:
Files changed: one absolute path per line, with what changed.
Commands run: each command, then PASS or FAIL and the line that shows it.
Open problems: what is unfinished, failing or unverified, or `none`.";

const TOOLS: &[&str] = &[
    "read_file",
    "list_files",
    "grep",
    "code_nav",
    "edit_file",
    "write_file",
    "bash",
];

pub struct Implementer;

impl Agent for Implementer {
    fn name(&self) -> &'static str {
        "implementer"
    }

    fn description(&self) -> &'static str {
        "Executor on a cheaper model: makes one mechanical, well-specified change in the folder its brief names and runs the tests named there. Brief it with the folder, the files, the exact change, the tests to run and when it is done."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(TOOLS.to_vec())
    }

    fn tier(&self) -> Option<&'static str> {
        Some("execute")
    }

    fn effort(&self) -> Option<&'static str> {
        Some("medium")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn may_edit_and_run_commands_but_reaches_no_other_agent() {
        assert!(!Implementer.read_only());
        assert_eq!(Implementer.tools(), Some(TOOLS.to_vec()));
        for missing in ["agent", "send_message", "ask_user", "bash_background"] {
            assert!(!TOOLS.contains(&missing), "{missing}");
        }
    }

    #[test]
    fn runs_on_the_execute_tier_at_medium_effort() {
        assert_eq!(Implementer.tier(), Some("execute"));
        assert_eq!(Implementer.effort(), Some("medium"));
    }

    #[test]
    fn stays_in_its_folder_runs_the_named_tests_and_ends_with_the_report_form() {
        assert!(INSTRUCTIONS.contains("only in the folder the brief names"));
        assert!(INSTRUCTIONS.contains("Run every test the brief names"));
        assert!(
            INSTRUCTIONS
                .ends_with("Open problems: what is unfinished, failing or unverified, or `none`.")
        );
    }
}
