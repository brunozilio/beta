use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::hub;
use crate::machine::Programs;
use crate::owners::Owner;
use crate::routes::{Call, Told, refuse};
use crate::signing::Account;
use crate::supervising::owns;
use crate::value::{object, set, string, text};
use access::Role;
use json::Value;

pub(crate) const LENDER: &str = "lender";

impl Flow {
    fn github_of(&self, owner: &Owner) -> Result<Option<Programs>, String> {
        let lent = self.lender().github(owner)?;
        Ok(lent.map(|lent| self.programs.with(lent)))
    }

    pub fn programs_of(&self, owner: &Owner) -> Result<Programs, String> {
        let own = self.github_of(owner)?;
        Ok(own.unwrap_or_else(|| self.programs.with(hub::environment(&self.programs, None))))
    }

    pub(crate) fn lent_by(&self, card: &Card) -> Option<Owner> {
        let failed = Some(card.text(LENDER)).filter(|id| owns(card) && !id.is_empty())?;
        let failed = self.store.get(failed)?;
        let owner = failed.0.get("owner")?;
        let id = text(owner, "id");
        let role = self.role_now((id, Role::named(text(owner, "role"))?))?;
        (role >= Role::Operator).then(|| Owner::with(id, role))
    }

    pub(crate) fn lends(&self, id: &str, whose: Option<&Owner>) -> bool {
        let now = self.card(id);
        now.is_ok_and(|now| self.lent_by(&now).as_ref() == whose)
    }

    pub fn programs_for(&self, card: &Card) -> Result<Programs, String> {
        let owner = Owner::of(card).or_else(|| self.lent_by(card));
        let own = owner.map_or(Ok(None), |owner| self.github_of(&owner))?;
        Ok(own.unwrap_or_else(|| hub::server(&self.programs)))
    }
}

impl Board {
    fn github_state(&self, owner: &Owner, account: &Account) -> Value {
        let own = self.flow.own_account(owner).is_some();
        let from = if own { "own" } else { "server" };
        let login = match account {
            Account::In(who) => text(who, "login"),
            Account::Out | Account::Unsure => "",
        };
        let author = match login.is_empty() {
            true => Value::Null,
            false => self.flow.author(Some(owner)).value(),
        };
        object(vec![
            ("connected", Value::Bool(!login.is_empty())),
            ("login", string(login)),
            ("from", string(from)),
            ("author", author),
            ("pending", self.hub.pending(owner)),
        ])
    }

    fn cloned(&self, call: &Call, owner: &Owner) -> Told {
        let name = text(&call.body, "repo").trim().to_string();
        let home = &self.flow.delivery.home;
        if !owner.manages && hub::who(home, owner).is_none() {
            return Err(refuse(400, "connect your GitHub first"));
        }
        let programs = self.flow.programs_of(owner)?;
        let path = hub::clone(&programs, &hub::shelf(home, owner), &name)?;
        Ok(object(vec![("path", string(path.to_string_lossy()))]))
    }

    pub(crate) fn github_call(&self, call: &Call) -> Told {
        let owner = Owner::from(call.person);
        let allowed = self.allowed(call.person)?;
        let may = |name: &str| allowed.get(name) == Some(&Value::Bool(true));
        let home = &self.flow.delivery.home;
        let programs = &self.flow.programs;
        let mut asked = None;
        match call.route {
            "POST /api/github" if owner.runs_it => {
                let why = "sign in on the server with gh auth login";
                return Err(refuse(400, why));
            }
            "POST /api/github" if !may("tools") => {
                let why = "connecting your own tools is off on this server; ask an administrator";
                return Err(refuse(403, why));
            }
            "POST /api/github" => self.hub.sign_in(programs, home, &owner)?,
            "POST /api/github/cancel" => self.hub.cancel(programs, &owner),
            "DELETE /api/github" => self.hub.forget(programs, home, &owner)?,
            "PUT /api/github/author" => asked = Some(self.authored(call, &owner)?),
            "GET /api/github/repos" | "POST /api/github/clone" if !owner.manages => {
                let why = "only an administrator adds repositories to a squad; ask one";
                return Err(refuse(403, why));
            }
            "GET /api/github/repos" => {
                let repos = hub::listed(&self.flow.programs_of(&owner)?)?;
                return Ok(object(vec![("repos", repos)]));
            }
            "POST /api/github/clone" => return self.cloned(call, &owner),
            _ => {}
        }
        let account = asked.unwrap_or_else(|| self.flow.account_now(&owner));
        let mut told = self.github_state(&owner, &account);
        set(&mut told, "own", Value::Bool(!owner.runs_it));
        Ok(told)
    }
}

#[cfg(test)]
mod tests;
