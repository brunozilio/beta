use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Set up each repository for the agent: its rules file, `AGENTS.md` at its root, written from what the repository shows, the format, lint and test setup it lacks, and git hooks that run its checks before a commit or a push. The agent gets a repository's `AGENTS.md` the first time it touches that repository, and the flow skills read it to run the tests, find the automation and reach the environments. Work as in plan mode: read and draft first, and change nothing until the person approves.

The unit is the git repository: one application, one repository, one `AGENTS.md` at its root, never one in a folder that is no repository and never one per module inside a repository. A product is usually several applications side by side in one folder.

0. Find the repositories, how they connect and how each is set up. Call ServiceMap once for the whole folder, before anything else: it names the repositories, the folder itself when it is one, and reads every repository's files now, without the model, and gives the routes, topics, queues, addresses and contracts each one exposes and uses, matched across repositories, each connection read or inferred, and each repository's setup: its branch and integration branch, whether it has an `AGENTS.md`, its build, formatters, linters, test frameworks and how many test files, mutation testing, hooks and pipeline. Once you know which repositories to set up, call ServiceMap with `repository` for each of them, all in the same reply: it adds the commands its build files imply. Those facts are read from the files and are the ground truth: never list folders, read git or look for files with Bash or REPL, the map already did.
   - One repository: steps 1 to 7 for it.
   - A monorepo, one repository holding several services or modules: one file at its root, with a `Services` section naming each one with its folder, one line on what it is and its own commands when they differ from the shared ones.
   - A folder that is no repository but holds several, one per application: from the map, list the repositories and those that already have an `AGENTS.md`, then ask with AskUserQuestion, several picks allowed, which to set up, those without one picked first. Write nothing in the folder that is no repository.
   - A repository whose `.gitmodules` lists submodules: each submodule is a repository of its own, and the one holding them is set up too.
1. Read only what the map cannot give, and always read it: the map reads no README, pipeline steps, environments or scenarios. Each file you read yourself is sent again on every later call, so hand this reading to the explore agent with the agent tool, one per picked repository in the same reply, even when the repository looks small, never to Bash, REPL or a run of Read calls of your own. Paste that repository's setup and commands from the map into its brief, so it never looks for them again, and ask it only for: whether the pipeline file or the README runs other commands than the implied ones, and which; what the tests need running (a database, a container, a variable) and how long the suite takes when something says so; where the API and screen scenarios live and how they run against an environment; the environments and how to know what is deployed; the branch names its history uses (`git log`); and the patterns a new change must follow, each with a file to copy. Ask for every fact with the file and line it came from, for anything missing where it looked, and for a report under 300 words. Where an explorer contradicts the map on what the map reads, the map wins; where it contradicts itself or a fact the draft depends on, read that one file yourself. Read a file yourself only when the draft needs its exact text, all such files in the same reply.
2. Plan with the person before you draft: everything the reading left open is asked now, with AskUserQuestion, in this session, never handed on to the file. In one form for all the picked repositories, or several one after the other when there are more than six questions, ask:
   - every command or fact you did not find or the repository contradicts: an environment, a branch, where the scenarios live;
   - every connection the map marks inferred or leaves with one side only;
   - the setup each repository lacks, where the map says none, proposed with the stack's usual tool: a formatter (rustfmt, gofmt, Spotless with google-java-format, ktlint, Prettier, Ruff, dotnet format with `.editorconfig`), a linter (clippy, go vet or golangci-lint, Checkstyle or PMD, detekt, ESLint, Ruff, the .NET analyzers) and tests (cargo test, go test, JUnit 5, kotlin.test, Vitest or Jest, pytest, xUnit). A tool the toolchain already carries (rustfmt, clippy, gofmt, go vet, dotnet format) needs nothing added; any other is set up in the repository's own build. When a new formatter or linter would fail on the code as it is, ask whether to apply the formatter to it in a commit of its own or to start with the rules it passes today;
   - the hooks: which checks run before a commit (fast ones: format, lint, compile) and which before a push (the tests), proposed from the commands found or set up and how long they take.
   What the person does not know or declines is left out. `AGENTS.md` never holds a question, a placeholder or a note for someone to fill in later.
