use super::{vertex, vertex_partners};
use builtin::ai_providers::prices::{merge, with_suffixes};

#[test]
fn suffixed_tiers_share_the_price_of_their_model() {
    let all = with_suffixes(merge(vec![vertex(), vertex_partners()]), &["low", "high"]);
    let input = |model: &str, day: &str| all.on(model, day).map(|price| price.rates.input);
    assert_eq!(input("gemini-4-argon-high", "2026-12-02"), Some(4.0));
    assert_eq!(input("claude-opus-5-5-low", "2026-12-02"), Some(4.0));
    assert_eq!(input("gemini-4-argon-minimal", "2026-12-02"), None);
}

#[test]
fn cache_writes_are_billed_only_from_the_announced_day() {
    let prices = vertex();
    let write = |day: &str| {
        prices
            .on("gemini-4-neon", day)
            .map(|price| price.rates.cache_write)
    };
    assert_ne!(write("2026-12-02"), write("2027-01-12"));
}
