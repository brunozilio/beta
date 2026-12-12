use super::*;
use std::sync::Mutex;

struct Asked {
    picks: Option<Vec<Vec<String>>>,
    seen: Mutex<Vec<(String, usize)>>,
}

impl Asked {
    fn picking(pick: Option<&str>) -> Asked {
        Asked {
            picks: pick.map(|text| vec![vec![text.to_string()]]),
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl Front for Asked {
    fn show(&self, _event: &Show) {}

    fn approve(&self, _request: &Request) -> Answer {
        Answer::No
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let mut seen = self.seen.lock().unwrap();
        seen.extend(
            questions
                .iter()
                .map(|each| (each.text.to_string(), each.choices.len())),
        );
        self.picks.clone()
    }

    fn cancelled(&self) -> bool {
        false
    }
}

#[test]
fn a_front_without_a_review_panel_asks_the_plan_as_one_question() {
    let front = Asked::picking(Some(MANUAL));
    assert_eq!(front.review("# Plan\n1. step"), Verdict::Manual);
    assert_eq!(
        front.seen.lock().unwrap().clone(),
        vec![("# Plan\n1. step".to_string(), 2)]
    );
    assert_eq!(Asked::picking(Some(BYPASS)).review("p"), Verdict::Bypass);
}

#[test]
fn a_typed_answer_is_a_change_and_no_answer_dismisses_the_plan() {
    assert_eq!(
        Asked::picking(Some("  split step 2 ")).review("p"),
        Verdict::Change("split step 2".to_string())
    );
    assert_eq!(Asked::picking(None).review("p"), Verdict::Dismissed);
    assert_eq!(Asked::picking(Some(" ")).review("p"), Verdict::Dismissed);
}
