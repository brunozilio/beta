use super::Wire;
use super::fields::{
    Fields, field, get, pairs, pairs_of, put_static_texts, static_text, static_texts, text,
};
use json::Value;
use sdk::{Access, Form, Info, Pricing, Setting};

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
            .with("window", &self.window)
            .with("framing", &self.framing)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Info {
            id: static_text(field(value, "id"))?,
            name: static_text(field(value, "name"))?,
            label: static_text(field(value, "label"))?,
            access: get(value, "access")?,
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

impl Wire for Pricing {
    fn put(&self) -> Value {
        Fields::new()
            .with("prices", &self.prices)
            .value("prefixes", put_static_texts(&self.prefixes))
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Pricing {
            prices: get(value, "prices")?,
            prefixes: static_texts(field(value, "prefixes"))?,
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
