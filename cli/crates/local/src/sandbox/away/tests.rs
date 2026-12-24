use super::Away;
use crate::sandbox::network::Network;
use crate::sandbox::{Sandbox, Settings};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("away-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn sandbox(root: &Path, placed: PathBuf) -> Sandbox {
    let settings = Settings {
        runtime: "no-such-runtime".to_string(),
        image: "image".to_string(),
        network: Network::Own,
        memory: String::new(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: vec![("CI".to_string(), "1".to_string())],
    };
    let away = Away {
        program: PathBuf::from("/bin/program"),
        placed,
    };
    Sandbox::new(settings, &root.to_string_lossy()).placed(away)
}

#[test]
fn a_command_of_a_task_on_a_worker_goes_through_the_program() {
    let at = folder("goes");
    let placed = at.join("placed");
    fs::write(&placed, "w1\nMac\n").unwrap();
    let made = sandbox(&at, placed).command(("s", "ls"), "/f", &[("TOKEN", "secret")]);
    let (line, beyond) = made.unwrap();
    let words: Vec<&OsStr> = line.get_args().collect();
    assert!(beyond.is_none());
    assert_eq!(line.get_program(), "/bin/program");
    assert_eq!(&words[..4], ["worker", "run", "w1", "Mac"]);
    assert!(words.contains(&OsStr::new("TOKEN")) && !words.contains(&OsStr::new("secret")));
    let _ = fs::remove_dir_all(at);
}

#[test]
fn a_command_waits_while_the_worker_is_away_and_can_be_stopped() {
    let at = folder("waits");
    let placed = at.join("placed");
    fs::write(&placed, "w1\nMac\naway\n").unwrap();
    let sandbox = sandbox(&at, placed.clone());
    assert!(sandbox.awaited(&|| true).is_err());
    fs::write(&placed, "w1\nMac\n").unwrap();
    assert!(sandbox.awaited(&|| true).is_ok());
    let _ = fs::remove_dir_all(at);
}

#[test]
fn a_task_with_no_place_written_stays_on_the_server() {
    let at = folder("stays");
    let away = Away {
        program: PathBuf::from("/bin/program"),
        placed: at.join("none"),
    };
    assert!(away.worker().is_none());
    let _ = fs::remove_dir_all(at);
}
