use super::*;
use std::sync::Mutex;

#[test]
fn a_delivery_reaches_the_program_and_its_answer_goes_back() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    let events: Events = Arc::new(move |delivery: &Delivery| {
        kept.lock().unwrap().push(delivery.clone());
        match delivery.token.as_str() {
            "good" => Ok(()),
            _ => Err(Refused {
                status: 404,
                text: "no such webhook".to_string(),
            }),
        }
    });
    let hello = json::parse(
        r#"{"type":"event","watch":"w","token":"good","headers":[["X-A","1"]],"body":"{}"}"#,
    )
    .unwrap();
    assert_eq!(
        delivered(&events, &hello).to_json(),
        r#"{"type":"accepted"}"#
    );
    assert_eq!(
        seen.lock().unwrap()[0].headers,
        [("X-A".to_string(), "1".to_string())]
    );
    let wrong = json::parse(r#"{"type":"event","watch":"w","token":"bad"}"#).unwrap();
    assert_eq!(
        delivered(&events, &wrong).to_json(),
        r#"{"type":"error","status":404,"text":"no such webhook"}"#
    );
    let broken = json::parse(r#"{"type":"event","headers":[["X-A"]]}"#).unwrap();
    assert!(
        delivered(&events, &broken)
            .to_json()
            .contains(r#""status":400"#)
    );
    assert_eq!(seen.lock().unwrap().len(), 2);
}
