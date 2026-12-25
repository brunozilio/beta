use super::*;

#[test]
fn the_person_is_asked_only_once_the_board_kept_the_pictures() {
    let at = std::env::temp_dir().join(format!("handing-{}", std::process::id()));
    let taken = Taken {
        shots: vec![b"one".to_vec()],
        patch: b"diff".to_vec(),
    };
    let handed = || Handed::left(at.join("shown"), &taken).unwrap();
    let (first, names) = handed();
    assert_eq!(names, ["0.png"]);
    assert_eq!(fs::read(at.join("shown/0.png")).unwrap(), b"one");
    fs::write(at.join("shown").join(ANSWER), "").unwrap();
    assert_eq!(first.taken(&|| false), Ok(()));
    assert!(!at.join("shown").exists());
    let (second, _) = handed();
    fs::write(at.join("shown").join(ANSWER), "too big").unwrap();
    assert!(second.taken(&|| false).unwrap_err().contains("too big"));
    let (third, _) = handed();
    assert!(third.taken(&|| true).is_err());
    let _ = fs::remove_dir_all(at);
}
