use crate::card::{Card, spoken};
use crate::drawing::untold;
use crate::fixing::{attempt, spoken_over};
use crate::flow::Flow;
use crate::images;
use crate::issuing::Stage;
use crate::lanes::{BUILD, PLAN, lane_of};
use crate::making::made;
use crate::people::Person;
use crate::prompts::{LOOK, again, following, implementing, planning};
use crate::queue::HELD;
use crate::resuming::{building, standing};
use crate::reviving::informed;
use crate::rework;
use crate::runner::commanded;
use crate::starting;
use crate::tasks;
use crate::undo::checkpointed;
use crate::value::{figure, holds, object, set, string, text, whole};
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    Say,
    Build,
}

const KINDS: [(&str, Kind); 3] = [
    ("start", Kind::Start),
    ("say", Kind::Say),
    ("build", Kind::Build),
];

impl Kind {
    pub fn read(held: &Value) -> Kind {
        let kind = KINDS.iter().find(|(name, _)| *name == text(held, "kind"));
        kind.map_or(Kind::Say, |(_, kind)| *kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kind: Kind,
    pub text: String,
    pub images: Vec<String>,
    pub item: String,
    pub said: bool,
    pub after: u64,
    pub fix: String,
}

impl Work {
    pub(crate) fn new(kind: Kind, text: String) -> Work {
        Work {
            kind,
            text,
            images: Vec::new(),
            item: String::new(),
            said: false,
            after: 0,
            fix: String::new(),
        }
    }

    pub fn read(held: &Value) -> Work {
        Work {
            kind: Kind::read(held),
            text: text(held, "text").to_string(),
            images: images::names(held),
            item: text(held, "item").to_string(),
            said: holds(held.get("said")),
            after: whole(held, "after").map_or(0, |after| after as u64),
            fix: text(held, "fix").to_string(),
        }
    }

    pub fn value(&self) -> Value {
        let kind = KINDS.iter().find(|(_, kind)| *kind == self.kind);
        object(vec![
            ("kind", string(kind.map_or("", |(name, _)| name))),
            ("text", string(&self.text)),
            ("images", images::named(&self.images)),
            ("item", string(&self.item)),
            ("said", Value::Bool(self.said)),
            ("after", figure(self.after)),
            ("fix", string(&self.fix)),
        ])
    }

    pub fn words(&self) -> String {
        match self.kind == Kind::Start && self.said && !self.text.is_empty() {
            true => again(&self.text),
            false => self.text.clone(),
        }
    }

    pub fn lane(&self, card: &Card) -> &'static str {
        match self.kind {
            Kind::Start => PLAN,
            _ => lane_of(card),
        }
    }
}

impl Flow {
    pub fn start(&self, id: &str, (feedback, said): (String, bool)) {
        self.start_after(id, (feedback, said), 0);
    }

    pub(crate) fn start_after(&self, id: &str, (feedback, said): (String, bool), after: u64) {
        self.begins(id, Kind::Start, |card| {
            card.set(HELD, Value::Bool(false));
            Work {
                said,
                after,
                ..Work::new(Kind::Start, feedback)
            }
        });
    }

    pub fn say(
        &self,
        id: &str,
        (words, images): (&str, Vec<String>),
        (effort, name): (&str, &str),
    ) {
        let mut said = spoken("user", words);
        let by = self.runner.person(id);
        if by != Person::server() {
            let who = vec![("id", string(&by.id)), ("name", string(&by.name))];
            set(&mut said, "by", object(who));
        }
        if !name.is_empty() {
            set(&mut said, "id", string(name));
        }
        if !images.is_empty() {
            set(&mut said, "images", images::named(&images));
        }
        self.speak(id, (words, images), (effort, Some(said)), 0);
    }

    pub(crate) fn speak(
        &self,
        id: &str,
        (words, images): (&str, Vec<String>),
        (effort, said): (&str, Option<Value>),
        after: u64,
    ) {
        let item = said.as_ref().map_or("", |said| text(said, "id"));
        let item = item.to_string();
        let words = if words.is_empty() { LOOK } else { words };
        self.begins(id, Kind::Say, |card| {
            card.items_with(|items| items.extend(said));
            let (text, images) = starting::joined(card, (words.to_string(), images));
            spoken_over(card, words);
            card.say("effort", effort);
            Work {
                images,
                item,
                after,
                fix: attempt(card, &text).to_string(),
                ..Work::new(Kind::Say, text)
            }
        });
    }

