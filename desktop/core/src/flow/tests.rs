use super::*;
use crate::transcript::Call;

fn skill(name: &str) -> Item {
    Item::Call(Call {
        name: "Skill".to_string(),
        summary: format!("Skill({name})"),
        preview: None,
        outcome: None,
    })
}

#[test]
fn a_session_without_skills_has_no_flow() {
    assert!(stages(&Transcript::default(), None).is_empty());
}

#[test]
fn the_latest_stage_reached_is_current_and_the_earlier_ones_done() {
    let transcript = Transcript {
        items: vec![skill("story"), skill("spec")],
        ..Transcript::default()
    };
    let states: Vec<State> = stages(&transcript, None)
        .into_iter()
        .map(|each| each.2)
        .collect();
    assert_eq!(&states[..3], &[State::Done, State::Current, State::Ahead]);
}

#[test]
fn a_gate_waiting_marks_the_stage_as_yours() {
    let transcript = Transcript {
        items: vec![skill("spec")],
        ..Transcript::default()
    };
    let (reply, _answer) = std::sync::mpsc::channel();
    let gate = Pending::Review {
        pages: Vec::new(),
        reply,
    };
    assert_eq!(stages(&transcript, Some(&gate))[1].2, State::Waiting);
}

#[test]
fn reported_stages_win_and_carry_the_task() {
    let transcript = Transcript {
        stages: vec![
            ("story".to_string(), String::new()),
            ("commit".to_string(), "x".to_string()),
            ("implement".to_string(), "BETA-42".to_string()),
        ],
        ..Transcript::default()
    };
    let states: Vec<State> = stages(&transcript, None)
        .into_iter()
        .map(|each| each.2)
        .collect();
    assert_eq!(states[3], State::Current);
    assert_eq!(task(&transcript), Some("BETA-42"));
}

#[test]
fn the_cost_comes_from_the_turn_note() {
    let note = "  1.6s · 13.8k de entrada · 4 de saída · 0% do cache · $0.1108 · 6.1 tok/s";
    assert_eq!(cost(note), Some(0.1108));
    assert_eq!(cost("sem custo"), None);
}
