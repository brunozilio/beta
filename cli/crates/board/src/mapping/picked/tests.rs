use super::beside;
use crate::testing::{card, parsed};
use json::Value;

const CARD: &str = r#"{"items":[{"id":"d","kind":"tool","name":"Prototype","status":"done","ok":true,"images":["0.png","1.png","2.png","3.png"],"input":{"drawing":"x.json","picks":[1,0],"decisions":[{"name":"List","options":["Table","By day"]},{"name":"Filter","options":["Tabs","Search"]}]}}]}"#;

fn seen(card_of: &str, clusters: &str) -> String {
    let Value::Array(mut clusters) = parsed(clusters) else {
        panic!("clusters are a list");
    };
    beside(&card(card_of), (&mut clusters, 0));
    Value::Array(clusters).to_json()
}

#[test]
fn the_picked_picture_stands_beside_the_first_capture_or_alone() {
    let clusters = r#"[{"files":["a.rs"],"captures":[]},{"files":["b.css"],"captures":[{"before":"b.png","after":"a.png","caption":""}]}]"#;
    let beside = seen(CARD, clusters);
    assert!(
        beside.contains(r#""after":"a.png","caption":"","picked":"2.png""#),
        "{beside}"
    );
    let bare = r#"[{"files":["a.rs"],"captures":[]},{"files":["b.css"],"captures":[]}]"#;
    let alone = seen(CARD, bare);
    let own = r#"{"files":["b.css"],"captures":[{"picked":"2.png","caption":""}]}"#;
    assert!(alone.contains(own), "{alone}");
    assert_eq!(seen("{}", bare), bare);
    let open = CARD.replace("[1,0]", "[1,null]");
    assert_eq!(seen(&open, bare), bare);
}
