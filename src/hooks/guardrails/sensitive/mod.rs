mod jwt;
mod pii;
mod scan;

use crate::memory;
use json::Value;
use sdk::{Attempt, Guardrail, Past};

pub use scan::Found;

const WRITTEN: [(&str, &str); 3] = [
    ("Write", "content"),
    ("Edit", "new_string"),
    ("NotebookEdit", "new_source"),
];

pub fn credential(text: &str) -> Option<Found> {
    scan::credential(text).or_else(|| jwt::token(text))
}

pub fn personal(text: &str) -> Option<Found> {
    pii::card(text).or_else(|| pii::document(text))
}

pub struct Sensitive;

impl Guardrail for Sensitive {
    fn name(&self) -> &'static str {
        "sensitive"
    }

    fn check(&self, _attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        Ok(())
    }

    fn confirm(&self, attempt: &Attempt) -> Option<String> {
        let written = WRITTEN
            .iter()
            .find(|(tool, _)| *tool == attempt.tool)
            .and_then(|(_, key)| attempt.args.get(key))
            .and_then(Value::as_str)?;
        if let Some(found) = credential(written) {
            return Some(format!(
                "this writes what looks like a real {} ({}) to a file; allow it only if the value is meant to be there, otherwise the agent should write a placeholder or the name of an environment variable",
                found.label, found.shown
            ));
        }
        if let Some(found) = pii::card(written) {
            return Some(format!(
                "this writes what looks like a real {} ({}) to a file; allow it only if it is test data",
                found.label, found.shown
            ));
        }
        let folder = format!("{}/", memory::folder(attempt.root));
        let remembered = attempt.paths.iter().any(|path| path.starts_with(&folder));
        let found = remembered.then(|| pii::document(written)).flatten()?;
        Some(format!(
            "this saves what looks like a {} ({}) to the agent's memory; allow it only if it must be kept",
            found.label, found.shown
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Sensitive;
    use crate::hooks::guardrails::testing::attempt;
    use sdk::Guardrail;

    const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

    fn asked(tool: &str, args: &str, path: &str) -> Option<String> {
        let held = attempt(tool, "{}", &[path]).with_args(args);
        Sensitive.confirm(&held.get())
    }

    #[test]
    fn writing_a_real_token_asks_the_person_without_showing_it() {
        let args = format!(r#"{{"content":"token {TOKEN}"}}"#);
        let said = asked("Write", &args, "/work/app/.agents/memory/gh.md").unwrap();
        assert!(said.contains("GitHub token"), "{said}");
        assert!(!said.contains(TOKEN), "{said}");
    }

    #[test]
    fn an_edit_that_adds_a_token_or_a_card_asks() {
        let token = format!(r#"{{"old_string":"x","new_string":"export T={TOKEN}"}}"#);
        assert!(asked("Edit", &token, "/work/app/AGENTS.md").is_some());
        let card = r#"{"old_string":"x","new_string":"card 4539 1488 0343 6467"}"#;
        assert!(
            asked("Edit", card, "/work/app/notes.md")
                .unwrap()
                .contains("6467")
        );
    }

    #[test]
    fn a_cpf_asks_only_in_the_memory() {
        let args = r#"{"content":"CPF do cliente: 529.982.247-25"}"#;
        assert!(asked("Write", args, "/work/app/.agents/memory/client.md").is_some());
        assert!(asked("Write", args, "/work/app/tests/fixtures/client.txt").is_none());
    }

    #[test]
    fn a_local_test_password_is_written_without_asking() {
        let args = r#"{"content":"POSTGRES_USER: postgres\nPOSTGRES_PASSWORD: 123\n"}"#;
        assert!(asked("Write", args, "/work/app/docker-compose.yml").is_none());
    }

    #[test]
    fn only_the_text_a_file_tool_writes_is_judged() {
        let args = format!(r#"{{"content":"{TOKEN}"}}"#);
        assert!(asked("Bash", &args, "/work/app").is_none());
    }
}
