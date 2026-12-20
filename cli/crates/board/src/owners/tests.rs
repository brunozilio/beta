use super::{Allowed, Owner};
use crate::card::Card;
use crate::testing::{Scratch, parsed};
use std::path::Path;

fn owner(role: &str) -> Owner {
    let owner = parsed(&format!(r#"{{"id":"ana","name":"Ana","role":"{role}"}}"#));
    Owner::of(&Card::blank("c", vec![("owner", owner)])).unwrap()
}

#[test]
fn what_is_allowed_is_kept_and_a_broken_file_allows_nothing_by_itself() {
    let data = Scratch::new("allowed");
    assert_eq!(Allowed::load(&data.0), Ok(Allowed::default()));
    let kept = Allowed::keep(&data.0, &parsed(r#"{"shared":false,"projects":"yes"}"#)).unwrap();
    assert!(kept.providers && !kept.shared && !kept.projects);
    assert_eq!(Allowed::load(&data.0), Ok(kept));
    data.write("permissions.json", r#"{"tools":true}"#);
    let read = Allowed::load(&data.0).unwrap();
    assert!(read.tools && !read.providers && !read.shared);
    data.write("permissions.json", "{");
    assert!(Allowed::load(&data.0).is_err());
}

#[test]
fn own_accounts_need_a_sandbox_unless_the_person_manages_the_server() {
    let all = Allowed::default();
    let person = all.to(&owner("operator"), false);
    assert!(!person.providers && !person.tools && person.shared);
    assert!(all.to(&owner("operator"), true).providers);
    assert!(all.to(&owner("admin"), false).providers);
    assert!(!owner("").manages && !owner("operator").manages);
}

#[test]
fn each_person_has_a_private_folder_named_without_their_name() {
    let home = Scratch::new("owner");
    let ana = owner("operator");
    let lent = parsed(&ana.lent(&home.0, Allowed::default()).unwrap());
    let folder = ana.folder(&home.0);
    let told = lent.get("folder").and_then(json::Value::as_str);
    assert_eq!(told.map(Path::new), Some(folder.as_path()));
    assert!(folder.is_dir() && !folder.to_string_lossy().ends_with("ana"));
    let other = Owner {
        id: "../ana".to_string(),
        ..ana
    };
    assert_eq!(other.folder(&home.0).parent(), folder.parent());
}
