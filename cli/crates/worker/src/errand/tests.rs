use super::{Errand, Stop, last};
use crate::bridge::bridged;
use crate::hub::Hub;
use crate::laying::Place;
use crate::laying::kept::Shelf;
use crate::program::{Access, Worker};
use crate::relay::listen;
use crate::spec::Spec;
use crate::spec::tests::spec;
use crate::testing::{Folder, program, task};
use local::capture::Shot;
use local::sandbox::Posture;
use local::timing::BEGINS;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn a_command_whose_worker_is_gone_fails_and_the_next_one_sends_everything_again() {
    let folder = Folder::new("errand");
    let errand = Errand {
        home: folder.0.join("home"),
        worker: "w".to_string(),
        name: "Mac".to_string(),
        root: task(&folder),
        brought: Vec::new(),
        spec: spec(),
    };
    let kept = folder.write("home/board/placed/t-1.w", "g 0\n");
    assert_eq!(errand.run(), 1);
    assert!(!kept.exists());
}

#[test]
fn a_failure_says_the_last_line_the_worker_printed() {
    assert_eq!(last(b"one\ntar: no space left\n\n"), "tar: no space left");
    assert_eq!(last(b""), "it said nothing");
}

struct Open;

impl Access for Open {
    fn token(&self) -> Result<String, String> {
        Ok("t".to_string())
    }

    fn renewed(&self, _refused: &str) -> Result<String, String> {
        Ok("t".to_string())
    }
}

fn said(stop: Stop) -> String {
    match stop {
        Stop::Failed(why) => why,
        Stop::Lost => "lost".to_string(),
    }
}

fn connected(
    hub: &Hub,
    home: &Folder,
    (id, runtime): (&str, &str),
) -> thread::JoinHandle<Result<(), String>> {
    listen(hub, &home.0).unwrap();
    let worker = Worker {
        address: bridged(hub).unwrap(),
        id: id.to_string(),
        name: "Mac".to_string(),
        runtime: runtime.to_string(),
        access: Arc::new(Open),
        noted: |_| {},
    };
    let working = thread::spawn(move || worker.work());
    let since = Instant::now();
    while hub.online().is_empty() {
        assert!(since.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(50));
    }
    working
}

struct Bench<'a> {
    home: &'a Folder,
    root: PathBuf,
    id: String,
    image: String,
}

impl Bench<'_> {
    fn asked(&self, posture: Posture, command: &str) -> Errand {
        let owner = fs::metadata(&self.root).unwrap();
        Errand {
            home: self.home.0.clone(),
            worker: self.id.clone(),
            name: "Mac".to_string(),
            root: self.root.clone(),
            brought: Vec::new(),
            spec: Spec {
                task: self.id.clone(),
                image: self.image.clone(),
                user: format!("{}:{}", owner.uid(), owner.gid()),
                folder: self.root.to_string_lossy().into_owned(),
                script: "eval \"$1\"".to_string(),
                command: command.to_string(),
                posture,
                ..Spec::default()
            },
        }
    }

    fn ran(&self, posture: Posture, command: &str) -> Result<i32, String> {
        self.asked(posture, command).done(&|_| {}).map_err(said)
    }

    fn draft(&self, command: &str) -> Result<i32, String> {
        self.ran(Posture::Draft, command)
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap_or_default()
    }

    fn writes_only_the_prototype(&self) {
        assert_ne!(self.draft("echo no > repo/a.txt"), Ok(0));
        assert_eq!(self.text("repo/a.txt"), "one\n");
        let made = "cd .agents/prototype && mkdir -p node_modules && echo big > node_modules/x && echo new > new.js";
        assert_eq!(self.draft(made), Ok(0));
        assert_eq!(self.text(".agents/prototype/new.js"), "new\n");
        assert_eq!(self.text(".agents/prototype/node_modules/x"), "");
        let kept = self.draft("test -f .agents/prototype/node_modules/x");
        assert_eq!(kept, Ok(0));
        assert_eq!(self.ran(Posture::Open, "echo two > repo/b.txt"), Ok(0));
        let frozen = self.ran(Posture::Frozen, "echo no > .agents/prototype/no");
        assert_ne!(frozen, Ok(0));
    }

    fn brings_back_what_git_tracks_though_ignored(&self) {
        let forced =
            "echo '*.js' > repo/.gitignore; echo 1 > repo/app.js; git -C repo add -f app.js";
        assert_eq!(self.ran(Posture::Open, forced), Ok(0));
        let copy = self.root.join(".agents/prototype/repo");
        fs::create_dir_all(&copy).unwrap();
        fs::write(copy.join(".gitignore"), "*.js\n").unwrap();
        fs::write(copy.join("app.js"), "1\n").unwrap();
        let change = "cd .agents/prototype/repo && grep -q 1 app.js && echo 2 > app.js";
        assert_eq!(self.draft(change), Ok(0));
        assert_eq!(self.text(".agents/prototype/repo/app.js"), "2\n");
    }

    fn brings_back_no_more_than_the_limit(&self) {
        let grew = self.draft("head -c 21000000 /dev/zero > .agents/prototype/big");
        assert!(grew.is_err_and(|why| why.contains("20 MB")));
        assert!(!self.root.join(".agents/prototype/big").exists());
        let mended = "rm .agents/prototype/big; echo 3 > .agents/prototype/c";
        assert_eq!(self.draft(mended), Ok(0));
        assert_eq!(self.text(".agents/prototype/c"), "3\n");
    }

    fn stands_after_everything_is_sent_again(&self) {
        assert_eq!(self.draft("echo same > /tmp/same"), Ok(0));
        let file = self.asked(Posture::Draft, "").file();
        Shelf::open(&file).unwrap().forget();
        let again = "echo 4 > .agents/prototype/d";
        assert_eq!(self.draft(again), Ok(0));
        assert_eq!(self.text(".agents/prototype/d"), "4\n");
        assert_eq!(self.draft("test -f /tmp/same"), Ok(0));
        let turned = "rm -rf .agents/prototype && echo no > .agents/prototype";
        let open = self.asked(Posture::Open, turned);
        let spec = Spec {
            folders: Place::of(&self.root, Vec::new()).folders(),
            ..open.spec.clone()
        };
        let status = open.carried(&spec, io::empty(), &mut io::sink());
        assert_eq!(status.map_err(said), Ok(0));
        Shelf::open(&file).unwrap().forget();
        assert_eq!(self.draft("test -f .agents/prototype/d"), Ok(0));
    }

    fn is_captured(&self) {
        let serve = "cd .agents/prototype && (python3 -m http.server 5173 --bind 127.0.0.1 >/dev/null 2>&1 &) ; sleep 2";
        assert_eq!(self.draft(serve), Ok(0));
        let errand = self.asked(Posture::Draft, "");
        let spec = Spec {
            folders: Place::of(&self.root, Vec::new()).folders(),
            shot: Some(Shot {
                port: 5173,
                path: "/".to_string(),
                width: 800,
                height: 300,
            }),
            ..errand.spec.clone()
        };
        let mut taken = Vec::new();
        let status = errand.carried(&spec, io::empty(), &mut taken);
        let told = String::from_utf8_lossy(&taken);
        assert_eq!(status.map_err(said), Ok(0), "{told}");
        assert!(taken.starts_with(b"\x89PNG"));
    }
}

