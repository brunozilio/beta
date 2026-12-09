use super::{Priced, always, dated, flat, from, one, timed, usd};
use sdk::price::{CacheWrite, Price, Prices};

pub const OPENAI_PRICE_DATE: &str = "2026-11-30";

fn written(input: f64) -> CacheWrite {
    timed(input * 1.25, input * 2.5)
}

pub fn sol_promotion() -> Price {
    usd(4.0, 20.0, 0.4, written(4.0)).over(272_000, 8.0, 30.0, 0.8, written(8.0))
}

pub fn openai() -> Prices {
    let tiered = |i: f64, o: f64, r: f64, ti: f64, to: f64, tr: f64| {
        usd(i, o, r, written(i)).over(272_000, ti, to, tr, written(ti))
    };
    let mut table = vec![
        one("gpt-6.2-astra", tiered(8.0, 40.0, 0.4, 16.0, 60.0, 0.8)),
        one("gpt-6.2-sol", tiered(2.0, 10.0, 0.1, 4.0, 15.0, 0.2)),
        one("gpt-6-astra", tiered(10.0, 50.0, 1.0, 20.0, 75.0, 2.0)),
        one("gpt-6-sol", tiered(2.0, 10.0, 0.2, 4.0, 15.0, 0.4)),
        one("gpt-6.1-sol", tiered(2.0, 10.0, 0.1, 4.0, 15.0, 0.2)),
        one("gpt-6.1-terra", tiered(1.0, 5.0, 0.05, 2.0, 7.5, 0.1)),
        one("gpt-6-luna", tiered(0.1, 0.5, 0.01, 0.2, 0.75, 0.02)),
    ];
    let later = usd(5.0, 30.0, 0.5, written(5.0)).over(272_000, 10.0, 45.0, 1.0, written(10.0));
    table.push(dated(
        "gpt-5.6-sol",
        vec![always(sol_promotion()), from("2026-12-01", later)],
    ));
    table.push(one("gpt-5.6-terra", tiered(2.0, 12.0, 0.2, 4.0, 18.0, 0.4)));
    table.push(one("gpt-5.6-luna", tiered(0.2, 1.2, 0.02, 0.4, 1.8, 0.04)));
    table.push(one(
        "gpt-5.5",
        usd(5.0, 30.0, 0.5, flat(0.0)).over(272_000, 10.0, 45.0, 1.0, flat(0.0)),
    ));
    table.push(one(
        "gpt-5.4",
        usd(2.5, 15.0, 0.25, flat(0.0)).over(272_000, 5.0, 22.5, 0.5, flat(0.0)),
    ));
    table.push(one("gpt-5.4-mini", usd(0.75, 4.5, 0.075, flat(0.0))));
    table.push(one("gpt-5.4-nano", usd(0.2, 1.25, 0.02, flat(0.0))));
    table.push(one("gpt-5.3-codex", usd(1.75, 14.0, 0.175, flat(0.0))));
    Prices(table)
}

#[cfg(test)]
mod tests {
    use super::{openai, sol_promotion};

    #[test]
    fn the_sol_promotion_ends_on_the_first_of_december() {
        let prices = openai();
        let input = |day: &str| prices.on("gpt-5.6-sol", day).map(|price| price.rates.input);
        assert_eq!(input("2026-11-30"), Some(sol_promotion().rates.input));
        assert_eq!(input("2026-12-01"), Some(5.0));
    }
}
