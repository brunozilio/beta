use crate::card::Card;
use crate::drawing::ungrafted;
use crate::flow::Flow;
use crate::rewind::Rewound;
use crate::tasks;
use crate::value::{set, string, text};

pub fn checkpointed(card: &mut Card, item: &str, taken: &str) {
    card.items_with(|items| {
        let mut named = items.iter_mut().filter(|each| text(each, "id") == item);
        if let Some(said) = named.next() {
            set(said, "checkpoint", string(taken));
        }
    });
}

impl Flow {
    fn checkpoint(&self, id: &str, item: &str) -> Result<(Card, String), String> {
        let card = self.card(id)?;
        let found = card.items().iter().find(|each| text(each, "id") == item);
        let found = found.filter(|each| text(each, "kind") == "user");
        let at = found
            .map_or("", |each| text(each, "checkpoint"))
            .to_string();
        if at.is_empty() {
            return Err("that message has no saved code to go back to".to_string());
        }
        if card.text("worktree").is_empty() {
            return Err("this task has no worktree yet".to_string());
        }
        Ok((card, at))
    }

    pub fn rewinding(&self, id: &str, item: &str) -> Result<Vec<Rewound>, String> {
        let (card, at) = self.checkpoint(id, item)?;
        tasks::since(&self.programs, &card, &at)
    }

    pub fn rewind(&self, id: &str, item: &str) -> Result<(), String> {
        let (card, at) = self.checkpoint(id, item)?;
        if card.is("state", "running") {
            return Err("stop the agent before rewinding its code".to_string());
        }
        if self.runner.alive(id) {
            self.runner.halt(id);
        }
        let kept = tasks::rewind(&self.programs, &card, &at)?;
        self.store.edit(id, ungrafted);
        self.note(id, "Code rewind successful");
        if !kept.is_empty() {
            let kept = kept.join(", ");
            self.note(
                id,
                &format!("Left as they are, since the base changed them too: {kept}"),
            );
        }
        self.delivery.measure(self, id)
    }
}
