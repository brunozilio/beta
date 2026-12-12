use super::{CacheWrite, DAY_MS, Dated, Price, Prices, Rates, Tier, day};
use crate::event::{CacheWrites, Usage};

fn price(input: f64) -> Price {
    Price {
        rates: Rates {
            input,
            output: 0.0,
            cache_read: 0.0,
            cache_write: CacheWrite::Flat(0.0),
        },
        tiers: Vec::new(),
        audio: None,
        search: None,
    }
}

#[test]
fn the_latest_price_started_by_the_day_applies() {
    let prices = Prices(vec![(
        "model".to_string(),
        vec![
            Dated {
                from: None,
                price: price(1.0),
            },
            Dated {
                from: Some("2026-12-01"),
                price: price(2.0),
            },
        ],
    )]);
    assert_eq!(
        prices.on("model", "2026-11-30").map(|p| p.rates.input),
        Some(1.0)
    );
    assert_eq!(
        prices.on("model", "2026-12-01").map(|p| p.rates.input),
        Some(2.0)
    );
    assert!(prices.on("other", "2026-12-01").is_none());
}

fn opus() -> Price {
    Price {
        rates: Rates {
            input: 4.0,
            output: 20.0,
            cache_read: 0.4,
            cache_write: CacheWrite::Timed {
                short: 5.0,
                long: 8.0,
            },
        },
        tiers: Vec::new(),
        audio: None,
        search: None,
    }
}

fn used(input: u64, output: u64, read: u64, write: u64) -> Usage {
    Usage {
        input: Some(input),
        output: Some(output),
        cache_read: Some(read),
        cache_write: Some(write),
        ..Usage::default()
    }
}

fn near(cost: f64, wanted: f64) -> bool {
    (cost - wanted).abs() < 1e-9
}

#[test]
fn a_call_costs_each_kind_of_token_at_its_rate_per_million() {
    let price = opus();
    assert!(near(price.cost(&used(1_000_000, 0, 0, 0)), 4.0));
    assert!(near(price.cost(&used(0, 1_000_000, 0, 0)), 20.0));
    assert!(near(price.cost(&used(0, 0, 1_000_000, 0)), 0.4));
    assert!(near(price.cost(&used(0, 0, 0, 1_000_000)), 5.0));
    assert!(near(price.cost(&Usage::default()), 0.0));
}

#[test]
fn cache_writes_split_by_lifetime_cost_at_their_own_rates() {
    let mut usage = used(0, 0, 0, 3_000_000);
    usage.cache_writes = Some(CacheWrites {
        short: 1_000_000,
        long: 2_000_000,
    });
    assert!(near(opus().cost(&usage), 5.0 + 16.0));
}

#[test]
fn a_long_prompt_is_charged_at_the_tier_above_its_size() {
    let mut price = opus();
    let mut rates = price.rates;
    rates.input = 8.0;
    price.tiers.push(Tier {
        above: 200_000,
        rates,
    });
    assert!(near(price.cost(&used(200_000, 0, 0, 0)), 0.8));
    assert!(near(
        price.cost(&used(100_000, 0, 100_001, 0)),
        0.8 + 0.040_000_4
    ));
}

#[test]
fn a_day_is_read_from_the_clock_in_utc() {
    assert_eq!(day(0), "1970-01-01");
    assert_eq!(day(1_700_000_000_123), "2023-11-14");
    assert_eq!(day(951_782_400_000), "2000-02-29");
    assert_eq!(day(-DAY_MS), "1969-12-31");
}
