use super::Apart;
use crate::git::{self, git};
use crate::machine::Programs;
use crate::rewind;
use crate::syncing;
use crate::testing::{Scratch, programs, repository};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

const VICTIM: &str = "kept as it was\n";

struct Bench {
    folder: Scratch,
    programs: Programs,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let bench = Bench {
            folder: Scratch::new(name),
            programs: programs(),
        };
        repository(&bench.repo());
        bench.folder.write("victim", VICTIM);
        let ran = bench
            .programs
            .run(&["git", "init", "-q", "--bare", "origin"], &bench.folder.0);
        assert!(ran.ok, "{}", ran.err);
        let origin = bench.at("origin").to_string_lossy().into_owned();
        bench.raw(&bench.repo(), &["remote", "add", "origin", &origin]);
        bench.raw(&bench.repo(), &["push", "-q", "origin", "main"]);
        let named = ("T-1", "Ship");
        git::worktree(&bench.programs, &bench.repo(), named, &bench.tree()).unwrap();
        bench
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.0.join(path)
    }

    fn repo(&self) -> PathBuf {
        self.at("repo")
    }

    fn tree(&self) -> PathBuf {
        self.at("data/tasks/t/api")
    }

    fn admin(&self) -> PathBuf {
        self.at("repo/.git/worktrees/api")
    }

    fn raw(&self, folder: &Path, line: &[&str]) -> String {
        let mut command = self.programs.command("git");
        let ran = command
            .args(line)
            .current_dir(folder)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert!(ran.status.success(), "{line:?}: {said}");
        String::from_utf8_lossy(&ran.stdout).trim().to_string()
    }

    fn tried(&self, line: &[&str]) {
        let mut command = self.programs.command("git");
        let _ = command.args(line).current_dir(self.tree()).output();
    }

    fn script(&self, name: &str) -> String {
        let marker = self.at("ran").to_string_lossy().into_owned();
        self.folder.write(
            name,
            &format!("#!/bin/sh\necho {name} >> '{marker}'\ncat\n"),
        );
        let at = self.at(name);
        fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        at.to_string_lossy().into_owned()
    }

    fn everything(&self) {
        let (programs, tree) = (&self.programs, &self.tree());
        let before = rewind::snapshot(programs, tree, &self.named("one")).unwrap();
        self.folder.write("data/tasks/t/api/a.ts", "two\n");
        self.folder.write("data/tasks/t/api/new.ts", "new\n");
        let shown = git::changes(programs, tree, ("origin/main", ""));
        assert!(shown.contains("+two") && shown.contains("+new"), "{shown}");
        assert!(git::files(programs, tree).contains(&"new.ts".to_string()));
        assert!(!syncing::unresolved(programs, tree));
        syncing::fetch(programs, tree, "main").unwrap();
        let since = rewind::since(programs, tree, (&before, &self.named("two"))).unwrap();
        assert!(since.len() >= 2, "{since:?}");
        assert!(git::dirty(programs, tree));
        git::commit_all(programs, tree, "feat: ship").unwrap();
        assert!(!git::dirty(programs, tree));
        assert_eq!(git::ahead(programs, tree, "origin/main"), 1);
        git::push(programs, tree, "task/t-1-ship").unwrap();
        let head = syncing::head(programs, tree);
        assert_eq!(
            self.raw(&self.at("origin"), &["rev-parse", "task/t-1-ship"]),
            head
        );
        self.folder.write("data/tasks/t/api/a.ts", "three\n");
        rewind::rewind(
            programs,
            tree,
            ((&before, &self.named("three")), &HashSet::new()),
        )
        .unwrap();
        assert_eq!(self.folder.read("data/tasks/t/api/a.ts"), "one\n");
    }

    fn named(&self, name: &str) -> String {
        let own = self.folder.0.file_name().unwrap().to_string_lossy();
        format!("{own}-{name}")
    }

    fn untouched(&self) {
        assert_eq!(self.folder.read("ran"), "");
        assert_eq!(self.folder.read("victim"), VICTIM);
    }
}

#[test]
fn the_board_s_git_leaves_the_task_s_own_git_ready_to_go_on() {
    let bench = Bench::new("apart-plain");
    let tree = bench.tree();
    bench.folder.write("data/tasks/t/api/a.ts", "two\n");
    git::commit_all(&bench.programs, &tree, "feat: two").unwrap();
    assert_eq!(bench.raw(&tree, &["status", "--porcelain"]), "");
    assert_eq!(bench.raw(&tree, &["log", "-1", "--format=%s"]), "feat: two");
    bench.raw(&tree, &["checkout", "-q", "--detach"]);
    bench.folder.write("data/tasks/t/api/a.ts", "three\n");
    git::commit_all(&bench.programs, &tree, "feat: three").unwrap();
    assert_eq!(
        bench.raw(&tree, &["log", "-1", "--format=%s"]),
        "feat: three"
    );
    assert_eq!(bench.raw(&tree, &["status", "--porcelain"]), "");
}

