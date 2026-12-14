use crate::compact;
use crate::prompt;
use crate::session::Parts;
use sdk::{Message, Tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub system: u64,
    pub tools: u64,
    pub agents: u64,
    pub skills: u64,
    pub messages: u64,
    pub buffer: u64,
    pub window: u64,
}

impl Usage {
    pub fn used(&self) -> u64 {
        self.system + self.tools + self.agents + self.skills + self.messages
    }

    pub fn free(&self) -> u64 {
        self.window.saturating_sub(self.used() + self.buffer)
    }
}

pub struct Measure<'a> {
    pub parts: &'a Parts,
    pub mode: usize,
    pub root: &'a str,
    pub messages: &'a [Message],
    pub reported: u64,
    pub window: u64,
    pub limit: u64,
}

fn text(text: &str) -> u64 {
    compact::text_tokens(text.len())
}

fn tool(tool: &dyn Tool) -> u64 {
    let schema = tool.schema().to_json().to_json();
    compact::text_tokens(tool.name().len() + tool.description().len() + schema.len())
}

pub fn measure(measure: &Measure) -> Usage {
    let parts = measure.parts;
    let main = parts.agents[0].as_ref();
    let mode = parts.mode_at(measure.mode).instructions();
    let system = text(&prompt::base(main, measure.root)) + text(mode);
    let tools = parts.offered(main).into_iter().map(tool).sum();
    let agents = text(&prompt::helpers(
        parts.prompts.agents_heading,
        &parts.helpers(),
    ));
    let skills = text(&prompt::skills(
        parts.prompts.skills_heading,
        &parts.skills_for(main),
    ));
    let fixed = system + tools + agents + skills;
    let estimated = compact::estimate(measure.messages);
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
        buffer: measure.window.saturating_sub(measure.limit),
        window: measure.window,
    }
}
