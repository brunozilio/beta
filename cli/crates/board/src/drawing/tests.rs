use super::{answered, answers, asked, latest, open, rests};
use crate::card::Card;
use crate::testing::parsed;
use crate::value::list;
use json::Value;

const INPUT: &str = r#"{"drawing":"a.json","decisions":[{"name":"List","options":["Table","By day"]},{"name":"Filter","options":["Tabs"]},{"name":"Late","options":["Tag","Bar"]}],"picks":[null,0,null]}"#;
const ASK: &str = r#"{"id":"q","kind":"ask","ask":"question","status":"pending","drawing":"d","questions":[{"header":"List","choices":[{"label":"Table"},{"label":"By day"}]},{"header":"Late","choices":[{"label":"Tag"},{"label":"Bar"}]}]}"#;

fn tool() -> String {
    format!(r#"{{"id":"d","kind":"tool","name":"DrawScreen","status":"running","input":{INPUT}}}"#)
}

fn card(more: &str) -> Card {
    let items = format!("[{},{ASK}{more}]", tool());
    Card::blank("c", vec![("items", parsed(&items))])
}

fn picks(card: &Card) -> String {
    let input = latest(card).unwrap().get("input").unwrap();
    input.get("picks").unwrap().to_json()
}

#[test]
fn an_answer_given_elsewhere_fills_the_picks_by_name() {
    let mut now = card("");
    let ask = parsed(ASK);
    assert!(open(&now));
    answered(
        &mut now,
        &ask,
        &[("answers", parsed(r#"[["By day"],["Bar"]]"#))],
    );
    assert_eq!(picks(&now), "[1,0,1]");
    assert!(!open(&now));
}

#[test]
fn only_the_question_of_its_own_decisions_belongs_to_a_drawing_and_only_once() {
    let drawing = parsed(&format!("[{}]", tool()));
    let drawing = drawing.as_array().unwrap();
    let own = parsed(ASK);
    let own = list(&own, "questions");
    let id = Some(Value::String("d".to_string()));
    assert_eq!(asked(drawing, own), id);
    assert_eq!(asked(card("").items(), own), None);
    for other in [
        r#"[]"#,
        r#"[{"header":"Call","choices":[{"label":"Table"},{"label":"By day"}]}]"#,
        r#"[{"header":"List","choices":[{"label":"Table"},{"label":"Cards"}]}]"#,
        r#"[{"header":"List","choices":[{"label":"Table"},{"label":"By day"}]},{"header":"Call","choices":[]}]"#,
    ] {
        let other = parsed(other);
        assert_eq!(asked(drawing, other.as_array().unwrap()), None);
    }
}

#[test]
fn a_drawing_with_every_pick_made_waits_for_nobody() {
    let mut now = card("");
    now.say("state", "waiting");
    assert!(rests(&now));
    let items = now.items_with(|items| Value::Array(items.clone()).to_json());
    let whole = items.replace("[null,0,null]", "[1,0,1]");
    now.set("items", parsed(&whole));
    assert_eq!(picks(&now), "[1,0,1]");
    assert!(!rests(&now));
}

#[test]
fn typed_words_take_the_first_decision_left_open_and_the_drawing_waits_no_more() {
    let mut now = card("");
    let ask = parsed(ASK);
    let given = answers(&now, &ask, "with photos");
    assert_eq!(given.to_json(), r#"[["with photos"],[]]"#);
    answered(&mut now, &ask, &[("answers", given)]);
    assert_eq!(picks(&now), "[null,0,null]");
    assert!(!open(&now));
}

#[test]
fn a_drawing_the_tool_refused_is_no_drawing_and_one_cut_by_a_restart_still_is() {
    let drawn = |status: &str| {
        let more =
            format!(r#",{{"id":"e","kind":"tool","name":"DrawScreen",{status},"input":{INPUT}}}"#);
        let card = card(&more);
        latest(&card).unwrap().get("id").cloned().unwrap()
    };
    assert_eq!(drawn(r#""status":"failed","ok":false"#).as_str(), Some("d"));
    assert_eq!(drawn(r#""status":"failed""#).as_str(), Some("e"));
    assert!(latest(&Card::blank("c", Vec::new())).is_none());
}
