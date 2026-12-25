use super::brought;
use crate::laying::{Listed, Place, meta, shown};
use crate::testing::{Folder, git, task};
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

struct Case {
    folder: Folder,
    place: Place,
    files: Listed,
}

impl Case {
    fn new(name: &str) -> Case {
        let folder = Folder::new(name);
        let place = Place::of(&task(&folder), Vec::new());
        let files = place.listed().unwrap();
        Case {
            folder,
            place,
            files,
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.0.join(name)
    }

    fn stage(&self, path: &Path, text: &str) {
        let rest = path.strip_prefix("/").unwrap();
        self.folder.write(&format!("staged/{}", shown(rest)), text);
    }

    fn bring(&mut self, gone: &[PathBuf]) {
        let gone: Vec<String> = gone.iter().map(|each| shown(each)).collect();
        let staged = self.at("staged");
        brought(&self.place, &staged, (&mut self.files, &gone.join("\n")));
    }
}

#[test]
fn what_a_command_wrote_changed_and_removed_comes_back() {
    let mut case = Case::new("comes");
    let (old, new) = (case.at("task/repo/a.txt"), case.at("task/repo/src/n.txt"));
    let object = case.at("repo/.git/objects/ab/cdef");
    case.stage(&new, "new");
    case.stage(&object, "object");
    case.bring(std::slice::from_ref(&old));
    assert_eq!(fs::read_to_string(&new).unwrap(), "new");
    assert_eq!(fs::read_to_string(&object).unwrap(), "object");
    assert!(!old.exists());
    assert!(case.files.contains_key(&shown(&new)) && !case.files.contains_key(&shown(&old)));
}

#[test]
fn a_file_changed_here_meanwhile_is_kept() {
    let mut case = Case::new("meanwhile");
    let file = case.at("task/repo/a.txt");
    fs::write(&file, "edited on the server\n").unwrap();
    case.stage(&file, "worker");
    case.bring(std::slice::from_ref(&file));
    assert_eq!(fs::read_to_string(&file).unwrap(), "edited on the server\n");
}

#[test]
fn a_worker_writes_nowhere_but_in_the_task_and_never_what_git_would_run() {
    let mut case = Case::new("guarded");
    let odd = [
        "outside.txt",
        "repo/a.txt",
        "task/repo/.git",
        "task/repo/sub/.git/config",
        "repo/.git/config",
        "repo/.git/hooks/post-commit",
        "repo/.git/objects/info/alternates",
        "repo/.git/worktrees/repo/gitdir",
        "repo/.git/worktrees/repo/config.worktree",
    ];
    let read = |case: &Case| odd.map(|name| fs::read_to_string(case.at(name)).ok());
    let before = read(&case);
    for name in odd {
        case.stage(&case.at(name), "taken");
    }
    let gone = odd.map(|name| case.at(name));
    case.bring(&gone);
    assert_eq!(read(&case), before);
}

#[test]
fn a_link_in_the_way_leads_no_write_out_of_the_task() {
    let mut case = Case::new("links");
    let away = case.at("away");
    fs::create_dir_all(&away).unwrap();
    symlink(&away, case.at("task/repo/out")).unwrap();
    case.stage(&case.at("task/repo/out/x"), "taken");
    case.bring(&[]);
    assert!(!away.join("x").exists());
}

fn asked(folder: &Path, words: &[&str]) -> String {
    let mut command = Command::new("git");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        command.env_remove(name);
    }
    let ran = command.args(words).current_dir(folder).output().unwrap();
    String::from_utf8(ran.stdout).unwrap()
}

impl Case {
    fn stage_an_index_of_another_machine(&mut self) -> PathBuf {
        let index = self.at("repo/.git/worktrees/repo/index");
        let file = self.at("task/repo/a.txt");
        let text = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        fs::write(&file, text).unwrap();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        let opened = File::options().write(true).open(&file).unwrap();
        opened.set_modified(old).unwrap();
        let staged = self.at("staged").join(index.strip_prefix("/").unwrap());
        fs::create_dir_all(staged.parent().unwrap()).unwrap();
        fs::copy(&index, &staged).unwrap();
        index
    }
}

#[test]
fn an_index_brought_back_knows_the_files_of_this_machine() {
    let mut case = Case::new("index");
    let index = case.stage_an_index_of_another_machine();
    let tree = case.at("task/repo");
    let doubted = ["diff-files", "--name-only"];
    assert_eq!(asked(&tree, &doubted), "a.txt\n");
    case.bring(&[]);
    assert_eq!(asked(&tree, &doubted), "");
    assert_eq!(case.files.get(&shown(&index)), meta(&index).as_ref());
}

#[test]
fn an_index_brought_back_runs_no_filter_of_the_repository() {
    let mut case = Case::new("filter");
    let tree = case.at("task/repo");
    let ran = case.at("ran");
    let clean = format!("touch '{}' && cat", ran.display());
    git(&case.at("repo"), &["config", "filter.own.clean", &clean]);
    git(&case.at("repo"), &["config", "filter.own.required", "true"]);
    fs::write(tree.join(".gitattributes"), "*.txt filter=own\n").unwrap();
    case.stage_an_index_of_another_machine();
    case.bring(&[]);
    assert!(!ran.exists());
    assert_eq!(asked(&tree, &["diff-files", "--name-only"]), "");
}