fn noted(log: &Path, word: &str) {
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    writeln!(log, "{word}").unwrap();
}

fn timed(name: &str, posture: Posture) -> String {
    let (folder, home, hub) = (
        Folder::new(name),
        Folder::new(&format!("{name}-home")),
        Hub::default(),
    );
    let (runtime, log) = (folder.0.join("runtime"), folder.0.join("log"));
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in\n*NCPU*) echo 2 1000000000 ;;\ninspect*) echo true ;;\nrun*-plan*) echo built >> '{0}' ;;\nexec*S/late*) cat > /dev/null; echo went >> '{0}' ;;\nexec*S/members*) echo came >> '{0}'; exec tar -cf - -T /dev/null ;;\nexec*the-command*) sleep 0.5; echo entered >> '{0}'; for each; do script=$last; last=$each; done; exec sh -c \"$script\" sh \"$last\" ;;\nesac\n",
        log.display()
    );
    program(&runtime, &script);
    let working = connected(&hub, &home, (name, &runtime.to_string_lossy()));
    let bench = Bench {
        home: &home,
        root: task(&folder),
        id: name.to_string(),
        image: "image".to_string(),
    };
    let marks = |mark| noted(&log, if mark == BEGINS { "begins" } else { "ends" });
    let command = format!(": the-command; sleep 1; echo ran >> '{}'", log.display());
    let done = bench.asked(posture, &command).done(&marks);
    assert_eq!(done.map_err(said), Ok(0));
    let told = fs::read_to_string(&log).unwrap();
    hub.dismiss(name);
    assert!(working.join().unwrap().is_err());
    told
}

#[test]
fn a_command_s_time_begins_once_it_runs_and_ends_before_its_files_come_back() {
    let told = timed("marks", Posture::Open);
    assert_eq!(told, "went\nentered\nbegins\nran\nends\ncame\n");
}

#[test]
fn the_time_a_worker_takes_to_build_the_container_is_not_the_command_s() {
    let told = timed("builds", Posture::Frozen);
    assert_eq!(told, "went\nbuilt\nentered\nbegins\nran\nends\n");
}

#[test]
fn a_draft_on_a_worker_serves_a_page_and_is_captured() {
    let Ok(image) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let (folder, home, hub) = (Folder::new("e2e"), Folder::new("home"), Hub::default());
    fs::create_dir_all(home.0.join("board/placed")).unwrap();
    let id = format!("test-{}", std::process::id());
    let working = connected(&hub, &home, (&id, "docker"));
    let root = task(&folder);
    folder.write("task/.agents/prototype/.gitignore", "node_modules/\n");
    folder.write("task/.agents/prototype/index.html", "<h1>Pedidos</h1>");
    let bench = Bench {
        home: &home,
        root,
        id,
        image,
    };
    bench.writes_only_the_prototype();
    bench.brings_back_what_git_tracks_though_ignored();
    bench.brings_back_no_more_than_the_limit();
    bench.stands_after_everything_is_sent_again();
    bench.is_captured();
    hub.dismiss(&bench.id);
    assert!(working.join().unwrap().is_err());
}
