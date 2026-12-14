use super::{Engine, MAIN, Place};
use sdk::hook::Hook;
use sdk::{Agent, Model, Refusal};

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

    pub(crate) fn own_hooks(&self, thread: &str) -> &[Box<dyn Hook>] {
        let agents = &self.parts.agents;
        let name = match thread {
            MAIN => agents.first().map(|main| main.name()),
            _ => thread
                .rsplit_once('-')
                .filter(|(_, made)| !made.is_empty() && made.chars().all(|c| c.is_ascii_digit()))
                .map(|(name, _)| name),
        };
        let found = name.and_then(|name| agents.iter().find(|agent| agent.name() == name));
        found.map_or(&[], |agent| agent.hooks())
    }
}
