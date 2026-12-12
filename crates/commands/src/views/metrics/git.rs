use sdk::ports::{Files, Shell};

const TIMEOUT_MS: u64 = 30_000;

pub struct Git<'a> {
    pub shell: &'a dyn Shell,
    pub files: &'a dyn Files,
    pub root: &'a str,
}

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub fn hex(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|letter| letter.is_ascii_hexdigit())
}

fn parent(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches('/');
    let (above, _) = trimmed.rsplit_once('/')?;
    (!above.is_empty()).then_some(above)
}

impl Git<'_> {
    pub fn run(&self, folder: &str, command: &str) -> Result<String, String> {
        let output = self.shell.run(command, folder, TIMEOUT_MS)?;
        if output.status == 0 {
            return Ok(output.text);
        }
        let first = output.text.lines().find(|line| !line.trim().is_empty());
        Err(first.unwrap_or("failed").trim().to_string())
    }

    pub fn folder(&self, given: &str) -> String {
        let mut path = match given {
            "" => self.root.to_string(),
            absolute if absolute.starts_with('/') => absolute.to_string(),
            relative => format!("{}/{relative}", self.root),
        };
        while !self.files.exists(&path) {
            match parent(&path) {
                Some(above) => path = above.to_string(),
                None => return self.root.to_string(),
            }
        }
        path
    }

    pub fn repositories(&self) -> Vec<String> {
        let checkout = |folder: &str| self.files.exists(&format!("{folder}/.git"));
        if checkout(self.root) {
            return vec![self.root.to_string()];
        }
        let entries = self.files.list(self.root).unwrap_or_default();
        let folders = entries.into_iter().filter(|entry| entry.folder);
        let paths = folders.map(|entry| entry.path);
        paths.filter(|path| checkout(path)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Git, hex, quoted};
    use sdk::ports::Files;
    use testkit::Memory;

    #[test]
    fn a_quoted_word_cannot_end_its_quotes() {
        assert_eq!(quoted("a b"), "'a b'");
        assert_eq!(quoted("it's"), "'it'\\''s'");
        assert!(hex("1a2B3c") && !hex("1a2;") && !hex(""));
    }

    #[test]
    fn a_folder_that_is_gone_falls_back_to_the_nearest_one_that_exists() {
        let disk = Memory::default();
        disk.write("/w/repo", "").unwrap();
        let git = Git {
            shell: &disk,
            files: &disk,
            root: "/w",
        };
        assert_eq!(git.folder("/w/repo/.agents/worktrees/gone"), "/w/repo");
        assert_eq!(git.folder("repo"), "/w/repo");
        assert_eq!(git.folder(""), "/w");
    }
}
