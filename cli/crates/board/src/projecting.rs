use crate::board::Board;
use crate::card::Card;
use crate::folders;
use crate::hub;
use crate::notes::hidden;
use crate::owners::Owner;
use crate::people::Person;
use crate::projects::{Project, checked};
use crate::roster::Known;
use crate::routes::{Call, Refused, Told, refuse};
use crate::trust;
use crate::value::{cut, holds, list, object, said, set, text};
use crate::web::asked;
use access::Role;
use json::Value;

const MEMBERS: usize = 200;
const MEMBERS_WRONG: &str = "members must be a list of the ids of people this board knows";

pub fn members(
    given: Option<&Value>,
    kept: &[Value],
    known: &[Known],
) -> Result<Vec<Value>, String> {
    let Some(given) = given.filter(|given| **given != Value::Null) else {
        return Ok(kept.to_vec());
    };
    let given = given.as_array().ok_or(MEMBERS_WRONG)?;
    if given.len() > MEMBERS {
        return Err(format!("a squad holds at most {MEMBERS} members"));
    }
    let mut all: Vec<Value> = Vec::new();
    for each in given {
        let id = each.as_str().ok_or(MEMBERS_WRONG)?;
        let fits = known.iter().any(|known| known.id == id) || kept.contains(each);
        if !fits {
            let id = cut(id, 80);
            return Err(format!(
                "{id} is not someone this board knows; they appear once they sign in"
            ));
        }
        if !all.contains(each) {
            all.push(each.clone());
        }
    }
    Ok(all)
}

fn changed(before: &[Value], after: &[Value]) -> (String, String) {
    let joined = |from: &[Value], away: &[Value]| {
        let gone = from.iter().filter(|each| !away.contains(each));
        let ids: Vec<String> = gone.map(|each| said(Some(each))).collect();
        ids.join(",")
    };
    (joined(after, before), joined(before, after))
}

fn gone() -> Refused {
    refuse(404, "no such project")
}

impl Person {
    pub fn finds(&self, project: &Project) -> bool {
        let owner = project.0.get("owner").filter(|owner| holds(Some(owner)));
        let own = owner.is_none_or(|owner| text(owner, "id") == self.id);
        own || self.is_at_least(Role::Admin)
    }
}

impl Board {
    pub(crate) fn project_call(&self, call: &Call) -> Told {
        let flow = &self.flow;
        let before = flow.projects.get(call.id);
        if call.route != "POST /api/projects" && before.is_none() {
            return Err(gone());
        }
        if call.route == "DELETE /api/projects/:id" {
            return self.project_removed(call);
        }
        let id = flow.random.uuid();
        let made = checked(&flow.programs, &call.body, (&id, before.as_ref()));
        let mut made = made.map_err(|why| refuse(400, &why))?;
        let moved = self.membered(call, &mut made, before.as_ref())?;
        let saved = flow.projects.put(made)?.0;
        if let Some((added, removed)) = moved {
            let fields = [
                ("project", text(&saved, "id")),
                ("added", &added),
                ("removed", &removed),
            ];
            let fields: Vec<(&str, &str)> = fields
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .collect();
            (self.noted)(call.person, "project members", &fields);
        }
        Ok(hidden(saved))
    }

    fn membered(
        &self,
        call: &Call,
        made: &mut Project,
        before: Option<&Project>,
    ) -> Result<Option<(String, String)>, Refused> {
        let kept = before.map_or(&[][..], |project| list(&project.0, "members"));
        let given = call.body.get("members");
        let wanted =
            members(given, kept, &self.everyone(call.person)).map_err(|why| refuse(400, &why))?;
        let (added, removed) = changed(kept, &wanted);
        set(&mut made.0, "members", Value::Array(wanted));
        Ok((!added.is_empty() || !removed.is_empty()).then_some((added, removed)))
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
        let _ = trust::forget(&self.flow.data, call.id);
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

#[cfg(test)]
mod tests;
