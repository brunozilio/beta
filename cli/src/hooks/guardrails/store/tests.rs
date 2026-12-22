use super::Store;
use json::Value;
use sdk::Attempt;
use sdk::ports::Files;
use testkit::Memory;

const ROOT: &str = "/home/ana";

fn home() -> String {
    format!("{ROOT}/{}", sys::brand::home())
}

fn judged(
    store: &Store,
    tool: &str,
    args: &str,
    paths: &[&str],
    read_only: bool,
) -> Result<(), String> {
    judged_in(
        store,
        (ROOT, &Memory::default()),
        (tool, args, paths),
        read_only,
    )
}

fn judged_in(
    store: &Store,
    (root, files): (&str, &dyn Files),
    (tool, args, paths): (&str, &str, &[&str]),
    read_only: bool,
) -> Result<(), String> {
    let args = json::parse(args).unwrap();
    let paths: Vec<String> = paths.iter().map(|path| (*path).to_string()).collect();
    let attempt = Attempt {
        tool,
        args: &args,
        read_only,
        edits: !read_only,
        paths: &paths,
        root,
        files,
        skill: None,
    };
    store.check(&attempt, &[])
}

fn ran(store: &Store, command: &str) -> Result<(), String> {
    let args = Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )]);
    judged(store, "Bash", &args.to_json(), &[ROOT], false)
}

#[test]
fn a_file_tool_never_writes_the_program_s_sign_ins_people_or_records_when_the_root_holds_them() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for path in [
        format!("{name}/grants.json"),
        format!("{name}/people.json"),
        format!("{name}/remote/secret"),
        format!("{name}/accounts/abc/grants.json"),
        format!("{name}/agents/answers/task-1.json"),
        format!("~/{name}/sessions/x.jsonl"),
        format!("{}/grants.json", home()),
        home(),
    ] {
        let refused = judged(&store, "Write", "{}", &[&path], false);
        assert!(
            refused.is_err_and(|reason| reason.contains("settings, sign-ins")),
            "{path}"
        );
    }
}

#[test]
fn a_command_that_writes_into_the_program_home_is_refused() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for command in [
        format!("echo x > {name}/grants.json"),
        format!("cp evil ~/{name}/remote/secret"),
        format!("rm -rf $HOME/{name}/accounts"),
    ] {
        assert!(ran(&store, &command).is_err(), "{command}");
    }
    assert!(ran(&store, &format!("cat {name}/grants.json")).is_ok());
    assert!(ran(&store, "echo x > notes.md").is_ok());
}

#[test]
fn the_settings_the_configuration_guardrail_asks_about_are_left_to_it() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    for path in [
        format!("{name}/config.json"),
        format!("{name}/plugins/p/plugin.toml"),
        format!("{name}/watches/w.json"),
    ] {
        assert!(
            judged(&store, "Write", "{}", &[&path], false).is_ok(),
            "{path}"
        );
    }
}

#[test]
fn a_program_home_chosen_elsewhere_is_held_whole_its_settings_included() {
    let store = Store::new("/srv/kept", ROOT);
    for path in ["/srv/kept/config.json", "/srv/kept/grants.json"] {
        assert!(
            judged(&store, "Write", "{}", &[path], false).is_err(),
            "{path}"
        );
    }
    assert!(judged(&store, "Write", "{}", &["/srv/kept-other/a"], false).is_ok());
}

#[test]
fn reading_and_the_rest_of_the_workspace_stay_free() {
    let store = Store::new(&home(), ROOT);
    let name = sys::brand::home();
    let grants = format!("{name}/grants.json");
    assert!(judged(&store, "Read", "{}", &[&grants], true).is_ok());
    assert!(judged(&store, "Write", "{}", &["src/main.rs"], false).is_ok());
    assert!(judged(&store, "Write", "{}", &[&format!("{name}x/a")], false).is_ok());
}

struct Linking(Vec<(String, String)>);

impl Files for Linking {
    fn read(&self, path: &str) -> Result<String, String> {
        Err(path.to_string())
    }

    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        Err(path.to_string())
    }

    fn write(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(path.to_string())
    }

    fn write_private(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(path.to_string())
    }

    fn append(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(path.to_string())
    }

    fn list(&self, folder: &str) -> Result<Vec<sdk::ports::Entry>, String> {
        Err(folder.to_string())
    }

    fn exists(&self, _path: &str) -> bool {
        true
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        Err(path.to_string())
    }

    fn real(&self, path: &str) -> String {
        let mut path = super::resolve(path, "");
        for (link, to) in &self.0 {
            let rest = path.strip_prefix(link.as_str());
            if let Some(rest) = rest.filter(|rest| rest.is_empty() || rest.starts_with('/')) {
                path = format!("{to}{rest}");
            }
        }
        path
    }
}

fn linking(links: &[(&str, String)]) -> Linking {
    let each = links.iter();
    Linking(
        each.map(|(from, to)| ((*from).to_string(), to.clone()))
            .collect(),
    )
}

fn wrote(files: &Linking, home: &str, (root, path): (&str, &str)) -> bool {
    let store = Store::new(home, ROOT);
    let real = match path.starts_with('/') {
        true => files.real(path),
        false => files.real(&format!("{root}/{path}")),
    };
    judged_in(&store, (root, files), ("Write", "{}", &[&real]), false).is_ok()
}

