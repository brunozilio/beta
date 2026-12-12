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
