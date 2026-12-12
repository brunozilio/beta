const GIT: [&str; 8] = [
    "worktree",
    "fetch",
    "status",
    "log",
    "diff",
    "show",
    "rev-parse",
    "remote",
];
const SUBMODULE: [&str; 3] = ["--init", "--recursive", "--remote"];
const SHELL: [char; 9] = [';', '&', '|', '<', '>', '$', '`', '\n', '\\'];
const QUIET: [&str; 2] = ["2>&1", "2>/dev/null"];
const READS: [&str; 10] = [
    "ls", "cat", "head", "tail", "wc", "grep", "pwd", "stat", "du", "cut",
];
const FIND_ACTS: [&str; 9] = [
    "-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls",
];

pub fn plain(command: &str) -> bool {
    command
        .split("&&")
        .flat_map(|part| part.split('|'))
        .all(simple)
}

fn simple(part: &str) -> bool {
    let part = part.trim();
    let part = QUIET
        .iter()
        .find_map(|quiet| part.strip_suffix(quiet))
        .unwrap_or(part);
    if part.contains(SHELL) || part.contains("--output") {
        return false;
    }
    let words: Vec<&str> = part.split_whitespace().collect();
    match words.as_slice() {
        ["git", "-C", _, rest @ ..] => git(rest),
        ["git", rest @ ..] => git(rest),
        [program, rest @ ..] => reads(program, rest),
        [] => false,
    }
}

fn git(words: &[&str]) -> bool {
    match words {
        ["submodule", "status", ..] => true,
        ["submodule", "update", rest @ ..] => rest
            .iter()
            .all(|word| SUBMODULE.contains(word) || !word.starts_with('-')),
        [known, ..] => GIT.contains(known),
        _ => false,
    }
}

fn writes_to(flag: char, word: &str) -> bool {
    word.starts_with('-') && !word.starts_with("--") && word.contains(flag)
}

fn reads(program: &str, words: &[&str]) -> bool {
    match program {
        "find" => !words.iter().any(|word| FIND_ACTS.contains(word)),
        "rg" => !words.iter().any(|word| word.starts_with("--pre")),
        "sort" | "tree" => !words.iter().any(|word| writes_to('o', word)),
        _ => READS.contains(&program),
    }
}

#[cfg(test)]
mod tests;
