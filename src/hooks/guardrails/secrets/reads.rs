use super::lexer::{Token, tokens};
use crate::hooks::guardrails::workspace::resolve;

const PREFIXES: [&str; 18] = [
    "{", "sudo", "env", "time", "nohup", "exec", "command", "builtin", "nice", "xargs", "then",
    "do", "else", "elif", "if", "while", "until", "!",
];
const QUIET: [&str; 14] = [
    "echo", "printf", "ls", "touch", "rm", "mkdir", "chmod", "chown", "test", "[", "[[", "stat",
    "tee", "file",
];
const PATTERN_FIRST: [&str; 10] = [
    "grep", "egrep", "fgrep", "rg", "ag", "ack", "jq", "yq", "sed", "awk",
];
const PATTERN_GIVEN: [&str; 4] = ["-e", "--regexp", "-f", "--file"];
const COPIES: [&str; 2] = ["cp", "mv"];
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const GIT_QUIET: [&str; 4] = ["status", "rm", "check-ignore", "ls-files"];
const DATA_FLAGS: [&str; 15] = [
    "-m",
    "--message",
    "-name",
    "-iname",
    "-path",
    "-ipath",
    "-regex",
    "-iregex",
    "-e",
    "--regexp",
    "-g",
    "--glob",
    "--grep",
    "--include",
    "--exclude",
];
const HOMES: [&str; 3] = ["~", "${HOME}", "$HOME"];
const GLOB: [char; 3] = ['*', '?', '['];
const SPLITS: [char; 3] = ['=', ':', ','];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Quiet,
    Folder,
    Git,
    Pattern,
    Copy,
    Shell,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    Operand,
    Read,
    Skip,
    Command,
}

struct Walk<'a> {
    folder: String,
    home: &'a str,
    found: Vec<String>,
}

pub fn reads(command: &str, folder: &str, home: &str) -> Vec<String> {
    let mut walk = Walk {
        folder: folder.to_string(),
        home,
        found: Vec::new(),
    };
    for simple in tokens(command).split(|token| *token == Token::Break) {
        walk.simple(simple);
    }
    walk.found
}

