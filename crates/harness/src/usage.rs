use crate::session::Parts;
use sdk::{Message, Tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub system: u64,
    pub tools: u64,
    pub agents: u64,
    pub skills: u64,
    pub messages: u64,
    pub window: u64,
}

impl Usage {
    pub fn used(&self) -> u64 {
        self.system + self.tools + self.agents + self.skills + self.messages
    }
}

pub struct Measure<'a> {
    pub parts: &'a Parts<'a>,
    pub messages: &'a [Message],
    pub reported: u64,
    pub window: u64,
}

fn text(text: &str) -> u64 {
    sdk::estimate::text_tokens(text.len())
}

fn tool(tool: &dyn Tool) -> u64 {
    let schema = tool.schema().to_json().to_json();
    sdk::estimate::text_tokens(tool.name().len() + tool.description().len() + schema.len())
}

fn listed<'n>(named: impl Iterator<Item = (&'n str, &'n str)>) -> u64 {
    let line = |(name, about): (&str, &str)| name.len() + about.len() + 5;
    sdk::estimate::text_tokens(named.map(line).sum())
}

pub fn measure(measure: &Measure) -> Usage {
    let parts = measure.parts;
    let main = parts.agents[0].as_ref();
    let system = text(main.instructions());
    let tools = parts.offered(main).into_iter().map(tool).sum();
    let helpers = parts.helpers().into_iter();
    let agents = listed(helpers.map(|each| (each.name(), each.description())));
    let skills = parts.skills_for(main).into_iter();
    let skills = listed(skills.map(|each| (each.name(), each.description())));
    let fixed = system + tools + agents + skills;
    let estimated = sdk::estimate(measure.messages);
    let messages = match measure.reported {
        0 => estimated,
        reported => reported.saturating_sub(fixed).max(estimated),
    };
    Usage {
        system,
        tools,
        agents,
        skills,
        messages,
        window: measure.window,
    }
}
