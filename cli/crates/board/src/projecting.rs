use crate::board::Board;
use crate::card::Card;
use crate::folders;
use crate::hub;
use crate::owners::Owner;
use crate::people::Person;
use crate::projects::{Project, checked};
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{holds, list, object, said, set, string, text};
use crate::web::asked;
use access::Role;
use json::Value;

const ELSEWHERE: &str = "choose a repository from your GitHub; only an administrator adds folders";

fn gone() -> Refused {
    refuse(404, "no such project")
}

impl Person {
    pub fn finds(&self, project: &Project) -> bool {
        let owner = project.0.get("owner").filter(|owner| holds(Some(owner)));
        let own = owner.is_none_or(|owner| text(owner, "id") == self.id);
        own || self.is_at_least(Role::Admin)
    }

    fn changes(&self, project: &Project) -> bool {
        let owned = holds(project.0.get("owner"));
        self.is_at_least(Role::Admin) || (owned && self.finds(project))
    }
}

impl Board {
    pub(crate) fn project_call(&self, call: &Call) -> Told {
        let allowed = self.allowed(call.person)?;
        if allowed.get("projects") != Some(&Value::Bool(true)) {
            let why = "adding projects is off on this server; ask an administrator";
            return Err(refuse(403, why));
        }
        let flow = &self.flow;
        let before = flow.projects.get(call.id);
        if call.route != "POST /api/projects" {
            let found = before
                .as_ref()
                .filter(|project| call.person.finds(project))
                .ok_or_else(gone)?;
            if !call.person.changes(found) {
                let why = "only an administrator changes this project";
                return Err(refuse(403, why));
            }
        }
        if call.route == "DELETE /api/projects/:id" {
            return self.project_removed(call);
        }
        let id = flow.random.uuid();
        let mut made = checked(&flow.programs, &call.body, (&id, before.as_ref()))?;
        if !call.person.is_at_least(Role::Admin) {
            let shelf = hub::shelf(&flow.delivery.home, &Owner::from(call.person));
            if !made
                .folders()
                .iter()
                .all(|folder| hub::holds_in(&shelf, folder))
            {
                return Err(refuse(403, ELSEWHERE));
            }
            let owner = vec![
                ("id", string(&call.person.id)),
                ("name", string(&call.person.name)),
            ];
            set(&mut made.0, "owner", object(owner));
        }
        Ok(flow.projects.put(made)?.0)
    }

    fn project_removed(&self, call: &Call) -> Told {
        let cards = self.flow.store.all();
        let open = |card: &&Card| card.is("project", call.id) && !card.is("column", "done");
        let used = cards.iter().filter(open).count();
        if used > 0 {
            let why = match used {
                1 => "1 open task belongs to this project; finish or delete them first".to_string(),
                _ => {
                    format!("{used} open tasks belong to this project; finish or delete them first")
                }
            };
            return Err(Refused(400, why));
        }
        self.flow.projects.remove(call.id)?;
        Ok(object(vec![("ok", Value::Bool(true))]))
    }

    pub(crate) fn folder_call(&self, call: &Call) -> Told {
        let programs = &self.flow.programs;
        if call.route == "GET /api/folders" {
            let path = asked(call.query, "path").unwrap_or_default();
            return Ok(folders::within(programs, &path)?);
        }
        let shelf = hub::shelf(&self.flow.delivery.home, &Owner::from(call.person));
        let manages = call.person.is_at_least(Role::Admin);
        let paths = list(&call.body, "paths").iter().take(30);
        let paths = paths.map(|path| said(Some(path)));
        let seen = paths.filter(|path| manages || hub::holds_in(&shelf, path));
        let looked = seen.map(|path| folders::looked(programs, &path));
        let looked = Value::Array(looked.collect());
        Ok(object(vec![("folders", looked)]))
    }
}
