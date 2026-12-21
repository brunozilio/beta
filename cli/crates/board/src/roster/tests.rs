use super::{Known, Roster};
use crate::people::Person;
use crate::testing::Scratch;
use access::Role;

fn person(id: &str, name: &str) -> Person {
    Person {
        id: id.to_string(),
        name: name.to_string(),
        role: Role::Viewer,
        alone: false,
    }
}

#[test]
fn whoever_reaches_the_board_is_kept_once_with_their_latest_name() {
    let folder = Scratch::new("roster");
    let roster = Roster::open(&folder.0).unwrap();
    roster.meet(&person("sso:1", "ana@acme.test"));
    roster.meet(&person("sso:1", "ana@acme.test"));
    roster.meet(&person("bia", "bia"));
    roster.meet(&person("sso:1", "Ana"));
    let again = Roster::open(&folder.0).unwrap();
    let names: Vec<String> = again.all().into_iter().map(|known| known.name).collect();
    assert_eq!(names, ["Ana", "bia"]);
}

#[test]
fn a_roster_it_cannot_read_is_refused_and_a_person_without_an_id_is_not_kept() {
    let folder = Scratch::new("roster-broken");
    folder.write("people.json", "{not json");
    let refused = Roster::open(&folder.0).err().unwrap();
    assert!(refused.contains("fix or remove it"), "{refused}");
    let folder = Scratch::new("roster-empty");
    let roster = Roster::open(&folder.0).unwrap();
    roster.meet(&person("", "nobody"));
    roster.meet(&person(&"x".repeat(201), "long"));
    assert!(roster.all().is_empty());
    let read = Known::read(&crate::testing::parsed(r#"{"id":"a","name":"A"}"#));
    assert_eq!(read.map(|known| known.name), Some("A".to_string()));
}
