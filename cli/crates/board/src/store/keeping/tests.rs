use super::{CHANGED, FILE, Keeping, listed};
use crate::card::Card;
use crate::testing::{Scratch, parsed};
use std::fs;

fn card(id: &str, title: &str) -> Card {
    Card(parsed(&format!(r#"{{"id":"{id}","title":"{title}"}}"#)))
}

fn titles(folder: &Scratch) -> Vec<String> {
    let (_, cards) = Keeping::open(&folder.0).unwrap();
    let titled = |card: &Card| format!("{} {}", card.id(), card.text("title"));
    cards.iter().map(titled).collect()
}

fn alone(folder: &Scratch) -> usize {
    listed(&folder.0.join(CHANGED)).len()
}

#[test]
fn a_changed_task_is_written_alone_and_read_back_over_the_whole_file() {
    let folder = Scratch::new("keeping");
    let (mut keeping, cards) = Keeping::open(&folder.0).unwrap();
    assert!(cards.is_empty() && keeping.aged());
    keeping
        .whole(vec![card("a", "A"), card("../b", "B")])
        .unwrap();
    let whole = folder.read(FILE);
    assert!(!keeping.aged());
    keeping.some(vec![card("../b", "B2")]).unwrap();
    keeping
        .some(vec![card("../b", "B3"), card("c", "C")])
        .unwrap();
    assert_eq!(folder.read(FILE), whole);
    assert_eq!(alone(&folder), 2);
    assert_eq!(titles(&folder)[..2], ["a A", "../b B3"]);
    assert_eq!(titles(&folder)[2..], ["c C"]);
    keeping.whole(vec![card("a", "A")]).unwrap();
    assert_eq!((titles(&folder), alone(&folder)), (vec!["a A".into()], 0));
}

#[test]
fn a_task_written_alone_never_goes_over_a_whole_file_written_after_it() {
    let folder = Scratch::new("keeping-older");
    let (mut keeping, _) = Keeping::open(&folder.0).unwrap();
    keeping.whole(vec![card("a", "A")]).unwrap();
    keeping.some(vec![card("a", "old")]).unwrap();
    folder.write(FILE, r#"[{"id":"a","title":"newer"}]"#);
    assert_eq!(titles(&folder), ["a newer"]);
}

#[test]
fn a_change_cut_in_the_middle_is_left_out_and_the_rest_is_read() {
    let folder = Scratch::new("keeping-cut");
    let (mut keeping, _) = Keeping::open(&folder.0).unwrap();
    keeping.whole(vec![card("a", "A")]).unwrap();
    keeping.some(vec![card("a", "A2")]).unwrap();
    fs::write(folder.0.join(CHANGED).join("0.json"), "{\"of\":").unwrap();
    fs::write(folder.0.join(CHANGED).join("1.json.new"), "x").unwrap();
    assert_eq!(titles(&folder), ["a A2"]);
}

#[test]
fn a_whole_file_that_could_not_be_written_is_tried_again_at_the_next_change() {
    let folder = Scratch::new("keeping-refused");
    let (mut keeping, _) = Keeping::open(&folder.0).unwrap();
    fs::create_dir(folder.0.join(FILE)).unwrap();
    let why = keeping.whole(vec![card("a", "A")]).unwrap_err();
    assert!(why.starts_with("cannot write"), "{why}");
    assert!(keeping.aged());
}
