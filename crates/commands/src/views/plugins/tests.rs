use super::line;
use crate::plugins::Plugged;

#[test]
fn a_plugin_line_says_what_it_offers_or_what_went_wrong() {
    let mut plugged = Plugged {
        name: "providers".into(),
        version: "1.0.0".into(),
        description: "More AI providers".into(),
        offers: vec!["claude".into(), "openai".into()],
        problem: None,
    };
    assert_eq!(
        line(&plugged),
        "providers 1.0.0  More AI providers · offers claude, openai"
    );
    plugged.problem = Some("it did not start".into());
    assert!(line(&plugged).ends_with("· it did not start"));
}
