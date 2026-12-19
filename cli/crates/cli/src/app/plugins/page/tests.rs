use super::{announced, closed, offered, opened};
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
fn a_page_is_started_once_in_the_folder_with_its_variables_and_stopped() {
    let home = scratch("started");
    let workspace = scratch("workspace");
    let script = "#!/bin/sh\npwd > seen\necho \"$PAGE_WORKSPACE $PAGE_HOME\" >> seen\necho \"board on http://127.0.0.1:4799 · ok\"\nexec sleep 30\n";
    plugin(&home, "flow", Some(script));
    let (home_text, folder) = (home.to_str().unwrap(), workspace.to_str().unwrap());
    let address = opened(home_text, "flow", folder).unwrap();
    assert_eq!(address, "http://127.0.0.1:4799");
    let seen = fs::read_to_string(workspace.join("seen")).unwrap();
    assert!(seen.contains(&format!("{folder} {home_text}")), "{seen}");
    assert_eq!(opened(home_text, "flow", folder), Ok(address));
    assert_eq!(closed(home_text, "flow"), Ok(true));
    assert_eq!(closed(home_text, "flow"), Ok(false));
}

#[test]
fn a_page_that_stops_before_its_address_says_why() {
    let home = scratch("failed");
    let workspace = scratch("failed-workspace");
    plugin(
        &home,
        "flow",
        Some("#!/bin/sh\necho 'port 4747 is taken' >&2\nexit 2\n"),
    );
    let problem = opened(home.to_str().unwrap(), "flow", workspace.to_str().unwrap()).unwrap_err();
    assert!(problem.contains("port 4747 is taken"), "{problem}");
}

#[test]
fn a_plugin_without_a_page_or_not_installed_is_refused() {
    let home = scratch("refused");
    plugin(&home, "plain", None);
    let home = home.to_str().unwrap();
    assert!(opened(home, "plain", "/").is_err());
    assert!(opened(home, "missing", "/").is_err());
    assert!(closed(home, "missing").is_err());
}

#[test]
fn the_built_in_board_is_refused_until_it_is_installed_beside_the_program() {
    let home = scratch("board");
    let home = home.to_str().unwrap();
    assert!(!offered(home).contains(&super::native::NAME.to_string()));
    let problem = opened(home, super::native::NAME, "/").unwrap_err();
    assert!(problem.contains("make compile"), "{problem}");
}
