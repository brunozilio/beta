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

pub struct Secrets;

fn secret(path: &str) -> bool {
    let lower = path.to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let Some(file) = parts.pop() else {
        return false;
    };
    if TEMPLATES.iter().any(|ending| file.ends_with(ending)) {
        return false;
    }
    parts.iter().any(|folder| FOLDERS.contains(folder))
        || FOLDERS.contains(&file)
        || NAMES.contains(&file)
        || file.starts_with(".env.")
        || ENDINGS.iter().any(|ending| file.ends_with(ending))
}

impl Guardrail for Secrets {
    fn name(&self) -> &'static str {
        "secrets"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        match attempt.paths.iter().find(|path| secret(path)) {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} usually holds credentials; ask the person to handle it themselves"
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
}
