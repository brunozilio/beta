use super::advisor_tool::AdvisorTool;
use super::agent_tool::AgentTool;
use super::agents_tool::AgentsTool;
use super::message_tool::MessageTool;
use super::skill_tool::SkillTool;
use super::web_tool::{WebFetchTool, WebSearchTool};
use super::{Engine, Part};
use sdk::Tool;

pub(super) struct Kit<'e> {
    helper: AgentTool<'e>,
    message: MessageTool<'e>,
    agents: AgentsTool<'e>,
    skill: SkillTool<'e>,
    advisor: AdvisorTool<'e>,
    fetch: WebFetchTool<'e>,
    search: WebSearchTool<'e>,
}

impl<'e> Kit<'e> {
    pub(super) fn new(engine: &'e Engine<'e>) -> Self {
        Kit {
            helper: AgentTool { engine },
            message: MessageTool { engine },
            agents: AgentsTool { engine },
            advisor: AdvisorTool { engine },
            fetch: WebFetchTool { engine },
            search: WebSearchTool { engine },
            skill: SkillTool {
                parts: engine.parts,
                gate: engine.gate,
            },
        }
    }

    pub(super) fn add<'k>(&'k self, tools: &mut Vec<&'k dyn Tool>, part: Part, engine: &Engine) {
        if part == Part::Main {
            if !engine.parts.helpers().is_empty() {
                tools.push(&self.helper);
            }
            tools.push(&self.message);
            tools.push(&self.agents);
            tools.push(&self.advisor);
        }
        if !engine.parts.skills.is_empty() {
            tools.push(&self.skill);
        }
        tools.push(&self.fetch);
        tools.push(&self.search);
    }
}
