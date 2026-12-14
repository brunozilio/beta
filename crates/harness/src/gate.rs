use sdk::{Attempt, Decision, Mode, Past, Skill};

#[derive(Default)]
pub struct Gate {
    always: Vec<String>,
    past: Vec<Past>,
    loaded: Vec<String>,
    armed: Vec<String>,
}

impl Gate {
    pub fn begin(&mut self) {
        self.past.clear();
        self.loaded = std::mem::take(&mut self.armed);
    }

    pub fn judge(&self, mode: &dyn Mode, skills: &[Box<dyn Skill>], attempt: &Attempt) -> Decision {
        if let Some(skill) = attempt.skill
            && !self.loaded.iter().any(|known| known == skill)
        {
            return Decision::Deny(format!(
                "{} works only while the {skill} skill runs",
                attempt.tool
            ));
        }
        match mode.decide(attempt) {
            Decision::Ask if attempt.skill.is_some() => Decision::Allow,
            Decision::Ask if self.always.iter().any(|tool| tool == attempt.tool) => Decision::Allow,
            Decision::Ask if self.skilled(skills, attempt) => Decision::Allow,
            decision => decision,
        }
    }

    pub fn loaded(&self) -> Vec<String> {
        self.loaded.clone()
    }

    pub fn past(&self) -> Vec<Past> {
        self.past.clone()
    }

    pub fn load(&mut self, skill: &str) {
        if !self.loaded.iter().any(|known| known == skill) {
            self.loaded.push(skill.to_string());
        }
    }

    pub fn arm(&mut self, skill: &str) {
        self.armed = vec![skill.to_string()];
    }

    fn skilled(&self, skills: &[Box<dyn Skill>], attempt: &Attempt) -> bool {
        let loaded = |name: &str| self.loaded.iter().any(|known| known == name);
        skills
            .iter()
            .any(|skill| loaded(skill.name()) && skill.allows(attempt))
    }

    pub fn always(&mut self, tool: &str) {
        if !self.always.iter().any(|known| known == tool) {
            self.always.push(tool.to_string());
        }
    }

    pub fn record(&mut self, past: Past) {
        self.past.push(past);
    }
}

#[cfg(test)]
mod tests;
