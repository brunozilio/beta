use super::{Readers, ordered};

fn models(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

#[test]
fn another_provider_reads_first_then_another_model_of_the_same_one_and_never_the_author() {
    let all = ["a:one", "a:two", "b:one", "c:one"];
    assert_eq!(
        ordered(models(&all), "a:one", ""),
        ["b:one", "c:one", "a:two"]
    );
    assert_eq!(
        ordered(models(&all), "a:one", "c:one"),
        ["c:one", "b:one", "a:two"]
    );
    assert_eq!(ordered(models(&all[..2]), "a:one", ""), ["a:two"]);
    assert!(ordered(models(&all[..1]), "a:one", "a:one").is_empty());
}

#[test]
fn a_task_is_asked_about_until_the_last_person_asking_is_answered() {
    let readers = Readers::default();
    let one = readers.asks("t");
    let other = readers.asks("t");
    assert!(readers.asked("t") && !readers.asked("u"));
    drop(one);
    assert!(readers.asked("t"));
    drop(other);
    assert!(!readers.asked("t"));
}

#[test]
fn a_reader_is_known_until_it_ends_and_none_starts_once_closing() {
    let readers = Readers::default();
    assert!(readers.began("t", "one", 7));
    readers.ended("t", "other");
    assert_eq!(readers.of("t"), Some(7));
    assert_eq!(readers.reading("t", "one"), Some(7));
    assert_eq!(readers.reading("t", "other"), None);
    assert!(readers.late().is_empty());
    let all = readers.close();
    assert_eq!(all, [("t".to_string(), "one".to_string(), 7)]);
    assert_eq!(readers.of("t"), None);
    assert!(!readers.began("t", "two", 8));
}
