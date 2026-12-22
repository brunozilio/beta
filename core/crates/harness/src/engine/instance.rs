use super::choosing::Named;
use super::{Engine, MAIN, Place, Threads};
use runtime::held;
use sdk::hook::Hook;
use sdk::{Agent, Refusal};
use std::sync::Mutex;

pub(super) struct Sitting<'t> {
    threads: &'t Mutex<Threads>,
    who: String,
}

impl Drop for Sitting<'_> {
    fn drop(&mut self) {
        held(self.threads).rise(&self.who);
    }
}

impl Engine<'_> {
    pub(super) fn model_of(&self, agent: &dyn Agent, place: &Place) -> Result<Named, Refusal> {
        let name = place.model.as_deref().or(agent.model());
        let named = self.named(name).map_err(|problem| {
            let name = agent.name();
            Refusal::from(format!(
                "the {name} agent has no model to run on: {problem}"
            ))
        })?;
        let own = || agent.effort().map(str::to_string);
        let effort = place.effort.clone().or(named.effort).or_else(own);
        Ok(Named {
            effort: Some(effort.unwrap_or_else(|| self.effort.to_string())),
            ..named
        })
    }

    pub(super) fn sit(&self, who: &str, agent: &str) -> Sitting<'_> {
        held(self.threads).sit(who, agent);
        Sitting {
            threads: self.threads,
            who: who.to_string(),
        }
    }

    pub(super) fn sitting(&self, who: &str) -> Option<&dyn Agent> {
        let agents = &self.parts.agents;
        let seated = held(self.threads).seated(who);
        let found = match seated {
            Some(name) => agents.iter().find(|agent| agent.name() == name),
            None => agents.first().filter(|_| who == MAIN),
        };
        found.map(|agent| agent.as_ref())
    }

    pub(crate) fn own_hooks(&self, who: &str) -> &[Box<dyn Hook>] {
        self.sitting(who).map_or(&[], |agent| agent.hooks())
    }
}
