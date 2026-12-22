use super::{openai, sol_promotion};
use sdk::price::CacheWrite;

#[test]
fn the_sol_promotion_ends_on_the_first_of_december() {
    let prices = openai();
    let input = |day: &str| prices.on("gpt-5.6-sol", day).map(|price| price.rates.input);
    assert_eq!(input("2026-11-30"), Some(sol_promotion().rates.input));
    assert_eq!(input("2026-12-01"), Some(5.0));
}

#[test]
fn astra_6_3_costs_more_above_the_long_context_threshold() {
    let prices = openai();
    let price = prices.on("gpt-6.3-astra", "2026-12-22").unwrap();
    let rates = &price.rates;
    assert_eq!(
        (rates.input, rates.output, rates.cache_read),
        (8.0, 40.0, 0.4)
    );
    let long = CacheWrite::Timed {
        short: 10.0,
        long: 20.0,
    };
    assert_eq!(rates.cache_write, long);
    let tier = &price.tiers[0];
    let rates = &tier.rates;
    assert_eq!(tier.above, 272_000);
    assert_eq!(
        (rates.input, rates.output, rates.cache_read),
        (16.0, 60.0, 0.8)
    );
    let long = CacheWrite::Timed {
        short: 20.0,
        long: 40.0,
    };
    assert_eq!(rates.cache_write, long);
}
