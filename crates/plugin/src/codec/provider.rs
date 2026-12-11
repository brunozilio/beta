use super::Wire;
use super::fields::{
    Fields, field, get, pairs, pairs_of, put_static_pairs, put_static_texts, static_pairs,
    static_text, static_texts, text,
};
use json::Value;
use sdk::{Access, Form, Info, Pricing, Routing, Setting};

impl Wire for Access {
    fn put(&self) -> Value {
        let name = match self {
            Access::Key => "key",
            Access::Browser => "browser",
            Access::Code => "code",
        };
        Value::String(name.to_string())
    }

    fn take(value: &Value) -> Result<Self, String> {
        match text(value)? {
            "key" => Ok(Access::Key),
            "browser" => Ok(Access::Browser),
            "code" => Ok(Access::Code),
            other => Err(format!("unknown access {other}")),
        }
    }
}

fn texted(text: &'static str) -> Value {
    Value::String(text.to_string())
}

impl Wire for Info {
    fn put(&self) -> Value {
        Fields::new()
            .value("id", texted(self.id))
            .value("name", texted(self.name))
            .value("label", texted(self.label))
            .with("access", &self.access)
            .with("rank", &u64::from(self.rank))
            .with("window", &self.window)
            .with("framing", &self.framing)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let rank: u64 = get(value, "rank")?;
        Ok(Info {
            id: static_text(field(value, "id"))?,
            name: static_text(field(value, "name"))?,
            label: static_text(field(value, "label"))?,
            access: get(value, "access")?,
            rank: u32::try_from(rank).map_err(|_| "rank: too large".to_string())?,
            window: get(value, "window")?,
            framing: get(value, "framing")?,
        })
    }
}

impl Wire for Setting {
    fn put(&self) -> Value {
        Value::Array(vec![texted(self.key), texted(self.default)])
    }

    fn take(value: &Value) -> Result<Self, String> {
        match value.as_array() {
            Some([key, default]) => Ok(Setting {
                key: static_text(key)?,
                default: static_text(default)?,
            }),
            _ => Err("expected a setting and its default".to_string()),
        }
    }
}

impl Wire for Routing {
    fn put(&self) -> Value {
        Fields::new()
            .value("owns", put_static_texts(&self.owns))
            .with("serves_all", &self.serves_all)
            .value("aliases", put_static_pairs(&self.aliases))
            .value("tier_models", put_static_pairs(&self.tier_models))
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Routing {
            owns: static_texts(field(value, "owns"))?,
            serves_all: get(value, "serves_all")?,
            aliases: static_pairs(field(value, "aliases"))?,
            tier_models: static_pairs(field(value, "tier_models"))?,
        })
    }
}

impl Wire for Pricing {
    fn put(&self) -> Value {
        Fields::new()
            .with("prices", &self.prices)
            .value("prefixes", put_static_texts(&self.prefixes))
            .value("date", texted(self.date))
            .with("later_discount", &self.later_discount)
            .with("search_price", &self.search_price)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Pricing {
            prices: get(value, "prices")?,
            prefixes: static_texts(field(value, "prefixes"))?,
            date: static_text(field(value, "date"))?,
            later_discount: get(value, "later_discount")?,
            search_price: get(value, "search_price")?,
        })
    }
}

impl Wire for Form {
    fn put(&self) -> Value {
        Fields::new()
            .with("url", &self.url)
            .value("content_type", texted(self.content_type))
            .with("body", &self.body)
            .value("headers", pairs(&self.headers))
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Form {
            url: get(value, "url")?,
            content_type: static_text(field(value, "content_type"))?,
            body: get(value, "body")?,
            headers: pairs_of(field(value, "headers"))?,
        })
    }
}
