use super::Kiro;
use sdk::Provider;

#[test]
fn the_newest_claude_models_cost_what_bedrock_lists_for_global_calls() {
    let used = sdk::Usage {
        input: Some(1_000_000),
        cache_read: Some(1_000_000),
        cache_write: Some(1_000_000),
        ..Default::default()
    };
    let cost = |model: &str| Kiro.pricing().cost(model, "2026-12-22", &used);
    assert_eq!(cost("claude-opus-5.6"), Some(9.2));
    assert_eq!(cost("claude-sonnet-5.6"), Some(4.6));
    assert_eq!(cost("claude-fable-5.2"), Some(18.2));
}