    pub(crate) fn build(&self, id: &str, accepted: impl FnOnce(&mut Card)) {
        let project = self.store.get(id).and_then(|card| self.projects.of(&card));
        self.begins(id, Kind::Build, |card| {
            accepted(card);
            Work::new(Kind::Build, implementing(card, project.as_ref()))
        });
    }

    pub(crate) fn begun(&self, id: &str, work: Work) {
        self.background(id, move |flow, id| match work.kind {
            Kind::Start => flow.plans(id, (work.text, work.said)),
            Kind::Say => flow.tells(id, work),
            Kind::Build => flow.builds(id, &work.text),
        });
    }

    fn plans(&self, id: &str, (feedback, said): (String, bool)) -> Result<(), String> {
        self.readied(id)?;
        if made(&self.card(id)?).is_some() {
            self.creates(id, &feedback);
            return Ok(());
        }
        self.store.change(id, |card| {
            card.say("column", PLAN);
            card.say("planState", "none");
            if !feedback.is_empty() && said {
                card.push(spoken("user", &feedback));
            }
        });
        if feedback.is_empty() {
            self.tracked(id, Stage::Started);
        }
        let card = self.card(id)?;
        let project = self.projects.of(&card);
        let plan = || planning(&card, project.as_ref());
        let prompt = match (feedback.is_empty(), card.text("session").is_empty()) {
            (true, _) => plan(),
            (false, false) if said => again(&feedback),
            (false, false) => feedback,
            (false, true) => format!(
                "{}\n\nThe person asked for changes to the previous plan:\n{feedback}",
                plan()
            ),
        };
        self.turn(id, prompt, &[])
    }

    fn tells(&self, id: &str, work: Work) -> Result<(), String> {
        if self.lapses_late(id, &work) {
            return Ok(());
        }
        let fix = self.fix_begun(id, &work);
        let Work {
            text: words,
            images,
            item,
            ..
        } = work;
        self.readied(id)?;
        let commands = commanded(&words);
        if !commands && building(&self.card(id)?) {
            self.renews(id)?;
            self.grafts(id);
        }
        let card = self.card(id)?;
        let taken = tasks::snapshot(&self.programs, &card);
        self.store.edit(id, |card| {
            if let Ok(taken) = taken {
                checkpointed(card, &item, &taken);
            }
            if !commands && made(card).is_some() {
                card.say("column", BUILD);
                rework::forgotten(card);
            } else if !commands && card.is("column", "backlog") {
                card.say("column", PLAN);
            }
        });
        if commands {
            return self.turn(id, words, &images);
        }
        rework::departs(&self.store, &self.programs, id);
        let card = self.card(id)?;
        let words = self.repaired(&card, words)?;
        let project = self.projects.of(&card);
        let fresh = card.text("session").is_empty();
        let standing = match fresh && building(&card) {
            true => standing(&self.programs, &card),
            false => String::new(),
        };
        let (drawn, shots) = if fresh || untold(&card) {
            self.drawn(&card)
        } else {
            Default::default()
        };
        let images = [images, shots].concat();
        let told = following(&card, (&words, &standing), project.as_ref());
        self.turn(id, informed(&card, told) + &drawn, &images)?;
        self.grafts_told(id);
        if let Some((what, line)) = fix {
            self.tells_fix(id, (what, &line));
        }
        self.heeded(id);
        Ok(())
    }

    fn builds(&self, id: &str, work: &str) -> Result<(), String> {
        rework::resumed(&self.store, id);
        self.grafts(id);
        let card = self.card(id)?;
        let project = self.projects.of(&card);
        let prompt = match card.text("session") {
            "" if made(&card).is_none() => {
                format!("{}\n\n{work}", planning(&card, project.as_ref()))
            }
            _ => work.to_string(),
        };
        let (drawn, shots) = self.drawn(&card);
        self.turn(id, prompt + &drawn, &shots)?;
        self.grafts_told(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
