mod contact;
mod digits;
mod jwt;
mod pii;
mod scan;

use super::writes::writes;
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

pub fn every(text: &str) -> Vec<(&'static str, String)> {
    let secrets = scan::credentials(text).into_iter().chain(jwt::tokens(text));
    let personal = pii::cards(text)
        .into_iter()
        .chain(pii::documents(text))
        .chain(contact::contacts(text));
    let mut found: Vec<(&'static str, String)> = secrets
        .map(|each| ("secret", each.value))
        .chain(personal.map(|each| ("pii", each.value)))
        .collect();
    found.dedup();
    found
}

pub fn personal(text: &str) -> Option<Found> {
    pii::card(text)
        .or_else(|| pii::document(text))
        .or_else(|| contact::contact(text))
}

const COMMANDS: [&str; 2] = ["Bash", "Monitor"];

fn command(attempt: &Attempt) -> Option<String> {
    if !COMMANDS.contains(&attempt.tool) {
        return None;
    }
    let command = attempt.args.get("command").and_then(Value::as_str)?;
    if !writes(command) && !command.contains("git commit") {
        return None;
    }
    let found = credential(command).or_else(|| pii::card(command))?;
    Some(format!(
        "this command writes what looks like a real {} ({}) to a file or a commit; allow it only if the value is meant to be there, otherwise the agent should use the name of an environment variable",
        found.label, found.shown
    ))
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
        if let Some(reason) = command(attempt) {
            return Some(reason);
        }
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
        let found = remembered.then(|| personal(written)).flatten()?;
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
    fn an_email_or_phone_asks_only_in_the_memory() {
        let args = r#"{"content":"Maria: maria.silva@acme.com.br, celular (11) 98765-4321"}"#;
        assert!(asked("Write", args, "/work/app/.agents/memory/maria.md").is_some());
        assert!(asked("Write", args, "/work/app/src/seed.sql").is_none());
    }

    #[test]
    fn a_command_that_writes_a_token_to_a_file_or_a_commit_asks_and_one_that_uses_it_does_not() {
        for command in [
            format!("echo 'GITHUB_TOKEN={TOKEN}' >> config.yml"),
            format!("git commit -m 'set token {TOKEN}'"),
            format!("sed -i 's/TOKEN/{TOKEN}/' app.conf"),
        ] {
            let args = format!(r#"{{"command":"{command}"}}"#);
            assert!(asked("Bash", &args, "/work/app").is_some(), "{command}");
        }
        let used = format!(
            r#"{{"command":"curl -H 'Authorization: token {TOKEN}' https://api.github.com/user"}}"#
        );
        assert!(asked("Bash", &used, "/work/app").is_none());
    }

    #[test]
    fn a_local_test_password_is_written_without_asking() {
        let args = r#"{"content":"POSTGRES_USER: postgres\nPOSTGRES_PASSWORD: 123\n"}"#;
        assert!(asked("Write", args, "/work/app/docker-compose.yml").is_none());
    }

    #[test]
    fn only_the_text_a_file_tool_or_a_command_writes_is_judged() {
        let args = format!(r#"{{"content":"{TOKEN}"}}"#);
        assert!(asked("Bash", &args, "/work/app").is_none());
        assert!(asked("Read", &args, "/work/app/a.md").is_none());
    }
}
