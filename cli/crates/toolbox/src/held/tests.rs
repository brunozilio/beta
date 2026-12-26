use super::*;
use std::os::unix::fs::symlink;

#[test]
fn only_a_plain_file_reached_by_no_link_is_read() {
    let at = std::env::temp_dir().join(format!("held-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(at.join("task/in")).unwrap();
    fs::write(at.join("secret"), "s").unwrap();
    fs::write(at.join("task/in/a"), "one").unwrap();
    symlink(at.join("secret"), at.join("task/link")).unwrap();
    symlink(&at, at.join("task/way")).unwrap();
    let task = at.join("task");
    let seen = |name: &str| read(&task, Path::new(name), 3);
    assert_eq!(seen("in/a").unwrap(), Some(b"one".to_vec()));
    for name in [
        "link",
        "way/secret",
        "../secret",
        "in",
        "",
        "none",
        "/etc/hosts",
    ] {
        assert!(seen(name).is_err(), "{name}");
    }
    assert_eq!(read(&task, Path::new("in/a"), 2).unwrap(), None);
    let other = fs::metadata(at.join("secret")).unwrap();
    assert!(!stands(&task, Path::new("in/a"), &other));
    let _ = fs::remove_dir_all(at);
}
