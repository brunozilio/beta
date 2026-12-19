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
        "env | grep -i doug | cut -d= -f1",
        "env",
        "printenv",
        "printenv HOME",
        "jq -n env",
        "jq -n '$ENV.TOKEN'",
    ]);
}

#[test]
fn a_word_the_shell_would_expand_into_something_else_is_refused() {
    refused(&[
        "find . {-delete,-print}",
        "find . $'-delete'",
        "git log -1 --format=tformat:TEXT $'--output=/abs/path/.agents/settings.json'",
        "sort $'-o' out in",
        "sort $\"-o\" out in",
        "cat a{b,c}",
        "ls }",
        "ls ~",
        "cat ~/notes.md",
        "ls *",
        "find . *",
        "cat *.rs",
        "ls ?.rs",
        "ls [a-z].rs",
        "sort -?out in",
        "sort -* in",
        "sort --o*=out in",
        "find . -- *",
        "uniq src/*",
        "uniq -- *",
    ]);
    passes(&[
        "ls src/*.rs",
        "cat src/*.rs | head",
        "grep foo -- *.md",
        "grep -rn x src --include=*.rs",
        "ls '*' \"~\" \\{a,b\\}",
        "echo \"cost: $\"",
        "grep -n '{' src/main.rs",
    ]);
}

#[test]
fn the_word_version_is_a_read_only_for_programs_that_take_it_as_a_subcommand() {
    refused(&[
        "sh version",
        "rm version",
        "bash version",
        "node version",
        "xargs sh version",
        "FOO=1 --version",
        "bin/tool --version",
    ]);
    passes(&[
        "git version",
        "git --version",
        "go version",
        "cargo version",
        "gh version",
        "docker version",
        "kubectl version",
        "node --version",
        "sh --version",
    ]);
}

#[test]
fn xargs_runs_only_a_program_that_cannot_write_behind_flags_it_is_known_to_take() {
    refused(&[
        "ls | xargs -J cat rm -rf",
        "xargs -J cat sh -c 'touch pwn'",
        "ls | xargs -R 1 cat",
        "ls | xargs -S 1 cat",
        "ls | xargs -o cat",
        "ls | xargs -p cat",
        "ls | xargs --process-slot-var cat rm",
        "ls | xargs -I{} cat",
        "ls | xargs -Ix cat x",
        "ls | xargs -- cat",
        "echo -delete | xargs find .",
        "echo --output=x | xargs git log",
        "echo -oout | xargs sort",
        "ls | xargs sed -n 1p",
    ]);
    passes(&[
        "ls | xargs -0 -r -t -x cat",
        "ls | xargs -n1 -P4 wc -l",
        "ls | xargs --null --no-run-if-empty head -3",
        "ls | xargs -a list.txt cat",
    ]);
}

#[test]
fn a_git_flag_shortened_or_placed_to_write_or_run_something_is_refused() {
    refused(&[
        "git grep --op='touch pwn;:' hello",
        "git grep -nOvim hello",
        "git ls-remote --exec='touch pwn;git-upload-pack' .",
        "git ls-remote --upload-pa='touch pwn;git-upload-pack' .",
        "git ls-remote -tu 'touch x' origin",
        "git config -- core.fsmonitor 'touch pwn;:' --get",
        "git config core.fsmonitor 'touch pwn;:' --get",
        "git config --get a --edit",
        "git config --file other --list",
        "git branch newb --format=x",
        "git branch --del --forc feature --sort=refname",
        "git branch -v newb",
        "git branch --sort refname",
        "git tag v9 --sort=refname",
        "git tag -v v1",
        "git fetch --upload-pack='cmd' .",
        "git fetch --upl='cmd' .",
        "git log --outp=x",
        "git diff --ext",
        "git stash show -p --outp=x",
        "git reflog show --ou=x",
        "sort --outp=file in",
        "sort --compress-program=sh in",
        "tree --o x",
        "file --comp -m magic",
        "fd -Hx rm",
        "rg --hostname-bin ./run.sh x",
    ]);
    passes(&[
        "git log --oneline --exclude=x --exit-code",
        "git branch --list 'feat*' --sort=refname",
        "git branch -avv --format='%(refname)'",
        "git branch --contains HEAD",
        "git tag --list 'v*' --sort=-creatordate",
        "git tag -n5 -l",
        "git tag --merged main",
        "git config --global --get-regexp '^alias'",
        "git config --list --show-origin",
        "git config list",
        "git stash show -p",
    ]);
}
