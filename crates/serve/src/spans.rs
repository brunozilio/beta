use crate::link::refused;
use json::Value;
use sdk::fields::Fields;
use sdk::{Span, SpanRef};
use wire::codec::Wire;
use wire::peer::{Answer, Fault};

pub(crate) const METHOD: &str = "telemetry.span";

pub(crate) fn filed(method: &str, params: &Value, at: SpanRef, answering: &str) -> Answer {
    if method != METHOD {
        return refused(method, answering);
    }
    let fields = Fields::of(params, METHOD, &["span"])?;
    let span =
        Span::take(fields.required("span")?).map_err(|error| format!("{METHOD}: {error}"))?;
    if span.id.is_empty() {
        return Err(Fault::from(format!(
            "{METHOD} needs span.id, 16 hex digits of the channel's choosing; give one"
        )));
    }
    if span.trace.is_empty() && at.trace.is_empty() && at.tracer.is_some() {
        return Err(Fault::from(format!(
            "{METHOD} within {answering} needs the span's trace and parent; give them, since the engine has no span to file it under here"
        )));
    }
    at.record(span);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests;
