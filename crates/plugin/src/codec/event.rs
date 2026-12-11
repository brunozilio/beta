use super::Wire;
use super::fields::{Fields, field, get, pairs, pairs_of, text};
use json::Value;
use sdk::{CacheWrites, Event, Frame, Framing, Kind, Modal, Refusal, StopReason, Usage};

fn named(name: &str) -> Value {
    Value::String(name.to_string())
}

impl Wire for Kind {
    fn put(&self) -> Value {
        named(self.as_str())
    }

    fn take(value: &Value) -> Result<Self, String> {
        let all = [
            Kind::Unauthorized,
            Kind::TooLong,
            Kind::Overloaded,
            Kind::Provider,
            Kind::Network,
        ];
        let name = text(value)?;
        all.into_iter()
            .find(|kind| kind.as_str() == name)
            .ok_or_else(|| format!("unknown refusal kind {name}"))
    }
}

impl Wire for Refusal {
    fn put(&self) -> Value {
        Fields::new()
            .with("kind", &self.kind)
            .with("message", &self.message)
            .with("retry_after_ms", &self.retry_after_ms)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Refusal {
            kind: get(value, "kind")?,
            message: get(value, "message")?,
            retry_after_ms: get(value, "retry_after_ms")?,
        })
    }
}

impl Wire for StopReason {
    fn put(&self) -> Value {
        named(self.as_str())
    }

    fn take(value: &Value) -> Result<Self, String> {
        let all = [
            StopReason::EndTurn,
            StopReason::ToolUse,
            StopReason::MaxTokens,
            StopReason::Refusal,
            StopReason::PauseTurn,
        ];
        let name = text(value)?;
        all.into_iter()
            .find(|reason| reason.as_str() == name)
            .ok_or_else(|| format!("unknown stop reason {name}"))
    }
}

impl Wire for Framing {
    fn put(&self) -> Value {
        named(match self {
            Framing::Sse => "sse",
            Framing::Binary => "binary",
            Framing::Ndjson => "ndjson",
        })
    }

    fn take(value: &Value) -> Result<Self, String> {
        match text(value)? {
            "sse" => Ok(Framing::Sse),
            "binary" => Ok(Framing::Binary),
            "ndjson" => Ok(Framing::Ndjson),
            other => Err(format!("unknown framing {other}")),
        }
    }
}

impl Wire for Frame {
    fn put(&self) -> Value {
        match self {
            Frame::Sse { event, data } => Fields::new()
                .value("type", named("sse"))
                .with("event", event)
                .with("data", data),
            Frame::Binary { headers, payload } => Fields::new()
                .value("type", named("binary"))
                .value("headers", pairs(headers))
                .with("payload", payload),
            Frame::Json(item) => Fields::new()
                .value("type", named("json"))
                .with("value", item),
        }
        .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(match text(field(value, "type"))? {
            "sse" => Frame::Sse {
                event: get(value, "event")?,
                data: get(value, "data")?,
            },
            "binary" => Frame::Binary {
                headers: pairs_of(field(value, "headers"))?,
                payload: get(value, "payload")?,
            },
            "json" => Frame::Json(get(value, "value")?),
            other => return Err(format!("unknown frame type {other}")),
        })
    }
}

impl Wire for Modal {
    fn put(&self) -> Value {
        Fields::new()
            .with("input", &self.input)
            .with("output", &self.output)
            .with("cache_read", &self.cache_read)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Modal {
            input: get(value, "input")?,
            output: get(value, "output")?,
            cache_read: get(value, "cache_read")?,
        })
    }
}

impl Wire for CacheWrites {
    fn put(&self) -> Value {
        Fields::new()
            .with("short", &self.short)
            .with("long", &self.long)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(CacheWrites {
            short: get(value, "short")?,
            long: get(value, "long")?,
        })
    }
}

impl Wire for Usage {
    fn put(&self) -> Value {
        let modalities = self
            .modalities
            .iter()
            .map(|(name, modal)| Value::Array(vec![named(name), modal.put()]))
            .collect();
        Fields::new()
            .with("input", &self.input)
            .with("output", &self.output)
            .with("cache_read", &self.cache_read)
            .with("cache_write", &self.cache_write)
            .with("searches", &self.searches)
            .with("cache_writes", &self.cache_writes)
            .value("modalities", Value::Array(modalities))
            .with("credits", &self.credits)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let modality = |item: &Value| match item.as_array() {
            Some([name, modal]) => Ok((text(name)?.to_string(), Modal::take(modal)?)),
            _ => Err("expected a modality and its usage".to_string()),
        };
        let modalities = super::list(field(value, "modalities"))?;
        Ok(Usage {
            input: get(value, "input")?,
            output: get(value, "output")?,
            cache_read: get(value, "cache_read")?,
            cache_write: get(value, "cache_write")?,
            searches: get(value, "searches")?,
            cache_writes: get(value, "cache_writes")?,
            modalities: modalities.iter().map(modality).collect::<Result<_, _>>()?,
            credits: get(value, "credits")?,
        })
    }
}

fn typed(name: &str) -> Fields {
    Fields::new().value("type", named(name))
}

impl Wire for Event {
    fn put(&self) -> Value {
        match self {
            Event::Text(said) => typed("text").with("text", said),
            Event::Thinking(said) => typed("thinking").with("text", said),
            Event::Seal { payload, origin } => typed("seal")
                .with("payload", payload)
                .with("origin", origin),
            Event::Break => typed("break"),
            Event::Block(block) => typed("block").with("block", block),
            Event::ToolInput { name, piece } => {
                typed("tool_input").with("name", name).with("piece", piece)
            }
            Event::Searching { id, query } => {
                typed("searching").with("id", id).with("query", query)
            }
            Event::Searched { id, found } => typed("searched").with("id", id).with("found", found),
            Event::Usage(usage) => typed("usage").with("usage", usage),
            Event::Stop(reason) => typed("stop").with("reason", reason),
            Event::Served(model) => typed("served").with("model", model),
            Event::Error(refusal) => typed("error").with("refusal", refusal),
            Event::Done => typed("done"),
        }
        .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(match text(field(value, "type"))? {
            "text" => Event::Text(get(value, "text")?),
            "thinking" => Event::Thinking(get(value, "text")?),
            "seal" => Event::Seal {
                payload: get(value, "payload")?,
                origin: get(value, "origin")?,
            },
            "break" => Event::Break,
            "block" => Event::Block(get(value, "block")?),
            "tool_input" => Event::ToolInput {
                name: get(value, "name")?,
                piece: get(value, "piece")?,
            },
            "searching" => Event::Searching {
                id: get(value, "id")?,
                query: get(value, "query")?,
            },
            "searched" => Event::Searched {
                id: get(value, "id")?,
                found: get(value, "found")?,
            },
            "usage" => Event::Usage(get(value, "usage")?),
            "stop" => Event::Stop(get(value, "reason")?),
            "served" => Event::Served(get(value, "model")?),
            "error" => Event::Error(get(value, "refusal")?),
            "done" => Event::Done,
            other => return Err(format!("unknown event type {other}")),
        })
    }
}
