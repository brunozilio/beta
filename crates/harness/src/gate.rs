use sdk::{Attempt, Decision, Past, Skill};

#[derive(Default)]
pub struct Gate {
    past: Vec<Past>,
    loaded: Vec<String>,
    armed: Vec<String>,
}

impl Gate {
    pub fn begin(&mut self) {
        self.past.clear();
        self.loaded = std::mem::take(&mut self.armed);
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

    pub fn record(&mut self, past: Past) {
        self.past.push(past);
    }
}

pub fn judge(loaded: &[String], skills: &[Box<dyn Skill>], attempt: &Attempt) -> Decision {
    let known = |name: &str| loaded.iter().any(|each| each == name);
    if let Some(skill) = attempt.skill
        && !known(skill)
    {
        return Decision::Deny(format!(
            "{} works only while the {skill} skill runs",
            attempt.tool
        ));
    }
    let skilled = || {
        skills
            .iter()
            .any(|skill| known(skill.name()) && skill.allows(attempt))
    };
    match attempt.skill.is_some() || skilled() {
        true => Decision::Allow,
        false => Decision::Ask,
    }
}

#[cfg(test)]
mod tests;
