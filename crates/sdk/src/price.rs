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

#[cfg(test)]
mod tests {
    use super::{CacheWrite, Dated, Price, Prices, Rates};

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
}
