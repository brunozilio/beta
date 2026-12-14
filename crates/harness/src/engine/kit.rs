use super::agent_tool::AgentTool;
use super::skill_tool::SkillTool;
use super::{Engine, Part};
use sdk::{Agent, Tool};

pub(super) struct Kit<'e> {
    helper: AgentTool<'e>,
    skill: SkillTool<'e>,
}

impl<'e> Kit<'e> {
    pub(super) fn new(engine: &'e Engine<'e>, agent: &dyn Agent) -> Self {
        Kit {
            helper: AgentTool { engine },
            skill: SkillTool {
                skills: engine.parts.skills_for(agent),
                gate: engine.gate,
            },
        }
    }

    pub(super) fn add<'k>(&'k self, tools: &mut Vec<&'k dyn Tool>, part: Part, engine: &Engine) {
        if part == Part::Main && !engine.parts.helpers().is_empty() {
            tools.push(&self.helper);
        }
        if !self.skill.skills.is_empty() {
            tools.push(&self.skill);
        }
    }
}
