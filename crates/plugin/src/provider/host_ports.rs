use super::param;
use super::ports_wire::index;
use crate::codec::{Wire, pairs_of};
use crate::peer::{Answer, Fault};
use json::Value;
use sdk::Ctx;
use sdk::ports::Handoff;

fn headers(params: &Value) -> Result<Vec<(String, String)>, Fault> {
    pairs_of(params.get("headers").unwrap_or(&Value::Null)).map_err(Fault::from)
}

fn text(params: &Value, name: &str) -> Result<String, Fault> {
    param(params, name)
}

fn slot(params: &Value, name: &str) -> Result<usize, Fault> {
    index(params, name).map_err(Fault::from)
}

fn done(outcome: Result<(), String>) -> Answer {
    outcome.map(|()| Value::Null).map_err(Fault::from)
}

fn put<T: Wire>(outcome: Result<T, String>) -> Answer {
    outcome.map(|value| value.put()).map_err(Fault::from)
}

fn http(ctx: &Ctx, method: &str, params: &Value) -> Answer {
    let url = text(params, "url")?;
    let headers = headers(params)?;
    let reply = match method {
        "http.get" => ctx.http.get(&url, &headers),
        "http.post" => ctx.http.post(&url, &headers, &text(params, "body")?),
        "http.put" => ctx.http.put(&url, &headers, &text(params, "body")?),
        "http.post_within" => {
            let seconds: u64 = param(params, "seconds")?;
            let body = text(params, "body")?;
            ctx.http.post_within(&url, &headers, &body, seconds)
        }
        "http.post_bytes" => {
            let bytes = encoding::base64::decode(&text(params, "body")?)?;
            ctx.http.post_bytes(&url, &headers, &bytes)
        }
        other => return Err(Fault::from(format!("the program lends no {other}"))),
    };
    put(reply)
}

fn callback(ctx: &Ctx, method: &str, params: &Value) -> Answer {
    let callback = ctx.callback;
    match method {
        "callback.listen" => {
            let port: u64 = param(params, "port")?;
            let port = u16::try_from(port).map_err(|_| Fault::from("port: not a port"))?;
            put(callback.listen(port, &text(params, "path")?))
        }
        "callback.handed" => {
            let handoff: Handoff = param(params, "handoff")?;
            put(callback.handed(slot(params, "listener")?, &handoff))
        }
        "callback.next" => {
            let others: Vec<String> = param(params, "others")?;
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            let state = text(params, "state")?;
            put(callback.next(slot(params, "listener")?, &state, &others))
        }
        "callback.code" => put(callback.code(slot(params, "answer")?)),
        "callback.redirect" => {
            done(callback.redirect(slot(params, "answer")?, &text(params, "to")?))
        }
        "callback.finish" => {
            let error: Option<String> = param(params, "error")?;
            done(callback.finish(slot(params, "answer")?, error.as_deref()))
        }
        "callback.cancel" => {
            callback.cancel(param(params, "cancelled")?);
            Ok(Value::Null)
        }
        "callback.cancelled" => Ok(Value::Bool(callback.cancelled())),
        other => Err(Fault::from(format!("the program lends no {other}"))),
    }
}

pub fn answer(ctx: &Ctx, method: &str, params: &Value) -> Answer {
    match method {
        "clock.now_ms" => Ok(Value::Number(ctx.clock.now_ms() as f64)),
        "clock.sleep" => {
            ctx.clock.sleep(param(params, "seconds")?);
            Ok(Value::Null)
        }
        "random.token" => {
            let length: u64 = param(params, "length")?;
            let length = usize::try_from(length).map_err(|_| Fault::from("length: too large"))?;
            Ok(Value::String(ctx.random.token(length)))
        }
        "random.uuid" => Ok(Value::String(ctx.random.uuid())),
        "browser.open" => {
            let code: Option<String> = param(params, "code")?;
            done(ctx.browser.open(&text(params, "url")?, code.as_deref()))
        }
        _ if method.starts_with("http.") => http(ctx, method, params),
        _ if method.starts_with("callback.") => callback(ctx, method, params),
        other => Err(Fault::from(format!("the program lends no {other}"))),
    }
}

pub fn none(method: &str, _params: &Value) -> Answer {
    Err(Fault::from(format!(
        "{method} is not lent to this call; the provider must ask for it where a context is given"
    )))
}
