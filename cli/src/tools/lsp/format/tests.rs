use super::*;
use json::parse;
use testkit::Memory;

fn disk() -> Memory {
    let disk = Memory::default();
    sdk::ports::Files::write(
        &disk,
        "/work/src/A.java",
        "class A {\n    void 🙂run() { go(); }\n}\n",
    )
    .unwrap();
    disk
}

#[test]
fn locations_show_the_place_and_the_trimmed_line_relative_to_the_workspace() {
    let disk = disk();
    let mut sources = Sources::new(&disk, "/work");
    let items = listed(&parse(r#"[
            {"uri":"file:///work/src/A.java","range":{"start":{"line":1,"character":16},"end":{}}},
            {"targetUri":"file:///lib/B.java","targetSelectionRange":{"start":{"line":0,"character":4}}},
            {"uri":"file:///work/src/A.java","range":{"start":{"line":0,"character":6}}}
        ]"#).unwrap());
    assert_eq!(
        locations(&mut sources, &items, 2),
        "src/A.java:2:16  void 🙂run() { go(); }\n/lib/B.java:1:5\n... 1 more; narrow it with a path or a more specific symbol"
    );
    assert_eq!(locations(&mut sources, &[], 5), "nothing found");
}

#[test]
fn document_symbols_are_nested_and_workspace_symbols_carry_their_place() {
    let disk = disk();
    let mut sources = Sources::new(&disk, "/work");
    let tree = listed(&parse(r#"[{"name":"A","kind":5,"selectionRange":{"start":{"line":0,"character":6}},
            "children":[{"name":"run()","kind":6,"selectionRange":{"start":{"line":1,"character":9}}}]}]"#).unwrap());
    assert_eq!(
        symbols(&mut sources, &tree, 10),
        "1 class A\n  2 method run()"
    );
    let flat = listed(&parse(r#"[{"name":"A","kind":5,"location":{"uri":"file:///work/src/A.java","range":{"start":{"line":0,"character":6}}}}]"#).unwrap());
    assert_eq!(symbols(&mut sources, &flat, 10), "src/A.java:1:7 class A");
}

#[test]
fn hover_text_is_taken_from_any_shape_the_server_uses() {
    assert_eq!(
        hover(&parse(r#"{"contents":{"kind":"markdown","value":" void run() "}}"#).unwrap()),
        "void run()"
    );
    assert_eq!(
        hover(&parse(r#"{"contents":["a",{"language":"java","value":"b"}]}"#).unwrap()),
        "a\nb"
    );
    assert_eq!(hover(&Value::Null), "nothing found");
}

#[test]
fn problems_keep_the_wanted_severities_on_one_line_each() {
    let disk = disk();
    let mut sources = Sources::new(&disk, "/work");
    let items = listed(&parse(r#"[
            {"range":{"start":{"line":1,"character":20}},"severity":1,"message":"go cannot\n  be resolved"},
            {"range":{"start":{"line":0,"character":0}},"severity":2,"message":"unused"}
        ]"#).unwrap());
    let uri = "file:///work/src/A.java";
    assert_eq!(
        problems(&mut sources, uri, &items, 1, 5).as_deref(),
        Some("src/A.java:2:20 error: go cannot be resolved")
    );
    assert_eq!(
        problems(&mut sources, uri, &items, 2, 5)
            .unwrap()
            .lines()
            .count(),
        2
    );
    assert_eq!(problems(&mut sources, uri, &[], 1, 5), None);
}
