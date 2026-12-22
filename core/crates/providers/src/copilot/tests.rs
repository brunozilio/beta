use super::Copilot;
use sdk::{Config, Provider, Tokens, Usage};

#[test]
fn a_classic_token_is_refused_and_a_fine_grained_one_is_taken() {
    let token = |text: &str| Config {
        auth: Some(Tokens {
            access_token: text.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    assert!(Copilot.check(&token("gho_abc")).is_ok());
    assert!(Copilot.check(&token("ghp_classic")).is_err());
    assert!(Copilot.check(&token("")).is_err());
    assert!(Copilot.check(&token("a b")).is_err());
}

#[test]
fn copilot_costs_what_github_lists_under_the_names_copilot_gives() {
    let pricing = Copilot.pricing();
    let cost = |model: &str, usage: Usage| pricing.cost(model, "2026-12-22", &usage);
    let input = |count: u64| Usage {
        input: Some(count),
        ..Usage::default()
    };
    let cached = Usage {
        cache_read: Some(1_000_000),
        cache_write: Some(1_000_000),
        ..Usage::default()
    };
    assert_eq!(cost("claude-opus-5.6", input(1_000_000)), Some(4.0));
    assert_eq!(cost("claude-opus-5.6", cached.clone()), Some(5.2));
    assert_eq!(cost("claude-sonnet-5.6", cached), Some(2.6));
    assert_eq!(cost("gpt-6.3-astra", input(100_000)), Some(0.8));
    assert_eq!(cost("gpt-5.6-luna", input(250_000)), Some(0.1));
    assert_eq!(cost("grok-4.7", input(200_000)), Some(0.4));
    assert_eq!(cost("grok-4.7", input(250_000)), Some(1.0));
    assert_eq!(cost("gemini-helium", input(1_000_000)), Some(1.5));
}