#[test]
fn a_merge_the_agent_left_open_is_closed_with_both_its_parents() {
    let bench = Bench::new("apart-merge");
    let tree = bench.tree();
    bench.folder.write("repo/a.ts", "theirs\n");
    bench.raw(&bench.repo(), &["commit", "-qam", "theirs"]);
    bench.folder.write("data/tasks/t/api/a.ts", "ours\n");
    bench.raw(&tree, &["commit", "-qam", "ours"]);
    let _ = bench
        .programs
        .command("git")
        .args(["merge", "-q", "main"])
        .current_dir(&tree)
        .output();
    assert!(bench.admin().join("MERGE_HEAD").exists());
    assert!(syncing::unresolved(&bench.programs, &tree));
    bench.folder.write("data/tasks/t/api/a.ts", "both\n");
    bench.raw(&tree, &["add", "a.ts"]);
    git::commit_all(&bench.programs, &tree, "fix: merge").unwrap();
    let parents = bench.raw(&tree, &["log", "-1", "--format=%P"]);
    assert_eq!(parents.split(' ').count(), 2, "{parents}");
    assert!(!bench.admin().join("MERGE_HEAD").exists());
}

#[test]
fn no_hook_the_repository_or_the_task_brings_runs_outside() {
    let bench = Bench::new("apart-hooks");
    let hooks = [
        "pre-commit",
        "commit-msg",
        "prepare-commit-msg",
        "post-commit",
        "pre-push",
        "post-checkout",
        "reference-transaction",
        "post-index-change",
    ];
    for name in hooks {
        bench.script(&format!("data/tasks/t/api/.githooks/{name}"));
        bench.script(&format!("repo/.git/hooks/{name}"));
    }
    bench.everything();
    bench.untouched();
    bench.raw(&bench.repo(), &["config", "core.hooksPath", ".githooks"]);
    let _ = fs::remove_file(bench.at("ran"));
    bench.folder.write("data/tasks/t/api/a.ts", "again\n");
    git::commit_all(&bench.programs, &bench.tree(), "feat: again").unwrap();
    git::push(&bench.programs, &bench.tree(), "task/t-1-ship").unwrap();
    let (named, next) = (("T-2", "Next"), bench.at("data/tasks/u/api"));
    git::worktree(&bench.programs, &bench.repo(), named, &next).unwrap();
    bench.untouched();
    bench.raw(
        &bench.tree(),
        &["commit", "-q", "--allow-empty", "-m", "raw"],
    );
    assert!(bench.folder.read("ran").contains("pre-commit"));
}

#[test]
fn a_repository_planted_inside_the_worktree_runs_nothing_outside() {
    let bench = Bench::new("apart-nested");
    let (tree, monitor) = (bench.tree(), bench.script("monitor"));
    let nested = tree.join("sub");
    repository(&nested);
    bench.raw(&tree, &["add", "sub"]);
    bench.folder.write(
        "data/tasks/t/api/.gitmodules",
        "[submodule \"sub\"]\n\tpath = sub\n\turl = ./sub\n\tignore = none\n",
    );
    bench.raw(&tree, &["add", ".gitmodules"]);
    bench.raw(&tree, &["commit", "-qm", "sub"]);
    bench.raw(&nested, &["config", "core.fsmonitor", &monitor]);
    bench.raw(&nested, &["config", "diff.external", &monitor]);
    fs::write(nested.join("a.ts"), "dirty\n").unwrap();
    let _ = fs::remove_file(bench.at("ran"));
    let (programs, before) = (&bench.programs, bench.named("one"));
    let taken = rewind::snapshot(programs, &tree, &before).unwrap();
    bench.folder.write("data/tasks/t/api/a.ts", "two\n");
    assert!(git::changes(programs, &tree, ("origin/main", "")).contains("+two"));
    git::files(programs, &tree);
    syncing::unresolved(programs, &tree);
    assert!(git::dirty(programs, &tree));
    rewind::since(programs, &tree, (&taken, &bench.named("two"))).unwrap();
    git::commit_all(programs, &tree, "feat: two").unwrap();
    assert!(!git::dirty(programs, &tree));
    git::push(programs, &tree, "task/t-1-ship").unwrap();
    rewind::rewind(
        programs,
        &tree,
        ((&taken, &bench.named("three")), &HashSet::new()),
    )
    .unwrap();
    bench.untouched();
    bench.raw(&tree, &["status"]);
    assert!(bench.folder.read("ran").contains("monitor"));
    fs::remove_file(bench.at("ran")).unwrap();
    git::drop_worktree(programs, &bench.repo(), &tree.to_string_lossy());
    bench.untouched();
}

