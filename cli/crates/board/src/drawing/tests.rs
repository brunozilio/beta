use super::{answered, answers, asked, latest, open};
use crate::card::Card;
use crate::testing::parsed;
use json::Value;

const INPUT: &str = r#"{"drawing":"a.json","decisions":[{"name":"List","options":["Table","By day"]},{"name":"Filter","options":["Tabs"]},{"name":"Late","options":["Tag","Bar"]}],"picks":[null,0,null]}"#;
const ASK: &str = r#"{"id":"q","kind":"ask","ask":"question","status":"pending","drawing":"d","questions":[{"header":"List"},{"header":"Late"}]}"#;

fn card(more: &str) -> Card {
    let items = format!(
        r#"[{{"id":"d","kind":"tool","name":"DrawScreen","status":"running","input":{INPUT}}},{ASK}{more}]"#
    );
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
    assert_eq!(asked(now.items()), Some(Value::String("d".to_string())));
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
fn a_drawing_whose_question_is_over_holds_no_plan() {
    let mut now = card("");
    assert!(open(&now));
    now.mark("q", "expired", None);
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
