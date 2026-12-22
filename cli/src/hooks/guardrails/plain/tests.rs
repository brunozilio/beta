use super::{reads, refusal};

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
        assert!(!reads(command), "{command}");
    }
}

fn not_reading(commands: &[&str]) {
    for command in commands {
        assert!(!reads(command), "{command}");
    }
}

fn reading(commands: &[&str]) {
    for command in commands {
        assert!(reads(command), "{command}");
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
        "awk '{print > \"b\"}' a",
        "awk '{print | \"sh\"}' a",
        "awk '{system($0)}' a",
        "awk 'BEGIN{\"rm x\" | getline}' a",
        "awk 'BEGIN{ARGV[1]=\"/etc/x\"}{print}' a",
        "awk -f run.awk a",
        "awk -i inplace '{print}' a",
        "sed -n '/a/w out' a",
        "sed -n '/a/,/b/s/x/y/p' a",
        "sed -n p a",
        "make -v",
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
        "{cat,rm} a",
        "cat {-n,a}",
        "sort -{o,n}out in",
        "sort a -o{b,c}",
        "uniq a{b,c}",
        "cat a{b,$(rm x)}",
        "cat a{1..9}",
        "cat a{b,c",
        "cat a{b,c}>d",
        "sed -{n,i} 1p a",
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
        "grep foo -- *.md",
    ]);
    passes(&[
        "ls src/*.rs",
        "cat src/*.rs | head",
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

#[test]
fn an_input_redirection_target_is_never_judged_as_the_program_or_an_argument() {
    refused(&[
        "<ls sh -c 'touch pwn'",
        "< ls sh -c 'touch pwn'",
        "true && cd /bin && <ls sh -c 'touch pwn'",
        "git <log -c alias.x='!touch pwn' x",
        "docker <version run alpine",
        "command <-v rm x",
        "sed <1p -n 'w out'",
        "cat 0<a",
        "cat <&3",
        "cat <'a b'",
        "cat <$HOME",
        "cat <",
        "cat < | ls",
    ]);
    passes(&[
        "cat < a",
        "cat <a",
        "wc -l < src/main.rs | head",
        "grep -c x <a",
    ]);
    reading(&["cat < a", "wc -l < src/main.rs"]);
}

#[test]
fn text_after_a_comment_mark_is_not_read_as_words() {
    refused(&[
        "git branch evil # --list",
        "git tag v9 #-l",
        "git status # '\ntouch pwn # '",
        "ls #'\nrm -rf src #'",
    ]);
    passes(&[
        "git status # see what changed",
        "ls #x",
        "ls # a\nls",
        "echo a#b",
    ]);
    reading(&["git log -3 # recent", "ls src#x"]);
}

#[test]
fn a_glob_that_starts_a_word_is_refused_even_after_a_double_dash() {
    refused(&[
        "rg -e -- *",
        "rg --regexp -- * .",
        "sort -k -- *",
        "git grep -e -- *",
        "grep -e -- *",
    ]);
    passes(&["grep foo -- ./*.md", "ls src/*.rs"]);
}

#[test]
fn uniq_with_standard_input_and_an_output_file_is_refused() {
    refused(&[
        "uniq - out",
        "printf 'x' | uniq - .bashrc",
        "uniq -c - out",
        "uniq -- a b",
    ]);
    passes(&[
        "uniq a",
        "uniq -c a",
        "uniq -",
        "uniq -- -a",
        "ls | uniq",
        "sort a | uniq -c",
    ]);
    reading(&["uniq a", "sort a | uniq -c", "uniq -"]);
}

#[test]
fn jq_never_runs_behind_xargs_nor_reads_its_filter_from_a_file() {
    refused(&[
        "echo x | xargs jq -n env",
        "echo env | xargs jq -n",
        "ls | xargs jq .",
        "jq -f filter.jq a.json",
        "jq --from-file filter.jq a.json",
        "jq -nf filter.jq",
        "jq -L lib 'import \"m\" as m; m::x' a.json",
        "jq --library-path lib . a.json",
        "jq -L lib . a.json",
        "jq -rL lib . a.json",
        "jq -n 'include \"m\"; x'",
        "jq -n 'import \"m\" as m; m::x'",
    ]);
    passes(&[
        "jq . a.json",
        "jq -r '.name' package.json",
        "gh api x | jq '.[].title'",
    ]);
    reading(&["jq . a.json", "cat a.json | jq -r .name"]);
}

#[test]
fn a_git_command_that_names_another_folder_or_sets_configuration_is_not_read_only() {
    not_reading(&[
        "git -C evil status",
        "git -C /tmp/x log",
        "git --no-pager -C x diff",
        "git -C crates log --oneline | wc -l",
    ]);
    refused(&[
        "git -c core.fsmonitor='touch pwn' status",
        "git -ccore.fsmonitor=x status",
        "git --config-env=core.fsmonitor=X status",
        "git --git-dir=x log",
        "git --git-dir x log",
        "git --work-tree=x status",
        "git --exec-path=x log",
        "git --namespace=x log",
    ]);
    reading(&[
        "git status",
        "git log",
        "git diff",
        "git --no-pager log -3",
        "rg pattern",
        "sort file",
        "uniq file",
    ]);
    passes(&["git -C services/pay status --short"]);
}

#[test]
fn ls_remote_reads_only_a_configured_remote_by_name_never_an_address() {
    reading(&[
        "git ls-remote",
        "git ls-remote origin",
        "git ls-remote --tags origin v0.116.0",
        "git ls-remote --heads upstream main",
        "git --no-pager ls-remote -q origin",
    ]);
    not_reading(&[
        "git ls-remote https://evil.example/abc123",
        "git ls-remote --tags http://evil.example/x",
        "git ls-remote git@evil.example:org/repo",
        "git ls-remote evil.example:repo",
        "git ls-remote ssh://evil.example/repo",
        "git ls-remote ../other/repo",
        "git ls-remote /tmp/repo",
        "git ls-remote file:///tmp/repo",
    ]);
    passes(&["git ls-remote https://github.com/o/r"]);
}

#[test]
fn a_chain_of_readers_with_braces_ranges_and_printing_scripts_is_read() {
    reading(&[
        "cat src/{a,b}/m.rs | grep -n \"fn x\" -A22; sed -n 60,110p src/a/m.rs; cat x.rs 2>/dev/null | head -60",
        "grep -n \"a\\|b\" -r page/{app,kit}.js | head -20; cat page/x.js | sed -n 30,95p",
        "grep -rn x src --include=*.{rs,js}",
        "git show HEAD@{1} && git diff HEAD~2 -- src/{a,b}.rs",
        "sed -n '/^fn a/,/^}/p' a.rs",
        "sed -n '5,+3p;$p;9q' a.rs",
        "awk -F: 'NR>=3 && NR<=9 || /x/ {print $1}' a | sort | uniq -c",
        "cd src && wc -l a.rs; git log --oneline -3; jq .name package.json; node -v",
        "test -f a && cat a",
    ]);
}