#[test]
fn a_filter_that_lives_in_the_task_is_not_run_outside() {
    let bench = Bench::new("apart-filters");
    bench.script("data/tasks/t/api/clean.sh");
    let repo = bench.repo();
    for name in ["clean", "smudge", "process"] {
        bench.raw(
            &repo,
            &["config", &format!("filter.own.{name}"), "./clean.sh"],
        );
    }
    bench.raw(&repo, &["config", "filter.own.required", "true"]);
    bench.raw(&repo, &["config", "diff.own.textconv", "./clean.sh"]);
    bench.raw(&repo, &["config", "diff.own.command", "./clean.sh"]);
    bench
        .folder
        .write("data/tasks/t/api/.gitattributes", "* filter=own diff=own\n");
    bench.everything();
    bench.untouched();
    bench.folder.write("data/tasks/t/api/a.ts", "raw\n");
    bench.tried(&["add", "a.ts"]);
    assert!(bench.folder.read("ran").contains("clean.sh"));
}

#[test]
fn a_link_left_where_git_writes_leads_no_write_outside() {
    let bench = Bench::new("apart-links");
    let (admin, victim) = (bench.admin(), bench.at("victim"));
    for name in [
        "COMMIT_EDITMSG",
        "FETCH_HEAD",
        "ORIG_HEAD",
        "MERGE_MSG",
        "logs",
    ] {
        let _ = fs::remove_dir_all(admin.join(name));
        let _ = fs::remove_file(admin.join(name));
        symlink(&victim, admin.join(name)).unwrap();
    }
    let log = bench.at("repo/.git/logs/refs/heads/task/t-1-ship");
    let _ = fs::remove_file(&log);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    symlink(&victim, &log).unwrap();
    bench.everything();
    bench.untouched();
    bench.tried(&["commit", "-q", "--allow-empty", "-m", "raw"]);
    assert_ne!(bench.folder.read("victim"), VICTIM);
    bench.folder.write("victim", VICTIM);
    let index = admin.join("index");
    fs::remove_file(&index).unwrap();
    symlink(&victim, &index).unwrap();
    bench.folder.write("data/tasks/t/api/a.ts", "four\n");
    let _ = git::commit_all(&bench.programs, &bench.tree(), "feat: four");
    bench.untouched();
}

#[test]
fn git_runs_in_no_folder_that_is_not_the_worktree_the_task_was_given() {
    let bench = Bench::new("apart-swapped");
    let (tree, monitor) = (bench.tree(), bench.script("monitor"));
    let pointer = tree.join(".git");
    fs::remove_file(&pointer).unwrap();
    let refused = || {
        let (programs, tree) = (&bench.programs, &bench.tree());
        assert!(Apart::open(programs, tree).is_err());
        assert_eq!(git::changes(programs, tree, ("main", "")), "");
        assert!(git::commit_all(programs, tree, "feat: x").is_err());
        assert!(git::push(programs, tree, "main").is_err());
        bench.untouched();
    };
    refused();
    bench.raw(&tree, &["init", "-q"]);
    bench.raw(&tree, &["config", "core.fsmonitor", &monitor]);
    refused();
    fs::rename(&pointer, bench.at("data/tasks/t/own")).unwrap();
    fs::write(&pointer, "gitdir: ../own\n").unwrap();
    refused();
    fs::remove_file(&pointer).unwrap();
    symlink(bench.at("data/tasks/t/own"), &pointer).unwrap();
    refused();
}

#[test]
fn the_head_a_task_leaves_is_read_only_as_a_branch_or_a_commit() {
    let bench = Bench::new("apart-head");
    let head = bench.admin().join("HEAD");
    for planted in ["ref: ../../victim\n", "ref: refs/heads/\n", "nothing", ""] {
        fs::write(&head, planted).unwrap();
        assert!(
            Apart::open(&bench.programs, &bench.tree()).is_err(),
            "{planted}"
        );
    }
    let main = git(&bench.programs, &bench.repo(), &["rev-parse", "main"]).unwrap();
    fs::write(&head, main).unwrap();
    assert!(Apart::open(&bench.programs, &bench.tree()).is_ok());
}
