use super::refusal;

fn plain(command: &str) -> bool {
    refusal(command).is_none()
}

fn passes(commands: &[&str]) {
    for command in commands {
        assert!(plain(command), "{command}");
    }
}

fn refused(commands: &[&str]) {
    for command in commands {
        assert!(!plain(command), "{command}");
    }
}

#[test]
fn plain_git_and_reading_commands_pass_alone_chained_or_piped() {
    passes(&[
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
    ]);
}

#[test]
fn quotes_lists_and_quiet_redirections_are_read_as_the_shell_reads_them() {
    passes(&[
        "git fetch && cd src",
        "cat < a",
        "echo hi",
        "grep -n 'a|b' src",
        "rg '^fn .*$' crates",
        "rg 'foo\\(' src",
        "grep -rn \"x;y\" src",
        "git log --format='%h %s' -5",
        "git log -3; git status",
        "ls missing || ls src",
        "git log 2>&1 | head",
        "ls >/dev/null 2>&1",
        "git --no-pager log -3",
        "cd crates\\\n&& ls",
    ]);
}

#[test]
fn git_gh_and_aws_commands_that_only_read_pass() {
    passes(&[
        "git blame src/main.rs | head",
        "git branch -a",
        "git branch --show-current",
        "git branch --merged main",
        "git tag -l 'v*'",
        "git config --get remote.origin.url",
        "git config get user.name",
        "git stash list",
        "git reflog",
        "git rev-list --count HEAD",
        "git cat-file -p HEAD",
        "git ls-tree -r HEAD --name-only",
        "git ls-remote --tags origin v0.116.0",
        "gh api repos/o/r/code-scanning/alerts/1",
        "gh api repos/o/r/pulls | jq '.[].title'",
        "gh pr view 12 --json state | jq .state",
        "gh repo view",
        "gh run list --limit 5",
        "gh search code 'fn main' --repo o/r",
        "aws logs filter-log-events --log-group-name /x | jq .",
    ]);
}

#[test]
fn other_reading_programs_pass() {
    passes(&[
        "sed -n 10,20p src/main.rs",
        "sed -n '$p' a",
        "which cargo",
        "command -v node",
        "cargo --version",
        "date +%Y",
        "shasum -a 256 a | cut -d' ' -f1",
        "fd -e rs src",
        "uniq -c a",
        "file a",
        "diff a b",
    ]);
}

#[test]
fn a_write_a_side_effect_or_any_other_shell_is_refused() {
    refused(&[
        "git checkout -- .",
        "git reset --hard",
        "git fetch && rm -rf src",
        "git status; make",
        "git log > src/main.rs",
        "git diff --output=src/main.rs",
        "git ls-remote --upload-pack='touch x' origin",
        "git ls-remote -u 'touch x' origin",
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
        "cat <<EOF",
        "diff <(ls a) <(ls b)",
        "echo hi > a",
        "ls &",
        "ls && (rm x)",
        "ls \"$(rm x)\"",
        "ls \"`rm x`\"",
        "ls $HOME",
        "ls ${HOME}",
        "echo 'unclosed",
        "ls 3>/dev/null",
        "ls 2>err.txt",
        "ls &>out.txt",
    ]);
}

#[test]
fn git_and_gh_commands_that_change_something_are_refused() {
    refused(&[
        "git branch new-branch",
        "git branch -d old",
        "git branch -D old",
        "git branch --delete old",
        "git branch -m a b",
        "git tag v1.0",
        "git tag -a v1 -m x",
        "git tag -d v1",
        "git config user.name x",
        "git config --unset user.name",
        "git config --get a --add b c",
        "git stash",
        "git stash pop",
        "git reflog expire --all",
        "git grep -O vim x",
        "git diff --ext-diff",
        "git push",
        "gh pr merge 12",
        "gh pr view 12 --web",
        "gh pr checkout 12",
        "gh repo delete o/r",
        "gh release download v1",
        "gh api repos/o/r/issues -f title=x",
        "gh api repos/o/r/issues -XPOST",
    ]);
}

#[test]
fn reading_programs_used_to_write_or_run_something_are_refused() {
    refused(&[
        "sed -i s/a/b/ src/main.rs",
        "sed -n 's/a/b/w out' a",
        "sed -n '1p;w out' a",
        "sed 10p a",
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
        "fd -x rm",
        "fd --exec rm",
        "file -C -m magic",
        "date 0101000026",
        "date -s now",
        "command ls",
        "cd a b",
        "./script.sh --version",
        "env rm x",
        "xargs rm",
        "X=1 ls",
        "{ ls; }",
        "make test",
        "",
    ]);
}

#[test]
fn environment_docker_listings_and_xargs_over_a_read_pass() {
    passes(&[
        "env | grep -i doug | cut -d= -f1",
        "printenv HOME",
        "docker images 2>&1 | grep -i doug",
        "docker ps -a",
        "docker image ls",
        "docker inspect web | jq .",
        "grep -ril encrypt docs | xargs grep -il skill | head",
        "find . -name '*.md' | xargs -n 1 -I x wc -l x",
        "find . \\( -ipath '*skill*' -o -ipath '*agent*' \\) -print",
    ]);
    refused(&[
        "env FOO=1 make test",
        "env -i sh",
        "docker run alpine",
        "docker rm web",
        "docker image rm web",
        "find . | xargs rm",
        "xargs -n 1",
        "ls | xargs",
    ]);
}
