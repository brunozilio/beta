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

#[test]
fn the_models_of_the_5_6_generation_cost_what_the_page_lists() {
    let prices = anthropic();
    let rates = |model: &str| {
        let price = prices.on(model, "2026-12-22")?;
        let rates = price.rates;
        Some((
            rates.input,
            rates.output,
            rates.cache_read,
            rates.cache_write,
        ))
    };
    let written = |short, long| CacheWrite::Timed { short, long };
    assert_eq!(
        rates("claude-opus-5-6"),
        Some((4.0, 20.0, 0.2, written(5.0, 8.0)))
    );
    assert_eq!(
        rates("claude-sonnet-5-6"),
        Some((2.0, 10.0, 0.1, written(2.5, 4.0)))
    );
}
