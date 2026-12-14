use super::*;
use testkit::Memory;

#[test]
fn work_runs_under_the_lock_and_the_lock_is_gone_afterwards() {
    let files = Memory::default();
    let seen = locked(&files, "/home/grants.json", || {
        Ok(files.exists("/home/grants.json.lock"))
    });
    assert_eq!(seen, Ok(true));
    assert!(!files.exists("/home/grants.json.lock"));
}

#[test]
fn the_lock_is_released_even_when_the_work_fails() {
    let files = Memory::default();
    let failed: Result<(), String> = locked(&files, "/home/a", || Err("no".to_string()));
    assert_eq!(failed, Err("no".to_string()));
    assert!(!files.exists("/home/a.lock"));
}

#[test]
fn a_lock_held_by_another_session_is_waited_for_then_refused_with_what_to_do() {
    let files = Memory::default();
    let other = format!("{}-other\n", now_ms());
    files.write("/home/a.lock", &other).unwrap();
    let Err(error) = taken(&files, "/home/a", Duration::from_millis(60)) else {
        panic!("the lock was taken from its holder");
    };
    assert!(error.contains("try again"), "{error}");
    assert!(error.contains("/home/a.lock"), "{error}");
    assert!(files.read("/home/a.lock").unwrap().starts_with(&other));
}

#[test]
fn a_lock_left_by_a_session_that_died_is_taken_over() {
    let files = Memory::default();
    let old = now_ms() - STALE_MS - 1_000;
    files
        .write("/home/a.lock", &format!("{old}-dead\n"))
        .unwrap();
    assert_eq!(locked(&files, "/home/a", || Ok(1)), Ok(1));
    assert!(!files.exists("/home/a.lock"));
    files.write("/home/a.lock", "garbage\n").unwrap();
    assert_eq!(locked(&files, "/home/a", || Ok(2)), Ok(2));
}

#[test]
fn sessions_that_take_the_lock_together_run_one_at_a_time() {
    let files = Memory::default();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                locked(&files, "/home/count", || {
                    let now: u32 = files
                        .read("/home/count")
                        .ok()
                        .and_then(|text| text.parse().ok())
                        .unwrap_or(0);
                    std::thread::sleep(Duration::from_millis(2));
                    files.write("/home/count", &(now + 1).to_string())
                })
                .unwrap();
            });
        }
    });
    assert_eq!(files.read("/home/count").unwrap(), "8");
}