3. Draft `AGENTS.md` as the repository needs it, in one language from the first line to the last: the language of the repository's README, English when it has none or it is English; the fixed lines below are translated with the rest, short and concrete, each command exactly as it runs, under 100 lines: a map to the code and the rules, not a manual. Write a section only when the repository has something for it, in this order:
   - What it is: one paragraph on what the application does and, from the map, the applications it calls and those that call it, and through what (a route, a topic, a queue), with one line saying that `ServiceMap` with `repository` set to this one gives the current connections, since they change with the code.
   - Run: build, format, lint, unit and integration tests, mutation testing on given files, one command each as the map implies it or the pipeline runs it, what they need running, and the command that turns the hooks on. A command neither the map nor the explorer found is not written.
   - Automation: where the API and screen scenarios live, how to run each against an environment, how a scenario is named after its test case.
   - Environments: the addresses of DEV and HINT and how to know which version is deployed. HEXT and PROD are never touched by the agent.
   - Conventions: only what this repository shows: the branch names its history uses, the integration branch from the map, the patterns a change must follow, each with a file to copy, and the living description of the service by its real path when the folder holds a specs repository.
   - Other agents: always, two lines saying that the folders under `{folder}/worktrees/` are worktrees of {name} sessions, never to be edited, moved or deleted by another tool, and that an agent of another tool reaches the session working in one with `{name} mail send --worktree <path> --from <its name> \"<message>\"` and reads the answer with `{name} mail read --as <its name> --follow` (`{name} mail --help` for the rest).
   - Never: secrets in code or logs, changes to the pipeline files (owned by DevSecOps), merges and promotions between environments.
   A rule a tool can enforce (a test, a linter, a hook) belongs in that tool, with a pointer here. Never copy the lists of routes or topics into the file: they go stale, and the map is always current. Apart from Other agents and Never, a line that would read the same in any repository says nothing about this one: leave it out.
4. Draft the setup the person chose, the way the repository's own build adds things: a dev dependency or a build plugin, a short configuration file with the tool's defaults, and, for a repository without tests, the runner set up and one first test of a behaviour that exists, so the suite passes. Change no application code, apart from the formatting commit the person chose.
5. Draft the hooks with the same care. When the repository already has a hook manager, add the checks there and nothing beside it. Otherwise write `.githooks/pre-commit` and `.githooks/pre-push`, plain POSIX `sh` with `set -e`, each running only the commands the person approved for it, the repository's own commands exactly as it runs them, the hook itself never installing a tool and never touching the network beyond what those commands do; leave a hook out when it would run nothing. They take effect with `git config core.hooksPath .githooks`, which the Run section names; when the repository has a package manager whose install runs a `prepare` script and it has none, add one that runs that command.
6. Check before you present: read each file once as the person who will use it. Every fact holds for this repository, every command is one the map or an explorer found, and a `<...>` is only an argument the reader types when running a command, never a fact left to fill. Then present the whole draft with Present, one document per file, each titled with its repository and path (`orders/AGENTS.md`, `orders/.githooks/pre-commit`), so each opens in its own tab: for every repository its `AGENTS.md`, then each file the setup adds or changes, then each hook file, every repository of the folder in the same call. Each document is the file exactly as it will be written: never shorten it, never point to another tab or to a part the repositories share. Change what the person asks and present it again, until they approve. Create no worktree and write no file before the approval.
7. After the approval, work in a worktree of that repository, never in the main checkout: `git worktree add {folder}/worktrees/init -b chore/agents-md origin/<integration branch>` with bash in the repository, or from the local integration branch when the map says it has no origin remote, in which case the pull request waits: commit and tell the person, never adding a remote yourself; and write `{folder}/.gitignore` holding the lines `/*`, `!/settings.json`, `!/hooks`, `!/skills` and `!/agents` when it is missing or holds only `*`. Write the approved files there, commit each setup on its own (`build: set up <tool>`, and the formatting the person chose as `style: apply <tool>`), make the hooks executable, run each hook once in the worktree and fix the hook or the new configuration, never the application code, until it passes or the person decides, commit with `chore: add AGENTS.md and git hooks` and open the pull request with `gh pr create`. Never merge it. Then the next repository the person approved, the same way, one pull request each.

Run again on a repository that already has an `AGENTS.md` or hooks, this keeps them current: compare them with what the repository and the map show now, and present only the changes, as a diff, through the same steps.";

pub struct Init;

