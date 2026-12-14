use sdk::{Agent, Guardrail, Hook, Mode, Prompts, Provider, Reminder, Skill, Style, Tool, Veil};
use std::sync::Arc;

pub struct Parts {
    pub providers: Vec<Arc<dyn Provider>>,
    pub tools: Vec<Box<dyn Tool>>,
    pub agents: Vec<Box<dyn Agent>>,
    pub skills: Vec<Box<dyn Skill>>,
    pub modes: Vec<Box<dyn Mode>>,
    pub guardrails: Vec<Box<dyn Guardrail>>,
    pub reminders: Vec<Box<dyn Reminder>>,
    pub styles: Vec<Box<dyn Style>>,
    pub prompts: Prompts,
    pub veil: Option<Box<dyn Veil>>,
    pub hooks: Vec<Box<dyn Hook>>,
}

impl Parts {
    pub(crate) fn helpers(&self) -> Vec<&dyn Agent> {
        let named = self.agents.first().and_then(|main| main.subagents());
        let others = self.agents.get(1..).unwrap_or_default().iter();
        let wanted = |agent: &&dyn Agent| match &named {
            Some(names) => names.contains(&agent.name()),
            None => true,
        };
        others.map(|agent| agent.as_ref()).filter(wanted).collect()
    }

    pub(crate) fn skills_for(&self, agent: &dyn Agent) -> Vec<&dyn Skill> {
        let named = agent.skills();
        let wanted = |skill: &&dyn Skill| match &named {
            Some(names) => names.contains(&skill.name()),
            None => true,
        };
        let skills = self.skills.iter().map(|skill| skill.as_ref());
        skills.filter(wanted).collect()
    }

    pub(crate) fn provider(&self, id: &str) -> Result<&dyn Provider, String> {
        self.found(id).map(|each| each.as_ref())
    }

    pub(crate) fn found(&self, id: &str) -> Result<&Arc<dyn Provider>, String> {
        let found = self.providers.iter().find(|each| each.info().id == id);
        found.ok_or_else(|| {
            let known: Vec<&str> = self.providers.iter().map(|each| each.info().id).collect();
            format!(
                "there is no provider named {id}; use one of: {}",
                known.join(", ")
            )
        })
    }

    pub(crate) fn style(&self, name: &str) -> Option<&dyn Style> {
        let found = self.styles.iter().find(|style| style.name() == name);
        found.map(|style| style.as_ref())
    }

    pub(crate) fn mode_at(&self, at: usize) -> &dyn Mode {
        self.modes[at % self.modes.len().max(1)].as_ref()
    }

    pub(crate) fn offered(&self, agent: &dyn Agent) -> Vec<&dyn Tool> {
        let main = self
            .agents
            .first()
            .is_some_and(|first| first.name() == agent.name());
        let named = agent.tools();
        let wanted = |tool: &&dyn Tool| match &named {
            Some(names) => names.contains(&tool.name()),
            None => main || !tool.calls_tools(),
        };
        let own = self.tools.iter().map(|tool| tool.as_ref());
        own.filter(wanted).collect()
    }

    pub(crate) fn task(&self) -> Option<String> {
        self.reminders.iter().find_map(|reminder| reminder.task())
    }

    pub(crate) fn begin(&self) {
        for reminder in &self.reminders {
            reminder.begin();
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.agents.is_empty() || self.modes.is_empty() {
            return Err("the harness needs at least one agent and one permission mode".to_string());
        }
        Ok(())
    }
}
