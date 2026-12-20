use super::{Beneath, DATA_FLAGS, Kind, Next, PATTERN_GIVEN, Walk};

const SEARCHES: [&str; 3] = ["rg", "ag", "ack"];
const GREPS: [&str; 3] = ["grep", "egrep", "fgrep"];
const RECURSIVE: [&str; 5] = [
    "-r",
    "-R",
    "--recursive",
    "--dereference-recursive",
    "--directories=recurse",
];
const HIDDEN: [&str; 5] = ["--hidden", "-.", "-uu", "-uuu", "--unrestricted"];
const FILTERS: [&str; 6] = ["-name", "-iname", "-path", "-ipath", "-regex", "-iregex"];

#[derive(Default)]
pub(super) struct Program {
    grep: bool,
    descends: bool,
    hidden: bool,
    finds: bool,
    filtered: bool,
}

impl Program {
    pub(super) fn of(name: &str) -> Program {
        let searches = SEARCHES.contains(&name);
        Program {
            grep: GREPS.contains(&name),
            descends: searches,
            hidden: !searches,
            finds: name == "find",
            filtered: false,
        }
    }

    pub(super) fn flag(&mut self, word: &str) {
        let cluster = !word.starts_with("--") && word[1..].chars().all(char::is_alphanumeric);
        let recursive = cluster && self.grep && word.contains(['r', 'R']);
        self.descends |= recursive || RECURSIVE.contains(&word);
        self.hidden |= HIDDEN.contains(&word);
        self.filtered |= self.finds && FILTERS.contains(&word);
    }
}

impl Walk<'_> {
    pub(super) fn flag(&mut self, kind: Kind, word: &str) -> (Kind, Next) {
        self.program.flag(word);
        let kind = match kind == Kind::Pattern && self.pattern_given(word) {
            true => Kind::Plain,
            false => kind,
        };
        if let Some((flag, value)) = word.split_once('=') {
            if !DATA_FLAGS.contains(&flag) {
                self.add(value);
            }
            return (kind, Next::Operand);
        }
        if kind == Kind::Shell && !word.starts_with("--") && word.ends_with('c') {
            return (kind, Next::Command);
        }
        match DATA_FLAGS.contains(&word) {
            true => (kind, Next::Skip),
            false => (kind, Next::Operand),
        }
    }

    pub(super) fn pattern_given(&mut self, word: &str) -> bool {
        let flag = word.split_once('=').map_or(word, |(flag, _)| flag);
        if PATTERN_GIVEN.contains(&flag) {
            return true;
        }
        let short = |letter| word.strip_prefix(letter).filter(|rest| !rest.is_empty());
        if let Some(file) = short("-f") {
            self.add(file);
        }
        short("-e").or(short("-f")).is_some() && !word.starts_with("--")
    }

    pub(super) fn descend(&mut self, operands: &[&str]) {
        let program = std::mem::take(&mut self.program);
        let located: Vec<String> = operands
            .iter()
            .filter_map(|word| self.locate(word))
            .collect();
        if program.finds && !program.filtered {
            self.listed = located;
            return;
        }
        if !program.descends {
            return;
        }
        let hidden = program.hidden;
        let whole = located.into_iter().map(|folder| Beneath { folder, hidden });
        self.read.folders.extend(whole);
    }
}
