use crate::board::Board;
use crate::card::Card;
use crate::people::{Person, owner_of};
use crate::profiles::{photo_of, shown};
use crate::roster::Known;
use crate::routes::{Call, Refused, Told, missing, refuse};
use crate::value::{object, string};
use access::{Member, Profile, Role};
use json::Value;

const SIGNED: &str = "sso:";
const TASK: &str = "/api/cards/:id";
pub const TAKES: &str = "POST /api/cards/:id/owner";
const ANOTHER: &str =
    "only the person who created this task may change it; create a task of your own";

fn signs_elsewhere(known: &Known, members: &[Member]) -> bool {
    let kept = members.iter().any(|member| member.name == known.id);
    !kept && (known.id.starts_with(SIGNED) || known.id == Role::Owner.name())
}

pub fn offered(members: &[Member], met: Vec<Known>, profiles: &[Profile]) -> Vec<Known> {
    let active = members.iter().filter(|member| member.active);
    let mut found: Vec<Known> = active
        .map(|member| Known {
            id: member.name.clone(),
            name: member.name.clone(),
        })
        .collect();
    for known in met
        .into_iter()
        .filter(|known| signs_elsewhere(known, members))
    {
        if !found.iter().any(|each| each.id == known.id) {
            found.push(known);
        }
    }
    for known in &mut found {
        known.name = shown(profiles, &known.id, &known.name).to_string();
    }
    found.sort_by_key(|known| (known.name.to_lowercase(), known.id.clone()));
    found
}

impl Board {
    fn met(&self) -> Vec<Known> {
        let barred = self.people.barred();
        let met = self.flow.roster.all().into_iter();
        met.filter(|each| !barred.contains(&each.id)).collect()
    }

    pub(crate) fn everyone(&self, person: &Person) -> Vec<Known> {
        let profiles = self.people.profiles();
        if person.alone {
            let name = shown(&profiles, &person.id, &person.name).to_string();
            let id = person.id.clone();
            return vec![Known { id, name }];
        }
        offered(&self.people.all(), self.met(), &profiles)
    }

    fn gone(&self, card: &Card) -> Option<String> {
        let owner = owner_of(card)?;
        let known = offered(&self.people.all(), self.met(), &[]);
        let here = known.iter().any(|each| each.id == owner);
        (!here).then(|| owner.to_string())
    }

    pub(crate) fn claimed(&self, call: &Call) -> Result<(), Refused> {
        if call.route.starts_with("GET ") || !call.route.contains(TASK) {
            return Ok(());
        }
        let card = self.flow.store.get(call.id);
        let card = card.filter(|card| call.person.sees(card));
        let gone = self.gone(card.as_ref().ok_or_else(missing)?);
        let store = &self.flow.store;
        let claim = store.edit(call.id, |card| match call.route {
            TAKES => {
                call.person.owns(card);
                true
            }
            _ => call.person.claims(card, gone.as_deref()),
        });
        match claim.ok_or_else(missing)? {
            true => Ok(()),
            false => Err(refuse(403, ANOTHER)),
        }
    }

    pub(crate) fn taken(&self, call: &Call) -> Told {
        self.flow.store.put(call.id);
        self.flow.runner.renewed(|id| id == call.id);
        self.after(call, Ok(()))
    }

    pub(crate) fn drawn(&self, person: &Person) -> Value {
        let profiles = self.people.profiles();
        let each = |known: &Known| {
            object(vec![
                ("id", string(&known.id)),
                ("name", string(&known.name)),
                ("photo", photo_of(&profiles, &known.id)),
            ])
        };
        Value::Array(self.everyone(person).iter().map(each).collect())
    }
}

#[cfg(test)]
mod tests;
