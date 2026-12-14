use crate::hooks::{answer, input};
use crate::link::{field, text};
use crate::seat::{Job, Seat};
use json::Value;
use runtime::Outcome;
use sdk::hook::Event;
use sdk::spend::Spent;
use sdk::{Image, Refusal};
use std::sync::atomic::Ordering;
use wire::codec::{Fields, get};
use wire::peer::{Answer, Fault};

fn outcome(done: &Result<Outcome, Refusal>) -> Value {
    let (said, input, output, ended) = match done {
        Ok(outcome) if outcome.cancelled => {
            (&outcome.text, outcome.input, outcome.output, "cancelled")
        }
        Ok(outcome) => (&outcome.text, outcome.input, outcome.output, "done"),
        Err(refusal) => (&refusal.message, 0, 0, "error"),
    };
    Fields::new()
        .with("text", said)
        .with("input", &input)
        .with("output", &output)
        .with("ended", &ended.to_string())
        .done()
}

fn turned(seat: &mut Seat, work: impl FnOnce(&mut Seat) -> Result<Outcome, Refusal>) -> Answer {
    seat.front.cancelled.store(false, Ordering::SeqCst);
    let window = seat.session.window();
    seat.front.window.store(window, Ordering::SeqCst);
    seat.front
        .emit(Fields::new().with("type", &"turn_start".to_string()).done());
    let done = work(seat);
    let ended = outcome(&done);
    let event = Fields::new()
        .with("type", &"turn_end".to_string())
        .value("outcome", ended.clone());
    seat.front.emit(event.done());
    Ok(ended)
}

pub(crate) fn send(params: &Value) -> Result<Job, Fault> {
    let prompt = params.get("prompt").unwrap_or(&Value::Null);
    let said: String = match prompt.as_str() {
        Some(said) => said.to_string(),
        None => get(prompt, "text").map_err(|error| Fault::from(format!("prompt: {error}")))?,
    };
    let images: Option<Vec<Image>> =
        get(prompt, "images").map_err(|error| Fault::from(format!("prompt.images: {error}")))?;
    let extra = prompt
        .get("extra")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(Box::new(move |seat: &mut Seat| {
        turned(seat, |seat| {
            let images = images.unwrap_or_default();
            seat.session.send_with(&said, extra.as_deref(), images)
        })
    }))
}

pub(crate) fn wake(params: &Value) -> Result<Job, Fault> {
    let said: String = get(params, "text")?;
    Ok(Box::new(move |seat: &mut Seat| {
        turned(seat, |seat| seat.session.wake(&said))
    }))
}

pub(crate) fn fire(params: &Value) -> Result<Job, Fault> {
    let name: String = get(params, "event")?;
    let given = params.get("input").cloned().unwrap_or(Value::Null);
    Ok(Box::new(move |seat: &mut Seat| {
        let event = Event::Custom {
            name: &name,
            input: &given,
        };
        Ok(answer::json(&seat.session.fire(&event)))
    }))
}

pub(crate) fn compact(params: &Value) -> Result<Job, Fault> {
    let focus: Option<String> = get(params, "focus")?;
    Ok(Box::new(move |seat: &mut Seat| {
        let focus = focus.unwrap_or_default();
        let done = seat.session.compact(&focus);
        let compacted = done.map_err(|refusal| Fault::from(refusal.message))?;
        Ok(Value::Bool(compacted))
    }))
}

pub(crate) fn waiting() -> Job {
    Box::new(|seat: &mut Seat| Ok(Value::Bool(seat.session.waiting())))
}

pub(crate) fn messages() -> Job {
    Box::new(|seat: &mut Seat| Ok(input::messages(seat.session.messages())))
}

pub(crate) fn metadata(params: &Value) -> Job {
    let given = params
        .get("metadata")
        .filter(|given| given.as_object().is_some())
        .cloned();
    Box::new(move |seat: &mut Seat| {
        if let Some(given) = given {
            seat.session.set_metadata(given.clone());
            seat.front.link.keep(given);
        }
        Ok(seat.session.metadata())
    })
}

pub(crate) fn add_folder(params: &Value) -> Result<Job, Fault> {
    let folder: String = get(params, "folder")?;
    Ok(Box::new(move |seat: &mut Seat| {
        Ok(Value::Bool(seat.session.add_folder(&folder)))
    }))
}

fn spent(spent: &Spent) -> Value {
    Fields::new()
        .with("part", &spent.part)
        .with("calls", &spent.calls)
        .with("input", &spent.input)
        .with("output", &spent.output)
        .with("cache_read", &spent.cache_read)
        .with("cache_write", &spent.cache_write)
        .with("peak", &spent.peak)
        .with("took_ms", &spent.took)
        .with("credits", &spent.credits)
        .with("cost", &spent.cost)
        .done()
}

pub(crate) fn spend() -> Job {
    Box::new(|seat: &mut Seat| {
        let spend = seat.session.spend();
        let all = |list: Vec<Spent>| Value::Array(list.iter().map(spent).collect());
        let calls = spend.calls().iter().map(sdk::spend::call_json);
        Ok(Fields::new()
            .value("total", spent(&spend.total()))
            .value("by_part", all(spend.parts()))
            .value("by_model", all(spend.models()))
            .value("calls", Value::Array(calls.collect()))
            .done())
    })
}

pub(crate) fn close() -> Job {
    Box::new(|seat: &mut Seat| {
        seat.closing = true;
        Ok(Value::Null)
    })
}

pub(crate) fn session(params: &Value) -> Result<String, Fault> {
    let found = params.get("session").and_then(Value::as_str);
    let found = found
        .ok_or_else(|| Fault::from("session is missing; pass the id session.open answered"))?;
    Ok(found.to_string())
}

pub(crate) fn opened(id: &str) -> Value {
    Value::Object(vec![field("id", text(id))])
}
