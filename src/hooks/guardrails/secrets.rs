use json::Value;
use sdk::{Attempt, Guardrail, Past};

const NAMES: [&str; 6] = [
    ".env",
    ".netrc",
    ".npmrc",
    "id_rsa",
    "id_ed25519",
    "credentials",
];
const ENDINGS: [&str; 3] = [".pem", ".key", ".p12"];
const FOLDERS: [&str; 3] = [".ssh", ".aws", ".gnupg"];
const TEMPLATES: [&str; 3] = [".example", ".sample", ".template"];
const SHELL: &str = "'\";|&<>()$`=\\{},";

pub struct Secrets;

pub fn protected(path: &str) -> bool {
    let lower = path.to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let Some(file) = parts.pop() else {
        return false;
    };
    if TEMPLATES.iter().any(|ending| file.ends_with(ending)) {
        return false;
    }
    let ends = |ending: &&str| file.len() > ending.len() && file.ends_with(ending);
    parts.iter().any(|folder| FOLDERS.contains(folder))
        || FOLDERS.contains(&file)
        || NAMES.contains(&file)
        || file.starts_with(".env.")
        || ENDINGS.iter().any(ends)
}

fn read_by(command: &str) -> Option<&str> {
    command
        .split(|c: char| c.is_whitespace() || SHELL.contains(c))
        .find(|word| protected(word))
}

impl Guardrail for Secrets {
    fn name(&self) -> &'static str {
        "secrets"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if let Some(path) = attempt.paths.iter().find(|path| protected(path)) {
            return Err(format!(
                "{path} usually holds credentials; ask the person to handle it themselves"
            ));
        }
        let command = attempt.args.get("command").and_then(Value::as_str);
        match command.and_then(read_by) {
            None => Ok(()),
            Some(word) => Err(format!(
                "this command reads {word}, a protected file that usually holds credentials, and secrets must not enter the conversation; ask the person to handle it themselves"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Secrets;
    use crate::hooks::guardrails::testing::attempt;
    use sdk::Guardrail;

    fn allowed(path: &str) -> bool {
        Secrets
            .check(&attempt("read", "{}", &[path]).get(), &[])
            .is_ok()
    }

    #[test]
    fn files_that_usually_hold_credentials_are_blocked() {
        for path in [
            ".env",
            "app/.env.production",
            "deploy/server.PEM",
            ".ssh/config",
            ".aws",
        ] {
            assert!(!allowed(path), "{path}");
        }
    }

    #[test]
    fn ordinary_files_and_templates_pass() {
        for path in [
            "src/env.rs",
            ".env.example",
            "docs/keys.md",
            "environment.toml",
        ] {
            assert!(allowed(path), "{path}");
        }
    }

    fn run(tool: &str, command: &str) -> Result<(), String> {
        let args = json::Value::Object(vec![(
            "command".to_string(),
            json::Value::String(command.to_string()),
        )]);
        Secrets.check(&attempt(tool, &args.to_json(), &[]).get(), &[])
    }

    #[test]
    fn a_command_that_names_a_protected_file_is_refused_whatever_tool_runs_it() {
        for command in [
            "cat .env",
            "source .env",
            "less ~/.ssh/id_rsa",
            "cp .aws/credentials x",
            "cat config/prod.pem",
            "echo \"$(cat app/.env.local)\"",
            "docker run --env-file=.env api",
        ] {
            let refused = run("bash", command).unwrap_err();
            assert!(refused.contains("secrets must not enter"), "{command}");
        }
        assert!(run("monitor", "tail -f .env").is_err());
        assert!(run("bash_background", "cat .netrc").is_err());
    }

    #[test]
    fn a_command_that_only_mentions_lookalikes_runs() {
        for command in [
            "cat .env.example",
            "npm i dotenv",
            "grep -r API_KEY src",
            "git add .gitignore",
            "cat aws_credentials_helper.py",
            "jq .key package.json",
            "node -e 'console.log(process.env.API_KEY)'",
        ] {
            assert!(run("bash", command).is_ok(), "{command}");
        }
    }
}
