use super::*;
use crate::testing::Folder;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_level_is_read_by_its_name_in_any_case_and_anything_else_says_what_to_set() {
    assert_eq!(Level::named(" Debug "), Ok(Level::Debug));
    assert_eq!(Level::named("INFO"), Ok(Level::Info));
    assert_eq!(Level::named("error"), Ok(Level::Error));
    assert_eq!(Level::named(""), Ok(Level::Off));
    let refused = Level::named("verbose").unwrap_err();
    assert!(refused.contains(&variable()), "{refused}");
    assert!(refused.contains("verbose") && refused.contains("off, error, info or debug"));
}

#[test]
fn a_log_takes_its_own_level_and_the_ones_above_it() {
    let log = Log::new(Level::Info, PathBuf::from("/nowhere"));
    assert!(log.takes(Level::Error) && log.takes(Level::Info));
    assert!(!log.takes(Level::Debug) && !log.takes(Level::Off));
}

#[test]
fn a_written_entry_is_one_stamped_block_in_a_file_only_its_owner_reads() {
    let folder = Folder::new("log");
    let path = Path::new(&folder.text()).join("beta.log");
    let log = Log::new(Level::Debug, path.clone());
    log.write(Level::Info, &["first".to_string(), "second".to_string()]);
    log.write(Level::Debug, &["third".to_string()]);
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].ends_with(&format!("{} info  first", std::process::id())));
    assert!(lines[0].starts_with("20") && lines[0].contains('T'));
    assert_eq!(lines[1], "    second");
    assert!(lines[2].ends_with("debug third"));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_full_log_moves_aside_before_the_next_entry() {
    let folder = Folder::new("rotate");
    let path = Path::new(&folder.text()).join("beta.log");
    std::fs::write(&path, vec![b'x'; usize::try_from(MOST_BYTES).unwrap() + 1]).unwrap();
    Log::new(Level::Error, path.clone()).write(Level::Error, &["fresh".to_string()]);
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .ends_with("error fresh\n")
    );
    let older = std::fs::metadata(format!("{}.1", path.display())).unwrap();
    assert_eq!(older.len(), MOST_BYTES + 1);
}

#[test]
fn a_log_below_its_level_writes_nothing() {
    let folder = Folder::new("quiet");
    let path = Path::new(&folder.text()).join("beta.log");
    Log::new(Level::Error, path.clone()).write(Level::Info, &["skipped".to_string()]);
    assert!(!path.exists());
}
