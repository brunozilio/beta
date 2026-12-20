use super::lexer::{ANY, BRACE, LOOSE, Token, tokens};
use crate::hooks::guardrails::workspace::resolve;
use program::Program;

mod program;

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

pub struct Beneath {
    pub folder: String,
    pub hidden: bool,
}

#[derive(Default)]
pub struct Read {
    pub paths: Vec<String>,
    pub patterns: Vec<String>,
    pub folders: Vec<Beneath>,
}

struct Walk<'a> {
    folder: String,
    home: &'a str,
    read: Read,
    piped: Vec<String>,
    listed: Vec<String>,
    fed: bool,
    entered: bool,
    program: Program,
}

pub fn reads(command: &str, folder: &str, home: &str) -> Read {
    walked(command, folder, home, false)
}

pub fn entered(command: &str, folder: &str, home: &str) -> Read {
    walked(command, folder, home, true)
}

fn walked(command: &str, folder: &str, home: &str, entered: bool) -> Read {
    let mut walk = Walk {
        folder: folder.to_string(),
        home,
        read: Read::default(),
        piped: Vec::new(),
        listed: Vec::new(),
        fed: false,
        entered,
        program: Program::default(),
    };
    for simple in tokens(command).split(|token| *token == Token::Break) {
        walk.simple(simple);
        walk.entered = false;
    }
    walk.read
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
                (Next::Skip, _) => self.piped.push(word.to_string()),
                (Next::Command, _) => {
                    let nested = reads(word, &self.folder, self.home);
                    self.read.paths.extend(nested.paths);
                    self.read.patterns.extend(nested.patterns);
                    self.read.folders.extend(nested.folders);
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
        self.descend(&operands);
        for operand in operands {
            self.add(operand);
        }
    }

    fn name(&mut self, word: &str) -> Option<Kind> {
        self.fed |= word == "xargs";
        if PREFIXES.contains(&word) || word.starts_with('-') || word == "}" {
            return None;
        }
        if assignment(word) {
            self.add(word);
            return None;
        }
        let name = word.rsplit('/').next().unwrap_or(word);
        let kind = kind_of(name);
        self.program = Program::of(name);
        let piped = std::mem::take(&mut self.piped);
        let listed = std::mem::take(&mut self.listed);
        if std::mem::take(&mut self.fed) && kind != Kind::Quiet {
            for named in piped {
                self.add(&named);
            }
            let whole = listed.into_iter().map(|folder| Beneath {
                folder,
                hidden: true,
            });
            self.read.folders.extend(whole);
        }
        Some(kind)
    }

    fn operand(
        &mut self,
        kind: Kind,
        word: &'t str,
        options: &mut bool,
        operands: &mut Vec<&'t str>,
    ) -> (Kind, Next) {
        if kind == Kind::Quiet {
            self.piped.push(word.to_string());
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
            Kind::Folder if std::mem::take(&mut self.entered) => (kind, Next::Operand),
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

    fn add(&mut self, word: &str) {
        let pieces = std::iter::once(word).chain(word.split(SPLITS));
        for piece in pieces {
            let piece = piece.trim_start_matches('@');
            if piece.is_empty() {
                continue;
            }
            match piece.contains(LOOSE) {
                true => self.pattern(piece),
                false => self.path(piece),
            }
        }
    }

    fn path(&mut self, piece: &str) {
        if let Some(path) = self.locate(piece)
            && !self.read.paths.contains(&path)
        {
            self.read.paths.push(path);
        }
    }

    fn pattern(&mut self, piece: &str) {
        if piece.chars().all(|c| matches!(c, ANY | BRACE | '/')) {
            return;
        }
        let known = match piece.starts_with([ANY, BRACE]) {
            true => piece.split_once('/').map_or(piece, |(_, rest)| rest),
            false => piece,
        };
        if let Some(pattern) = self.locate(known)
            && !self.read.patterns.contains(&pattern)
        {
            self.read.patterns.push(pattern);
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
mod tests;
