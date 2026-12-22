use crate::accounts::variable;
use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::hub;
use crate::machine::Programs;
use crate::owners::{self, Allowed, Owner};
use crate::people::Person;
use crate::settings::{Jira, load, own_choice, own_jira};
use crate::store::private_folder;
use std::path::{Path, PathBuf};

pub const BOARD: &str = "board";

pub struct Lender<'a> {
    pub programs: &'a Programs,
    pub home: &'a Path,
    pub data: &'a Path,
}

impl Lender<'_> {
    pub fn allowed(&self, owner: &Owner) -> Result<Allowed, String> {
        let sandboxed = load(self.programs, self.home, self.data).sandboxed;
        Ok(Allowed::load(self.data)?.to(owner, sandboxed))
    }

    pub fn accounts(&self, owner: &Owner) -> Result<Option<String>, String> {
        if owner.runs_it {
            return Ok(None);
        }
        let allowed = self.allowed(owner)?;
        owner.lent(self.home, allowed).map(Some)
    }

    pub fn github(&self, owner: &Owner) -> Result<Option<Vec<(String, String)>>, String> {
        if owner.runs_it {
            return Ok(None);
        }
        let allowed = self.allowed(owner)?;
        let own = allowed.tools && hub::who(self.home, owner).is_some();
        let whose = Some((self.home, owner));
        Ok((own || !allowed.shared).then(|| hub::environment(self.programs, whose)))
    }
}

impl Flow {
    pub fn issues_of(&self, owner: &Owner) -> Result<(Option<Jira>, bool), String> {
        let server = || self.delivery.settings(self).jira;
        if owner.runs_it {
            return Ok((server(), false));
        }
        let lender = self.lender();
        let allowed = lender.allowed(owner)?;
        let own = allowed.tools.then(|| own_jira(&owner.folder(lender.home)));
        Ok(match own.flatten() {
            Some(own) => (Some(own), true),
            None => (allowed.shared.then(server).flatten(), false),
        })
    }

    pub fn issues_for(&self, card: &Card) -> Result<Option<Jira>, String> {
        let server = self.delivery.settings(self).jira;
        let owner = Owner::of(card);
        let account = card.text("account");
        if account.is_empty() && owner.is_none() {
            return Ok(server);
        }
        let Some(owner) = owner.filter(|owner| account.is_empty() || owner.id == account) else {
            return Ok(None);
        };
        let (found, own) = self.issues_of(&owner)?;
        let found = found.filter(|_| own);
        if !account.is_empty() {
            return Ok(found);
        }
        let same = |own: &Jira| server.as_ref().is_some_and(|server| server.url == own.url);
        Ok(found.filter(same).or(server))
    }
}

pub fn lends(
    home: &Path,
    environment: Vec<(String, String)>,
    person: &Person,
) -> Result<Vec<(String, String)>, String> {
    let owner = Owner::from(person);
    let lender = Lender {
        programs: &Programs::new(environment),
        home,
        data: &home.join(BOARD),
    };
    let mut all = lender.github(&owner)?.unwrap_or_default();
    all.extend(
        lender
            .accounts(&owner)?
            .map(|accounts| (variable(), accounts)),
    );
    Ok(all)
}

pub fn kept_for(home: &Path, name: &str) -> Option<PathBuf> {
    owners::named(home, name)
}

impl Board {
    pub fn own_folder(&self, person: &Person) -> Result<Option<PathBuf>, String> {
        let owner = Owner::from(person);
        let lender = self.flow.lender();
        if owner.runs_it {
            return Ok(Some(lender.home.to_path_buf()));
        }
        if !lender.allowed(&owner)?.tools {
            return Ok(None);
        }
        let folder = owner.folder(lender.home);
        private_folder(&folder)?;
        Ok(Some(folder))
    }

    pub fn renewed(&self, person: &Person) {
        self.flow.renewed(Some(&person.id));
        self.mine.renewed();
        self.console.runner.renewed(|_| true);
    }
}

impl Flow {
    pub(crate) fn lender(&self) -> Lender<'_> {
        Lender {
            programs: &self.programs,
            home: &self.delivery.home,
            data: &self.data,
        }
    }

    pub fn lent(&self, owner: &Owner) -> Result<Option<String>, String> {
        self.lender().accounts(owner)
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

#[cfg(test)]
mod tests;
