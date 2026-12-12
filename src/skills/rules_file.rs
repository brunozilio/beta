use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Write the rules file of a repository, `AGENTS.md` at its root, from what the repository shows. The agent reads it at the start of every session opened in the repository, and the flow skills read it to run the tests, find the automation and reach the environments. Work as in plan mode: read and draft first, and change nothing until the person approves the draft.

The unit is the git repository, whatever the layout: one `AGENTS.md` per repository, at its root. Never one in a folder that is no repository, never one per service inside a repository.

0. Find the repositories. Check with `git rev-parse --show-toplevel` whether the folder is a repository.
   - A repository with one service: one file, steps 1 to 6.
   - A monorepo, one repository holding several services or modules: one file at its root, with a `Services` section listing each one with its folder, one line on what it is and its own commands when they differ from the shared ones. What the services share is written once.
   - A folder that is no repository but holds several, one per microservice: list in one bash command the folders below it that are repositories (`git -C <folder> rev-parse --show-toplevel` names that folder) and those that already have an `AGENTS.md`, then ask with ask_user, several picks allowed, in which to write it, those without one picked first. Then read the whole workspace before drafting any file, since a service's connections show only from both sides: start, in the same reply, one explore agent per repository of the folder, picked or not, each asked, besides the facts of step 1 for a picked repository, what the service exposes (its endpoints, the topics and queues it publishes) and what it calls (its clients with their base addresses, the queues it consumes, the databases and libraries it shares), each with the file and line it came from; for a repository not picked, ask only that, at medium breadth. From the reports, put together the map of the workspace: which service calls which, through which endpoint, topic or queue, matching each call to the service that exposes it. Ask with ask_user, in one form, the gaps of every picked repository and the connections the map leaves unsure, a call no service exposes or an exposed endpoint nobody calls. Only then run steps 2 to 6 for each picked repository in turn, one draft and one approval at a time, and write nothing in the folder that is no repository. Each file's `What it is` names, from the map, the services it calls and those that call it, and through what.
   - A repository whose `.gitmodules` lists submodules: each submodule is a repository with its own file, and the repository holding them gets one too, as in the case before.
1. Read before you write: the README, the build files (pom.xml, build.gradle, package.json, pyproject.toml, Makefile), the folders of the tests, the Cypress and JUnit suites, the Dockerfile, the pipeline files and any existing rules or contributing file. Run nothing that changes anything. Every call to the model sends the whole conversation again, so each file you read yourself is paid again on every call after it: hand this reading to the explore agent, very thorough, asking for the facts each section of step 2 needs, every command exactly as written, each with the file and line it came from, and what it could not find. In a folder of several repositories, step 0 has already done this reading. Read a file yourself only when the draft needs its exact text and the summary leaves it unsure, and then read every such file in the same reply, never one per call.
2. Draft `AGENTS.md` with these sections, short and concrete, each command exactly as it runs:
   - What it is: one paragraph on what the service does and which services and queues it talks to.
   - Run: build, unit tests and integration tests, one command each, and what they need running (a database, LocalStack, Docker); and mutation testing on given files (PIT, StrykerJS or the tool of the stack), with how long the whole base takes.
   - Automation: where the API scenarios live (JUnit) and the screen scenarios (Cypress), how to run each against an environment, and how a scenario is named after its test case.
   - Environments: the addresses of DEV and HINT and how to know which version is deployed. HEXT and PROD are never touched by the agent.
   - Conventions: the branch is the task id, the integration branch and the release branch, the patterns of the code to follow, and where the living description of the service is (`specs/<service>.md` in the specs repository, the one at the root of the workspace when there is one).
   - Never: secrets in code or logs, changes to the pipeline files (owned by DevSecOps), merges and promotions between environments.
3. Keep it under 100 lines: a map with the commands, the rules that may never be broken and where the longer documents are, not a manual. A rule a tool can enforce (a test, a linter, a hook) belongs in that tool, with a pointer here. Write a rule only when the repository, a failure or the team asks for it.
4. Write only what the repository shows or the person tells you. Before you present the draft, ask with ask_user, in one form, everything you did not find or the repository contradicts. Only what the person answers they do not know goes in the draft as `Ask the team:` and the question; never write it for something you did not ask.
5. Present the whole draft with present_plan, exactly as the file will read. Change what the person asks and present it again, until they approve it. Create no worktree and write no file before the approval.
6. After the approval, work in a worktree of that repository, never in the main checkout: `git worktree add {folder}/worktrees/rules -b chore/agents-md origin/<integration branch>` with bash in the repository, and write `{folder}/.gitignore` holding the lines `/*`, `!/settings.json`, `!/hooks`, `!/skills` and `!/agents` when it is missing or holds only `*`. Write the approved `AGENTS.md` there, commit it with `docs: add AGENTS.md` and open the pull request with `gh pr create`. Never merge it.";

pub struct RulesFile;

impl Skill for RulesFile {
    fn name(&self) -> &'static str {
        "rules-file"
    }

    fn description(&self) -> &'static str {
        "Write the repository's AGENTS.md, the rules file the agent and the flow skills read: how to run the tests, where the automation is, the environments and what never to do."
    }

    fn instructions(&self) -> &'static str {
        static TEXT: OnceLock<String> = OnceLock::new();
        sys::brand::filled(&TEXT, INSTRUCTIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_agents_md_in_a_worktree_and_leaves_gaps_as_questions() {
        let text = RulesFile.instructions();
        assert!(
            text.contains("AGENTS.md")
                && text.contains(&sys::brand::fill("{folder}/worktrees/rules"))
        );
        assert!(text.contains("Ask the team:") && text.contains("Never merge"));
    }

    #[test]
    fn it_writes_one_file_per_repository_whatever_the_layout() {
        let text = RulesFile.instructions();
        assert!(text.contains("one `AGENTS.md` per repository"));
        assert!(text.contains("monorepo") && text.contains("`Services` section"));
        assert!(text.contains("write nothing in the folder that is no repository"));
        assert!(text.find("Find the repositories") < text.find("Read before you write"));
    }

    #[test]
    fn it_hands_the_reading_to_the_explore_agent_instead_of_carrying_every_file() {
        let text = RulesFile.instructions();
        let reading = text.find("Read before you write").unwrap_or(usize::MAX);
        let handed = text.find("hand this reading to the explore agent");
        assert!(handed.is_some_and(|at| at > reading));
        assert!(text.contains("step 0 has already done this reading"));
        assert!(text.contains("never one per call"));
    }

    #[test]
    fn in_a_workspace_of_services_it_maps_every_connection_before_the_first_draft() {
        let text = RulesFile.instructions();
        let explored = text.find("one explore agent per repository of the folder, picked or not");
        let mapped = text.find("put together the map of the workspace");
        let drafted = text.find("Only then run steps 2 to 6");
        assert!(explored.is_some() && explored < mapped && mapped < drafted);
        assert!(text.contains("the connections the map leaves unsure"));
        assert!(text.contains("names, from the map, the services it calls and those that call it"));
    }

    #[test]
    fn it_presents_the_whole_draft_before_any_worktree_or_file() {
        let text = RulesFile.instructions();
        let presented = text.find("Present the whole draft with present_plan");
        assert!(presented.is_some());
        assert!(presented < text.find("git worktree add"));
        assert!(text.find("ask_user") < presented);
    }
}
