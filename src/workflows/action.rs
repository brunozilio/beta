use json::Value;

const LONGEST_COMMAND: usize = 8 * 1024;
const LONGEST_PROMPT: usize = 64 * 1024;
const DEFAULT_MODE: &str = "default";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Run(String),
    Agent(String),
    Skill(String),
    Main,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub kind: Kind,
    pub prompt: String,
    pub mode: String,
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn kind(value: &Value, node: &str) -> Result<Kind, String> {
    let given = [
        text(value, "run").map(|run| Kind::Run(run.to_string())),
        text(value, "agent").map(|agent| Kind::Agent(agent.to_string())),
        text(value, "skill").map(|skill| Kind::Skill(skill.to_string())),
    ];
    let mut found = given.into_iter().flatten();
    let first = found.next();
    if found.next().is_some() {
        return Err(format!(
            "the step {node} names more than one of `run`, `agent` and `skill`; keep one"
        ));
    }
    Ok(first.unwrap_or(Kind::Main))
}

fn mode(value: &Value, node: &str) -> Result<String, String> {
    let mode = text(value, "mode").unwrap_or(DEFAULT_MODE);
    crate::modes::named(mode)
        .map(|_| mode.to_string())
        .map_err(|problem| format!("the step {node} cannot run: {problem}"))
}

impl Action {
    pub fn read(value: &Value, node: &str) -> Result<Action, String> {
        if value.as_object().is_none() {
            return Err(format!(
                "the step {node} must be an object with `run`, or a `prompt` and maybe an `agent` or a `skill`"
            ));
        }
        let kind = kind(value, node)?;
        let prompt = text(value, "prompt").unwrap_or("").to_string();
        match &kind {
            Kind::Run(command) if command.len() > LONGEST_COMMAND => {
                return Err(format!(
                    "the command of the step {node} is longer than {} KB; put it in a script",
                    LONGEST_COMMAND / 1024
                ));
            }
            Kind::Run(_) if !prompt.is_empty() => {
                return Err(format!(
                    "the step {node} runs a command and takes no `prompt`; the command reads its input from the environment"
                ));
            }
            Kind::Run(_) => {}
            _ if prompt.is_empty() => {
                return Err(format!(
                    "the step {node} needs a `prompt` that says what the agent does"
                ));
            }
            _ if prompt.len() > LONGEST_PROMPT => {
                return Err(format!(
                    "the prompt of the step {node} is longer than {} KB",
                    LONGEST_PROMPT / 1024
                ));
            }
            _ => {}
        }
        Ok(Action {
            kind,
            prompt,
            mode: mode(value, node)?,
        })
    }
}

#[cfg(test)]
mod tests;
