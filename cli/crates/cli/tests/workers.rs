#![cfg(test)]

use httpd::{Handler, Server};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use worker::Hub;
use worker::program::{Access, Worker};

const IMAGE: &str = "buildpack-deps:stable";
const MERGED: &str = "exec 2>&1; eval \"$1\"";
const PATIENCE: Duration = Duration::from_secs(60);

struct Open;

impl Access for Open {
    fn token(&self) -> Result<String, String> {
        Ok("token".to_string())
    }

    fn renewed(&self, _: &str) -> Result<String, String> {
        Err("no more".to_string())
    }
}

struct Task {
    home: PathBuf,
    root: PathBuf,
    tree: PathBuf,
    name: String,
    hub: Hub,
    _server: Server,
}

fn ran(folder: &Path, line: &[&str]) -> Output {
    let mut command = Command::new(line[0]);
    let kept = std::env::vars().filter(|(name, _)| name.starts_with("GIT_"));
    for (name, _) in kept {
        command.env_remove(name);
    }
    let output = command
        .args(&line[1..])
        .current_dir(folder)
        .stdin(Stdio::null())
        .output();
    output.unwrap()
}

fn git(folder: &Path, words: &[&str]) {
    let who = ["git", "-c", "user.name=t", "-c", "user.email=t@t"];
    let done = ran(folder, &[&who, words].concat());
    assert!(done.status.success(), "{done:?}");
}

fn contained() -> bool {
    let found = Command::new("docker")
        .args(["image", "inspect", IMAGE])
        .output();
    let there = found.is_ok_and(|found| found.status.success());
    if !there {
        eprintln!("skipped: this needs Docker with the image {IMAGE}");
    }
    there
}

fn served(hub: &Hub) -> Server {
    let hub = hub.clone();
    let handler: Handler = Arc::new(move |request, responder| {
        let what = request.path.trim_start_matches("/api/worker/").to_string();
        let given = |name: &str| {
            let mut pairs = request
                .query
                .split('&')
                .filter_map(|each| each.split_once('='));
            let found = pairs.find(|(each, _)| *each == name);
            found.map_or("", |(_, value)| value).to_string()
        };
        let asked = match what == "out" {
            true => format!(r#"{{"run":"{}","from":{}}}"#, given("run"), given("from")),
            false => String::from_utf8_lossy(&request.body).into_owned(),
        };
        let asked = json::parse(&asked).unwrap_or(Value::Null);
        let (status, told) = hub.answer(&what, ("link", &asked), &request.body);
        responder.send(status, &[], told.to_json().as_bytes())
    });
    httpd::serve("127.0.0.1:0", 16, handler).unwrap()
}

impl Task {
    fn new(name: &str) -> Task {
        let name = format!("{name}-{}", std::process::id());
        let at = std::env::temp_dir().join(&name);
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        let at = at.canonicalize().unwrap();
        let (home, repo) = (at.join("home"), at.join("repo"));
        fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join("a.txt"), "one\n").unwrap();
        fs::write(repo.join(".gitignore"), "target/\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "start"]);
        let root = home.join("board/tasks").join(&name);
        fs::create_dir_all(&root).unwrap();
        let tree = root.join("repo");
        let words = ["worktree", "add", "-q", "-b", "task"];
        git(&repo, &[&words[..], &[&tree.to_string_lossy()]].concat());
        let hub = Hub::default();
        worker::relay::listen(&hub, &home).unwrap();
        let server = served(&hub);
        let works = Worker {
            address: format!("http://127.0.0.1:{}", server.port),
            id: name.clone(),
            name: "Test".to_string(),
            runtime: "docker".to_string(),
            access: Arc::new(Open),
            noted: |_| {},
        };
        thread::spawn(move || works.work());
        let since = Instant::now();
        while hub.online().is_empty() {
            assert!(since.elapsed() < PATIENCE, "the worker did not connect");
            thread::sleep(Duration::from_millis(50));
        }
        Task {
            home,
            root,
            tree,
            name,
            hub,
            _server: server,
        }
    }

    fn line(&self, command: &str) -> Command {
        let mut line = Command::new(env!("CARGO_BIN_EXE_program"));
        line.args(["worker", "run", &self.name, "Test"])
            .args([&self.root, &self.tree])
            .args([IMAGE, MERGED, command])
            .env(sys::brand::variable("HOME"), &self.home)
            .env(toolbox::tasks::variable(), &self.name)
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        line
    }

    fn run(&self, command: &str) -> (i32, String) {
        let done = self.line(command).output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned();
        (done.status.code().unwrap(), said)
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        self.hub.dismiss(&self.name);
        let label = format!("label={}.worker.{}", sys::brand::name(), self.name);
        let since = Instant::now();
        let left = || {
            let listed = ["docker", "volume", "ls", "-q", "--filter", &label];
            !ran(Path::new("/"), &listed).stdout.is_empty()
        };
        while left() && since.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(100));
        }
        let _ = fs::remove_dir_all(self.home.parent().unwrap());
    }
}

#[test]
fn a_command_runs_in_the_worker_s_container_and_its_files_go_and_come_back() {
    if !contained() {
        return;
    }
    let task = Task::new("worker-round");
    let (status, said) = task.run("cat a.txt; echo two >> a.txt; mkdir target src; echo x > target/big; echo n > src/n.txt; git add -A; git -c user.name=a -c user.email=a@a commit -qm made; exit 3");
    assert_eq!((status, said.as_str()), (3, "one\n"));
    let read = |name: &str| fs::read_to_string(task.tree.join(name));
    assert_eq!(read("a.txt").unwrap(), "one\ntwo\n");
    assert_eq!(read("src/n.txt").unwrap(), "n\n");
    assert!(read("target/big").is_err());
    let log = ran(&task.tree, &["git", "log", "--format=%s"]).stdout;
    assert_eq!(log, b"made\nstart\n");
    fs::remove_file(task.tree.join("src/n.txt")).unwrap();
    fs::write(task.tree.join("a.txt"), "server\n").unwrap();
    let (_, said) = task.run("cat a.txt target/big; ls src");
    assert_eq!(said, "server\nx\n");
}

#[test]
fn a_command_that_is_stopped_ends_in_the_container_and_a_lost_worker_says_so() {
    if !contained() {
        return;
    }
    let task = Task::new("worker-stops");
    let mut long = task.line("sleep 7654").spawn().unwrap();
    let runs = || {
        let container = format!("{}-{}-work", sys::brand::name(), task.name);
        let listed = ran(&task.root, &["docker", "exec", &container, "ps", "ax"]);
        String::from_utf8_lossy(&listed.stdout).contains("sleep 7654")
    };
    let until = |wanted: bool| {
        let since = Instant::now();
        while runs() != wanted {
            assert!(since.elapsed() < PATIENCE, "still {}", !wanted);
            thread::sleep(Duration::from_millis(100));
        }
    };
    until(true);
    long.kill().unwrap();
    long.wait().unwrap();
    until(false);
    let lost = task.line("echo half > half.txt; sleep 60").spawn().unwrap();
    thread::sleep(Duration::from_secs(2));
    task.hub.dismiss(&task.name);
    let done = lost.wait_with_output().unwrap();
    assert_eq!(done.status.code(), Some(1));
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(said.contains("The connection to Test"), "{said}");
    assert!(!task.tree.join("half.txt").exists());
}
