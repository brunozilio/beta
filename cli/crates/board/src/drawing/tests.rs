use super::sealing::{answered, carried, trades};
use super::{answers, latest, on, open, pick, rests, sealed, told, unsealed};
use crate::card::Card;
use crate::testing::parsed;
use crate::value::{list, object, string};
use json::Value;

const INPUT: &str = r#"{"drawing":"a.json","decisions":[{"name":"List","options":["Table","By day"]},{"name":"Filter","options":["Tabs","Search"]},{"name":"Late","options":["Tag","Bar"]}],"asks":["List","Late"],"picks":[null,0,null]}"#;
const ASK: &str = r#"{"id":"q","kind":"ask","ask":"question","status":"pending","drawing":"d","questions":[{"header":"List","text":"List","choices":[{"label":"Table","description":""},{"label":"By day","description":""}],"multi":false},{"header":"Late","text":"Late","choices":[{"label":"Tag","description":""},{"label":"Bar","description":""}],"multi":false}]}"#;

fn tool() -> String {
    format!(r#"{{"id":"d","kind":"tool","name":"DrawScreen","status":"running","input":{INPUT}}}"#)
}

fn asked_by(tool: Value, items: &[Value], questions: &[Value]) -> Option<Value> {
    let questions = Value::Array(questions.to_vec());
    let event = object(vec![("tool", tool), ("questions", questions)]);
    super::asked(items, &event)
}

fn asked(items: &[Value], questions: &[Value]) -> Option<Value> {
    asked_by(string("DrawScreen"), items, questions)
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
fn an_answer_that_never_left_gives_the_drawing_its_former_picks_back() {
    let (mut now, ask) = (card(""), parsed(ASK));
    let body = parsed(r#"{"answers":[["By day"],["Bar"]]}"#);
    let mut reply = crate::asks::answered(&ask, &body).unwrap();
    let seal = sealed(&mut now, &ask, &mut reply);
    assert_eq!(picks(&now), "[1,0,1]");
    unsealed(&mut now, &ask, seal);
    assert_eq!(picks(&now), "[null,0,null]");
}

#[test]
fn an_answer_that_never_left_keeps_a_pick_made_while_it_was_being_sent() {
    for body in [
        r#"{"answers":[["By day"],["Bar"]]}"#,
        r#"{"answers":[["By day"],[]]}"#,
    ] {
        let (mut now, ask) = (card(""), parsed(ASK));
        let mut reply = crate::asks::answered(&ask, &parsed(body)).unwrap();
        let seal = sealed(&mut now, &ask, &mut reply);
        on(&mut now, "d", |item| pick(item, (0, 0)).unwrap()).unwrap();
        unsealed(&mut now, &ask, seal);
        assert_eq!(picks(&now), "[0,0,null]", "{body}");
        assert!(open(&now), "{body}");
    }
}

#[test]
fn a_pick_counts_as_told_only_when_the_answer_sent_carries_it() {
    let whole = |body: &str| {
        let mut now = card("");
        on(&mut now, "d", |item| pick(item, (0, 1)).unwrap()).unwrap();
        on(&mut now, "d", |item| pick(item, (2, 1)).unwrap()).unwrap();
        let ask = parsed(ASK);
        assert_eq!(carried(&now, &ask, (0, 1)), Some(false), "{body}");
        let mut reply = crate::asks::answered(&ask, &parsed(body)).unwrap();
        assert!(now.mark("q", "answered", None));
        sealed(&mut now, &ask, &mut reply);
        assert_eq!(carried(&now, &ask, (0, 1)), None, "{body}");
        now.sign("q", vec![("settled", Value::Number(1.0))]);
        on(&mut now, "d", |item| pick(item, (2, 0)).unwrap()).unwrap();
        [(0, 1), (1, 0), (2, 1)].map(|chosen| carried(&now, &ask, chosen).unwrap())
    };
    let same = r#"{"answers":[["By day"],["Bar"]]}"#;
    assert_eq!(whole(same), [true; 3]);
    let other = r#"{"answers":[["Table"],["Bar"]]}"#;
    assert_eq!(whole(other), [false, true, true]);
    let part = r#"{"answers":[["By day"],[]]}"#;
    assert_eq!(whole(part), [true, true, false]);
    let rest = r#"{"answers":[[],["Bar"]]}"#;
    assert_eq!(whole(rest), [false, true, true]);
    for none in [r#"{"dismiss":true}"#, r#"{"answers":[[],[]]}"#] {
        assert_eq!(whole(none), [false; 3], "{none}");
    }
}

#[test]
fn a_question_with_no_drawing_is_never_looked_up_among_them() {
    let input = r#"{"decisions":[{"name":"List","options":["Table","By day"]}],"picks":[1]}"#;
    let nameless = format!(r#"[{{"kind":"tool","name":"DrawScreen","input":{input}}}]"#);
    let card = Card::blank("c", vec![("items", parsed(&nameless))]);
    let plain = parsed(r#"{"kind":"ask","questions":[{"header":"Pick"}]}"#);
    assert_eq!(told(card.items(), &plain), plain);
    let mut reply = vec![("answers", parsed(r#"[["blue"]]"#))];
    trades(&card, &plain, &mut reply);
    assert_eq!(reply[0].1.to_json(), r#"[["blue"]]"#);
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
    for other in [Value::Null, string("AskUserQuestion")] {
        assert_eq!(asked_by(other, drawing, own), None);
    }
    let whole = Value::Array(own.to_vec()).to_json();
    for (from, to) in [
        (r#""header":"Late""#, r#""header":"Call""#),
        (r#""label":"Bar""#, r#""label":"Dot""#),
    ] {
        let other = parsed(&whole.replace(from, to));
        assert_ne!(other.to_json(), whole);
        assert_eq!(asked(drawing, other.as_array().unwrap()), None);
    }
}

#[test]
fn a_question_on_part_of_a_drawing_never_takes_the_place_of_its_own() {
    let drawing = parsed(&format!("[{}]", tool()));
    let drawing = drawing.as_array().unwrap();
    let own = parsed(ASK);
    let own = list(&own, "questions");
    let turned: Vec<Value> = own.iter().rev().cloned().collect();
    let twice = [own, own].concat();
    for part in [&own[..0], &own[..1], &own[1..], &turned, &twice] {
        assert_eq!(asked(drawing, part), None);
    }
    assert!(asked(drawing, own).is_some());
}

#[test]
fn a_pick_made_before_the_question_comes_changes_nothing_in_which_one_is_its_own() {
    let own = parsed(ASK);
    let own = list(&own, "questions");
    for picks in ["[1,0,null]", "[null,0,1]", "[1,0,1]"] {
        let early = tool().replace("[null,0,null]", picks);
        let drawing = parsed(&format!("[{early}]"));
        let drawing = drawing.as_array().unwrap();
        assert_eq!(asked(drawing, &own[..1]), None, "{picks}");
        assert_eq!(asked(drawing, &own[1..]), None, "{picks}");
        assert!(asked(drawing, own).is_some(), "{picks}");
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
fn of_two_options_given_for_a_decision_the_first_one_said_is_the_pick() {
    for (body, kept) in [
        (r#"{"answers":[["By day","Table"],["Bar"]]}"#, "[1,0,1]"),
        (r#"{"answers":[["Table","By day"],["Bar"]]}"#, "[0,0,1]"),
    ] {
        let (mut now, ask) = (card(""), parsed(ASK));
        let mut reply = crate::asks::answered(&ask, &parsed(body)).unwrap();
        sealed(&mut now, &ask, &mut reply);
        assert_eq!(picks(&now), kept, "{body}");
    }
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
