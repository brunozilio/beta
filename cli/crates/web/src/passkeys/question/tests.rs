use super::{MOST, Purpose, Questions};

#[test]
fn a_question_is_answered_once_and_only_for_what_it_was_asked() {
    let questions = Questions::default();
    let (token, challenge) = questions.ask(Purpose::Enter).unwrap();
    assert_eq!(questions.take("guess", &Purpose::Enter), None);
    assert_eq!(questions.take(&token, &Purpose::Enter), Some(challenge));
    assert_eq!(questions.take(&token, &Purpose::Enter), None);
    let ana = Purpose::Add("ana".to_string());
    let (token, _) = questions.ask(ana.clone()).unwrap();
    assert_eq!(
        questions.take(&token, &Purpose::Add("bia".to_string())),
        None
    );
    assert_eq!(questions.take(&token, &ana), None);
}

#[test]
fn many_questions_push_out_only_the_oldest() {
    let questions = Questions::default();
    let (first, _) = questions.ask(Purpose::Enter).unwrap();
    let (second, _) = questions.ask(Purpose::Enter).unwrap();
    for _ in 0..MOST - 1 {
        questions.ask(Purpose::Enter).unwrap();
    }
    assert_eq!(questions.take(&first, &Purpose::Enter), None);
    assert!(questions.take(&second, &Purpose::Enter).is_some());
}
