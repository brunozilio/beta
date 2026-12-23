use super::{bare, plain, provider};

#[test]
fn a_model_is_the_same_through_every_account() {
    for given in [
        "claude:claude-opus-5-6",
        "kiro:claude-opus-5.6",
        "compatible:anthropic/claude-opus-5.6",
        "claude:claude-opus-5-6-20261101",
    ] {
        assert_eq!(plain(given), "claude-opus-5-6", "{given}");
    }
    assert_ne!(plain("openai:gpt-5.2"), plain("openai:gpt-5.2-codex"));
}

#[test]
fn a_model_that_was_not_recorded_is_named_as_none() {
    assert_eq!((plain("").as_str(), provider("")), ("-", "-"));
    assert_eq!((provider("kiro:auto"), bare("kiro:auto")), ("kiro", "auto"));
}
