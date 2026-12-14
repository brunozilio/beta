use super::*;
use builtin::tools::review::MANUAL;
use testkit::{Rig, args};

#[test]
fn an_approved_proposal_says_to_carry_it_out_and_belongs_to_init() {
    let rig = Rig::new().person_answers(Some(vec![vec![MANUAL.to_string()]]));
    let said = Present
            .run(
                &rig.ctx(),
                &args(
                    r##"{"documents":[{"title":"orders/AGENTS.md","content":"# AGENTS.md\n- Run make check"}]}"##,
                ),
            )
            .unwrap();
    assert!(said.contains("approved the proposal"));
    assert_eq!(Present.skill(), Some("init"));
    assert!(!Present.read_only() && !Present.edits());
}

#[test]
fn a_change_asked_or_a_closed_panel_is_said_back() {
    let rig = Rig::new()
        .person_answers(Some(vec![vec!["Keep it under 50 lines".to_string()]]))
        .person_answers(None);
    let input = args(r##"{"documents":[{"title":"AGENTS.md","content":"# AGENTS.md"}]}"##);
    let changed = Present.run(&rig.ctx(), &input).unwrap();
    assert!(changed.contains("Keep it under 50 lines"));
    assert!(
        Present
            .run(&rig.ctx(), &input)
            .unwrap_err()
            .contains("closed the proposal")
    );
}

#[test]
fn every_file_reaches_the_panel_as_its_own_tab() {
    let rig = Rig::new().person_answers(Some(vec![vec![MANUAL.to_string()]]));
    let input = args(
        r##"{"documents":[{"title":"orders/AGENTS.md","content":"# Orders"},{"title":"orders/.githooks/pre-commit","content":"mvn -q verify"}]}"##,
    );
    Present.run(&rig.ctx(), &input).unwrap();
    let asked = rig.front.questions.lock().unwrap().clone();
    let tabs: Vec<(&str, &str)> = asked
        .iter()
        .map(|(header, text, _, _)| (header.as_str(), text.as_str()))
        .collect();
    assert_eq!(
        tabs,
        [
            ("orders/AGENTS.md", "# Orders"),
            ("orders/.githooks/pre-commit", "mvn -q verify")
        ]
    );
    assert!(
        Present
            .run(&rig.ctx(), &args(r#"{"documents":[]}"#))
            .unwrap_err()
            .contains("one {title, content} per file")
    );
}

#[test]
fn a_document_left_unfinished_is_refused_before_the_person_sees_it() {
    let rig = Rig::new().person_answers(Some(vec![vec![MANUAL.to_string()]]));
    for left in [
        "- Environments: TBD",
        "Ask the team which branch",
        "Run `todo` ???",
    ] {
        let input = Value::Object(vec![(
            "documents".into(),
            Value::Array(vec![Value::Object(vec![
                ("title".into(), Value::String("web/AGENTS.md".into())),
                ("content".into(), Value::String(left.into())),
            ])]),
        )]);
        let refused = Present.run(&rig.ctx(), &input).unwrap_err();
        assert!(
            refused.starts_with("web/AGENTS.md still holds"),
            "{refused}"
        );
    }
    assert!(rig.front.questions.lock().unwrap().is_empty());
    assert_eq!(
        unfinished("Keep todos in the tracker; run mvn verify"),
        None
    );
}
