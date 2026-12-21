use super::{Found, SOURCES, listed};
use crate::spaces::Space;
use crate::value::{list, text};
use json::Value;

fn space(key: &str, name: &str) -> Space {
    Space {
        key: key.to_string(),
        name: name.to_string(),
    }
}

#[test]
fn each_source_is_named_and_marked_by_the_server_and_says_whether_it_is_connected() {
    let found = listed([
        Found::of(Some(Ok(vec![space("SHOP", "Shop")]))),
        Found::of(Some(Err("wiki.test answered 401".to_string()))),
        Found::of(None),
    ]);
    let sources = list(&found, "sources");
    assert_eq!(sources.len(), SOURCES.len());
    for (each, source) in sources.iter().zip(SOURCES.iter()) {
        assert_eq!(text(each, "field"), source.field);
        assert_eq!(text(each, "name"), source.name);
        assert!(!text(each, "mark").contains(' '));
    }
    assert!(!text(&sources[0], "mark").is_empty());
    let connected: Vec<Option<&Value>> = sources.iter().map(|each| each.get("connected")).collect();
    let yes = Some(&Value::Bool(true));
    assert_eq!(connected, [yes, yes, Some(&Value::Bool(false))]);
    assert_eq!(
        sources[0].get("spaces").map(Value::to_json).unwrap(),
        r#"[{"key":"SHOP","name":"Shop"}]"#
    );
    assert_eq!(sources[1].get("spaces"), Some(&Value::Null));
    assert_eq!(text(&sources[1], "problem"), "wiki.test answered 401");
    assert_eq!(text(&sources[2], "problem"), "");
}
