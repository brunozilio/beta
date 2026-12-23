use super::glimpse;
use crate::testing::parsed;
use crate::value::{list, text};
use json::Value;

const WORKING: &str = r##"{"id":"c1","title":"Ship it","description":"long","state":"running","planState":"accepted","plan":"# P","threads":[{"id":"t"}],"items":[
 {"id":"1","kind":"user","text":"the words","images":["a.png"],"at":1},
 {"id":"2","kind":"thought","text":"hidden","at":2},
 {"id":"3","kind":"tool","name":"Bash","input":{"command":"ls"},"output":"OUTPUT","at":3},
 {"id":"4","kind":"plan","plan":"# P","at":4},
 {"id":"5","kind":"ask","ask":"question","status":"answered","questions":[{"text":"Q"}],"at":5},
 {"id":"6","kind":"error","text":"first","at":6},
 {"id":"7","kind":"error","text":"second","at":7},
 {"id":"8","kind":"result","text":"done\nand more","at":8},
 {"id":"9","kind":"tool","name":"Write","input":{"file_path":"a.rs","content":"CONTENT"},"output":"OUTPUT","at":9}]}"##;

fn ids(card: &Value) -> Vec<&str> {
    let items = list(card, "items").iter();
    items.map(|item| text(item, "id")).collect()
}

#[test]
fn a_glimpse_leaves_out_what_only_the_conversation_shows() {
    let card = glimpse(&parsed(WORKING));
    assert_eq!(ids(&card), ["1", "4", "5", "7", "8", "9"]);
    let told = card.to_json();
    for word in [
        "OUTPUT",
        "CONTENT",
        "hidden",
        "the words",
        "and more",
        "long",
        "\"Q\"",
    ] {
        assert!(!told.contains(word), "{word}");
    }
    assert!(told.contains("a.png") && told.contains("a.rs") && told.contains("Ship it"));
    assert_eq!(card.get("glimpse"), Some(&Value::Bool(true)));
    assert_eq!(text(&card, "plan"), "");
}

#[test]
fn a_glimpse_keeps_whole_what_waits_for_the_person() {
    let card = parsed(
        r##"{"id":"c1","state":"waiting","planState":"pending","plan":"# P","items":[
        {"id":"1","kind":"tool","name":"DrawScreen","input":{"drawing":true,"decisions":[]},"at":1},
        {"id":"2","kind":"ask","ask":"question","status":"pending","drawing":"1","questions":[{"text":"Q"}],"at":2},
        {"id":"3","kind":"plan","plan":"# P","at":3}]}"##,
    );
    let shown = glimpse(&card);
    assert_eq!(list(&shown, "items"), list(&card, "items"));
    assert_eq!(text(&shown, "plan"), "# P");
}
