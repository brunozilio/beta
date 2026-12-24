use super::super::people::Roll;
use crate::app::sandbox;
use board::{Asked, Board, Opening, Person};
use builtin::hooks::guardrails;
use json::Value;
use sdk::hook::{By, Core, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef};
use sdk::{Attempt, ToolCtx};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use testkit::Rig;

mod replay;

const IMAGE: &str = "buildpack-deps:stable";

struct World {
    base: PathBuf,
    home: String,
    root: String,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn door(home: &Path) -> web::Door {
    let home = home.to_path_buf();
    web::Door::new(Arc::new(remote::people::Keyed { home }))
}

fn environment() -> Vec<(String, String)> {
    let mut given = vec![("PATH".to_string(), std::env::var("PATH").unwrap())];
    for name in ["AUTHOR_NAME", "AUTHOR_EMAIL"] {
        given.push((format!("GIT_{name}"), "t@t".to_string()));
        let name = name.replace("AUTHOR", "COMMITTER");
        given.push((format!("GIT_{name}"), "t@t".to_string()));
    }
    given.push(("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()));
    given
}

fn git(folder: &Path, arguments: &[&str]) {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(folder).env_clear();
    let done = command.envs(environment()).stdout(Stdio::null()).status();
    assert!(done.unwrap().success(), "{arguments:?}");
}

fn call(board: &Board, line: &str, body: &str) -> Value {
    let (method, path) = line.split_once(' ').unwrap();
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, &Person::server());
    let text = String::from_utf8(reply.body).unwrap();
    assert_eq!(reply.status, 200, "{text}");
    json::parse(&text).unwrap()
}

fn begun(board: &Board, repositories: &Path) {
    let body = format!(
        r#"{{"name":"Shop","folders":["{}"]}}"#,
        repositories.display()
    );
    let project = call(board, "POST /api/projects", &body);
    let id = project.get("id").and_then(Value::as_str).unwrap();
    let body = format!(r#"{{"title":"Ship it","project":"{id}","model":"a:one","start":true}}"#);
    call(board, "POST /api/cards", &body);
}

fn started(name: &str) -> World {
    started_with(name, &["api", "web"])
}

fn started_with(name: &str, repositories_named: &[&str]) -> World {
    let user = std::env::var("HOME").unwrap();
    let base = format!(
        "{user}/.cache/sandbox-tests/task-board-{name}-{}",
        std::process::id()
    );
    fs::create_dir_all(&base).unwrap();
    let base = fs::canonicalize(&base).unwrap();
    let home = base.join(sys::brand::home());
    let repositories = home.join("repos/server/acme");
    for repo in repositories_named {
        let at = repositories.join(repo);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("a.ts"), "one\n").unwrap();
        git(&at, &["init", "-q", "-b", "main"]);
        git(&at, &["add", "a.ts"]);
        git(&at, &["commit", "-q", "-m", "start"]);
    }
    let (program, told) = (base.join("agent"), base.join("told"));
    let script = format!(
        "#!/bin/sh\ncase \"$PWD\" in */tasks/*) printf %s \"${1}\" > '{0}.task'; pwd -P > '{0}.new' && mv '{0}.new' '{0}' ;; esac\ncat > /dev/null\n",
        told.display(),
        toolbox::tasks::variable()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let board = Board::open(Opening {
        home: home.clone(),
        program,
        workspace: base.clone(),
        environment: environment(),
        http: Arc::new(local::http::Http),
        random: Arc::new(local::random::Random),
        noted: Arc::new(|_, _, _| {}),
        people: Arc::new(Roll::at(&home, door(&home))),
    })
    .unwrap();
    begun(&board, &repositories);
    let start = Instant::now();
    while !told.exists() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let root = fs::read_to_string(&told).unwrap().trim().to_string();
    board.stop();
    World {
        home: home.to_string_lossy().into_owned(),
        base,
        root,
    }
}

struct Still;

impl Core for Still {
    fn messages(&self) -> Vec<sdk::Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err("no model here".to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool here".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

impl World {
    fn hooks(&self) -> Vec<Box<dyn Hook>> {
        let user = self.base.to_string_lossy();
        let held = guardrails::checkouts(&local::files::Files, &self.root);
        let mut hooks = guardrails::all(held, &Value::Null, &user, &self.home).hooks;
        hooks.push(guardrails::store(&self.home, &user, false));
        hooks.push(guardrails::sandboxed());
        hooks
    }

    fn judged(&self, tool: &str, given: &[(&str, &str)]) -> Vec<String> {
        let rig = Rig::new();
        let tools = ToolCtx {
            root: &self.root,
            files: &local::files::Files,
            ..rig.ctx()
        };
        let each = given.iter();
        let each = each.map(|(name, value)| (name.to_string(), Value::String(value.to_string())));
        let args = Value::Object(each.collect());
        let all = builtin::tools::all();
        let found = all.iter().find(|each| each.name() == tool).unwrap();
        let paths = found.declared(&tools, &args);
        let attempt = Attempt {
            tool,
            args: &args,
            read_only: found.read_only_for(&args),
            edits: tool != "Bash",
            paths: &paths,
            root: &self.root,
            files: &local::files::Files,
            skill: None,
        };
        let metadata = Mutex::new(Value::Null);
        let ctx = HookCtx {
            session: "session",
            metadata: &metadata,
            turn: TurnRef::default(),
            thread: "main",
            main: true,
            by: By::Agent("main"),
            root: &self.root,
            tools: &tools,
            core: &Still,
            span: SpanRef::default(),
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        let hooks = self.hooks();
        let answers = hooks.iter().map(|hook| hook.run(&ctx, &event).unwrap());
        answers
            .flat_map(|answer| [answer.block, answer.confirm])
            .flatten()
            .collect()
    }

    fn write(&self, path: &str) -> Vec<String> {
        self.judged("Write", &[("file_path", path), ("content", "x")])
    }

    fn sandbox(&self, root: &str) -> Result<local::sandbox::Sandbox, String> {
        let config = json::parse(r#"{"sandbox":{"network":"off"}}"#).unwrap();
        let found = sandbox::of(&config, (root, &self.home), &[])?;
        Ok(found.unwrap())
    }
}

#[test]
fn a_task_the_board_opens_passes_every_guardrail_in_its_own_folder_alone() {
    let world = started("judged");
    let (home, root) = (&world.home, &world.root);
    let tasks = format!("{home}/board/tasks");
    assert!(root.starts_with(&format!("{tasks}/task-")), "{root}");
    let edit = [
        ("file_path", "api/a.ts"),
        ("old_string", "one"),
        ("new_string", "two"),
    ];
    let command = "cd api && echo two > a.ts && git add a.ts && git commit -m two";
    let free: Vec<String> = Vec::new();
    assert_eq!(world.write(".agents/plans/x.md"), free);
    assert_eq!(world.write(&format!("{root}/.agents/plans/x.md")), free);
    assert_eq!(world.judged("Edit", &edit), free);
    assert_eq!(world.judged("Bash", &[("command", command)]), free);
    for path in ["grants.json", "config.json", "board/tasks/other/a.ts"] {
        let path = format!("{home}/{path}");
        let told = world.write(&path).join("\n");
        assert!(told.contains("blocked by the store guardrail"), "{path}");
        let command = format!("echo x > {path}");
        let told = world.judged("Bash", &[("command", &command)]).join("\n");
        assert!(told.contains("blocked by the store guardrail"), "{command}");
    }
    for command in [
        "make check > /tmp/check.log 2>&1",
        "grep -n FAILED /tmp/check.log",
        "cat api/a.ts /tmp/check.log",
        "cd /tmp && ls",
    ] {
        assert_eq!(world.judged("Bash", &[("command", command)]), free);
    }
    let outside = "cat /tmp/check.log /etc/hosts";
    assert!(!world.judged("Bash", &[("command", outside)]).is_empty());
    let told = world.judged("Read", &[("file_path", "/tmp/check.log")]);
    assert!(told.join("\n").contains("there with Bash"), "{told:?}");
    std::os::unix::fs::symlink(home, format!("{root}/out")).unwrap();
    assert!(!world.write("out/people.json").is_empty());
}

#[test]
fn the_sandbox_of_a_task_the_board_opens_holds_only_its_folder_its_git_and_the_names() {
    let world = started("mounted");
    let (home, root) = (&world.home, &world.root);
    let named = fs::read_to_string(world.base.join("told.task")).unwrap();
    assert!(!named.is_empty());
    let sandbox = world.sandbox(root).unwrap();
    assert!(sandbox.holds_task());
    let (command, _) = sandbox.once("true", root, &[]).unwrap();
    let given = command.get_args().map(|each| each.to_string_lossy());
    let given: Vec<String> = given.map(|each| each.into_owned()).collect();
    let names = |each: &&String| {
        let kept = format!("type=bind,source={home}/sandbox/");
        let ends = ["passwd", "group"].map(|name| format!("/{name},target=/etc/{name},readonly"));
        each.starts_with(&kept) && ends.iter().any(|end| each.ends_with(end))
    };
    assert_eq!(given.iter().filter(names).count(), 2, "{given:?}");
    let sources = given.iter().filter(|each| !names(each)).filter_map(|each| {
        let (_, rest) = each.split_once("type=bind,source=")?;
        rest.split(',').next()
    });
    let git = ["api", "web"].map(|repo| format!("{home}/repos/server/acme/{repo}/.git"));
    let logs = root.replace("/board/tasks/", "/board/logs/");
    for source in sources {
        let ours = git.iter().chain([root, &logs]).any(|each| {
            let rest = source.strip_prefix(each.as_str());
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        });
        assert!(ours, "{source}");
    }
    for common in &git {
        let live = format!("type=bind,source={common},target={common}/live,readonly");
        assert!(given.contains(&live), "{given:?}");
    }
    for refused in ["", "/board", "/board/tasks"] {
        let refused = world.sandbox(&format!("{home}{refused}")).unwrap();
        assert!(!refused.holds_task());
        assert!(refused.once("true", root, &[]).is_err());
    }
}

#[test]
fn a_task_the_board_opens_edits_builds_and_commits_in_a_container() {
    let image = Command::new("docker")
        .args(["image", "inspect", IMAGE])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !image.is_ok_and(|status| status.success()) {
        return;
    }
    let world = started("contained");
    let (root, sandbox) = (&world.root, world.sandbox(&world.root).unwrap());
    let command = "set -e; for each in api web; do cd $each; echo two > a.ts; git -c user.name=t -c user.email=t@t commit -qam two; git status --porcelain; cd ..; done";
    let (mut command, single) = sandbox.once(command, root, &[]).unwrap();
    let output = command.output().unwrap();
    single.end();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && output.stdout.is_empty(),
        "{said}"
    );
    for repo in ["api", "web"] {
        let mut log = Command::new("git");
        log.args(["log", "-1", "--format=%s"]).env_clear();
        log.envs(environment());
        let log = log.current_dir(Path::new(root).join(repo)).output();
        assert_eq!(log.unwrap().stdout, b"two\n");
    }
}
