use super::{Keeper, MISSES, STARTS};
use crate::app::plugins::native;
use remote::Page;
use remote::daemon::Pages;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "{}-keeper-{name}-{}",
        sys::brand::name(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn plugin(home: &Path, name: &str, script: Option<&str>) {
    let folder = home.join("plugins").join(name);
    fs::create_dir_all(&folder).unwrap();
    let page = script.map_or(String::new(), |_| "page = \"serve\"\n".to_string());
    fs::write(
        folder.join("plugin.toml"),
        format!(
            "name = \"{name}\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"run\"\n{page}"
        ),
    )
    .unwrap();
    if let Some(script) = script {
        let program = folder.join("serve");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

struct Served {
    address: String,
    failing: Arc<AtomicBool>,
}

fn served() -> Served {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let failing = Arc::new(AtomicBool::new(false));
    let fails = Arc::clone(&failing);
    thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let _ = socket.read(&mut [0; 1024]);
            let status = if fails.load(Ordering::SeqCst) {
                500
            } else {
                200
            };
            let _ = write!(socket, "HTTP/1.1 {status} x\r\n\r\n");
        }
    });
    Served { address, failing }
}

fn script(address: &str) -> String {
    format!(
        "#!/bin/sh\necho \"$$ $PAGE_WORKSPACE $PAGE_HOME $TOKEN\" >> seen\necho \"board on {address} · ok\"\nexec sleep 30\n"
    )
}

fn starts(workspace: &Path) -> Vec<String> {
    let seen = fs::read_to_string(workspace.join("seen")).unwrap_or_default();
    seen.lines().map(str::to_string).collect()
}

fn page<'a>(plugin: &'a str, workspace: &'a Path) -> Page<'a> {
    let path = std::env::var("PATH").unwrap();
    Page {
        plugin,
        workspace: workspace.to_str().unwrap(),
        environment: vec![("PATH".into(), path), ("TOKEN".into(), "mine".into())],
    }
}

#[test]
fn a_page_starts_once_with_the_environment_of_who_asked_and_is_stopped() {
    let (home, workspace) = (scratch("once"), scratch("once-workspace"));
    let served = served();
    plugin(&home, "flow", Some(&script(&served.address)));
    let keeper = Keeper::new(home.to_str().unwrap());
    let asked = page("flow", &workspace);
    assert_eq!(keeper.open(&asked), Ok(served.address.clone()));
    assert_eq!(keeper.open(&asked), Ok(served.address.clone()));
    let seen = starts(&workspace);
    assert_eq!(seen.len(), 1);
    let told = format!("{} {} mine", workspace.display(), home.display());
    assert!(seen[0].ends_with(&told), "{seen:?}");
    assert_eq!(keeper.running(), vec![served.address]);
    assert_eq!(keeper.close("flow"), Ok(true));
    assert_eq!(keeper.close("flow"), Ok(false));
    assert!(keeper.running().is_empty());
}

#[test]
fn another_daemon_takes_the_page_back_without_starting_it_again() {
    let (home, workspace) = (scratch("adopt"), scratch("adopt-workspace"));
    let served = served();
    plugin(&home, "flow", Some(&script(&served.address)));
    let home = home.to_str().unwrap();
    Keeper::new(home).open(&page("flow", &workspace)).unwrap();
    let next = Keeper::new(home);
    next.adopt(&[]);
    next.check();
    assert_eq!(next.running(), vec![served.address]);
    assert_eq!(starts(&workspace).len(), 1);
    next.close_all();
    assert!(next.running().is_empty());
}

#[test]
fn a_page_that_stops_answering_starts_again_until_it_has_failed_too_often() {
    let (home, workspace) = (scratch("failing"), scratch("failing-workspace"));
    let served = served();
    plugin(&home, "flow", Some(&script(&served.address)));
    let keeper = Keeper::new(home.to_str().unwrap());
    keeper.open(&page("flow", &workspace)).unwrap();
    served.failing.store(true, Ordering::SeqCst);
    for _ in 1..MISSES {
        keeper.check();
    }
    assert_eq!(starts(&workspace).len(), 1);
    keeper.check();
    assert_eq!(starts(&workspace).len(), 2);
    for _ in 0..MISSES * (STARTS + 1) {
        keeper.check();
    }
    assert_eq!(starts(&workspace).len(), 1 + STARTS as usize);
    assert!(keeper.running().is_empty());
}

#[test]
fn a_page_that_fails_is_replaced_as_soon_as_it_is_asked_for() {
    let (home, workspace) = (scratch("asked"), scratch("asked-workspace"));
    let served = served();
    plugin(&home, "flow", Some(&script(&served.address)));
    let keeper = Keeper::new(home.to_str().unwrap());
    keeper.open(&page("flow", &workspace)).unwrap();
    served.failing.store(true, Ordering::SeqCst);
    keeper.open(&page("flow", &workspace)).unwrap();
    assert_eq!(starts(&workspace).len(), 2);
    keeper.close_all();
}

#[test]
fn a_page_that_stops_before_its_address_says_why() {
    let (home, workspace) = (scratch("early"), scratch("early-workspace"));
    let script = "#!/bin/sh\necho 'port 4747 is taken' >&2\nexit 2\n";
    plugin(&home, "flow", Some(script));
    let keeper = Keeper::new(home.to_str().unwrap());
    let problem = keeper.open(&page("flow", &workspace)).unwrap_err();
    assert!(problem.contains("port 4747 is taken"), "{problem}");
}

#[test]
fn a_plugin_without_a_page_or_not_installed_is_refused() {
    let home = scratch("refused");
    plugin(&home, "plain", None);
    let keeper = Keeper::new(home.to_str().unwrap());
    let root = Path::new("/");
    assert!(keeper.open(&page("plain", root)).is_err());
    assert!(keeper.open(&page("missing", root)).is_err());
    assert!(keeper.close("missing").is_err());
    let problem = keeper.open(&page(native::NAME, root)).unwrap_err();
    assert!(problem.contains("make compile"), "{problem}");
}
