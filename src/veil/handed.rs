use super::network::sends;
use crate::hooks::guardrails::commands::{all, program};
use crate::hooks::guardrails::plain::reads;
use std::sync::{Mutex, MutexGuard, PoisonError};

const MOST: usize = 1_024;
const SHOWN: usize = 80;
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const LOCAL: &[&str] = &[
    "export",
    "declare",
    "typeset",
    "local",
    "readonly",
    "set",
    "unset",
    "echo",
    "printf",
    "test",
    "[",
    "[[",
    "true",
    "false",
    ":",
    "cd",
    "pushd",
    "popd",
    "pwd",
    "read",
    "return",
    "exit",
    "shift",
    "wait",
    "sleep",
    "eval",
    "for",
    "done",
    "fi",
    "case",
    "esac",
    "}",
    "cat",
    "head",
    "tail",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "wc",
    "sort",
    "uniq",
    "cut",
    "tr",
    "sed",
    "jq",
    "base64",
    "xxd",
    "od",
    "hexdump",
    "md5sum",
    "sha1sum",
    "sha256sum",
    "shasum",
    "cksum",
    "rev",
    "tac",
    "nl",
    "fold",
    "paste",
    "column",
    "diff",
    "cmp",
    "comm",
    "less",
    "more",
    "file",
    "stat",
    "ls",
    "tee",
    "cp",
    "mv",
    "ln",
    "install",
    "dd",
    "touch",
    "mkdir",
    "rm",
    "rmdir",
    "chmod",
    "chown",
    "basename",
    "dirname",
    "realpath",
];

#[derive(Default)]
struct Kept {
    given: Option<(String, String)>,
    passed: Vec<String>,
}

#[derive(Default)]
pub struct Handed(Mutex<Kept>);

impl Handed {
    fn held(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn give(&self, to: &str, code: &str) {
        let shown: String = to.chars().take(SHOWN).collect();
        self.held().given = Some((shown, code.to_string()));
    }

    pub fn doubted(&self, command: &str) -> Option<(String, String)> {
        let kept = self.held();
        let settled = kept.passed.iter().any(|passed| passed == command) || reads(command);
        kept.given.clone().filter(|_| !settled)
    }

    pub fn pass(&self, command: &str) {
        let mut kept = self.held();
        let fresh = kept.given.is_some() && !kept.passed.iter().any(|passed| passed == command);
        if !fresh {
            return;
        }
        if kept.passed.len() >= MOST {
            kept.passed.remove(0);
        }
        kept.passed.push(command.to_string());
    }

    pub fn forget(&self) {
        *self.held() = Kept::default();
    }
}

fn inline(rest: &[String]) -> bool {
    rest.iter()
        .any(|word| word.starts_with('-') && !word.starts_with("--") && word.contains('c'))
}

fn followed(name: &str, rest: &[String]) -> bool {
    LOCAL.contains(&name) || sends(name, rest) || (SHELLS.contains(&name) && inline(rest))
}

pub fn opaque(command: &str) -> Option<String> {
    all(command).into_iter().find_map(|words| {
        let (name, rest) = program(&words)?;
        (!followed(name, rest)).then(|| words.join(" "))
    })
}

#[cfg(test)]
mod tests;
