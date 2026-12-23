use crate::asks::Answered;
use crate::flow::Flow;
use crate::machine::now;
use crate::people::Person;
use crate::review::{reviewed, who};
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
}
