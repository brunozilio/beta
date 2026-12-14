use sdk::{Agent, Hook, Instance, Models, Skill, Style, Tool};

pub struct Parts<'a> {
    pub providers: Vec<Instance<'a>>,
    pub tools: Vec<Box<dyn Tool>>,
    pub agents: Vec<Box<dyn Agent>>,
    pub skills: Vec<Box<dyn Skill>>,
    pub styles: Vec<Box<dyn Style>>,
    pub hooks: Vec<Box<dyn Hook>>,
    pub models: Option<Box<dyn Models>>,
}

impl<'a> Parts<'a> {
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

    pub(crate) fn found(&self, id: &str) -> Result<&Instance<'a>, String> {
        let found = self.providers.iter().find(|each| each.id() == id);
        found.ok_or_else(|| {
            let known: Vec<&str> = self.providers.iter().map(Instance::id).collect();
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

    pub(crate) fn offered(&self, agent: &dyn Agent) -> Vec<&dyn Tool> {
        let main = self
            .agents
            .first()
            .is_some_and(|first| first.name() == agent.name());
        let named = agent.tools();
        let wanted = |tool: &&dyn Tool| match &named {
            _ if tool.main_only() && !main => false,
            Some(names) => names.contains(&tool.name()),
            None => main || !tool.calls_tools(),
        };
        let own = self.tools.iter().map(|tool| tool.as_ref());
        own.filter(wanted).collect()
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.agents.is_empty() {
            return Err("the harness needs at least one agent".to_string());
        }
        Ok(())
    }
}
