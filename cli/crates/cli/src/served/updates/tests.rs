use super::{Releases, news, repository};
use board::Updates;

#[test]
fn an_update_is_asked_only_where_the_installer_left_its_unit_and_writes_nothing() {
    let folder = std::env::temp_dir().join(format!("cli-updates-{}", std::process::id()));
    let name = format!("{}-update", sys::brand::name());
    let releases = Releases::at(&folder, &folder);
    assert!(!releases.ready());
    assert!(releases.ask().is_err());
    std::fs::create_dir_all(folder.join(&name)).unwrap();
    std::fs::write(folder.join(format!("{name}.path")), "").unwrap();
    assert!(!releases.ready());
    assert!(releases.ask().is_err());
    let ask = folder.join(&name).join("ask");
    assert!(!ask.exists());
    std::fs::write(&ask, "").unwrap();
    assert!(releases.ready());
    assert_eq!(releases.ask(), Ok(()));
    assert_eq!(std::fs::read(&ask).unwrap(), b"");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_releases_are_the_ones_of_the_program_s_own_repository() {
    let (owner, name) = repository().unwrap();
    assert!(!owner.is_empty() && !name.contains('/'));
}

#[test]
fn the_news_of_a_release_are_what_it_adds_or_mends_in_plain_words() {
    let notes = "- feat(board): pause the queue\n- chore: merge origin/main\n- fix!: keep the draft\nFeat: no\n- test: x";
    assert_eq!(news(notes), ["Pause the queue", "Keep the draft"]);
    assert_eq!(news(&"- feat: a\n".repeat(20)).len(), 6);
    assert!(news("").is_empty());
}
