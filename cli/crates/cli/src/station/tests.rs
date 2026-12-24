use super::{Line, Stop, asked};
use json::Value;
use std::sync::mpsc;

fn told(lines: &[&str]) -> (Line<Vec<u8>>, mpsc::Sender<String>) {
    let (sent, answers) = mpsc::channel();
    for line in lines {
        sent.send(line.to_string()).unwrap();
    }
    let line = Line {
        input: Vec::new(),
        answers,
        asked: 1,
    };
    (line, sent)
}

#[test]
fn an_answer_to_a_call_given_up_is_never_taken_for_the_next_one() {
    let (mut line, _open) = told(&[r#"{"id":1,"answer":"old"}"#, r#"{"id":2,"answer":"new"}"#]);
    let answer = line.exchange(("navigate", &Value::Null), &|| false);
    assert!(matches!(answer, Ok(Value::String(said)) if said == "new"));
    let sent = String::from_utf8(line.input).unwrap();
    assert_eq!(sent, "{\"id\":2,\"name\":\"navigate\",\"input\":null}\n");
}

#[test]
fn a_cancelled_call_keeps_the_station_and_a_closed_one_breaks_it() {
    let (mut line, open) = told(&[]);
    let left = line.exchange(("navigate", &Value::Null), &|| true);
    assert!(matches!(left, Err(Stop::Cancelled)));
    drop(open);
    let gone = line.exchange(("navigate", &Value::Null), &|| false);
    assert!(matches!(gone, Err(Stop::Broken)));
}

#[test]
fn only_the_word_alone_starts_a_station() {
    let words = |given: &[&str]| {
        given
            .iter()
            .map(|each| each.to_string())
            .collect::<Vec<_>>()
    };
    assert!(asked(&words(&["station"])));
    assert!(!asked(&words(&["station", "x"])) && !asked(&[]));
}
