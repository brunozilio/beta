use super::{Act, of};
use crate::card::{Card, item};
use crate::people::Person;
use crate::routes::Call;
use crate::testing::parsed;
use crate::value::string;
use json::Value;

fn did(route: &str, body: &str, card: Option<&Card>) -> Option<Act> {
    let person = Person::server();
    let call = Call {
        route,
        id: "c1",
        query: "",
        body: parsed(body),
        person: &person,
    };
    of(&call, card)
}

fn asking(kind: &str) -> Card {
    let mut card = Card::blank("c1", Vec::new());
    let fields = vec![
        ("ask", string(kind)),
        ("asked", Value::Number(3.0)),
        ("status", string("pending")),
        ("tool", string("Bash")),
    ];
    card.push(item("ask", fields));
    card
}

#[test]
fn an_answer_is_named_for_what_was_asked() {
    for (kind, body, wanted) in [
        ("permission", r#"{"asked":3,"choice":"yes"}"#, "approve"),
        (
            "permission",
            r#"{"asked":3,"choice":"always"}"#,
            "always allow",
        ),
        ("permission", r#"{"asked":3,"choice":"no"}"#, "deny"),
        ("question", r#"{"asked":3,"answers":[["x"]]}"#, "answer"),
        ("question", r#"{"asked":3,"dismiss":true}"#, "dismiss"),
        ("review", r#"{"asked":3,"verdict":"accept"}"#, "plan accept"),
        ("review", r#"{"asked":3,"verdict":"change"}"#, "plan change"),
        ("permission", r#"{"asked":9,"choice":"yes"}"#, "answer"),
    ] {
        let card = asking(kind);
        let act = did("POST /api/cards/:id/answer", body, Some(&card)).unwrap();
        assert_eq!(act.did, wanted, "{body}");
        let tool = act.fields.contains(&("tool", "Bash".to_string()));
        assert_eq!(tool, kind == "permission" && wanted != "answer");
    }
}

#[test]
fn looking_is_not_an_act_and_a_column_nobody_knows_is_not_repeated() {
    assert_eq!(did("GET /api/cards/:id/diff", "{}", None), None);
    let act = did("POST /api/cards/:id/move", r#"{"column":"<x>"}"#, None).unwrap();
    assert!(act.fields.contains(&("column", String::new())));
}

#[test]
fn a_dialog_is_named_by_its_title_and_not_by_what_was_typed() {
    let mut card = Card::blank("c1", Vec::new());
    let shown = parsed(r#"{"kind":"form","steps":[{"title":"Address"}]}"#);
    card.push(item(
        "dialog",
        vec![("asked", Value::Number(4.0)), ("dialog", shown)],
    ));
    let body = r#"{"asked":4,"value":["https://secret"]}"#;
    let act = did("POST /api/cards/:id/dialog", body, Some(&card)).unwrap();
    assert!(act.fields.contains(&("title", "Address".to_string())));
    assert!(
        act.fields
            .iter()
            .all(|(_, value)| !value.contains("secret"))
    );
}
