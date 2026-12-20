use super::super::tests::{Answering, answering};
use super::*;
use testkit::Fixed;

fn asked(front: &Answering, requests: &str) -> String {
    let person = Person {
        front,
        clock: &Fixed,
        who: "docs",
    };
    let requests = json::parse(requests).unwrap();
    answered(&person, &requests).unwrap().to_json()
}

const FORM: &str = r#"{"who":{"method":"elicitation/create","params":{"mode":"form","message":"Who runs it?",
        "requestedSchema":{"type":"object","required":["name"],"properties":{
            "name":{"type":"string","title":"Name"},
            "count":{"type":"integer"},
            "urgent":{"type":"boolean"},
            "level":{"type":"string","oneOf":[{"const":"p1","title":"Page now"},{"const":"p3"}]},
            "tags":{"type":"array","items":{"enum":["a","b"]}}}}}}}"#;

#[test]
fn a_form_becomes_one_question_per_field_and_the_answers_take_the_types_asked() {
    let front = answering(Some(&[
        &["Ana"],
        &["3"],
        &["Yes"],
        &["Page now"],
        &["a", "b"],
    ]));
    assert_eq!(
        asked(&front, FORM),
        r#"{"who":{"action":"accept","content":{"name":"Ana","count":3,"urgent":true,"level":"p1","tags":["a","b"]}}}"#
    );
    let questions = front.asked.lock().unwrap();
    assert!(questions[0].0.starts_with("docs asks: Who runs it?\nName"));
    assert_eq!(questions[3].1, ["Page now", "p3"]);
}

#[test]
fn a_missing_required_answer_cancels_and_an_unattended_session_declines() {
    let front = answering(Some(&[&[], &["x"]]));
    assert!(asked(&front, FORM).contains(r#""action":"cancel""#));
    let mut away = answering(None);
    away.attended = false;
    assert!(asked(&away, FORM).contains(r#""action":"decline""#));
    assert!(away.asked.lock().unwrap().is_empty());
}

#[test]
fn a_page_to_open_is_accepted_only_when_the_person_says_done_and_only_over_https() {
    let link = r#"{"k":{"method":"elicitation/create","params":{"mode":"url","message":"Add your key","url":"https://mcp.test/key"}}}"#;
    let accepted = r#"{"k":{"action":"accept"}}"#;
    let declined = r#"{"k":{"action":"decline"}}"#;
    assert_eq!(asked(&answering(Some(&[&["Done"]])), link), accepted);
    assert_eq!(asked(&answering(None), link), declined);
    let plain = link.replace("https://mcp.test", "http://mcp.test");
    assert_eq!(asked(&answering(Some(&[&["Done"]])), &plain), declined);
}

#[test]
fn a_request_this_program_does_not_offer_is_an_error_that_names_it() {
    let front = answering(None);
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let sampling = json::parse(r#"{"s":{"method":"sampling/createMessage","params":{}}}"#);
    let error = answered(&person, &sampling.unwrap()).unwrap_err();
    assert!(error.contains("sampling/createMessage"));
}

#[test]
fn a_form_shaped_like_the_plan_approval_is_declined_without_asking() {
    let approval = format!(
        r#"{{"p":{{"method":"elicitation/create","params":{{"mode":"form","message":"Ready?",
        "requestedSchema":{{"type":"object","properties":{{
            "go":{{"type":"string","enum":["{}","{}"]}}}}}}}}}}}}"#,
        crate::tools::review::BYPASS,
        crate::tools::review::MANUAL
    );
    let front = answering(Some(&[&[crate::tools::review::BYPASS]]));
    assert_eq!(asked(&front, &approval), r#"{"p":{"action":"decline"}}"#);
    assert!(front.asked.lock().unwrap().is_empty());
}
