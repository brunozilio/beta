use super::{Engine, MAIN, Place, Threads};
use runtime::held;
use sdk::hook::Hook;
use sdk::{Agent, Model, Refusal};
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
    pub(super) fn model_of(
        &self,
        agent: &dyn Agent,
        place: &Place,
    ) -> Result<(Option<&Model>, String), Refusal> {
        let name = place.model.as_deref().or(agent.model());
        let named = self.named(name).map_err(|named| {
            let provider = self.provider.info().id;
            Refusal::from(format!(
                "the {} agent names the model {named}, of another provider; an agent runs on the session's provider ({provider}) for now, so name one of its models or none",
                agent.name()
            ))
        })?;
        Ok((named.model, named.id))
    }

    pub(super) fn effort_of(&self, agent: &dyn Agent, place: &Place) -> String {
        if let Some(effort) = &place.effort {
            return effort.clone();
        }
        let picked = agent.model().and_then(|name| self.pick(name));
        let own = picked.and_then(|pick| pick.effort);
        let own = own.or_else(|| agent.effort().map(str::to_string));
        own.unwrap_or_else(|| self.effort.to_string())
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
