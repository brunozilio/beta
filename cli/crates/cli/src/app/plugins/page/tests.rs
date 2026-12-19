use super::{announced, offered};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "{}-page-{name}-{}",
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

#[test]
fn the_address_is_the_first_local_one_the_page_prints() {
    assert_eq!(
        announced("starting\nboard on http://127.0.0.1:4747 · workspace /w\n"),
        Some("http://127.0.0.1:4747".to_string())
    );
    assert_eq!(
        announced("open http://localhost:8080/board, then"),
        Some("http://localhost:8080/board".to_string())
    );
    assert_eq!(
        announced("see http://example.com:80 and http://127.0.0.1:x"),
        None
    );
    assert_eq!(announced("nothing yet"), None);
}

#[test]
fn only_plugins_that_name_a_page_offer_one() {
    let home = scratch("offered");
    plugin(&home, "flow", Some("#!/bin/sh\n"));
    plugin(&home, "plain", None);
    assert_eq!(offered(home.to_str().unwrap()), vec!["flow".to_string()]);
}

#[test]
fn the_board_an_older_version_left_running_is_stopped_and_its_folder_goes() {
    let home = scratch("retired");
    let folder = home.join("pages").join(super::native::NAME);
    fs::create_dir_all(&folder).unwrap();
    let mut child = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let pid = child.id().to_string();
    let born = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid])
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let born = String::from_utf8(born.stdout).unwrap();
    let record = format!(
        r#"{{"pid":{pid},"born":"{}","build":1,"address":"http://127.0.0.1:1","workspace":"/"}}"#,
        born.trim()
    );
    fs::write(folder.join("page.json"), record).unwrap();
    let waiting = std::thread::spawn(move || child.wait().unwrap());
    super::retire_board(home.to_str().unwrap());
    assert!(!waiting.join().unwrap().success());
    assert!(!folder.exists());
    super::retire_board(home.to_str().unwrap());
}
