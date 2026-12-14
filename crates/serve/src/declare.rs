use crate::agent_tool;
use crate::agents::{self, Written};
use crate::link::Link;
use crate::providers;
use crate::tools;
use harness::Parts;
use json::Value;
use sdk::{Agent, Skill, Tool};
use std::sync::Arc;
use wire::peer::Peer;

const ANY: &str = "*";

fn listed<'v>(params: &'v Value, name: &str) -> Result<&'v [Value], String> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(format!("{name} must be a list")),
    }
}

fn events<'v>(params: &'v Value) -> Result<Vec<&'v str>, String> {
    let mut hooks: Vec<&Value> = listed(params, "hooks")?.iter().collect();
    for agent in listed(params, "agents")? {
        hooks.extend(listed(agent, "hooks")?);
    }
    let event = |hook: &&'v Value| hook.get("event").and_then(Value::as_str);
    Ok(hooks.iter().filter_map(event).collect())
}

pub(crate) fn heard(params: &Value, listens: &[String]) -> Result<(), String> {
    let unheard = events(params)?
        .into_iter()
        .find(|event| !listens.iter().any(|each| each == event || each == ANY));
    match unheard {
        Some(event) => Err(format!(
            "a hook listens to {event}, which hello did not name in listens; name every event the channel has hooks for, or `*`"
        )),
        None => Ok(()),
    }
}

pub(crate) fn parts(
    params: &Value,
    peer: &Arc<Peer>,
    link: &Arc<Link>,
) -> Result<Parts<'static>, String> {
    let providers = listed(params, "providers")?.iter();
    let providers = providers.map(|each| providers::instance(each, peer, link));
    let tools = listed(params, "tools")?
        .iter()
        .map(|each| tools::Remote::take(each, link).map(|tool| Box::new(tool) as Box<dyn Tool>));
    let agents = listed(params, "agents")?.iter().map(|each| {
        agents::Declared::take(each, link).map(|agent| Box::new(agent) as Box<dyn Agent>)
    });
    let skills = listed(params, "skills")?
        .iter()
        .map(|each| Written::take(each).map(|skill| Box::new(skill) as Box<dyn Skill>));
    let agent_tool = agent_tool::taken(params)?;
    let parts = Parts {
        providers: providers.collect::<Result<_, _>>()?,
        tools: tools.collect::<Result<_, _>>()?,
        agents: agents.collect::<Result<_, _>>()?,
        skills: skills.collect::<Result<_, _>>()?,
        hooks: agents::hooks_of(params, link)?,
        models: None,
        agent_options: agent_tool.options,
        agent_about: agent_tool.about,
    };
    if parts.agents.is_empty() {
        return Err(
            "a session needs at least one agent: the first one is the person's".to_string(),
        );
    }
    Ok(parts)
}
