use super::flags::{abbreviates, named, short_has, shorts};

const PLAIN: [&str; 24] = [
    "worktree",
    "fetch",
    "status",
    "log",
    "diff",
    "show",
    "rev-parse",
    "remote",
    "blame",
    "ls-files",
    "ls-tree",
    "grep",
    "shortlog",
    "describe",
    "rev-list",
    "cat-file",
    "merge-base",
    "for-each-ref",
    "show-ref",
    "name-rev",
    "count-objects",
    "cherry",
    "range-diff",
    "ls-remote",
];
const SUBMODULE: [&str; 3] = ["--init", "--recursive", "--remote"];
const RUNS: [&str; 5] = [
    "--output",
    "--ext-diff",
    "--open-files-in-pager",
    "--upload-pack",
    "--exec",
];
const LISTS: [&str; 6] = [
    "--list",
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--points-at",
];
const SHOWN: [&str; 10] = [
    "--sort",
    "--format",
    "--color",
    "--no-color",
    "--column",
    "--no-column",
    "--ignore-case",
    "--omit-empty",
    "--abbrev",
    "--no-abbrev",
];
const BRANCH: [&str; 4] = ["--all", "--remotes", "--verbose", "--show-current"];
const BRANCH_SHORT: &str = "arvli";
const TAG_SHORT: &str = "lin0123456789";
const CONFIG_READS: [&str; 6] = [
    "--get",
    "--get-all",
    "--get-regexp",
    "--get-urlmatch",
    "--list",
    "-l",
];
const CONFIG_SHOWN: [&str; 21] = [
    "--global",
    "--system",
    "--local",
    "--worktree",
    "--show-origin",
    "--show-scope",
    "--null",
    "-z",
    "--name-only",
    "--bool",
    "--int",
    "--bool-or-int",
    "--path",
    "--type",
    "--includes",
    "--no-includes",
    "--all",
    "--regexp",
    "--fixed-value",
    "--value",
    "--url",
];

pub fn plain(words: &[&str]) -> bool {
    match words {
        ["-C", _, rest @ ..] | ["--no-pager", rest @ ..] => plain(rest),
        ["version" | "--version"] | ["reflog"] | ["submodule", "status", ..] => true,
        ["submodule", "update", rest @ ..] => rest
            .iter()
            .all(|word| SUBMODULE.contains(word) || !word.starts_with('-')),
        ["branch", rest @ ..] => listing(rest, BRANCH_SHORT, &BRANCH),
        ["tag", rest @ ..] => listing(rest, TAG_SHORT, &[]),
        ["config", rest @ ..] => config(rest),
        ["stash", "list" | "show", rest @ ..] | ["reflog", "show", rest @ ..] => {
            !rest.iter().any(|word| runs("log", word))
        }
        [verb, rest @ ..] => PLAIN.contains(verb) && !rest.iter().any(|word| runs(verb, word)),
        [] => false,
    }
}

pub fn reads(words: &[&str]) -> bool {
    match words {
        ["--no-pager", rest @ ..] => reads(rest),
        ["-C", ..] | ["worktree" | "fetch" | "submodule", ..] => false,
        ["remote", rest @ ..] => matches!(rest, [] | ["-v" | "--verbose"] | ["get-url", ..]),
        ["ls-remote", rest @ ..] => by_name(rest) && plain(words),
        _ => plain(words),
    }
}

fn by_name(words: &[&str]) -> bool {
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if *word == "-o" {
            words.next();
        } else if !word.starts_with('-') {
            let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
            return !word.starts_with('.') && word.chars().all(named);
        }
    }
    true
}

fn runs(verb: &str, word: &str) -> bool {
    RUNS.iter().any(|flag| abbreviates(word, flag))
        || (verb == "grep" && short_has(word, "O"))
        || (verb == "ls-remote" && short_has(word, "u"))
}

fn listing(words: &[&str], short: &str, own: &[&str]) -> bool {
    let mut lists = false;
    let mut operand = false;
    for word in words {
        if named(word, &LISTS) {
            lists = true;
        } else if let Some(letters) = shorts(word) {
            if !letters.chars().all(|c| short.contains(c)) {
                return false;
            }
            lists |= letters.contains('l');
        } else if word.starts_with('-') {
            if !named(word, &SHOWN) && !named(word, own) {
                return false;
            }
        } else {
            operand = true;
        }
    }
    lists || !operand
}

fn config(words: &[&str]) -> bool {
    let mut reads = false;
    for word in words {
        if CONFIG_READS.contains(word) || (!reads && matches!(*word, "get" | "list")) {
            reads = true;
        } else if word.starts_with('-') {
            if !named(word, &CONFIG_SHOWN) {
                return false;
            }
        } else if !reads {
            return false;
        }
    }
    reads
}
