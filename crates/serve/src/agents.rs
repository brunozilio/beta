use crate::hooks;
use crate::link::Link;
use json::Value;
use sdk::hook::Hook;
use sdk::{Agent, Skill};
use std::sync::Arc;
use wire::codec::get;

pub(crate) struct Declared {
    name: String,
    description: String,
    instructions: String,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    tools: Option<Vec<String>>,
    skills: Option<Vec<String>>,
    subagents: Option<Vec<String>>,
    fork: bool,
    read_only: bool,
    hooks: Vec<Box<dyn Hook>>,
}

fn names(list: &Option<Vec<String>>) -> Option<Vec<&str>> {
    list.as_ref()
        .map(|names| names.iter().map(String::as_str).collect())
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key) == Some(&Value::Bool(true))
}

pub(crate) fn hooks_of(value: &Value, link: &Arc<Link>) -> Result<Vec<Box<dyn Hook>>, String> {
    let declared = hooks::declared_list(value.get("hooks").unwrap_or(&Value::Null))?;
    let remote = declared.into_iter().map(|declared| {
        Box::new(hooks::Remote {
            declared,
            link: Arc::clone(link),
        }) as Box<dyn Hook>
    });
    Ok(remote.collect())
}

impl Declared {
    pub(crate) fn take(value: &Value, link: &Arc<Link>) -> Result<Declared, String> {
        let name: String = get(value, "name")?;
        let named = |error: String| format!("the agent {name}: {error}");
        Ok(Declared {
            description: get(value, "description").map_err(named)?,
            instructions: get(value, "instructions").map_err(named)?,
            model: get(value, "model").map_err(named)?,
            effort: get(value, "effort").map_err(named)?,
            tools: get(value, "tools").map_err(named)?,
            skills: get(value, "skills").map_err(named)?,
            subagents: get(value, "subagents").map_err(named)?,
            fork: flag(value, "fork"),
            read_only: flag(value, "read_only"),
            hooks: hooks_of(value, link).map_err(named)?,
            name,
        })
    }
}

impl Agent for Declared {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn instructions(&self) -> &str {
        &self.instructions
    }

    fn tools(&self) -> Option<Vec<&str>> {
        names(&self.tools)
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }

    fn inherits(&self) -> bool {
        self.fork
    }

    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    fn skills(&self) -> Option<Vec<&str>> {
        names(&self.skills)
    }

    fn subagents(&self) -> Option<Vec<&str>> {
        names(&self.subagents)
    }

    fn hooks(&self) -> &[Box<dyn Hook>] {
        &self.hooks
    }
}

pub(crate) struct Written {
    name: String,
    description: String,
    instructions: String,
    user_invocable: bool,
}

impl Written {
    pub(crate) fn take(value: &Value) -> Result<Written, String> {
        Ok(Written {
            name: get(value, "name")?,
            description: get(value, "description")?,
            instructions: get(value, "instructions")?,
            user_invocable: value.get("user_invocable") != Some(&Value::Bool(false)),
        })
    }
}

impl Skill for Written {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn instructions(&self) -> &str {
        &self.instructions
    }

    fn user_invocable(&self) -> bool {
        self.user_invocable
    }
}
