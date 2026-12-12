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
mod tests {
    use super::plain;

    #[test]
    fn plain_git_and_reading_commands_pass_alone_chained_or_piped() {
        for command in [
            "git fetch",
            "git fetch origin && git worktree add .agents/worktrees/A-1 -b A-1 origin/main",
            "git fetch --prune 2>&1",
            "git -C services/pay status --short 2>&1 && git -C services/pay log -3",
            "git log --oneline | head -20",
            "git submodule update --init --recursive pay-api",
            "ls -la",
            "ls src 2>/dev/null",
            "cat README.md | head -40",
            "grep -rn worktree src | wc -l",
            "rg -n 'fn main' crates",
            "find . -name '*.rs' -type f | sort | head",
            "tree -L 2 src",
            "du -sh target && pwd",
            "tail -n 50 logs/app.log",
        ] {
            assert!(plain(command), "{command}");
        }
    }

    #[test]
    fn a_write_a_side_effect_or_any_other_shell_is_refused() {
        for command in [
            "git checkout -- .",
            "git reset --hard",
            "git fetch && rm -rf src",
            "git fetch && cd src",
            "git status; make",
            "git log > src/main.rs",
            "git diff --output=src/main.rs",
            "git log $(rm x)",
            "gitx status",
            "git -C /work/app checkout main",
            "git -C",
            "git fetch &&",
            "git fetch 2>&1 > out.txt",
            "git submodule foreach rm -rf .",
            "git submodule update --force",
            "git submodule deinit --all",
            "ls || rm -rf src",
            "cat a > b",
            "cat a >> b",
            "cat < a",
            "echo hi",
            "sed -i s/a/b/ src/main.rs",
            "awk '{print}' a",
            "find . -name x -delete",
            "find . -exec rm {} ;",
            "find . -fprint out.txt",
            "rg --pre ./run.sh x",
            "sort -o out.txt a",
            "sort -no out.txt a",
            "tree -o out.txt",
            "ls `rm x`",
            "uniq a b",
            "make test",
            "",
        ] {
            assert!(!plain(command), "{command}");
        }
    }
}
