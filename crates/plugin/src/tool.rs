use crate::codec::{Fields, get, interned};
use crate::peer::Peer;
use json::Value;
use json::schema::Schema;
use sdk::{Tool, ToolCtx};
use std::sync::Arc;

pub const RUN: &str = "tool.run";
const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub name: String,
    pub description: String,
    pub schema: Value,
    pub read_only: bool,
    pub edits: bool,
    pub skill: Option<String>,
    pub main_only: bool,
}

fn named(name: &str) -> bool {
    let mut chars = name.chars();
    let starts = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    let rest = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    starts && rest && name.len() <= LONGEST_NAME
}

impl Declared {
    pub fn of(tool: &dyn Tool) -> Declared {
        Declared {
            name: tool.name().to_string(),
            description: tool.description().to_string(),
            schema: tool.schema().to_json(),
            read_only: tool.read_only(),
            edits: tool.edits(),
            skill: tool.skill().map(str::to_string),
            main_only: tool.main_only(),
        }
    }

    pub fn put(&self) -> Value {
        Fields::new()
            .with("name", &self.name)
            .with("description", &self.description)
            .value("schema", self.schema.clone())
            .with("read_only", &self.read_only)
            .with("edits", &self.edits)
            .with("skill", &self.skill)
            .with("main_only", &self.main_only)
            .done()
    }

    pub fn take(value: &Value) -> Result<Declared, String> {
        let name: String = get(value, "name")?;
        if !named(&name) {
            return Err(format!(
                "tools: {name} must start with a letter and hold only letters, digits and _, {LONGEST_NAME} at most"
            ));
        }
        let schema = match value.get("schema") {
            Some(schema @ Value::Object(_)) => schema.clone(),
            _ => return Err(format!("tools: {name} has no schema object")),
        };
        let flag = |key: &str| value.get(key) == Some(&Value::Bool(true));
        Ok(Declared {
            description: get(value, "description")?,
            skill: get(value, "skill")?,
            read_only: flag("read_only"),
            edits: flag("edits"),
            main_only: flag("main_only"),
            schema,
            name,
        })
    }
}

pub fn taken(answer: &Value) -> Result<Vec<Declared>, String> {
    let Some(found) = answer.get("tools") else {
        return Ok(Vec::new());
    };
    let listed = found.as_array().ok_or("tools: expected a list")?;
    listed.iter().map(Declared::take).collect()
}

#[derive(Clone)]
pub struct Remote {
    peer: Arc<Peer>,
    name: &'static str,
    description: &'static str,
    schema: Value,
    read_only: bool,
    edits: bool,
    skill: Option<&'static str>,
    main_only: bool,
}

impl Remote {
    pub fn new(peer: Arc<Peer>, declared: Declared) -> Result<Remote, String> {
        Ok(Remote {
            peer,
            name: interned(&declared.name)?,
            description: interned(&declared.description)?,
            schema: declared.schema,
            read_only: declared.read_only,
            edits: declared.edits,
            skill: declared.skill.as_deref().map(interned).transpose()?,
            main_only: declared.main_only,
        })
    }
}

fn text(answer: &Value) -> Option<String> {
    answer
        .as_str()
        .or_else(|| answer.get("text").and_then(Value::as_str))
        .map(str::to_string)
}

impl Tool for Remote {
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        self.description
    }

    fn schema(&self) -> Schema {
        Schema::Declared(Box::new(self.schema.clone()))
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn edits(&self) -> bool {
        self.edits
    }

    fn skill(&self) -> Option<&'static str> {
        self.skill
    }

    fn main_only(&self) -> bool {
        self.main_only
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let params = Fields::new()
            .with("tool", &self.name.to_string())
            .value("args", args.clone())
            .with("root", &ctx.root.to_string())
            .with("agent", &ctx.agent.to_string())
            .done();
        let serve = |method: &str, params: &Value| crate::lend::answer(ctx, method, params);
        let answer = self.peer.call(RUN, params, None, &serve)?;
        text(&answer).ok_or_else(|| {
            format!(
                "the plugin {} answered the tool {} with something other than text",
                self.peer.name(),
                self.name
            )
        })
    }
}

#[cfg(test)]
mod tests;