fn kind_of(name: &str) -> Kind {
    match name {
        _ if QUIET.contains(&name) => Kind::Quiet,
        "cd" | "pushd" => Kind::Folder,
        "git" => Kind::Git,
        _ if PATTERN_FIRST.contains(&name) => Kind::Pattern,
        _ if COPIES.contains(&name) => Kind::Copy,
        _ if SHELLS.contains(&name) => Kind::Shell,
        _ => Kind::Plain,
    }
}

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars().next().is_some_and(|c| !c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

impl<'t> Walk<'_> {
    fn simple(&mut self, tokens: &'t [Token]) {
        let mut kind = None;
        let mut next = Next::Operand;
        let mut options = true;
        let mut operands: Vec<&'t str> = Vec::new();
        for token in tokens {
            let word = match token {
                Token::Word(word) => word.as_str(),
                Token::ReadFrom => {
                    next = Next::Read;
                    continue;
                }
                Token::NotRead | Token::Break => {
                    next = Next::Skip;
                    continue;
                }
            };
            match (std::mem::replace(&mut next, Next::Operand), kind) {
                (Next::Read, _) => self.add(word),
                (Next::Skip, _) => {}
                (Next::Command, _) => {
                    let nested = reads(word, &self.folder, self.home);
                    self.found.extend(nested);
                }
                (Next::Operand, None) => kind = self.name(word),
                (Next::Operand, Some(current)) => {
                    let (changed, then) = self.operand(current, word, &mut options, &mut operands);
                    kind = Some(changed);
                    next = then;
                }
            }
        }
        if kind == Some(Kind::Copy) {
            operands.pop();
        }
        for operand in operands {
            self.add(operand);
        }
    }

    fn name(&mut self, word: &str) -> Option<Kind> {
        if PREFIXES.contains(&word) || word.starts_with('-') || word == "}" {
            return None;
        }
        if assignment(word) {
            self.add(word);
            return None;
        }
        let name = word.rsplit('/').next().unwrap_or(word);
        Some(kind_of(name))
    }

    fn operand(
        &mut self,
        kind: Kind,
        word: &'t str,
        options: &mut bool,
        operands: &mut Vec<&'t str>,
    ) -> (Kind, Next) {
        if kind == Kind::Quiet {
            return (kind, Next::Operand);
        }
        if *options && word == "--" {
            *options = false;
            return (kind, Next::Operand);
        }
        if *options && word.len() > 1 && word.starts_with('-') {
            return self.flag(kind, word);
        }
        match kind {
            Kind::Folder => {
                if let Some(place) = self.locate(word) {
                    self.folder = place;
                }
                (kind, Next::Operand)
            }
            Kind::Git if GIT_QUIET.contains(&word) => (Kind::Quiet, Next::Operand),
            Kind::Git if word == "grep" => (Kind::Pattern, Next::Operand),
            Kind::Git | Kind::Pattern => (Kind::Plain, Next::Operand),
            _ => {
                operands.push(word);
                (kind, Next::Operand)
            }
        }
    }

    fn flag(&mut self, kind: Kind, word: &str) -> (Kind, Next) {
        if let Some((flag, value)) = word.split_once('=') {
            if !DATA_FLAGS.contains(&flag) {
                self.add(value);
            }
            return (kind, Next::Operand);
        }
        if kind == Kind::Shell && !word.starts_with("--") && word.ends_with('c') {
            return (kind, Next::Command);
        }
        let kind = match kind == Kind::Pattern && PATTERN_GIVEN.contains(&word) {
            true => Kind::Plain,
            false => kind,
        };
        match DATA_FLAGS.contains(&word) {
            true => (kind, Next::Skip),
            false => (kind, Next::Operand),
        }
    }

    fn add(&mut self, word: &str) {
        let pieces = std::iter::once(word).chain(word.split(SPLITS));
        for piece in pieces {
            let piece = piece.trim_start_matches('@');
            if piece.is_empty() || piece.contains(GLOB) {
                continue;
            }
            if let Some(path) = self.locate(piece)
                && !self.found.contains(&path)
            {
                self.found.push(path);
            }
        }
    }

    fn locate(&self, word: &str) -> Option<String> {
        for home in HOMES {
            let Some(rest) = word.strip_prefix(home) else {
                continue;
            };
            if rest.is_empty() || rest.starts_with('/') {
                return (!self.home.is_empty()).then(|| resolve(self.home, &format!(".{rest}")));
            }
        }
        Some(resolve(&self.folder, word))
    }
}

#[cfg(test)]
mod tests {
    use super::reads;

    fn read(command: &str) -> Vec<String> {
        reads(command, "/work/app", "/home/me")
    }

    #[test]
    fn a_word_is_read_whole_and_by_the_parts_after_equals_colon_comma_and_at() {
        assert_eq!(
            read("tool --data=@a.txt b:c"),
            [
                "/work/app/a.txt",
                "/work/app/b:c",
                "/work/app/b",
                "/work/app/c"
            ]
        );
    }

    #[test]
    fn the_home_and_a_change_of_folder_are_followed_and_globs_are_patterns() {
        assert_eq!(read("cat ~/x $HOME/y"), ["/home/me/x", "/home/me/y"]);
        assert_eq!(read("cd sub && cat ../a *.pem"), ["/work/app/a"]);
        assert!(reads("cat ~/x", "/work/app", "").is_empty());
    }

    #[test]
    fn data_words_are_not_read() {
        assert!(read("echo a b > c").is_empty());
        assert!(read("git commit -m a").is_empty());
        assert_eq!(read("grep pattern file"), ["/work/app/file"]);
        assert_eq!(read("cp a b"), ["/work/app/a"]);
        assert_eq!(read("sh -c 'cat a'"), ["/work/app/a"]);
        assert_eq!(read("bash -lc \"cat b\""), ["/work/app/b"]);
    }
}
