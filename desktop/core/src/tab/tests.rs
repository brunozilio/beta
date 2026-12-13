use super::*;
use crate::shown::Asked;
use std::sync::mpsc::channel;

fn ask(tab: &mut Tab, multi: bool) -> std::sync::mpsc::Receiver<Option<Vec<Vec<String>>>> {
    let (reply, answer) = channel();
    let choices = vec![
        ("A".to_string(), String::new()),
        ("B".to_string(), String::new()),
    ];
    let questions = vec![Asked {
        header: "H".to_string(),
        text: "?".to_string(),
        choices,
        multi,
        secret: false,
    }];
    tab.take(
        Update::Pending(Pending::Ask { questions, reply }),
        &mut Drained::default(),
    );
    answer
}

#[test]
fn a_line_sent_while_busy_shows_when_its_turn_starts() {
    let mut tab = Tab::new("/nowhere".to_string());
    tab.queued.push_back("segunda".to_string());
    tab.take(Update::Busy(true), &mut Drained::default());
    assert_eq!(
        tab.transcript.items,
        vec![crate::Item::User("segunda".to_string())]
    );
    assert!(tab.queued.is_empty());
}

#[test]
fn one_choice_replaces_the_other_unless_the_question_is_multi() {
    let mut tab = Tab::new("/nowhere".to_string());
    let answer = ask(&mut tab, false);
    tab.toggle(0, false);
    tab.toggle(1, false);
    tab.answer();
    assert_eq!(
        answer.recv().ok().flatten(),
        Some(vec![vec!["B".to_string()]])
    );
    assert!(tab.pending.is_empty());
}

#[test]
fn a_typed_answer_wins_over_the_picked_ones() {
    let mut tab = Tab::new("/nowhere".to_string());
    let answer = ask(&mut tab, true);
    tab.toggle(0, true);
    tab.toggle(1, true);
    tab.type_answer("outra coisa");
    tab.answer();
    assert_eq!(
        answer.recv().ok().flatten(),
        Some(vec![vec!["outra coisa".to_string()]])
    );
}

#[test]
fn a_finished_turn_is_told() {
    let mut tab = Tab::new("/nowhere".to_string());
    let mut drained = Drained::default();
    tab.take(Update::Busy(false), &mut drained);
    assert!(drained.finished);
}
