use crate::board::Board;
use crate::people::Person;
use crate::profiles::{photo_of, shown};
use crate::roster::Known;
use crate::value::{object, string, text};
use access::{Member, Profile, Role};
use json::Value;

const SIGNED: &str = "sso:";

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

pub fn tracked(cards: &[Value]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for assignee in cards.iter().filter_map(|card| card.get("assignee")) {
        let name = text(assignee, "name").trim();
        let loose = text(assignee, "id").is_empty() && !name.is_empty();
        if loose && !names.iter().any(|each| each == name) {
            names.push(name.to_string());
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    names
}

impl Board {
    pub(crate) fn everyone(&self, person: &Person) -> Vec<Known> {
        let profiles = self.people.profiles();
        if person.alone {
            let name = shown(&profiles, &person.id, &person.name).to_string();
            let id = person.id.clone();
            return vec![Known { id, name }];
        }
        offered(&self.people.all(), self.flow.people(), &profiles)
    }

    pub(crate) fn tracked_for(&self, person: &Person) -> Vec<String> {
        let cards = self.flow.store.all().into_iter();
        let seen = cards.filter(|card| person.sees(card)).map(|card| card.0);
        tracked(&seen.collect::<Vec<_>>())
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
