use super::Wire;
use super::fields::{Fields, field, get, interned, list, text};
use json::Value;
use sdk::price::{Audio, CacheWrite, Dated, Price, Prices, Rates, Search, SearchUnit, Tier};

impl Wire for CacheWrite {
    fn put(&self) -> Value {
        match self {
            CacheWrite::Flat(rate) => Value::Number(*rate),
            CacheWrite::Timed { short, long } => {
                Fields::new().with("short", short).with("long", long).done()
            }
        }
    }

    fn take(value: &Value) -> Result<Self, String> {
        match value {
            Value::Number(rate) => Ok(CacheWrite::Flat(*rate)),
            timed => Ok(CacheWrite::Timed {
                short: get(timed, "short")?,
                long: get(timed, "long")?,
            }),
        }
    }
}

impl Wire for Rates {
    fn put(&self) -> Value {
        Fields::new()
            .with("input", &self.input)
            .with("output", &self.output)
            .with("cache_read", &self.cache_read)
            .with("cache_write", &self.cache_write)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Rates {
            input: get(value, "input")?,
            output: get(value, "output")?,
            cache_read: get(value, "cache_read")?,
            cache_write: get(value, "cache_write")?,
        })
    }
}

impl Wire for Tier {
    fn put(&self) -> Value {
        Fields::new()
            .with("above", &self.above)
            .with("rates", &self.rates)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Tier {
            above: get(value, "above")?,
            rates: get(value, "rates")?,
        })
    }
}

impl Wire for Audio {
    fn put(&self) -> Value {
        Fields::new()
            .with("input", &self.input)
            .with("cache_read", &self.cache_read)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Audio {
            input: get(value, "input")?,
            cache_read: get(value, "cache_read")?,
        })
    }
}

impl Wire for Search {
    fn put(&self) -> Value {
        let per = match self.per {
            SearchUnit::Query => "query",
            SearchUnit::Prompt => "prompt",
        };
        Fields::new()
            .with("usd", &self.usd)
            .value("per", Value::String(per.to_string()))
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let per = match text(field(value, "per"))? {
            "query" => SearchUnit::Query,
            "prompt" => SearchUnit::Prompt,
            other => return Err(format!("unknown search unit {other}")),
        };
        Ok(Search {
            usd: get(value, "usd")?,
            per,
        })
    }
}

impl Wire for Price {
    fn put(&self) -> Value {
        Fields::new()
            .with("rates", &self.rates)
            .with("tiers", &self.tiers)
            .with("audio", &self.audio)
            .with("search", &self.search)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Price {
            rates: get(value, "rates")?,
            tiers: get(value, "tiers")?,
            audio: get(value, "audio")?,
            search: get(value, "search")?,
        })
    }
}

impl Wire for Dated {
    fn put(&self) -> Value {
        let from = self.from.map(str::to_string);
        Fields::new()
            .with("from", &from)
            .with("price", &self.price)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let from: Option<String> = get(value, "from")?;
        Ok(Dated {
            from: from.as_deref().map(interned),
            price: get(value, "price")?,
        })
    }
}

impl Wire for Prices {
    fn put(&self) -> Value {
        let each = |(model, dated): &(String, Vec<Dated>)| {
            Value::Array(vec![Value::String(model.clone()), dated.put()])
        };
        Value::Array(self.0.iter().map(each).collect())
    }

    fn take(value: &Value) -> Result<Self, String> {
        let each = |item: &Value| match item.as_array() {
            Some([model, dated]) => Ok((text(model)?.to_string(), Vec::<Dated>::take(dated)?)),
            _ => Err("expected a model and its prices".to_string()),
        };
        Ok(Prices(
            list(value)?.iter().map(each).collect::<Result<_, _>>()?,
        ))
    }
}
