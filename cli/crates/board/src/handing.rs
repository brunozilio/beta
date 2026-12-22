use crate::asks::Answered;
use crate::card::Card;
use crate::flow::Flow;
use crate::machine::now;
use crate::people::Person;
use crate::prompts::{implementing, planning};
use crate::review::{reviewed, who};
use crate::starting::begin;
use crate::value::{figure, text};
use json::Value;

pub(crate) fn settled(by: &Person) -> Vec<(&'static str, Value)> {
    let by = who(by).map(|who| ("by", who));
    std::iter::once(("settled", figure(now())))
        .chain(by)
        .collect()
}

impl Flow {
    pub(crate) fn handed(&self, by: &Person, id: &str, (ask, given): (&Value, &Answered)) {
        let item = text(ask, "id");
        self.store.edit(id, |card| {
            card.mark(item, "answered", Some(&given.said));
            card.sign(item, settled(by));
        });
        self.runner.halt(id);
        self.build(id, |card| reviewed(card, by, given));
    }

    pub(crate) fn build(&self, id: &str, accepted: impl FnOnce(&mut Card)) {
        let project = self.store.get(id).and_then(|card| self.projects.of(&card));
        let work = self.store.change(id, |card| {
            accepted(card);
            let work = implementing(card, project.as_ref());
            begin(card, (&work, &[]));
            work
        });
        let Some(work) = work else { return };
        self.background(id, move |flow, id| {
            let card = flow.card(id)?;
            let prompt = match card.text("session") {
                "" => format!("{}\n\n{work}", planning(&card, project.as_ref())),
                _ => work,
            };
            flow.turn(id, prompt, &[])
        });
    }
}
