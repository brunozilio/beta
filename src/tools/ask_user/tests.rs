use super::*;
use testkit::{Rig, args};

const INPUT: &str = r#"{"questions":[{"header":"Pick","question":"Which?","options":[{"label":"A","description":"first"},{"label":"B","description":"second"}],"multiSelect":true}]}"#;

const TWO: &str = r#"{"questions":[{"header":"Stack","question":"Which stack?","options":[{"label":"Rust","description":""},{"label":"Go","description":""}],"multiSelect":false},{"header":"Store","question":"Which store?","options":[{"label":"SQLite","description":""},{"label":"Postgres","description":""}],"multiSelect":false}]}"#;

fn answers(picked: &[&[&str]]) -> Option<Vec<Vec<String>>> {
    let each = |labels: &&[&str]| labels.iter().map(|label| label.to_string()).collect();
    Some(picked.iter().map(each).collect())
}

#[test]
fn asks_through_the_front_and_returns_the_pick() {
    let rig = Rig::new().person_answers(answers(&[&["B"]]));
    let out = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert_eq!(out, "The person answered:\nWhich? → B");
    let asked = rig.front.questions.lock().unwrap();
    assert_eq!(asked[0].0, "Pick");
    assert_eq!(asked[0].1, "Which?");
    assert_eq!(asked[0].2[1], ("B".to_string(), "second".to_string()));
    assert!(asked[0].3);
}

#[test]
fn several_questions_are_asked_together_and_each_answer_is_named() {
    let rig = Rig::new().person_answers(answers(&[&["Rust"], &[]]));
    let out = AskUser.run(&rig.ctx(), &args(TWO)).unwrap();
    assert_eq!(
        out,
        "The person answered:\nWhich stack? → Rust\nWhich store? → no answer"
    );
    assert_eq!(rig.front.questions.lock().unwrap().len(), 2);
}

#[test]
fn with_no_one_to_answer_the_model_is_told_to_decide_on_its_own() {
    let rig = Rig::new().alone();
    let err = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap_err();
    assert!(err.contains("decide on your own"), "{err}");
    assert!(rig.front.questions.lock().unwrap().is_empty());
}

#[test]
fn no_answer_tells_the_model_what_to_do() {
    let rig = Rig::new().person_answers(None);
    let err = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap_err();
    assert!(err.contains("did not answer"));
}

#[test]
fn a_typed_answer_comes_back_as_written() {
    let rig = Rig::new().person_answers(answers(&[&["Portal do Cliente"]]));
    let out = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert_eq!(out, "The person answered:\nWhich? → Portal do Cliente");
}

#[test]
fn too_many_questions_or_none_say_what_to_pass() {
    let rig = Rig::new();
    let one = r#"{"header":"Q","question":"Q","options":[{"label":"a","description":""},{"label":"b","description":""}],"multiSelect":false}"#;
    let five = format!(r#"{{"questions":[{}]}}"#, [one; 5].join(","));
    let err = AskUser.run(&rig.ctx(), &args(&five)).unwrap_err();
    assert!(err.contains("at most 4"), "{err}");
    let err = AskUser
        .run(&rig.ctx(), &args(r#"{"question":"Q"}"#))
        .unwrap_err();
    assert!(err.contains("questions is missing"), "{err}");
    assert!(rig.front.questions.lock().unwrap().is_empty());
}

#[test]
fn a_choice_without_a_label_is_refused() {
    let rig = Rig::new();
    let err = AskUser
            .run(
                &rig.ctx(),
                &args(r#"{"questions":[{"header":"Q","question":"Q","options":[{"label":""},{"label":"b"}],"multiSelect":false}]}"#),
            )
            .unwrap_err();
    assert!(err.contains("label is empty"));
}

#[test]
fn is_read_only() {
    assert!(AskUser.read_only());
}