impl Skill for Init {
    fn name(&self) -> &'static str {
        "init"
    }

    fn description(&self) -> &'static str {
        "Set up each repository of the workspace for the agent: its AGENTS.md, written as the repository needs it from what it shows and how it connects to the others, the format, lint and test setup it lacks, and git hooks that run them before a commit or a push. Run again to bring them up to date."
    }

    fn instructions(&self) -> &'static str {
        static TEXT: OnceLock<String> = OnceLock::new();
        sys::brand::filled(&TEXT, INSTRUCTIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> &'static str {
        Init.instructions()
    }

    #[test]
    fn the_rules_file_tells_agents_of_other_tools_how_to_reach_a_session() {
        assert!(text().contains(&sys::brand::fill("`{name} mail --help`")));
        assert!(text().contains(&sys::brand::fill("under `{folder}/worktrees/`")));
    }

    #[test]
    fn it_starts_from_the_service_map_and_hands_the_rest_of_the_reading_to_explore() {
        let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
        assert!(
            at("Call ServiceMap once for the whole folder, before anything else")
                < at("Read what the map cannot give")
        );
        assert!(text().contains("hand this reading to the explore agent with the agent tool"));
        assert!(text().contains("never to Bash, REPL or a run of Read calls"));
        assert!(text().contains("one per picked repository in the same reply"));
    }

    #[test]
    fn it_writes_one_file_per_repository_with_only_the_sections_it_needs() {
        assert!(text().contains("one `AGENTS.md` at its root"));
        assert!(text().contains("Write a section only when the repository has something for it"));
        assert!(text().contains("Never copy the lists of routes or topics"));
        assert!(
            text().contains("write nothing in the folder that is no repository")
                || text().contains("Write nothing in the folder that is no repository")
        );
    }

    #[test]
    fn it_asks_then_presents_the_file_and_the_hooks_before_any_worktree() {
        let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
        assert!(
            at("Plan with the person before you draft")
                < at("present the whole draft with Present")
        );
        assert!(at("present the whole draft with Present") < at("git worktree add"));
        assert!(text().contains(&sys::brand::fill("{folder}/worktrees/init")));
        assert!(text().contains("Never merge"));
    }

    #[test]
    fn the_map_gives_the_setup_and_explorers_only_what_it_cannot() {
        assert!(text().contains("call ServiceMap with `repository` for each of them"));
        assert!(
            text().contains("never list folders, read git or look for files with Bash or REPL")
        );
        assert!(
            text()
                .contains("Paste that repository's setup and commands from the map into its brief")
        );
        assert!(text().contains("the map wins"));
        assert!(text().contains("A command neither the map nor the explorer found is not written"));
        assert!(text().contains("always read it"));
        assert!(text().contains("even when the repository looks small"));
        assert!(text().contains("in one language from the first line to the last"));
        assert!(text().contains("never adding a remote yourself"));
    }

    #[test]
    fn every_file_is_checked_for_facts_left_to_fill_before_it_is_presented() {
        let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
        assert!(at("Check before you present") < at("present the whole draft with Present"));
        assert!(text().contains("never a fact left to fill"));
        assert!(text().contains("would read the same in any repository"));
        assert!(!text().contains("specs/<service>.md"));
    }

    #[test]
    fn each_file_is_its_own_tab_written_whole() {
        assert!(text().contains("one document per file"));
        assert!(text().contains("every repository of the folder in the same call"));
        assert!(text().contains("never point to another tab"));
    }

    #[test]
    fn every_open_question_is_asked_in_the_session_never_left_in_the_file() {
        assert!(!text().contains("Ask the team"));
        assert!(text().contains("asked now, with AskUserQuestion, in this session"));
        assert!(text().contains("never holds a question, a placeholder or a note"));
    }

    #[test]
    fn it_proposes_the_format_lint_and_test_setup_a_repository_lacks() {
        let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
        assert!(text().contains("the setup each repository lacks"));
        for tool in [
            "rustfmt",
            "golangci-lint",
            "Spotless",
            "ktlint",
            "ESLint",
            "Ruff",
            "xUnit",
        ] {
            assert!(text().contains(tool), "{tool}");
        }
        assert!(at("Draft the setup the person chose") < at("Draft the hooks"));
        assert!(text().contains("`build: set up <tool>`"));
    }

    #[test]
    fn it_writes_hooks_that_run_the_repository_s_own_checks() {
        assert!(text().contains("`.githooks/pre-commit` and `.githooks/pre-push`"));
        assert!(
            text().contains("When the repository already has a hook manager, add the checks there")
        );
        assert!(text().contains("run each hook once in the worktree"));
        assert!(text().contains("`git config core.hooksPath .githooks`"));
    }

    #[test]
    fn run_again_it_keeps_the_file_and_the_hooks_current() {
        assert!(text().contains("present only the changes, as a diff"));
    }
}
