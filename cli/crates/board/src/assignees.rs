use crate::assigning::{HAND, asked_assignee, asked_priority};
use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::hub;
use crate::owners::Owner;
use crate::people::Person;
use crate::roster::Known;
use crate::routes::{Call, Refused, refuse};
use json::Value;

pub struct Asked {
    pub assignee: Option<Value>,
    pub priority: Option<&'static str>,
}

impl Flow {
    pub fn people(&self) -> Vec<Known> {
        let mut people = self.roster.all();
        let cards = self.store.all();
        let owners = cards.iter().filter_map(|card| card.0.get("owner"));
        for owner in owners.filter_map(Known::read) {
            if !people.iter().any(|known| known.id == owner.id) {
                people.push(owner);
            }
        }
        people.sort_by_key(|known| (known.name.to_lowercase(), known.id.clone()));
        people
    }

    pub(crate) fn opener(&self, card: &Card) -> Option<Known> {
        let owner = Owner::of(card)?;
        let allowed = self.lender().allowed(&owner);
        let tools = allowed.is_ok_and(|allowed| allowed.tools);
        let own = tools && hub::who(&self.delivery.home, &owner).is_some();
        let named = card.0.get("owner").and_then(Known::read);
        named.filter(|_| owner.runs_it || own)
    }
}

impl Board {
    pub(crate) fn people_for(&self, person: &Person) -> Vec<Known> {
        match person.alone {
            true => vec![Known::of(person)],
            false => self.flow.people(),
        }
    }

    pub(crate) fn asked(&self, call: &Call) -> Result<Asked, Refused> {
        let people = self.people_for(call.person);
        let wrong = |why: String| refuse(400, &why);
        Ok(Asked {
            assignee: asked_assignee(&call.body, &people).map_err(wrong)?,
            priority: asked_priority(&call.body).map_err(wrong)?,
        })
    }
}

impl Asked {
    pub fn apply(self, card: &mut Card) {
        if let Some(assignee) = self.assignee {
            card.assign(assignee, HAND);
        }
        if let Some(priority) = self.priority {
            card.prioritize(priority, HAND);
        }
    }
}
