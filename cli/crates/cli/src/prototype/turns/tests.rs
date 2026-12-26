use super::*;

#[test]
fn a_second_prototype_waits_for_the_first_or_for_who_cancels_it() {
    let home = std::env::temp_dir().join(format!("turns-{}", std::process::id()));
    let first = taken(&home, &|| false).unwrap();
    let why = taken(&home, &|| true).err().unwrap();
    assert_eq!(why, "cancelled");
    thread::scope(|scope| {
        let second = scope.spawn(|| taken(&home, &|| false).is_ok());
        thread::sleep(PAUSE);
        assert!(!second.is_finished());
        drop(first);
        assert!(second.join().unwrap());
    });
    let _ = fs::remove_dir_all(home);
}
