use super::super::JsonFiles;
use sdk::ports::Store;
use testkit::{Memory, said};

fn store(files: &Memory) -> JsonFiles<'_> {
    JsonFiles {
        files,
        home: "/home".to_string(),
    }
}

fn place(store: &JsonFiles, id: &str, root: &str) {
    let record = json::parse(&format!(r#"{{"record":"place","root":"{root}"}}"#)).unwrap();
    store.spend(id, &record).unwrap();
}

#[test]
fn the_list_names_each_conversation_by_its_title_or_its_first_line() {
    let files = Memory::default();
    let store = store(&files);
    store
        .append("0001-a", &[said("first question\nmore")])
        .unwrap();
    store.append("0002-b", &[said("newer")]).unwrap();
    place(&store, "0001-a", "/work");
    place(&store, "0002-b", "/work");
    let listed = store.list("/work");
    assert_eq!(listed[0].id, "0002-b");
    assert_eq!(listed[1].title, "first question");
    store.set_title("0001-a", "Kiro sign-in\n").unwrap();
    assert_eq!(store.list("/work")[1].title, "Kiro sign-in");
    assert!(store.set_title("../x", "t").is_err());
    assert!(store.set_title("0001-a", "  ").is_err());
}

#[test]
fn the_conversation_used_last_comes_first_even_when_it_began_earlier() {
    let files = Memory::default();
    let store = store(&files);
    store.append("1000-old", &[said("resumed later")]).unwrap();
    store.append("2000-new", &[said("left alone")]).unwrap();
    let call = json::parse(r#"{"part":"main","model":"m","at":3000}"#).unwrap();
    store.spend("1000-old", &call).unwrap();
    place(&store, "1000-old", "/work");
    place(&store, "2000-new", "/work");
    let listed = store.list("/work");
    assert_eq!(listed[0].id, "1000-old");
    assert_eq!(listed[0].touched, 3000);
    assert_eq!(listed[1].touched, 2000);
}

#[test]
fn only_the_conversations_begun_in_the_folder_are_listed_there() {
    let files = Memory::default();
    let store = store(&files);
    store.append("0001-a", &[said("here")]).unwrap();
    store.append("0002-b", &[said("elsewhere")]).unwrap();
    store.append("0003-c", &[said("nowhere known")]).unwrap();
    place(&store, "0001-a", "/work");
    place(&store, "0002-b", "/other");
    let ids = |root: &str| {
        store
            .list(root)
            .into_iter()
            .map(|each| each.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("/work"), vec!["0001-a".to_string()]);
    assert_eq!(ids("/other"), vec!["0002-b".to_string()]);
}
