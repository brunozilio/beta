pub mod anthropic;
pub mod bedrock;
pub mod gemini;
pub mod openai;
pub mod vertex;
pub mod xai;

use sdk::price::{Audio, CacheWrite, Dated, Price, Prices, Rates, Search, SearchUnit, Tier};

pub const PRICE_DATE: &str = "2026-11-23";

pub fn flat(write: f64) -> CacheWrite {
    CacheWrite::Flat(write)
}

pub fn timed(short: f64, long: f64) -> CacheWrite {
    CacheWrite::Timed { short, long }
}

pub fn usd(input: f64, output: f64, cache_read: f64, cache_write: CacheWrite) -> Price {
    Price {
        rates: rates(input, output, cache_read, cache_write),
        tiers: Vec::new(),
        audio: None,
        search: None,
    }
}

fn rates(input: f64, output: f64, cache_read: f64, cache_write: CacheWrite) -> Rates {
    Rates {
        input,
        output,
        cache_read,
        cache_write,
    }
}

pub trait Priced {
    fn over(self, above: u64, input: f64, output: f64, cache_read: f64, write: CacheWrite)
    -> Price;
    fn heard(self, input: f64, cache_read: f64) -> Price;
    fn searched(self, usd: f64, per: SearchUnit) -> Price;
}

impl Priced for Price {
    fn over(
        mut self,
        above: u64,
        input: f64,
        output: f64,
        cache_read: f64,
        write: CacheWrite,
    ) -> Price {
        self.tiers.push(Tier {
            above,
            rates: rates(input, output, cache_read, write),
        });
        self
    }

    fn heard(mut self, input: f64, cache_read: f64) -> Price {
        self.audio = Some(Audio { input, cache_read });
        self
    }

    fn searched(mut self, usd: f64, per: SearchUnit) -> Price {
        self.search = Some(Search { usd, per });
        self
    }
}

pub fn always(price: Price) -> Dated {
    Dated { from: None, price }
}

pub fn from(day: &'static str, price: Price) -> Dated {
    Dated {
        from: Some(day),
        price,
    }
}

pub fn one(model: &str, price: Price) -> (String, Vec<Dated>) {
    (model.to_string(), vec![always(price)])
}

pub fn dated(model: &str, prices: Vec<Dated>) -> (String, Vec<Dated>) {
    (model.to_string(), prices)
}

pub fn merge(parts: Vec<Prices>) -> Prices {
    let mut merged: Vec<(String, Vec<Dated>)> = Vec::new();
    for (model, price) in parts.into_iter().flat_map(|part| part.0) {
        match merged.iter_mut().find(|(known, _)| *known == model) {
            Some(found) => found.1 = price,
            None => merged.push((model, price)),
        }
    }
    Prices(merged)
}

pub fn short_writes(prices: Prices) -> Prices {
    let short = |rates: &mut Rates| {
        if let CacheWrite::Timed { short, .. } = rates.cache_write {
            rates.cache_write = CacheWrite::Flat(short);
        }
    };
    let mut prices = prices;
    for (_, dated) in &mut prices.0 {
        for each in dated {
            short(&mut each.price.rates);
            each.price
                .tiers
                .iter_mut()
                .for_each(|tier| short(&mut tier.rates));
        }
    }
    prices
}

pub fn with_suffixes(prices: Prices, suffixes: &[&str]) -> Prices {
    let mut out = Vec::new();
    for (model, dated) in prices.0 {
        out.push((model.clone(), dated.clone()));
        for suffix in suffixes {
            out.push((format!("{model}-{suffix}"), dated.clone()));
        }
    }
    Prices(out)
}
