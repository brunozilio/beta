use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::github;
use crate::hub;
use crate::machine::Programs;
use crate::owners::{Allowed, Owner};
use crate::routes::{Call, Told, refuse};
use crate::tasks::{path_of, trees_of};
use crate::value::{object, set, string, text};
use json::Value;

impl Flow {
    fn github_of(&self, owner: &Owner) -> Result<Option<Programs>, String> {
        let home = &self.delivery.home;
        if owner.runs_it {
            return Ok(None);
        }
        let sandboxed = self.delivery.settings(self).sandboxed;
        let allowed = Allowed::load(&self.data)?.to(owner, sandboxed);
        let own = allowed.tools && hub::who(home, owner).is_some();
        Ok((own || !allowed.shared).then(|| {
            let lent = hub::environment(&self.programs, Some((home, owner)));
            self.programs.with(lent)
        }))
    }

    pub fn programs_of(&self, owner: &Owner) -> Result<Programs, String> {
        let own = self.github_of(owner)?;
        Ok(own.unwrap_or_else(|| self.programs.with(hub::environment(&self.programs, None))))
    }

    pub fn programs_for(&self, card: &Card) -> Result<Programs, String> {
        let owner = Owner::of(card);
        let own = owner.map_or(Ok(None), |owner| self.github_of(&owner))?;
        Ok(own.unwrap_or_else(|| self.programs.clone()))
    }
}

impl Flow {
    pub(crate) fn signed(&self, card: &Card) {
        let home = &self.delivery.home;
        let who = Owner::of(card).and_then(|owner| hub::who(home, &owner));
        let Some((name, email)) = who.as_ref().map(hub::author) else {
            return;
        };
        for tree in trees_of(card) {
            if !hub::managed(home, text(&tree, "repo")) {
                continue;
            }
            let path = path_of(&tree);
            for line in [
                &["git", "config", "extensions.worktreeConfig", "true"][..],
                &["git", "config", "--worktree", "user.name", &name],
                &["git", "config", "--worktree", "user.email", &email],
            ] {
                self.programs.run(line, &path);
            }
        }
    }
}

impl Board {
    fn github_state(&self, owner: &Owner) -> Result<Value, String> {
        let home = &self.flow.delivery.home;
        let own = hub::who(home, owner).filter(|_| !owner.runs_it);
        let from = if own.is_some() { "own" } else { "server" };
        let login = match &own {
            Some(who) => text(who, "login").to_string(),
            None if owner.manages => github::account(&self.flow.programs),
            None => String::new(),
        };
        let connected = Value::Bool(!login.is_empty());
        Ok(object(vec![
            ("connected", connected),
            ("login", string(login)),
            ("from", string(from)),
            ("pending", self.hub.pending(owner)),
        ]))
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
            "GET /api/github/repos" | "POST /api/github/clone" if !may("projects") => {
                let why = "adding projects is off on this server; ask an administrator";
                return Err(refuse(403, why));
            }
            "GET /api/github/repos" => {
                let repos = hub::listed(&self.flow.programs_of(&owner)?)?;
                return Ok(object(vec![("repos", repos)]));
            }
            "POST /api/github/clone" => return self.cloned(call, &owner),
            _ => {}
        }
        let mut told = self.github_state(&owner)?;
        set(&mut told, "own", Value::Bool(!owner.runs_it));
        Ok(told)
    }
}
