use super::held;
use crate::files::Files;
use crate::testing::Folder;
use sdk::ports::Files as _;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

const HOLDS: &str = "LOCAL_TEST_HOLDS";
const NAME: &str = "files::alone::tests::a_program_that_dies_holding_a_file_lets_it_go_at_once";

#[test]
fn one_holder_at_a_time_and_a_wait_that_ends_runs_nothing() {
    let folder = Folder::new("alone");
    let path = folder.join("a.renewing");
    let inside = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                let mut work = || {
                    assert_eq!(inside.fetch_add(1, Ordering::SeqCst), 0);
                    thread::sleep(Duration::from_millis(10));
                    inside.fetch_sub(1, Ordering::SeqCst);
                };
                assert_eq!(Files.alone(&path, 10_000, &mut work), Ok(true));
            });
        }
    });
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let _held = held(Path::new(&path), 0).unwrap().unwrap();
    let mut ran = false;
    assert_eq!(Files.alone(&path, 50, &mut || ran = true), Ok(false));
    assert!(!ran);
}

#[test]
fn a_program_that_dies_holding_a_file_lets_it_go_at_once() {
    if let Ok(path) = std::env::var(HOLDS) {
        let _held = held(Path::new(&path), 0).unwrap().unwrap();
        println!("\nholding");
        thread::sleep(Duration::from_secs(60));
        return;
    }
    let folder = Folder::new("dies");
    let path = folder.join("a.renewing");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", NAME, "--nocapture"])
        .env(HOLDS, &path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let holding = lines.map_while(Result::ok).any(|line| line == "holding");
    assert!(holding && held(Path::new(&path), 50).unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(held(Path::new(&path), 2_000).unwrap().is_some());
}
