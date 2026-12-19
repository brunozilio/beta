use crate::workflow::link::refused;
use json::Value;
use sdk::workflow::fields::Fields;
use sdk::workflow::{Span, SpanRef};
use wire::peer::{Answer, Fault};
use wire::workflow::codec::Wire;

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
    at.record(span);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests;
