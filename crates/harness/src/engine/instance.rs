use super::{Engine, MAIN, Place};
use sdk::hook::Hook;
use sdk::{Agent, Model, Refusal};

impl Engine<'_> {
    pub(super) fn model_of<'s>(
        &'s self,
        agent: &'s dyn Agent,
        place: &'s Place,
    ) -> Result<(Option<&'s Model>, &'s str), Refusal> {
        if let Some(tier) = &place.model {
            return Ok(self.model_for(Some(tier)));
        }
        let Some(named) = agent.model() else {
            return Ok(self.model_for(agent.tier()));
        };
        let provider = self.provider.info().id;
        if !named.contains(':') {
            let full = format!("{provider}:{named}");
            let listed = self.models.iter().find(|model| model.id == full);
            return Ok((listed, listed.map_or(named, |model| model.bare_id())));
        }
        self.chosen(provider, named).ok_or_else(|| {
            Refusal::from(format!(
                "the {} agent names the model {named}, of another provider; an agent runs on the session's provider ({provider}) for now, so name one of its models or none",
                agent.name()
            ))
        })
    }

    pub(super) fn effort_of<'e>(&'e self, agent: &'e dyn Agent, place: &'e Place) -> &'e str {
        match (&place.effort, agent.model()) {
            (Some(effort), _) => effort,
            (None, Some(_)) => agent.effort().unwrap_or(self.effort),
            (None, None) => self.effort_for(agent.tier(), agent.effort()),
        }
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
