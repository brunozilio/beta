use super::workspace::resolve;
use super::writes::writes;
use json::Value;
use sdk::{Attempt, Guardrail, Past};

const TRAIL: &str = ".beta/audit";
const KEPT: &str = "is the audit trail of the task flow: only ask_user with a gate writes it, and it is never edited or removed";

pub struct Audit;

impl Guardrail for Audit {
    fn name(&self) -> &'static str {
        "audit"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only {
            return Ok(());
        }
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            if command.contains(TRAIL) && writes(command) {
                return Err(format!("{TRAIL} {KEPT}"));
            }
            return Ok(());
        }
        let inside = |path: &&String| {
            let full = resolve(attempt.root, path);
            full.contains(&format!("/{TRAIL}/")) || full.ends_with(&format!("/{TRAIL}"))
        };
        match attempt.paths.iter().find(inside) {
            Some(path) => Err(format!("{path} {KEPT}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Audit;
    use crate::hooks::guardrails::testing::{attempt, edit, read};
    use sdk::Guardrail;

    #[test]
    fn the_audit_trail_can_be_read_but_never_edited_or_removed() {
        let trail = ".beta/audit/ABC-1.jsonl";
        assert!(Audit.check(&read(&[trail]).get(), &[]).is_ok());
        let edited = Audit.check(&edit(&[trail]).get(), &[]).unwrap_err();
        assert!(edited.contains("never edited"));
        assert!(
            Audit
                .check(&edit(&["/work/app/src/a.rs"]).get(), &[])
                .is_ok()
        );
        let removed = attempt("bash", r#"{"command":"rm .beta/audit/ABC-1.jsonl"}"#, &[]);
        assert!(Audit.check(&removed.get(), &[]).is_err());
        let shown = attempt("bash", r#"{"command":"cat .beta/audit/ABC-1.jsonl"}"#, &[]);
        assert!(Audit.check(&shown.get(), &[]).is_ok());
    }
}
