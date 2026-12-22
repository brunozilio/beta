use super::{Account, Engine};
use sdk::{Choosing, Model, Pick};
use std::sync::Arc;

pub(crate) struct Named {
    pub(crate) account: Arc<Account>,
    pub(crate) model: Option<Model>,
    pub(crate) id: String,
    pub(crate) effort: Option<String>,
}

impl Engine<'_> {
    pub(super) fn pick(&self, name: &str) -> Option<Pick> {
        let models = self.parts.models.as_ref()?;
        let choosing = Choosing {
            config: &self.configuration,
            provider: self.own.provider(),
            models: self.models,
        };
        models.pick(name, &choosing)
    }

    pub(super) fn main(&self) -> Named {
        let mut listed = self.own.models.iter();
        let model = listed.find(|model| model.bare_id() == self.model_id);
        Named {
            account: Arc::clone(&self.own),
            model: model.cloned(),
            id: self.model_id.to_string(),
            effort: None,
        }
    }

    pub(super) fn named(&self, name: Option<&str>) -> Result<Named, String> {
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
        let (provider, bare) = id.split_once(':').unwrap_or((self.own.id(), &id));
        if bare.is_empty() {
            return Err(format!(
                "`{id}` names no model; they look like provider:model"
            ));
        }
        let account = self.account(provider)?;
        let mut listed = account.models.iter();
        let model = listed.find(|model| model.bare_id() == bare).cloned();
        Ok(Named {
            account,
            model,
            id: bare.to_string(),
            effort,
        })
    }
}
