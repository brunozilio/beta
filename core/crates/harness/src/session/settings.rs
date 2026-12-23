use super::{Session, effort_of, split};

impl<'a> Session<'a> {
    pub fn skills(&self) -> Vec<(&str, &str)> {
        self.parts
            .skills
            .iter()
            .filter(|skill| skill.user_invocable())
            .map(|skill| (skill.name(), skill.description()))
            .collect()
    }

    pub fn tools(&self) -> Vec<&str> {
        let Some(main) = self.parts.agents.first() else {
            return Vec::new();
        };
        let offered = self.parts.offered(main.as_ref()).into_iter();
        let mut names: Vec<&str> = offered.map(|tool| tool.name()).collect();
        if !self.parts.helpers().is_empty() {
            names.push("Agent");
        }
        if !self.parts.skills_for(main.as_ref()).is_empty() {
            names.push("Skill");
        }
        names
    }

    pub fn absorbed(&self) -> Vec<&str> {
        let Some(main) = self.parts.agents.first() else {
            return Vec::new();
        };
        let offered = self.parts.offered(main.as_ref());
        let inside = |name: &str| {
            let mut others = offered.iter().filter(|other| other.name() != name);
            others.any(|other| other.absorbs(name))
        };
        let names = offered.iter().map(|tool| tool.name());
        names.filter(|name| inside(name)).collect()
    }

    pub fn loadable(&self) -> Vec<&str> {
        let Some(main) = self.parts.agents.first() else {
            return Vec::new();
        };
        let skills = self.parts.skills_for(main.as_ref()).into_iter();
        skills.map(|skill| skill.name()).collect()
    }

    pub fn agents(&self) -> Vec<(&str, &str)> {
        self.parts
            .agents
            .iter()
            .skip(1)
            .map(|agent| (agent.name(), agent.description()))
            .collect()
    }

    pub fn skill(&self, name: &str) -> Option<&str> {
        let found = self.parts.skills.iter().find(|skill| skill.name() == name);
        let found = found.filter(|skill| skill.user_invocable());
        found.map(|skill| skill.instructions())
    }

    pub fn arm(&self, skill: &str) {
        runtime::held(&self.gate).arm(skill);
    }

    pub fn model(&self) -> &str {
        &self.saved.model
    }

    pub fn effort(&self) -> &str {
        effort_of(&self.saved)
    }

    pub fn set_effort(&mut self, effort: &str) -> Result<(), String> {
        self.saved.effort = effort.to_string();
        self.save()
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), String> {
        self.check_model(model)?;
        self.saved.model = model.to_string();
        self.save()
    }

    pub fn pin(&mut self, model: Option<&str>, effort: Option<&str>) -> Result<(), String> {
        let model = model.unwrap_or(&self.saved.model).to_string();
        let effort = effort.unwrap_or(&self.saved.effort).to_string();
        self.check_model(&model)?;
        self.saved.pin(&model, &effort);
        Ok(())
    }

    fn check_model(&self, model: &str) -> Result<(), String> {
        if model.is_empty() {
            return Ok(());
        }
        let (provider, _) = split(model)
            .map_err(|_| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.parts.found(provider).map(|_| ())
    }

    pub fn section(&self, key: &str) -> Option<&json::Value> {
        self.saved.section(key)
    }

    pub fn set_section(&mut self, key: &str, value: Option<json::Value>) -> Result<(), String> {
        self.saved.set_section(key, value)?;
        self.save()
    }
}
