use crate::event::Usage;

const PER: f64 = 1_000_000.0;
const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CacheWrite {
    Flat(f64),
    Timed { short: f64, long: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rates {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: CacheWrite,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    pub above: u64,
    pub rates: Rates,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Audio {
    pub input: f64,
    pub cache_read: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchUnit {
    Query,
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Search {
    pub usd: f64,
    pub per: SearchUnit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    pub rates: Rates,
    pub tiers: Vec<Tier>,
    pub audio: Option<Audio>,
    pub search: Option<Search>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dated {
    pub from: Option<&'static str>,
    pub price: Price,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Prices(pub Vec<(String, Vec<Dated>)>);

impl Price {
    pub fn cost(&self, usage: &Usage) -> f64 {
        let input = usage.input.unwrap_or(0);
        let read = usage.cache_read.unwrap_or(0);
        let write = usage.cache_write.unwrap_or(0);
        let whole = input + read + write;
        let tier = self.tiers.iter().rfind(|tier| whole > tier.above);
        let rates = tier.map_or(&self.rates, |tier| &tier.rates);
        let written = match (rates.cache_write, usage.cache_writes) {
            (CacheWrite::Flat(rate), _) => write as f64 * rate,
            (CacheWrite::Timed { short, long }, Some(split)) => {
                split.short as f64 * short + split.long as f64 * long
            }
            (CacheWrite::Timed { short, .. }, None) => write as f64 * short,
        };
        let spent = input as f64 * rates.input
            + usage.output.unwrap_or(0) as f64 * rates.output
            + read as f64 * rates.cache_read
            + written;
        spent / PER
    }
}

impl Prices {
    pub fn on(&self, model: &str, day: &str) -> Option<&Price> {
        let (_, dated) = self.0.iter().find(|(known, _)| known == model)?;
        dated
            .iter()
            .rfind(|each| each.from.is_none_or(|from| from <= day))
            .map(|each| &each.price)
    }

    pub fn models(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(model, _)| model.as_str())
    }
}

pub fn day(now_ms: i64) -> String {
    let days = now_ms.div_euclid(DAY_MS) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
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
}
