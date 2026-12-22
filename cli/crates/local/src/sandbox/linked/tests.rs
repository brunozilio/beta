use crate::sandbox::network::Network;
use crate::sandbox::{Sandbox, Settings};
use crate::shell::Shell;
use sdk::ports::Shell as _;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use toolbox::worktree::linked;

const IMAGE: &str = "buildpack-deps:stable";

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let gone = |_: &u32| fs::remove_dir_all(&self.0).is_ok();
        let _ = (0..20).find(|each| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            gone(each)
        });
    }
}

fn git(folder: &Path, arguments: &[&str]) -> String {
    let ran = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(arguments)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(folder)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(ran.status.success(), "{arguments:?}: {said}");
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

impl Home {
    fn new(name: &str) -> Home {
        let base = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let folder = format!(
            "{base}/.cache/sandbox-tests/task-{name}-{}",
            std::process::id()
        );
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(format!("{folder}/board/tasks")).unwrap();
        fs::write(format!("{folder}/grants.json"), "secret").unwrap();
        let home = Home(fs::canonicalize(&folder).unwrap());
        for repo in ["api", "web"] {
            let at = home.0.join("repos").join(repo);
            fs::create_dir_all(&at).unwrap();
            fs::write(at.join("a.ts"), "one\n").unwrap();
            git(&at, &["init", "-q", "-b", "main"]);
            git(&at, &["add", "a.ts"]);
            git(&at, &["commit", "-q", "-m", "start"]);
        }
        home
    }

    fn at(&self, path: &str) -> String {
        self.0.join(path).to_string_lossy().into_owned()
    }

    fn task(&self, name: &str) -> String {
        let task = self.at(&format!("board/tasks/{name}"));
        fs::create_dir_all(&task).unwrap();
        for repo in ["api", "web"] {
            let tree = format!("{task}/{repo}");
            let from = self.0.join("repos").join(repo);
            git(&from, &["worktree", "add", "-q", "-b", name, &tree]);
        }
        task
    }

    fn sandbox(&self, root: &str) -> Sandbox {
        let settings = Settings {
            runtime: "docker".to_string(),
            image: IMAGE.to_string(),
            network: Network::Off,
            memory: String::new(),
            cpus: String::new(),
            mounts: Vec::new(),
            variables: ["AUTHOR_NAME", "AUTHOR_EMAIL", "COMMITTER_NAME"]
                .iter()
                .chain(&["COMMITTER_EMAIL"])
                .map(|name| (format!("GIT_{name}"), "t@t".to_string()))
                .collect(),
        };
        Sandbox::new(settings, root).hiding(&self.at(""))
    }

    fn mounts(&self, root: &str) -> Vec<String> {
        self.sandbox(root).mounted().unwrap().0
    }
}

fn write(path: &str) -> String {
    format!("type=bind,source={path},target={path}")
}

fn read(path: &str) -> String {
    format!("{},readonly", write(path))
}

#[test]
fn a_task_folder_brings_itself_and_only_the_git_folders_of_its_own_worktrees() {
    let home = Home::new("own");
    let (task, _) = (home.task("a"), home.task("b"));
    let mounts = home.mounts(&task);
    let mut wanted = vec![write(&task)];
    for repo in ["api", "web"] {
        let common = home.at(&format!("repos/{repo}/.git"));
        let admins = fs::read_dir(format!("{common}/worktrees")).unwrap();
        let mut admins = admins.map(|each| each.unwrap().path());
        let back = format!("{task}/{repo}/.git");
        let admin = admins
            .find(|admin| {
                let named = fs::read_to_string(admin.join("gitdir")).unwrap();
                named.trim() == back
            })
            .unwrap();
        let admin = admin.to_string_lossy();
        wanted.extend([write(&format!("{task}/{repo}")), read(&back)]);
        wanted.push(format!("type=tmpfs,target={common}"));
        wanted.push(format!(
            "type=bind,source={common},target={common}/live,readonly"
        ));
        let logs = home.at(&format!("board/logs/a/{repo}"));
        wanted.push(format!("type=bind,source={logs},target={common}/logs"));
        for name in ["objects", "refs"] {
            wanted.push(write(&format!("{common}/{name}")));
        }
        wanted.push(read(&format!("{common}/objects/info")));
        wanted.push(write(&admin));
        for name in ["commondir", "gitdir", "config.worktree"] {
            wanted.push(read(&format!("{admin}/{name}")));
        }
    }
    assert_eq!(mounts, wanted);
}

#[test]
fn everything_else_in_the_home_is_still_refused_as_a_workspace() {
    let home = Home::new("else");
    home.task("a");
    for other in [
        "remote",
        "accounts/x",
        "board/tasks-x",
        "other/board/tasks/a",
    ] {
        fs::create_dir_all(home.at(other)).unwrap();
    }
    symlink(home.at("remote"), home.at("board/tasks/link")).unwrap();
    for root in [
        "",
        "board",
        "board/tasks",
        "board/tasks/a/..",
        "board/tasks/link",
        "board/tasks-x",
        "other/board/tasks/a",
        "remote",
        "accounts/x",
        "repos/api",
    ] {
        let refused = home.sandbox(&home.at(root)).mounted();
        assert!(
            refused.is_err_and(|reason| reason.contains("project folder")),
            "{root}"
        );
    }
}

#[test]
fn a_task_opens_whichever_way_the_home_is_spelled() {
    let home = Home::new("spelled");
    let task = home.task("a");
    let link = format!("{}-link", home.at("").trim_end_matches('/'));
    let _ = fs::remove_file(&link);
    symlink(&home.0, &link).unwrap();
    let with = |root: &str| home.sandbox(root).hiding(&link).mounted();
    let only = Sandbox::new(home.sandbox(&task).settings, &task).hiding(&link);
    assert!(with(&task).is_ok() && only.mounted().is_ok());
    assert!(with(&home.at("remote")).is_err());
    assert!(with(&format!("{link}/board/tasks/a")).is_err());
    fs::remove_file(&link).unwrap();
}

#[test]
fn a_worktree_forged_in_a_task_folder_brings_no_other_repository() {
    let home = Home::new("forged");
    let (task, other) = (home.task("a"), home.task("b"));
    let secret = home.at("repos/secret");
    fs::create_dir_all(&secret).unwrap();
    git(Path::new(&secret), &["init", "-q"]);
    fs::create_dir_all(format!("{secret}/.git/worktrees")).unwrap();
    let fake = format!("{task}/fake/worktrees/x");
    fs::create_dir_all(&fake).unwrap();
    for name in ["climbs", "plain", "copied"] {
        fs::create_dir(format!("{task}/{name}")).unwrap();
    }
    fs::write(format!("{fake}/gitdir"), format!("{task}/climbs/.git")).unwrap();
    let climbs =
        format!("gitdir: {secret}/.git/worktrees/../../../../board/tasks/a/fake/worktrees/x");
    fs::write(format!("{task}/climbs/.git"), climbs).unwrap();
    let plain = format!("gitdir: {secret}/.git/worktrees/x");
    fs::write(format!("{task}/plain/.git"), plain).unwrap();
    symlink(format!("{other}/api"), format!("{task}/linked")).unwrap();
    symlink(format!("{other}/api/.git"), format!("{task}/copied/.git")).unwrap();
    assert!(linked(Path::new(&format!("{other}/api"))).is_some());
    for name in ["climbs", "plain", "copied"] {
        assert!(linked(&Path::new(&task).join(name)).is_none(), "{name}");
    }
    let line = home.mounts(&task).join(" ");
    assert!(line.contains(&home.at("repos/web/.git")), "{line}");
    assert!(!line.contains("secret") && !line.contains("tasks/b"));
    assert!(!line.contains(&format!("{task}/linked")), "{line}");
}

fn ready() -> bool {
    Command::new("docker")
        .args(["image", "inspect", IMAGE])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn confined(home: &Home, task: &str) -> impl Fn(&str) -> (i32, String) {
    let shell = Shell::new(Vec::new()).confined(home.sandbox(task));
    let task = task.to_string();
    move |command| {
        let output = shell.run(command, &task, 60_000).unwrap();
        (output.status, output.text.trim().to_string())
    }
}

#[test]
fn git_works_inside_for_each_worktree_of_a_task_and_is_seen_outside() {
    if !ready() {
        return;
    }
    let home = Home::new("inside");
    let (task, api) = (home.task("a"), home.0.join("repos/api"));
    git(&api, &["branch", "packed"]);
    git(&api, &["pack-refs", "--all"]);
    let ran = confined(&home, &task);
    for repo in ["api", "web"] {
        for step in [
            "echo two > a.ts && git add a.ts && git commit -q -m two",
            "echo b > b.ts && git add b.ts && git commit -q -m three && git rebase -q -f HEAD~1",
            "git checkout -q -b side HEAD~1 && git checkout -q a && git branch -q -D side",
            "git reset -q --hard HEAD~1 && git cherry-pick ORIG_HEAD > /dev/null",
            "echo x > a.ts && git stash -q && git status --porcelain",
        ] {
            assert_eq!(
                ran(&format!("cd {repo} && {step}")),
                (0, String::new()),
                "{step}"
            );
        }
        let tree = PathBuf::from(format!("{task}/{repo}"));
        assert_eq!(git(&tree, &["log", "-1", "--format=%s"]), "three");
        assert_eq!(git(&tree, &["status", "--porcelain"]), "");
    }
    let refs = ["for-each-ref", "--format=%(refname) %(objectname)"];
    let inside = || ran(&format!("cd api && git {} '{}'", refs[0], refs[1])).1;
    assert!(inside().contains("refs/heads/packed"));
    assert_ne!(ran("cd api && git pack-refs --all").0, 0);
    assert_ne!(ran("cd api && git gc -q").0, 0);
    assert_eq!(git(&api, &refs), inside());
    git(&api, &["pack-refs", "--all"]);
    git(&api, &["config", "later.key", "seen"]);
    assert_eq!(git(&api, &refs), inside());
    assert_eq!(ran("cd api && git config later.key").1, "seen");
    assert_eq!(ran("cd api && git log -1 --format=%s").1, "three");
}

#[test]
fn a_task_s_commands_reach_nothing_else_and_plant_nothing_git_runs_outside() {
    if !ready() {
        return;
    }
    let home = Home::new("planted");
    let (task, _) = (home.task("a"), home.task("b"));
    let ran = confined(&home, &task);
    let common = home.at("repos/api/.git");
    let before = |name: &str| fs::read_to_string(format!("{common}/{name}")).unwrap();
    let config = before("config");
    let admin = "$(git -C api rev-parse --absolute-git-dir)";
    for refused in [
        format!("cat {}", home.at("grants.json")),
        format!("ls {}", home.at("board/tasks/b")),
        format!("ls {}", home.at("repos/api/a.ts")),
        format!("echo x > {common}/hooks/post-commit"),
        format!("echo x >> {common}/live/config"),
        format!("mv {common}/live {common}/old"),
        format!("echo x > {admin}/commondir"),
        format!("rm {admin}/commondir"),
        format!("echo x > {admin}/config.worktree"),
        format!("mv {admin} {common}/moved"),
        format!("mkdir {common}/worktrees/more"),
        format!("echo x > {common}/objects/info/alternates"),
        "echo x > api/.git".to_string(),
        "rm api/.git".to_string(),
        "mv api moved".to_string(),
    ] {
        assert_ne!(ran(&refused).0, 0, "{refused}");
    }
    ran("cd api && git config core.fsmonitor /tmp/x");
    ran(&format!(
        "cd {common} && rm -f hooks config && mkdir hooks && echo .. > commondir && echo x > config.worktree"
    ));
    let board = home.at("board");
    ran(&format!("mkdir -p {board} && echo x > {board}/lost"));
    assert_eq!(before("config"), config);
    for planted in ["commondir", "config.worktree", "live", "hooks/post-commit"] {
        assert!(!Path::new(&common).join(planted).exists(), "{planted}");
    }
    assert!(!home.0.join("board/lost").exists());
    let plan = "mkdir -p .agents/plans && echo x > .agents/plans/x.md";
    assert_eq!(ran(plan).0, 0);
    assert!(Path::new(&format!("{task}/.agents/plans/x.md")).is_file());
}
