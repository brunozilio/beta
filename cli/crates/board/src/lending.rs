use crate::card::Card;
use crate::flow::Flow;
use crate::owners::{Allowed, Owner};
use crate::settings::own_choice;

impl Flow {
    pub fn lent(&self, owner: &Owner) -> Result<Option<String>, String> {
        if owner.runs_it {
            return Ok(None);
        }
        let sandboxed = self.delivery.settings(self).sandboxed;
        let allowed = Allowed::load(&self.data)?.to(owner, sandboxed);
        owner.lent(&self.delivery.home, allowed).map(Some)
    }

    pub fn lent_for(&self, id: &str) -> Result<Option<String>, String> {
        let owner = self.store.get(id).as_ref().and_then(Owner::of);
        owner.map_or(Ok(None), |owner| self.lent(&owner))
    }

    pub(crate) fn default_model(&self, card: &Card) -> String {
        let owner = Owner::of(card);
        let own = owner.filter(|owner| !owner.runs_it);
        let own = own.map(|owner| own_choice(&owner.folder(&self.delivery.home)).0);
        let own = own.filter(|model| !model.is_empty());
        own.unwrap_or_else(|| self.delivery.settings(self).model)
    }

    pub fn renewed(&self, whose: Option<&str>) {
        self.runner.renewed(|id| {
            let Some(whose) = whose else {
                return true;
            };
            let owner = self.store.get(id).as_ref().and_then(Owner::of);
            owner.is_some_and(|owner| owner.id == whose)
        });
    }
}
