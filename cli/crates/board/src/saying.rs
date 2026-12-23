use crate::card::spoken;
use crate::fixing::spoken_over;
use crate::flow::Flow;
use crate::images;
use crate::people::Person;
use crate::prompts::{LOOK, following};
use crate::resuming::{building, standing};
use crate::runner::commanded;
use crate::starting;
use crate::tasks;
use crate::undo::checkpointed;
use crate::value::{object, set, string, text};
use json::Value;

impl Flow {
    pub fn say(&self, id: &str, (words, images): (&str, Vec<String>), effort: &str) {
        let mut said = spoken("user", words);
        let by = self.runner.person(id);
        if by != Person::server() {
            let who = vec![("id", string(&by.id)), ("name", string(&by.name))];
            set(&mut said, "by", object(who));
        }
        if !images.is_empty() {
            set(&mut said, "images", images::named(&images));
        }
        self.speak(id, (words, images), (effort, Some(said)));
    }

    pub(crate) fn speak(
        &self,
        id: &str,
        (words, images): (&str, Vec<String>),
        (effort, said): (&str, Option<Value>),
    ) {
        let item = said.as_ref().map_or("", |said| text(said, "id"));
        let item = item.to_string();
        let words = if words.is_empty() { LOOK } else { words };
        let given = self.store.change(id, |card| {
            card.items_with(|items| items.extend(said));
            let given = starting::joined(card, (words.to_string(), images.clone()));
            starting::begin(card, (&given.0, &given.1));
            spoken_over(card, words);
            card.say("effort", effort);
            given
        });
        let (words, images) = given.unwrap_or((words.to_string(), images));
        self.background(id, move |flow, id| {
            flow.prepare(id)?;
            let card = flow.card(id)?;
            let taken = tasks::snapshot(&flow.programs, &card, &flow.random.uuid());
            let commands = commanded(&words);
            flow.store.edit(id, |card| {
                if let Ok(taken) = taken {
                    checkpointed(card, &item, &taken);
                }
                if !commands && card.is("column", "backlog") {
                    card.say("column", "planning");
                }
            });
            if commands {
                return flow.turn(id, words, &images);
            }
            let card = flow.card(id)?;
            let words = flow.repaired(&card, words)?;
            let project = flow.projects.of(&card);
            let standing = match card.text("session").is_empty() && building(&card) {
                true => standing(&flow.programs, &card),
                false => String::new(),
            };
            let told = following(&card, (&words, &standing), project.as_ref());
            flow.turn(id, told, &images)
        });
    }
}
