use super::{BYPASS, MANUAL, Verdict, answer, pages, review};
use testkit::Rig;

fn reviewed(answered: Option<&str>, pages: &[(String, String)]) -> (Verdict, Rig) {
    let rig = Rig::new().person_answers(answered.map(|said| vec![vec![said.to_string()]]));
    let verdict = review(&rig.front, pages);
    (verdict, rig)
}

fn page(name: &str, text: &str) -> (String, String) {
    (name.to_string(), text.to_string())
}

#[test]
fn a_front_without_a_review_panel_is_asked_each_page_with_the_two_approvals() {
    let (verdict, rig) = reviewed(Some(MANUAL), &[page("", "# Plan\n1. step")]);
    assert_eq!(verdict, Verdict::Manual);
    let asked = rig.front.questions.lock().unwrap().clone();
    assert_eq!(asked[0].0, "Plan");
    assert_eq!(asked[0].1, "# Plan\n1. step");
    assert_eq!(asked[0].2.len(), 2);
    assert_eq!(reviewed(Some(BYPASS), &[page("", "p")]).0, Verdict::Bypass);
}

#[test]
fn a_typed_answer_is_a_change_and_no_answer_dismisses_the_plan() {
    let typed = reviewed(Some("  split step 2 "), &[page("", "p")]).0;
    assert_eq!(typed, Verdict::Change("split step 2".to_string()));
    assert_eq!(reviewed(None, &[page("", "p")]).0, Verdict::Dismissed);
    assert_eq!(reviewed(Some(" "), &[page("", "p")]).0, Verdict::Dismissed);
}

#[test]
fn a_front_with_a_panel_reads_the_pages_back_and_answers_the_verdict() {
    let given = [page("", "the plan"), page("AGENTS.md", "# Orders")];
    let (_, rig) = reviewed(None, &given);
    let asked = rig.front.questions.lock().unwrap().clone();
    let choices: Vec<(String, String)> = asked[0].2.clone();
    let questions: Vec<sdk::Question> = asked
        .iter()
        .map(|(header, text, _, multi)| sdk::Question {
            header,
            text,
            choices: &choices,
            multi: *multi,
        })
        .collect();
    assert_eq!(pages(&questions), Some(given.to_vec()));
    let other = [sdk::Question {
        header: "Pick",
        text: "one",
        choices: &choices[..1],
        multi: false,
    }];
    assert_eq!(pages(&other), None);
    assert_eq!(
        answer(&Verdict::Bypass),
        Some(vec![vec![BYPASS.to_string()]])
    );
    assert_eq!(answer(&Verdict::Dismissed), None);
}
