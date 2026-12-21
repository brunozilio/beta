use super::Asks;
use remote::Answer;

fn answer(id: u64, data: &str) -> Answer {
    Answer {
        id,
        status: 200,
        data: data.to_string(),
        done: false,
    }
}

#[test]
fn an_answer_reaches_its_question_only_from_the_terminal_that_was_asked() {
    let asks = Asks::default();
    let (id, answers) = asks.open(7);
    asks.heard(8, answer(id, "not yours"));
    asks.heard(7, answer(id, "yours"));
    asks.heard(7, answer(id + 1, "nobody asked"));
    let got: Vec<String> = answers.try_iter().map(|each| each.data).collect();
    assert_eq!(got, ["yours"]);
    asks.close(id);
    asks.heard(7, answer(id, "late"));
    assert!(answers.try_recv().is_err());
}
