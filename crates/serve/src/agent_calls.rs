use crate::agents::Declared;
use crate::link::Link;
use crate::seat::{Job, Seat};
use harness::Assignment;
use json::Value;
use sdk::{Agent, Message};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use wire::codec::{Fields, get};
use wire::peer::Fault;

fn ready(seat: &Seat) {
    seat.front.cancelled.store(false, Ordering::SeqCst);
}

pub(crate) fn run(params: &Value) -> Result<Job, Fault> {
    let agent: String = get(params, "agent")?;
    let prompt: String = get(params, "prompt")?;
    let label: Option<String> = get(params, "label")?;
    let label = label.unwrap_or_else(|| agent.clone());
    Ok(Box::new(move |seat: &mut Seat| {
        ready(seat);
        let (thread, report) = seat
            .session
            .delegate(seat.front, (&agent, &label), &prompt)?;
        Ok(Fields::new()
            .with("thread", &thread)
            .with("report", &report)
            .done())
    }))
}

pub(crate) fn assign(params: &Value) -> Result<Job, Fault> {
    let agent: String = get(params, "agent")?;
    let label: Option<String> = get(params, "label")?;
    let history: Option<Vec<Message>> = get(params, "history")?;
    let assignment = Assignment {
        thread: get(params, "thread")?,
        label: label.unwrap_or_else(|| agent.clone()),
        agent,
        prompt: get(params, "prompt")?,
        history: history.unwrap_or_default(),
        root: get(params, "root")?,
        model: get(params, "model")?,
        effort: get(params, "effort")?,
    };
    Ok(Box::new(move |seat: &mut Seat| {
        ready(seat);
        let report = seat.session.assign(seat.front, assignment)?;
        Ok(Value::String(report))
    }))
}

pub(crate) fn carry_on(params: &Value) -> Result<Job, Fault> {
    let thread: String = get(params, "thread")?;
    let message: String = get(params, "message")?;
    Ok(Box::new(move |seat: &mut Seat| {
        ready(seat);
        let report = seat.session.carry_on(seat.front, &thread, &message)?;
        Ok(Value::String(report))
    }))
}

pub(crate) fn threads() -> Job {
    Box::new(|seat: &mut Seat| {
        let each = seat.session.threads().into_iter().map(|thread| {
            Fields::new()
                .with("id", &thread.id)
                .with("agent", &thread.agent)
                .with("label", &thread.label)
                .done()
        });
        Ok(Value::Array(each.collect()))
    })
}

pub(crate) fn skill(params: &Value) -> Result<Job, Fault> {
    let skill: String = get(params, "skill")?;
    Ok(Box::new(move |seat: &mut Seat| {
        let known = seat.session.skills().iter().any(|(name, _)| *name == skill);
        if !known {
            return Err(Fault::from(format!(
                "this session has no skill {skill}; give it to an agent of the session"
            )));
        }
        seat.session.arm(&skill);
        Ok(Value::Null)
    }))
}

pub(crate) fn set_task(params: &Value) -> Job {
    let task = params
        .get("task")
        .and_then(Value::as_str)
        .map(str::to_string);
    Box::new(move |seat: &mut Seat| {
        seat.session.set_task(task.as_deref());
        Ok(Value::Null)
    })
}

pub(crate) fn set_agent(params: &Value, link: &Arc<Link>) -> Result<Job, Fault> {
    let given = params.get("agent").cloned().unwrap_or(Value::Null);
    let declared = Declared::take(&given, link)?;
    Ok(Box::new(move |seat: &mut Seat| {
        if let Some(model) = declared.model.clone() {
            seat.session.set_model(&model)?;
        }
        if let Some(effort) = declared.effort.clone() {
            seat.session.set_effort(&effort)?;
        }
        seat.session
            .set_main(Box::new(declared) as Box<dyn Agent>)?;
        Ok(Value::Null)
    }))
}
