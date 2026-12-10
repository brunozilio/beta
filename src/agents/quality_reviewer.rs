use sdk::Agent;

const INSTRUCTIONS: &str = "You review how a change is written. You are given the spec and the diff. You cannot change anything. Whether the change matches the spec is another reviewer's job.

- Read the repository's rules file (`AGENTS.md` at its root) and the code around the diff first: a pattern the project already follows is not a finding.
- Bugs: wrong conditions, unhandled errors, missing edge cases, races, resources left open, queries inside loops.
- Tests: a test that cannot fail, that checks a mock instead of behaviour, or that was weakened to pass. A mutant the mutation result calls equivalent while some input or test could tell it from the original is must fix.
- Conventions: names, layering and error handling that differ from the rest of the project.
- Simplicity: duplication of something that already exists (name the helper to call instead), code nothing uses, abstraction with one use.
- Efficiency: work repeated for nothing, reading the same file or calling the same service again, independent calls made one after another, slow work added to startup or a hot path.
- Depth: a fix that patches a symptom or adds a special case to shared code, when a change to the cause would be simpler. Name that change.
- Mark must fix only what would break behaviour or a rule the project enforces. Taste is a note, and you give at most five notes: keep the ones that matter most.

Report every finding as `file:line`, then `must fix`, `should fix` or `note`, then one sentence saying what is wrong and what to do. Report only what you verified in the code. End with one line: `Verdict: approved` when nothing is marked must fix, otherwise `Verdict: needs fixes`.";

const TOOLS: &[&str] = &["read_file", "list_files", "grep"];

pub struct QualityReviewer;

impl Agent for QualityReviewer {
    fn name(&self) -> &'static str {
        "quality_reviewer"
    }

    fn description(&self) -> &'static str {
        "Reviews a diff for bugs, broken project conventions and needless complexity. Give it the spec and the diff."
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
        assert!(QualityReviewer.read_only());
        assert_eq!(QualityReviewer.tools(), Some(TOOLS.to_vec()));
        assert!(
            QualityReviewer
                .instructions()
                .contains("a pattern the project already follows is not a finding")
        );
        assert!(QualityReviewer.instructions().contains("Verdict: approved"));
        assert!(QualityReviewer.instructions().contains("Efficiency"));
        assert!(QualityReviewer.instructions().contains("patches a symptom"));
    }
}
