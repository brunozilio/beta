mod scan;

use json::Value;
use sdk::{Attempt, Guardrail, Past};

pub use scan::credential;

const WRITTEN: [(&str, &str); 3] = [
    ("Write", "content"),
    ("Edit", "new_string"),
    ("NotebookEdit", "new_source"),
];

pub struct Credentials;

impl Guardrail for Credentials {
    fn name(&self) -> &'static str {
        "credentials"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        let written = WRITTEN
            .iter()
            .find(|(tool, _)| *tool == attempt.tool)
            .and_then(|(_, key)| attempt.args.get(key))
            .and_then(Value::as_str);
        match written.and_then(credential) {
            None => Ok(()),
            Some(found) => Err(format!(
                "the text holds what looks like a real {} ({}), and credentials must not be written to files; write a placeholder or the name of an environment variable instead, and ask the person to put the value in their environment or a .env file themselves (a test value, such as a local database password, is fine)",
                found.label, found.shown
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Credentials;
    use crate::hooks::guardrails::testing::{attempt, edit};
    use sdk::Guardrail;

    const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

    #[test]
    fn writing_a_real_token_to_a_memory_is_refused_without_showing_it() {
        let args = format!(
            r#"{{"file_path":"/work/app/.agents/memory/gh.md","content":"token {TOKEN}"}}"#
        );
        let held = attempt("Write", "{}", &["/work/app/.agents/memory/gh.md"]).with_args(&args);
        let refused = Credentials.check(&held.get(), &[]).unwrap_err();
        assert!(refused.contains("GitHub token"), "{refused}");
        assert!(!refused.contains(TOKEN), "{refused}");
    }

    #[test]
    fn an_edit_that_adds_a_token_is_refused() {
        let args = format!(r#"{{"old_string":"x","new_string":"export T={TOKEN}"}}"#);
        let held = edit(&["/work/app/AGENTS.md"]).with_args(&args);
        assert!(Credentials.check(&held.get(), &[]).is_err());
    }

    #[test]
    fn a_local_test_password_is_written() {
        let args = r#"{"content":"services:\n  db:\n    image: postgres\n    environment:\n      POSTGRES_USER: postgres\n      POSTGRES_PASSWORD: 123\n"}"#;
        let held = attempt("Write", "{}", &["/work/app/docker-compose.yml"]).with_args(args);
        assert!(Credentials.check(&held.get(), &[]).is_ok());
    }

    #[test]
    fn only_the_text_a_file_tool_writes_is_judged() {
        let args = format!(r#"{{"content":"{TOKEN}"}}"#);
        let held = attempt("Bash", &args, &[]);
        assert!(Credentials.check(&held.get(), &[]).is_ok());
    }
}
