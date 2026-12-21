use super::described;
use sdk::Model;

#[test]
fn each_claude_family_says_its_tier_and_another_model_says_nothing() {
    let about = |id: &str| described(Model::new("claude", id, id)).description;
    assert_eq!(
        about("claude-fable-5-2").as_deref(),
        Some("Most capable, for hard multi-step work")
    );
    assert_eq!(
        about("claude-opus-5-5").as_deref(),
        Some("Strong all-rounder for everyday changes")
    );
    assert_eq!(
        about("claude-sonnet-5-5").as_deref(),
        Some("Faster, for well-scoped edits")
    );
    assert_eq!(
        about("claude-haiku-5-5").as_deref(),
        Some("Fastest, for small lookups and summaries")
    );
    assert_eq!(about("claude-instant-1"), None);
    assert_eq!(about("opus-lookalike"), None);
}
