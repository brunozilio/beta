use super::{By, Filter};

#[test]
fn a_filter_is_read_from_the_query_and_a_wrong_one_is_refused() {
    let read = Filter::asked(
        "q=Run&who=sso%3A1&did=task%20move&via=web&outcome=refused&since=10&until=20&by=people",
    )
    .unwrap();
    assert_eq!(
        read,
        Filter {
            words: "run".to_string(),
            who: "sso:1".to_string(),
            did: "task move".to_string(),
            via: "web".to_string(),
            outcome: "refused".to_string(),
            since: Some(10),
            until: Some(20),
            by: By::People,
        }
    );
    assert_eq!(Filter::asked("").unwrap(), Filter::default());
    let long = format!("who={}", "a".repeat(300));
    for wrong in [
        "outcome=maybe",
        "via=Web",
        "since=-1",
        "until=1e9",
        "since=9999999999999999",
        "did=a%0Ab",
        long.as_str(),
    ] {
        assert!(Filter::asked(wrong).is_err(), "{wrong}");
    }
}
