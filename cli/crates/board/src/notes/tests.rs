use super::{ALL, hidden, listed, settled, taken_out};
use crate::projects::Project;
use crate::remembering::Fact;
use crate::testing::parsed;
use crate::value::text;
use json::Value;

fn told(project: &Value) -> String {
    listed(&Project(project.clone()))
}

fn replaces(note: u64, words: &str) -> Fact {
    Fact {
        note: Some(note),
        text: words.to_string(),
    }
}

#[test]
fn what_agents_noted_leaves_the_context_a_person_wrote_and_none_of_it_is_lost() {
    let mut project = parsed(
        r#"{"context":"Prod is in eu-west-1\n- Noted by an earlier agent: uses sh\n\nAsk Ana\n- Noted by an earlier agent: port 80"}"#,
    );
    assert!(taken_out(&mut project));
    assert_eq!(text(&project, "context"), "Prod is in eu-west-1\n\nAsk Ana");
    assert_eq!(told(&project), "1. uses sh\n2. port 80");
    assert!(!taken_out(&mut project));
}

#[test]
fn an_agent_replaces_or_forgets_a_note_by_a_number_that_is_never_used_again() {
    let mut project = parsed("{}");
    let facts = ["commits are Ana's", "tests fail", "uses sh"].map(Fact::new);
    assert!(settled(&mut project, &facts));
    assert!(!settled(&mut project, &[Fact::new("Uses SH")]));
    let changes = [replaces(1, "commits are the agent's"), replaces(3, "")];
    assert!(settled(&mut project, &changes));
    assert_eq!(told(&project), "2. tests fail\n4. commits are the agent's");
    assert!(!settled(&mut project, &[replaces(3, "")]));
    assert!(settled(&mut project, &[replaces(4, ""), Fact::new("x")]));
    assert_eq!(told(&project), "2. tests fail\n5. x");
}

#[test]
fn the_notes_stay_bounded_and_the_oldest_makes_room() {
    let mut project = parsed("{}");
    let facts: Vec<Fact> = (0..50)
        .map(|n| Fact::new(&format!("fact {n:02} {}", "y".repeat(490))))
        .collect();
    assert!(settled(&mut project, &facts));
    let notes = told(&project);
    assert!(notes.chars().count() <= ALL + 1_000);
    assert!(!notes.contains("fact 00") && notes.contains("fact 49"));
}

#[test]
fn a_client_is_never_given_the_notes() {
    let mut project = parsed(r#"{"id":"p","context":"c"}"#);
    settled(&mut project, &[Fact::new("uses sh")]);
    let shown = hidden(project);
    assert_eq!(shown.to_json(), r#"{"id":"p","context":"c"}"#);
}
