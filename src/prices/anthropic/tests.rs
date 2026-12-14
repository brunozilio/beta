use super::anthropic;
use sdk::price::CacheWrite;

#[test]
fn a_model_costs_what_the_vendor_lists_on_a_day() {
    let prices = anthropic();
    let opus = prices.on("claude-opus-5-5", "2026-12-01").map(|p| {
        (
            p.rates.input,
            p.rates.output,
            p.rates.cache_read,
            p.rates.cache_write,
        )
    });
    assert_eq!(
        opus,
        Some((
            4.0,
            20.0,
            0.2,
            CacheWrite::Timed {
                short: 5.0,
                long: 8.0
            }
        ))
    );
    let haiku = prices
        .on("claude-haiku-5-5", "2026-12-01")
        .map(|p| p.tiers.len());
    assert_eq!(haiku, Some(1));
    assert!(prices.on("claude-unknown", "2026-12-01").is_none());
}
