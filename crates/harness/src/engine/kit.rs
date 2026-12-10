use super::advisor_tool::AdvisorTool;
use super::agent_tool::AgentTool;
use super::agents_tool::AgentsTool;
use super::message_tool::MessageTool;
use super::skill_tool::SkillTool;
use super::{Engine, Part};
use sdk::Tool;

pub(super) struct Kit<'e> {
    helper: AgentTool<'e>,
    message: MessageTool<'e>,
    agents: AgentsTool<'e>,
    skill: SkillTool<'e>,
    advisor: AdvisorTool<'e>,
}

impl<'e> Kit<'e> {
    pub(super) fn new(engine: &'e Engine<'e>) -> Self {
        Kit {
            helper: AgentTool { engine },
            message: MessageTool { engine },
            agents: AgentsTool { engine },
            advisor: AdvisorTool { engine },
            skill: SkillTool {
                parts: engine.parts,
            },
        }
    }

    pub(super) fn add<'k>(&'k self, tools: &mut Vec<&'k dyn Tool>, part: Part, engine: &Engine) {
        if part == Part::Aside {
            tools.clear();
            return;
        }
        if part == Part::Main {
            if !engine.parts.helpers().is_empty() {
                tools.push(&self.helper);
            }
            tools.push(&self.message);
            tools.push(&self.agents);
            if engine.advisor {
                tools.push(&self.advisor);
            }
        }
        if !engine.parts.skills.is_empty() {
            tools.push(&self.skill);
        }
    }
}
