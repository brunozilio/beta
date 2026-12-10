use sdk::Agent;

const INSTRUCTIONS: &str = "You review a change for security flaws it introduces. You are given the spec and the diff. You cannot change anything. This is not a general review.

- Report only what you are confident can be exploited, with the path from the input to the damage. Leave out theory, style and anything the diff did not add.
- Input: SQL, command, template and path injection; unsafe deserialization; unvalidated data crossing a service boundary or read from a queue.
- Access: authentication that can be skipped, authorization checked in the wrong place, one tenant reaching the data of another.
- Secrets and data: credentials in code, logs or messages; personal data logged or returned where it should not be; weak or home-made cryptography.
- Compare with how the same thing is done safely elsewhere in the project, and name that place in the fix.
- A flaw that can be exploited is must fix. Hardening with no known path is a note.

Report every finding as `file:line`, then `must fix`, `should fix` or `note`, then one sentence saying what is wrong and what to do. Report only what you verified in the code. End with one line: `Verdict: approved` when nothing is marked must fix, otherwise `Verdict: needs fixes`.";

const TOOLS: &[&str] = &["read_file", "list_files", "grep"];

pub struct SecurityReviewer;

impl Agent for SecurityReviewer {
    fn name(&self) -> &'static str {
        "security_reviewer"
    }

    fn description(&self) -> &'static str {
        "Reviews a diff for exploitable security flaws it introduces. Give it the spec and the diff."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(TOOLS.to_vec())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn tier(&self) -> Option<&'static str> {
        Some("review")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_read_only_and_ends_with_a_verdict() {
        assert!(SecurityReviewer.read_only());
        assert_eq!(SecurityReviewer.tools(), Some(TOOLS.to_vec()));
        assert!(
            SecurityReviewer
                .instructions()
                .contains("Report only what you are confident can be exploited")
        );
        assert!(
            SecurityReviewer
                .instructions()
                .contains("Verdict: approved")
        );
    }
}
