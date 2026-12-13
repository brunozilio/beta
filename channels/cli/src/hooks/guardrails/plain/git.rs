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
const RISKY: [&str; 3] = ["--output", "--ext-diff", "--open-files-in-pager"];
const BRANCH_SHORT: &str = "dDmMcCfut";
const BRANCH_LONG: [&str; 10] = [
    "--delete",
    "--move",
    "--copy",
    "--force",
    "--set-upstream-to",
    "--unset-upstream",
    "--edit-description",
    "--track",
    "--no-track",
    "--create-reflog",
];
const TAG_SHORT: &str = "dasufmFe";
const TAG_LONG: [&str; 9] = [
    "--delete",
    "--annotate",
    "--sign",
    "--local-user",
    "--force",
    "--message",
    "--file",
    "--edit",
    "--create-reflog",
];
const FILTERS: [&str; 8] = [
    "--list",
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--points-at",
    "--sort",
    "--format",
];
const CONFIG_READS: [&str; 6] = [
    "--get",
    "--get-all",
    "--get-regexp",
    "--get-urlmatch",
    "--list",
    "-l",
];
const CONFIG_WRITES: [&str; 8] = [
    "--unset",
    "--unset-all",
    "--add",
    "--replace-all",
    "--edit",
    "-e",
    "--remove-section",
    "--rename-section",
];

pub fn plain(words: &[&str]) -> bool {
    match words {
        ["-C", _, rest @ ..] | ["--no-pager", rest @ ..] => plain(rest),
        ["submodule", "status", ..] => true,
        ["submodule", "update", rest @ ..] => rest
            .iter()
            .all(|word| SUBMODULE.contains(word) || !word.starts_with('-')),
        ["branch", rest @ ..] => listing(rest, BRANCH_SHORT, &BRANCH_LONG),
        ["tag", rest @ ..] => listing(rest, TAG_SHORT, &TAG_LONG),
        ["config", rest @ ..] => config(rest),
        ["stash", "list" | "show", ..] | ["reflog"] | ["reflog", "show", ..] => true,
        [verb, rest @ ..] => PLAIN.contains(verb) && !rest.iter().any(|word| risky(verb, word)),
        [] => false,
    }
}

pub fn reads(words: &[&str]) -> bool {
    match words {
        ["-C", _, rest @ ..] | ["--no-pager", rest @ ..] => reads(rest),
        ["worktree" | "fetch" | "submodule", ..] => false,
        ["remote", rest @ ..] => matches!(rest, [] | ["-v" | "--verbose"] | ["get-url", ..]),
        _ => plain(words),
    }
}

fn risky(verb: &str, word: &str) -> bool {
    RISKY.iter().any(|flag| word.starts_with(flag))
        || (verb == "grep" && word.starts_with("-O"))
        || (verb == "ls-remote" && (word.starts_with("--upload-pack") || word.starts_with("-u")))
}

pub fn short_has(word: &str, letters: &str) -> bool {
    word.strip_prefix('-')
        .is_some_and(|rest| !rest.starts_with('-') && rest.chars().any(|c| letters.contains(c)))
}

fn long_has(word: &str, flags: &[&str]) -> bool {
    flags.iter().any(|flag| {
        word.strip_prefix(flag)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
    })
}

fn listing(words: &[&str], short: &str, long: &[&str]) -> bool {
    if words
        .iter()
        .any(|word| short_has(word, short) || long_has(word, long))
    {
        return false;
    }
    let filtered = words
        .iter()
        .any(|word| short_has(word, "l") || long_has(word, &FILTERS));
    filtered || words.iter().all(|word| word.starts_with('-'))
}

fn config(words: &[&str]) -> bool {
    if words.iter().any(|word| CONFIG_WRITES.contains(word)) {
        return false;
    }
    matches!(words.first(), Some(&"get" | &"list"))
        || words.iter().any(|word| CONFIG_READS.contains(word))
}