fn bash(files: &Linking, home: &str, (root, command): (&str, &str)) -> bool {
    let store = Store::new(home, ROOT);
    let args = Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )]);
    let args = args.to_json();
    judged_in(&store, (root, files), ("Bash", &args, &[root]), false).is_ok()
}

#[test]
fn a_session_in_a_task_folder_works_there_and_nowhere_else_in_the_home() {
    let (home, none) = (home(), linking(&[]));
    let task = format!("{home}/board/tasks/a");
    for path in [".agents/plans/x.md", "api/src/a.ts", "api/../web/a.ts", "."] {
        assert!(wrote(&none, &home, (&task, path)), "{path}");
        assert!(
            bash(&none, &home, (&task, &format!("touch {path}"))),
            "{path}"
        );
    }
    assert!(wrote(&none, &home, (&format!("{task}/api"), "../web/a.ts")));
    assert!(wrote(&none, &home, (&task, "/tmp/notes")));
    for path in [
        "",
        "/config.json",
        "/plugins/p/plugin.toml",
        "/grants.json",
        "/remote/secret",
        "/accounts/x/grants.json",
        "/board",
        "/board/people.json",
        "/board/cards/x.json",
        "/board/tasks",
        "/board/tasks/b/api/a.ts",
        "/board/tasks/ab/a.ts",
        "/board/tasks-x/a",
        "/other/board/tasks/a/x",
        "/board/tasks/a/../b/x",
        "/board/tasks/a/../../../grants.json",
    ] {
        let path = format!("{home}{path}");
        assert!(!wrote(&none, &home, (&task, &path)), "{path}");
        let shown = path.replace(ROOT, "$HOME");
        for command in [format!("echo x > {path}"), format!("rm -r {shown}")] {
            assert!(!bash(&none, &home, (&task, &command)), "{command}");
        }
    }
    for command in [
        "cd .. && touch x",
        "echo x > ../b/x",
        "echo x > ../../../grants.json",
        "git worktree remove --force ../b/api",
    ] {
        assert!(!bash(&none, &home, (&task, command)), "{command}");
    }
}

#[test]
fn a_link_in_a_task_folder_leads_no_write_into_the_home() {
    let home = home();
    let task = format!("{home}/board/tasks/a");
    let files = linking(&[
        (&format!("{task}/out"), format!("{home}/remote")),
        (&format!("{task}/grants"), format!("{home}/grants.json")),
        (&format!("{task}/other"), format!("{home}/board/tasks/b")),
        (&format!("{task}/far"), "/srv/far/deep".to_string()),
        (&format!("{task}/near"), format!("{task}/api")),
    ]);
    for path in ["out/secret", "out", "grants", "other/api/a.ts"] {
        assert!(!wrote(&files, &home, (&task, path)), "{path}");
        let command = format!("echo x > {path}");
        assert!(!bash(&files, &home, (&task, &command)), "{command}");
    }
    assert!(!bash(&files, &home, (&task, "echo x > out/../grants.json")));
    assert!(bash(&files, &home, (&task, "echo x > near/../b.ts")));
    assert!(bash(&files, &home, (&task, "echo x > near/b.ts")));
    let posing = linking(&[(&task, format!("{home}/remote"))]);
    assert!(!wrote(&posing, &home, (&task, "secret")));
}

#[test]
fn a_home_reached_by_a_link_is_the_same_home() {
    let (link, real) = ("/srv/link", "/data/kept");
    let files = linking(&[(link, real.to_string())]);
    for home in [link, real] {
        for root in [link, real] {
            let task = format!("{root}/board/tasks/a");
            for base in [link, real] {
                let ours = format!("{base}/board/tasks/a/x");
                assert!(wrote(&files, home, (&task, &ours)));
                assert!(bash(&files, home, (&task, &format!("touch {ours}"))));
            }
        }
        for path in ["grants.json", "board/tasks", "board/tasks/b/x"] {
            let path = format!("{real}/{path}");
            let task = format!("{real}/board/tasks/a");
            assert!(!wrote(&files, home, (&task, &path)), "{home} {path}");
            assert!(!bash(&files, home, (&task, &format!("touch {path}"))));
        }
    }
    let task = format!("{link}/board/tasks/a");
    let linked = format!("touch {link}/grants.json");
    assert!(!bash(&files, link, (&task, &linked)));
}

#[test]
fn a_session_elsewhere_writes_into_no_task_folder() {
    let (home, none) = (home(), linking(&[]));
    let inside = format!("{home}/board/tasks/a/api/a.ts");
    let near = [
        "/work/app".to_string(),
        home.clone(),
        format!("{home}/board/tasks"),
        format!("{home}/board/tasks-x"),
        format!("{home}/other/board/tasks/a"),
        format!("{home}/board/tasks/b"),
    ];
    for root in &near {
        assert!(!wrote(&none, &home, (root, &inside)), "{root}");
        let command = format!("touch {inside}");
        assert!(!bash(&none, &home, (root, &command)), "{root}");
    }
    for root in &near[1..5] {
        assert!(!wrote(&none, &home, (root, "x")), "{root}");
    }
}
