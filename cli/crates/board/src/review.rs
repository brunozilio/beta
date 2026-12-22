use crate::asks::{allowance, allowed_already, answered, comments_of, listed, pending, quoted};
use crate::card::{Card, item, mode_for, spoken};
use crate::events::PAGES;
use crate::flow::Flow;
use crate::outline::planned;
use crate::people::Person;
use crate::prompts::{implementing, planning};
use crate::runner::{Ended, Heed};
use crate::value::{list, object, string, text, whole};
use access::Role;
use json::Value;

type Told = Result<(), String>;

const NO_PLAN: &str = "there is no plan waiting for approval";
pub const ONLY_OPERATORS: &str = "only an operator may tell the agent what to do: allow, refuse or pick one of the answers offered, or ask an operator to write it";
pub const ONLY_OPERATORS_LIFT: &str = "only an operator may approve a plan in auto mode: approve it without auto mode, or ask an operator";

fn may_tell(person: &Person) -> Result<(), String> {
    match person.is_at_least(Role::Operator) {
        true => Ok(()),
        false => Err(ONLY_OPERATORS.to_string()),
    }
}

fn verdict(approved: bool, said: &str, comments: Value) -> Value {
    item(
        "verdict",
        vec![
            ("approved", Value::Bool(approved)),
            ("said", string(said)),
            ("comments", comments),
        ],
    )
}

fn reviewed(card: &mut Card, (approved, said): (bool, &str), comments: Value) {
    let judged = approved || comments.as_array().is_some_and(|all| !all.is_empty());
    card.push(match judged {
        true => verdict(approved, said, comments),
        false => spoken("user", said),
    });
    if !approved {
        card.say("planState", "none");
        return;
    }
    card.say("planState", "accepted");
    card.say("column", "working");
    card.say("mode", mode_for("working"));
}

impl Flow {
    pub fn answer(&self, by: &Person, id: &str, asked: i64, body: &Value) -> Result<(), String> {
        let card = self.card(id)?;
        let gone = "that question was already answered or the agent stopped waiting for it";
        let ask = pending(&card, Some(asked)).cloned().ok_or(gone)?;
        let given = answered(&ask, body)?;
        if given.tells {
            may_tell(by)?;
        }
        if given.lifts && !by.is_at_least(Role::Operator) {
            return Err(ONLY_OPERATORS_LIFT.to_string());
        }
        let item = text(&ask, "id");
        let marked = |status: &str, said: Option<&str>| {
            self.store.edit(id, |card| card.mark(item, status, said))
        };
        if marked("answered", Some(&given.said)) != Some(true) {
            return Err(gone.to_string());
        }
        if !self.runner.answer(id, asked, given.reply.clone()) {
            marked("expired", None);
            self.store.put(id);
            let why = "the agent is no longer running; send a message to carry on";
            return Err(why.to_string());
        }
        self.store.change(id, |card| {
            if given.allow_edits {
                card.set("allowEdits", Value::Bool(true));
            }
            if text(&ask, "ask") == "review" {
                let comments = listed(&given.comments);
                reviewed(card, (given.mode.is_some(), &given.said), comments);
            }
            let waits = pending(card, None).is_some();
            card.say("state", if waits { "waiting" } else { "running" });
        });
        self.weighed(by, &card, (&ask, text(body, "choice")));
        if let Some(instead) = given.instead {
            self.say(id, (&instead, Vec::new()), card.text("effort"));
        }
        Ok(())
    }

    fn review(&self, card: &Card) -> Option<i64> {
        let ask = pending(card, None).filter(|ask| text(ask, "ask") == "review");
        ask.and_then(|ask| whole(ask, "asked"))
    }

    fn judged(&self, by: &Person, (id, asked): (&str, i64), body: Vec<(&str, Value)>) -> Told {
        self.answer(by, id, asked, &object(body))
    }

    pub fn accept(&self, by: &Person, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if let Some(asked) = self.review(&card) {
            return self.judged(by, (id, asked), vec![("verdict", string("accept"))]);
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        self.store.change(id, |card| {
            card.say("planState", "accepted");
            card.say("column", "working");
            card.push(verdict(true, "Approved", Value::Array(Vec::new())));
        });
        self.background(id, |flow, id| {
            let card = flow.card(id)?;
            let project = flow.projects.of(&card);
            let work = implementing(&card, project.as_ref());
            let prompt = match card.text("session") {
                "" => format!("{}\n\n{work}", planning(&card, project.as_ref())),
                _ => work,
            };
            flow.turn(id, prompt, &[])
        });
        Ok(())
    }

    pub fn dismiss(&self, by: &Person, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if let Some(asked) = self.review(&card) {
            return self.judged(by, (id, asked), vec![("verdict", string("dismiss"))]);
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        self.store.change(id, |card| {
            card.say("planState", "none");
            card.push(spoken("user", "Dismissed"));
        });
        Ok(())
    }

    pub fn reconsider(&self, by: &Person, id: &str, (words, given): (&str, &Value)) -> Told {
        may_tell(by)?;
        let card = self.card(id)?;
        if let Some(asked) = self.review(&card) {
            let body = vec![
                ("verdict", string("change")),
                ("text", string(words)),
                ("comments", given.clone()),
            ];
            return self.judged(by, (id, asked), body);
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        let comments = comments_of(Some(given));
        if comments.is_empty() {
            self.start(id, (words.to_string(), true));
            return Ok(());
        }
        let said = match words {
            "" => "Stayed in plan mode",
            words => words,
        };
        self.store.change(id, |card| {
            card.push(verdict(false, said, listed(&comments)));
        });
        self.start(id, (quoted(&comments, words), false));
        Ok(())
    }
}

impl Heed for Flow {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        let Ok(card) = self.card(id) else {
            return false;
        };
        let Some(asked) = whole(ask, "asked") else {
            return false;
        };
        if allowed_already(&card, ask) {
            self.runner.answer(id, asked, allowance(true));
            self.did(id, "approve", &[("tool", text(ask, "tool"))]);
            let said = "Allowed: all edits are allowed this session";
            let item = text(ask, "id");
            self.store
                .edit(id, |card| card.mark(item, "answered", Some(said)));
            return true;
        }
        if self.trusted(&card, (asked, ask)) {
            return true;
        }
        let pages = list(ask, "pages");
        if text(ask, "ask") == "review" && !pages.is_empty() {
            let texts: Vec<&str> = pages.iter().map(|page| text(page, "text")).collect();
            let plan = texts.join(PAGES).trim().to_string();
            self.store.edit(id, |card| {
                card.say("plan", &plan);
                card.say("planState", "pending");
                card.say("column", "planning");
                card.push(planned(&plan));
            });
        }
        false
    }

    fn turned(&self, id: &str, ended: &Ended) {
        if let Err(why) = self.finished(id, ended) {
            self.fail(id, &why);
        }
    }
}
