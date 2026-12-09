use super::{Priced, one, timed, usd};
use sdk::price::{CacheWrite, Prices};

pub const ANTHROPIC_PRICE_DATE: &str = "2026-11-30";

fn written(input: f64) -> CacheWrite {
    timed(input * 1.25, input * 2.0)
}

pub fn anthropic() -> Prices {
    let rows = [
        ("claude-fable-5-2", 8.0, 40.0, 0.2),
        ("claude-mythos-5-2", 8.0, 40.0, 0.2),
        ("claude-fable-5-1", 10.0, 50.0, 0.25),
        ("claude-mythos-5-1", 10.0, 50.0, 0.25),
        ("claude-fable-5", 10.0, 50.0, 1.0),
        ("claude-mythos-5", 10.0, 50.0, 1.0),
        ("claude-opus-5-5", 4.0, 20.0, 0.2),
        ("claude-opus-5", 5.0, 25.0, 0.5),
        ("claude-opus-4-8", 5.0, 25.0, 0.5),
        ("claude-opus-4-7", 5.0, 25.0, 0.5),
        ("claude-opus-4-6", 5.0, 25.0, 0.5),
        ("claude-opus-4-5", 5.0, 25.0, 0.5),
        ("claude-opus-4-1", 15.0, 75.0, 1.5),
        ("claude-sonnet-5-5", 2.0, 10.0, 0.1),
        ("claude-sonnet-5", 2.0, 10.0, 0.2),
        ("claude-sonnet-4-6", 3.0, 15.0, 0.3),
        ("claude-sonnet-4-5", 3.0, 15.0, 0.3),
    ];
    let mut table: Vec<_> = rows
        .iter()
        .map(|(model, input, output, read)| {
            one(model, usd(*input, *output, *read, written(*input)))
        })
        .collect();
    let haiku = usd(0.1, 0.5, 0.01, written(0.1)).over(100_000, 0.5, 2.5, 0.05, written(0.5));
    table.push(one("claude-haiku-5-5", haiku));
    table.push(one("claude-haiku-4-5", usd(1.0, 5.0, 0.1, written(1.0))));
    Prices(table)
}

#[cfg(test)]
mod tests {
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
}
