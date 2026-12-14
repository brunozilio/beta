use super::Engine;
use sdk::{Choosing, Model, Pick};

pub(crate) struct Named<'e> {
    pub(crate) model: Option<&'e Model>,
    pub(crate) id: String,
    pub(crate) effort: Option<String>,
}

impl Engine<'_> {
    pub(super) fn pick(&self, name: &str) -> Option<Pick> {
        let models = self.parts.models.as_ref()?;
        let choosing = Choosing {
            config: &self.configuration,
            provider: self.provider,
            models: self.models,
        };
        models.pick(name, &choosing)
    }

    pub(super) fn main(&self) -> Named<'_> {
        Named {
            model: self.model,
            id: self.model_id.to_string(),
            effort: None,
        }
    }

    pub(super) fn named(&self, name: Option<&str>) -> Result<Named<'_>, String> {
        let Some(name) = name else {
            return Ok(self.main());
        };
        let (id, effort) = match self.pick(name) {
            Some(pick) => (pick.model, pick.effort),
            None => (Some(name.to_string()), None),
        };
        let Some(id) = id else {
            return Ok(Named {
                effort,
                ..self.main()
            });
        };
        let provider = self.provider.info().id;
        let full = match id.contains(':') {
            true => id,
            false => format!("{provider}:{id}"),
        };
        let bare = full.split_once(':').map_or("", |(_, bare)| bare);
        if !full.starts_with(&format!("{provider}:")) || bare.is_empty() {
            return Err(full);
        }
        let listed = self.models.iter().find(|model| model.id == full);
        Ok(Named {
            model: listed,
            id: listed.map_or(bare.to_string(), |model| model.bare_id().to_string()),
            effort,
        })
    }
}
